//! THE TWEAK PANEL — the first Overlay front-end: one row per knob the sketch
//! PICKED with `tune(..)`, and nothing else. It talks to the rest through
//! exactly two seams — the `Overlay` trait (events + paint-over) and the tune
//! registry — so no other module learns what egui is. The panel, its look and
//! its controls are `vybe-egui`'s.
//!
//! Zero cost when the feature is off; never compiled into default builds.

use vybe_core::wgpu;
use vybe_egui::{Panel as Egui, egui, icon, theme, widget};
use winit::window::Window;

use crate::gpu::{Overlay, OverlayFrame};
use crate::tune;

pub(crate) struct Panel(Egui);

impl Panel {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, window: &Window) -> Self {
        Self(Egui::new(device, format, window))
    }
}

impl Overlay for Panel {
    fn event(&mut self, window: &Window, event: &winit::event::WindowEvent) -> bool {
        self.0.event(window, event)
    }

    fn frame(&mut self, f: OverlayFrame<'_>) {
        // A sketch draws every frame, so egui's own wish to wait goes unused.
        let _ = self.0.frame(
            f.window, f.device, f.queue, f.encoder, f.view, f.size_px, tunes_ui,
        );
    }
}

/// One row per picked knob — the whole UI. `root` is egui's transparent
/// full-viewport layer; we only float a small window on top of it.
fn tunes_ui(root: &mut egui::Ui) {
    egui::Window::new("tunes")
        .id(egui::Id::new("tunes"))
        .default_pos([12.0, 12.0])
        .default_width(320.0)
        .resizable([true, false]) // as tall as its knobs
        .show(root.ctx(), |ui| {
            let mut changed = false;
            tune::edit(|entries| {
                // The sliders start on one line, after the longest name.
                let font = egui::TextStyle::Body.resolve(ui.style());
                let names = entries.iter().map(|e| {
                    let name = e.name.clone();
                    let laid = ui.painter().layout_no_wrap(name, font.clone(), theme::TEXT);
                    laid.size().x
                });
                let label = names.fold(0.0, f32::max).ceil();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for e in entries {
                            changed |= knob(ui, label, e);
                        }
                    });
            });
            if changed {
                tune::mark_dirty(); // the shell re-describes the sketch next frame
            }
        });
}

/// The slider of one knob, and the button that takes it back to where the
/// sketch put it. The button keeps its place at rest, so the slider never
/// changes its width under the pointer.
fn knob(ui: &mut egui::Ui, label: f32, e: &mut tune::Entry) -> bool {
    let before = e.value;
    let side = ui.spacing().interact_size.y;
    ui.horizontal(|ui| {
        let start = ui.cursor().left();
        ui.label(&e.name);
        ui.add_space(start + label + 2.0 * ui.spacing().item_spacing.x - ui.cursor().left());
        let room = ui.available_width() - side - ui.spacing().item_spacing.x;
        ui.allocate_ui(egui::vec2(room, side), |ui| {
            let mut slider = egui::Slider::new(&mut e.value, e.min..=e.max);
            if e.cycle.is_some() {
                slider = slider.integer(); // a knob that counts
            }
            theme::slider(ui, slider);
        });
        let away = e.value != e.default;
        let reset = ui.add_enabled(away, widget::IconButton::new(icon::UNDO).says("Reset"));
        let back = format!("Back to {}.", e.default);
        if widget::Hint::new("Reset").more(&back).over(reset).clicked() {
            e.value = e.default;
        }
    });
    e.value != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, pos2};

    fn frame(ctx: &egui::Context, events: Vec<Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, tunes_ui);
    }

    fn click(ctx: &egui::Context, pos: Pos2) {
        frame(ctx, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let button = PointerButton::Primary;
            let modifiers = egui::Modifiers::NONE;
            frame(
                ctx,
                vec![Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                }],
            );
        }
    }

    /// The rail answers a click, and the button at the end of the row undoes
    /// it: both mark the sketch to be described again.
    #[test]
    fn a_click_turns_the_knob_and_reset_takes_it_back() {
        tune::tune("reach", 0.25, 0.0..=1.0);
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        // egui measures in the first frames.
        for _ in 0..3 {
            frame(&ctx, vec![]);
        }
        let window = ctx
            .memory(|m| m.area_rect(egui::Id::new("tunes")))
            .expect("the window of the knobs");
        let row = window.bottom() - 20.0;
        click(&ctx, pos2(window.center().x, row));
        let turned = tune::get("reach").unwrap();
        assert!(turned > 0.25 && turned < 1.0, "{turned}");
        assert!(tune::take_dirty());
        click(&ctx, pos2(window.right() - 22.0, row));
        assert_eq!(tune::get("reach"), Some(0.25));
        assert!(tune::take_dirty());
    }
}
