# The application of a program

`scripts/package.py` builds a program and makes its application: a `.app` or `.dmg` for macOS that opens with a double click, with GStreamer inside or not, and a folder for Windows ([Windows](#windows)). It is a Python script on the standard library alone, and works for any Rust program, on vybe or not: clone this repository once and call it from the folder of the program.

```sh
git clone https://github.com/sulram/vybe ~/vybe
cd my-program
~/vybe/scripts/package.py
```

The application is in `target/package/`. On macOS [cargo-packager](https://github.com/crabnebula-dev/cargo-packager) assembles and signs the bundle; the script hands it what it does not know how to gather.

| Part | Does |
|---|---|
| `Cargo.toml` of the program | says the name, the icon, the features and whether GStreamer goes inside |
| `scripts/package.py` | builds, gathers GStreamer and the licence texts, writes the configuration and calls the packager |
| `scripts/licences.py` | writes the licences of every crate in the program |
| `cargo packager` | makes the bundle, signs each library and the whole, notarizes with Apple's credentials |
| `vybe_video::use_bundled` | tells GStreamer, as the program starts, to use the copy inside |

## A new application

1. Once a machine: Python 3.11 or later, and on macOS `cargo install cargo-packager --locked` and `brew install gstreamer` where there is video.
2. In the program's `Cargo.toml`:

   ```toml
   [package.metadata.application]
   features = ["syphon"]  # what to build with; leave out for the default
   gstreamer = true       # leave out where there is no video

   [package.metadata.packager]
   productName = "My Program"
   identifier = "com.example.my-program"
   icons = ["tools/icon.png"]  # a square PNG of 1024 pixels; without it, the icon of vybe
   formats = ["app"]           # "dmg" too, for a disk image

   [package.metadata.packager.macos]
   signingIdentity = "-"       # this machine; see Signing
   ```

3. With video, the first line of `main`:

   ```rust
   // SAFETY: the first thing the program does, with one thread running.
   unsafe { vybe_video::use_bundled() };
   ```

   Outside an application it does nothing, and the installed GStreamer plays.
4. `~/vybe/scripts/package.py`, from the folder of the program, or with that folder after it. For one build, `--no-gstreamer`, `--features "a b"` and `--no-default-features` win over the `Cargo.toml`.

`--out <folder>` puts the finished application in a folder of yours, in place of the one that was there.

Every other key of [cargo-packager's configuration](https://docs.rs/cargo-packager/latest/cargo_packager/config/struct.Config.html) works in `[package.metadata.packager]`, in camelCase.

## The icon

A program that names no icon wears the one of vybe. `vybe run --web` and `vybe build --web` read the same two keys: `productName` is the title of the page, and `icons` its icon in the tab.

An icon of its own:

- One square PNG of 1024 pixels, at `tools/icon.png`. The script makes the ten sizes macOS asks for, so the drawing has to read at 16 pixels: few shapes, strong contrast.
- Fill the square to its corners, with no rounding and no shadow of your own: macOS 26 cuts the corners itself. An older one shows the square as drawn.
- macOS keeps the old icon for a while after a new build. `touch "My Program.app"` makes it look again.
- The script turns the PNG into an `.icns` when it stands alone. The program of the Windows folder carries no icon yet.

## What goes with the program

A file reaches the person who opens the application in one of three ways:

| Way | For | Example |
|---|---|---|
| Inside the program, `include_bytes!` or `include_str!` | small, always needed, never edited: fonts, shaders, models | the fonts and icons of `vybe-egui` |
| Inside the application, `resources` | large, or read by something that wants a file, and never edited | GStreamer, `Licences.txt` |
| Beside the application, a folder of its own | what a person edits or swaps on site | settings, a client's videos, a calibration |

Nothing writes inside an application: changing a file there breaks its signature. What a program saves goes to the person's folder or beside the application.

For the second way, paths count from the program's folder:

```toml
resources = ["examples/demo.scene", { src = "media", target = "demo/media" }]
```

They land in `Contents/Resources/` on macOS and beside the program on Windows. The program finds them from its own path:

```rust
let program = std::env::current_exe()?;
let file = program.parent().unwrap().join("../Resources/demo.scene"); // macOS
```

An installed application holds these files by itself:

| File | From |
|---|---|
| `Contents/MacOS/<program>` | the release build |
| `Contents/Info.plist` | the packager, from the `Cargo.toml` |
| `Contents/Resources/icon.icns` | the script, from the PNG |
| `Contents/Resources/Licences.txt` | the script: every crate, each library of GStreamer, and what the program declares |
| `Contents/Resources/gstreamer/` | the script, with `gstreamer = true` |

## The licences

`Licences.txt` holds the text of every crate linked in, and a build stops at a crate that has none. What the program carries that is not a crate, a font or a model, is declared with its text:

```toml
[package.metadata.application]
licences = [{ of = "The figures", file = "figures/LICENSE.md" }]
```

A crate that brings such a thing declares it the same way, for every program on it.

## GStreamer inside

- The script copies the plugins listed in its `PLUGINS` and every library they ask for, 28 MB on macOS, found in the copy inside. They play H.264, HEVC, AAC and ProRes from MP4 and MOV. A format that does not play asks for one more plugin in the list.
- What goes inside is GStreamer's own build, which runs on old systems and keeps the licence of each part in `share/licenses/`. On macOS it is the runtime and the development packages of [its download page](https://gstreamer.freedesktop.org/download/), found in `/Library/Frameworks` or in `~/Library/Frameworks`; the program is built against it, whatever GStreamer the machine has to develop with.
- The application takes the half of each library for its own processor and asks for the oldest macOS all of them run on, which the script prints.
- On macOS `libav` stays out, since the system decodes everything. The script stops if a library asks for one under the GPL.
- The licences come by the table in the script that says which folder each library comes from: a new library stops the script until it has its line.
- The test of a bundle is to play a video with every other GStreamer out of reach: `sandbox-exec` with a profile that denies `/opt/homebrew` and `~/Library/Frameworks`.

## Signing

`signingIdentity = "-"` signs for the machine that builds: another Mac refuses the application when it arrives by download. To hand it to someone, a Developer ID of the Apple Developer Program takes its place, with `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` in the environment, and the packager notarizes it. The credentials never enter a file of the repository.

## Windows

The application is a folder, `target/package/<productName>/` or `<out>/<productName>/`, with no installer and no packager: the program, `Licences.txt` and the `resources` beside it. It runs from wherever the folder is copied. A new build is copied over the folder file by file, so the settings and media a person keeps in it stay.

Python is `python` there: `scripts/app.sh` takes whichever of `python3` and `python` runs.

GStreamer comes from its own installer, `winget install gstreamerproject.gstreamer`, which the script finds by `GSTREAMER_1_0_ROOT_MSVC_X86_64` or in the places it installs to; the build takes its `pkg-config`. Inside the folder:

| Path | Holds |
|---|---|
| `<program>.exe` | the program, linked to load GStreamer's libraries at their first use |
| `VCRUNTIME140*.dll`, `MSVCP140.dll` | the runtime of Visual C++, which a fresh Windows lacks and Microsoft lets an application carry |
| `gstreamer/bin/` | GStreamer's libraries, found through `use_bundled`, which points the system at them |
| `gstreamer/plugins/` | the plugins: those of macOS with `d3d11`, `wasapi2` and `libav` in place of `applemedia` and `osxaudio` |

- Direct3D 11 decodes H.264, HEVC, VP9 and AV1 on the GPU; `libav` decodes AAC and ProRes, which Windows does not. Its ffmpeg is built under the LGPL in GStreamer's installer, and the script stops at one whose configuration says `--enable-gpl` or `--enable-nonfree`, and at `x264` and `x265`.
- The test of a folder is to play a video from a terminal whose `PATH` holds no GStreamer: the installer puts it on none.
