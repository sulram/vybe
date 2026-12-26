# ROADMAP.md — what we intend to build next

The living backlog: the features we *want*, as checkboxes. The forward-looking
counterpart to [DECISIONS.md](DECISIONS.md) (what we already decided). Nothing
here is a commitment — items get reordered, reshaped, or dropped as we learn.

**How to read it.** A checkbox is a *wish*, not a spec. Per the project's law
(Golden Rule #2), a feature only truly enters when a **kata pulls it** — a
concrete visual we want to make. So most items name the sketch that would pull
them. Checking a box means: the kata shipped, the capability is in, the lesson
is logged in DECISIONS.md.

**How to change it.** Freely. Add a wish the moment it occurs to you; move the
order when priorities shift; strike an item we've decided against (and log the
why in DECISIONS.md). Keeping this file honest is part of the work — an
abandoned roadmap lies.

---

## Now — 0.0.2: "the patch runs on a laptop"

The thesis shifted (DECISIONS 2026-09-20): **the patch is the product.** The
pulling kata is a projected cube installation; this section follows the order
of the 0.0.2 design brief. Acceptance: `vybe render map-show.vy --osc
"/hands 1 @1s"` shows idle → touch → play on a Mac, no Pi, no GStreamer — **met**
(`examples/patches/map-show/`).

### Pick up here (agreed order, 2026-09-20)

1. **`vybe check --scenario`** — 60 s of behaviour in a blink, no GPU
   (`Player::advance` already runs that way in the tests): scenes visited,
   dwell time, stuck fades. Catches what a PNG can't show. Cheap; do it first.
2. **`text` + `Draw`/`canvas()` + `rust <name>` leaves** — the biggest one.
   Unlocks the remote's status line (it lives in the window title today), labels
   on the calibration grid, the loading ring. **Open decision, the artist's:**
   the embedded font — a free mono (JetBrains Mono / IBM Plex Mono, ~100–300 KB
   in the crate) or a dependency-free 5×7 bitmap font.
3. **Installation leftovers** — which monitor goes fullscreen; the audio device
   per video (a USB DAC per face); a transition's one-shot sound.
4. **Housekeeping** — split `gpu.rs`, `vybe fmt`, a persistent `Param`.
5. **The player, packaged** (the "TouchPlayer" of vybe) — see below.

The detailed items follow.

- [x] `vybe render`: headless, fixed `Clock`, scripted inputs (`--osc`), PNG out;
      identical across runs. Also `VYBE_RENDER=…` on any `.rs` example.
- [x] GPU core as one keyed node list (replaces `Passes` + `Layer`); **key =
      identity** — state survives re-description, a wire is one node.
- [x] `Gate`, `Ramp`, `Fader` as std-only objects, unit-tested; time semantics
      decided (edges vs levels; transitions fire on *becoming* true).
- [x] Scalars in the patch: `osc /addr`, `osc hz amp`, `ramp`, `( expr )`,
      `smooth()`; plug into any number socket.
- [x] `.vy` parser (hand-written) + checker + `vybe run` + `vybe api`; the
      vocabulary as data. Fixture: the brief's cube face parses whole.
- [x] Scenes + transitions on `Fader`; crossfade = additive dissolve.
- [x] `frames` from PNG (in-memory textures), played, looped, or scrubbed (`@`).
- [x] New forms in both dialects: `rect`, `line`; `stroke`, `gray`, `alpha`.
- [x] Keystone: the present pass is the warp; `keystone` crate (file, atomic
      save); OSC protocol both ends (`vybe-remote`); **two windows on one Mac**.
- [x] Keyboard + mouse as `Inputs`; `Binding` seam; `arrows_nudge`,
      `mouse_drag`, `.on(Key)`, `key_cycle`. `live()` returns a `Stage`.
- [x] Kata pairs `.rs`/`.vy` byte-identical (`crates/vybe-sketch/tests/pairs.rs`, `--ignored`: GPU).
- [x] `.vy` syntax highlighting (`editors/vscode/`): a TextMate grammar
      *generated* from the vocabulary (`vybe grammar`); a test fails when the
      checked-in file is stale. `scripts/face-and-remote.sh` runs both windows.
- [x] **The picture has its own size** (`out … picture WxH`): renders at that
      size, rests contained, and the keystone maps *its* corners (within a pixel,
      measured). The remote learns any face's shape over OSC — `map-cube`
      (square) and `map-screen` (16:9) are one tool. DECISIONS 2026-09-20 (2nd).
- [x] Fullscreen from the remote (`F` → `/stage/fullscreen`), saved with the
      mapping so a face opens that way; `vybe run --fullscreen`; Escape leaves;
      a fixed picture's output letterboxes instead of stretching.
- [ ] Choose WHICH monitor goes fullscreen (today: the one the window is on).
- [ ] Un-project the mouse through the warp (only matters for a warped,
      mouse-driven picture — none exists yet).
- [ ] A `grid` that fills a non-square picture (today it spans the unit square;
      `map-screen` draws its test pattern from lines instead).
- [ ] `Draw` + `canvas()` + `rust <name>` leaves; `text` (one embedded mono
      font), `polygon`, `arc`. Kata: `canvas_ring` (the loading ring). Until
      then the remote's status line lives in its window title.
- [ ] `Scalar` in the Rust sugar (`tune()` returns one) — the sugar then builds a
      `Patch`, and `Recipe::to_vy()` prints any chain as a patch.
- [ ] `vybe check --scenario hands.toml`: 60 s of behaviour in a blink
      (`Player::advance` already runs GPU-free) — scenes visited, dwell, stuck
      fades. State bugs are invisible in a PNG and obvious here.
- [x] Hot reload: `vybe run` follows the file as it is saved. State carries over
      **by name** on both sides — GPU nodes (key = identity) and the player's
      objects: a ramp keeps its value (with the new timing), a sequence its
      playhead, the showing scene stays. A save that doesn't parse or check
      prints its findings and the last good patch plays on. Editing a condition
      never fires it.
- [ ] `vybe fmt` (canonical spacing, so patches diff cleanly); `vybe set`.
- [ ] `Param`: a `tune` that persists (TOML) and is addressable as
      `/param/<name>` (incoming is handled; persistence + announce are not).
- [ ] `| feedback` over a composition (today: one shape), when a patch pulls it.
- [ ] Pixel-pair CI needs a GPU runner (or lavapipe); today the pairs run locally.
- [ ] Split `gpu.rs` (2 k lines — the core's biggest file): `gpu/points.rs` is a
      clean cut. LLM-sized is a rule, not a wish.
- [ ] Colour: `gray .5` is *linear* .5 (≈ 74 % on screen). Decide whether paint
      knobs should be perceptual before a calibration pattern depends on it.

## The player, packaged — open a `.vy` like a document

`vybe` already *is* the player: a `.vy` needs no compiler (measured 2026-09-20:
the release binary is 7.4 MB and, built without video, links against nothing
but the OS — copy it to another machine and run). What is missing is the last
metre, smallest first:

- [ ] **`vybe show.vy`** — `run` becomes the *default*, not removed. Rule: the
      first argument is a command if it names one (`run render check api
      grammar`); otherwise, an existing file or a `*.vy` is an implicit `run`.
      (A patch literally named `check` needs `vybe run check`.) The flags must
      work in both spellings — one shared clap args struct, and a test that
      `vybe x.vy --fullscreen --key space=/hands` equals the `run` form. Explicit
      `run` stays for scripts and systemd units. Prerequisite for the next item:
      an OS opens a document by passing its path as the first argument.
- [ ] **A macOS `.app`** with the `.vy` file association (`Info.plist`, icon;
      `cargo-bundle` or by hand): double-click a patch and it plays. ~half a day.
- [ ] **GStreamer inside the `.app`** — the only hard part of "all in one":
      ~100–200 MB of dylibs and plugins to copy and re-path
      (`install_name_tool`), `GST_PLUGIN_PATH` set at start-up. Do it when there
      is someone to hand the app to who won't `brew install`; not before.
- [ ] On the Pi none of that applies: `apt install` GStreamer, copy the binary,
      a systemd unit running `vybe run show.vy --fullscreen`.

**`.rs` will never open on the fly** — Rust is compiled. `vybe run sketch.rs`
could shell out to cargo (needs the toolchain on the machine; first build ~1
min), which is a convenience, not a player. That is the reason the patch exists:
the `.vy` is the format that needs no compiler, and Rust is for what a patch
can't say, compiled *into* the player as `rust <name>` leaves (TouchDesigner's
`.toe` vs. a custom C++ operator). An example is already a standalone
executable: `cargo build --release --example feedback` →
`target/release/examples/feedback` (12 MB, OS frameworks only); one binary per
OS/architecture, so for the Pi build there or use `cross`.

## Next — "the patch runs on the wall"

- [ ] `vybe-stage-drm`: KMS/GBM shell, no window (`out kms` stops falling back).
      Spike wgpu-on-KMS in `examples/` first — the brief's risk #1.
- [x] `vybe-video`, pulled forward into 0.0.2 by a real clip: `video` plays
      **with its sound** through GStreamer behind the `Clip`/`Decoder` seam —
      hardware decode, sync kept by GStreamer, volume following the scene's
      fade, one texture per clip, deterministic headless. DECISIONS 2026-09-20.
- [ ] On the Pi: verify `v4l2h265dec` is picked; DMA-BUF import behind a feature
      (zero-copy), NV12 CPU-copy as the fallback it is today.
- [ ] Choose the audio device per video (a USB DAC per face → a directional
      speaker); a transition's one-shot sound (`… cut confirma.wav`).
- [ ] Scrub a video with `@` (seek on a paused pipeline) if a work pulls it.
- [ ] **Expressions in conditions + timers** — transitions read what Scalars
      already compose (`when /sensor/near > 0.6 & idle > 30`); `idle` source,
      `after` condition. Installation art's most-said sentence ("after 30 s
      idle, go to attract") becomes one line. Kata: the presence piece / the
      attract loop — the cube's sensor scenes pull it anyway. First of the
      language's growth order (VISION, "The language").
- [ ] **Counters and latches** — `count`, `toggle`, `hold`: three more
      std-only objects in the Gate/Ramp/Fader family. "Every third touch",
      "stay until reset", "remember it happened". Kata: a wall that fills one
      cell per visitor. Edges, not levels: editing a condition never fires it.
- [ ] **OSC out** — `send /light/dim 0.8`: a patch that conducts other gear
      (a DMX bridge, a sound box, the cube's other faces). A node like any
      other: it exists, has an input, fires on edges. Kata: two faces
      answering each other across the room.
- [ ] `vybe-io` GPIO / I2C — a sensor is an address (`/sensor/near`), a button
      is `/button/1`: indistinguishable from OSC, bindable by the same words.
      The device's whole point.
- [ ] mDNS `_vybe._tcp` discovery; the remote cycles faces (Alt ↑↓); MJPEG preview.
- [ ] ASTC cache for `frames()` (~1 MB/frame instead of 9).
- [ ] Half-resolution feedback as an option (fill rate on VideoCore VII).
- [ ] The cube on four Pi 5 units.

Consciously deferred: TS/Lua dialects (the Tier-2 decision picks one), WASM
(vybe-flow's third backend, off the critical path — DECISIONS 2026-09-29),
`async` scripting, ternaries in the grammar, mesh warp, HAP (no S3TC on
VideoCore — do not revisit). The node-graph UI graduated from deferred to a
plan: **vybe-flow**, below.

## Then — the device: `vybe-host` (after the wall is proven)

vybe as an appliance (VISION, "The device"): the host is a supervisor, a
project is a folder, the default is a pointer, three tiers of work, and the
device never runs rustc (DECISIONS 2026-09-29). Waits behind the wall kata —
the host grows around a player that already survives a venue.

- [ ] `vybe-host` daemon: registry (the folders it can see), runs the default
      project at power-on, supervises player/apps as child processes — a
      crash restarts or falls back to the default, never to black.
- [ ] The API, smallest first: **status** (the remote already asks some over
      OSC) → **media upload/download** (the checker validates before going
      live) → **playlist** (a playlist is a patch — nothing new in the
      player) → **switch / startup** (move the pointer) → **calibration**
      (the keystone remote becomes one more client).
- [ ] The appliance image: boot-to-show (host → default project, no desktop
      in the path), read-only rootfs (projects on a data partition),
      watchdog (a hung process reboots into the default show), atomic
      updates (new binary/project lands beside the old; the pointer flips;
      a bad flip flips back).
- [ ] The Tier-2 script language: Lua via `mlua` or WASM guests (wasmtime)?
      Decide when the first interactive work pulls it. The words are data,
      so the binding builds the same recipes from the same table.
- [ ] Open: one host per box with OSC between them, or one conducting the
      cube's four? Host self-update (apt, image, or self-swap under the
      atomic rule)? Web panel served by the host or a remote that grew up?

## vybe-flow — the editor (Tauri; rehearses beside the device)

The graph as a view of the patch (VISION, "The editor"): engine native behind
Tauri commands, palette generated from the vocabulary, JIT = hot reload with a
string for a file. Settled: the text view is the truth; layout in a sidecar
beside the `.vy`, never in the patch (DECISIONS 2026-09-29).

- [ ] **1 · The shell spike** — Tauri + one hardcoded patch on a native stage
      window (the shell that exists; the `face-and-remote.sh` topology
      formalized). The risk is small and mostly packaging; a day answers it.
- [ ] **2 · `load_patch` + a textarea** — a bare live-coding pane: edit the
      `.vy`, watch the stage, check errors inline (they cross to JS and
      underline the line). Honest note: close to what `vybe run` + any
      editor already gives — its value is the packaging and the error UI;
      the editor's real new value starts at step 3.
- [ ] **3 · The graph on top** — GraphAPI + the generated palette,
      serializing into the same text; two socket types (chains, scalars);
      feedback drawn as a node, never a back-edge. Graph → patch first;
      patch → graph is v2. The textarea never goes away — it becomes the
      patch view.
- [ ] **4 · Polish** — sliders from `tune`, the preview pane (readback vs
      shared texture: measured, not guessed), patch → graph round-trip, the
      `.vy` file association, GStreamer in the bundle.
- [ ] Open: fork tekne-flow's UI shell or lift the patterns into a fresh lean
      app? (The graph semantics differ enough that fresh may cost less than
      un-teaching the old one its streams.)
- [ ] **Open — Tauri or a VS Code extension as the first shell?** The nagging
      doubt: VS Code may already offer steps 1–3 for free. Its Custom Editor
      API *enforces* "the text is the truth" (the `.vy` `TextDocument` is the
      source, the graph a webview over it; undo/git/text pane built in);
      `load_patch` is a file save (`vybe run` already watches); `set_tune` /
      `set_input` / `status` already have a wire (the `vybe-remote` OSC
      protocol, spoken from the extension host); check errors land in the
      Diagnostics API beside the existing `.vy` grammar. What VS Code cannot
      be: the packaged `.app` an artist double-clicks, or the editor served
      by the device — those stay Tauri/host stories (step 4 and HOST-era,
      already gated on "someone to hand it to"). Not either/or — the Svelte
      frontend stays shell-agnostic and VS Code would be one more backend.
      Risk to weigh: an extension makes it easy to never do the packaging
      work. Decide at the shell spike; log the call in DECISIONS.

---

## Before 0.0.2 — the trial by fire

Two things stand between us and "the best creative-coding library in the
world": the temporal model must be honest, and the third signal type
(point cloud) must be born. The rest is polish.

### 1 · Fix the temporal model (correctness debt)

The engine promises `Wave.x` in "cycles per second" and `Hue.drift` in
"degrees per second" — but `time = frame / 60.0` ([gpu.rs]) couples animation
to frame count, so on 120/144 Hz everything runs fast, under load it drags.
The labels lie today. This corrupts every future time-based kata; clear it
first.

- [x] Add a wall-clock `time` (seconds) and per-frame `dt` (delta seconds) to
      the frame uniform block.
- [x] Source them from `std::time::Instant`, behind a tiny `Clock` seam so
      Phase 2 (WASM) can swap it — `Instant::now()` panics on
      `wasm32-unknown-unknown`; the seam is the escape hatch.
- [x] `Wave` and `Hue.drift` read real seconds → their "per second" labels
      become true with no knob change.
- [x] Feedback `Swirl` moves from **per-frame** to **per-second**: apply
      `decay^dt`, `angle * dt`, `scale^dt` each frame. Retune the defaults to
      preserve the current look; update the docs.
- [x] Update [GLOSSARY.md](GLOSSARY.md) (Swirl now per-second) and log the
      decision.

### 2 · Quick wins (independent, cheap, do alongside)

- [x] `mouse()` returns to rest on `CursorLeft` (today it freezes at the last
      position off-window). Reset to far-away, the existing rest convention.
- [x] Fix the 2 clippy lints (`-D warnings` clean).
- [ ] Decide rustfmt governance: run `cargo fmt` on `src/`, and consciously
      choose whether it rules the hand-aligned `examples/` too.

### 3 · Open the point-cloud signal type (the new phase)

The third signal type, alongside texture and geometry. A `Points` is a
`Signal` whose payload is a GPU **buffer** of particles — simulated in a
compute shader, drawn instanced. The chain stays singular; the payload is new.
The north star: **one million+ particles**, script touching only parameters,
never per-element data (the README's anti-bottleneck section, literal).

Decisions baked in (change consciously): **storage buffers + compute**, not
the WebGL-era position-texture hack — we're WebGPU-native and get to skip that
debt (like instancing from day 1). Build the substrate first; fluid and
voronoi are the same substrate with one piece swapped.

**Substrate — `examples/particles.rs`** (the kata that pulls the whole tier):
- [x] `Points` signal: a storage buffer of `Particle { pos, vel }`.
- [x] Seed/emit: deterministic hash-seeded positions + drift (no `rand` dep).
- [x] Compute step: `pos += (vel + field) * dt`, on the GPU each frame.
- [x] Instanced draw reading the buffer by instance index (own soft-dot
      fragment for now; SDF-circle sharing waits for the prelude, below).
- [x] Script sets only the count; data never crosses the CPU boundary.

**Fluid — `examples/flow.rs`** (substrate + one force):
- [ ] Curl-noise flow field as a force building block → "fluid-like" motion.
      (Real SPH — neighbour search, spatial hashing — waits for a sketch that
      truly needs it; curl-noise is the minimum that gives the look.)

**Voronoi — `examples/voronoi.rs`** (the two-bridge kata):
- [ ] Walking dots are the seeds; the diagram is a fullscreen pass that reads
      the seed buffer — a **points → texture** bridge, the `.render()` idea in
      a new type.
- [ ] Brute-force nearest-seed for N ≤ hundreds; note jump-flood (JFA) as the
      path to the million-seed diagram (a chain of fullscreen passes).

**Cross-cutting for this phase:**
- [ ] First shared **WGSL prelude**: extract the circle SDF (and later noise)
      when the second shader needs it — building blocks are *functions*, not
      pipelines (the geometry-world composition model). Compose via string
      concat until WGSL `#include` matures.
- [ ] Keep `shape.wgsl` as the geometry renderer — do **not** absorb particles
      into it. Scale comes from the signal-type boundary, not one megashader.

---

## Later — deferred wishes (logged, not urgent)

### The gallery, curated

- [ ] **Few examples, each one beautiful.** Today there are sixteen sketches and
      seven patches, and many exist to exercise one feature. The bar is Dimitre's
      Braid: every example is a picture worth keeping. Look at them side by side,
      keep the best, raise the ones that nearly get there (colour, framing, a
      trail), and drop the rest. A first cut to argue with: `particles_river`,
      `layers_aurora`, `rainbow_trails`, `particles_swarm` with colour and a
      trail, `dots_tune_xy`; and `hello`, `trails`, `scenes`, `map-show`. What
      only a dropped example teaches moves to the docs first.
- [ ] **The patches live with their language:** `examples/patches/` moves to
      `crates/vybe-sketch/examples/patches/`, beside the sketches, since the
      `.vy` parser and player are in `vybe-sketch`. The same change updates the
      README, AGENTS.md, `.gitignore` and `make-media.sh`, and keeps the
      patches' media out of the published crate.

Each waits for the kata that pulls it (Golden Rule #2).

- [ ] **Subpatches (`include`)** — a named sub-graph used as a node: the
      venue's attract loop, the house color field, the standard fade. State
      identity still by name, scoped by the include's name. Kata: two works
      sharing one attract loop — the tenth work on the box pulls it.
- [ ] **Playlists and folders** — `video`/`frames` over a folder with order,
      duration, per-item `vol`; the words should make a *good* playlist a
      short patch. Kata: the signage loop — three clips and a holding card,
      forever.
- [ ] **`image`** — a peer of `video` and `frames`; the gap nobody notices
      until the signage loop's holding card is a PNG.
- [ ] **MIDI** — one more address family (`/midi/cc/21`); every controller in
      a booth speaks it. Kata: the remote's knobs grew up.
- [ ] **Templates** — `vybe new --from media-player` prints the canonical
      patch; the vocabulary teaching itself — the example is the
      documentation.
- [ ] `tune` lifecycle: mark-and-sweep orphaned knobs + reconcile ranges when a
      `live()` tree changes (Codex finding #3; latent until a sketch makes
      `tune()` calls conditional).
- [ ] Position source variants: `touch(0)`, an oscillator-position — the third
      `Source` plug for `at`/`grow`.
- [ ] `scatter(n)` — random placement, when a sketch pulls randomness (may
      subsume `grid` as sugar over `scatter(Grid { .. })`).
- [x] `layers()` composites mixed worlds — feedback on one layer, plain geometry
      on another (pulled by `layers_aurora`; additive default). See DECISIONS 2026-07-07.
- [x] `layers().blend(..)` — *select* the blend mode on the compositing seam
      (`Over` alpha, `Add` glow; pulled by `layers_over`). An enum, not a string — the
      Rust dialect stays type-safe; scripting dialects can map strings onto it
      later. `screen`/`multiply` wait for a sketch that needs them.
- [x] Per-layer blend: `world.blend(Blend::Add)` sets one layer's mode (the
      stack `.blend()` is the default it falls back to), so a stack can mix
      modes — add on one layer, over on the next (pulled by `layers_blend`).
- [x] `Over` becomes the stack default (was `Add`) — a bare stack composites
      like a layers panel, top item in front; glow is a spelled choice
      (`.blend(Blend::Add)`, see `layers_aurora`). Also makes the cheap all-geometry
      path exact, not approximate. See DECISIONS 2026-07-08.
- [ ] **Everything composes and feedbacks** (the rule, DECISIONS 2026-07-08).
      Two debts to close for the point cloud:
  - [x] Particles as a composited layer — a `particles(..)` world in `layers()`,
        blended add/over like any other (pulled by `layers_over`/`blend`). Extracted a
        reusable `PointsPass` (compute step + draw) that targets the screen or a
        layer's texture; `Layer` widened to a `World` sum (`Signal` | `Particles`).
  - [x] Live-tune a particle layer — closed for free by the keyed node list
        (0.0.2): a re-described composite keeps every node whose key and kind
        survive, so the cloud keeps its positions.
  - [x] Particles into `.feedback()` — `particles(..).render()`, and a stack
        with a cloud in it, source a loop (pulled by `particles_river`).
- [x] Particle colour: `particles(..).hue(..)`, the same knob as a shape's; an
      unpainted cloud is white (pulled by `particles_river`).
- [x] SDF shape library, first step: `rect` (and `line`, a rect laid along two
      points) selected by index inside `shape.wgsl`; outlines via `stroke`.
      Pulled by the calibration grid. `star`, `arc`, `polygon` wait their turn.
- [x] First tests: pure logic that deserves them. (0.0.2: 67 across the
      workspace — objects, parser, checker, player, warp math, OSC, protocol.)
- [ ] Texture-world effects as chained passes: `bloom`, `kaleid`, `blur` — the
      Hydra lineage, each a fullscreen pass (the texture-world composition
      model).
- [ ] Live particle knobs: expose count / density / field strength via `tune()`
      so the cloud calibrates by slider (`Particles` is already a `Chain`, so
      `live(|| particles(..))` works). Note the split: `count` is *structural*
      (a change rebuilds the buffer through `set_recipe` — already supported,
      just heavier), while density/brightness/field are shader constants today
      and must first become uniforms before they're tunable.

### Imported from tekne-flow (the language, not the editor)

The proven ideas from the tekne-flow prototype worth growing into vybe, under
the vibe-coding-first direction (see DECISIONS 2026-07-06). Each waits for a kata
that a real piece pulls — do NOT bulk-build them.

- [ ] **Columnar `Stream`/context** — evolve `Signal`/`Stroke` toward per-element
      attribute *columns* (`x, y, index, t, scale, noise…`) in SoA. Maps 1:1 to a
      GPU storage buffer (the particle buffer is the first de-facto ColumnStore).
      Turns baked structs (`Falloff`) into composable chains. The big one.
- [ ] **Normalized `t` (0→1)** as a first-class column — the natural handle for
      "color/scale by position along the set" (LLM-addressable).
- [ ] **Late-binding style** — color/size drivable by any context column
      (`hue(by("t"))`, a gradient over `t`), resolved at render, not baked scalars.
- [ ] **Composable value vocabulary** — `distance`, `map` (remap range), `noise`,
      `sin/cos`, `modulo`, `instance` (points × shape); generators stay pure,
      transforms are dedicated steps. Orthogonal, LLM-legible verbs are the product.
- [ ] **Reprioritized by vibe-coding:** the **TS/JS sugar dialect + WASM** (Phase 2)
      rises — LLMs are most fluent in TS/JS and vibe-coding a web tool wants the
      browser. *(2026-09-29: rebalanced again — the node-graph front-end
      returned as **vybe-flow**, but as a view of the patch, and WASM moved
      off the critical path behind Tauri. DECISIONS 2026-09-29.)*

---

## Shipped — the gallery so far

The katas that already pulled their features (the proof it sings).

- [x] `feedback` — the signal-texture + feedback loop (Phase 0).
- [x] `dots` — geometry, instancing, input-as-signal (opened Phase 1).
- [x] `feedback_trail` — the `.render()` bridge (geometry → texture).
- [x] `rainbow` / `rainbow_trails` — `layers()` and `Layers::render()`.
- [x] `osc` — the `Osc` waveform menu on `Wave`.
- [x] `dots_tune` — `tune()` / `live()` and the `Overlay` seam (the panel).
- [x] `dots_tune_xy` — `grow()` takes a position `Source`, driven by tuned x/y.
- [x] `layers_aurora` — compositing: `layers()` stacks mixed worlds, feedback on one.
- [x] `layers_over` — alpha compositing (now the stack default, spelled nowhere): a
      particle galaxy laid over a field (also pulled particles into `layers()`).
- [x] `layers_blend` — per-layer `world.blend(..)`: mixed modes in one stack (a
      particle swarm spells `add`, a disc rides the `over` default), worlds
      bound to lets then composed.

Patches (`examples/patches/<name>/`), 0.0.2:

- [x] `hello` — the smallest patch. `trails` — `|` into `feedback` (twin of the
      `feedback` sketch, pixel for pixel). `stack` — `+ * add` and Scalars.
- [x] `scenes` — scenes, transitions, a key as a gate.
- [x] `map-show` plays a real video with sound (the file stays local, git-ignored).
- [x] `map-cube` / `map-screen` — one calibration tool, two shapes: a cube's
      square face and a 16:9 screen, each a `picture` inside a 16:10 output;
      test patterns as scenes; the faces the remote talks to.
- [x] `map-show` — the cube face, laptop edition: scenes + keystone +
      remote in one patch; renders its own media.
