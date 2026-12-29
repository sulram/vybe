//! Pictures and sound in, a video file out.

use std::path::{Path, PathBuf};

use std::time::Duration;

use crate::GStreamer;
use crate::gst::{self, Element, Said, State};

/// What a video file is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Film {
    /// H.264 in an `.mp4`: small, and it plays everywhere.
    H264,
    /// ProRes 4444 in a `.mov`: large, for an editor, and clear where the
    /// pictures are. macOS encodes it.
    ProRes4444,
}

impl Film {
    /// The ending its files have: `mp4` or `mov`.
    pub fn ending(self) -> &'static str {
        match self {
            Film::H264 => "mp4",
            Film::ProRes4444 => "mov",
        }
    }

    /// The encoders that make it, the first one the machine has: each with its
    /// `bitrate` in how many bits a second, where it has one.
    fn encoders(self) -> &'static [(&'static str, Option<u64>)] {
        match self {
            Film::H264 => &[
                ("vtenc_h264", Some(1000)),
                ("mfh264enc", Some(1000)),
                ("vah264enc", Some(1000)),
                ("v4l2h264enc", None),
                ("openh264enc", Some(1)),
                ("x264enc", Some(1000)),
            ],
            Film::ProRes4444 => &[("vtenc_prores", None)],
        }
    }
}

/// The sound of a video, as its samples are given: from -1 to 1, the channels of
/// a moment side by side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub channels: u32,
    /// Moments a second: 48000 in most videos.
    pub rate: u32,
}

/// What encodes the AAC of an `.mp4`, the first one the machine has.
const AAC: [&str; 5] = ["atenc", "mfaacenc", "avenc_aac", "fdkaacenc", "voaacenc"];

/// Writes a video a picture at a time, each lasting as long as the others
/// however long it took to draw: no picture is lost and none comes late.
///
/// ```no_run
/// use vybe_video::{Film, GStreamer};
///
/// # fn main() -> Result<(), String> {
/// let mut film = GStreamer.record("out.mp4".as_ref(), [256, 256], 60, Film::H264)?;
/// for i in 0..=255 {
///     film.frame([i, 0, 0, 255].repeat(256 * 256))?;
/// }
/// film.finish()
/// # }
/// ```
///
/// It writes beside its path, in a `.part`, and takes its place at
/// [`finish`](Recorder::finish): a video already there stays until the new one is
/// whole. Dropped before that, it takes the half away.
pub struct Recorder {
    pipeline: Element,
    source: Element,
    path: PathBuf,
    part: PathBuf,
    size: [u32; 2],
    fps: u32,
    count: u64,
    track: Option<Track>,
    finished: bool,
}

/// The sound on its way into the file.
struct Track {
    source: Element,
    sound: Sound,
    /// Moments given.
    count: u64,
}

impl Track {
    /// False when the pipeline has stopped.
    fn push(&mut self, samples: &[f32]) -> bool {
        let Sound { channels, rate } = self.sound;
        assert_eq!(
            samples.len() % channels as usize,
            0,
            "moments of {channels} channels"
        );
        if samples.is_empty() {
            return true;
        }
        let from = gst::time(self.count, rate);
        self.count += samples.len() as u64 / u64::from(channels);
        let bytes = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.source.push(bytes, from, gst::time(self.count, rate))
    }
}

impl GStreamer {
    /// A video of `size` pixels, both even, at `fps` pictures a second, over
    /// any file at `path`.
    pub fn record(
        &self,
        path: &Path,
        size: [u32; 2],
        fps: u32,
        film: Film,
    ) -> Result<Recorder, String> {
        self.make(path, size, fps, film, None)
    }

    /// The same with a sound, given by [`Recorder::sound`]: AAC in an `.mp4`, and
    /// as it is, in 24 bits, in a `.mov`.
    pub fn record_with_sound(
        &self,
        path: &Path,
        size: [u32; 2],
        fps: u32,
        film: Film,
        sound: Sound,
    ) -> Result<Recorder, String> {
        self.make(path, size, fps, film, Some(sound))
    }

    fn make(
        &self,
        path: &Path,
        size: [u32; 2],
        fps: u32,
        film: Film,
        sound: Option<Sound>,
    ) -> Result<Recorder, String> {
        let [width, height] = size;
        if size.iter().any(|side| *side == 0 || side % 2 == 1) || fps == 0 {
            return Err(format!(
                "a video has even sides and a rate: {width}x{height} at {fps}"
            ));
        }
        if sound.is_some_and(|sound| sound.channels == 0 || sound.rate == 0) {
            return Err("a sound has channels and a rate".to_owned());
        }
        gst::start()?;
        let there = |name: &str| Element::make(name).is_some();
        let (encoder, unit) =
            film.encoders()
                .iter()
                .find(|(name, _)| there(name))
                .ok_or(match film {
                    Film::H264 => "GStreamer has no H.264 encoder here",
                    Film::ProRes4444 => "ProRes is encoded on macOS alone",
                })?;

        // What a player takes a video for when it says nothing is bt709. A
        // ProRes is luma and colour too, and not RGB: it says which matrix it
        // was made with, and has no word for none.
        let (within, coded, mux) = match film {
            Film::H264 => (
                if *encoder == "openh264enc" {
                    "I420"
                } else {
                    "NV12"
                },
                "video/x-h264,profile=(string)high ! h264parse",
                "mp4mux",
            ),
            Film::ProRes4444 => ("AYUV64", "video/x-prores,variant=(string)4444", "qtmux"),
        };
        // The file takes pictures and sound in turn, and each waits for the other
        // in a room with no walls.
        let waiting = "queue max-size-buffers=0 max-size-bytes=0 max-size-time=0";
        let picture = format!("width={width},height={height},framerate={fps}/1");
        // Whoever draws waits for the encoder, and memory holds a few pictures
        // and no more.
        let room = 4 * 4 * u64::from(width) * u64::from(height);
        let mut line = format!(
            "appsrc name=pictures format=time block=true max-bytes={room} \
             caps=\"video/x-raw,format=RGBA,{picture},colorimetry=sRGB\" \
             ! videoconvert ! video/x-raw,format={within},{picture},colorimetry=bt709 \
             ! {encoder} name=encoder ! {coded}"
        );
        if sound.is_some() {
            line += &format!(" ! {waiting}");
        }
        line += &format!(" ! {mux} name=mux ! filesink name=file");
        if let Some(Sound { channels, rate }) = sound {
            // More than two say where each is heard, or, as here, that they do not.
            let places = if channels > 2 {
                ",channel-mask=(bitmask)0"
            } else {
                ""
            };
            let coded = match film {
                Film::H264 => {
                    let aac = AAC.into_iter().find(|name| there(name));
                    let aac = aac.ok_or("GStreamer has no AAC encoder here")?;
                    format!("{aac} ! aacparse")
                }
                Film::ProRes4444 => "audio/x-raw,format=S24LE".to_owned(),
            };
            line += &format!(
                " appsrc name=sound format=time caps=\"audio/x-raw,format=F32LE,\
                 layout=interleaved,channels={channels},rate={rate}{places}\" \
                 ! audioconvert ! {coded} ! {waiting} ! mux."
            );
        }
        let pipeline = Element::launch(&line)?;
        let part = |name| pipeline.named(name).expect("a name in the line above");
        let mut half = path.as_os_str().to_owned();
        half.push(".part");
        part("file").set_text("location", &half.to_string_lossy());
        let encoding = part("encoder");
        if let Some(unit) = unit {
            // Enough for thin lines on a flat ground, where a lack of it shows.
            let bits = u64::from(width) * u64::from(height) * u64::from(fps) / 5;
            // The limits differ from one encoder to the next.
            encoding.set("bitrate", &(bits / unit).clamp(1, 200_000_000).to_string());
        }
        if *encoder == "vtenc_h264" {
            // Its own middle way takes the colour off a flat ground.
            encoding.set("quality", "0.9");
        }
        encoding.set("preserve-alpha", "true");

        let source = part("pictures");
        let track = sound.map(|sound| Track {
            source: part("sound"),
            sound,
            count: 0,
        });
        let recorder = Recorder {
            pipeline,
            source,
            path: path.to_owned(),
            part: half.into(),
            size,
            fps,
            count: 0,
            track,
            finished: false,
        };
        if recorder.pipeline.state(State::Playing) {
            Ok(recorder)
        } else {
            Err(recorder.why())
        }
    }
}

impl Recorder {
    /// What is heard next, any number of moments. The sound of a picture comes
    /// before it: what is missing when [`frame`](Self::frame) is called is silence.
    ///
    /// Panics when the video was made with no sound, or on half a moment.
    pub fn sound(&mut self, samples: &[f32]) -> Result<(), String> {
        let track = self.track.as_mut().expect("a video made with a sound");
        let went = track.push(samples);
        went.then_some(()).ok_or_else(|| self.why())
    }

    /// The next picture: RGBA rows, top row first, as `Capture::read` of
    /// `vybe-core` gives them. ProRes keeps the alpha, with the colours not
    /// multiplied by it; H.264 has none.
    ///
    /// Panics when it is not of the size of the video.
    pub fn frame(&mut self, rgba: Vec<u8>) -> Result<(), String> {
        let [width, height] = self.size;
        assert_eq!(
            rgba.len(),
            4 * width as usize * height as usize,
            "a picture of {width}x{height}"
        );
        if let Some(track) = &mut self.track {
            let Sound { channels, rate } = track.sound;
            let due = (self.count + 1) * u64::from(rate) / u64::from(self.fps);
            let missing = due.saturating_sub(track.count) * u64::from(channels);
            if !track.push(&vec![0.0; missing as usize]) {
                return Err(self.why());
            }
        }
        let from = gst::time(self.count, self.fps);
        self.count += 1;
        let went = self
            .source
            .push(rgba, from, gst::time(self.count, self.fps));
        went.then_some(()).ok_or_else(|| self.why())
    }

    /// Ends the file. It waits for the pictures still being encoded.
    pub fn finish(mut self) -> Result<(), String> {
        if self.count == 0 {
            return Err("a video with no picture".to_owned());
        }
        if let Some(track) = &self.track {
            track.source.end();
        }
        self.source.end();
        if let Some(Said::Error(e)) = self.pipeline.said(None) {
            return Err(self.said(&e));
        }
        // Closes the file, which Windows moves only then.
        self.pipeline.state(State::Null);
        std::fs::rename(&self.part, &self.path).map_err(|e| self.said(&e.to_string()))?;
        self.finished = true;
        Ok(())
    }

    fn why(&self) -> String {
        let error = self.pipeline.error(Duration::from_millis(500));
        self.said(error.as_deref().unwrap_or("GStreamer could not write it"))
    }

    fn said(&self, what: &str) -> String {
        format!("{}: {what}", self.path.display())
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.pipeline.state(State::Null);
        if !self.finished {
            let _ = std::fs::remove_file(&self.part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vybe_core::clip::Pace;

    const SIZE: [u32; 2] = [320, 256];

    fn picture(left: [u8; 4], right: [u8; 4]) -> Vec<u8> {
        let row = [left.repeat(160), right.repeat(160)].concat();
        row.repeat(256)
    }

    /// Records a second and reads it back: the picture near its start and its
    /// end, at the middle of each half.
    fn there_and_back(film: Film) -> Option<[[[u8; 4]; 2]; 2]> {
        let name = format!("vybe-recorder-{}.{}", std::process::id(), film.ending());
        let path = std::env::temp_dir().join(name);
        let mut recorder = match GStreamer.record(&path, SIZE, 30, film) {
            Ok(recorder) => recorder,
            // A machine with no encoder has nothing to try.
            Err(why) if why.contains("encode") => return None,
            Err(why) => panic!("{why}"),
        };
        for i in 0..30 {
            let left = if i < 15 {
                [200, 40, 40, 255]
            } else {
                [40, 40, 200, 255]
            };
            recorder.frame(picture(left, [90, 90, 90, 128])).unwrap();
        }
        recorder.finish().unwrap();
        let mut clip = GStreamer.open_silent(&path, false, Pace::Offline).unwrap();
        let seen = [0.2, 0.8].map(|time| {
            let frame = clip.frame(time).expect("a picture there");
            assert_eq!([frame.width, frame.height], SIZE);
            [80, 240].map(|x| frame.rgba[(128 * 320 + x) * 4..][..4].try_into().unwrap())
        });
        // All of the second is there, and no more.
        clip.frame(5.0);
        assert!(clip.done());
        std::fs::remove_file(path).unwrap();
        Some(seen)
    }

    /// A second of pictures where a tone begins halfway: when it is first heard in
    /// the file, and how long the sound is, in seconds.
    fn heard(film: Film) -> Option<[f32; 2]> {
        const SOUND: Sound = Sound {
            channels: 2,
            rate: 48_000,
        };
        let name = format!("vybe-heard-{}.{}", std::process::id(), film.ending());
        let path = std::env::temp_dir().join(name);
        let mut recorder = match GStreamer.record_with_sound(&path, SIZE, 30, film, SOUND) {
            Ok(recorder) => recorder,
            Err(why) if why.contains("encode") => return None,
            Err(why) => panic!("{why}"),
        };
        for i in 0..30 {
            // The first half gives no sound at all, and is silent.
            if i >= 15 {
                let tone = (0..1600).flat_map(|n| [(n as f32 * 0.0576).sin() * 0.5; 2]);
                recorder.sound(&tone.collect::<Vec<_>>()).unwrap();
            }
            recorder.frame(picture([9; 4], [9; 4])).unwrap();
        }
        recorder.finish().unwrap();
        let read = format!(
            "filesrc location=\"{}\" ! decodebin ! audioconvert ! audioresample \
             ! audio/x-raw,format=F32LE,channels=1,rate=48000 ! appsink name=out sync=false",
            path.display()
        );
        let pipeline = Element::launch(&read).unwrap();
        let out = pipeline.named("out").unwrap();
        assert!(pipeline.state(State::Playing));
        let mut sound = Vec::new();
        while let Some(sample) = out.pull() {
            sample.read(|bytes| {
                let samples = bytes.as_chunks::<4>().0.iter();
                sound.extend(samples.map(|b| f32::from_le_bytes(*b)));
            });
        }
        pipeline.state(State::Null);
        std::fs::remove_file(path).unwrap();
        let first = sound.iter().position(|s| s.abs() > 0.2).expect("a tone");
        Some([first, sound.len()].map(|count| count as f32 / 48_000.0))
    }

    #[test]
    fn a_sound_is_in_the_file_at_the_time_of_its_picture() {
        for film in [Film::H264, Film::ProRes4444] {
            let Some([first, long]) = heard(film) else {
                continue;
            };
            assert!((first - 0.5).abs() < 0.05, "{film:?}: first at {first}");
            assert!((long - 1.0).abs() < 0.08, "{film:?}: {long} long");
        }
    }

    #[test]
    fn a_sound_may_have_four_channels_and_not_none() {
        let path = std::env::temp_dir().join(format!("vybe-four-{}.mov", std::process::id()));
        let sound = |channels| Sound {
            channels,
            rate: 48_000,
        };
        let film = Film::ProRes4444;
        let none = GStreamer.record_with_sound(&path, SIZE, 30, film, sound(0));
        assert!(none.is_err());
        let Ok(mut recorder) = GStreamer.record_with_sound(&path, SIZE, 30, film, sound(4)) else {
            return;
        };
        for _ in 0..5 {
            recorder.sound(&[0.1; 4 * 1600]).unwrap();
            recorder.frame(picture([9; 4], [9; 4])).unwrap();
        }
        recorder.finish().unwrap();
        std::fs::remove_file(path).unwrap();
    }

    /// The same to the eye: an encoder rounds.
    fn near(a: [u8; 4], b: [u8; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 6)
    }

    #[test]
    fn an_mp4_shows_each_picture_at_its_time_in_its_colours() {
        let Some([early, late]) = there_and_back(Film::H264) else {
            return;
        };
        assert!(near(early[0], [200, 40, 40, 255]), "{early:?}");
        assert!(near(late[0], [40, 40, 200, 255]), "{late:?}");
        assert!(near(late[1], [90, 90, 90, 255]), "{late:?}");
    }

    #[test]
    fn a_prores_keeps_what_is_clear() {
        let Some([early, late]) = there_and_back(Film::ProRes4444) else {
            return;
        };
        assert!(near(early[0], [200, 40, 40, 255]), "{early:?}");
        assert!(near(late[1], [90, 90, 90, 128]), "{late:?}");
    }

    #[test]
    fn a_video_that_stops_halfway_leaves_no_file() {
        assert!(
            GStreamer
                .record(Path::new("odd.mp4"), [3, 2], 30, Film::H264)
                .is_err()
        );
        let path = std::env::temp_dir().join(format!("vybe-half-{}.mp4", std::process::id()));
        let Ok(mut recorder) = GStreamer.record(&path, SIZE, 30, Film::H264) else {
            return;
        };
        recorder.frame(picture([0; 4], [0; 4])).unwrap();
        assert!(recorder.part.exists());
        let part = recorder.part.clone();
        drop(recorder);
        assert!(!path.exists() && !part.exists());

        // The one that was there stays.
        std::fs::write(&path, "whole").unwrap();
        drop(GStreamer.record(&path, SIZE, 30, Film::H264).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"whole");
        std::fs::remove_file(&path).unwrap();
        let nowhere = Path::new("/no/such/folder/out.mp4");
        assert!(GStreamer.record(nowhere, SIZE, 30, Film::H264).is_err());
    }
}
