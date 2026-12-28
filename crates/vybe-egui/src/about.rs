//! What a program is, who makes it and what it is made with, in a window that is
//! opened from its menu or from an icon of its panel.

use egui::text::{LayoutJob, TextFormat};
use egui::{Context, Frame, Label, RichText, Stroke, TextStyle, Ui};

use crate::floating::{dialog, rule};
use crate::{theme, widget};

/// The contents of the window.
///
/// ```
/// # use vybe_egui::{egui, about::About};
/// # fn show(ctx: &egui::Context, open: &mut bool) {
/// let about = About {
///     name: "Tide",
///     version: env!("CARGO_PKG_VERSION"),
///     text: &["The sea of tomorrow, by the hour, from [the buoys](https://example.com)."],
///     credits: &["Built on the open-source egui and wgpu, MIT licence."],
/// };
/// about.show(ctx, open, |ui| { ui.label("≈"); }, |_| {});
/// # }
/// ```
pub struct About<'a> {
    pub name: &'a str,
    pub version: &'a str,
    /// A paragraph each. `[words](https://address)` in one is a link, opened in
    /// the browser.
    pub text: &'a [&'a str],
    /// A line each, under a rule, smaller and quieter.
    pub credits: &'a [&'a str],
}

impl About<'_> {
    /// Shows it while `open` is true, which its button and Esc make false. `mark`
    /// draws the mark of the program beside its name, and `end` what comes after
    /// the credits, such as a button for the licences.
    pub fn show(
        self,
        ctx: &Context,
        open: &mut bool,
        mark: impl FnOnce(&mut Ui),
        end: impl FnOnce(&mut Ui),
    ) {
        dialog(ctx, "About", 420.0, open, |ui| {
            Frame::new().inner_margin(theme::SIDE).show(ui, |ui| {
                ui.horizontal(|ui| {
                    mark(ui);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        widget::title(ui, self.name);
                        ui.weak(format!("version {}", self.version));
                    });
                });
                ui.add_space(14.0);
                for paragraph in self.text {
                    say(ui, paragraph);
                    ui.add_space(12.0);
                }
                rule(ui);
                ui.add_space(12.0);
                for credit in self.credits {
                    ui.add(Label::new(RichText::new(*credit).weak().small()).wrap());
                    ui.add_space(4.0);
                }
                end(ui);
            });
        });
    }
}

/// A paragraph. A link has the colour of its words, over a quiet line that lights up
/// under the pointer: several in a paragraph leave it one text.
fn say(ui: &mut Ui, paragraph: &str) {
    ui.scope(|ui| {
        // The parts are one text: no gap between them, and lines as tall as its
        // own. The first line is measured as the row begins, so this comes before.
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().interact_size.y = 0.0;
        ui.visuals_mut().hyperlink_color = theme::TEXT;
        let link = TextFormat {
            font_id: TextStyle::Body.resolve(ui.style()),
            color: theme::TEXT_MUTED,
            underline: Stroke::new(1.0, theme::BORDER.gamma_multiply(0.7)),
            ..Default::default()
        };
        ui.horizontal_wrapped(|ui| {
            for (words, address) in parts(paragraph) {
                match address {
                    None => ui.label(words),
                    Some(address) => {
                        let words = LayoutJob::single_section(words.into(), link.clone());
                        ui.hyperlink_to(words, address).on_hover_text(address)
                    }
                };
            }
        });
    });
}

/// What a paragraph is made of: words, and the address of those that are a link.
fn parts(paragraph: &str) -> Vec<(&str, Option<&str>)> {
    let mut parts = Vec::new();
    let mut rest = paragraph;
    while let Some((before, words, address, after)) = link(rest) {
        parts.push((before, None));
        parts.push((words, Some(address)));
        rest = after;
    }
    parts.push((rest, None));
    parts.retain(|(words, _)| !words.is_empty());
    parts
}

/// The first link: what comes before it, its words, its address and what is after.
fn link(text: &str) -> Option<(&str, &str, &str, &str)> {
    let (head, tail) = text.split_once("](")?;
    let (before, words) = head.rsplit_once('[')?;
    let (address, after) = tail.split_once(')')?;
    Some((before, words, address, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_stands_among_the_words() {
        let read = parts("By [Ana](https://a.example), with [tide](https://t.example).");
        let want = [
            ("By ", None),
            ("Ana", Some("https://a.example")),
            (", with ", None),
            ("tide", Some("https://t.example")),
            (".", None),
        ];
        assert_eq!(read, want);
        let plain = "An aside [sic] (and no link).";
        assert_eq!(parts(plain), [(plain, None)]);
    }
}
