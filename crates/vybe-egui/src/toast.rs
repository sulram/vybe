//! Notes over a window: what happened, in the tone it has, stacked up from a
//! corner so no panel moves for them. Each has a button that copies its text.

use egui::{Align2, Area, Color32, Context, Frame, Id, Order, Pos2, RichText, Sense, Stroke, vec2};

use crate::{icon, theme, widget::IconButton};

/// How long a note that passes stays, in seconds.
pub const STAYS: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Work that goes on, with a wheel that turns.
    Busy,
    /// Something to know.
    Info,
    /// Done as asked.
    Success,
    /// It goes on, short of something.
    Warning,
    /// Refused, or failed.
    Danger,
}

impl Tone {
    pub fn colour(self) -> Color32 {
        match self {
            Tone::Busy => theme::TEXT_MUTED,
            Tone::Info => theme::INFO,
            Tone::Success => theme::SUCCESS,
            Tone::Warning => theme::WARNING,
            Tone::Danger => theme::DANGER,
        }
    }
}

pub struct Toast {
    tone: Tone,
    text: String,
    hint: String,
    passes: bool,
}

impl Toast {
    /// A note that stays for as long as the program shows it.
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            tone,
            text: text.into(),
            hint: String::new(),
            passes: false,
        }
    }

    /// The next step, in smaller letters under the text.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// The text and its hint, as the button on the note copies them.
    pub fn said(&self) -> String {
        match self.hint.is_empty() {
            true => self.text.clone(),
            false => format!("{}\n{}", self.text, self.hint),
        }
    }

    /// It goes after [`STAYS`] seconds or on a click; the pointer over it
    /// holds it.
    pub fn passes(mut self) -> Self {
        self.passes = true;
        self
    }
}

/// Draws the notes up from `corner`, their bottom right, each `width` wide
/// at the text. Returns the ones that passed or were clicked away, for the
/// program to drop: it holds the notes, and egui holds their clocks.
pub fn show(ctx: &Context, corner: Pos2, width: f32, toasts: &[Toast]) -> Vec<usize> {
    let id = Id::new("vybe-egui toasts");
    let now = ctx.input(|input| input.time);
    let before: Vec<(Id, f64)> = ctx
        .data_mut(|data| data.remove_temp(id))
        .unwrap_or_default();
    if toasts.is_empty() {
        return Vec::new();
    }
    let mut clocks: Vec<(Id, f64)> = Vec::new();
    let mut gone = Vec::new();
    Area::new(id)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(corner)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            for (i, toast) in toasts.iter().enumerate() {
                let key = Id::new((toast.tone, &toast.text, &toast.hint));
                let since = before
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map_or(now, |(_, since)| *since);
                let (note, away) = ui.push_id((key, i), |ui| note(ui, toast, width)).inner;
                let held = toast.passes && note.contains_pointer();
                clocks.push((key, if held { now } else { since }));
                if toast.passes {
                    let left = STAYS - (now - since);
                    if away || left <= 0.0 && !held {
                        gone.push(i);
                    } else {
                        ctx.request_repaint_after_secs(left.max(0.05) as f32);
                    }
                }
                ui.add_space(6.0);
            }
        });
    ctx.data_mut(|data| data.insert_temp(id, clocks));
    gone
}

/// One note: its response, and whether it was clicked away.
fn note(ui: &mut egui::Ui, toast: &Toast, width: f32) -> (egui::Response, bool) {
    // The note senses its click under its buttons, so theirs stay theirs.
    let under = egui::UiBuilder::new().sense(Sense::click());
    let shown = ui.scope_builder(under, |ui| {
        Frame::popup(ui.style())
            .stroke(Stroke::new(1.0, toast.tone.colour()))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal_top(|ui| parts(ui, toast)).inner
            })
            .inner
    });
    let gone = shown.inner || shown.response.clicked();
    (shown.response, gone)
}

/// The width of a button at the end of a note.
const BUTTON: f32 = 20.0;

/// What a note holds, in a line; true when its cross was clicked.
fn parts(ui: &mut egui::Ui, toast: &Toast) -> bool {
    let colour = toast.tone.colour();
    let icon = match toast.tone {
        Tone::Busy => None,
        Tone::Info => Some(icon::INFO),
        Tone::Success => Some(icon::CIRCLE_CHECK),
        Tone::Warning => Some(icon::WARNING),
        Tone::Danger => Some(icon::ERROR),
    };
    // The icon and the buttons stand in cells as tall as a line of text, so
    // they are level with the first one whatever comes under it.
    let line = ui.text_style_height(&egui::TextStyle::Body);
    let (cell, _) = ui.allocate_exact_size(vec2(15.0, line), Sense::hover());
    match icon {
        Some(icon) => icon::paint(ui, cell.center(), icon, 15.0, colour),
        None => {
            let place = egui::Rect::from_center_size(cell.center(), vec2(15.0, 15.0));
            egui::Spinner::new().color(colour).paint_at(ui, place);
        }
    }
    let gap = ui.spacing().item_spacing.x;
    let buttons = if toast.passes { 2.0 } else { 1.0 };
    ui.vertical(|ui| {
        ui.set_width(ui.available_width() - buttons * BUTTON - gap);
        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
        // Text that selects would take the click that sends the note away.
        let text = RichText::new(&toast.text).color(theme::TEXT);
        ui.add(egui::Label::new(text).selectable(false));
        if !toast.hint.is_empty() {
            ui.add(egui::Label::new(&toast.hint).selectable(false));
        }
    });
    ui.spacing_mut().item_spacing.x = 0.0;
    // A tick in the place of the copy says it is done.
    let id = ui.id().with("copied");
    let now = ui.input(|input| input.time);
    let copied = ui
        .data(|data| data.get_temp::<f64>(id))
        .is_some_and(|at| now - at < 1.5);
    let (tick, says) = match copied {
        true => (icon::CHECK, "Copied"),
        false => (icon::COPY, "Copy the text"),
    };
    if button(ui, line, tick, says).clicked() {
        ui.ctx().copy_text(toast.said());
        ui.data_mut(|data| data.insert_temp(id, now));
        ui.ctx().request_repaint_after_secs(1.6);
    }
    if toast.passes {
        // A click anywhere on the note does the same: this says it can.
        return button(ui, line, icon::X, "Dismiss").clicked();
    }
    false
}

/// A square button in a cell `line` tall, its edge over and under the line.
fn button(ui: &mut egui::Ui, line: f32, icon: &str, says: &str) -> egui::Response {
    let (cell, _) = ui.allocate_exact_size(vec2(BUTTON, line), Sense::hover());
    let square = egui::Rect::from_center_size(cell.center(), vec2(BUTTON, BUTTON));
    ui.put(square, IconButton::new(icon).side(BUTTON).says(says))
        .on_hover_text(says)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ctx: &Context, time: f64, toasts: &[Toast]) -> Vec<usize> {
        let mut gone = Vec::new();
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            gone = show(ui.ctx(), Pos2::new(400.0, 400.0), 300.0, toasts);
        });
        gone
    }

    #[test]
    fn each_note_passes_on_its_own_clock_and_one_that_stays_stays() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let first = || Toast::new(Tone::Danger, "refused").passes();
        let stays = || Toast::new(Tone::Warning, "no signal");
        let second = || Toast::new(Tone::Success, "saved").passes();
        assert!(at(&ctx, 0.0, &[first(), stays()]).is_empty());
        assert!(at(&ctx, 3.0, &[first(), stays(), second()]).is_empty());
        assert_eq!(at(&ctx, 5.1, &[first(), stays(), second()]), [0]);
        assert!(at(&ctx, 5.2, &[stays(), second()]).is_empty());
        assert_eq!(at(&ctx, 8.2, &[stays(), second()]), [1]);
        // Said again after it went, it has its whole time again.
        assert!(at(&ctx, 9.0, &[stays()]).is_empty());
        assert!(at(&ctx, 9.1, &[second()]).is_empty());
    }

    /// A click at `x` from the note's right edge and `y` over the corner:
    /// what was copied, and whether the note went.
    fn click(x: f32, y: f32) -> (Vec<String>, Vec<usize>) {
        let ctx = Context::default();
        theme::apply(&ctx);
        let toasts = [Toast::new(Tone::Danger, "refused").hint("do this").passes()];
        let corner = Pos2::new(400.0, 400.0);
        let (mut copied, mut gone) = (Vec::new(), Vec::new());
        let pos = corner - vec2(x, y);
        for step in 0..6 {
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let events = match step {
                2 => vec![egui::Event::PointerMoved(pos)],
                3 => vec![button(true)],
                4 => vec![button(false)],
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                time: Some(f64::from(step) * 0.1),
                events,
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                gone.extend(show(ui.ctx(), corner, 300.0, &toasts));
            });
            for command in output.platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = command {
                    copied.push(text);
                }
            }
        }
        (copied, gone)
    }

    #[test]
    fn a_note_copies_its_text_and_stays_and_goes_by_its_cross_or_its_body() {
        // The middle of the first line, over the hint and the margins.
        let line = 46.0;
        let (copied, gone) = click(41.0, line);
        assert_eq!(copied, ["refused\ndo this"]);
        assert!(gone.is_empty());
        for x in [21.0, 200.0] {
            let (copied, gone) = click(x, line);
            assert!(copied.is_empty() && gone.contains(&0), "at {x}");
        }
    }
}
