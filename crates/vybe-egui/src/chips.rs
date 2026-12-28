//! Things in an order, as small outlines side by side: one is chosen by a click and goes
//! to another place by a drag, with a line that shows where. It takes the width it has, so
//! twenty stand in the room of a few rows.
//!
//! The program gives them in their order, and is told what was asked for.

use egui::{
    Align2, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, StrokeKind, TextStyle, Ui, WidgetInfo,
    WidgetType, pos2, vec2,
};

use crate::{icon, theme};

/// The least a chip is wide, and how tall it is.
const SIDE: f32 = 32.0;
const GAP: f32 = 5.0;

/// One of them. Every chip is an outline: what tells two kinds apart is the shape alone, and
/// a fill is what the pointer and the choice give.
#[derive(Clone, Debug, Default)]
pub struct Chip {
    /// A letter or two, different in each: it is how a drag knows its own.
    pub name: String,
    /// Of the other kind, with round ends.
    pub round: bool,
    pub selected: bool,
    /// As under the pointer: it is over the same thing somewhere else.
    pub lit: bool,
    /// What the pointer over it reads.
    pub hint: String,
}

/// What the pointer asked for in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub clicked: Option<usize>,
    /// The one the pointer is over.
    pub over: Option<usize>,
    /// Which one, and its place once it is out of the old one: `remove`, then `insert`.
    pub moved: Option<(usize, usize)>,
    pub added: bool,
}

pub struct Chips<'a> {
    id: Id,
    chips: &'a [Chip],
    adds: &'a str,
}

impl<'a> Chips<'a> {
    pub fn new(id: impl egui::AsId, chips: &'a [Chip]) -> Self {
        Self {
            id: Id::new(("vybe-egui chips", id)),
            chips,
            adds: "",
        }
    }

    /// A last place with a plus, and what the pointer over it reads.
    pub fn adds(mut self, says: &'a str) -> Self {
        self.adds = says;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Asked {
        let font = TextStyle::Monospace.resolve(ui.style());
        let names = self.chips.iter().map(|chip| {
            let name = chip.name.clone();
            ui.painter().layout_no_wrap(name, font.clone(), theme::TEXT)
        });
        let names: Vec<_> = names.collect();
        let widest = names.iter().map(|name| name.size().x + 12.0);
        let size = vec2(widest.fold(SIDE, f32::max), SIDE);
        let places = self.chips.len() + usize::from(!self.adds.is_empty());
        let line = in_a_line(ui.available_width(), size.x);
        let lines = places.div_ceil(line) as f32;
        let tall = (lines * (SIDE + GAP) - GAP).max(0.0);
        let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        let place = |i: usize| {
            let at = vec2((i % line) as f32, (i / line) as f32) * (size + egui::Vec2::splat(GAP));
            Rect::from_min_size(room.min + at, size)
        };

        let mut asked = Asked::default();
        for (i, (chip, name)) in self.chips.iter().zip(names).enumerate() {
            let rect = place(i);
            let response = ui.interact(rect, self.id.with(&chip.name), Sense::click_and_drag());
            response.widget_info(|| {
                let kind = WidgetType::SelectableLabel;
                WidgetInfo::selected(kind, ui.is_enabled(), chip.selected, &chip.name)
            });
            if response.clicked() {
                asked.clicked = Some(i);
            }
            if response.contains_pointer() {
                asked.over = Some(i);
            }
            let fill = match () {
                () if chip.selected => theme::RAIL,
                () if chip.lit || response.contains_pointer() => theme::SURFACE_ACTIVE,
                () => egui::Color32::TRANSPARENT,
            };
            let edge = match chip.selected || response.has_focus() {
                true => Stroke::new(2.0, theme::TEXT),
                false => Stroke::new(1.0, theme::BORDER),
            };
            let corner = if chip.round { SIDE / 2.0 } else { 5.0 };
            (ui.painter()).rect(rect, corner, fill, edge, StrokeKind::Inside);
            let at = Align2::CENTER_CENTER.anchor_size(rect.center(), name.size());
            ui.painter().galley(at.min, name.clone(), theme::TEXT);

            if let Some(at) = response.interact_pointer_pos()
                && (response.dragged() || response.drag_stopped())
                && room.expand(SIDE).contains(at)
            {
                let gap = gap(at - room.min.to_vec2(), size, line, self.chips.len());
                let to = lands(i, gap);
                if response.drag_stopped() {
                    asked.moved = to.map(|to| (i, to));
                } else {
                    if to.is_some() {
                        mark(ui, place, gap, line, self.chips.len());
                    }
                    // What is carried follows the pointer.
                    let layer = LayerId::new(Order::Tooltip, self.id.with("carried"));
                    let painter = ui.ctx().layer_painter(layer);
                    let rect = Rect::from_center_size(at, size);
                    let edge = Stroke::new(2.0, theme::TEXT);
                    painter.rect(rect, corner, theme::RAIL, edge, StrokeKind::Inside);
                    let at = Align2::CENTER_CENTER.anchor_size(at, name.size());
                    painter.galley(at.min, name, theme::TEXT);
                }
            } else if !chip.hint.is_empty() {
                response.on_hover_text(&chip.hint);
            }
        }

        if !self.adds.is_empty() {
            let rect = place(self.chips.len());
            let response = ui.interact(rect, self.id.with("adds"), Sense::click());
            response.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), self.adds)
            });
            let colour = match response.contains_pointer() || response.has_focus() {
                true => {
                    ui.painter().rect_filled(rect, 5.0, theme::SURFACE_ACTIVE);
                    theme::TEXT
                }
                false => theme::TEXT_MUTED,
            };
            icon::paint(ui, rect.center(), icon::PLUS, 16.0, colour);
            asked.added = response.on_hover_text(self.adds).clicked();
        }
        asked
    }
}

/// How many stand in a line, one at least.
fn in_a_line(room: f32, wide: f32) -> usize {
    // A hair more, for a room that is the exact sum of them.
    (((room + GAP + 0.01) / (wide + GAP)) as usize).max(1)
}

/// The gap nearest to a point of the room, from the one before the first to the one after
/// the last.
fn gap(at: Pos2, size: egui::Vec2, line: usize, count: usize) -> usize {
    let down = (at.y / (size.y + GAP)).floor().max(0.0) as usize;
    let down = down.min(count.saturating_sub(1) / line);
    let along = ((at.x + GAP / 2.0) / (size.x + GAP)).round().max(0.0) as usize;
    (down * line + along.min(line)).min(count)
}

/// The place the chip `me` has once let go in a gap, and none on either side of itself.
fn lands(me: usize, gap: usize) -> Option<usize> {
    match gap {
        gap if gap == me || gap == me + 1 => None,
        gap if gap > me => Some(gap - 1),
        gap => Some(gap),
    }
}

/// The line that shows a gap, beside the chip before it at the end of a line.
fn mark(ui: &Ui, place: impl Fn(usize) -> Rect, gap: usize, line: usize, count: usize) {
    let ends = gap > 0 && (gap == count || gap.is_multiple_of(line));
    let pointer = ui.input(|input| input.pointer.hover_pos());
    // Between two lines the gap is one, and it shows on the line the pointer is on.
    let above = ends && pointer.is_none_or(|at| at.y < place(gap).top() || gap == count);
    let (x, rect) = match above {
        true => (place(gap - 1).right() + GAP / 2.0, place(gap - 1)),
        false => (place(gap).left() - GAP / 2.0, place(gap)),
    };
    let (from, to) = (pos2(x, rect.top()), pos2(x, rect.bottom()));
    ui.painter()
        .line_segment([from, to], Stroke::new(2.0, theme::TEXT));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: egui::Vec2 = vec2(SIDE, SIDE);

    #[test]
    fn a_line_holds_what_fits_and_one_at_least() {
        assert_eq!(in_a_line(7.0 * SIDE + 6.0 * GAP, SIDE), 7);
        assert_eq!(in_a_line(7.0 * SIDE + 6.0 * GAP - 1.0, SIDE), 6);
        assert_eq!(in_a_line(3.0, SIDE), 1);
    }

    #[test]
    fn the_nearest_gap_is_found_on_every_line() {
        let gap = |x: f32, y: f32| gap(pos2(x, y), SIZE, 4, 6);
        assert_eq!((gap(-9.0, 5.0), gap(10.0, 5.0), gap(25.0, 5.0)), (0, 0, 1));
        // Past the end of the first line, and on the second.
        assert_eq!(
            (gap(900.0, 5.0), gap(2.0, 50.0), gap(900.0, 50.0)),
            (4, 4, 6)
        );
        // Under the last line is still the last.
        assert_eq!(gap(40.0, 400.0), 5);
    }

    #[test]
    fn what_is_told_moves_it_there() {
        let moved = |me: usize, gap: usize| {
            let mut all = vec!['a', 'b', 'c', 'd'];
            if let Some(to) = lands(me, gap) {
                let one = all.remove(me);
                all.insert(to, one);
            }
            all.into_iter().collect::<String>()
        };
        assert_eq!(
            (moved(0, 2).as_str(), moved(0, 4).as_str()),
            ("bacd", "bcda")
        );
        assert_eq!(
            (moved(3, 0).as_str(), moved(2, 1).as_str()),
            ("dabc", "acbd")
        );
        // On either side of itself it stays.
        assert_eq!(
            (moved(1, 1).as_str(), moved(1, 2).as_str()),
            ("abcd", "abcd")
        );
    }

    #[test]
    fn a_click_chooses_and_a_drag_carries() {
        use egui::{Event, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let chips = ["A", "B", "C", "D"].map(|name| Chip {
            name: name.into(),
            ..Chip::default()
        });
        let mut time = 0.0;
        let mut run = |events: Vec<Event>| {
            time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut asked = Asked::default();
            let _ = ctx.run_ui(input, |ui| {
                asked = Chips::new("chips", &chips).adds("Add").show(ui);
            });
            asked
        };
        let press = |pos: Pos2, pressed: bool| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let on = |i: f32| pos2(i * (SIDE + GAP) + SIDE / 2.0, SIDE / 2.0);
        run(vec![Event::PointerMoved(on(1.0))]);
        assert_eq!(run(vec![]).over, Some(1));
        run(vec![press(on(1.0), true)]);
        assert_eq!(run(vec![press(on(1.0), false)]).clicked, Some(1));
        run(vec![Event::PointerMoved(on(0.0))]);
        run(vec![press(on(0.0), true)]);
        let past = on(2.0) + vec2(10.0, 0.0);
        run(vec![Event::PointerMoved(past)]);
        let asked = run(vec![press(past, false)]);
        assert_eq!((asked.moved, asked.clicked), (Some((0, 2)), None));
        run(vec![Event::PointerMoved(on(4.0))]);
        run(vec![press(on(4.0), true)]);
        assert!(run(vec![press(on(4.0), false)]).added);
    }
}
