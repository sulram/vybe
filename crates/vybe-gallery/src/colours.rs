//! The page of the colours: the tokens of the theme, each with its contrast.

use vybe_egui::{egui, theme};

use crate::title;

pub fn show(ui: &mut egui::Ui) {
    title(
        ui,
        "Colours",
        "The tokens, with their contrast on the panel. Text asks for 4.5, the edge of a control for 3.",
    );
    egui::Grid::new("colours")
        .num_columns(4)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            for (name, colour, role) in [
                (
                    "SURFACE_SUNKEN",
                    theme::SURFACE_SUNKEN,
                    "a field typed in, a list open",
                ),
                ("SURFACE", theme::SURFACE, "a panel"),
                ("SURFACE_RAISED", theme::SURFACE_RAISED, "a menu, a card"),
                ("SURFACE_ACTIVE", theme::SURFACE_ACTIVE, "under the pointer"),
                (
                    "BORDER_SUBTLE",
                    theme::BORDER_SUBTLE,
                    "a line between parts",
                ),
                ("RAIL", theme::RAIL, "a rail, a control pressed"),
                ("BORDER", theme::BORDER, "the edge of a control"),
                ("TEXT_SUBTLE", theme::TEXT_SUBTLE, "a detail"),
                ("TEXT_MUTED", theme::TEXT_MUTED, "a label"),
                ("TEXT", theme::TEXT, "a value, what is on"),
                ("INFO", theme::INFO, "information"),
                ("SUCCESS", theme::SUCCESS, "done"),
                ("WARNING", theme::WARNING, "it goes on, short of something"),
                ("DANGER", theme::DANGER, "a refusal, a mistake"),
            ] {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(64.0, 28.0), egui::Sense::hover());
                ui.painter().rect(
                    rect,
                    4.0,
                    colour,
                    egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                ui.monospace(name);
                ui.monospace(format!("{:5.2}", theme::contrast(colour, theme::SURFACE)));
                ui.label(role);
                ui.end_row();
            }
        });
}
