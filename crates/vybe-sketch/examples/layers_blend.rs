//! Blend modes mixed per layer. Each layer is bound to a name, then stacked,
//! the first in front:
//!   - `spark`: a crisp disc over everything, the default, hiding what it covers;
//!   - `swarm`: a galaxy of sparks whose light adds onto what is behind;
//!   - `field`: a deep-blue floor at the back.
//!
//! Only the layer that differs from the default names a blend. A blend for the
//! whole stack is `.blend()` on it (see `layers_aurora`).
//!
//! Run with:  cargo run --example layers_blend

use vybe_sketch::*;

fn main() {
    let field = circle(0.30).grid(14, 14).soft(0.9).hue(Hue {
        base: 220.0,
        drift: 0.0,
    });

    let swarm = particles(150_000)
        .swirl(0.7) // an ambient galaxy spin…
        .attract(mouse(), 0.7); // …gathering toward the cursor

    let spark = circle(0.18)
        .soft(0.0) // crisp and opaque, so `over` cleanly covers
        .hue(Hue {
            base: 35.0,
            drift: 0.0,
        })
        .wave(Wave {
            amp: 0.33,
            x: 0.06,
            y: 0.05,
            ..Default::default()
        });

    layers![
        spark,                   // top — default (over): the disc covers what it crosses
        swarm.blend(Blend::Add), // middle — add: the galaxy's light glows onto the floor
        field,                   // back — default (over; on black = itself)
    ]
    .show();
}
