# vybe-sketch

Creative coding in a few lines: chains of shapes, feedback, layers and particles in Rust, and `.vy`, a small language for a piece with scenes and sensors.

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

A sketch in Rust is one picture. A patch is a whole piece in a text file: the pictures, the scenes they make, and what moves from one scene to the next. This one waits as a quiet grid, and bursts while the space bar is held:

```text
held  = osc /key/space  debounce .05       # a sensor, or here the space bar

calm  = circle .25 grid 12 12  gray .4
storm = circle .07 soft 1  hue 330 drift 60  wave .32 .4hz .55hz
      | feedback decay .25 angle 1.4 scale .8

waiting : calm
burst   : storm

waiting -> burst     held rise           fade .6s
burst   -> waiting   held off            fade 1.5s
```

One line per node, wires by name. An input is an OSC address, and the keys and the mouse arrive as addresses too, so a sensor takes the place of the space bar with no change to the picture.

The `vybe` command, in [the repository](https://github.com/sulram/vybe), works on the file:

| Command | What |
|---|---|
| `vybe run touch.vy` | plays it in a window, and follows the file as you save |
| `vybe check touch.vy` | finds the mistakes, and says how to fix each one |
| `vybe render touch.vy --at 0s,2s --osc "/key/space 1 @1s" --out frames/` | writes PNGs, with the inputs you script |
| `vybe api` | prints the whole vocabulary |

[More patches](https://github.com/sulram/vybe/tree/main/crates/vybe-sketch/examples/patches), from the smallest to a projection, and [the colours of `.vy` in VS Code](https://github.com/sulram/vybe/tree/main/editors/vscode).

A program in Rust plays it too:

```rust,no_run
use std::path::Path;
use vybe_sketch::patch::{self, Player};

let text = std::fs::read_to_string("touch.vy").unwrap();
let patch = patch::parse(&text).unwrap();
Player::new(patch, Path::new(".")).stage().show();
```

## A picture with no window

`VYBE_RENDER="at=2.5 size=1200x600 out=frames" cargo run` writes PNGs instead of opening a window: a fixed clock, the same pixels each time.

Part of [vybe](https://github.com/sulram/vybe), which brings it by feature too. MIT or Apache-2.0, as you choose.
