//! # vybe
//!
//! The set under one name. The core is always here ([`device`], [`bind`],
//! [`pass`], [`target`], and the [`wgpu`] and [`bytemuck`] it rides); the
//! rest comes by feature:
//!
//! | Feature | Module | Crate |
//! |---|---|---|
//! | `sketch` | `vybe::sketch` | `vybe-sketch`: the chains and the `.vy` patches |
//! | `egui` | `vybe::egui` | `vybe-egui`: an interface, its look and its controls |
//!
//! Each is a crate of its own too, for a program that wants that one alone.
//! A crate of the set stands on `vybe-core`, never on this one.

pub use vybe_core::*;

#[cfg(feature = "egui")]
pub use vybe_egui as egui;
#[cfg(feature = "sketch")]
pub use vybe_sketch as sketch;
