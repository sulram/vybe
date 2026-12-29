//! # vybe
//!
//! The set under one name. The core is always here ([`device`], [`bind`],
//! [`pass`], [`target`], [`warp`], [`clip`], and the [`wgpu`] and [`bytemuck`] it rides); the
//! rest comes by feature:
//!
//! | Feature | Module | Crate |
//! |---|---|---|
//! | `window` | `vybe::window` | `vybe-window`: a window to draw in, its loop, and the screens a show covers |
//! | `sketch` | `vybe::sketch` | `vybe-sketch`: the chains and the `.vy` patches |
//! | `tweak` | | sliders over a sketch, for its named knobs |
//! | `egui` | `vybe::egui` | `vybe-egui`: an interface, its look and its controls |
//! | `video` | `vybe::video` | `vybe-video`: video with sound, through GStreamer |
//! | `io` | `vybe::io` | `vybe-io`: OSC, and a projector's calibration on disk |
//!
//! Each is a crate of its own too, for a program that wants that one alone.
//! A crate of the set stands on `vybe-core`, never on this one.

#![doc(
    html_logo_url = "https://raw.githubusercontent.com/sulram/vybe/main/crates/vybe-cli/src/icon.png"
)]

pub use vybe_core::*;

#[cfg(feature = "egui")]
pub use vybe_egui as egui;
#[cfg(feature = "io")]
pub use vybe_io as io;
#[cfg(feature = "sketch")]
pub use vybe_sketch as sketch;
#[cfg(feature = "video")]
pub use vybe_video as video;
#[cfg(feature = "window")]
pub use vybe_window as window;
