//! # vybe-sketch
//!
//! Chains describe; the GPU executes. Two front-ends over
//! one recipe — the Rust chain and the `.vy` patch — with their window and
//! loop. Sketches live in `examples/`; the core they stand on is `vybe-core`.
//!
//! The map (one module per layer):
//! - `sugar` — the chains the artist writes: `circle().wave().render()...`
//! - `patch` — the `.vy` front-end: parse, check, play
//! - `recipe` — the flattened chain (chain = AST)
//! - `gpu` — the keyed node list and the present pass, on the core's wgpu
//! - `shell` — the winit window/input loop
//!
//! Key vocabulary:
//! - **Signal** — what flows along a chain: a texture on the GPU.
//! - **Shape** — the geometry world; `.render()` is the bridge between the
//!   two. The chain never breaks — it changes signal type at that point.
//! - **Scene space** — the artist's coordinates: center `(0, 0)`, y-up, the
//!   shorter screen edge spanning `-0.5..+0.5` (TouchDesigner-style). Pixels
//!   never reach a sketch.

#![doc(
    html_logo_url = "https://raw.githubusercontent.com/sulram/vybe/main/crates/vybe-cli/src/icon.png"
)]

pub mod clip;
mod gpu;
pub mod input;
mod media;
pub mod objects;
pub mod patch;
mod recipe;
mod shell;
pub mod stage;
mod sugar;
#[cfg(test)]
mod tests;
pub mod tune;
#[cfg(feature = "tweak")]
mod tweak;

pub use input::{Key, Rect, arrows_nudge, key_input, mouse_drag};
pub use stage::Stage;
pub use sugar::*;
pub use tune::{key_cycle, tune};

/// The README's sketch, compiled as a test.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
