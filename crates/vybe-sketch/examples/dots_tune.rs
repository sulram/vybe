//! The grid of `dots` with two knobs: `tune(..)` names a value and its range,
//! `live(..)` describes the sketch again each frame, and the panel shows those
//! two knobs and nothing else.
//!
//! Run with:  cargo run --example dots_tune

use vybe_sketch::*;

fn main() {
    live(|| {
        circle(0.3).grid(32, 32).grow(
            mouse(),
            Falloff {
                min: 0.05,
                max: tune("reach", 0.30, 0.0..=1.0),
                scale: tune("burst", 3.0, 0.0..=6.0),
            },
        )
    })
    .show();
}
