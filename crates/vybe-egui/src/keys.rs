//! What the keys and the mouse do, in one sheet: a line for each thing to do,
//! with the keys drawn as caps, and what else there is to know read at the
//! foot. A program with more keys than its hints can carry opens it from a
//! button, a menu or `?`.
//!
//! ```no_run
//! use vybe_egui::{egui, keys};
//!
//! const VIEW: keys::Group = (
//!     "View",
//!     &[
//!         ("Orbit", "drag", "Around the middle of the picture."),
//!         ("Slide", "right drag / [Shift] drag", "Over a handle too."),
//!         ("Undo", "[Cmd][Z]", "The last change."),
//!     ],
//! );
//!
//! fn ui(ui: &mut egui::Ui, open: &mut bool) {
//!     if ui.button("Controls").clicked() {
//!         *open = true;
//!     }
//!     keys::help(ui.ctx(), "Controls", &[&[VIEW]], open);
//! }
//! ```

use egui::{
    Align, Align2, Context, FontId, Frame, Layout, Margin, RichText, Sense, Ui, UiBuilder, vec2,
};

use crate::floating::{dialog, rule};
use crate::theme;
use crate::widget::{keycap, scroll};

/// A thing to do: its name, how, and what else there is to know.
///
/// The name is what a person wants, "Orbit" and not "Left button". In the
/// middle one, `[X]` is a key and the rest is what the hand does; `[Cmd]` and
/// `[Alt]` are written as the keyboards of the system write them. The last is
/// read in the two lines at the foot, so it stays short.
pub type Line<'a> = (&'a str, &'a str, &'a str);

/// Lines with a name over them, by what a person is doing: Camera, File.
pub type Group<'a> = (&'a str, &'a [Line<'a>]);

const ROW: f32 = 24.0;
const HEAD: f32 = 26.0;
const BETWEEN: f32 = 12.0;

/// The sheet in a window of the program's own, in the middle of it. It
/// has a column for each list of groups where there is room, and one that
/// scrolls where there is not. The line under the pointer has more to read at
/// the foot, which keeps its height.
pub fn help(ctx: &Context, title: &str, columns: &[&[Group<'_>]], open: &mut bool) {
    const COLUMN: f32 = 362.0;
    const GAP: f32 = 36.0;
    const SIDES: f32 = 2.0 * theme::SIDE as f32;
    let room = ctx.content_rect().size();
    let count = columns.len().max(1) as f32;
    let whole = COLUMN * count + GAP * (count - 1.0) + SIDES;
    let beside = columns.len() > 1 && room.x >= whole + 40.0;
    let width = if beside {
        whole
    } else {
        (room.x - 32.0).min(COLUMN + SIDES)
    };
    let tall = |groups: &&[Group<'_>]| -> f32 {
        let group = |(_, lines): &Group<'_>| HEAD + ROW * lines.len() as f32 + BETWEEN;
        groups.iter().map(group).sum()
    };
    let height = if beside {
        columns.iter().map(tall).fold(0.0, f32::max)
    } else {
        columns.iter().map(tall).sum()
    };
    dialog(ctx, title, width, open, |ui| {
        let mut read = None;
        let inside = Margin {
            left: theme::SIDE,
            right: theme::SIDE,
            top: 14,
            bottom: 0,
        };
        Frame::new().inner_margin(inside).show(ui, |ui| {
            // What the head, the foot and the edge of the program leave.
            ui.set_height(height.min((room.y - 150.0).max(120.0)));
            scroll(ui, |ui| {
                if beside {
                    ui.spacing_mut().item_spacing.x = GAP;
                    ui.columns(columns.len(), |sides| {
                        for (ui, groups) in sides.iter_mut().zip(columns) {
                            read = sheet(ui, groups).or(read);
                        }
                    });
                } else {
                    for groups in columns {
                        read = sheet(ui, groups).or(read);
                    }
                }
            });
        });
        rule(ui);
        Frame::new()
            .inner_margin(Margin::symmetric(theme::SIDE, 9))
            .show(ui, |ui| {
                // Room for the longest, so the window holds still.
                ui.set_height(if beside { 34.0 } else { 68.0 });
                ui.set_width(ui.available_width());
                match read {
                    Some(more) => ui.label(more),
                    None => ui.weak("Point at a line to read more."),
                };
            });
    });
}

/// The groups alone, in the room `ui` has. It gives what the line under the
/// pointer has more to say.
pub fn sheet<'a>(ui: &mut Ui, groups: &[Group<'a>]) -> Option<&'a str> {
    let mut read = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
        for (name, lines) in groups {
            group_head(ui, name);
            for (name, how, more) in *lines {
                if line(ui, name, how) && !more.is_empty() {
                    read = Some(*more);
                }
            }
            ui.add_space(BETWEEN);
        }
    });
    read
}

fn group_head(ui: &mut Ui, name: &str) {
    let size = vec2(ui.available_width(), HEAD);
    let (head, _) = ui.allocate_exact_size(size, Sense::hover());
    let font = FontId::monospace(12.0);
    let painter = ui.painter();
    painter.text(head.min, Align2::LEFT_TOP, name, font, theme::TEXT_SUBTLE);
    let edge = egui::Stroke::new(1.0, theme::BORDER_SUBTLE);
    painter.hline(head.x_range(), head.bottom() - 6.0, edge);
}

/// One line, lit while the pointer is over it: whether it is.
fn line(ui: &mut Ui, name: &str, how: &str) -> bool {
    let size = vec2(ui.available_width(), ROW);
    let (line, response) = ui.allocate_exact_size(size, Sense::hover());
    let over = response.contains_pointer();
    if over {
        let lit = line.expand2(vec2(6.0, 0.0));
        ui.painter().rect_filled(lit, 4, theme::SURFACE_ACTIVE);
    }
    let across = Layout::left_to_right(Align::Center);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(line).layout(across));
    ui.colored_label(theme::TEXT, name);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let mac = ui.ctx().os().is_mac();
        for (key, word) in words(how).into_iter().rev() {
            if key {
                keycap(ui, on_the_key(word, mac));
            } else {
                ui.label(RichText::new(word).size(12.0));
            }
        }
    });
    over
}

/// The parts of how a thing is done, in order: whether each is a key, and its
/// word.
fn words(how: &str) -> Vec<(bool, &str)> {
    // A key opens and closes a bracket, so every other piece is one.
    how.split(['[', ']'])
        .enumerate()
        .map(|(i, word)| (i % 2 == 1, word.trim()))
        .filter(|(_, word)| !word.is_empty())
        .collect()
}

/// A key as the system's keyboards write it.
fn on_the_key(key: &str, mac: bool) -> &str {
    match (key, mac) {
        ("Cmd", false) => "Ctrl",
        ("Alt", true) => "Option",
        _ => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_told_from_words_and_named_by_the_system() {
        let how = words("right drag / [Shift] drag");
        assert_eq!(
            how,
            [(false, "right drag /"), (true, "Shift"), (false, "drag")]
        );
        assert_eq!(words("[Cmd][D]"), [(true, "Cmd"), (true, "D")]);
        assert_eq!(on_the_key("Cmd", false), "Ctrl");
        assert_eq!(on_the_key("Cmd", true), "Cmd");
    }
}
