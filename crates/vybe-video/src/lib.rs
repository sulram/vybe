//! # vybe-video
//!
//! Video with sound, behind the core's [`Clip`] seam. The decoder is
//! **GStreamer**, because a patch doesn't need frames — it needs a *player*:
//! GStreamer's `playbin` decodes (in hardware where there is any: VideoToolbox
//! on a Mac, V4L2 on a Pi), keeps picture and sound in sync on its own clock,
//! and sends the sound to the speakers. All this crate does is take the picture
//! off the end of that pipeline (an `appsink`) and hand it to the core as RGBA.
//!
//! Two paces ([`Pace`]):
//! - **Live** — the pipeline runs on its clock, in sync, with sound; the engine
//!   takes whatever frame is newest. Late frames are dropped, never queued: the
//!   picture is always *now*.
//! - **Offline** — no clock, no sound: frames are pulled one after another and
//!   the one belonging at exactly the asked time is returned, so a headless
//!   render is the same pixels every run.
//!
//! And the other way: [`GStreamer::record`] writes a video file a picture at a
//! time.
//!
//! GStreamer is looked for as the first video opens, and not to build: the copy
//! an application carries, then the one the machine has. Where there is none,
//! the error of that video says how to install it.

#![doc(
    html_logo_url = "https://raw.githubusercontent.com/sulram/vybe/main/crates/vybe-cli/src/icon.png"
)]

mod gst;
mod recorder;

pub use recorder::{Film, Recorder, Sound};

use std::path::Path;

use gst::{Element, Said, Sample, State};
use vybe_core::clip::{Clip, Decoder, Frame, Pace};

/// Opens video files with GStreamer, and writes them.
#[derive(Clone, Copy, Debug, Default)]
pub struct GStreamer;

impl GStreamer {
    /// Whether a video can open here, for a program that asks before it needs
    /// one. The error says how to install GStreamer.
    pub fn ready() -> Result<(), String> {
        gst::start()
    }
}

/// Points GStreamer at the copy an application carries, when it carries one:
/// `Contents/Resources/gstreamer/plugins` in a macOS bundle, or
/// `gstreamer/plugins` beside the program. Then only those plugins are used, whatever the
/// machine has installed. With no such folder it does nothing, and the
/// installed GStreamer plays.
///
/// `scripts/package.py` of the repository puts the copy there: see
/// [the guide](https://github.com/sulram/vybe/blob/main/docs/PACKAGING.md).
///
/// # Safety
///
/// It sets environment variables, so call it first in `main`, before any
/// other thread is running.
pub unsafe fn use_bundled() {
    let program = std::env::current_exe().unwrap_or_default();
    let Some(folder) = program.parent() else {
        return;
    };
    let Some(plugins) = ["../Resources/gstreamer/plugins", "gstreamer/plugins"]
        .iter()
        .find_map(|place| folder.join(place).canonicalize().ok())
    else {
        return;
    };
    let name = program.file_stem().unwrap_or_default().to_string_lossy();
    let list = std::env::temp_dir().join(format!("{name}-gstreamer.bin"));
    // SAFETY: the caller's word, above.
    unsafe {
        std::env::remove_var("GST_PLUGIN_PATH");
        std::env::remove_var("GST_PLUGIN_PATH_1_0");
        std::env::set_var("GST_PLUGIN_SYSTEM_PATH_1_0", &plugins);
        std::env::set_var("GST_REGISTRY_1_0", list);
        // The scan runs in this process: its helper program is not carried.
        std::env::set_var("GST_REGISTRY_FORK", "no");
        std::env::set_var("GIO_MODULE_DIR", &plugins);
    }
}

impl GStreamer {
    /// Opens a clip for its picture alone: the sound is decoded to nowhere,
    /// so no sound card is opened and none is waited for.
    pub fn open_silent(
        &self,
        path: &Path,
        looping: bool,
        pace: Pace,
    ) -> Result<Box<dyn Clip>, String> {
        Video::open(path, looping, pace, false).map(|video| Box::new(video) as Box<dyn Clip>)
    }
}

impl Decoder for GStreamer {
    fn open(&self, path: &Path, looping: bool, pace: Pace) -> Result<Box<dyn Clip>, String> {
        Video::open(path, looping, pace, true).map(|video| Box::new(video) as Box<dyn Clip>)
    }
}

struct Video {
    pipeline: Element,
    sink: Element,
    looping: bool,
    pace: Pace,
    done: bool,
    /// Offline: the frame pulled past the asked time, waiting for its turn.
    ahead: Option<(f32, Frame)>,
    /// Offline: how far into the file a loop has already carried us.
    lap: f32,
    /// Offline: has any frame been shown since the (re)start?
    shown: bool,
}

impl Video {
    fn open(path: &Path, looping: bool, pace: Pace, sound: bool) -> Result<Self, String> {
        gst::start()?;
        let shown = path.display();
        let path = path.canonicalize().map_err(|e| format!("{shown}: {e}"))?;
        // Windows writes a whole path its own way, which no address has.
        let whole = path.to_string_lossy();
        let whole = whole.strip_prefix(r"\\?\").unwrap_or(&whole);
        let uri = gst::uri(whole).map_err(|e| format!("{shown}: {e}"))?;

        let make = |name: &str| {
            Element::make(name).ok_or_else(|| {
                format!(
                    "{shown}: GStreamer has no `{name}` element\n    help: reinstall it with its plugins (macOS: brew reinstall gstreamer)"
                )
            })
        };
        // The picture's exit: RGBA, one frame held at most. Live, it follows the
        // clock and drops what arrives late; offline, it holds the pipeline back
        // until each frame is taken.
        let live = pace == Pace::Live;
        let sink = make("appsink")?;
        sink.set("caps", "video/x-raw,format=RGBA");
        sink.set("max-buffers", "1");
        // The frame is copied out as it is pulled: a second one kept for
        // whoever asks again would be memory nobody reads.
        sink.set("enable-last-sample", "false");
        sink.set("drop", &live.to_string());
        sink.set("sync", &live.to_string());

        let pipeline = make("playbin")?;
        pipeline.set_text("uri", &uri);
        pipeline.set_element("video-sink", &sink);
        if !live || !sound {
            // A render makes no sound, and must not wait for a sound card;
            // neither does a clip opened for its picture.
            let silence = make("fakesink")?;
            silence.set("sync", "false");
            pipeline.set_element("audio-sink", &silence);
        }

        let video = Self {
            pipeline,
            sink,
            looping,
            pace,
            done: false,
            ahead: None,
            lap: 0.0,
            shown: false,
        };
        if !video.pipeline.state(State::Playing) {
            let why = video.pipeline.error(std::time::Duration::ZERO);
            return Err(match why {
                Some(why) => format!(
                    "{shown}: GStreamer could not play it: {why}\n    help: a codec GStreamer can't decode? re-encode:  ffmpeg -i in.mov -c:v libx264 -pix_fmt yuv420p -c:a aac out.mp4"
                ),
                None => format!("{shown}: GStreamer could not play it"),
            });
        }
        Ok(video)
    }

    /// Reads the pipeline's messages: the end of the file, above all.
    fn listen(&mut self) {
        while let Some(said) = self.pipeline.said(Some(std::time::Duration::ZERO)) {
            match said {
                Said::End if self.looping => self.pipeline.rewind(),
                Said::End => self.done = true,
                Said::Error(e) => {
                    eprintln!("vybe: video: {e}");
                    self.done = true;
                }
            }
        }
    }

    /// Offline: the next frame in the file, with its time — crossing the end of
    /// a looping file as if it were endless.
    fn next(&mut self) -> Option<(f32, Frame)> {
        loop {
            match self.sink.pull() {
                Some(sample) => {
                    let (at, frame) = picture(&sample)?;
                    return Some((self.lap + at, frame));
                }
                None if self.looping && !self.done => {
                    // The end: go around, and remember how long a lap was.
                    let lap = self.pipeline.seconds().unwrap_or(0.0);
                    if lap <= 0.0 {
                        self.done = true;
                        return None;
                    }
                    self.lap += lap;
                    self.pipeline.rewind();
                }
                None => {
                    self.done = true;
                    return None;
                }
            }
        }
    }
}

impl Clip for Video {
    fn restart(&mut self) {
        self.done = false;
        self.ahead = None;
        self.lap = 0.0;
        self.shown = false;
        self.pipeline.rewind();
        self.pipeline.state(State::Playing);
    }

    fn set_paused(&mut self, paused: bool) {
        // Offline nothing runs on a clock: a frame is only decoded when asked for.
        if self.pace == Pace::Live {
            self.pipeline.state(if paused {
                State::Paused
            } else {
                State::Playing
            });
        }
    }

    fn set_volume(&mut self, volume: f32) {
        self.pipeline
            .set("volume", &volume.clamp(0.0, 1.0).to_string());
    }

    fn done(&mut self) -> bool {
        if self.pace == Pace::Live {
            self.listen();
        }
        self.done
    }

    fn frame(&mut self, time: f32) -> Option<Frame> {
        match self.pace {
            Pace::Live => {
                self.listen();
                let sample = self.sink.try_pull()?;
                picture(&sample).map(|(_, frame)| frame)
            }
            // The frame on screen at `time` is the last one whose own time has
            // come: pull forward until one is still in the future, and keep it
            // for later.
            Pace::Offline => {
                let mut showing = None;
                loop {
                    let (at, frame) = match self.ahead.take() {
                        Some(ahead) => ahead,
                        None => match self.next() {
                            Some(next) => next,
                            None => return showing,
                        },
                    };
                    // (A file's first frame is rarely stamped exactly zero, yet
                    // it is what shows from the start.)
                    if at > time && self.shown {
                        self.ahead = Some((at, frame));
                        return showing;
                    }
                    self.shown = true;
                    showing = Some(frame);
                }
            }
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        self.pipeline.state(State::Null);
    }
}

/// A sample's pixels and its time in the file. Rows may be padded to a stride;
/// the core wants them tight.
fn picture(sample: &Sample) -> Option<(f32, Frame)> {
    let [width, height] = sample.size()?;
    let at = sample.seconds().unwrap_or(0.0);
    let (row, rows) = (4 * width as usize, height as usize);
    let rgba = sample.read(|bytes| {
        if rows == 0 || bytes.len() < row * rows {
            return None;
        }
        let stride = bytes.len() / rows;
        Some(if stride == row {
            bytes[..row * rows].to_vec()
        } else {
            let lines = bytes.chunks_exact(stride).take(rows);
            lines.flat_map(|line| &line[..row]).copied().collect()
        })
    })??;
    Some((
        at,
        Frame {
            width,
            height,
            rgba,
        },
    ))
}

/// The README's programs, compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
