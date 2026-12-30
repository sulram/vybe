//! The page of the switches: a state of two values, in each look.

use vybe_egui::widget::{Look, Switch};
use vybe_egui::{egui, icon};

use crate::title;

pub struct Switches {
    hidden: bool,
    locked: bool,
    magnet: bool,
}

impl Switches {
    pub fn new() -> Self {
        Self {
            hidden: false,
            locked: true,
            magnet: true,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Switches",
            "A state of two values. It says how the thing is; the hover text says what a click does.",
        );
        for (look, name, when) in [
            (
                Look::IconToPill,
                "Look::IconToPill",
                "For a state that is the exception: quiet at rest, a pill when on.",
            ),
            (
                Look::Icon,
                "Look::Icon",
                "For a row of a list or a bar, short of room.",
            ),
            (
                Look::Pill,
                "Look::Pill",
                "Where both states are worth reading.",
            ),
        ] {
            ui.monospace(name);
            ui.weak(when);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (on, when_on, when_off) in [
                    (
                        &mut self.hidden,
                        (icon::EYE_OFF, "Hidden"),
                        (icon::EYE, "Visible"),
                    ),
                    (
                        &mut self.locked,
                        (icon::LOCK, "Locked"),
                        (icon::LOCK_OPEN, "Unlocked"),
                    ),
                    (
                        &mut self.magnet,
                        (icon::MAGNET, "Snaps"),
                        (icon::MAGNET, "Free"),
                    ),
                ] {
                    if ui
                        .add(Switch::new(*on, when_on, when_off).look(look))
                        .clicked()
                    {
                        *on = !*on;
                    }
                }
            });
            ui.add_space(20.0);
        }
    }
}
