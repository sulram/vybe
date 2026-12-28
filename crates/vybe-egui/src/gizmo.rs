//! Handles over a picture: what is dragged on the thing itself, and not in a
//! panel. [`Placer`] moves and scales a thing in the plane. A handle of
//! another kind is made of the same parts: [`Grips`] says which of its dots,
//! arrows and rings the pointer has, and from where to where.
//!
//! They work on the response of the canvas they stand on, so the canvas knows
//! when a drag is theirs:
//!
//! ```
//! # use vybe_egui::{egui, gizmo::{Place, Placer}};
//! # fn canvas(ui: &mut egui::Ui, placer: &mut Placer, place: &mut Place, pan: &mut egui::Vec2) {
//! let room = ui.available_rect_before_wrap();
//! let canvas = ui.interact(room, ui.id().with("canvas"), egui::Sense::click_and_drag());
//! if !placer.show(ui, &canvas, place, 120.0) && canvas.dragged() {
//!     *pan += canvas.drag_delta();
//! }
//! # }
//! ```

use egui::{Color32, CursorIcon, Painter, PointerButton, Pos2, Response, Shape, Stroke, Ui, vec2};

use crate::theme;

/// A part the pointer can take, in points of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// A disc.
    Dot { at: Pos2, radius: f32 },
    /// A line with its head at `to`.
    Arrow { from: Pos2, to: Pos2 },
    /// The line of a circle: its inside is free.
    Ring { at: Pos2, radius: f32 },
}

/// How far from a part the pointer still takes it.
const REACH: f32 = 7.0;

impl Grip {
    /// How far the pointer is from it, none on it.
    fn away(&self, from: Pos2) -> f32 {
        match *self {
            Grip::Dot { at, radius } => (from.distance(at) - radius).max(0.0),
            Grip::Ring { at, radius } => (from.distance(at) - radius).abs(),
            Grip::Arrow { from: start, to } => {
                let way = to - start;
                let along = (from - start).dot(way) / way.length_sq().max(f32::EPSILON);
                from.distance(start + way * along.clamp(0.0, 1.0))
            }
        }
    }

    fn paint(&self, painter: &Painter, colour: Color32, width: f32) {
        // A dark line under each, for a picture of its own colour.
        let under = Color32::from_black_alpha(140);
        for (stroke, grown) in [
            (Stroke::new(width + 2.0, under), 1.0),
            (Stroke::new(width, colour), 0.0),
        ] {
            match *self {
                Grip::Dot { at, radius } => {
                    painter.circle_filled(at, radius + grown, stroke.color);
                }
                Grip::Ring { at, radius } => {
                    painter.circle_stroke(at, radius, stroke);
                }
                Grip::Arrow { from, to } => {
                    let way = (to - from).normalized();
                    let (long, wide) = (way * (11.0 + grown), way.rot90() * (5.0 + grown));
                    let neck = to - way * 10.0;
                    painter.line_segment([from, neck], stroke);
                    let head = vec![neck + long, neck + wide, neck - wide];
                    painter.add(Shape::convex_polygon(head, stroke.color, Stroke::NONE));
                }
            }
        }
    }
}

/// A drag of one part, from where it was taken to where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag<K> {
    pub part: K,
    pub from: Pos2,
    pub to: Pos2,
    /// The first of this drag: the time to keep what it changes, and to change
    /// it from there, so no rounding adds up.
    pub starts: bool,
}

/// Which of its parts the pointer is on, or holds. `K` names a part.
#[derive(Clone, Copy, Debug)]
pub struct Grips<K> {
    over: Option<K>,
    held: Option<K>,
}

impl<K> Default for Grips<K> {
    fn default() -> Self {
        Self {
            over: None,
            held: None,
        }
    }
}

impl<K: Copy + PartialEq> Grips<K> {
    /// The drag of a part, while the main button holds one. `on` is the canvas,
    /// which senses drags; of two parts as near, the first one is taken.
    pub fn update(&mut self, on: &Response, parts: &[(K, Grip)]) -> Option<Drag<K>> {
        let near = |at: Pos2| {
            let parts = parts.iter().map(|(part, grip)| (*part, grip.away(at)));
            let near = parts.filter(|(_, away)| *away <= REACH);
            near.min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(part, _)| part)
        };
        self.over = on.hover_pos().and_then(near);
        // A drag is known a few points after the press, which is where it began.
        let from = on.ctx.input(|input| input.pointer.press_origin());
        let starts = on.drag_started_by(PointerButton::Primary);
        if starts {
            self.held = from.and_then(near);
        }
        if !on.dragged_by(PointerButton::Primary) {
            self.held = None;
        }
        Some(Drag {
            part: self.held?,
            from: from?,
            to: on.interact_pointer_pos()?,
            starts,
        })
    }

    /// Whether the pointer is on a part or holds one.
    pub fn is_lit(&self, part: K) -> bool {
        self.held.or(self.over) == Some(part)
    }

    /// The parts in their colours, the lit one in white.
    pub fn paint(&self, painter: &Painter, parts: &[(K, Grip)], colour: impl Fn(K) -> Color32) {
        for (part, grip) in parts {
            match self.is_lit(*part) {
                true => grip.paint(painter, Color32::WHITE, 3.0),
                false => grip.paint(painter, colour(*part), 2.0),
            }
        }
    }
}

/// Where a thing is on the screen and how large.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: Pos2,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Free,
    X,
    Y,
    Scale,
}

/// Moves a thing by its middle or along an arrow, and scales it by the ring
/// around it.
#[derive(Debug, Default)]
pub struct Placer {
    grips: Grips<Part>,
    /// Where the thing was when the drag began.
    from: Option<Place>,
}

impl Placer {
    /// Whether the pointer is on a handle or holds one, as they were last shown:
    /// a press then is theirs.
    pub fn is_lit(&self) -> bool {
        self.grips.held.or(self.grips.over).is_some()
    }

    /// Its handles on the thing at `place`, which is `radius` points from its
    /// middle to its edge at the scale of 1. True while they are used: the drag
    /// is theirs, and not of the canvas `on`.
    pub fn show(&mut self, ui: &Ui, on: &Response, place: &mut Place, radius: f32) -> bool {
        let drag = self.grips.update(on, &parts(*place, radius));
        if let Some(drag) = drag {
            if drag.starts {
                self.from = Some(*place);
            }
            if let Some(from) = self.from {
                *place = pull(from, drag);
            }
        }
        let icon = match self.grips.held.or(self.grips.over) {
            Some(Part::Free) => Some(CursorIcon::Move),
            Some(Part::X) => Some(CursorIcon::ResizeHorizontal),
            Some(Part::Y) => Some(CursorIcon::ResizeVertical),
            Some(Part::Scale) => Some(CursorIcon::ResizeNwSe),
            None => None,
        };
        if let Some(icon) = icon {
            ui.ctx().set_cursor_icon(icon);
        }
        let painter = ui.painter_at(on.rect);
        // x red and y green, as every tool draws them.
        (self.grips).paint(&painter, &parts(*place, radius), |part| match part {
            Part::X => Color32::from_rgb(232, 86, 86),
            Part::Y => Color32::from_rgb(120, 200, 96),
            Part::Free | Part::Scale => theme::INFO,
        });
        drag.is_some()
    }
}

fn parts(place: Place, radius: f32) -> [(Part, Grip); 4] {
    /// Of an arrow, from the middle.
    const LONG: f32 = 64.0;
    let at = place.at;
    let arrow = |way| Grip::Arrow {
        from: at + way * 0.2,
        to: at + way,
    };
    // Around the thing, and never so near that it covers the arrows.
    let radius = (radius * place.scale).max(LONG + 20.0);
    [
        (Part::Free, Grip::Dot { at, radius: 6.0 }),
        (Part::X, arrow(vec2(LONG, 0.0))),
        (Part::Y, arrow(vec2(0.0, -LONG))),
        (Part::Scale, Grip::Ring { at, radius }),
    ]
}

/// The thing after a drag that began with it at `from`.
fn pull(from: Place, drag: Drag<Part>) -> Place {
    let by = drag.to - drag.from;
    let by = match drag.part {
        Part::Free => by,
        Part::X => vec2(by.x, 0.0),
        Part::Y => vec2(0.0, by.y),
        Part::Scale => {
            let grown = drag.to.distance(from.at) / drag.from.distance(from.at).max(1.0);
            return Place {
                scale: from.scale * grown.max(0.01),
                ..from
            };
        }
    };
    Place {
        at: from.at + by,
        ..from
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect, pos2};

    const START: Place = Place {
        at: pos2(200.0, 200.0),
        scale: 1.0,
    };

    /// Presses at `from`, goes to `to` in steps and lets go: the place after
    /// it, and whether the canvas moved in place of the thing.
    fn drag(from: Pos2, to: Pos2) -> (Place, bool) {
        let ctx = egui::Context::default();
        let (mut placer, mut place, mut panned) = (Placer::default(), START, false);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let steps = (1..=4).map(|i| egui::Event::PointerMoved(from.lerp(to, i as f32 / 4.0)));
        let mut events = vec![egui::Event::PointerMoved(from), button(from, true)];
        events.extend(steps);
        events.push(button(to, false));
        for event in events {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
                events: vec![event],
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                let room = ui.available_rect_before_wrap();
                let canvas = ui.interact(room, ui.id().with("it"), egui::Sense::click_and_drag());
                let used = placer.show(ui, &canvas, &mut place, 120.0);
                panned |= !used && canvas.dragged();
            });
        }
        (place, panned)
    }

    #[test]
    fn an_arrow_moves_along_itself_and_the_middle_anywhere() {
        let (place, panned) = drag(pos2(240.0, 201.0), pos2(280.0, 260.0));
        assert_eq!((place.at, panned), (pos2(240.0, 200.0), false));
        let (place, _) = drag(pos2(200.0, 150.0), pos2(280.0, 110.0));
        assert_eq!(place.at, pos2(200.0, 160.0));
        let (place, _) = drag(START.at, pos2(90.0, 260.0));
        assert_eq!(place.at, pos2(90.0, 260.0));
        assert_eq!(place.scale, 1.0);
    }

    #[test]
    fn the_ring_scales_and_its_inside_is_the_canvas() {
        let (place, panned) = drag(pos2(200.0, 320.0), pos2(200.0, 380.0));
        assert!((place.scale - 1.5).abs() < 1e-3, "{place:?}");
        assert_eq!((place.at, panned), (START.at, false));
        let (place, panned) = drag(pos2(150.0, 250.0), pos2(100.0, 250.0));
        assert_eq!((place, panned), (START, true));
    }
}
