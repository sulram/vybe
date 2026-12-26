//! A panel that floats over the picture, in place of `egui::Window` and its
//! title bar: the title stands at the left, on the line of what is under it,
//! and the chevron at the right, as in a [`Section`]. The head is the colour
//! of the panel. A drag on anything that is not a control moves it, a click
//! on the head folds it, and it is as tall as what it holds.

use egui::collapsing_header::CollapsingState;
use egui::{Context, Frame, Id, Margin, Ui, Window};

use crate::section::{self, Section};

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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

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
}
