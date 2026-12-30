//! The page of the widths: a panel arranges its rows by the room it has.

use vybe_egui::row::{cells, row, row_with};
use vybe_egui::{egui, icon, theme};

use crate::title;

pub struct Widths {
    width: f32,
    place: [f64; 3],
    turn: [f64; 3],
    lumens: f64,
    ticked: [bool; 2],
    amount: f32,
}

impl Widths {
    pub fn new() -> Self {
        Self {
            width: 324.0,
            place: [-3.268, 3.549, 3.016],
            turn: [0.0, -45.0, -180.0],
            lumens: 4200.0,
            ticked: [false, true],
            amount: 0.12,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Widths",
            "A panel arranges its rows by the width it has. Drag the slider, or the right edge of the first panel.",
        );
        ui.horizontal(|ui| {
            for (width, what) in [
                (180.0, "one field a line"),
                (240.0, "label over"),
                (324.0, "label beside"),
                (446.0, "wide"),
            ] {
                if ui.button(format!("{width} · {what}")).clicked() {
                    self.width = width;
                }
            }
        });
        ui.scope(|ui| {
            ui.set_max_width(446.0);
            theme::slider(
                ui,
                egui::Slider::new(&mut self.width, 160.0..=446.0)
                    .fixed_decimals(0)
                    .suffix(" pt"),
            );
        });
        ui.add_space(8.0);
        let width = self.width;
        let shown = self.panel(ui, "dragged", width);
        let edge = egui::Rect::from_min_max(
            shown.right_top() - egui::vec2(4.0, 0.0),
            shown.right_bottom() + egui::vec2(4.0, 0.0),
        );
        let edge = ui
            .interact(edge, ui.id().with("edge"), egui::Sense::drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
        if edge.dragged() {
            self.width = (self.width + edge.drag_delta().x).clamp(160.0, 446.0);
        }
        ui.add_space(16.0);
        ui.strong("Three widths at once");
        ui.horizontal_top(|ui| {
            for width in [180.0, 240.0, 300.0] {
                self.panel(ui, "still", width);
            }
        });
    }

    /// A panel of a program, `width` wide; where it was drawn.
    fn panel(&mut self, ui: &mut egui::Ui, id: &str, width: f32) -> egui::Rect {
        let frame = egui::Frame::new()
            .fill(theme::SURFACE_RAISED)
            .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
            .corner_radius(6)
            .inner_margin(8);
        ui.push_id((id, width as u32), |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    frame.show(ui, |ui| {
                        ui.set_width(width - 18.0);
                        self.rows(ui);
                    })
                },
            )
            .inner
            .response
            .rect
        })
        .inner
    }

    fn rows(&mut self, ui: &mut egui::Ui) {
        let axis = ["x ", "y ", "z "];
        row(ui, "pos", |ui| {
            cells(ui, 3, 60.0, |ui, i| {
                ui.add(
                    egui::DragValue::new(&mut self.place[i])
                        .prefix(axis[i])
                        .speed(0.02)
                        .max_decimals(3),
                );
            });
        });
        let mut reset = false;
        row_with(
            ui,
            |ui| {
                ui.label("rot");
                reset = ui
                    .add(egui::Button::new(icon::RESET).frame(false))
                    .on_hover_text("No turn")
                    .clicked();
            },
            |ui| {
                cells(ui, 3, 60.0, |ui, i| {
                    ui.add(
                        egui::DragValue::new(&mut self.turn[i])
                            .prefix(axis[i])
                            .max_decimals(1),
                    );
                });
            },
        );
        if reset {
            self.turn = [0.0; 3];
        }
        row(ui, "lumens", |ui| {
            cells(ui, 1, 0.0, |ui, _| {
                ui.add(egui::DragValue::new(&mut self.lumens).speed(50.0));
            });
        });
        row(ui, "content", |ui| {
            egui::ComboBox::from_id_salt("content")
                .selected_text("syphon:TouchDesigner/s1")
                .width(ui.available_width())
                .truncate()
                .show_ui(ui, |ui| ui.weak("drop a file on the window to add one"));
        });
        row(ui, "flip", |ui| {
            for (i, name) in ["horizontal", "ceiling"].into_iter().enumerate() {
                ui.checkbox(&mut self.ticked[i], name);
            }
        });
        row(ui, "haze", |ui| {
            theme::slider(ui, egui::Slider::new(&mut self.amount, 0.0..=0.3));
        });
    }
}
