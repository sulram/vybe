//! A clock of what takes turns: sectors one after the other, each as long as
//! its time, the one that runs filling up. [`Cycle::bar`] is a line of a
//! panel, [`Cycle::ring`] a dial with its count in the middle, and
//! [`Section::clock`](crate::section::Section::clock) a small dial on the
//! head of a section.
//!
//! It shows a time the program keeps, and asks for no frame: a program that
//! draws only when something changes calls `request_repaint_after`.

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::{
    Align, Align2, Color32, FontFamily, FontId, Layout, Painter, Pos2, Rect, Response, Sense,
    Shape, Stroke, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};

use crate::{theme, widget::Hint};

/// What the count reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Count {
    /// The time until the next sector: "12 s", "1:48".
    #[default]
    Left,
    /// How much of the sector has gone: "60%".
    Percent,
}

/// The names of the sectors with their seconds, and where in them it is.
#[derive(Clone, Copy, Debug)]
pub struct Cycle<'a> {
    sectors: &'a [(&'a str, f32)],
    now: Option<(usize, f32)>,
    count: Count,
}

/// Between two sectors.
const GAP: f32 = 3.0;
/// A short sector beside a long one stays this wide, to be seen.
const LEAST: f32 = 26.0;
/// The line of the names under the bar.
const NAMES: f32 = 15.0;
/// The side of the dial on the head of a section.
pub(crate) const SMALL: f32 = 14.0;

impl<'a> Cycle<'a> {
    /// At rest until [`at`](Self::at) or [`now`](Self::now) says where it is.
    pub fn new(sectors: &'a [(&'a str, f32)]) -> Self {
        Self {
            sectors,
            now: None,
            count: Count::default(),
        }
    }

    /// `seconds` from the start of the first sector; past the last one it
    /// goes round.
    pub fn at(mut self, seconds: f32) -> Self {
        let total: f32 = self.sectors.iter().map(|(_, time)| time).sum();
        let mut gone = if total > 0.0 {
            seconds.rem_euclid(total)
        } else {
            0.0
        };
        self.now = None;
        for (i, (_, time)) in self.sectors.iter().enumerate() {
            self.now = Some((i, gone.min(*time)));
            if gone < *time {
                break;
            }
            gone -= time;
        }
        self
    }

    /// In the sector `index`, with `gone` seconds of it behind.
    pub fn now(mut self, index: usize, gone: f32) -> Self {
        let sector = self.sectors.get(index);
        self.now = sector.map(|(_, time)| (index, gone.clamp(0.0, time.max(0.0))));
        self
    }

    pub fn count(mut self, count: Count) -> Self {
        self.count = count;
        self
    }

    /// The name of the sector that runs, or nothing at rest.
    pub fn name(&self) -> &'a str {
        self.now.map_or("", |(i, _)| self.sectors[i].0)
    }

    /// Seconds until the next sector, none at rest.
    pub fn left(&self) -> f32 {
        (self.now).map_or(0.0, |(i, gone)| self.sectors[i].1 - gone)
    }

    /// The count, in words, or nothing at rest.
    pub fn reads(&self) -> String {
        let Some((i, gone)) = self.now else {
            return String::new();
        };
        let time = self.sectors[i].1;
        match self.count {
            Count::Left => clock(self.left()),
            Count::Percent => format!("{:.0}%", (100.0 * part(gone, time)).floor()),
        }
    }

    /// The bar, as wide as its room, with the names under it. It has one
    /// height whatever it shows. Over a sector the pointer reads its time and
    /// its share of the whole.
    pub fn bar(&self, ui: &mut Ui) -> Response {
        let size = vec2(ui.available_width(), height(ui));
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        self.paint_bar(ui, rect, response)
    }

    /// The bar as a row of a panel shows it: `beside` goes in the column of
    /// the values, [`theme::VALUE`] wide, level with the bar and not with the
    /// names under it. There stand the count and a button.
    pub fn bar_with<R>(&self, ui: &mut Ui, beside: impl FnOnce(&mut Ui) -> R) -> R {
        let size = vec2(ui.available_width(), height(ui));
        let (_, rect) = ui.allocate_space(size);
        let value = theme::VALUE.min(rect.width());
        let right = Rect::from_min_size(
            pos2(rect.right() - value, rect.top()),
            vec2(value, ui.spacing().interact_size.y),
        );
        let end = right.left() - ui.spacing().item_spacing.x;
        let bar = rect.with_max_x(end.max(rect.left()));
        let response = ui.interact(bar, ui.next_auto_id().with("bar"), Sense::hover());
        self.paint_bar(ui, bar, response);
        let level = Layout::left_to_right(Align::Center);
        // Out of the layout, which has the height of the names already.
        beside(&mut ui.new_child(UiBuilder::new().max_rect(right).layout(level)))
    }

    fn paint_bar(&self, ui: &Ui, rect: Rect, response: Response) -> Response {
        let thick = rect.height() - NAMES;
        let painter = ui.painter_at(rect);
        let mut over = None;
        let mut left = rect.left();
        for (i, width) in self.widths(rect.width(), GAP, LEAST).enumerate() {
            let at = Rect::from_min_size(pos2(left, rect.top()), vec2(width, thick));
            left += width + GAP;
            painter.rect_filled(at, 3.0, self.rail());
            let full = self.full(i);
            if full > 0.0 {
                let gone = at.with_max_x(at.left() + width * full);
                painter
                    .with_clip_rect(gone.intersect(painter.clip_rect()))
                    .rect_filled(at, 3.0, colour(i));
            }
            let runs = self.now.is_some_and(|(now, _)| now == i);
            let ink = if runs {
                theme::TEXT
            } else {
                theme::TEXT_SUBTLE
            };
            let font = FontId::new(11.0, FontFamily::Proportional);
            let name = painter.layout_no_wrap(self.sectors[i].0.to_owned(), font, ink);
            // A name cut short says nothing: the pointer reads it.
            if name.size().x <= width + GAP {
                painter.galley(pos2(at.left(), at.bottom() + 1.0), name, ink);
            }
            let reach = at.expand2(vec2(GAP / 2.0, 0.0)).with_max_y(rect.bottom());
            if response.hover_pos().is_some_and(|p| reach.contains(p)) {
                over = Some(i);
            }
        }
        self.tell(ui, &response);
        self.hint(response, over)
    }

    /// The dial, `side` points across. From 48 points up the count stands in
    /// its middle.
    pub fn ring(&self, ui: &mut Ui, side: f32) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        self.paint_ring(ui.painter(), rect.center(), side, 1.0);
        if side >= 48.0 {
            let font = FontId::new((side * 0.25).round(), FontFamily::Proportional);
            let middle = Align2::CENTER_CENTER;
            (ui.painter()).text(rect.center(), middle, self.reads(), font, theme::TEXT);
        }
        let over = response.hover_pos().and_then(|p| {
            let from = p - rect.center();
            // Clockwise from the top, as a part of the turn.
            let turn = (from.angle() + FRAC_PI_2).rem_euclid(TAU) / TAU;
            let mut end = 0.0;
            self.widths(1.0, 0.0, 0.05).position(|part| {
                end += part;
                turn < end
            })
        });
        self.tell(ui, &response);
        self.hint(response, over)
    }

    /// The dial alone, `shown` from 0 to 1.
    pub(crate) fn paint_ring(&self, painter: &Painter, middle: Pos2, side: f32, shown: f32) {
        let thick = (side * 0.11).max(3.0);
        let radius = (side - thick) / 2.0;
        let arc = |from: f32, to: f32, colour: Color32| {
            let steps = ((to - from) * 90.0).ceil().max(2.0) as usize;
            let points = (0..=steps)
                .map(|i| {
                    let turn = from + (to - from) * i as f32 / steps as f32;
                    let angle = turn * TAU - FRAC_PI_2;
                    middle + radius * vec2(angle.cos(), angle.sin())
                })
                .collect();
            let stroke = Stroke::new(thick, colour.gamma_multiply(shown));
            painter.add(Shape::line(points, stroke));
        };
        let gap = match self.sectors.len() {
            0 | 1 => 0.0,
            _ => (side * 0.025).max(1.5) / (TAU * radius),
        };
        let mut start = 0.0;
        for (i, width) in self.widths(1.0, 0.0, 0.05).enumerate() {
            let (from, to) = (start + gap / 2.0, start + width - gap / 2.0);
            start += width;
            arc(from, to, self.rail());
            let full = self.full(i);
            if full > 0.0 {
                arc(from, from + (to - from) * full, colour(i));
            }
        }
    }

    /// What is behind of a sector, 0 to 1.
    fn full(&self, index: usize) -> f32 {
        match self.now {
            Some((now, _)) if index < now => 1.0,
            Some((now, gone)) if index == now => part(gone, self.sectors[now].1),
            _ => 0.0,
        }
    }

    fn rail(&self) -> Color32 {
        if self.now.is_some() {
            theme::RAIL
        } else {
            theme::RAIL.gamma_multiply(0.5)
        }
    }

    /// The width of each sector in `room`, by its time and never under
    /// `least`, while they all fit.
    fn widths(&self, room: f32, gap: f32, least: f32) -> impl Iterator<Item = f32> {
        let count = self.sectors.len();
        let room = (room - gap * count.saturating_sub(1) as f32).max(0.0);
        let least = least.min(room / count.max(1) as f32);
        let mut widths = vec![None; count];
        loop {
            let held: f32 = widths.iter().flatten().sum();
            let free = self.sectors.iter().zip(&widths);
            let time: f32 = (free.filter(|(_, w)| w.is_none()))
                .map(|((_, time), _)| time.max(0.0))
                .sum();
            let wide = |seconds: f32| (room - held) * part(seconds, time);
            let short =
                (0..count).find(|&i| widths[i].is_none() && wide(self.sectors[i].1) < least);
            if let Some(i) = short {
                widths[i] = Some(least);
                continue;
            }
            let all: Vec<f32> = (self.sectors.iter().zip(&widths))
                .map(|((_, time), width)| width.unwrap_or_else(|| wide(*time)))
                .collect();
            return all.into_iter();
        }
    }

    fn hint(&self, response: Response, over: Option<usize>) -> Response {
        let Some((name, time)) = over.map(|i| self.sectors[i]) else {
            return response;
        };
        let total = self.sectors.iter().map(|(_, time)| time).sum();
        let share = 100.0 * part(time, total);
        let more = format!("{}, {share:.0}% of the cycle", clock(time));
        Hint::new(name).more(&more).over(response)
    }

    fn tell(&self, ui: &Ui, response: &Response) {
        response.widget_info(|| {
            let says = format!("{} {}", self.name(), self.reads());
            WidgetInfo::labeled(WidgetType::ProgressIndicator, ui.is_enabled(), says)
        });
    }
}

/// The bar and the names under it.
fn height(ui: &Ui) -> f32 {
    ui.spacing().interact_size.y + NAMES
}

/// White and grey in turns, so two neighbours are told apart.
fn colour(index: usize) -> Color32 {
    if index.is_multiple_of(2) {
        theme::TEXT
    } else {
        theme::TEXT_SUBTLE
    }
}

fn part(of: f32, whole: f32) -> f32 {
    if whole > 0.0 {
        (of / whole).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// "12 s", and from a minute up "1:48".
fn clock(seconds: f32) -> String {
    let seconds = seconds.max(0.0).ceil() as u32;
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREE: [(&str, f32); 3] = [("In", 4.0), ("Hold", 7.0), ("Out", 109.0)];

    #[test]
    fn what_comes_after_a_bar_is_under_its_names() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let top = ui.next_widget_position().y;
            Cycle::new(&THREE).bar_with(ui, |ui| ui.button("Next"));
            assert!(ui.next_widget_position().y >= top + height(ui));
        });
    }

    #[test]
    fn a_time_falls_in_its_sector_and_goes_round() {
        let at = |t| {
            let cycle = Cycle::new(&THREE).at(t);
            (cycle.name(), cycle.reads())
        };
        assert_eq!(at(0.0), ("In", "4 s".into()));
        assert_eq!(at(4.0), ("Hold", "7 s".into()));
        assert_eq!(at(11.0), ("Out", "1:49".into()));
        assert_eq!(at(120.5), ("In", "4 s".into()));
        assert_eq!(at(-1.0), ("Out", "1 s".into()));
        let half = Cycle::new(&THREE).now(0, 2.0).count(Count::Percent);
        assert_eq!(half.reads(), "50%");
        assert_eq!(Cycle::new(&THREE).reads(), "");
        assert_eq!(Cycle::new(&[]).at(3.0).name(), "");
    }

    #[test]
    fn sectors_are_as_wide_as_their_time_and_none_is_lost() {
        let widths = |room| Vec::from_iter(Cycle::new(&THREE).widths(room, 0.0, LEAST));
        let wide = widths(1200.0);
        assert!((wide[0] - 40.0).abs() < 0.01 && (wide[2] - 1090.0).abs() < 0.01);
        let tight = widths(200.0);
        assert_eq!(tight[..2], [LEAST; 2]);
        assert!((tight.iter().sum::<f32>() - 200.0).abs() < 0.01);
        let none = widths(30.0);
        assert!(none.iter().all(|w| (w - 10.0).abs() < 0.01));
    }

    #[test]
    fn the_bar_has_one_height() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut heights = Vec::new();
        for cycle in [
            Cycle::new(&THREE),
            Cycle::new(&THREE).at(5.0),
            Cycle::new(&THREE[..1]).at(1.0),
        ] {
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_max_width(200.0);
                let rect = cycle.bar(ui).rect;
                assert!((rect.width() - 200.0).abs() < 0.5);
                heights.push(rect.height());
            });
        }
        assert!(
            heights.windows(2).all(|two| two[0] == two[1]),
            "{heights:?}"
        );
    }
}
