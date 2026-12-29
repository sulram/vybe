# Contributing to vybe

How the crates are cut, and the terms: [ARCHITECTURE.md](docs/ARCHITECTURE.md). What comes next: [ROADMAP.md](docs/ROADMAP.md).

## Commands

- A sketch: `cargo run --release -p vybe-sketch --example particles_river`
- In a browser: `cargo run -p vybe-cli -- run --web -p vybe-gallery` ([what differs there](crates/vybe-window/README.md#in-a-browser))
- A patch: `cargo run -p vybe-cli -- run crates/vybe-sketch/examples/patches/hello/hello.vy`; it follows the file as you save
- The controls: `cargo run -p vybe-gallery`
- A picture with no window: `VYBE_RENDER="at=2.5 size=500x500 out=frames"` before any sketch, or `vybe render x.vy --at 2s --out frames/`
- An application from a program: [PACKAGING.md](docs/PACKAGING.md)

## Before a commit

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --all-features`
- `cargo test --workspace --all-features`; the tests of video need GStreamer (`brew install gstreamer`)
- For what may be new in Rust, `cargo +1.92.0 check --workspace --all-targets --all-features`: the crates promise that one, and the CI builds on it
- `cargo test -p vybe-sketch --test pairs -- --ignored`, on a machine with a GPU: a chain and its patch give the same pixels
- For a change that shows, render a picture and look at it

## Rules

- English in code, comments, docs and commits. Conventional Commits, in the present tense.
- A library depends on `vybe-core`, never on `vybe`: the facade depends on them, and that would be a cycle.
- `vybe-core` depends on wgpu and bytemuck alone. It opens no window, owns no loop and knows no file format.
- An outside library enters behind a trait, in a crate of its own, and its types stay there.
- A feature comes with an example or a test that uses it.
- Describing a picture never fails: every value is valid, and what is left out has a `Default`. Only files and devices return `Result`, and the error says what to do next.
- Coordinates are in scene space; pixels appear only at the window and at the final pass.
- Geometry, textures and particles all stack in `layers()` and all feed a `.feedback()`.

## The .vy language

- The vocabulary is closed: `vybe api` prints it, and `patch/vocabulary.rs` holds it.
- A new word exists in the Rust chains first. It is one row of the vocabulary; then regenerate the editor's grammar, which a test compares: `cargo run -p vybe-cli -- grammar > editors/vscode/syntaxes/vy.tmLanguage.json`
- A patch names no machine: what stands in for a sensor is a flag of the command, such as `--key space=/hands`.
