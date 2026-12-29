//! A value turned like the knob of an instrument, for many of them in little
//! room.

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::{
    Align2, CursorIcon, DragValue, EventFilter, FontId, Key, Painter, Pos2, Response, Sense, Shape,
    Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::widget::Hint;
use crate::{icon, theme};

/// How tall it is: its name, the dial and the number.
pub const HEIGHT: f32 = 76.0;
const NAME: f32 = 16.0;
const DIAL: f32 = 42.0;
/// Points of a drag from one end of the range to the other.
const TRAVEL: f64 = 160.0;
/// The most points of a drag from a value to the next. With few of them, as octaves,
/// the whole travel would leave the hand moving with nothing to see.
const STEP: f64 = 16.0;
/// From one end to the other it turns three quarters, open at the bottom.
const TURN: f32 = 0.75 * std::f32::consts::TAU;

/// A name, a dial and the number under it, in the middle of the width it has.
///
/// A drag up turns it up and a drag down, down; Shift makes it slower. To the side
/// it does nothing: a thumb goes in an arc, and what it drifts would take away from
/// what it turns. The arrow keys turn it too. Away from its [`rest`](Knob::rest), an
/// arrow at the end of the number puts it back, as two clicks on the dial do. The
/// number is dragged or typed in, as any other.
///
/// ```
/// # use vybe_egui::{egui, knob::Knob, row::cells};
/// # fn show(ui: &mut egui::Ui, tone: &mut f32, octave: &mut i32) {
/// cells(ui, 2, 56.0, |ui, i| {
///     match i {
///         0 => Knob::new("Tone", tone, 0.0..=1.0).rest(0.5).show(ui),
///         _ => Knob::new("Octave", octave, -2..=2).decimals(0).show(ui),
///     };
/// });
/// # }
/// ```
pub struct Knob<'a, N: Numeric> {
    name: &'a str,
    value: &'a mut N,
    range: RangeInclusive<N>,
    rest: Option<N>,
    decimals: usize,
    suffix: &'a str,
    says: &'a str,
}

impl<'a, N: Numeric> Knob<'a, N> {
    pub fn new(name: &'a str, value: &'a mut N, range: RangeInclusive<N>) -> Self {
        Self {
            name,
            value,
            range,
            rest: None,
            decimals: 2,
            suffix: "",
            says: "",
        }
    }

    /// Where the arrow and two clicks put it.
    pub fn rest(mut self, rest: N) -> Self {
        self.rest = Some(rest);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// After the number: "s".
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// What it does, for the hint: a knob has room for one word.
    pub fn says(mut self, says: &'a str) -> Self {
        self.says = says;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (low, high) = (self.range.start().to_f64(), self.range.end().to_f64());
        let span = high - low;
        let size = vec2(ui.available_width(), HEIGHT);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        let top = place.with_max_y(place.top() + NAME + DIAL);
        let wide = top.shrink2(vec2(((top.width() - 64.0) / 2.0).max(0.0), 0.0));
        let id = ui.id().with(("knob", self.name));
        let mut dial = ui.interact(wide, id, Sense::click_and_drag());

        let before = self.value.to_f64();
        let mut now = before;
        if dial.drag_started() {
            // What the hand turned, before it is rounded to what is shown.
            ui.data_mut(|data| data.insert_temp(id, before));
        }
        // A range of one value has nowhere to turn to.
        if dial.dragged() && span > 0.0 {
            let up = -dial.drag_delta().y;
            let fine = ui.input(|input| if input.modifiers.shift { 0.1 } else { 1.0 });
            let steps = span * 10.0_f64.powi(self.decimals as i32);
            let travel = TRAVEL.min(steps * STEP);
            let turned = ui.data(|data| data.get_temp(id)).unwrap_or(before)
                + f64::from(up) * fine * span / travel;
            let turned = turned.clamp(low, high);
            ui.data_mut(|data| data.insert_temp(id, turned));
            now = turned;
        }
        if dial.clicked() || dial.drag_started() {
            dial.request_focus();
        }
        if dial.has_focus() {
            let arrows = EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, arrows));
            let count = |keys: [Key; 2]| -> f64 {
                ui.input(|input| keys.map(|key| input.num_presses(key)).iter().sum::<usize>())
                    as f64
            };
            let steps =
                count([Key::ArrowUp, Key::ArrowRight]) - count([Key::ArrowDown, Key::ArrowLeft]);
            let step = (span / 100.0).max(0.1_f64.powi(self.decimals as i32));
            now = (now + steps * step).clamp(low, high);
        }
        if let Some(rest) = self.rest.filter(|_| dial.double_clicked()) {
            now = rest.to_f64();
        }
        if now != before {
            let parts = 10.0_f64.powi(self.decimals as i32);
            *self.value = N::from_f64((now * parts).round() / parts);
        }

        let near = dial.hovered() || dial.dragged() || dial.has_focus();
        let share = |value: f64| match span > 0.0 {
            true => ((value - low) / span).clamp(0.0, 1.0) as f32,
            false => 0.0,
        };
        // A range on both sides of nothing is filled from there.
        let from = share(0.0_f64.clamp(low, high));
        let middle = pos2(top.center().x, top.top() + NAME + DIAL / 2.0);
        paint(ui.painter(), middle, from, share(self.value.to_f64()), near);
        ui.painter().text(
            top.center_top() + vec2(0.0, NAME / 2.0),
            Align2::CENTER_CENTER,
            self.name,
            FontId::proportional(12.0),
            if near { theme::TEXT } else { theme::TEXT_MUTED },
        );

        let line = place.with_min_y(place.bottom() - 18.0);
        let mut foot = ui.new_child(UiBuilder::new().max_rect(line).layout(
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        ));
        let widgets = &mut foot.visuals_mut().widgets;
        // A box about each number would be louder than the dials.
        widgets.inactive.bg_stroke = Stroke::NONE;
        widgets.inactive.fg_stroke.color = theme::TEXT;
        let number = DragValue::new(self.value)
            .range(self.range)
            .speed(span / 400.0)
            .fixed_decimals(self.decimals)
            .suffix(self.suffix);
        let number = foot.add(number);

        // On the box of the number, after it, so it comes and goes and nothing moves.
        // While it is typed in, the box is all for the text.
        let away = self.rest.filter(|rest| *rest != *self.value);
        if let Some(rest) = away.filter(|_| !number.has_focus()) {
            let spot = number.rect.with_min_x(number.rect.right() - 14.0);
            let says = format!("Reset {}", self.name);
            let back = ui.interact(spot, id.with("reset"), Sense::click());
            let enabled = ui.is_enabled();
            back.widget_info(|| WidgetInfo::labeled(egui::WidgetType::Button, enabled, &says));
            let near = back.hovered() || back.has_focus();
            if near {
                let ground = egui::Rect::from_center_size(spot.center(), vec2(14.0, 14.0));
                ui.painter().rect_filled(ground, 3.0, theme::RAIL);
            }
            let colour = if near {
                theme::TEXT
            } else {
                theme::TEXT_SUBTLE
            };
            let (middle, font) = (Align2::CENTER_CENTER, FontId::proportional(9.0));
            ui.painter()
                .text(spot.center(), middle, icon::RESET, font, colour);
            let back = back.on_hover_cursor(CursorIcon::PointingHand);
            if back.on_hover_text(&says).clicked() {
                *self.value = rest;
            }
        }

        let value = self.value.to_f64();
        if value != before {
            dial.mark_changed();
        }
        let (name, enabled) = (self.name, ui.is_enabled());
        dial.widget_info(|| WidgetInfo::slider(enabled, value, name));
        let dial = dial.on_hover_cursor(CursorIcon::ResizeVertical);
        if dial.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            return dial | number;
        }
        let back = "Drag it up or down, with Shift for less at a time. Two clicks put it back.";
        let more = match self.says {
            "" => back.to_owned(),
            says => format!("{says}\n{back}"),
        };
        Hint::new(name).more(&more).over(dial) | number
    }
}

/// The dial, turned to `now`, with its arc filled `from` where it counts.
fn paint(painter: &Painter, middle: Pos2, from: f32, now: f32, near: bool) {
    const ARC: f32 = 17.0;
    const CAP: f32 = 11.5;
    let around = |share: f32, far: f32| {
        // From the lower left, by the top.
        let angle =
            std::f32::consts::FRAC_PI_2 + (std::f32::consts::TAU - TURN) / 2.0 + share * TURN;
        middle + far * vec2(angle.cos(), angle.sin())
    };
    let arc = |a: f32, b: f32, colour| {
        let parts = ((b - a) * 40.0).ceil().max(1.0);
        let points = (0..=parts as usize).map(|i| around(a + (b - a) * i as f32 / parts, ARC));
        Shape::line(points.collect(), Stroke::new(3.0, colour))
    };
    painter.add(arc(0.0, 1.0, theme::RAIL));
    if (now - from).abs() > 0.002 {
        painter.add(arc(from.min(now), from.max(now), theme::TEXT));
    }
    let (fill, edge) = match near {
        true => (theme::RAIL, theme::TEXT),
        false => (theme::SURFACE_ACTIVE, theme::BORDER),
    };
    painter.circle(middle, CAP, fill, Stroke::new(1.0, edge));
    let hand = [around(now, 4.0), around(now, 9.5)];
    painter.line_segment(hand, Stroke::new(2.0, theme::TEXT));
}

/// Where the dial of a knob is in the place it takes, for a test that turns it.
#[cfg(test)]
fn dial(place: egui::Rect) -> Pos2 {
    place.center_top() + vec2(0.0, NAME + DIAL / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn a_range_of_one_value_is_drawn_and_keeps_it() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut value = 2.0_f32;
        let at = pos2(40.0, 40.0);
        let press = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        let mut dragged = false;
        for events in [
            vec![Event::PointerMoved(at)],
            vec![press],
            vec![Event::PointerMoved(at - vec2(0.0, 20.0))],
            vec![Event::PointerMoved(at - vec2(0.0, 30.0))],
        ] {
            let input = RawInput {
                events,
                ..Default::default()
            };
            let shown = ctx.run_ui(input, |ui| {
                ui.set_max_width(80.0);
                dragged |= Knob::new("Still", &mut value, 2.0..=2.0).show(ui).dragged();
            });
            // An empty text has no place of its own.
            let lost = |shown: &egui::epaint::ClippedShape| {
                !matches!(shown.shape, Shape::Text(_))
                    && shown.shape.visual_bounding_rect().any_nan()
            };
            assert!(!shown.shapes.iter().any(lost), "a part is drawn nowhere");
        }
        assert!(dragged, "the hand is on the dial");
        assert_eq!(value, 2.0);
    }

    struct Bench {
        ctx: egui::Context,
        tone: f32,
        octave: i32,
        time: f64,
        shift: bool,
    }

    impl Bench {
        fn new() -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut bench = Self {
                ctx,
                tone: 0.5,
                octave: 0,
                time: 0.0,
                shift: false,
            };
            bench.frame(vec![]);
            bench
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.05;
            let modifiers = Modifiers {
                shift: self.shift,
                ..Default::default()
            };
            let input = RawInput {
                time: Some(self.time),
                events,
                modifiers,
                ..Default::default()
            };
            let _ = self.ctx.run_ui(input, |ui| {
                ui.set_max_width(80.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                Knob::new("Tone", &mut self.tone, 0.0..=1.0)
                    .rest(0.5)
                    .show(ui);
                Knob::new("Octave", &mut self.octave, -2..=2)
                    .decimals(0)
                    .show(ui);
            });
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            let button = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![button]);
        }

        fn drag(&mut self, from: Pos2, by: egui::Vec2) {
            self.button(from, true);
            for i in 1..=10 {
                self.frame(vec![Event::PointerMoved(from + by * (i as f32 / 10.0))]);
            }
            self.button(from + by, false);
            self.time += 1.0;
        }
    }

    fn at(row: usize) -> Pos2 {
        let corner = pos2(0.0, row as f32 * HEIGHT);
        dial(egui::Rect::from_min_size(corner, vec2(80.0, HEIGHT)))
    }

    #[test]
    fn up_turns_it_up_and_two_clicks_put_it_back() {
        let mut bench = Bench::new();
        bench.drag(at(0), vec2(0.0, -40.0));
        assert!((bench.tone - 0.75).abs() < 0.03, "{}", bench.tone);
        bench.drag(at(0), vec2(0.0, 40.0));
        assert!((bench.tone - 0.5).abs() < 0.05, "{}", bench.tone);
        bench.drag(at(0), vec2(0.0, -300.0));
        assert_eq!(bench.tone, 1.0);
        bench.shift = true;
        bench.drag(at(0), vec2(0.0, 80.0));
        assert!((bench.tone - 0.95).abs() < 0.02, "{}", bench.tone);
        bench.shift = false;
        for pressed in [true, false, true, false] {
            bench.button(at(0), pressed);
        }
        assert_eq!((bench.tone, bench.octave), (0.5, 0));
    }

    #[test]
    fn to_the_side_it_stays() {
        for side in [-40.0, 40.0] {
            let mut bench = Bench::new();
            bench.drag(at(0), vec2(side, 0.0));
            assert_eq!(bench.tone, 0.5);
            bench.drag(at(0), vec2(side, -40.0));
            assert!((bench.tone - 0.75).abs() < 0.03, "{}", bench.tone);
        }
    }

    #[test]
    fn the_arrow_by_the_number_puts_it_back_and_goes() {
        let mut bench = Bench::new();
        let arrow = pos2(73.0, HEIGHT - 9.0);
        for start in [0.9, 0.5] {
            bench.tone = start;
            for pressed in [true, false] {
                bench.button(arrow, pressed);
            }
            assert_eq!(bench.tone, 0.5);
        }
    }

    #[test]
    fn whole_numbers_go_one_by_one_and_the_arrows_turn_it() {
        let mut bench = Bench::new();
        bench.drag(at(1), vec2(0.0, -STEP as f32));
        assert_eq!((bench.tone, bench.octave), (0.5, 1));
        bench.frame(vec![Event::Key {
            key: Key::ArrowUp,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        assert_eq!(bench.octave, 2);
    }
}
