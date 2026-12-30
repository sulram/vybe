//! The page of the ruler: an angle on a tape without an end.

use vybe_egui::ruler::Ruler;
use vybe_egui::widget::{self, segmented_wide};
use vybe_egui::{egui, theme};

use crate::title;

pub struct Rulers {
    /// Of the first ruler and of the second, with the inertia of one and the step of
    /// the other.
    angles: [f64; 2],
    inertia: f32,
    step: u32,
}

impl Rulers {
    pub fn new() -> Self {
        Self {
            angles: [222.0, 45.0],
            inertia: 0.5,
            step: 15,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Ruler",
            "An angle on a tape without an end. Drag it, throw it, or type: 450 is 90.",
        );
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            let [free, stiff] = &mut self.angles;
            card(ui, "Free", *free, |ui| {
                Ruler::new("Angle", free).inertia(self.inertia).show(ui);
                ui.add_space(8.0);
                let compact = Ruler::new("Compact", free).inertia(self.inertia);
                compact.compact().show(ui);
                ui.add_space(8.0);
                widget::named(ui, "Inertia", &mut self.inertia, 0.5);
                let inertia = egui::Slider::new(&mut self.inertia, 0.0..=5.0);
                theme::slider(ui, inertia.fixed_decimals(1).suffix(" s"));
            });
            card(ui, "By steps", *stiff, |ui| {
                Ruler::new("Angle", stiff)
                    .step(f64::from(self.step))
                    .show(ui);
                ui.add_space(8.0);
                let compact = Ruler::new("Compact", stiff).step(f64::from(self.step));
                compact.compact().show(ui);
                ui.add_space(8.0);
                ui.label("Step");
                let ways = [(5, "5°", ""), (15, "15°", ""), (45, "45°", "")];
                segmented_wide(ui, &mut self.step, &ways);
            });
        });
    }
}

/// A panel with a hand over it, turned to `angle`.
fn card(ui: &mut egui::Ui, name: &str, angle: f64, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::SURFACE_RAISED)
        .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(6)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                ui.strong(name);
                let size = egui::vec2(ui.available_width(), 150.0);
                let (place, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let (middle, far) = (place.center(), 60.0);
                let edge = egui::Stroke::new(1.0, theme::BORDER);
                ui.painter().circle_stroke(middle, far, edge);
                // 0 is up, and it goes as a clock does.
                let hand = middle + far * egui::Vec2::angled((angle as f32 - 90.0).to_radians());
                let line = egui::Stroke::new(2.0, theme::TEXT);
                ui.painter().line_segment([middle, hand], line);
                ui.painter().circle_filled(hand, 5.0, theme::TEXT);
                add(ui);
            });
        });
}
