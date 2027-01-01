# vybe-egui

egui on the [vybe](https://github.com/sulram/vybe) core, with the look of the Tekne design system: the renderer, the theme, the controls egui has no equivalent of, and a window to put them in.

![The showcase of the gallery: a bar, a tree, cards of sliders and a toast around a river that flows past two stones](https://raw.githubusercontent.com/sulram/vybe/main/docs/images/gallery.png)

See everything live: this page, where every control works and the stones are dragged, and then one page for each kind of control:

```sh
cargo run -p vybe-gallery
```

`-- --png <folder>` writes a picture of each page.

## First window

```toml
[dependencies]
vybe-egui = "0.0.7"
```

The set under one name brings it too: `vybe`, with the feature `egui`, has this crate as `vybe::egui`.

```rust,no_run
use vybe_egui::{egui, icon, row, theme, widget, window};

fn main() -> Result<(), window::Error> {
    let mut strips = 16;
    let mut soft = 0.5;
    window::run("Strips", [420.0, 240.0], move |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            widget::scroll(ui, |ui| {
                row::row(ui, "strips", |ui| {
                    ui.add(egui::DragValue::new(&mut strips));
                    let reset = ui.add(widget::IconButton::new(icon::UNDO).says("Reset"));
                    if widget::Hint::new("Reset").more("Back to 16.").over(reset).clicked() {
                        strips = 16;
                    }
                });
                row::row(ui, "softness", |ui| {
                    theme::slider(ui, egui::Slider::new(&mut soft, 0.0..=1.0));
                });
            });
        });
    })
}
```

Use the `egui` this crate exports: the types are then of the same version.

## What to use

What is not in this table is egui's own, and wears the theme with no setup: `ui.button`, `ui.checkbox`, `egui::DragValue`, `egui::ComboBox`.

| For | Use | Page of the gallery |
|---|---|---|
| A button that is an icon, a tool that is lit | `widget::IconButton` | Controls |
| A line of a list, a word that is chosen | `widget::choice`, `choose`, `Choice` | Controls |
| One of a few ways | `widget::segmented`; in a panel, `segmented_wide` | Controls |
| One of several, with its colours: a dot, or a ground and what is on it | `select::select` | Colour selection |
| A colour out of a palette | `colour::palette`, a field that opens it; `colour::grid` where there is room for it in the open | Colour selection |
| Any colour, by eye, by its hexadecimal or by its numbers in RGB, HSV or HSL | `colour::any`, a field that opens it; `colour::mixer` in the open | Colour selection |
| The same, with how much it covers | `colour::any_alpha`, `colour::mixer_alpha` | Colour selection |
| The one thing a bar is for | `widget::accent` | Controls |
| The title of a page or a panel | `widget::title` | every page |
| The top of a panel: a title, a mark, a bar | `widget::head` | every page |
| Text to type | `widget::text_field` | Controls |
| Text of more than a line, in a box that is pulled taller | `text_area::TextArea` | Controls |
| A slider | `theme::slider`; with its name over it and a way back to its rest, `widget::slider` | Controls |
| Many values in little room, as on an instrument | `knob::Knob`, in `row::cells` | Audio |
| An angle | `ruler::Ruler`: a tape without an end, free with an inertia or stiff with a `step`; `compact` takes the room of a slider. It says when a mark goes by, for a program that plays a click | Ruler |
| Something wanted with a section closed too | `Section::button`; for a sound, with `IconButton::mute` | Audio |
| What is heard: its wave, its spectrum, the last seconds | `scope::Scope`; on the head of a closed section, `Section::trace` | Audio |
| The name of a value over its control, with a way back to its rest | `widget::named` | Controls |
| What the pointer over a control reads | `widget::Hint`: the name, the keys, what it does | Controls |
| A key of the keyboard, drawn | `widget::keycap` | Controls |
| Every key and what the mouse does, in one sheet | `keys::help`; `keys::sheet` draws it in place | Keys |
| On or off, with an icon and a word for each | `widget::Switch` | Switches |
| A label and its fields | `row::row`; `row::value` lines one field up at the right edge, `theme::VALUE` wide as a slider's box | Widths |
| Several numbers that share a line | `row::cells` | Widths |
| Parts of a panel that open and close | `section::Sections`; inside a card, another with `Look::Inside` | Sections |
| What takes turns: which one runs, how much is left, what comes next | `cycle::Cycle`, as a `bar`, a `bar_with` its count and a button, or a `ring`; on the head of a section, `Section::clock` | Cycle |
| A panel taller than its room | `widget::scroll`; `widget::scroll_gliding` in a program that runs on a phone, where a finger throws it | Scroll |
| Any other `ScrollArea` that a finger throws | `glide::glide` | |
| How fast the program draws: the pictures of a second, their graph and what each part takes | `meter::Meter` | Meter |
| Rows inside rows, renamed and dragged | `tree::Tree` | Tree |
| Things in an order, a letter or two each, chosen and dragged | `chips::Chips` | Chips |
| A note over the window, with links for what to do next | `toast::show` | Toasts |
| A thing moved and scaled on the picture itself | `gizmo::Placer`; other handles are made of the same dots, arrows and rings, `gizmo::Grips` | Gizmo |
| A panel over the picture, moved and folded | `floating::Floating`, in place of `egui::Window`; `open` gives it a button that closes it | Windows |
| A button straight over a picture whose colours are known | `IconButton::bare` | Floating buttons |
| A few buttons over a picture that may be anything | `floating::over` | Floating buttons |
| A window to read and close | `floating::dialog` | Keys |
| What a program is, who makes it and with what | `about::About` | |
| A second window of the system | egui's `ctx.show_viewport_deferred`, inside `window::run` | Windows |
| A colour of the interface itself | the constants of `theme`, such as `theme::TEXT_MUTED` | Colours |
| An icon | the constants of `icon`; each is a character, so it goes in any label | Icons |

An icon of Lucide that `icon` does not name yet: a click on it in the gallery copies the line to add.

## Rules of the look

- **Nothing moves under the pointer.** A control has one size at rest, under the pointer, pressed and chosen. egui's `selectable_label`, `selectable_value` and `toggle_value` grow by their edge: use `choice`, `choose` or `IconButton`.
- **A title is in capitals**, in the bold of Space Grotesk: `widget::title` writes it so, and the program gives the name as it is said.
- **Panels side by side start on one line**: each opens with a `widget::head`, `theme::HEAD` tall, and centres in it whatever it has. What is read stands `theme::SIDE` from the side, and rows with a box of their own at half of it. A program chooses if it has a sidebar, a mark or a bar.
- **A field has the background of its panel**, and is dark only while it is typed in or open.
- **An icon button is a square** as tall as the fields and lists beside it.
- **What stands over the picture is opaque, or has no ground at all.** Seen through, a ground takes the light of the picture, and its signs read well over black and are lost over white. `floating::over` gives an opaque one, for words and for a photograph. `IconButton::bare` has none: the sign is in the ink of the picture, and a soft shadow of its paper sets it apart from what is drawn.
- **Every hint has one form**, the one `Hint` gives. A shortcut is written there, not in the label.
- **The keys of a program are in one sheet**, by what a person wants to do: the name says the thing ("Orbit"), the caps say how, and the foot says the rest. A row of keys at the bottom of a panel is a sheet waiting to be made. Each key in it is also in the `Hint` of its control, if it has one.
- **A panel fits its width.** `row` puts the label beside the fields, or over them under `row::BESIDE` points.
- **A colour comes from `theme`**, so its contrast is the one the tests hold: 4.5 for text, 3 for the edge of a control.

`cargo test` holds the sizes and the contrast. A new control enters the gallery, and the table above, in the commit that brings it.

## A program with its own loop

`window::run` is for a program that is its interface and nothing else. One that draws a picture under its panels opens its window with [`vybe-window`](https://crates.io/crates/vybe-window), or by itself, and uses `Panel`:

- `Panel::new(device, format, window)` once.
- `Panel::event(window, event)` for each event; true when egui took it.
- `Panel::frame(..)` after the picture is drawn into the view. It returns how long egui can wait for its next frame.
- `Panel::attach` and `frame_in` for each window beyond the first.
- `Panel::headless` and `frame_raw` with no window, for a picture or a test.

## Features

| Feature | Default | Brings |
|---|---|---|
| `theme` | yes | the look, its fonts and icons, and every control above |
| `winit` | yes | the events of a window, and `window::run` |

With neither, the crate is `Renderer` and the headless `Panel`.

## Licence

MIT or Apache-2.0, as you choose ([MIT](LICENSE-MIT), [Apache](LICENSE-APACHE)). It covers the code; the name and the marks of Tekne stay with Tekne Studio.

Space Grotesk and JetBrains Mono are embedded under the SIL Open Font License 1.1, and Lucide under the ISC licence; each text is in `fonts/`.
