# vybe-window

A window to draw in with the GPU, on [`vybe-core`](https://crates.io/crates/vybe-core) and winit. It draws nothing and knows no interface: what is in the window is its caller's.

```toml
[dependencies]
vybe-window = "0.0.8"
vybe-core = "0.0.8"
```

The set under one name brings both: `vybe`, with the feature `window`, has this crate as `vybe::window`.

```rust,no_run
use vybe_window::{App, Error, Frame, Next, Setup, wgpu};

struct Blue;

impl App for Blue {
    fn frame(&mut self, frame: &mut Frame<'_>) -> Next {
        drop(vybe_core::pass::begin(&mut frame.encoder, &frame.view, "blue", wgpu::Color::BLUE));
        Next::Wait
    }
}

fn main() -> Result<(), Error> {
    Setup::new("Blue").size(800.0, 600.0).run(|_| Ok(Blue))
}
```

## The loop

`Setup` opens one window, and `run` makes the program once there is a device: it never holds an `Option` of one.

| Of `App` | Is called |
|---|---|
| `frame` | to draw. What it records is submitted and shown when it returns, and it says when it needs another |
| `event` | for everything winit says of the window. A frame follows |
| `message` | for what comes from another thread or the system's menu, by the proxy of `run_with` |
| `turn` | at every turn of the loop, hidden or not, and at least as often as `Setup::every` says |

- **`Next` is the cost of the window.** `Now` draws with the screen, `After` when a time has gone, `Wait` when something happens. A still window in sight takes no processor.
- **A window with no picture to show draws nothing.** `frame` is not called while it is minimised, or on macOS out of sight, and it is tried again four times a second, for the systems that do not say when it is back. Elsewhere a window behind another goes on. A show that goes on unseen, for its sound or a remote, does so in `turn` while `Context::is_hidden`, as often as `Setup::every` says.
- **`Frame::dt` is a tenth of a second at the most**, so what moves by it does not jump when the window comes back.
- **Full screen is asked of `Context`** and done after the call: a window that changes size while a picture of it is held loses the picture.
- **What fails comes back from `run`** as an `Error` to show: no window, no GPU, a program that could not be made, a GPU that went away.
- **The menu bar of macOS is a `Menu`**, given to `Context::set_menu`: the name of the program, what its `About` opens, and lists of lines with their keys. What is chosen comes to `message`. A program without one has the system's, whose `About` knows nothing of the program.
- **What is done at the end goes in the program's `Drop`.** On macOS, `Quit` in the menu ends the process inside `run`, after it drops the program.

An interface goes over the picture with its own calls, here `vybe-egui`:

```rust,ignore
fn frame(&mut self, frame: &mut Frame<'_>) -> Next {
    self.scene.draw(&mut frame.encoder, &frame.view);
    let (cx, encoder) = (&*frame.cx, &mut frame.encoder);
    self.panel.frame(cx.window(), cx.device(), cx.queue(), encoder, &frame.view, frame.size, ui);
    Next::Now
}

fn event(&mut self, cx: &mut Context, event: &WindowEvent) {
    let taken = self.panel.event(cx.window(), event);
}
```

## The pieces alone

A program with several windows, or with a loop of its own, uses `Gpu` and `Pane`. `Gpu::open` brings up a device that draws on the first window; `Pane::new` is each other window on it.

| Of `Pane` | |
|---|---|
| `resize` | on every `WindowEvent::Resized` |
| `next` | the picture to draw on, or `None` while the window shows none. It puts right a surface that no longer fits, and makes another when it was lost |
| `view` | the view of that picture to draw into, in the pane's `format` |
| `present` | shows the picture, after a submit |
| `wait_for_screen` | one window of a loop waits for the screen, the others do not |
| `show_when_drawn` | a window made with `with_visible(false)` appears with its first picture, not the white Windows paints before it. Windows asks no picture of a hidden window: draw the first while `hidden_until_drawn` |

`Gpu::new` takes a device the program asked for by itself. `Gpu::begin` is `Gpu::open` for a program that runs in a browser too, where the GPU comes while the page goes on: ask its `Opening` at each event of the window.

## In a browser

The same program, with no line of its own for it: `run` puts a canvas in the page and fills it, on WebGPU where the browser has it and WebGL2 elsewhere. The [`vybe` command](https://github.com/sulram/vybe/tree/main/crates/vybe-cli) makes the page:

```sh
vybe run --web                      # compiles, serves and opens the program of this folder
vybe run --web --release --lan      # a phone on the network opens it too
vybe build --web --release --out site   # a folder for any server
```

It asks for `rustup target add wasm32-unknown-unknown`, once. What differs there:

- `run` never returns. What stops the program is said on the page (`#vybe-note`), and so is a machine with no graphics card, where it is slow.
- The page shows the program's icon, a bar and the megabytes that have come, `#vybe-loading`, until the first picture is drawn. A program may have its own in place of them, a piece of HTML named in its `Cargo.toml`, where `--loaded` goes from 0 to 1: `loading = "loading.html"` in `[package.metadata.application]`, and in it, for a bar, `width: calc(100% * var(--loaded))`. An element with `data-came` says the megabytes that came, and one with `data-whole` all of them; the font `vybe-numbers` has what they need. A page of your own may have an element of that name: `run` takes it away.
- The size is the page's: `Setup::size` and `least` are for a desktop.
- There is one window and one screen.
- A browser gives WebGPU, and with it compute shaders, only at an `https` address or on the same machine: a phone at `--lan` draws with WebGL2.
- An iPhone from iOS 27 on runs a page at an `http` address without compiling it, some thirty times slower ([WebKit](https://bugs.webkit.org/show_bug.cgi?id=324968)). `--lan` shows there whether a program works; how fast it is, only an `https` address does, such as the one `tailscale serve --bg --https=10443 http://127.0.0.1:<port>` gives to your own devices.
- `std::time::Instant` stops the program: use `vybe_window::Instant`, the same one on a desktop.
- There is no disk and no thread.

`address()` is what follows the `#` of the page's address, and `go_to("cycle")` changes it: a link opens the program at a page, and the browser's back and forward move through them. Ask for it at each frame. What a page shows fits after a `?`, as in `river?wind=0.6`: `params` reads it, `go_to` writes it as a step the back button undoes, and `restate` with none. On a desktop the same calls keep the word, and a program may take the first one from its command line, as the gallery does.

## An icon

`Setup::icon(include_bytes!("icon.png"))` gives the window its icon on Windows and Linux, on the title bar, the task bar and the switcher; a window of its own takes `with_icon(attributes, png)`, which on Windows gives the task bar its own too. macOS shows the application's icon instead.

## A console on Windows

A program with a window is built for windows on Windows, `#![cfg_attr(windows, windows_subsystem = "windows")]`, so a double click opens no console beside it. `attach_console`, first in `main`, attaches it to the terminal that started it, where what it prints shows, and says whether there was one: none means a double click. The terminal does not wait for such a program, so one that is mostly a command keeps its console.

## A show

`screens` lists the screens by name, `place` puts a window on one, and `cover` fills it: on macOS where it stands, with no space of its own, so nothing slides and the program's other windows stay. Inside the loop, `Context::cover` does it after the call. The cursor is winit's: `window.set_cursor_visible(false)`.

## Trying it

`cargo test` checks the pace of the loop, with no window; `cargo run --example trial` opens one that puts itself to the test in some ten seconds (size, full screen, minimised), and `cargo run --example trial pieces` tries the pieces alone, `refusal` a program that could not be made. `cargo run --example pulse` is the least program.
