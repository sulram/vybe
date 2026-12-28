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
    links: Vec<String>,
    passes: bool,
}

/// What was done to the notes in a frame, each by its place among them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// The ones that passed or were clicked away, for the program to drop: it
    /// holds the notes, and egui holds their clocks.
    pub gone: Vec<usize>,
    /// A link that was clicked: its note, and which of its links.
    pub followed: Option<(usize, usize)>,
}

impl Toast {
    /// A note that stays for as long as the program shows it.
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            tone,
            text: text.into(),
            hint: String::new(),
            links: Vec::new(),
            passes: false,
        }
    }

    /// The next step, in smaller letters under the text.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Something to do about it, underlined at the end of the note: "Open". The
    /// program does it when [`Answer::followed`] says so.
    pub fn link(mut self, words: impl Into<String>) -> Self {
        self.links.push(words.into());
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
/// at the text.
pub fn show(ctx: &Context, corner: Pos2, width: f32, toasts: &[Toast]) -> Answer {
    let id = Id::new("vybe-egui toasts");
    let now = ctx.input(|input| input.time);
    let before: Vec<(Id, f64)> = ctx
        .data_mut(|data| data.remove_temp(id))
        .unwrap_or_default();
    if toasts.is_empty() {
        return Answer::default();
    }
    let mut clocks: Vec<(Id, f64)> = Vec::new();
    let mut answer = Answer::default();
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
                let (note, away, link) = ui.push_id((key, i), |ui| note(ui, toast, width)).inner;
                if let Some(link) = link {
                    answer.followed = Some((i, link));
                }
                let held = toast.passes && note.contains_pointer();
                clocks.push((key, if held { now } else { since }));
                if toast.passes {
                    let left = STAYS - (now - since);
                    if away || left <= 0.0 && !held {
                        answer.gone.push(i);
                    } else {
                        ctx.request_repaint_after_secs(left.max(0.05) as f32);
                    }
                }
                ui.add_space(6.0);
            }
        });
    ctx.data_mut(|data| data.insert_temp(id, clocks));
    answer
}

/// One note: its response, whether it was clicked away, and the link that was
/// clicked.
fn note(ui: &mut egui::Ui, toast: &Toast, width: f32) -> (egui::Response, bool, Option<usize>) {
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
    let (cross, link) = shown.inner;
    let gone = cross || shown.response.clicked();
    (shown.response, gone, link)
}

/// The width of a button at the end of a note.
const BUTTON: f32 = 20.0;

/// What a note holds, in a line: whether its cross was clicked, and which link.
fn parts(ui: &mut egui::Ui, toast: &Toast) -> (bool, Option<usize>) {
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
    let mut followed = None;
    ui.vertical(|ui| {
        ui.set_width(ui.available_width() - buttons * BUTTON - gap);
        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
        // Text that selects would take the click that sends the note away.
        let text = RichText::new(&toast.text).color(theme::TEXT);
        ui.add(egui::Label::new(text).selectable(false));
        if !toast.hint.is_empty() {
            ui.add(egui::Label::new(&toast.hint).selectable(false));
        }
        if !toast.links.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (i, words) in toast.links.iter().enumerate() {
                    // Underlined at rest too, so it is seen to be one.
                    let link = egui::Label::new(RichText::new(words).underline());
                    let link = ui.add(link.selectable(false).sense(Sense::click()));
                    if link
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        followed = Some(i);
                    }
                }
            });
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
        let cross = button(ui, line, icon::X, "Dismiss").clicked();
        return (cross, followed);
    }
    (false, followed)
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
            gone = show(ui.ctx(), Pos2::new(400.0, 400.0), 300.0, toasts).gone;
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
        let note = Toast::new(Tone::Danger, "refused").hint("do this").passes();
        let (copied, gone, _) = click_on(note, x, y);
        (copied, gone)
    }

    /// [`click`] on any note, with the link that was followed.
    fn click_on(note: Toast, x: f32, y: f32) -> (Vec<String>, Vec<usize>, Option<usize>) {
        let ctx = Context::default();
        theme::apply(&ctx);
        let toasts = [note];
        let corner = Pos2::new(400.0, 400.0);
        let (mut copied, mut gone, mut link) = (Vec::new(), Vec::new(), None);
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
                let answer = show(ui.ctx(), corner, 300.0, &toasts);
                gone.extend(answer.gone);
                link = link.or(answer.followed.map(|(_, link)| link));
            });
            for command in output.platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = command {
                    copied.push(text);
                }
            }
        }
        (copied, gone, link)
    }

    #[test]
    fn a_link_is_followed_and_the_note_stays() {
        let note = Toast::new(Tone::Success, "saved")
            .link("Open")
            .link("Show")
            .passes();
        // The start of the second line, past the icon.
        let (copied, gone, link) = click_on(note, 280.0, 24.0);
        assert_eq!((copied.len(), gone.len(), link), (0, 0, Some(0)));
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
