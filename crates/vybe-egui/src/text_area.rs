//! A box for text of more than a line, with a corner that is pulled to make it
//! taller.

use egui::{
    Color32, CursorIcon, Frame, Margin, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind,
    TextEdit, TextStyle, Ui, UiBuilder, pos2, vec2,
};

use crate::theme;

/// A box for text of more than a line, as wide as its room: clear at rest, dark
/// while it is typed in. Text taller than the box scrolls inside it, and a pull
/// of its corner makes it taller. A double click there puts it back.
///
/// ```
/// # use vybe_egui::{egui, text_area::TextArea};
/// # fn note(ui: &mut egui::Ui, text: &mut String) {
/// if TextArea::new("note", text).rows(4).show(ui).changed() {
///     // It was typed in.
/// }
/// # }
/// ```
pub struct TextArea<'a> {
    salt: egui::Id,
    text: &'a mut String,
    rows: usize,
    pad: i8,
}

/// The side of the corner that is pulled.
const CORNER: f32 = 14.0;

impl<'a> TextArea<'a> {
    /// `salt` tells it from another in the same place.
    pub fn new(salt: impl egui::AsId, text: &'a mut String) -> Self {
        Self {
            salt: egui::Id::new(salt),
            text,
            rows: 3,
            pad: 10,
        }
    }

    /// How many lines it shows before it is pulled: 3 when nothing is said.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    /// The room around the text, in points: 10 when nothing is said.
    pub fn pad(mut self, pad: i8) -> Self {
        self.pad = pad;
        self
    }

    /// The response of the text: `changed` when it was typed in.
    pub fn show(self, ui: &mut Ui) -> Response {
        let id = ui.id().with(self.salt);
        let line = ui.text_style_height(&TextStyle::Body);
        let around = 2.0 * f32::from(self.pad);
        let rest = line * self.rows as f32 + around;
        let height = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(rest);

        let (place, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let behind = ui.painter().add(Shape::Noop);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt(id));
        inside.shrink_clip_rect(place.shrink(1.0));
        let mut bar = place.shrink(3.0);
        bar.max.y = place.max.y - CORNER;
        // The bar runs in the room at the right, off the edge.
        let look = &mut inside.spacing_mut().scroll;
        look.bar_outer_margin = 3.0;
        // Always in sight: it says there is more.
        look.dormant_handle_opacity = look.active_handle_opacity;
        let response = ScrollArea::vertical()
            .id_salt("text")
            .auto_shrink(false)
            // The bar ends over the corner that is pulled.
            .scroll_bar_rect(bar)
            .show(&mut inside, |ui| {
                let field = TextEdit::multiline(self.text)
                    .id(id.with("text"))
                    .frame(Frame::NONE.inner_margin(Margin::same(self.pad)))
                    // As many lines as there is room for: a click under the last
                    // one is in the text too.
                    .desired_rows(((height - around) / line).round().max(1.0) as usize)
                    .desired_width(f32::INFINITY);
                ui.add(field)
            })
            .inner;

        // After the text, so the corner is over it.
        let corner = egui::Rect::from_min_max(place.max - vec2(CORNER, CORNER), place.max);
        let pull = ui.interact(corner, id.with("corner"), Sense::click_and_drag());
        if pull.hovered() || pull.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        if pull.double_clicked() {
            ui.data_mut(|data| data.remove_temp::<f32>(id));
        } else if pull.dragged()
            && let Some(at) = pull.interact_pointer_pos()
        {
            // To where the pointer is, and not by how much it moved: a pull past
            // the least height comes back with the pointer.
            let tall = (at.y + CORNER / 2.0 - place.top()).max(line + around);
            ui.data_mut(|data| data.insert_temp(id, tall));
        }

        let visuals = ui.visuals();
        let radius = visuals.widgets.inactive.corner_radius;
        let (fill, edge) = match response.has_focus() {
            true => (theme::SURFACE_SUNKEN, visuals.selection.stroke),
            false if response.hovered() => {
                (Color32::TRANSPARENT, visuals.widgets.hovered.bg_stroke)
            }
            false => (Color32::TRANSPARENT, visuals.widgets.inactive.bg_stroke),
        };
        let ink = match pull.hovered() || pull.dragged() {
            true => theme::TEXT,
            false => theme::TEXT_SUBTLE,
        };
        let painter = ui.painter();
        painter.set(behind, Shape::rect_filled(place, radius, fill));
        painter.rect_stroke(place, radius, edge, StrokeKind::Inside);
        let end = place.max - vec2(4.0, 4.0);
        for long in [7.0, 3.5] {
            let ends = [pos2(end.x - long, end.y), pos2(end.x, end.y - long)];
            painter.line_segment(ends, Stroke::new(1.0, ink));
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2};

    struct Bench {
        ctx: egui::Context,
        text: String,
        time: f64,
    }

    impl Bench {
        fn new() -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut bench = Self {
                ctx,
                text: "one".into(),
                time: 0.0,
            };
            bench.frame(vec![]);
            bench
        }

        /// The height the box takes.
        fn frame(&mut self, events: Vec<Event>) -> f32 {
            self.time += 0.05;
            let input = egui::RawInput {
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut height = 0.0;
            let _ = self.ctx.run_ui(input, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_max_width(200.0);
                let top = ui.cursor().top();
                TextArea::new("it", &mut self.text).show(ui);
                height = ui.cursor().top() - top;
            });
            height
        }

        fn button(&mut self, pos: Pos2, pressed: bool) -> f32 {
            let moved = Event::PointerMoved(pos);
            let button = Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(vec![moved.clone()]);
            self.frame(vec![moved, button])
        }
    }

    #[test]
    fn a_pull_of_the_corner_makes_it_taller_and_two_clicks_put_it_back() {
        let mut bench = Bench::new();
        let rest = bench.frame(vec![]);
        bench.button(pos2(193.0, rest - 7.0), true);
        bench.frame(vec![Event::PointerMoved(pos2(193.0, rest + 53.0))]);
        bench.button(pos2(193.0, rest + 53.0), false);
        let tall = bench.frame(vec![]);
        assert!((tall - rest - 60.0).abs() < 1.0, "{rest} to {tall}");
        bench.time += 2.0;
        for pressed in [true, false, true, false] {
            bench.button(pos2(193.0, tall - 7.0), pressed);
        }
        assert_eq!(bench.frame(vec![]), rest);
    }

    #[test]
    fn a_click_under_the_text_types_in_it() {
        let mut bench = Bench::new();
        let rest = bench.frame(vec![]);
        for pressed in [true, false] {
            bench.button(pos2(100.0, rest - 12.0), pressed);
        }
        bench.frame(vec![Event::Text(" two".into())]);
        assert_eq!(bench.text, "one two");
        // More lines than it shows leave it as tall.
        bench.frame(vec![Event::Text("\n\n\n\n\n\nend".into())]);
        assert_eq!(bench.frame(vec![]), rest);
    }
}
