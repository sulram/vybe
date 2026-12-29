//! # vybe-window
//!
//! A window to draw in with the GPU. Its pieces stand alone, and the loop
//! is there for who wants it:
//!
//! - [`Gpu`] and [`Pane`]: the device, and a window with the surface it shows.
//!   A program that owns its loop, or has several windows, uses these.
//! - [`screens`], [`place`] and [`cover`]: a window on a chosen screen, for a show.
//! - [`attach_console`]: on Windows, the terminal of a program made for windows.
//! - [`with_icon`] and [`Setup::icon`]: a window's icon on Windows and Linux.
//! - [`Menu`]: the menu bar macOS keeps at the top of the screen.
//! - [`Setup`] and [`App`]: one window and its loop. The program says what a
//!   frame holds and when it needs [another](Next); the loop asks for the frame,
//!   presents it, and rests while nobody sees the window.
//!
//! The same program runs in a browser: the window is a canvas that fills the
//! page. See the README for what differs there.
//!
//! It draws nothing and knows no interface: events and frames go to the caller
//! as winit and wgpu make them. Both are re-exported, so a program rides the
//! same version of each.

#![doc(
    html_logo_url = "https://raw.githubusercontent.com/sulram/vybe/main/crates/vybe-cli/src/icon.png"
)]

mod address;
#[cfg(target_arch = "wasm32")]
mod browser;
mod console;
mod icon;
mod menu;
mod pace;
mod pane;
mod run;
mod screen;

pub use address::{address, go_to, params, restate};
#[cfg(target_arch = "wasm32")]
pub use browser::{filling, tell};
pub use console::attach_console;
pub use icon::{icon, with_icon};
pub use menu::{Lines, Menu, Shown};
pub use pace::Next;
pub use pane::{Error, Gpu, Opening, Pane, RETRY};
pub use run::{App, Context, Frame, Setup};
pub use screen::{Screen, cover, covers, place, screens};
pub use vybe_core::wgpu;
pub use web_time::Instant;
pub use winit;

/// The README's programs, compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
