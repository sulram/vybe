//! What floats over the picture: a panel ([`floating`]), and a window that is
//! opened to be read and closed ([`dialog`]).
//!
//! The panel stands in place of `egui::Window` and its
//! title bar: the title stands at the left, on the line of what is under it,
//! and the chevron at the right, as in a [`Section`]. The head is the colour
//! of the panel. A drag on anything that is not a control moves it, a click
//! on the head folds it, and it is as tall as what it holds.

use egui::collapsing_header::CollapsingState;
use egui::{
    Align, Align2, Context, Frame, Id, Key, KeyboardShortcut, Layout, Margin, Modifiers, Order,
    Popup, RichText, Sense, Stroke, Ui, Window, vec2,
};

use crate::section::{self, Section};
use crate::widget::{Hint, IconButton};
use crate::{icon, theme};

/// Floats `add` over the picture, `width` wide and with its corner `at` until
/// it is moved; what `add` gives, while any of it is in sight. `title` names
/// it, so two panels ask for two titles.
pub fn floating<R>(
    ctx: &Context,
    title: &str,
    at: [f32; 2],
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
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
            section::head(ui, &mut state, &Section::new(title), false);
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
                    ui.heading(RichText::new(title).color(theme::TEXT));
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
    use egui::{Event, PointerButton, Pos2, RawInput, Rect, pos2};

    fn frame(ctx: &Context, time: f64, events: Vec<Event>) -> Rect {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            floating(ui.ctx(), "Knobs", [20.0, 20.0], 240.0, |ui| {
                ui.label("reach")
            });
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
