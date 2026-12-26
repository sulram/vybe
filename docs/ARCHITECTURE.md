# How vybe is built

**Core/sketch separation (the Processing model).** The engine is a lib —
"don't touch it". You create only in **sketches**
(`crates/vybe-sketch/examples/*.rs`). The boundary is crate/module, not language —
which is what lets TS and Lua drive the same engine later, without a rewrite.

**Scene space** everywhere the artist looks: center `(0, 0)`, y-up, the shorter
edge spans `-0.5..+0.5`, square on any aspect. Pixels only at the boundary.

**One name for the set.** `vybe`, the root package, holds no code: it gathers
the crates in `crates/`, which stand on `vybe-core` and never on `vybe`.

The **core** (`vybe-core`, in `crates/`) is what any renderer on wgpu
needs before it draws: `device` (bring-up) · `bind` (texture, sampler and uniform
groups) · `pass` (clear-and-draw, the bufferless pipeline) · `target` (textures
to render into, the headless frame) · `warp` (four corners, as a homography) ·
`clip` (what a moving picture is). It depends on wgpu and bytemuck, opens no
window and owns no loop.

The **sugar** (`vybe-sketch`, a standard addon in `crates/`) stands on it, one
module per layer — `sugar` (the chains) · `patch` (the `.vy`
front-end: parse, check, play) · `objects` (gates, ramps, the scene fader) ·
`recipe` (what gets drawn) · `tune` (named knobs) · `input` (the one seam
integrations enter through) · `stage` (clock, keystone, headless) · `gpu` (the
node list, hidden) · `shell` (window) · `tweak` (the optional egui panel).

The **interface** (`vybe-egui`) is egui on the core, with a look, controls and
windows of its own ([README](../crates/vybe-egui/README.md)).

Around them, a workspace of crates **cut by dependency, not by platform**:
`vybe-cli` (the `vybe` command) · `vybe-video` (video with sound, through
GStreamer) · `vybe-io` (OSC, and a calibration on disk).
