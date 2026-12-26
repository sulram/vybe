//! A lens over the grid: move its focus with sliders in place of the mouse.
//!
//! `grow` takes any position source, as `at()` does. Here two tuned numbers
//! make that position. `burst < 1.0` turns the lens into a pinch.
//!
//! Run with:  cargo run --example dots_tune_xy
//! (Drag x / y to move the focus; reach / burst shape it.)

use vybe_sketch::*;

fn main() {
    live(|| {
        circle(0.3).grid(32, 32).grow(
            (tune("x", 0.0, -0.5..=0.5), tune("y", 0.0, -0.5..=0.5)),
            Falloff {
                min: 0.02,
                max: tune("reach", 0.35, 0.0..=0.8),
                scale: tune("burst", 3.5, 0.0..=6.0),
            },
        )
    })
    .show();
}
