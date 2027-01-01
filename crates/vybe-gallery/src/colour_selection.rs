//! The page of the controls that choose a colour.

use vybe_egui::egui::{self, Color32};
use vybe_egui::{colour, select::select, theme};

use crate::title;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const INKS: [Color32; 18] = [
    rgb(0xffffff),
    rgb(0xc8c8c8),
    rgb(0x8a8a8a),
    rgb(0x505050),
    rgb(0x262626),
    rgb(0x000000),
    rgb(0xe5383b),
    rgb(0xf3722c),
    rgb(0xf9c74f),
    rgb(0x90be6d),
    rgb(0x2a9d8f),
    rgb(0x4d908e),
    rgb(0x48bfe3),
    rgb(0x3a63d8),
    rgb(0x5a35b0),
    rgb(0x9d4edd),
    rgb(0xe56b9f),
    rgb(0x6b2737),
];

pub struct Chosen {
    look: usize,
    ink: Color32,
    any: Color32,
    glass: [u8; 4],
}

impl Chosen {
    pub fn new() -> Self {
        Self {
            look: 0,
            ink: INKS[8],
            any: rgb(0xffaee4),
            glass: [72, 191, 227, 140],
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Colour selection",
            "A few colours with names, a palette with none, or any colour there is.",
        );
        // The fields at the left, and what they open beside them.
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                part(ui, "Named", "Each a word and its colours.", |ui| {
                    let looks: [(usize, &str, &[Color32]); 4] = [
                        (0, "Night", &[Color32::BLACK, theme::WARNING]),
                        (1, "Paper", &[Color32::WHITE, Color32::BLACK]),
                        (2, "One colour", &[theme::INFO]),
                        (3, "None", &[]),
                    ];
                    select(ui, "looks", &mut self.look, &looks);
                });
                part(ui, "Palette", "A field that opens it.", |ui| {
                    colour::palette(ui, "ink", &mut self.ink, &INKS, 6);
                });
            });
            part(ui, "Palette, in the open", "Where there is room.", |ui| {
                colour::grid(ui, &mut self.ink, &INKS, 6);
            });
        });
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                part(ui, "Any colour", "A field that opens the mixer.", |ui| {
                    colour::any(ui, "any", &mut self.any);
                });
                part(ui, "With alpha", "And how much it covers.", |ui| {
                    colour::any_alpha(ui, "glass", &mut self.glass);
                });
            });
            part(
                ui,
                "Any colour, in the open",
                "By eye or by numbers.",
                |ui| {
                    colour::mixer(ui, "mixer", &mut self.any);
                },
            );
            part(
                ui,
                "With alpha, in the open",
                "One bar and one number more.",
                |ui| {
                    colour::mixer_alpha(ui, "glass mixer", &mut self.glass);
                },
            );
        });
    }
}

fn part(ui: &mut egui::Ui, name: &str, what: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(270.0);
        ui.strong(name);
        ui.weak(what);
        egui::Frame::new()
            .fill(theme::SURFACE_RAISED)
            .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
            .corner_radius(6)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_width(220.0);
                add(ui);
            });
        ui.add_space(12.0);
    });
}
