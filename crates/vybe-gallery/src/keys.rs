//! The page of the keys: the sheet of a small program that shows a scene.

use vybe_egui::{egui, keys};

use crate::title;

const CAMERA: keys::Group = (
    "Camera",
    &[
        ("Orbit", "drag", "Around the middle of the picture."),
        ("Slide", "right drag / [Shift] drag", "Over a handle too."),
        ("Zoom", "scroll", "Nearer and further."),
        ("Go to the selected", "[F]", "As near as shows it whole."),
    ],
);
const EDIT: keys::Group = (
    "Edit",
    &[
        ("Select nothing", "[Esc]", "With no drag to give up."),
        (
            "Duplicate",
            "[Cmd][D]",
            "The copy is then the one selected.",
        ),
        (
            "Turn a step",
            "[Alt][←][→]",
            "A step is the snap's, or a degree with the snap off.",
        ),
        ("Undo", "[Cmd][Z]", "The last change."),
        ("Redo", "[Shift][Cmd][Z]", "What was undone."),
    ],
);

#[derive(Default)]
pub struct Keys {
    /// The window of the sheet.
    pub help: bool,
}

impl Keys {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Keys",
            "What the keys and the mouse of a program do, in one sheet. Cmd and Alt are written as the keyboards of the system write them.",
        );
        if ui.button("Open it in its window").clicked() {
            self.help = true;
        }
        keys::help(ui.ctx(), "Controls", &[&[CAMERA], &[EDIT]], &mut self.help);
        ui.add_space(18.0);
        ui.strong("Drawn in place");
        ui.add_space(8.0);
        let width = ui.available_width().min(362.0);
        let read = ui
            .scope(|ui| {
                ui.set_max_width(width);
                keys::sheet(ui, &[CAMERA, EDIT])
            })
            .inner;
        ui.weak(read.unwrap_or("Point at a line to read more."));
    }
}
