//! The page of an instrument: a card with a screen, and the knobs of a tone.

use std::f32::consts::TAU;

use vybe_egui::knob::Knob;
use vybe_egui::row::cells;
use vybe_egui::scope::{self, SAMPLES, Scope, View};
use vybe_egui::section::{Look, Section, Sections};
use vybe_egui::widget::IconButton;
use vybe_egui::{egui, theme};

use crate::title;

const RATE: f32 = 48_000.0;

/// The tone, which is drawn and not played.
struct Tone {
    /// Octaves up or down of 110 cycles a second.
    octave: i32,
    /// How much of its highs it has.
    bright: f32,
    sway: f32,
    level: f32,
    attack: f32,
    every: f32,
}

const REST: Tone = Tone {
    octave: 0,
    bright: 0.6,
    sway: 0.3,
    level: 0.7,
    attack: 0.1,
    every: 1.5,
};

pub struct Audio {
    tone: Tone,
    card: Scope,
    views: [Scope; 3],
    muted: bool,
}

impl Audio {
    pub fn new() -> Self {
        let views = [View::Wave, View::Spectrum, View::Past];
        Self {
            // Two away from their rest, to show the way back.
            tone: Tone {
                bright: 0.8,
                every: 2.5,
                ..REST
            },
            card: Scope::default(),
            views: views.map(Scope::new),
            muted: false,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Audio",
            "The face of an instrument. A knob turns up as it is dragged up.",
        );
        let now = ui.input(|input| input.time);
        let heard = self.tone.last(now);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.vertical(|ui| {
                ui.set_width(270.0);
                let card = Sections::new("instrument").look(Look::Card);
                card.show(ui, |list| {
                    let section = Section::new("Tone").summary("knob::Knob and scope::Scope");
                    let section = section.trace(scope::trace(&heard, RATE, 64));
                    list.add(section.open(), |ui| self.card(ui, &heard));
                    let closed = Section::new("Closed").summary("Section::trace and button");
                    let closed = closed.trace(scope::trace(&heard, RATE, 64));
                    let mut mute = false;
                    let button = IconButton::mute(self.muted);
                    let closed = closed.button(button, &mut mute);
                    list.add(closed, |ui| {
                        ui.label("The line is on the head while it is closed.")
                    });
                    self.muted ^= mute;
                });
            });
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().min(420.0));
                ui.spacing_mut().item_spacing.y = 10.0;
                for scope in &mut self.views {
                    scope.show(ui, &heard, RATE, 130.0);
                }
            });
        });
    }

    fn card(&mut self, ui: &mut egui::Ui, heard: &[f32]) {
        ui.spacing_mut().item_spacing.y = 8.0;
        self.card.show(ui, heard, RATE, 124.0);
        let tone = &mut self.tone;
        cells(ui, 4, 48.0, |ui, i| {
            match i {
                0 => {
                    let octave = Knob::new("Octave", &mut tone.octave, -1..=3);
                    octave.rest(REST.octave).decimals(0).show(ui);
                    return;
                }
                1 => Knob::new("Bright", &mut tone.bright, 0.0..=1.0)
                    .rest(REST.bright)
                    .says("How much of its highs it has."),
                2 => Knob::new("Sway", &mut tone.sway, 0.0..=1.0)
                    .rest(REST.sway)
                    .says("How far its pitch goes up and down."),
                _ => Knob::new("Level", &mut tone.level, 0.0..=1.0).rest(REST.level),
            }
            .show(ui);
        });
        let inside = Sections::new("more").look(Look::Inside);
        inside.show(ui, |list| {
            list.add(Section::new("More").open(), |ui| {
                cells(ui, 4, 48.0, |ui, i| {
                    let knob = match i {
                        0 => Knob::new("Attack", &mut tone.attack, 0.0..=0.5).rest(REST.attack),
                        1 => Knob::new("Every", &mut tone.every, 0.5..=4.0).rest(REST.every),
                        _ => return,
                    };
                    knob.decimals(1).suffix("s").show(ui);
                });
            });
        });
        ui.label(
            egui::RichText::new("The rest of a card opens inside it.").color(theme::TEXT_SUBTLE),
        );
    }
}

impl Tone {
    /// What it was for the last moments before `now`, in seconds.
    fn last(&self, now: f64) -> Vec<f32> {
        let hz = 110.0 * (self.octave as f32).exp2();
        let every = f64::from(self.every);
        (0..SAMPLES * 2)
            .map(|i| {
                let time = now - (SAMPLES * 2 - i) as f64 / f64::from(RATE);
                let since = time.rem_euclid(every) as f32;
                let loud = (since / self.attack.max(0.005)).min(1.0) * (-since * 2.0).exp();
                let sway = 0.8 * self.sway * (time.rem_euclid(1000.0) as f32 * 5.0 * TAU).sin();
                let turns = (time * f64::from(hz)).fract() as f32 * TAU + sway;
                let parts = (1..=12).map(|part| {
                    let part = part as f32;
                    (turns * part).sin() / part.powf(3.5 - 2.7 * self.bright)
                });
                0.35 * self.level * loud * parts.sum::<f32>()
            })
            .collect()
    }
}
