//! How fast a program draws, on the program itself: the pictures of a second as a number
//! and a graph, and under them how long each part of a picture takes.

use std::collections::VecDeque;

use egui::text::{LayoutJob, TextWrapping};
use egui::{FontId, Mesh, Pos2, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use web_time::Instant;

use crate::widget::IconButton;
use crate::{floating, icon, theme};

/// The pictures the graph shows, a point from each to the next.
const SHOWN: usize = 120;
const PAD: f32 = 8.0;
const NUMBER: f32 = 24.0;
const GRAPH: f32 = 28.0;
/// Over the line of the graph, which so stands clear of the number.
const HEAD_ROOM: f32 = 6.0;
const LINE: f32 = 14.0;
/// Seconds from a reading to the next: a browser's clock is coarse, so only the mean of
/// many pictures is finer than its tick, and a number that runs is not read.
const READS: f64 = 0.5;
/// Seconds after which no picture was late: the program had nothing to draw.
const RESTS: f64 = 0.5;

/// ```
/// # use vybe_egui::{egui, meter::Meter};
/// # fn frame(meter: &mut Meter, ui: &mut egui::Ui) {
/// meter.begin();
/// // Move what moves.
/// meter.done("move");
/// // Draw it.
/// meter.done("drawing");
/// // And where the interface is made:
/// meter.show(ui, ui.max_rect().min);
/// # }
/// ```
#[derive(Default)]
pub struct Meter {
    /// Whether it is seen. Hidden, it measures nothing.
    pub on: bool,
    /// Whether the parts are seen under the graph: a click on it changes that.
    pub open: bool,
    /// A line under the parts: the size of the picture, what draws it.
    pub note: String,
    /// When the picture began, and when its last part was done.
    began: Option<Instant>,
    last: Option<Instant>,
    /// How long after the one before each picture came, in seconds, the oldest first.
    gaps: VecDeque<f64>,
    now: Sums,
    reads: Option<Reading>,
}

/// Of the pictures since the last reading.
#[derive(Default)]
struct Sums {
    pictures: u32,
    seconds: f64,
    /// In milliseconds, in the order they were done.
    parts: Vec<(&'static str, f64)>,
    /// Of the picture being made, and of the slowest one.
    all: f64,
    slowest: f64,
}

struct Reading {
    rate: f64,
    parts: Vec<(&'static str, f64)>,
}

impl Meter {
    /// A picture begins.
    pub fn begin(&mut self) {
        if !self.on {
            (self.began, self.last) = (None, None);
            return;
        }
        let now = Instant::now();
        if let Some(began) = self.began.replace(now) {
            self.came((now - began).as_secs_f64());
        }
        self.last = Some(now);
    }

    /// The part that was going on is done.
    pub fn done(&mut self, part: &'static str) {
        let Some(last) = self.last else { return };
        let now = Instant::now();
        self.last = Some(now);
        self.took(part, (now - last).as_secs_f64() * 1000.0);
    }

    fn took(&mut self, part: &'static str, took: f64) {
        let sums = &mut self.now;
        sums.all += took;
        match sums.parts.iter_mut().find(|(name, _)| *name == part) {
            Some((_, sum)) => *sum += took,
            None => sums.parts.push((part, took)),
        }
    }

    /// A picture came `gap` seconds after the one before, whose parts are all in.
    fn came(&mut self, gap: f64) {
        let sums = &mut self.now;
        sums.slowest = sums.slowest.max(std::mem::take(&mut sums.all));
        if gap > RESTS {
            self.now = Sums::default();
            return;
        }
        sums.pictures += 1;
        sums.seconds += gap;
        self.gaps.push_back(gap);
        if self.gaps.len() > SHOWN {
            self.gaps.pop_front();
        }
        if self.now.seconds < READS {
            return;
        }
        let Sums {
            pictures,
            seconds,
            mut parts,
            slowest,
            ..
        } = std::mem::take(&mut self.now);
        let count = f64::from(pictures);
        parts.iter_mut().for_each(|(_, sum)| *sum /= count);
        let all = parts.iter().map(|(_, took)| took).sum();
        parts.extend([("all", all), ("slowest", slowest)]);
        self.reads = Some(Reading {
            rate: count / seconds,
            parts,
        });
    }

    /// Shows it with its top left at `corner`, over what is there. While it is seen the
    /// program draws without rest, or the number would be of how much there is to draw. The
    /// cross at its top right puts `on` out.
    pub fn show(&mut self, ui: &mut Ui, corner: Pos2) -> Option<Response> {
        if !self.on {
            return None;
        }
        ui.ctx().request_repaint();
        let parts = match &self.reads {
            Some(reads) if self.open => &reads.parts[..],
            _ => &[],
        };
        let lines = match self.open {
            true => parts.len() + usize::from(!self.note.is_empty()),
            false => 0,
        };
        let under = match lines {
            0 => 0.0,
            lines => PAD + lines as f32 * LINE,
        };
        let size = vec2(SHOWN as f32, NUMBER + GRAPH + under) + vec2(PAD, PAD) * 2.0;
        let place = Rect::from_min_size(corner, size);
        let response = ui.interact(place, ui.id().with("meter"), Sense::CLICK);
        if response.clicked() {
            self.open = !self.open;
        }

        floating::ground(ui, place);
        let painter = ui.painter();
        let inside = place.shrink(PAD);
        // From the left edge, or up to the right one, and never past it.
        let write = |at: Pos2, words: &str, size: f32, colour, to_the_right: bool| {
            let font = FontId::monospace(size);
            let mut job = LayoutJob::simple_singleline(words.to_owned(), font, colour);
            job.wrap = TextWrapping::truncate_at_width(inside.width());
            let words = painter.layout_job(job);
            let wide = words.size().x;
            let left = match to_the_right {
                true => inside.right() - wide,
                false => at.x,
            };
            painter.galley(pos2(left, at.y), words, colour);
            wide
        };
        let number = self.reads.as_ref().map(|reads| reads.rate.round());
        let number = number.map_or("–".into(), |rate| rate.to_string());
        let wide = write(inside.min, &number, 18.0, theme::TEXT, false);
        let unit = inside.min + vec2(wide + 5.0, 8.0);
        write(unit, "FPS", 10.0, theme::TEXT_MUTED, false);

        // As high as the fastest: a picture that was late is a dent.
        let foot = inside.top() + NUMBER + GRAPH;
        // The clock of a browser is coarse, and may give two pictures the same time.
        let least = (self.gaps.iter().copied().fold(1.0 / 60.0, f64::min)).max(0.001);
        let points = self.gaps.iter().rev().enumerate().map(|(i, gap)| {
            let tall = (GRAPH - HEAD_ROOM) * (least / gap.max(least)) as f32;
            pos2(inside.right() - i as f32, foot - tall)
        });
        let points: Vec<Pos2> = points.collect();
        let mut under = Mesh::default();
        for point in &points {
            let first = under.vertices.len() as u32;
            let light = theme::TEXT.gamma_multiply(0.12);
            under.colored_vertex(*point, light);
            under.colored_vertex(pos2(point.x, foot), light);
            if first > 0 {
                under.add_triangle(first - 2, first - 1, first);
                under.add_triangle(first - 1, first, first + 1);
            }
        }
        painter.add(under);
        painter.line(points, Stroke::new(1.0, theme::TEXT));

        let mut at = pos2(inside.left(), foot + PAD);
        for (name, took) in parts {
            write(at, name, 10.0, theme::TEXT, false);
            write(at, &format!("{took:.1} ms"), 10.0, theme::TEXT, true);
            at.y += LINE;
        }
        if self.open {
            write(at, &self.note, 10.0, theme::TEXT_MUTED, false);
        }
        // Over the click of the meter, in the room at the right of the number.
        const CROSS: f32 = 24.0;
        let cross = Rect::from_min_size(
            pos2(place.right() - CROSS - 4.0, place.top() + 4.0),
            vec2(CROSS, CROSS),
        );
        let button = IconButton::new(icon::X).side(CROSS);
        let button = button.colour(theme::TEXT_MUTED).says("Close");
        if ui.put(cross, button).clicked() {
            self.on = false;
        }
        Some(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cross_closes_it_and_a_click_elsewhere_opens_the_parts() {
        use egui::{Context, Event, Modifiers, PointerButton, RawInput};
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut meter = Meter {
            on: true,
            ..Default::default()
        };
        let mut click = |at: Pos2| {
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            for events in [
                vec![Event::PointerMoved(at)],
                vec![button(true)],
                vec![button(false)],
            ] {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run_ui(input, |ui| _ = meter.show(ui, Pos2::ZERO));
            }
            (meter.on, meter.open)
        };
        let wide = SHOWN as f32 + 2.0 * PAD;
        assert_eq!(click(pos2(20.0, 40.0)), (true, true));
        assert_eq!(click(pos2(wide - 16.0, 16.0)), (false, true));
    }

    #[test]
    fn it_reads_the_mean_of_half_a_second_and_the_slowest() {
        let mut meter = Meter::default();
        for i in 0..20 {
            meter.took("move", 1.0);
            meter.took("mesh", if i == 7 { 9.0 } else { 3.0 });
            meter.came(0.025 + 1e-9);
        }
        let reads = meter.reads.as_ref().unwrap();
        assert!((reads.rate - 40.0).abs() < 0.01);
        let [(_, one), (_, two), ("all", all), ("slowest", slowest)] = reads.parts[..] else {
            panic!("{:?}", reads.parts)
        };
        assert!((one - 1.0).abs() < 1e-9 && (two - 3.3).abs() < 1e-9);
        assert!((all - 4.3).abs() < 1e-9 && (slowest - 10.0).abs() < 1e-9);
        for _ in 0..500 {
            meter.came(0.01);
        }
        assert_eq!(meter.gaps.len(), SHOWN);
    }

    #[test]
    fn a_rest_is_no_slow_picture_and_hidden_it_measures_nothing() {
        let mut meter = Meter::default();
        meter.came(3.0);
        assert!(meter.gaps.is_empty() && meter.reads.is_none());
        meter.begin();
        meter.done("move");
        assert!(meter.began.is_none() && meter.now.parts.is_empty());
    }
}
