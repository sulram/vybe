//! *Over*, the default of a stack: a galaxy of white sparks swirls over a soft
//! violet field and gathers toward the mouse. Where the swarm is dense it
//! covers the field; where it thins, the field shows. The first item is in front.
//!
//! With `.blend(Blend::Add)` on the stack the sparks add their light to the
//! field (`layers_aurora` does that; `layers_blend` mixes modes per layer).
//!
//! The layers are a `Shape` and a `Particles`, so they go in the `layers![..]`
//! macro, which converts each one; an array `[..]` holds a single type.
//!
//! Run with:  cargo run --example layers_over

use vybe_sketch::*;

fn main() {
    // Listed top first: the swarm in front, the field behind.
    layers![
        // A galaxy of white sparks, swirling and gathering to the cursor.
        particles(150_000).swirl(0.6).attract(mouse(), 0.5),
        // The night: a soft violet field, laid on black.
        circle(0.30).grid(16, 16).soft(0.9).hue(Hue {
            base: 265.0,
            drift: 0.0
        }),
    ]
    .show();
}
