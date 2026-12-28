//! A scroll that goes on after the finger that threw it, as on a phone.
//!
//! It is asked for: a program of the desktop has no use for it. Only a finger throws;
//! the wheel, the trackpad and the bar are as egui and the system have them.

use egui::scroll_area::{DragScroll, ScrollArea, ScrollAreaOutput, ScrollSource};
use egui::{Id, Rect, Sense, Ui, Vec2, Vec2b};

/// Seconds a throw takes to fall to a third, as the lists of iOS do.
const FADES: f32 = 0.5;
/// Points a second under which it stands.
const STANDS: f32 = 12.0;
/// The seconds before the finger leaves that say how fast it went. A slow screen has
/// few pictures in them, so the last two count however old the first is.
const LOOKS_BACK: f64 = 0.1;

#[derive(Clone, Default)]
pub(crate) struct Glide {
    /// Where the area was, for the finger to be felt before what is in it.
    room: Option<Rect>,
    pub(crate) offset: Vec2,
    pub(crate) held: bool,
    /// Where the finger had it, and when.
    trail: Vec<(f64, Vec2)>,
    pub(crate) speed: Vec2,
}

impl Glide {
    /// Still, and along x alone.
    #[cfg(feature = "theme")]
    pub(crate) fn at(x: f32) -> Self {
        Self {
            offset: Vec2::new(x, 0.0),
            ..Self::default()
        }
    }

    /// The finger has it at `offset`.
    pub(crate) fn follow(&mut self, now: f64, offset: Vec2) {
        if !self.held {
            self.trail.clear();
            self.trail.push((now, self.offset));
        }
        (self.held, self.speed, self.offset) = (true, Vec2::ZERO, offset);
        self.trail.push((now, offset));
        while self.trail.len() > 2 && now - self.trail[1].0 >= LOOKS_BACK {
            self.trail.remove(0);
        }
    }

    /// The finger left: it goes on as fast as it went.
    pub(crate) fn throw(&mut self) {
        self.held = false;
        if let (Some(first), Some(last)) = (self.trail.first(), self.trail.last()) {
            let gone = (last.0 - first.0) as f32;
            if gone > 0.0 {
                self.speed = (last.1 - first.1) / gone;
            }
        }
    }

    /// Goes on for `dt` seconds, as far however many pictures they are shown in. It
    /// falls to a third in `fades` seconds, and under `stands` it stands.
    pub(crate) fn go(&mut self, dt: f32, fades: f32, stands: f32) {
        let lost = -(-dt / fades).exp_m1();
        self.offset += self.speed * fades * lost;
        self.speed *= 1.0 - lost;
        if self.speed.length() < stands {
            self.speed = Vec2::ZERO;
        }
    }
}

/// Shows a scroll area that a finger throws, along x, along y or both: `ways`, which
/// the area takes too. The other way it stays still. A touch stops it.
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// use vybe_egui::glide::glide;
/// glide(ui, [false, true], egui::ScrollArea::vertical(), |ui| {
///     for line in 0..100 {
///         ui.label(line.to_string());
///     }
/// });
/// # });
/// ```
pub fn glide<R>(
    ui: &mut Ui,
    ways: impl Into<Vec2b>,
    area: ScrollArea,
    add: impl FnOnce(&mut Ui) -> R,
) -> ScrollAreaOutput<R> {
    let ways = ways.into();
    let mut area = area.scroll(ways);
    let id: Id = ui.next_auto_id().with("glide");
    let mut glide: Glide = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let (now, dt, touch, screen) = ui.input(|input| {
        let dt = input.stable_dt.min(0.1);
        (
            input.time,
            dt,
            input.any_touches(),
            input.has_touch_screen(),
        )
    });

    // Before what is in it, which so takes the finger first where it wants it.
    let finger = (glide.room.filter(|_| screen && ui.is_enabled()))
        .map(|room| ui.interact(room, id, Sense::DRAG));
    let drags = finger.as_ref().is_some_and(|finger| finger.dragged());
    if drags && (touch || glide.held) {
        let moved = ui.input(|input| input.pointer.delta()) * ways.to_vec2();
        glide.follow(now, glide.offset - moved);
    } else if glide.held {
        glide.throw();
    } else if glide.speed != Vec2::ZERO {
        let stops = |room: Rect| {
            ui.input(|input| {
                let at = input.pointer.interact_pos();
                (input.pointer.any_pressed() && at.is_some_and(|at| room.contains(at)))
                    || input.smooth_scroll_delta() != Vec2::ZERO
            })
        };
        match glide.room.is_some_and(stops) {
            true => glide.speed = Vec2::ZERO,
            false => glide.go(dt, FADES, STANDS),
        }
    }
    let asked = (glide.held || glide.speed != Vec2::ZERO).then_some(glide.offset);
    if let Some(offset) = asked {
        if ways.x {
            area = area.horizontal_scroll_offset(offset.x);
        }
        if ways.y {
            area = area.vertical_scroll_offset(offset.y);
        }
    }

    let own = ScrollSource {
        drag: DragScroll::Never,
        ..Default::default()
    };
    let shown = area.scroll_source(own).show(ui, add);
    let most = (shown.content_size - shown.inner_rect.size()).max(Vec2::ZERO);
    glide.offset = shown.state.offset.clamp(Vec2::ZERO, most);
    // At an end it has nowhere to go.
    if let Some(asked) = asked {
        for way in 0..2 {
            if (asked[way] - glide.offset[way]).abs() > 0.5 {
                glide.speed[way] = 0.0;
            }
        }
    }
    if glide.speed != Vec2::ZERO {
        ui.ctx().request_repaint();
    }
    glide.room = Some(shown.inner_rect);
    ui.data_mut(|data| data.insert_temp(id, glide));
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, PointerButton, Pos2, RawInput, TouchPhase, pos2, vec2};

    struct Phone {
        ctx: Context,
        now: f64,
        /// Seconds from a picture to the next.
        dt: f64,
    }

    impl Phone {
        fn new(dt: f64) -> Self {
            let (ctx, now) = (Context::default(), 0.0);
            let mut phone = Self { ctx, now, dt };
            // It has a touch screen, and its area a place.
            phone.touch(TouchPhase::Start, 10.0);
            phone.touch(TouchPhase::End, 10.0);
            phone.show(vec![]);
            phone.show(vec![]);
            phone
        }

        fn show(&mut self, events: Vec<Event>) -> f32 {
            self.now += self.dt;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 400.0))),
                time: Some(self.now),
                predicted_dt: self.dt as f32,
                events,
                ..Default::default()
            };
            let mut offset = 0.0;
            let _ = self.ctx.run_ui(input, |ui| {
                let area = ScrollArea::vertical().auto_shrink(false);
                // Wider than its room, as a panel with a long word in it.
                let shown = glide(ui, [false, true], area, |ui| {
                    ui.allocate_space(vec2(900.0, 5000.0));
                });
                assert_eq!(shown.state.offset.x, 0.0);
                offset = shown.state.offset.y;
            });
            offset
        }

        /// What a window gives of a finger: the touch, and a pointer that goes with it.
        fn touch(&mut self, phase: TouchPhase, y: f32) -> f32 {
            // A thumb goes in an arc.
            let pos = pos2(50.0 + y / 4.0, y);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let mut events = vec![Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase,
                pos,
                force: None,
            }];
            match phase {
                TouchPhase::Start => events.extend([Event::PointerMoved(pos), button(true)]),
                TouchPhase::Move => events.push(Event::PointerMoved(pos)),
                _ => events.extend([button(false), Event::PointerGone]),
            }
            self.show(events)
        }

        /// A finger goes up by 200 points in a fifth of a second, and leaves.
        fn throw(&mut self) -> f32 {
            self.touch(TouchPhase::Start, 300.0);
            let steps = (0.2 / self.dt).round() as i32;
            for step in 1..=steps {
                let gone = step as f32 / steps as f32;
                self.touch(TouchPhase::Move, 300.0 - 200.0 * gone);
            }
            self.touch(TouchPhase::End, 100.0)
        }

        fn wait(&mut self, seconds: f64) -> f32 {
            let count = (seconds / self.dt).round() as usize;
            (0..count).map(|_| self.show(vec![])).last().unwrap()
        }
    }

    #[test]
    fn a_throw_goes_on_and_stands_as_far_at_every_pace() {
        for rate in [60.0, 30.0, 15.0] {
            let mut phone = Phone::new(1.0 / rate);
            let left = phone.throw();
            assert!((left - 200.0).abs() < 2.0, "{rate}: {left}");
            // 1000 points a second, for half a second.
            let stands = phone.wait(4.0);
            assert!((stands - 700.0).abs() < 40.0, "{rate}: {stands}");
            assert_eq!(phone.wait(0.5), stands);
        }
    }

    #[test]
    fn a_touch_stops_it_and_a_finger_that_rests_throws_nothing() {
        let mut phone = Phone::new(1.0 / 60.0);
        phone.throw();
        let going = phone.wait(0.2);
        phone.touch(TouchPhase::Start, 200.0);
        phone.touch(TouchPhase::End, 200.0);
        assert!((phone.wait(1.0) - going).abs() < 30.0);

        let mut phone = Phone::new(1.0 / 60.0);
        phone.touch(TouchPhase::Start, 300.0);
        phone.touch(TouchPhase::Move, 200.0);
        phone.wait(0.3);
        let left = phone.touch(TouchPhase::End, 200.0);
        assert!((phone.wait(1.0) - left).abs() < 1.0);
    }

    #[test]
    fn a_mouse_throws_nothing() {
        let mut phone = Phone::new(1.0 / 60.0);
        let button = |y, pressed| Event::PointerButton {
            pos: pos2(50.0, y),
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        phone.show(vec![Event::PointerMoved(pos2(50.0, 300.0))]);
        phone.show(vec![button(300.0, true)]);
        phone.show(vec![Event::PointerMoved(pos2(50.0, 200.0))]);
        phone.show(vec![button(200.0, false)]);
        assert_eq!(phone.wait(0.5), 0.0);
    }
}
