//! The page of the cycle: what takes turns, as a bar, a ring and a clock.

use std::time::Duration;

use vybe_egui::cycle::{Count, Cycle};
use vybe_egui::row::row;
use vybe_egui::section::{Section, Sections};
use vybe_egui::widget::{Hint, IconButton};
use vybe_egui::{egui, icon};

use crate::title;

#[derive(Default)]
pub struct Turns {
    /// Seconds the button put the clock ahead.
    skipped: f32,
}

impl Turns {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Cycle",
            "What takes turns. Each sector is as long as its time; the one that runs fills up.",
        );
        let time = ui.input(|input| input.time) as f32 + self.skipped;
        ui.ctx().request_repaint_after(Duration::from_millis(33));

        let show = [("Playing", 20.0), ("Silent", 40.0)];
        let show = Cycle::new(&show).at(time + 12.0);
        let breath = [("In", 4.0), ("Hold", 7.0), ("Out", 8.0), ("Rest", 3.0)];
        let breath = Cycle::new(&breath).at(time + 6.0);
        ui.monospace("Cycle::bar");
        ui.weak("A line of a panel. The pointer over a sector reads its time and its share.");
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.set_max_width(420.0);
            row(ui, "two", |ui| {
                show.bar_with(ui, |ui| {
                    let side = ui.spacing().interact_size.y;
                    let count = ui.available_width() - side - ui.spacing().item_spacing.x;
                    ui.add_sized([count, side], egui::Label::new(show.reads()));
                    let skip = ui.add(IconButton::new(icon::SKIP).edge().says("Skip"));
                    if (Hint::new("Skip")
                        .more("The next one starts now.")
                        .over(skip))
                    .clicked()
                    {
                        self.skipped += show.left();
                    }
                });
            });
            row(ui, "four", |ui| breath.bar(ui));
            row(ui, "at rest", |ui| {
                Cycle::new(&[("Playing", 20.0), ("Silent", 40.0)]).bar(ui)
            });
        });
        ui.add_space(20.0);

        ui.monospace("Cycle::ring");
        ui.weak("A dial, for a card or a screen read from afar. Its count is the time left, or a percent.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            show.ring(ui, 120.0);
            breath.ring(ui, 120.0);
            breath.count(Count::Percent).ring(ui, 72.0);
            breath.ring(ui, 24.0);
        });
        ui.add_space(20.0);

        ui.monospace("Section::clock");
        ui.weak("On the head of a section, read while it is closed.");
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.set_max_width(420.0);
            Sections::new("clocks").show(ui, |list| {
                list.add(Section::new("Music").clock(show), |ui| show.bar(ui));
                list.add(Section::new("Breath").clock(breath), |ui| breath.bar(ui));
            });
        });
    }
}
