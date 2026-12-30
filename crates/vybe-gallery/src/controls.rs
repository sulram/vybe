//! The page of the controls: egui's own and a few of the crate's, in one form.

use vybe_egui::select::select;
use vybe_egui::text_area::TextArea;
use vybe_egui::widget::{
    self, Hint, IconButton, accent, choice, choose, segmented, segmented_wide, text_field,
};
use vybe_egui::{egui, icon, theme};

use crate::title;

pub struct Controls {
    enabled: bool,
    name: String,
    note: String,
    number: f64,
    amount: f32,
    far: f64,
    choice: usize,
    look: usize,
    face: usize,
    ticked: [bool; 2],
    magnet: bool,
}

impl Controls {
    pub fn new() -> Self {
        Self {
            enabled: true,
            name: "left".to_string(),
            note: "Pull the corner to make it taller. A double click there puts it back. Text taller than the box scrolls inside it, and the bar ends over the corner."
                .into(),
            number: -3.268,
            amount: 0.12,
            far: 24.0,
            choice: 0,
            look: 0,
            face: 2,
            ticked: [false, true],
            magnet: true,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Controls",
            "egui's own, in the theme. A control at rest is an edge; it darkens while it is typed in or open.",
        );
        ui.checkbox(&mut self.enabled, "enabled");
        ui.add_space(12.0);
        // The same controls on the two surfaces a program puts them on.
        for (name, fill) in [
            ("On a panel", theme::SURFACE),
            ("On a card", theme::SURFACE_RAISED),
        ] {
            ui.strong(name);
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
                .corner_radius(6)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.add_enabled_ui(self.enabled, |ui| self.form(ui, name));
                });
            ui.add_space(12.0);
        }
    }

    fn form(&mut self, ui: &mut egui::Ui, id: &str) {
        egui::Grid::new(id)
            .num_columns(2)
            .min_col_width(90.0)
            .spacing([12.0, 10.0])
            .show(ui, |ui| {
                ui.label("button");
                ui.horizontal(|ui| {
                    let _ = ui.button("Save");
                    let _ = ui.button(format!("{}  Add object", icon::PLUS));
                    let undo = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
                    let button = ui.add(IconButton::new(icon::UNDO).edge());
                    Hint::new("Undo").keys(undo).over(button);
                });
                ui.end_row();

                ui.label("text");
                text_field(
                    ui,
                    egui::TextEdit::singleline(&mut self.name).desired_width(180.0),
                );
                ui.end_row();

                ui.label("text area");
                ui.scope(|ui| {
                    ui.set_max_width(260.0);
                    TextArea::new(("note", id), &mut self.note).show(ui);
                });
                ui.end_row();

                ui.label("number");
                ui.add(
                    egui::DragValue::new(&mut self.number)
                        .speed(0.02)
                        .suffix(" m"),
                )
                .on_hover_text("Drag it, or click to type");
                ui.end_row();

                ui.label("choice");
                let kinds = ["projector", "box", "wall"];
                egui::ComboBox::from_id_salt((id, "kind"))
                    .selected_text(kinds[self.choice])
                    .show_ui(ui, |ui| {
                        for (i, kind) in kinds.into_iter().enumerate() {
                            choose(ui, &mut self.choice, i, kind);
                        }
                    });
                ui.end_row();

                ui.label("colours");
                let looks: [(usize, &str, &[egui::Color32]); 4] = [
                    (0, "Night", &[egui::Color32::BLACK, theme::WARNING]),
                    (1, "Paper", &[egui::Color32::WHITE, egui::Color32::BLACK]),
                    (2, "One colour", &[theme::INFO]),
                    (3, "None", &[]),
                ];
                ui.scope(|ui| {
                    ui.set_max_width(180.0);
                    select(ui, (id, "colours"), &mut self.look, &looks);
                });
                ui.end_row();

                ui.label("one of a few");
                ui.horizontal(|ui| {
                    for (i, kind) in kinds.into_iter().enumerate() {
                        if choice(ui, self.choice == i, kind).clicked() {
                            self.choice = i;
                        }
                    }
                });
                ui.end_row();

                ui.label("one of two");
                ui.horizontal(|ui| {
                    let ways = [
                        (false, "Technical", "The one at rest"),
                        (true, "Realistic", "The other"),
                    ];
                    segmented(ui, &mut self.magnet, &ways);
                    accent(ui, |ui| ui.button(format!("{}  Add", icon::PLUS)));
                });
                ui.end_row();

                ui.label("one of four");
                ui.scope(|ui| {
                    ui.set_max_width(240.0);
                    let ways = [(0, "1", ""), (1, "2", ""), (2, "3", ""), (3, "4", "")];
                    segmented_wide(ui, &mut self.face, &ways);
                });
                ui.end_row();

                ui.label("a bar");
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (i, tool) in [icon::MOVE, icon::TURN, icon::TAPE].into_iter().enumerate() {
                        if ui.add(IconButton::new(tool).on(self.choice == i)).clicked() {
                            self.choice = i;
                        }
                    }
                    if ui
                        .add(IconButton::new(icon::MAGNET).on(self.magnet))
                        .clicked()
                    {
                        self.magnet = !self.magnet;
                    }
                    egui::ComboBox::from_id_salt((id, "step"))
                        .width(56.0)
                        .selected_text(format!("{} m", self.choice + 1))
                        .show_ui(ui, |ui| {
                            for i in 0..kinds.len() {
                                choose(ui, &mut self.choice, i, format!("{} m", i + 1));
                            }
                        });
                });
                ui.end_row();

                ui.label("ticks");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ticked[0], "horizontal");
                    ui.checkbox(&mut self.ticked[1], "ceiling");
                });
                ui.end_row();

                ui.label("radio");
                ui.horizontal(|ui| {
                    for (i, kind) in kinds.into_iter().enumerate() {
                        ui.radio_value(&mut self.choice, i, kind);
                    }
                });
                ui.end_row();

                ui.label("slider");
                ui.scope(|ui| {
                    ui.set_max_width(200.0);
                    theme::slider(ui, egui::Slider::new(&mut self.amount, 0.0..=0.3));
                });
                ui.end_row();

                ui.label("named");
                ui.vertical(|ui| {
                    ui.set_max_width(200.0);
                    widget::slider(ui, "Distance", &mut self.far, -80.0..=80.0, 2, -6.0);
                });
                ui.end_row();

                ui.label("hint");
                ui.vertical(|ui| {
                    // As the pointer over a control shows it.
                    let pull = egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::P);
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.vertical(|ui| {
                            Hint::new("Pull")
                                .keys(pull)
                                .more("Pulls a face out, or pushes it in.")
                                .show(ui);
                        });
                    });
                });
                ui.end_row();

                ui.label("messages");
                ui.horizontal(|ui| {
                    ui.label("a note");
                    ui.weak("a detail");
                    ui.colored_label(theme::INFO, "information");
                    ui.colored_label(theme::DANGER, "a mistake");
                });
                ui.end_row();
            });
    }
}
