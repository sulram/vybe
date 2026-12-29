<img src="https://raw.githubusercontent.com/sulram/vybe/main/crates/vybe-cli/src/icon.png" alt="The mark of vybe: a V whose right arm is made of triangles" width="96" height="96">

# vybe

## Creative Coding Engine

**A few lines of Rust, a picture that moves.**

Draw with code, on the GPU. The same sketch opens in a window on macOS, Windows
and Linux, and in a browser, on a phone too.

![A cone of black and white rings that comes out of the page and leans to one side](https://raw.githubusercontent.com/sulram/vybe/main/docs/images/cone.png)

It is flat: 120 discs, one over the other, each a little behind the next
([`layers_cone`](https://github.com/sulram/vybe/blob/main/crates/vybe-sketch/examples/layers_cone.rs)):

```rust
use vybe::sketch::*;

fn main() {
    let discs = (0..120).map(|i| {
        let t = i as f32 / 120.0; // from the tip to the rim
        circle(0.015 + 1.35 * t)
            .gray((i % 2) as f32) // black, white, black…
            .wave(Wave {
                amp: 0.36 * (1.0 - t).powi(2), // the tip goes far, the rim stays
                x: 0.05,
                y: 0.10,
                phase: -0.9 * t, // each a little behind
                ..Default::default()
            })
    });
    layers(discs).show();
}
```

Shapes, feedback, layers, particles and video, on **wgpu**, inspired by Olivia
Jack's Hydra and Dimitre's Braid. Write a picture as a chain in Rust or as a
patch in a text file.

## Start

```toml
[dependencies]
vybe = { version = "0.0.6", features = ["sketch"] }
```

```rust
use vybe::sketch::*;

fn main() {
    circle(0.25).soft(1.0).hue(200.0).show();
}
```

The same program runs in a browser, on a phone too:

```sh
cargo install vybe-cli                     # the `vybe` command
rustup target add wasm32-unknown-unknown   # once

vybe run --web                             # compiles it and opens the page
vybe build --web --release --out site      # a folder for any server
```

While it loads, the page shows an icon, a bar and the megabytes that have come;
the icon, or the whole screen, may be your own
([what differs in a browser](https://github.com/sulram/vybe/blob/main/crates/vybe-window/README.md#in-a-browser)).

`vybe` is one name for a set of crates. Alone it is the core; each feature
brings a part, and what is off is neither fetched nor compiled:

| Feature | In the code | Crate | What |
|---|---|---|---|
| always | `vybe::device`, `pass`, `target`, `wgpu` | [`vybe-core`](https://crates.io/crates/vybe-core) | what a renderer on wgpu needs before it draws; no window, no loop |
| `window` | `vybe::window` | [`vybe-window`](https://crates.io/crates/vybe-window) | a window to draw in, the loop that keeps it drawn, and the screens a show covers |
| `sketch` | `vybe::sketch` | [`vybe-sketch`](https://crates.io/crates/vybe-sketch) | the chains and the `.vy` patches, with their window |
| `tweak` | `tune("reach", 0.3, 0.0..=1.0)` inside `live` | `vybe-sketch`, on `vybe-egui` | a slider over the running sketch for each value you name |
| `egui` | `vybe::egui` | [`vybe-egui`](https://crates.io/crates/vybe-egui) | interfaces: egui with a look, controls and windows of its own |
| `video` | `vybe::video` | [`vybe-video`](https://crates.io/crates/vybe-video) | video with sound; needs GStreamer on the machine |
| `io` | `vybe::io` | [`vybe-io`](https://crates.io/crates/vybe-io) | OSC, in and out; a projector's calibration on disk |

Each crate works by itself too: a library stands on `vybe-core`, a program
that wants the interface alone takes `vybe-egui`.

It is early: the API changes from one 0.0.x to the next, and cargo never moves
a project between them by itself. Rust 1.92 or newer.

## The patch

A work is a plain-text file: one line per node, wires by name, scenes and
transitions, one output.

```
held  = osc /key/space  debounce .05       # a gate: 0 or 1
t     = ramp held  up 2s  down .8s         # climbs while held

calm  = circle .25 grid 12 12  gray .4
storm = circle .07 soft 1  hue 330 drift 60  wave .32 .4hz .55hz
      | feedback decay .25 angle 1.4 scale .8

waiting : calm
charged : calm*(1-t) + storm*smooth(t) add
burst   : storm

waiting -> charged   held rise           cut
charged -> burst     t = 1               fade .6s
charged -> waiting   t = 0 & held off    cut
burst   -> waiting   held off            fade 1.5s
```

The same `vybe` command checks it, draws it and plays it:

```
vybe check  face.vy                                   # mistakes, before any GPU work
vybe render face.vy --at 0s,2s,4.5s --osc "/hands 1 @1s" --out frames/
vybe run    face.vy --key space=/hands                # a key stands in for the sensor;
                                                      # save the file and the window follows
vybe api                                              # the whole vocabulary
```

`render` uses a fixed clock and scripted inputs, so the same command gives the
same pixels.

**Video, with its sound.** `main = video clip.mov fit vol .8` plays a file through
GStreamer, and its volume follows the scene's fade. It needs GStreamer installed
(`brew install gstreamer`; on Debian / Raspberry Pi OS the `gstreamer1.0-*`
packages); without it, `cargo build -p vybe-cli --no-default-features` builds a
`vybe` that runs every patch that has no `video`. `cargo run -p vybe-video
--example probe -- clip.mov` tells you whether a file will play.

**Syntax highlighting** for `.vy` in VS Code (and anything that reads TextMate
grammars): `ln -s "$PWD/editors/vscode" ~/.vscode/extensions/vybe-vy`, then
reload the window. The grammar is generated from the engine's own vocabulary
(`vybe grammar`), so it can't fall behind the language.

## The chain

**A feedback loop, fed by its own geometry:**

```rust
use vybe::sketch::*;

circle(0.05)
    .soft(1.0)                              // a ball of light, not a disc
    .hue(Hue { base: 200.0, drift: 25.0 })  // color drifting around the wheel
    .wave(Wave::default())                  // a slow orbit
    .render()                               // geometry becomes a texture
    .feedback(Swirl { decay: 0.16, angle: 0.9, scale: 0.74 })
    .show();
```

**Layers of different types, the first in front:**

```rust
layers![
    particles(150_000).swirl(0.6).attract(mouse(), 0.5),   // sparks, in front
    circle(0.30).grid(16, 16).soft(0.9).hue(265.0),        // a field, behind
]
.show();
```

**Knobs you turn live.** Give a value a name and a range with `tune`, inside
`live`, and the feature `tweak` puts a slider for it over the running sketch:

![A panel with four sliders over a grid of dots that swells in the middle](https://raw.githubusercontent.com/sulram/vybe/main/docs/images/tune.png)

```rust
live(|| {
    particles(80_000)
        .swirl(tune("swirl", 0.25, 0.0..=1.0))
        .repel(mouse(), tune("repel", 0.7, 0.0..=2.0))
})
.show();
```

## Run the gallery

In a clone of [the repository](https://github.com/sulram/vybe), every sketch in
`crates/vybe-sketch/examples/` runs through Cargo:

```
cargo run --release -p vybe-sketch --example particles_river   # the picture above
cargo run -p vybe-sketch --example feedback              # a feedback loop fed by the chain itself
cargo run -p vybe-sketch --example dots                  # a grid of dots that swell near the mouse
cargo run -p vybe-sketch --example layers_over           # particles composited over a soft field
cargo run -p vybe-sketch --example particles --release   # 80k GPU particles, stirred by the mouse
cargo run --release -p vybe-sketch --example particles_millions   # four million, in a turbulent current
```

The rest, grouped by family: `dots{,_tune,_tune_xy}` · `feedback{,_trail}` ·
`particles{,_galaxy,_swarm,_rain,_millions}` · `layers_{over,blend,aurora}` ·
`rainbow{,_trails}` · `osc`. Any of them renders headless:
`VYBE_RENDER="at=2.5 size=500x500 out=frames" cargo run -p vybe-sketch --example feedback`. And any
of them opens in a browser: `cargo run -p vybe-cli -- run --web --release -p vybe-sketch --example particles_river`.

The patches live one per folder in `crates/vybe-sketch/examples/patches/`:

```
cargo run -p vybe-cli -- run crates/vybe-sketch/examples/patches/hello/hello.vy       # the smallest patch
cargo run -p vybe-cli -- run crates/vybe-sketch/examples/patches/trails/trails.vy     # `|` into feedback
cargo run -p vybe-cli -- run crates/vybe-sketch/examples/patches/stack/stack.vy       # + * add, and Scalars
cargo run -p vybe-cli -- run crates/vybe-sketch/examples/patches/scenes/scenes.vy     # scenes; hold SPACE
```

**For projection**, a patch says how big its picture is apart from the output, and
names its calibration: `out window 1920x1200  picture 1200x1200  keystone face.json`.
`vybe run` shows the picture at rest; a player of your own, built on
`vybe-sketch`, applies the four corners.

## More

- [ARCHITECTURE](docs/ARCHITECTURE.md): how the crates are cut, and the terms
- [PACKAGING](docs/PACKAGING.md): a program as an application, with GStreamer inside or not
- [ROADMAP](docs/ROADMAP.md): what comes next
- [CONTRIBUTING](CONTRIBUTING.md): commands and rules

## Licence

MIT or Apache-2.0, as you choose ([MIT](LICENSE-MIT), [Apache](LICENSE-APACHE)).
