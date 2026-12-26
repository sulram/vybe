//! Four million particles in a turbulent current, parted by the mouse.
//!
//! `flow` folds the cloud into filaments, as smoke does. A cloud this large asks
//! for fine, faint points: `size` and `alpha` turn the glow of a few thousand
//! into dust.
//!
//! Run with:  cargo run --example particles_millions --release

use vybe_sketch::*;

fn main() {
    live(|| {
        particles(4_000_000)
            .size(0.0011)
            .alpha(tune("alpha", 0.05, 0.0..=0.3))
            .hue(28.0)
            .flow(
                tune("flow", 0.12, 0.0..=0.5),
                tune("scale", 0.3, 0.05..=1.0),
            )
            .repel(mouse(), tune("repel", 0.4, 0.0..=2.0))
    })
    .show();
}
