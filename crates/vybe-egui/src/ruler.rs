//! An angle on a tape that runs under a needle and has no end: after 359° comes 0°.

use egui::emath::Numeric;
use egui::{
    Align2, Color32, CursorIcon, DragValue, EventFilter, FontId, Key, Rect, Response, Sense, Shape,
    Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::glide::Glide;
use crate::widget::{Hint, IconButton};
use crate::{icon, theme};

/// Points of the tape in a degree.
const DEGREE: f32 = 2.0;
const TAPE: f32 = 44.0;
/// Degrees between two marks of a tape without steps.
const MARK: f64 = 5.0;
/// The step while Shift is held.
const SHIFT: f64 = 15.0;
/// How much a stepped tape gives to the hand before it goes to the next step, and
/// the seconds it takes to get there.
const GIVES: f64 = 0.25;
const SNAPS: f64 = 0.03;
/// The fastest a hand throws it, and where it stands, in degrees a second.
const FASTEST: f32 = 1500.0;
const STANDS: f32 = 2.0;
/// Degrees a second at which a click is as strong as it gets.
const STRONG: f64 = 720.0;

/// A name, the number, and under them the tape.
///
/// A drag takes the tape along. Free, it goes on after the hand by its
/// [`inertia`](Ruler::inertia); with a [`step`](Ruler::step) it is stiff, and goes from
/// one to the next. With Shift a free one goes by 15°. The arrows of the keyboard move
/// it, two clicks put it back at its [`rest`](Ruler::rest), and what is typed goes
/// around: 450 is 90.
///
/// ```
/// # use vybe_egui::{egui, ruler::Ruler};
/// # fn show(ui: &mut egui::Ui, turn: &mut f32, light: &mut f32) {
/// Ruler::new("Turn", turn).inertia(1.0).show(ui);
/// let light = Ruler::new("Light", light).step(15.0).show(ui);
/// if let Some(force) = light.click {
///     // A mark went by under the needle: play a click.
/// }
/// # }
/// ```
pub struct Ruler<'a, N: Numeric> {
    name: &'a str,
    value: &'a mut N,
    rest: f64,
    step: f64,
    inertia: Option<f32>,
    signed: bool,
    compact: bool,
    says: &'a str,
}

/// What a [`Ruler`] did in this picture.
pub struct Turned {
    /// Changed when the person changed the angle, by any way.
    pub response: Response,
    /// Whether the hand has the tape.
    pub held: bool,
    /// Degrees the tape was taken, by the hand or by its inertia. They add up past a
    /// whole turn.
    pub by: f64,
    /// A mark went by under the needle, and how fast, from 0 to 1: for a program that
    /// plays a click. It is so too when the program itself turns the angle.
    pub click: Option<f32>,
}

/// The tape between two pictures. Its degrees go on past a turn.
#[derive(Clone, Default)]
struct Tape {
    /// Where the hand has it, or its inertia.
    glide: Glide,
    /// The angle.
    at: f64,
    /// What is under the needle, on its way to the angle.
    shown: f64,
}

/// From half a turn back to half a turn on.
fn short(degrees: f64) -> f64 {
    180.0 - (180.0 - degrees).rem_euclid(360.0)
}

fn wrap(degrees: f64, signed: bool) -> f64 {
    match signed {
        true => short(degrees),
        // A hair under nothing is a whole turn once it is rounded.
        false => degrees.rem_euclid(360.0) % 360.0,
    }
}

fn square(middle: egui::Pos2, side: f32) -> Rect {
    Rect::from_center_size(middle, vec2(side, side))
}

/// The degrees between two marks, and between two numbers.
fn marks(step: f64) -> [f64; 2] {
    let near = match step > 0.0 {
        false => MARK,
        true => ([1.0, 2.0, 5.0, 10.0].map(|many| many * step).into_iter())
            .find(|mark| *mark >= MARK)
            .unwrap_or(MARK),
    };
    let whole = |far: &f64| (far / near - (far / near).round()).abs() < 1e-6;
    let far = [30.0, 45.0, 60.0, 90.0, 120.0].into_iter().find(whole);
    [near, far.unwrap_or(near * (30.0 / near).ceil())]
}

impl<'a, N: Numeric> Ruler<'a, N> {
    /// An angle in degrees, from 0 to 360.
    pub fn new(name: &'a str, value: &'a mut N) -> Self {
        Self {
            name,
            value,
            rest: 0.0,
            step: 0.0,
            inertia: None,
            signed: false,
            compact: false,
            says: "",
        }
    }

    /// From -180 to 180 in place of 0 to 360.
    pub fn signed(mut self) -> Self {
        self.signed = true;
        self
    }

    /// Where the arrow and two clicks put it.
    pub fn rest(mut self, rest: f64) -> Self {
        self.rest = rest;
        self
    }

    /// It goes from one multiple of `degrees` to the next. A turn is made of whole
    /// steps: what does not divide it is taken to the nearest that does.
    pub fn step(mut self, degrees: f64) -> Self {
        self.step = match degrees > 0.0 {
            true => 360.0 / (360.0 / degrees).round().max(1.0),
            false => 0.0,
        };
        self
    }

    /// Seconds a throw takes to fall to a third; 0, and it stops as the hand lets go.
    /// It is half a second for a free tape, and less for one with steps.
    pub fn inertia(mut self, seconds: f32) -> Self {
        self.inertia = Some(seconds.clamp(0.0, 60.0));
        self
    }

    /// In the room of a slider: the tape is as tall as the box of the number, which is
    /// beside it.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// What it turns, for the hint.
    pub fn says(mut self, says: &'a str) -> Self {
        self.says = says;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Turned {
        ui.vertical(|ui| self.lines(ui)).inner
    }

    fn lines(self, ui: &mut Ui) -> Turned {
        let Self { name, signed, .. } = self;
        let before = self.value.to_f64();
        let mut now = before;
        // By its place too: two panels side by side each have an "Angle".
        let id = ui.next_auto_id().with("tape");

        let body = ui.text_style_height(&egui::TextStyle::Body);
        let gap = ui.spacing().item_spacing.x;
        let (wide, tall) = (ui.available_width(), ui.spacing().interact_size.y);
        let mut room = |tall| ui.allocate_exact_size(vec2(wide, tall), Sense::hover()).0;
        // The line of the name, where its arrow is, the box of the number and the tape.
        let (line, spot, field, place) = if self.compact {
            // As `widget::named` over a slider.
            let line = room(body);
            let side = body + 4.0;
            let middle = pos2(line.right() - side / 2.0, line.center().y);
            let below = room(tall);
            let field = below.with_min_x(below.right() - theme::VALUE);
            let place = below.with_max_x(field.left() - gap);
            (line, square(middle, side), field, place)
        } else {
            let line = room(tall);
            let field = line.with_min_x(line.right() - theme::VALUE);
            let side = tall.min(20.0);
            let middle = pos2(field.left() - side, line.center().y);
            (line, square(middle, side), field, room(TAPE))
        };
        let number = number(ui, field, &mut now, signed);
        let mut end = ui.new_child(UiBuilder::new().max_rect(spot));
        if short(now - self.rest).abs() > 1e-3 {
            let says = format!("Reset {name}");
            let button = IconButton::new(icon::RESET).side(spot.width()).says(&says);
            if end.add(button).on_hover_text(&says).clicked() {
                now = wrap(self.rest, signed);
            }
        }
        let words = line.with_max_x(spot.left());
        let middle = egui::Layout::left_to_right(egui::Align::Center);
        let mut words = ui.new_child(UiBuilder::new().max_rect(words).layout(middle));
        words.add(egui::Label::new(name).truncate());

        let response = ui.interact(place, id, Sense::click_and_drag());
        let first = Tape {
            at: now,
            shown: now,
            glide: Glide::at(now as f32),
        };
        let mut tape: Tape = ui.data(|data| data.get_temp(id)).unwrap_or(first);
        let (time, dt, shift) = ui.input(|input| {
            let dt = input.stable_dt.min(0.1);
            (input.time, dt, input.modifiers.shift)
        });

        // Near nothing, where the numbers are fine, however far it went.
        if !tape.glide.held {
            let turns = (tape.at / 360.0).round() * 360.0;
            tape.at -= turns;
            tape.shown -= turns;
            tape.glide.offset.x -= turns as f32;
        }
        let was = tape.at;
        // Someone else turned it: the program, or the number.
        let given = short(now - tape.at);
        if given.abs() > 1e-3 {
            tape.at += given;
            tape.shown += given;
            if !tape.glide.held {
                tape.glide = Glide::at(tape.at as f32);
            }
        }

        let step = match self.step > 0.0 {
            true => self.step,
            false if shift => SHIFT,
            false => 0.0,
        };
        let on = |hand: f64| match step > 0.0 {
            true => (hand / step).round() * step,
            false => hand,
        };
        let fades = (self.inertia).unwrap_or(if self.step > 0.0 { 0.15 } else { 0.5 });
        let held = response.is_pointer_button_down_on() || response.dragged();
        let hand = tape.glide.offset.x;
        let mut turns = false;
        if held {
            // From the press on: a drag of egui begins some points after it.
            let moved = ui.input(|input| input.pointer.delta().x);
            let moved = vec2(moved / DEGREE, 0.0);
            let to = tape.glide.offset - moved;
            // A press that has not moved takes it as it is.
            turns = moved.x != 0.0 || tape.glide.speed.x != 0.0;
            tape.glide.follow(time, to);
        } else if tape.glide.held {
            tape.glide.throw();
            let speed = &mut tape.glide.speed.x;
            *speed = match fades > 0.0 {
                true => speed.clamp(-FASTEST, FASTEST),
                false => 0.0,
            };
            if step > 0.0 && fades > 0.0 {
                // It lands on a step, and slows down only once.
                let from = f64::from(tape.glide.offset.x);
                let lands = on(from + f64::from(*speed * fades));
                *speed = (lands - from) as f32 / fades;
            }
        } else if tape.glide.speed.x != 0.0 {
            tape.glide.go(dt, fades, STANDS);
            turns = true;
        }
        let gone = f64::from(tape.glide.offset.x - hand);
        let mut by = 0.0;
        if turns {
            let to = on(f64::from(tape.glide.offset.x));
            by = to - tape.at;
            tape.at = to;
        }

        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        let mut pressed = 0.0;
        if response.has_focus() {
            let arrows = EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, arrows));
            let count = |keys: [Key; 2]| -> f64 {
                let many = |input: &egui::InputState| keys.map(|key| input.num_presses(key));
                ui.input(many).iter().sum::<usize>() as f64
            };
            pressed =
                count([Key::ArrowUp, Key::ArrowRight]) - count([Key::ArrowDown, Key::ArrowLeft]);
        }
        let back = response.double_clicked();
        if back || pressed != 0.0 {
            let to = match back {
                true => tape.at + short(self.rest - tape.at),
                false if step > 0.0 => on(tape.at) + pressed * step,
                false => tape.at.round() + pressed,
            };
            by += to - tape.at;
            tape.at = to;
            tape.glide = Glide::at(to as f32);
        }
        if by != 0.0 {
            now = wrap(tape.at, signed);
        }

        let gives = match tape.glide.held {
            true => (f64::from(tape.glide.offset.x) - tape.at) * GIVES,
            false => 0.0,
        };
        let (aim, left) = (tape.at + gives, (-f64::from(dt) / SNAPS).exp());
        tape.shown = match step > 0.0 {
            true if (aim - tape.shown).abs() > 0.05 => aim + (tape.shown - aim) * left,
            _ => aim,
        };
        if tape.shown != aim || tape.glide.speed.x != 0.0 {
            ui.ctx().request_repaint();
        }

        let [near, far] = marks(step);
        let every = if step > 0.0 { step } else { near };
        // A hair before a mark is on it: a tape that stands there clicks once.
        let passed = |at: f64| match step > 0.0 {
            true => (at / every).round(),
            false => (at / every + 1e-6).floor(),
        };
        let click = (passed(tape.at) != passed(was)).then(|| {
            let fast = gone.abs().max(given.abs()) / f64::from(dt.max(1e-3));
            (fast / STRONG).min(1.0) as f32
        });
        if now != before {
            *self.value = N::from_f64(now);
        }

        let lit = response.hovered() || held || response.has_focus();
        paint(ui, place, tape.shown, [near, far], signed, lit);
        ui.data_mut(|data| data.insert_temp(id, tape));

        let mut response = response;
        if now != before {
            response.mark_changed();
        }
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::slider(enabled, now, name));
        let response = response.on_hover_cursor(CursorIcon::Grab);
        let response = if held {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            response
        } else {
            let how = match self.step > 0.0 {
                true => "Drag the tape: it goes step by step. Two clicks put it back.",
                false => "Drag the tape, with Shift by 15° at a time. Two clicks put it back.",
            };
            let more = match self.says {
                "" => how.to_owned(),
                says => format!("{says}\n{how}"),
            };
            Hint::new(name).more(&more).over(response)
        };
        Turned {
            response: response | number,
            held,
            by,
            click,
        }
    }
}

/// The box of the number.
fn number(ui: &mut Ui, spot: Rect, now: &mut f64, signed: bool) -> Response {
    let mut typed = *now;
    let number = DragValue::new(&mut typed)
        .speed(1.0)
        // What it reads is rounded, and 360 is 0.
        .custom_formatter(move |at, _| format!("{:.0}", wrap(at.round(), signed) + 0.0))
        .custom_parser(|text| {
            let text = text
                .trim()
                .trim_end_matches('°')
                .replace('−', "-")
                .replace(',', ".");
            text.parse().ok().filter(|at: &f64| at.is_finite())
        })
        .update_while_editing(false)
        .suffix("°");
    let number = ui.put(spot, number);
    // A click in and out types nothing, and what turned meanwhile stays where it is.
    let (field, kept) = (number.id, number.id.with("found"));
    let (typing, changed) = (number.has_focus(), number.changed());
    let found = ui.data_mut(|data| {
        let found = data.get_temp::<f64>(kept);
        if typing && found.is_none() {
            // The text as it opens, which egui keeps from the picture after the click on.
            let text = data.get_temp::<String>(field);
            if let Some(at) = text.and_then(|text| text.parse().ok()) {
                data.insert_temp::<f64>(kept, at);
            }
        } else if !typing && !changed {
            // Not before: egui gives what was typed in two pictures.
            data.remove::<f64>(kept);
        }
        found
    });
    let same = found.is_some_and(|found| short(typed - found).abs() < 0.5);
    if changed && !same {
        *now = wrap(typed, signed);
    }
    number
}

fn paint(ui: &Ui, place: Rect, at: f64, [near, far]: [f64; 2], signed: bool, lit: bool) {
    let painter = ui.painter_at(place);
    let edge = if lit { theme::TEXT } else { theme::BORDER };
    // How tall the marks with a number are, the others and the needle, how large the
    // numbers, and how far their middle is from the top.
    let [named_tall, near_tall, needle, size, down] = match place.height() < TAPE {
        true => [5.0, 3.0, 8.0, 9.5, 8.0],
        false => [16.0, 9.0, 22.0, 11.0, 13.0],
    };
    // Dark is for a field that is typed in.
    painter.rect_filled(place, 4.0, theme::SURFACE_ACTIVE);
    let half = place.width() / 2.0;
    let wide = f64::from(half / DEGREE);
    let fade = |colour: Color32, x: f32| {
        let out = (x - place.center().x).abs() / half;
        colour.gamma_multiply(((1.0 - out) * 3.0).clamp(0.0, 1.0))
    };
    let (first, last) = ((at - wide) / near, (at + wide) / near);
    for i in first.ceil() as i64..=last.floor() as i64 {
        let mark = i as f64 * near;
        let x = place.center().x + (mark - at) as f32 * DEGREE;
        let named = (mark / far - (mark / far).round()).abs() < 1e-6;
        let (tall, colour) = match named {
            true => (named_tall, theme::TEXT_MUTED),
            false => (near_tall, theme::BORDER),
        };
        let line = [pos2(x, place.bottom() - tall), pos2(x, place.bottom())];
        painter.line_segment(line, Stroke::new(1.0, fade(colour, x)));
        if named {
            let words = format!("{:.0}", wrap(mark.round(), signed) + 0.0);
            painter.text(
                pos2(x, place.top() + down),
                Align2::CENTER_CENTER,
                words,
                FontId::monospace(size),
                fade(theme::TEXT_MUTED, x),
            );
        }
    }
    // Under the numbers, so the one it is at is read.
    let (x, top) = (place.center().x, place.bottom() - needle);
    let needle = [pos2(x, top), pos2(x, place.bottom())];
    painter.line_segment(needle, Stroke::new(2.0, theme::TEXT));
    let head = vec![pos2(x - 4.0, top), pos2(x + 4.0, top), pos2(x, top + 6.0)];
    painter.add(Shape::convex_polygon(head, theme::TEXT, Stroke::NONE));
    let edge = Stroke::new(1.0, edge);
    painter.rect_stroke(place, 4.0, edge, egui::StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

    struct Bench {
        ctx: egui::Context,
        angle: f64,
        step: f64,
        inertia: f32,
        time: f64,
        clicks: usize,
        by: f64,
        place: Rect,
        compact: bool,
    }

    impl Bench {
        fn new(step: f64, inertia: f32) -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut bench = Self {
                ctx,
                angle: 0.0,
                step,
                inertia,
                time: 0.0,
                clicks: 0,
                by: 0.0,
                place: Rect::NOTHING,
                compact: false,
            };
            bench.frame(vec![]);
            bench
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            let input = RawInput {
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            let _ = ctx.run_ui(input, |ui| {
                ui.set_max_width(300.0);
                let ruler = Ruler::new("Angle", &mut self.angle).step(self.step);
                let ruler = ruler.inertia(self.inertia);
                let ruler = match self.compact {
                    true => ruler.compact(),
                    false => ruler,
                };
                let turned = ruler.show(ui);
                self.place = turned.response.rect;
                self.by += turned.by;
                self.clicks += usize::from(turned.click.is_some());
            });
        }

        fn wait(&mut self, seconds: f64) {
            (0..(seconds * 60.0) as usize).for_each(|_| self.frame(vec![]));
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        /// A drag of `x` points in `pictures`, let go while it moves or after a rest.
        fn drag(&mut self, x: f32, pictures: usize, rests: bool) {
            let from = pos2(150.0, self.place.bottom() - 10.0);
            self.button(from, true);
            for i in 1..=pictures {
                let gone = vec2(x * i as f32 / pictures as f32, 0.0);
                self.frame(vec![Event::PointerMoved(from + gone)]);
            }
            if rests {
                self.wait(0.3);
            }
            self.button(from + vec2(x, 0.0), false);
        }
    }

    #[test]
    fn the_tape_goes_with_the_hand_and_has_no_end() {
        let mut bench = Bench::new(0.0, 0.0);
        bench.drag(-100.0, 20, true);
        assert!((bench.angle - 50.0).abs() < 0.01, "{}", bench.angle);
        bench.drag(140.0, 20, true);
        assert!((bench.angle - 340.0).abs() < 0.01, "{}", bench.angle);
        assert!((bench.by + 20.0).abs() < 0.01, "{}", bench.by);
        bench.wait(1.0);
        assert!((bench.angle - 340.0).abs() < 0.01);
    }

    #[test]
    fn thrown_it_goes_on_as_far_as_its_inertia_says() {
        let gone = |inertia| {
            let mut bench = Bench::new(0.0, inertia);
            bench.drag(-60.0, 12, false);
            bench.wait(8.0);
            let stands = bench.by;
            bench.wait(0.5);
            assert_eq!(bench.by, stands);
            stands
        };
        let (none, some, more) = (gone(0.0), gone(0.3), gone(0.9));
        assert!((none - 30.0).abs() < 0.01, "{none}");
        assert!(some > 45.0 && more > some + 50.0, "{some} {more}");
    }

    #[test]
    fn with_a_step_it_stands_only_on_steps_and_clicks_at_each() {
        for inertia in [0.0, 0.15, 0.6] {
            let mut bench = Bench::new(15.0, inertia);
            bench.drag(-70.0, 12, false);
            bench.wait(6.0);
            let steps = bench.angle / 15.0;
            assert!((steps - steps.round()).abs() < 1e-6, "{}", bench.angle);
            assert!(steps >= 2.0);
            assert_eq!(bench.clicks, steps.round() as usize, "{inertia}");
        }
    }

    #[test]
    fn compact_it_turns_the_same_in_the_room_of_a_slider() {
        let mut bench = Bench::new(0.0, 0.0);
        let tall = bench.place.height();
        bench.compact = true;
        bench.frame(vec![]);
        assert!(bench.place.height() < tall);
        bench.drag(-100.0, 20, true);
        assert!((bench.angle - 50.0).abs() < 0.01, "{}", bench.angle);
    }

    #[test]
    fn a_press_stops_it() {
        let mut bench = Bench::new(0.0, 2.0);
        bench.drag(-60.0, 12, false);
        bench.wait(0.2);
        bench.button(pos2(150.0, bench.place.bottom() - 10.0), true);
        let stopped = bench.by;
        bench.wait(0.3);
        bench.button(pos2(150.0, bench.place.bottom() - 10.0), false);
        bench.wait(1.0);
        assert_eq!(bench.by, stopped);
    }

    #[test]
    fn a_click_in_the_number_and_out_leaves_what_turns() {
        let mut bench = Bench::new(0.0, 0.0);
        let turn = |bench: &mut Bench, events| {
            let before = bench.angle;
            bench.frame(events);
            assert!((bench.angle - before).abs() < 1e-6, "{}", bench.angle);
            bench.angle += 1.0;
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for pos in [pos2(270.0, 10.0), pos2(150.0, 300.0)] {
            turn(&mut bench, vec![Event::PointerMoved(pos)]);
            turn(&mut bench, vec![button(pos, true)]);
            turn(&mut bench, vec![button(pos, false)]);
            (0..30).for_each(|_| turn(&mut bench, vec![]));
        }
        // And what is typed is taken.
        let pos = pos2(270.0, 10.0);
        bench.button(pos, true);
        bench.button(pos, false);
        bench.wait(0.1);
        bench.frame(vec![Event::Text("450".into())]);
        bench.button(pos2(150.0, 300.0), true);
        bench.button(pos2(150.0, 300.0), false);
        assert_eq!(bench.angle, 90.0);
    }

    #[test]
    fn it_follows_a_program_that_turns_it() {
        let mut bench = Bench::new(0.0, 0.5);
        for i in 1..=100 {
            bench.angle = wrap(f64::from(i) * 4.0, false);
            bench.frame(vec![]);
        }
        assert_eq!((bench.angle, bench.by), (40.0, 0.0));
        assert_eq!(bench.clicks, 80);
    }

    #[test]
    fn an_angle_goes_around() {
        let both = |at| (wrap(at, false), wrap(at, true));
        assert_eq!(both(450.0), (90.0, 90.0));
        assert_eq!(both(-90.0), (270.0, -90.0));
        assert_eq!(both(180.0), (180.0, 180.0));
        assert!(wrap(-1e-20, false) < 360.0);
        assert_eq!(marks(0.0), [5.0, 30.0]);
        assert_eq!(marks(15.0), [15.0, 30.0]);
        assert_eq!(marks(45.0), [45.0, 45.0]);
        assert_eq!(marks(1.0), [5.0, 30.0]);
    }
}
