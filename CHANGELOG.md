# Changelog

What changes for who uses the crates, all at one version. The whole history is in git.

## 0.0.8 - 2027-01-01

### New

- **egui:** any colour with how much it covers
- **egui:** any colour, by eye, by its hexadecimal, or in RGB, HSV or HSL
- **egui:** a colour chosen out of a palette, in a field that opens it or in the open

### Fixed

- **gallery:** a page whose name has a space opens from the command line

## 0.0.7 - 2026-12-30

### Breaking

- **video:** `GStreamer::new()?` is `GStreamer`, whose `open` and `record` say when there is none; `GStreamer::ready` asks before. `patch::check_with` and `Support` are gone: `check` reads a patch the same for every program.
- **egui:** `toast::show` returns an `Answer`: `gone` is the list it returned before, and `followed` the link that was clicked.
- **window:** `Setup::own_menu` is gone; give a `Menu` to `Context::set_menu`.
- **egui:** `icon::OPENED` is `CHEVRON_DOWN` and `icon::CLOSED` is `CHEVRON_RIGHT`.
- **egui:** `floating(ctx, title, at, width, add)` is `Floating::new(title).at(at).width(width).show(ctx, add)`, and `.open(&mut open)` gives it the button.

### New

- **egui:** `IconButton::bare`, a button straight over a picture: in its ink, with a soft shadow of its paper
- **video:** GStreamer is found when a video opens, and nothing of it is asked to build
- **cli:** while a program loads, its page shows its icon and how many megabytes came, or what the program brings in their place
- **egui:** chips, things in an order side by side, chosen by a click and moved by a drag
- **egui:** the bytes of the mono font, for a program that sets letters of its own
- **egui:** a slider with its name and a way back to its rest
- **gallery:** the meter stands over the showcase, and alone on its own page
- **package:** an application on macOS carries GStreamer's own build and runs from macOS 12 on
- **egui:** links on a toast, for what to do next
- **egui:** in a `Tree`, `Row::group` only names what it holds and opens by a click anywhere on it, and `Tree::height` makes rows for a finger
- **egui:** `meter::Meter`, the pictures of a second with their graph and what each part of one takes
- **egui:** `about::About`, what a program is and who makes it, with links inside its words
- **egui:** `floating::over`, buttons over the picture that read the same over anything; a `floating::dialog` fits the program it is in
- **egui:** `gizmo::Placer`, handles that move and scale a thing in the plane, and `Grips` to make others
- **egui:** `select::select`, a list to choose from with one or two dots of colour on each line
- **egui:** `text_area::TextArea`, a box for text with room around it and a corner that makes it taller
- **egui:** `ruler::Ruler`, an angle on a tape without an end, free with an inertia or by steps
- **egui:** the panel of an instrument: `knob::Knob`, `scope::Scope` with the wave, the spectrum and the last seconds, and a section with a button and a line that moves on its head
- **egui:** `widget::named`, the name of a value with a way back to its rest; `widget::scroll_gliding` for a panel on a phone; `IconButton::mute`
- **egui:** `glide::glide`, a scroll a finger throws
- **video:** `GStreamer::record` writes an H.264 or a transparent ProRes video, a picture at a time, with a sound in step
- **window:** `Menu`, the menu bar of macOS, with an `About` of the program's own
- **core:** `Capture::read_then`, a frame read back without waiting, as a browser has it
- **gallery:** the panel and the window each have a button, and both open at once
- **egui:** a floating panel and a dialog have one head, with a button to close
- **window:** a page says why its program stopped, and when it draws with no graphics card
- **cli:** a program runs in a browser too: `vybe run --web` opens it there, `vybe build --web` makes its page, and `cargo install vybe-cli` gives the command
- **egui:** `theme::SIDE`, from the side of a panel to what is read in it
- **egui:** letters as thin as their font, titles in capitals, and the head of a panel
- **gallery:** the browser's back undoes a setting of the showcase
- **window:** an address, which a browser shows after its `#`, with settings in it, as `river?wind=0.6`
- **core:** a device on any machine, down to WebGL2
- **egui:** `Cycle`, a clock of what takes turns

### Fixed

- **egui:** a knob of one value, and a meter whose clock gives two pictures one time, are drawn whole
- **cli:** a flag that a way of running does not hear is refused, and a name with a space is served
- **egui:** a light letter leaves no dark edge on a light ground
- **egui:** a knob of few values goes to the next in 16 points of a drag
- **egui:** the dial of a knob turns by a drag up or down alone
- **egui:** the room under what scrolls is the panel's margin and no more, whatever comes last
- **egui:** what scrolls in a panel ends with the panel's margin under it
- **egui:** what comes after a `Cycle` bar stands under its names
- **egui:** the interface draws in a browser with WebGL2, such as a phone at an http address, and two fingers pinch there
- **sketch:** a loop of feedback is as bright on a faster screen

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
