//! # vybe-core
//!
//! The core: what every renderer built on wgpu needs before it draws anything
//! of its own. It opens no window, owns no loop and knows no file format.
//!
//! - [`device`] — bringing an adapter, a device and a queue up.
//! - [`bind`] — bind group layouts and groups for the usual trio: a texture,
//!   its sampler and a small uniform block.
//! - [`pass`] — a render pass that clears and draws, and the bufferless
//!   pipeline a full-screen stage is made of.
//! - [`target`] — textures to render into, and [`target::Capture`], the frame
//!   a headless render reads back as pixels.
//! - [`warp`] — four corners of a picture on an output, as a homography.
//! - [`clip`] — what a moving picture is, for whatever decodes one.
//! - `floor` (feature `floor`) — whether a shader runs on WebGL2, for a test.
//!
//! The crates around it — `vybe-sketch` first — reach wgpu and bytemuck
//! through the re-exports below, so the whole set rides one version of each.

#![doc(
    html_logo_url = "https://raw.githubusercontent.com/sulram/vybe/main/crates/vybe-cli/src/icon.png"
)]

pub mod bind;
pub mod clip;
pub mod device;
#[cfg(feature = "floor")]
pub mod floor;
pub mod pass;
pub mod target;
pub mod warp;

pub use bytemuck;
pub use wgpu;

/// The README's programs, compiled as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
