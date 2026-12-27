# Changelog

What changes for who uses the crates, all at one version. The whole history is in git.

## 0.0.6 - 2026-12-27

### New

- **window:** the task bar's icon of a window on Windows
- **window:** a window's icon on Windows and Linux
- **window:** attach_console, the terminal of a program made for windows
- **window:** on Windows a window appears with its first picture
- **package:** GStreamer inside the Windows application

### Fixed

- **package:** the runtime of Visual C++ in every Windows folder
- **package:** GStreamer's libraries beside a program on an older vybe-video
- **package:** an application of Windows is a folder

## 0.0.5 - 2026-12-27

### Breaking

- **egui:** window::run returns window::Error, not a String.

### New

- **window:** vybe-window, a window to draw in, its loop and the screens
- **core:** textures as large as the machine draws
- **core:** a device that is asked for and may be refused
- **sketch:** particles by the million: drawn by compute, with size, alpha and flow
- **egui:** a sheet of every key, and a window to read and close

## 0.0.4 - 2026-12-27

### New

- the recipe that makes an application, with GStreamer inside or not

### Fixed

- **sketch:** the note on `out kms` says there is no player for it yet

## 0.0.3 - 2026-12-26

### New

- **egui:** the gallery opens on a showcase, a small program at work
- **sketch:** any world feeds a loop, and a cloud has a colour
- a floating panel with its title at the left, for the knobs of a sketch and any program
- the tweak panel stands on vybe-egui, with its look and a reset for each knob
- vybe-video finds the GStreamer an application carries inside it

### Fixed

- **egui:** the box of a value has one width, theme::VALUE
