# vybe-sketch

Creative coding in a few lines: chains of shapes, feedback, layers and particles, and the `.vy` patch language.

```rust,no_run
use vybe_sketch::*;

fn main() {
    circle(0.05)
        .soft(1.0)
        .wave(Wave::default())
        .render()
        .feedback(Swirl { decay: 0.16, angle: 0.9, scale: 0.74 })
        .show();
}
```

The feature `tweak` draws a slider for each value named with `tune`.

Part of [vybe](https://github.com/sulram/vybe), which brings it by feature too. MIT or Apache-2.0, as you choose.
