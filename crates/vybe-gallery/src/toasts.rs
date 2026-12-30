//! The page of the toasts: what happened, in each tone.

use vybe_egui::egui;
use vybe_egui::toast::{Toast, Tone};

use crate::title;

#[derive(Default)]
pub struct Toasts {
    said: usize,
}

impl Toasts {
    /// The page adds to `toasts`, which stand over every page.
    pub fn show(&mut self, ui: &mut egui::Ui, toasts: &mut Vec<Toast>) {
        title(
            ui,
            "Toasts",
            "What happened, over the window and in its tone, each with a button that copies its text. Press one to see it in the corner.",
        );
        for (tone, name, when, text, hint) in [
            (
                Tone::Busy,
                "Tone::Busy",
                "Work that goes on. The program takes it down when it ends.",
                "Copying show.mov into the scene",
                "1.2 of 3.4 GB",
            ),
            (
                Tone::Info,
                "Tone::Info",
                "Something to know.",
                "The file changed outside; this is how it is now",
                "",
            ),
            (
                Tone::Success,
                "Tone::Success",
                "Done as asked.",
                "Saved as blackbox-2.scene",
                "",
            ),
            (
                Tone::Warning,
                "Tone::Warning",
                "It goes on, short of something. It stays while that is so.",
                "No signal from TouchDesigner/s1",
                "The projector shows the test pattern until it comes",
            ),
            (
                Tone::Danger,
                "Tone::Danger",
                "Refused, or failed. It says the next step.",
                "`left` is not the name of an element",
                "Names in this scene: ground, back, cube",
            ),
        ] {
            ui.horizontal(|ui| {
                // Busy and Warning stand for something that lasts.
                let passes = !matches!(tone, Tone::Busy | Tone::Warning);
                if ui.button(name).clicked() {
                    self.said += 1;
                    let toast = Toast::new(tone, format!("{text} · {}", self.said)).hint(hint);
                    toasts.push(if passes { toast.passes() } else { toast });
                }
                ui.colored_label(
                    tone.colour(),
                    if passes {
                        "passes in 5 s or on a click"
                    } else {
                        "stays"
                    },
                );
            });
            ui.weak(when);
            ui.add_space(12.0);
        }
        if ui
            .add_enabled(!toasts.is_empty(), egui::Button::new("Take all down"))
            .clicked()
        {
            toasts.clear();
        }
    }
}

/// One of each tone, for the picture of the page.
pub fn each() -> Vec<Toast> {
    vec![
        Toast::new(Tone::Busy, "Copying show.mov into the scene").hint("1.2 of 3.4 GB"),
        Toast::new(
            Tone::Info,
            "The file changed outside; this is how it is now",
        )
        .passes(),
        Toast::new(Tone::Success, "Saved as blackbox-2.scene")
            .link("Open")
            .link("Show in Finder")
            .passes(),
        Toast::new(Tone::Warning, "No signal from TouchDesigner/s1")
            .hint("The projector shows the test pattern until it comes"),
        Toast::new(Tone::Danger, "`left` is not the name of an element")
            .hint("Names in this scene: ground, back, cube")
            .passes(),
    ]
}
