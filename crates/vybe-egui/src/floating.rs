//! What floats over the picture: a panel ([`Floating`]), and a window that is
//! opened to be read and closed ([`dialog`]).
//!
//! The panel stands in place of `egui::Window` and its
//! title bar: the title stands at the left, on the line of what is under it,
//! and the chevron at the right, as in a [`Section`]. The head is the colour
//! of the panel. A drag on anything that is not a control moves it, a click
//! on the head folds it, and it is as tall as what it holds. A program that can
//! open it again gives it a button that closes it.

use egui::collapsing_header::CollapsingState;
use egui::{
    Align, Align2, Context, Frame, Id, Key, KeyboardShortcut, Layout, Margin, Modifiers, Order,
    Popup, Rect, Sense, Stroke, Ui, UiBuilder, Window, pos2, vec2,
};

use crate::section::{self, Section};
use crate::widget::{self, Hint, IconButton};
use crate::{icon, theme};

/// A panel over the picture. Its title names it, so two panels ask for two.
pub struct Floating<'a> {
    title: &'a str,
    at: [f32; 2],
    width: f32,
    open: Option<&'a mut bool>,
}

impl<'a> Floating<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            at: [12.0, 12.0],
            width: 320.0,
            open: None,
        }
    }

    /// Where its corner stands until it is moved.
    pub fn at(mut self, at: [f32; 2]) -> Self {
        self.at = at;
        self
    }

    /// Its width until its edge is dragged.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Gives it a button that closes it, after the chevron that folds it. It is
    /// shown while `open` is true. One with no way to come back has no button.
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// What `add` gives, while any of it is in sight.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let Self {
            title,
            at,
            width,
            open,
        } = self;
        if open.as_ref().is_some_and(|open| !**open) {
            return None;
        }
        let id = Id::new(title);
        let frame = Frame::window(&ctx.global_style()).inner_margin(Margin::symmetric(14, 0));
        Window::new(title)
            .id(id)
            .title_bar(false)
            .frame(frame)
            .default_pos(at)
            .default_width(width)
            .resizable([true, false])
            .show(ctx, |ui| {
                let inside = ui.spacing().item_spacing;
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut state = CollapsingState::load_with_default_open(ctx, id.with("fold"), true);
                head(ui, &mut state, title, open);
                state
                    .show_body_unindented(ui, |ui| {
                        ui.spacing_mut().item_spacing = inside;
                        let inner = add(ui);
                        ui.add_space(12.0);
                        inner
                    })
                    .map(|shown| shown.inner)
            })?
            .inner?
    }
}

/// The head of a section, and at its right the button that closes the panel.
fn head(ui: &mut Ui, state: &mut CollapsingState, title: &str, open: Option<&mut bool>) {
    let section = Section::new(title);
    let Some(open) = open else {
        section::head(ui, state, &section, false);
        return;
    };
    const SIDE: f32 = 22.0;
    // The head as tall as with no button, and the button on the chevron's line.
    let mut left = ui.available_rect_before_wrap();
    let right = left.right();
    left.set_right(right - SIDE - 6.0);
    let shown = ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
        section::head(ui, state, &section, false).0
    });
    let middle = pos2(right - SIDE / 2.0, shown.inner.center().y);
    let place = Rect::from_center_size(middle, vec2(SIDE, SIDE));
    let close = ui.put(place, IconButton::new(icon::X).side(SIDE).says("Close"));
    if Hint::new("Close").over(close).clicked() {
        *open = false;
    }
}

/// A window of the program's own that is opened to be read and closed: About,
/// the sheet of [`keys`](crate::keys). It stands in the middle of the program until
/// it is moved, `width` wide and as tall as what it holds, with the title at
/// the left and a button at the right that closes it, as Esc does. `add` gives
/// its own margins, so a [`rule`] in it can cross the whole window.
pub fn dialog(ctx: &Context, title: &str, width: f32, open: &mut bool, add: impl FnOnce(&mut Ui)) {
    const ESCAPE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::Escape);
    // A menu or a field has Esc first.
    let free = !Popup::is_any_open(ctx) && !ctx.egui_wants_keyboard_input();
    if !*open || (free && ctx.input_mut(|input| input.consume_shortcut(&ESCAPE))) {
        *open = false;
        return;
    }
    let frame = Frame::window(&ctx.global_style()).inner_margin(0);
    let shown = Window::new(title)
        .id(Id::new(title))
        .order(Order::Foreground)
        .title_bar(false)
        .resizable(false)
        .frame(frame)
        .pivot(Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let head = Margin {
                left: 18,
                right: 10,
                top: 10,
                bottom: 10,
            };
            Frame::new().inner_margin(head).show(ui, |ui| {
                ui.horizontal(|ui| {
                    widget::title(ui, title);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close = ui.add(IconButton::new(icon::X).says("Close"));
                        if Hint::new("Close").keys(ESCAPE).over(close).clicked() {
                            *open = false;
                        }
                    });
                });
            });
            rule(ui);
            add(ui);
        });
    // Over the notes of the program; a menu opens over it.
    if let Some(shown) = shown.filter(|_| !Popup::is_any_open(ctx)) {
        ctx.move_to_top(shown.response.layer_id);
    }
}

/// A thin line across the room `ui` has.
pub fn rule(ui: &mut Ui) {
    let size = vec2(ui.available_width(), 1.0);
    let (line, _) = ui.allocate_exact_size(size, Sense::hover());
    let edge = Stroke::new(1.0, theme::BORDER_SUBTLE);
    ui.painter().hline(line.x_range(), line.center().y, edge);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput};

    fn frame(ctx: &Context, time: f64, events: Vec<Event>) -> Rect {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            let panel = Floating::new("Knobs").at([20.0, 20.0]).width(240.0);
            panel.show(ui.ctx(), |ui| ui.label("reach"));
        });
        ctx.memory(|memory| memory.area_rect(Id::new("Knobs")))
            .unwrap()
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn a_drag_on_the_head_moves_it_and_a_click_folds_it() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        for time in 0..3 {
            frame(&ctx, f64::from(time), vec![]);
        }
        let first = frame(&ctx, 3.0, vec![]);
        let head = first.min + vec2(60.0, 20.0);
        let there = head + vec2(80.0, 50.0);
        frame(&ctx, 4.0, vec![Event::PointerMoved(head)]);
        frame(&ctx, 4.1, vec![button(head, true)]);
        frame(&ctx, 4.2, vec![Event::PointerMoved(there)]);
        frame(&ctx, 4.3, vec![button(there, false)]);
        let moved = frame(&ctx, 5.0, vec![]);
        assert_eq!(moved.min, first.min + vec2(80.0, 50.0));
        assert_eq!(moved.size(), first.size());

        let head = pos2(moved.left() + 60.0, moved.top() + 20.0);
        frame(&ctx, 6.0, vec![Event::PointerMoved(head)]);
        frame(&ctx, 6.1, vec![button(head, true)]);
        frame(&ctx, 6.2, vec![button(head, false)]);
        for time in 7..10 {
            frame(&ctx, f64::from(time), vec![]);
        }
        let folded = frame(&ctx, 10.0, vec![]);
        assert_eq!(folded.min, moved.min);
        assert_eq!(folded.width(), moved.width());
        assert!(folded.height() < moved.height() - 20.0);
    }

    #[test]
    fn the_button_after_the_chevron_closes_it() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let mut open = true;
        let mut frame = |time: f64, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut shown = false;
            let _ = ctx.run_ui(input, |ui| {
                let panel = Floating::new("Lamp").at([20.0, 20.0]).width(240.0);
                let panel = panel.open(&mut open);
                shown = panel.show(ui.ctx(), |ui| ui.label("reach")).is_some();
            });
            shown
        };
        for time in 0..3 {
            frame(f64::from(time), vec![]);
        }
        let rect = ctx.memory(|memory| memory.area_rect(Id::new("Lamp")));
        let corner = rect.unwrap().right_top();
        // The chevron folds it and does not close it, and opens it again.
        let mut click = |x: f32, time: f64| {
            let at = corner + vec2(x, 21.0);
            frame(time, vec![Event::PointerMoved(at)]);
            frame(time + 0.1, vec![button(at, true)]);
            frame(time + 0.2, vec![button(at, false)]);
            (3..8).map(|i| frame(time + f64::from(i), vec![])).last()
        };
        assert_eq!(click(-50.0, 10.0), Some(false));
        assert_eq!(click(-50.0, 20.0), Some(true));
        assert_eq!(click(-25.0, 30.0), Some(false));
        assert!(!open);
    }

    #[test]
    fn a_dialog_stands_in_the_middle_and_escape_closes_it() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let mut open = true;
        let mut frame = |time: f64, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                dialog(ui.ctx(), "About", 300.0, &mut open, |ui| {
                    ui.label("a program");
                });
            });
            open
        };
        for time in 0..4 {
            assert!(frame(f64::from(time), vec![]));
        }
        let shown = ctx.memory(|memory| memory.area_rect(Id::new("About")));
        let apart = shown.unwrap().center() - pos2(300.0, 200.0);
        assert!(apart.length() < 2.0, "{apart}");
        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert!(!frame(5.0, vec![escape]));
    }
}
