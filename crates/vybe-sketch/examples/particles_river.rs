//! A river of light around two stones.
//!
//! Three clouds share one frame, each with its colour and its own wind;
//! `repel` opens the stones, and one feedback loop over the whole stack turns
//! every particle into a line. Two rules at once: a cloud composes, and a
//! cloud feeds a loop, like any other world.
//!
//! Run with:  cargo run --example particles_river --release

use vybe_sketch::*;

fn main() {
    let river = [(195.0, 0.6), (265.0, 0.5), (335.0, 0.4)].map(|(hue, wind)| {
        particles(3_000)
            .gravity(wind, 0.0) // downstream, to the right
            .repel((-0.35, 0.06), 0.7) // the first stone…
            .repel((0.35, -0.08), 0.6) // …and the second
            .hue(hue)
    });
    layers(river)
        .blend(Blend::Add) // colours meet as light
        .render()
        .feedback(Swirl {
            decay: 0.12, // each particle leaves its path behind
            angle: 0.0,
            scale: 1.0,
        })
        .show();
}
