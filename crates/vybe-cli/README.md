# vybe-cli

The `vybe` command: it runs a Rust program made with [vybe](https://github.com/sulram/vybe) in a window or in a browser, and checks, draws and plays a `.vy` patch.

```sh
cargo install vybe-cli
```

## A program

From the folder of the program:

| Command | What |
|---|---|
| `vybe run` | runs it in a window |
| `vybe run --web` | compiles it, serves its page and opens it; it asks for `rustup target add wasm32-unknown-unknown`, once |
| `vybe run --web --release --lan` | a phone on the network opens it too |
| `vybe build --web --release --out site` | its page, in a folder for any server |

The page is titled, and wears an icon while it loads, by what the `Cargo.toml` of the program says. Each line may be left out:

```toml
[package.metadata.packager]
productName = "River"
icons = ["icon.png"]          # without it, the icon of vybe

[package.metadata.application]
loading = "loading.html"      # a loading screen of your own
```

What a loading screen of your own may use, and what differs in a browser, is in [`vybe-window`](https://github.com/sulram/vybe/blob/main/crates/vybe-window/README.md#in-a-browser).

The command and the crates of the program are of the same version: after `cargo update`, `cargo install vybe-cli` again.

## A patch

| Command | What |
|---|---|
| `vybe check face.vy` | its mistakes, before any GPU work |
| `vybe run face.vy` | plays it in a window, and follows the file as you save |
| `vybe render face.vy --at 0s,2s --out frames/` | pictures at those times, the same pixels at each run |
| `vybe api` | the whole vocabulary |

The language is in [`vybe-sketch`](https://github.com/sulram/vybe/blob/main/crates/vybe-sketch/README.md).
