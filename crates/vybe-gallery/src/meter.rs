//! The page of the meter, and the meter over the picture of the showcase.

use vybe_egui::floating;
use vybe_egui::meter::Meter;
use vybe_egui::widget::{Hint, IconButton};
use vybe_egui::{egui, icon};

use crate::title;

pub fn show(ui: &mut egui::Ui, meter: &mut Meter) {
    title(
        ui,
        "Meter",
        "The pictures of a second: a late one is a dent in the line. A click opens the parts.",
    );
    meter.done("page");
    corner(ui, meter, ui.next_widget_position());
    meter.done("meter");
}

/// The meter with its corner there, or the button that brings it back.
pub fn corner(ui: &mut egui::Ui, meter: &mut Meter, corner: egui::Pos2) {
    if meter.show(ui, corner).is_some() {
        return;
    }
    let place = egui::Rect::from_min_size(corner, egui::Vec2::splat(32.0));
    let button = IconButton::new(icon::GAUGE).side(32.0).says("Performance");
    let button = floating::over(ui, "performance", place, |ui| ui.put(place, button));
    if Hint::new("Performance").over(button).clicked() {
        meter.on = true;
    }
}
