//! A cone that looks around, made of flat discs.
//!
//! 120 discs in black and white lie one over the other, the smallest on top.
//! Each does the same slow `wave`, a little behind the one over it and less the
//! larger it is, and the eye makes a cone of them.
//!
//! Run with:  cargo run --example layers_cone --release

use vybe_sketch::*;

fn main() {
    let discs = (0..120).map(|i| {
        let t = i as f32 / 120.0; // from the tip to the rim
        circle(0.015 + 1.35 * t)
            .gray((i % 2) as f32) // black, white, black…
            .wave(Wave {
                amp: 0.36 * (1.0 - t).powi(2), // the tip goes far, the rim stays
                x: 0.05,
                y: 0.10,
                phase: -0.9 * t, // each a little behind
                ..Default::default()
            })
    });
    layers(discs).show();
}
