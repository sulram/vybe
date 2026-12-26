//! A grid of dots that swell near the mouse: one circle, repeated by the GPU,
//! with the pointer as the source of its growth.
//!
//! Run with:  cargo run --example dots

use vybe_sketch::*;

fn main() {
    // circle() births a Shape (the geometry-signal); grid() scatters it as GPU
    // instances (one draw call); grow() hangs the mouse falloff; show() runs.
    circle(0.3) // radius: 30% of a grid cell
        .grid(32, 32) // 32×32 instances
        .grow(
            mouse(),
            Falloff {
                min: 0.05,  // full effect inside 5% of the screen
                max: 0.30,  // fades to nothing at 30% of the screen
                scale: 3.0, // radius multiplier at the epicenter (<1.0 shrinks)
            },
        )
        .show();
}
