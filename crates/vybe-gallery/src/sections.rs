//! The pages of the sections and of the scroll: the settings of a woven picture, in
//! sections of each look, and in a panel shorter than they are.

use vybe_egui::row::value;
use vybe_egui::section::{Look, Section, Sections};
use vybe_egui::widget::{choose, scroll, scroll_gliding, segmented_wide};
use vybe_egui::{egui, theme};

use crate::title;

pub struct Cloth {
    /// One section open at a time.
    one: bool,
    face: usize,
    side: usize,
    weave: usize,
    cloth: [f64; 4],
    steps: [f64; 3],
}

impl Cloth {
    pub fn new() -> Self {
        Self {
            one: false,
            face: 2,
            side: 0,
            weave: 1,
            cloth: [16.0, 0.35, 0.62, 0.65],
            steps: [3.0, 2.0, 3.0],
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Sections",
            "The whole head opens and closes; with Option, all of them. A summary says what is set inside a closed one.",
        );
        ui.checkbox(&mut self.one, "one at a time");
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            for (name, look, summary) in [
                ("Look::Line", Look::Line, false),
                ("Look::Line, summary", Look::Line, true),
                ("Look::Card, summary", Look::Card, true),
            ] {
                let size = egui::vec2(244.0, 0.0);
                let down = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(size, down, |ui| {
                    ui.monospace(name);
                    let frame = egui::Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
                        .inner_margin(12);
                    frame.show(ui, |ui| {
                        ui.set_width(size.x - 26.0);
                        self.settings(ui, name, look, summary);
                    });
                });
            }
        });
    }

    pub fn scrolled(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Scroll",
            "A panel shorter than what it holds. Scroll each, and put the pointer on each bar.",
        );
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 32.0;
            for (name, what, which) in [
                (
                    "egui::ScrollArea",
                    "The bar covers the edge of the cards.",
                    0,
                ),
                (
                    "widget::scroll",
                    "The bar runs in the margin, beside the cards.",
                    1,
                ),
                (
                    "widget::scroll_gliding",
                    "The same, and a finger throws it.",
                    2,
                ),
            ] {
                let down = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(egui::vec2(300.0, 0.0), down, |ui| {
                    ui.monospace(name);
                    ui.weak(what);
                    ui.add_space(4.0);
                    let size = egui::vec2(300.0, 340.0);
                    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    let edge = egui::Stroke::new(1.0, theme::BORDER_SUBTLE);
                    ui.painter()
                        .rect_stroke(rect, 0.0, edge, egui::StrokeKind::Outside);
                    // As a panel of a program: a margin, and nothing past it.
                    let within = egui::UiBuilder::new()
                        .id_salt(name)
                        .max_rect(rect.shrink2(egui::vec2(10.0, 0.0)));
                    ui.scope_builder(within, |ui| {
                        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                        let cards = |ui: &mut egui::Ui| {
                            ui.add_space(10.0);
                            self.settings(ui, name, Look::Card, true);
                            ui.add_space(10.0);
                        };
                        if which == 1 {
                            scroll(ui, cards);
                        } else if which == 2 {
                            scroll_gliding(ui, cards);
                        } else {
                            // In sight without the pointer, to compare.
                            let look = &mut ui.spacing_mut().scroll;
                            look.dormant_handle_opacity = look.active_handle_opacity;
                            egui::ScrollArea::vertical()
                                .auto_shrink(false)
                                .show(ui, cards);
                        }
                    });
                });
            }
        });
    }

    /// The settings of a woven picture, in three sections.
    fn settings(&mut self, ui: &mut egui::Ui, id: &str, look: Look, summary: bool) {
        const WEAVES: [&str; 3] = ["Chequered", "Diagonal", "Herringbone"];
        let head = |name, says: String| {
            let head = Section::new(name);
            if summary { head.summary(says) } else { head }
        };
        let group = Sections::new(id).look(look).one(self.one);
        group.show(ui, |list| {
            let says = format!("{} · {}", self.face + 1, ["A", "B"][self.side]);
            list.add(head("Face", says).open(), |ui| {
                let faces = [(0, "1", ""), (1, "2", ""), (2, "3", ""), (3, "4", "")];
                segmented_wide(ui, &mut self.face, &faces);
                let sides = [(0, "A", "The front"), (1, "B", "The lining")];
                segmented_wide(ui, &mut self.side, &sides);
                ui.weak("Work and city");
            });
            let says = format!("{} · {:.0} strips", WEAVES[self.weave], self.cloth[0]);
            list.add(head("Cloth", says).open(), |ui| {
                value(ui, "Weave", 120.0, |ui| {
                    egui::ComboBox::from_id_salt("weave")
                        .selected_text(WEAVES[self.weave])
                        .show_ui(ui, |ui| {
                            for (i, weave) in WEAVES.into_iter().enumerate() {
                                choose(ui, &mut self.weave, i, weave);
                            }
                        });
                });
                let names = ["Strips", "Uneven widths", "Relief", "Shadow"];
                for (i, name) in names.into_iter().enumerate() {
                    let field = egui::DragValue::new(&mut self.cloth[i]);
                    let field = match i {
                        0 => field.speed(0.1).max_decimals(0),
                        _ => field.speed(0.01).max_decimals(2),
                    };
                    value(ui, name, theme::VALUE, |ui| ui.add(field));
                }
            });
            let says = format!("{:.0} s", self.steps.iter().sum::<f64>());
            list.add(head("Passage", says), |ui| {
                for (i, name) in ["One picture", "Weaving", "Half and half"]
                    .into_iter()
                    .enumerate()
                {
                    let field = egui::DragValue::new(&mut self.steps[i]);
                    let field = field.speed(0.05).max_decimals(1).suffix(" s");
                    value(ui, name, theme::VALUE, |ui| ui.add(field));
                }
            });
        });
    }
}
