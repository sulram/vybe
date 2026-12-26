//! A circle follows the mouse, and the feedback keeps its path.
//!
//! `.render()` turns geometry into a texture signal; the links after it work
//! on that texture.
//!
//! Run with:  cargo run --example feedback_trail

use vybe_sketch::*;

fn main() {
    circle(0.04)
        .soft(0.8) // a ball of light, not a disc
        .hue(Hue {
            base: 0.0,
            drift: 60.0,
        }) // the trail cycles the color wheel
        .at(mouse()) // input as a signal, plugged in
        .render() // the bridge: geometry -> texture
        .feedback(Swirl {
            decay: 0.02, // fraction surviving per second → a short comet tail
            angle: 0.12, // a faint spin on the trail, per second
            scale: 0.94, // and a slow outward drift, per second
        })
        .show();
}
