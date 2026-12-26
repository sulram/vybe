# vybe-sketch

Creative coding in a few lines: chains of shapes, feedback, layers and particles, and the `.vy` patch language.

![A river of blue, violet and pink light, flowing around two dark stones](https://raw.githubusercontent.com/sulram/vybe/main/docs/images/river.jpg)

That is [`particles_river`](https://github.com/sulram/vybe/blob/main/crates/vybe-sketch/examples/particles_river.rs): three clouds of particles, two stones, and one loop that remembers.

## A sketch

```rust,no_run
use vybe_sketch::*;

fn main() {
    circle(0.05)
        .soft(1.0)                  // a ball of light, not a disc
        .wave(Wave::default())      // a slow orbit
        .render()                   // the shape becomes a picture...
        .feedback(Swirl { decay: 0.16, angle: 0.9, scale: 0.74 }) // ...that remembers itself
        .show();                    // in a window
}
```

The middle of the picture is `(0, 0)`, y grows upwards, and the shorter side of the window is 1.

## Knobs you turn while it runs

Give a value a name and a range with `tune`, inside `live`:

```rust,no_run
use vybe_sketch::*;

fn main() {
    live(|| {
        circle(0.3).grid(32, 32).grow(
            (tune("x", 0.0, -0.5..=0.5), tune("y", 0.0, -0.5..=0.5)),
            Falloff {
                min: 0.02,
                max: tune("reach", 0.35, 0.0..=0.8),
                scale: tune("burst", 3.5, 0.0..=6.0),
            },
        )
    })
    .show();
}
```

With the feature `tweak`, each one is a slider over the sketch, and an arrow takes it back to where the code put it. Without the feature, `tune` is the value you wrote.

![A panel with four sliders over a grid of dots that swells in the middle](https://raw.githubusercontent.com/sulram/vybe/main/docs/images/tune.png)

## A patch

The same picture as plain text, one line per node:

```text
comet = circle .05 soft 1  hue 190 drift 25  wave .3 .16hz .21hz
      | feedback decay .16 angle .9 scale .74
```

From Rust, it plays in the same window:

```rust,no_run
use std::path::Path;
use vybe_sketch::patch::{self, Player};

let text = std::fs::read_to_string("comet.vy").unwrap();
let patch = patch::parse(&text).unwrap();
Player::new(patch, Path::new(".")).stage().show();
```

The `vybe` command of [the repository](https://github.com/sulram/vybe) checks a patch, plays it and follows the file as you save.

## A picture with no window

`VYBE_RENDER="at=2.5 size=1200x600 out=frames" cargo run` writes PNGs instead of opening a window: a fixed clock, the same pixels each time.

Part of [vybe](https://github.com/sulram/vybe), which brings it by feature too. MIT or Apache-2.0, as you choose.
