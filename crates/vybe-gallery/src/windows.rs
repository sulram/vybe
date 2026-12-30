//! The page of the windows: the same contents in a panel, and in a window of the
//! system.

use std::sync::{Arc, Mutex};

use vybe_egui::floating::Floating;
use vybe_egui::widget::Hint;
use vybe_egui::{egui, theme};

use crate::title;

/// What the second window shows and changes, held by both windows.
#[derive(Default)]
struct Second {
    /// The window of the system.
    open: bool,
    /// The panel over the page.
    panel: bool,
    ticked: bool,
    amount: f32,
}

#[derive(Default)]
pub struct Windows {
    second: Arc<Mutex<Second>>,
}

impl Windows {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // A page of a browser is one window, and opens no other.
        let one = ctx.embed_viewports();
        let says = match one {
            true => {
                "The same contents, in the page and in a panel over it. What one changes, the other shows."
            }
            false => {
                "The same contents, in a panel over this window or in a window of the system, which goes to another screen. What one changes, the other shows."
            }
        };
        title(ui, "Windows", says);
        ui.horizontal(|ui| {
            let mut second = self.second.lock().unwrap();
            if ui.button("Open inside this one").clicked() {
                second.panel = true;
            }
            if !one && ui.button("Open in its own window").clicked() {
                if second.open {
                    let id = egui::ViewportId::from_hash_of("second");
                    ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
                }
                second.open = true;
            }
        });
        ui.add_space(12.0);
        ui.strong("What both hold");
        shared(ui, &mut self.second.lock().unwrap());
    }

    /// The panel and the second window, over every page: each is there while it is
    /// shown.
    pub fn over(&self, ctx: &egui::Context) {
        {
            let mut second = self.second.lock().unwrap();
            let mut panel = second.panel;
            let floating = Floating::new("A second window").at([420.0, 240.0]);
            let floating = floating.width(352.0).open(&mut panel);
            floating.show(ctx, |ui| shared(ui, &mut second));
            second.panel = panel;
            if !second.open {
                return;
            }
        }
        let id = egui::ViewportId::from_hash_of("second");
        let builder = egui::ViewportBuilder::default()
            .with_title("A second window")
            .with_inner_size([360.0, 160.0]);
        let second = self.second.clone();
        ctx.show_viewport_deferred(id, builder, move |ui, _| {
            let mut second = second.lock().unwrap();
            egui::CentralPanel::default().show(ui, |ui| contents(ui, &mut second));
            if ui.input(|input| input.viewport().close_requested()) {
                second.open = false;
            }
            // The first window shows what this one changes.
            if ui.input(|input| !input.events.is_empty()) || !second.open {
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
            }
        });
        // And this one, what the first does.
        if ctx.input(|input| !input.events.is_empty()) {
            ctx.request_repaint_of(id);
        }
    }

    /// Opens the panel, for the picture of the page.
    pub fn open(&self) {
        self.second.lock().unwrap().panel = true;
    }
}

/// The contents of the page of windows, the same in each.
fn shared(ui: &mut egui::Ui, second: &mut Second) {
    ui.scope(|ui| {
        ui.set_max_width(320.0);
        theme::slider(ui, egui::Slider::new(&mut second.amount, 0.0..=1.0));
    });
    ui.checkbox(&mut second.ticked, "ticked in both");
}

/// What the second window holds, wherever it is.
fn contents(ui: &mut egui::Ui, second: &mut Second) {
    shared(ui, second);
    ui.add_space(12.0);
    let escape = egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::Escape);
    let close = Hint::new("Close").keys(escape).over(ui.button("Close"));
    if close.clicked() || ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        second.open = false;
    }
}
