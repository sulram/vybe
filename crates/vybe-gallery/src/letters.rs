//! The page of the letters: the two families, in each style.

use vybe_egui::egui;

use crate::title;

pub fn show(ui: &mut egui::Ui) {
    title(
        ui,
        "Letters",
        "Space Grotesk for what is read, JetBrains Mono for what is operated.",
    );
    egui::Grid::new("letters")
        .num_columns(2)
        .spacing([24.0, 16.0])
        .show(ui, |ui| {
            for (style, name) in [
                (egui::TextStyle::Heading, "Heading"),
                (egui::TextStyle::Body, "Body"),
                (egui::TextStyle::Small, "Small"),
                (egui::TextStyle::Button, "Button"),
                (egui::TextStyle::Monospace, "Monospace"),
            ] {
                let size = style.resolve(ui.style()).size;
                ui.monospace(format!("{name} {size}"));
                ui.label(
                    egui::RichText::new("Projeção à distância: 3.268 m × 1.84 m, 212 lux")
                        .text_style(style),
                );
                ui.end_row();
            }
        });
}
