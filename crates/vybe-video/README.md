# vybe-video

Video with sound for vybe, through GStreamer: it decodes, in hardware where there is any, and keeps picture and sound in step. The picture comes out as RGBA frames, behind the `Clip` trait of `vybe-core`.

```rust,no_run
use std::path::Path;
use vybe_core::clip::{Decoder, Pace};
use vybe_video::GStreamer;

fn main() -> Result<(), String> {
    let decoder = GStreamer;
    // Plays on its own clock, with sound, and starts over at the end.
    let mut clip = decoder.open(Path::new("clip.mp4"), true, Pace::Live)?;
    clip.set_volume(0.8);
    loop {
        // The newest picture, when there is one: send it to a texture.
        if let Some(frame) = clip.frame(0.0) {
            println!("{}x{}, {} bytes", frame.width, frame.height, frame.rgba.len());
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
}
```

`Pace::Offline` is for a render with no window: silent, and each call gives the picture that belongs at the time asked.

## Making a video

`GStreamer::record` writes a file a picture at a time, each as long as the others however long it took to draw:

```rust,no_run
use vybe_video::{Film, GStreamer};

fn main() -> Result<(), String> {
    let mut film = GStreamer.record("out.mp4".as_ref(), [256, 256], 60, Film::H264)?;
    for i in 0..=255 {
        film.frame([i, 0, 0, 255].repeat(256 * 256))?;
    }
    film.finish()
}
```

`record_with_sound` gives it a sound too, which [`Recorder::sound`](src/recorder.rs) takes as samples, those of a picture before it: AAC in an `.mp4`, uncompressed in a `.mov`.

`Film::H264` plays everywhere, with the encoder the system has. `Film::ProRes4444` keeps what is transparent, for an editor, and is made on macOS.

## GStreamer on your machine

It builds with nothing of GStreamer, and looks for it when a video opens or is written. Where there is none, that call says so, and the program goes on; `GStreamer::ready` asks before. To install it:

| System | |
|---|---|
| macOS | `brew install gstreamer` |
| Debian, Raspberry Pi OS | `apt install gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav` |
| Windows | `winget install gstreamerproject.gstreamer` |

## GStreamer inside your application

An application given to someone carries GStreamer with it, or asks for it to be installed. [`scripts/package.py`](https://github.com/sulram/vybe/blob/main/docs/PACKAGING.md) of the vybe repository makes that application, for macOS and Windows: it gathers the plugins and their libraries, writes the licences and signs the whole. With a copy inside, call `use_bundled` first in `main`: it points GStreamer at `Contents/Resources/gstreamer/plugins` of a macOS bundle, or at `gstreamer/plugins` beside the program. Mind the licences: GStreamer is LGPL, and its `libav` plugin brings an ffmpeg that is often built under the GPL. On macOS the system's own decoders, `vtdec` and `atdec`, play H.264, AAC and ProRes without it.

Part of [vybe](https://github.com/sulram/vybe), which brings it by feature too. MIT or Apache-2.0, as you choose.
