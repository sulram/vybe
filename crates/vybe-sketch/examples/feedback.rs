//! A feedback loop fed by the chain itself: a soft circle is drawn into a
//! texture, and the loop turns and fades what it drew before.
//!
//! Run with:  cargo run --example feedback

use vybe_sketch::*;

fn main() {
    circle(0.05)
        .soft(1.0) // a ball of light, not a disc
        .hue(Hue {
            base: 200.0,
            drift: 25.0,
        }) // color sliding around the wheel
        .wave(Wave::default()) // the orbit, once a hack, now a knob
        .render() // the bridge: geometry -> texture
        .feedback(Swirl {
            decay: 0.16, // fraction of the trail surviving per second → the memory
            angle: 0.9,  // radians per second → the swirl's spin
            scale: 0.74, // zoom per second (<1 = spirals outward)
        })
        .show();
}
