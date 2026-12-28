//! Pictures and sound in, a video file out.

use std::path::{Path, PathBuf};

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app::AppSrc;

use crate::GStreamer;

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
/// let mut film = GStreamer::new()?.record("out.mp4".as_ref(), [256, 256], 60, Film::H264)?;
/// for i in 0..=255 {
///     film.frame([i, 0, 0, 255].repeat(256 * 256))?;
/// }
/// film.finish()
/// # }
/// ```
///
/// Dropped before [`finish`](Recorder::finish), it takes the file away: half a
/// video does not open.
pub struct Recorder {
    pipeline: gst::Pipeline,
    source: AppSrc,
    path: PathBuf,
    size: [u32; 2],
    fps: u32,
    count: u64,
    track: Option<Track>,
    finished: bool,
}

/// The sound on its way into the file.
struct Track {
    source: AppSrc,
    sound: Sound,
    /// Moments given.
    count: u64,
}

impl Track {
    fn push(&mut self, samples: &[f32]) -> Result<(), gst::FlowError> {
        let channels = self.sound.channels as usize;
        assert_eq!(
            samples.len() % channels,
            0,
            "moments of {channels} channels"
        );
        if samples.is_empty() {
            return Ok(());
        }
        let rate = u64::from(self.sound.rate);
        let at = |count| {
            let time = gst::ClockTime::SECOND.mul_div_round(count, rate);
            time.unwrap_or_default()
        };
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut buffer = gst::Buffer::from_mut_slice(bytes);
        let timed = buffer.get_mut().expect("the only one who has it");
        let from = at(self.count);
        self.count += (samples.len() / channels) as u64;
        timed.set_pts(from);
        timed.set_duration(at(self.count) - from);
        self.source.push_buffer(buffer).map(|_| ())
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
        let make = |name: &str| {
            gst::ElementFactory::make(name)
                .build()
                .map_err(|_| format!("GStreamer has no `{name}` element"))
        };
        let found = film.encoders().iter().find_map(|(name, unit)| {
            let encoder = gst::ElementFactory::make(name).build().ok()?;
            Some((encoder, *unit))
        });
        let (encoder, unit) = found.ok_or_else(|| match film {
            Film::H264 => "GStreamer has no H.264 encoder here".to_owned(),
            Film::ProRes4444 => "ProRes is encoded on macOS alone".to_owned(),
        })?;
        if let Some(unit) = unit.filter(|_| encoder.has_property("bitrate")) {
            // Enough for thin lines on a flat ground, where a lack of it shows.
            let bits = u64::from(width) * u64::from(height) * u64::from(fps) / 5;
            // The type and the limits differ from one encoder to the next.
            encoder
                .set_property_from_str("bitrate", &(bits / unit).clamp(1, 200_000_000).to_string());
        }
        if encoder.name().starts_with("vtenc_h264") {
            // Its own middle way takes the colour off a flat ground.
            encoder.set_property("quality", 0.9f64);
        }
        if encoder.has_property("preserve-alpha") {
            encoder.set_property("preserve-alpha", true);
        }

        let rate = gst::Fraction::new(fps as i32, 1);
        let raw = |format: &str| {
            gst::Caps::builder("video/x-raw")
                .field("format", format)
                .field("width", width as i32)
                .field("height", height as i32)
                .field("framerate", rate)
        };
        let source = AppSrc::builder()
            .caps(&raw("RGBA").field("colorimetry", "sRGB").build())
            .format(gst::Format::Time)
            // Whoever draws waits for the encoder, and memory holds a few
            // pictures and no more.
            .block(true)
            .max_bytes(4 * 4 * u64::from(width) * u64::from(height))
            .build();
        let (within, coded) = match film {
            Film::H264 => (
                // What a player takes a video for when it says nothing.
                raw(if encoder.name().starts_with("openh264") {
                    "I420"
                } else {
                    "NV12"
                })
                .field("colorimetry", "bt709")
                .build(),
                gst::Caps::builder("video/x-h264")
                    .field("profile", "high")
                    .build(),
            ),
            Film::ProRes4444 => (
                // Luma and colour, and not RGB: a ProRes says which matrix it was
                // made with, and has no word for none.
                raw("AYUV64").field("colorimetry", "bt709").build(),
                gst::Caps::builder("video/x-prores")
                    .field("variant", "4444")
                    .build(),
            ),
        };
        let filter = |caps: &gst::Caps| {
            let filter = make("capsfilter")?;
            filter.set_property("caps", caps);
            Ok::<_, String>(filter)
        };
        // The file takes pictures and sound in turn, and each waits for the other
        // in a room with no walls.
        let waiting = || {
            let queue = make("queue")?;
            queue.set_property("max-size-buffers", 0u32);
            queue.set_property("max-size-bytes", 0u32);
            queue.set_property("max-size-time", 0u64);
            Ok::<_, String>(queue)
        };
        let mut chain = vec![
            source.clone().upcast(),
            make("videoconvert")?,
            filter(&within)?,
            encoder,
        ];
        chain.push(filter(&coded)?);
        if film == Film::H264 {
            chain.push(make("h264parse")?);
        }
        let mux = make(if film == Film::H264 {
            "mp4mux"
        } else {
            "qtmux"
        })?;
        if sound.is_some() {
            chain.push(waiting()?);
        }
        chain.push(mux.clone());
        let file = make("filesink")?;
        file.set_property("location", path.to_string_lossy().as_ref());
        chain.push(file);

        let pipeline = gst::Pipeline::new();
        let linked = pipeline
            .add_many(&chain)
            .and_then(|()| gst::Element::link_many(&chain));
        linked.map_err(|e| e.to_string())?;
        let track = match sound {
            None => None,
            Some(sound) => {
                let caps = gst::Caps::builder("audio/x-raw")
                    .field("format", "F32LE")
                    .field("layout", "interleaved")
                    .field("channels", sound.channels as i32)
                    .field("rate", sound.rate as i32)
                    .build();
                let source = AppSrc::builder()
                    .caps(&caps)
                    .format(gst::Format::Time)
                    .build();
                let mut chain = vec![source.clone().upcast(), make("audioconvert")?];
                match film {
                    Film::H264 => {
                        let encoder = AAC.iter().find_map(|name| make(name).ok());
                        chain.push(encoder.ok_or("GStreamer has no AAC encoder here")?);
                        chain.push(make("aacparse")?);
                    }
                    Film::ProRes4444 => {
                        let whole = gst::Caps::builder("audio/x-raw").field("format", "S24LE");
                        chain.push(filter(&whole.build())?);
                    }
                }
                chain.push(waiting()?);
                let linked = pipeline
                    .add_many(&chain)
                    .and_then(|()| gst::Element::link_many(chain.iter().chain([&mux])));
                linked.map_err(|e| e.to_string())?;
                Some(Track {
                    source,
                    sound,
                    count: 0,
                })
            }
        };
        let recorder = Recorder {
            pipeline,
            source,
            path: path.to_owned(),
            size,
            fps,
            count: 0,
            track,
            finished: false,
        };
        match recorder.pipeline.set_state(gst::State::Playing) {
            Ok(_) => Ok(recorder),
            Err(_) => Err(recorder.why()),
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
        track.push(samples).map_err(|_| self.why())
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
        let at = |count: u64| {
            gst::ClockTime::SECOND
                .mul_div_round(count, u64::from(self.fps))
                .unwrap_or_default()
        };
        if let Some(track) = &mut self.track {
            let Sound { channels, rate } = track.sound;
            let due = (self.count + 1) * u64::from(rate) / u64::from(self.fps);
            let missing = due.saturating_sub(track.count) * u64::from(channels);
            let filled = track.push(&vec![0.0; missing as usize]);
            filled.map_err(|_| self.why())?;
        }
        let mut buffer = gst::Buffer::from_mut_slice(rgba);
        let timed = buffer.get_mut().expect("the only one who has it");
        let from = at(self.count);
        timed.set_pts(from);
        timed.set_duration(at(self.count + 1) - from);
        self.count += 1;
        self.source
            .push_buffer(buffer)
            .map(|_| ())
            .map_err(|_| self.why())
    }

    /// Ends the file. It waits for the pictures still being encoded.
    pub fn finish(mut self) -> Result<(), String> {
        if self.count == 0 {
            return Err("a video with no picture".to_owned());
        }
        if let Some(track) = &self.track {
            track.source.end_of_stream().map_err(|_| self.why())?;
        }
        self.source.end_of_stream().map_err(|_| self.why())?;
        let bus = self.pipeline.bus().expect("a pipeline has a bus");
        let ends = [gst::MessageType::Eos, gst::MessageType::Error];
        match bus
            .timed_pop_filtered(None, &ends)
            .as_ref()
            .map(|m| m.view())
        {
            Some(gst::MessageView::Error(e)) => Err(self.said(&e.error().to_string())),
            _ => {
                self.finished = true;
                Ok(())
            }
        }
    }

    fn why(&self) -> String {
        let bus = self.pipeline.bus();
        let error = bus.and_then(|bus| {
            bus.timed_pop_filtered(
                gst::ClockTime::from_mseconds(500),
                &[gst::MessageType::Error],
            )
        });
        match error.as_ref().map(|m| m.view()) {
            Some(gst::MessageView::Error(e)) => self.said(&e.error().to_string()),
            _ => self.said("GStreamer could not write it"),
        }
    }

    fn said(&self, what: &str) -> String {
        format!("{}: {what}", self.path.display())
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
        if !self.finished {
            let _ = std::fs::remove_file(&self.path);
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
        let gst = GStreamer::new().unwrap();
        let name = format!("vybe-recorder-{}.{}", std::process::id(), film.ending());
        let path = std::env::temp_dir().join(name);
        let mut recorder = match gst.record(&path, SIZE, 30, film) {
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
        let mut clip = gst.open_silent(&path, false, Pace::Offline).unwrap();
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
        let gst = GStreamer::new().unwrap();
        let name = format!("vybe-heard-{}.{}", std::process::id(), film.ending());
        let path = std::env::temp_dir().join(name);
        let mut recorder = match gst.record_with_sound(&path, SIZE, 30, film, SOUND) {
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
        let pipeline = gst::parse::launch(&read).unwrap();
        let pipeline = pipeline.downcast::<gst::Pipeline>().unwrap();
        let out = pipeline.by_name("out").unwrap();
        let out = out.downcast::<gstreamer_app::AppSink>().unwrap();
        pipeline.set_state(gst::State::Playing).unwrap();
        let mut sound = Vec::new();
        while let Ok(sample) = out.pull_sample() {
            let bytes = sample.buffer().unwrap().map_readable().unwrap();
            let samples = bytes.as_chunks::<4>().0.iter();
            sound.extend(samples.map(|b| f32::from_le_bytes(*b)));
        }
        pipeline.set_state(gst::State::Null).unwrap();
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
        let gst = GStreamer::new().unwrap();
        assert!(
            gst.record(Path::new("odd.mp4"), [3, 2], 30, Film::H264)
                .is_err()
        );
        let path = std::env::temp_dir().join(format!("vybe-half-{}.mp4", std::process::id()));
        let Ok(mut recorder) = gst.record(&path, SIZE, 30, Film::H264) else {
            return;
        };
        recorder.frame(picture([0; 4], [0; 4])).unwrap();
        drop(recorder);
        assert!(!path.exists());
        let nowhere = Path::new("/no/such/folder/out.mp4");
        assert!(gst.record(nowhere, SIZE, 30, Film::H264).is_err());
    }
}
