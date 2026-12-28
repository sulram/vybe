//! The screen of an instrument: what is heard, as its wave, its spectrum, or the
//! spectrum of the last seconds.

use egui::{
    Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2,
};

use crate::widget::{Hint, IconButton};
use crate::{icon, theme};

/// Samples a spectrum is made of: what to give [`Scope::show`], or more.
pub const SAMPLES: usize = 4096;
/// Seconds across the wave, and across the past.
const WAVE: f32 = 0.03;
const PAST: f32 = 2.0;
/// The lowest and the highest pitch, in cycles a second, the same way apart for
/// each octave.
const PITCHES: [f32; 2] = [60.0, 6000.0];
/// What is quieter than this, in decibels, is not seen.
const QUIET: f32 = -72.0;
const LOUD: f32 = -8.0;
/// The past, in columns and rows.
const COLUMNS: usize = 140;
const ROWS: usize = 72;
/// The strip with the views.
const STRIP: f32 = 26.0;

/// What a screen shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// A line that moves as the air does; in silence it is flat.
    #[default]
    Wave,
    /// How loud each pitch is, from low to high.
    Spectrum,
    /// The same for the last seconds: time across, pitch up.
    Past,
}

const VIEWS: [(View, &str, &str, &str); 3] = [
    (View::Wave, icon::WAVE, "Wave", "30 ms"),
    (View::Spectrum, icon::BARS, "Spectrum", "60 Hz – 6 kHz"),
    (View::Past, icon::LANES, "Spectrogram", "2 s"),
];

/// A screen, with the buttons of its three views on it.
///
/// ```
/// # use vybe_egui::{egui, scope::{SAMPLES, Scope}};
/// # fn show(ui: &mut egui::Ui, scope: &mut Scope) {
/// // The last that was heard, one channel of it.
/// let heard = vec![0.0; SAMPLES];
/// scope.show(ui, &heard, 48_000.0, 120.0);
/// # }
/// ```
#[derive(Default)]
pub struct Scope {
    pub view: View,
    /// How high each bar stands, on its way down.
    bars: Vec<f32>,
    /// The columns of the past, the oldest first, and the time that has none.
    past: Vec<[f32; ROWS]>,
    owed: f32,
    picture: Option<TextureHandle>,
}

impl Scope {
    /// One that opens on `view`.
    pub fn new(view: View) -> Self {
        Self {
            view,
            ..Self::default()
        }
    }

    /// Draws the last `samples` heard, `rate` of them a second, as wide as the
    /// room and `height` tall. While there is something on it, it asks for the next
    /// frame.
    pub fn show(&mut self, ui: &mut Ui, samples: &[f32], rate: f32, height: f32) {
        let size = vec2(ui.available_width(), height);
        let (place, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(place);
        let edge = Stroke::new(1.0, theme::BORDER_SUBTLE);
        painter.rect(place, 5.0, theme::SURFACE_SUNKEN, edge, StrokeKind::Inside);
        let strip = place.with_max_y(place.top() + STRIP);
        painter.hline(strip.x_range(), strip.bottom(), edge);
        let screen = place.with_min_y(strip.bottom()).shrink(1.0);
        for i in 1..6 {
            let x = screen.left() + screen.width() * i as f32 / 6.0;
            painter.vline(x, screen.y_range(), Stroke::new(1.0, theme::SURFACE));
        }

        let dt = ui.input(|input| input.stable_dt).min(0.1);
        let painter = ui.painter_at(screen);
        // Each goes on from now when it is chosen.
        if self.view != View::Spectrum {
            self.bars.clear();
        }
        if self.view != View::Past {
            self.past.clear();
        }
        match self.view {
            View::Wave => wave(&painter, screen, samples, rate),
            View::Spectrum => self.spectrum(&painter, screen, samples, rate, dt),
            View::Past => self.remember(&painter, screen, samples, rate, dt),
        }
        self.strip(ui, strip);
        let moves = samples.iter().any(|sample| sample.abs() > 1e-4)
            || self.bars.iter().any(|bar| *bar > 0.0)
            || self.past.iter().flatten().any(|level| *level > 0.0);
        if moves {
            ui.request_repaint();
        }
    }

    fn strip(&mut self, ui: &mut Ui, strip: Rect) {
        let reads = VIEWS.iter().find(|(view, ..)| *view == self.view);
        ui.painter().text(
            strip.left_center() + vec2(8.0, 0.0),
            Align2::LEFT_CENTER,
            reads.map_or("", |(.., reads)| reads),
            FontId::monospace(11.0),
            theme::TEXT_SUBTLE,
        );
        let inside = UiBuilder::new()
            .max_rect(strip.shrink2(vec2(3.0, 2.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center));
        let mut ui = ui.new_child(inside);
        ui.spacing_mut().item_spacing.x = 2.0;
        for (view, sign, name, _) in VIEWS.into_iter().rev() {
            let button = IconButton::new(sign).side(21.0).on(self.view == view);
            let button = ui.add(button.says(name));
            if Hint::new(name).over(button).clicked() {
                self.view = view;
            }
        }
    }

    fn spectrum(&mut self, painter: &Painter, screen: Rect, samples: &[f32], rate: f32, dt: f32) {
        const EACH: f32 = 4.0;
        let count = (screen.width() / EACH) as usize;
        let heard = levels(samples, rate, count);
        self.bars.resize(count, 0.0);
        for (i, (bar, heard)) in self.bars.iter_mut().zip(heard).enumerate() {
            // Up at once, and down as the eye can follow.
            *bar = heard.max(*bar - 2.5 * dt);
            let left = screen.left() + i as f32 * EACH;
            let tall = (*bar * (screen.height() - 6.0)).max(1.0);
            let bar = Rect::from_min_max(
                pos2(left, screen.bottom() - tall),
                pos2(left + EACH - 1.0, screen.bottom()),
            );
            painter.rect_filled(bar, 0.0, theme::TEXT);
        }
    }

    fn remember(&mut self, painter: &Painter, screen: Rect, samples: &[f32], rate: f32, dt: f32) {
        self.owed += dt * COLUMNS as f32 / PAST;
        let due = self.owed as usize;
        self.owed -= due as f32;
        if due > 0 {
            let heard = levels(samples, rate, ROWS);
            let mut column = [0.0; ROWS];
            column.copy_from_slice(&heard);
            self.past.extend(std::iter::repeat_n(column, due));
            let old = self.past.len().saturating_sub(COLUMNS);
            self.past.drain(..old);
        }
        let mut picture = ColorImage::filled([COLUMNS, ROWS], Color32::TRANSPARENT);
        // The newest is at the right edge, and what came before goes to the left.
        let first = COLUMNS - self.past.len();
        for (x, column) in (first..).zip(&self.past) {
            for (y, level) in column.iter().enumerate() {
                let light = (level * level * 255.0) as u8;
                picture.pixels[(ROWS - 1 - y) * COLUMNS + x] = Color32::from_white_alpha(light);
            }
        }
        let options = TextureOptions::LINEAR;
        let texture = match &mut self.picture {
            Some(texture) => {
                texture.set(picture, options);
                texture
            }
            none => none.insert(painter.ctx().load_texture("scope", picture, options)),
        };
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        painter.image(texture.id(), screen, whole, Color32::WHITE);
    }
}

/// The wave of a screen as `count` heights from -1 to 1, to draw it elsewhere: on
/// the head of a closed section, with [`Section::trace`](crate::section::Section::trace).
pub fn trace(samples: &[f32], rate: f32, count: usize) -> Vec<f32> {
    let long = ((rate * WAVE) as usize).max(2);
    let from = begins(samples, long);
    let last = count.saturating_sub(1).max(1);
    let height = |i: usize| {
        let sample = samples.get(from + i * (long - 1) / last);
        // Loud as a voice it fills the screen, and louder it bends and stays in.
        (sample.copied().unwrap_or(0.0) * 3.0).tanh()
    };
    (0..count).map(height).collect()
}

fn wave(painter: &Painter, screen: Rect, samples: &[f32], rate: f32) {
    let tall = screen.height() * 0.46;
    let count = screen.width().max(2.0) as usize;
    let heights = trace(samples, rate, count + 1);
    let points = heights.iter().enumerate().map(|(i, height)| {
        let x = screen.left() + i as f32 / count as f32 * screen.width();
        pos2(x, screen.center().y - height * tall)
    });
    let line = Shape::line(points.collect(), Stroke::new(1.5, theme::TEXT));
    painter.add(line);
}

/// Where a wave of `long` samples begins, as late as it can and always at the
/// same part of it, so the line stands still: where it goes up through the middle
/// and highest after.
fn begins(samples: &[f32], long: usize) -> usize {
    let last = samples.len().saturating_sub(long);
    let first = last.saturating_sub(long);
    let rises = (first + 1..last).filter(|i| samples[i - 1] < 0.0 && samples[*i] >= 0.0);
    let after = |i: &usize| samples[*i..*i + long / 24].iter().sum::<f32>();
    rises
        .max_by(|a, b| after(a).total_cmp(&after(b)))
        .unwrap_or(last)
}

/// How loud each of `count` pitches is, from 0 to 1.
fn levels(samples: &[f32], rate: f32, count: usize) -> Vec<f32> {
    let mut parts = vec![[0.0; 2]; SAMPLES];
    let heard = &samples[samples.len().saturating_sub(SAMPLES)..];
    let missing = SAMPLES - heard.len();
    for (i, sample) in heard.iter().enumerate() {
        let at = (missing + i) as f32 / SAMPLES as f32;
        // In and out softly: a cut wave has pitches of its own.
        parts[missing + i][0] = sample * (0.5 - 0.5 * (at * std::f32::consts::TAU).cos());
    }
    transform(&mut parts);
    let half = SAMPLES / 2;
    let loud = |i: usize| {
        let [a, b] = parts[i.min(half - 1)];
        a.hypot(b) * 4.0 / SAMPLES as f32
    };
    let [low, high] = PITCHES;
    let part = |i: f32| low * (high / low).powf(i / count as f32) * SAMPLES as f32 / rate;
    (0..count)
        .map(|i| {
            let (from, to) = (part(i as f32), part(i as f32 + 1.0));
            let level = if to - from > 1.0 {
                (from as usize..=to as usize).map(loud).fold(0.0, f32::max)
            } else {
                // Low down many bars share two parts: a line between them.
                let middle = (from + to) / 2.0;
                let (i, t) = (middle as usize, middle.fract());
                loud(i) * (1.0 - t) + loud(i + 1) * t
            };
            let decibels = 20.0 * level.max(1e-6).log10();
            ((decibels - QUIET) / (LOUD - QUIET)).clamp(0.0, 1.0)
        })
        .collect()
}

/// The fast Fourier transform, in place, of as many parts as a power of two.
fn transform(parts: &mut [[f32; 2]]) {
    let count = parts.len();
    let mut j = 0;
    for i in 1..count {
        let mut bit = count >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            parts.swap(i, j);
        }
    }
    let mut long = 2;
    while long <= count {
        let angle = -std::f64::consts::TAU / long as f64;
        let turns: Vec<[f32; 2]> = (0..long / 2)
            .map(|k| {
                let (sin, cos) = (angle * k as f64).sin_cos();
                [cos as f32, sin as f32]
            })
            .collect();
        for block in parts.chunks_mut(long) {
            let (low, high) = block.split_at_mut(long / 2);
            for ((a, b), [cos, sin]) in low.iter_mut().zip(high).zip(&turns) {
                let turned = [b[0] * cos - b[1] * sin, b[0] * sin + b[1] * cos];
                *b = [a[0] - turned[0], a[1] - turned[1]];
                *a = [a[0] + turned[0], a[1] + turned[1]];
            }
        }
        long *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn tone(hz: f32, loud: f32, from: usize) -> Vec<f32> {
        (from..from + 2 * SAMPLES)
            .map(|i| loud * (i as f32 * hz / RATE * std::f32::consts::TAU).sin())
            .collect()
    }

    #[test]
    fn a_tone_stands_at_its_pitch_and_silence_is_flat() {
        for hz in [110.0, 440.0, 3000.0] {
            let levels = levels(&tone(hz, 0.3, 0), RATE, 100);
            let top = (0..100).max_by(|a, b| levels[*a].total_cmp(&levels[*b]));
            let want = (hz / PITCHES[0]).ln() / (PITCHES[1] / PITCHES[0]).ln() * 100.0;
            assert!(
                (top.unwrap() as f32 - want).abs() < 2.5,
                "{top:?} for {want}"
            );
            assert!(levels[top.unwrap()] > 0.8);
        }
        assert!(levels(&[0.0; 100], RATE, 100).iter().all(|l| *l == 0.0));
    }

    #[test]
    fn a_wave_begins_at_the_same_part_of_it_whenever_it_is_seen() {
        for from in [0, 37, 180, 333] {
            let samples = tone(220.0, 0.3, from);
            let begins = begins(&samples, 1440);
            assert!(samples[begins].abs() < 0.02 && samples[begins + 20] > 0.1);
        }
        assert_eq!(begins(&[0.0; 3000], 1440), 1560);
        assert_eq!(begins(&[], 1440), 0);
    }

    #[test]
    fn every_view_draws_what_little_there_is() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut scope = Scope::default();
        for (view, ..) in VIEWS {
            scope.view = view;
            for samples in [vec![], vec![0.5; 10], tone(300.0, 0.5, 0)] {
                let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.set_max_width(260.0);
                    scope.show(ui, &samples, RATE, 120.0);
                    assert!((ui.min_rect().height() - 120.0).abs() < 0.5);
                });
            }
        }
    }
}
