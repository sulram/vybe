//! The page of the gizmo: a square to move and scale.

use vybe_egui::gizmo::{Place, Placer};
use vybe_egui::{egui, theme};

use crate::title;

pub struct Gizmo {
    placer: Placer,
    /// Where the square is, from the middle, and its scale.
    placed: (egui::Vec2, f32),
}

impl Gizmo {
    pub fn new() -> Self {
        Self {
            placer: Placer::default(),
            placed: (egui::Vec2::ZERO, 1.0),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Gizmo",
            "Drag the middle or an arrow to move the square, and the ring to scale it.",
        );
        let size = egui::vec2(ui.available_width(), 480.0);
        let (room, canvas) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let painter = ui.painter_at(room);
        painter.rect_filled(room, 6.0, theme::SURFACE_SUNKEN);
        const HALF: f32 = 80.0;
        let mut place = Place {
            at: room.center() + self.placed.0,
            scale: self.placed.1,
        };
        let square = egui::Vec2::splat(2.0 * HALF * place.scale);
        let square = egui::Rect::from_center_size(place.at, square);
        painter.rect_filled(square, 4.0, theme::SURFACE_ACTIVE);
        let radius = HALF * std::f32::consts::SQRT_2;
        self.placer.show(ui, &canvas, &mut place, radius);
        self.placed = (place.at - room.center(), place.scale);
    }
}
