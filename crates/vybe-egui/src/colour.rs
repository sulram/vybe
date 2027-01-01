//! A colour, chosen: out of a palette with [`palette`] and [`grid`], or any
//! there is with [`any`] and [`mixer`]. The first of each is a field that opens
//! the second. [`any_alpha`] and [`mixer_alpha`] also say how much it covers.
//!
//! ```
//! # use vybe_egui::{egui, colour};
//! # fn panel(ui: &mut egui::Ui, ink: &mut egui::Color32) {
//! use egui::Color32;
//! const INKS: [Color32; 3] = [Color32::RED, Color32::GREEN, Color32::BLUE];
//! if colour::palette(ui, "ink", ink, &INKS, 6) {
//!     // Another one was chosen.
//! }
//! colour::any(ui, "other", ink);
//! # }
//! ```

use egui::{Color32, Response, Sense, Ui, WidgetInfo, WidgetType, vec2};

use crate::{icon, select, theme};

mod mixer;

pub use mixer::{any, any_alpha, mixer, mixer_alpha};

/// The room of a colour in the grid, which is what a pointer or a finger hits.
const CELL: f32 = 34.0;
/// A colour in its room, from its middle.
const RADIUS: f32 = 13.0;

/// A field with the colour in use, as wide as its room, that opens the
/// [`grid`]. A choice closes it, and a click outside closes it with none. True
/// when another was chosen.
///
/// `salt` tells it from the other lists of the panel.
pub fn palette(
    ui: &mut Ui,
    salt: impl egui::AsId,
    value: &mut Color32,
    colours: &[Color32],
    columns: usize,
) -> bool {
    let (_, popup) = select::field(ui, salt, &hex(*value), "", &[*value]);
    let shown = popup.show(|ui| grid(ui, value, colours, columns));
    shown.is_some_and(|shown| shown.inner)
}

/// The colours in the open, so many to a line, the one in use with a tick.
/// True when another was chosen.
pub fn grid(ui: &mut Ui, value: &mut Color32, colours: &[Color32], columns: usize) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        for line in colours.chunks(columns.max(1)) {
            ui.horizontal(|ui| {
                for colour in line {
                    if swatch(ui, colour == value, *colour).clicked() {
                        changed |= colour != value;
                        *value = *colour;
                        // A key chooses too, and only a click of the pointer
                        // closes a list by itself.
                        ui.close_kind(egui::UiKind::Menu);
                    }
                }
            });
        }
    });
    changed
}

fn swatch(ui: &mut Ui, on: bool, colour: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
    let (at, painter) = (rect.center(), ui.painter());
    painter.circle_filled(at, RADIUS, colour);
    let under = ui.visuals().window_fill;
    if theme::contrast(colour, under) < 1.5 {
        // It would be lost on the surface.
        painter.circle_stroke(at, RADIUS - 0.5, (1.0, theme::RAIL));
    }
    // A ring around it: the colour keeps its size under the pointer.
    if response.hovered() || response.has_focus() {
        painter.circle_stroke(at, RADIUS + 2.5, (1.5, theme::TEXT));
    }
    if on {
        icon::paint(ui, at, icon::CHECK, 15.0, ink_on(colour));
    }
    response.widget_info(|| {
        let (enabled, name) = (ui.is_enabled(), hex(colour));
        WidgetInfo::selected(WidgetType::RadioButton, enabled, on, name)
    });
    response
}

/// Black or white, the one that reads better on a colour.
fn ink_on(colour: Color32) -> Color32 {
    let over = |ink| theme::contrast(ink, colour);
    if over(Color32::BLACK) > over(Color32::WHITE) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// A colour as `#rrggbb`.
fn hex(colour: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", colour.r(), colour.g(), colour.b())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, Pos2, Rect, pos2};

    const COLOURS: [Color32; 4] = [Color32::RED, Color32::GREEN, Color32::BLUE, Color32::WHITE];
    const FIELD: Pos2 = pos2(100.0, 11.0);

    struct Panel {
        ctx: egui::Context,
        value: Color32,
        changed: usize,
    }

    impl Panel {
        fn new() -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let value = Color32::RED;
            let mut panel = Self {
                ctx,
                value,
                changed: 0,
            };
            panel.pass(vec![]);
            panel
        }

        fn pass(&mut self, events: Vec<Event>) {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
                ..Default::default()
            };
            let (value, changed) = (&mut self.value, &mut self.changed);
            let _ = self.ctx.run_ui(input, |ui| {
                ui.set_max_width(200.0);
                let shown = ui.scope(|ui| palette(ui, "it", value, &COLOURS, 2));
                *changed += usize::from(shown.inner);
                assert_eq!(shown.response.rect.height(), 22.0);
            });
        }

        fn settle(&mut self) {
            for _ in 0..3 {
                self.pass(vec![]);
            }
        }

        fn click(&mut self, pos: Pos2) {
            self.pass(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.pass(vec![Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.settle();
        }

        fn key(&mut self, key: Key) {
            for pressed in [true, false] {
                self.pass(vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.settle();
        }

        fn open(&self) -> bool {
            egui::Popup::is_any_open(&self.ctx)
        }
    }

    #[test]
    fn a_click_chooses_and_closes() {
        let mut panel = Panel::new();
        panel.click(FIELD);
        assert!(panel.open());
        // The second of the first line.
        panel.click(pos2(60.0, 50.0));
        assert_eq!((panel.value, panel.changed), (Color32::GREEN, 1));
        assert!(!panel.open());
    }

    #[test]
    fn a_click_outside_closes_with_no_choice() {
        let mut panel = Panel::new();
        panel.click(FIELD);
        panel.click(pos2(350.0, 350.0));
        assert_eq!((panel.value, panel.changed), (Color32::RED, 0));
        assert!(!panel.open());
    }

    #[test]
    fn the_keys_open_choose_and_close() {
        let mut panel = Panel::new();
        panel.key(Key::Tab);
        panel.key(Key::Enter);
        assert!(panel.open());
        // The box that opened, the first colour, the second.
        for _ in 0..3 {
            panel.key(Key::Tab);
        }
        panel.key(Key::Enter);
        assert_eq!((panel.value, panel.changed), (Color32::GREEN, 1));
        assert!(!panel.open());
    }

    #[test]
    fn the_tick_reads_on_every_colour() {
        for level in 0..=255 {
            for colour in [
                Color32::from_gray(level),
                Color32::from_rgb(level, 0, 255 - level),
                Color32::from_rgb(255, level, 0),
            ] {
                let ratio = theme::contrast(ink_on(colour), colour);
                assert!(ratio >= 4.5, "{colour:?}: {ratio}");
            }
        }
    }
}
