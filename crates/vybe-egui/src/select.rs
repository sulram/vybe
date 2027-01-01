//! A list that opens to choose one of its lines, each with the colours it
//! stands for: one dot for a colour, two for a ground and what is drawn on it.
//!
//! ```
//! # use vybe_egui::{egui, select::select};
//! # fn panel(ui: &mut egui::Ui, look: &mut usize) {
//! use egui::Color32;
//! let looks: [(usize, &str, &[Color32]); 2] = [
//!     (0, "Night", &[Color32::BLACK, Color32::WHITE]),
//!     (1, "Paper", &[Color32::WHITE, Color32::BLACK]),
//! ];
//! if select(ui, "look", look, &looks) {
//!     // Another one was chosen.
//! }
//! # }
//! ```

use egui::{
    Align2, Color32, FontSelection, Painter, Popup, Pos2, Rect, Response, ScrollArea, Sense, Shape,
    Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, WidgetText, WidgetType, pos2, vec2,
};

use crate::{icon, theme};

/// The light and the dark under a colour that lets them through.
pub(crate) const UNDER: [Color32; 2] = [Color32::from_gray(200), Color32::from_gray(120)];
/// Between two dots of one line: the second stands on the first.
const STEP: f32 = 9.0;
/// A dot, in points across.
const DOT: f32 = 12.0;
/// From the edge to the dots, and from the dots to the word.
const PAD: f32 = 8.0;

/// One of several, each a word and its colours, none if it has none. It is as
/// wide as its room and closed to one line; a long list scrolls. True when
/// another was chosen.
///
/// `salt` tells it from the other lists of the panel.
pub fn select<T: PartialEq + Copy>(
    ui: &mut Ui,
    salt: impl egui::AsId,
    value: &mut T,
    ways: &[(T, &str, &[Color32])],
) -> bool {
    // The words of the list start on one line, after the most dots.
    let dots = ways.iter().map(|(.., colours)| colours.len()).max();
    let dots = dots.unwrap_or(0);
    let chosen = ways.iter().find(|(this, ..)| this == value);
    let (_, word, colours) = chosen.copied().unwrap_or((*value, "", &[]));
    let (rect, popup) = field(ui, salt, word, word, colours);

    let mut changed = false;
    popup.width(rect.width()).show(|ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        let tall = ui.spacing().combo_height;
        ScrollArea::vertical().max_height(tall).show(ui, |ui| {
            for (this, word, colours) in ways {
                if row(ui, this == value, word, (colours, dots)).clicked() {
                    changed |= this != value;
                    *value = *this;
                    // A key chooses too, and only a click of the pointer closes
                    // a list by itself.
                    ui.close_kind(egui::UiKind::Menu);
                }
            }
        });
    });
    changed
}

/// The closed field, with its colours and its `word`, and what it opens.
/// `says` is its value to a screen reader.
pub(crate) fn field(
    ui: &mut Ui,
    salt: impl egui::AsId,
    says: &str,
    word: &str,
    colours: &[Color32],
) -> (Rect, Popup<'static>) {
    let id = ui.make_persistent_id(salt);
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let (_, rect) = ui.allocate_space(size);
    let response = ui.interact(rect, id, Sense::click());
    let popup = Popup::menu(&response).id(id.with("list"));
    let look = match popup.is_open() {
        true => ui.visuals().widgets.open,
        false => *ui.style().interact(&response),
    };
    ui.painter().rect(
        rect,
        look.corner_radius,
        look.weak_bg_fill,
        look.bg_stroke,
        StrokeKind::Inside,
    );
    let ink = look.text_color();
    line(
        ui,
        rect,
        word,
        (colours, colours.len()),
        ink,
        icon::CHEVRON_DOWN,
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), says));
    (rect, popup)
}

/// A line of the open list.
fn row(ui: &mut Ui, on: bool, word: &str, colours: (&[Color32], usize)) -> Response {
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let look = ui.style().interact(&response);
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, look.corner_radius, look.weak_bg_fill);
    }
    let sign = if on { icon::CHECK } else { "" };
    line(ui, rect, word, colours, look.text_color(), sign);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), on, word)
    });
    response
}

/// The colours in the room of so many, the word, and a sign at the end.
fn line(
    ui: &Ui,
    rect: Rect,
    word: &str,
    (colours, room): (&[Color32], usize),
    ink: Color32,
    sign: &str,
) {
    let sign_at = pos2(rect.right() - PAD - 6.0, rect.center().y);
    if !sign.is_empty() {
        icon::paint(ui, sign_at, sign, 13.0, ink);
    }
    let mut left = rect.left() + PAD;
    dots(ui.painter(), pos2(left, rect.center().y), colours);
    if room > 0 {
        left += DOT + STEP * (room - 1) as f32 + PAD;
    }
    let room = sign_at.x - 6.0 - PAD - left;
    let wrap = Some(egui::TextWrapMode::Truncate);
    let font = FontSelection::from(TextStyle::Button);
    let word = WidgetText::from(word).into_galley(ui, wrap, room.max(0.0), font);
    let at = Align2::LEFT_CENTER.anchor_size(pos2(left, rect.center().y), word.size());
    ui.painter().galley(at.min, word, ink);
}

/// The dots of a line from its `left` middle. Each has an edge, for a colour
/// that is the one of the surface under it or of the dot before.
fn dots(painter: &Painter, left: Pos2, colours: &[Color32]) {
    for (i, colour) in colours.iter().enumerate() {
        let at = left + vec2(DOT / 2.0 + STEP * i as f32, 0.0);
        if !colour.is_opaque() {
            under(painter, at, DOT / 2.0 - 0.5);
        }
        painter.circle(
            at,
            DOT / 2.0 - 0.5,
            *colour,
            Stroke::new(1.0, theme::BORDER),
        );
    }
}

/// A disc of four quarters, light and dark in turn.
fn under(painter: &Painter, at: Pos2, radius: f32) {
    painter.circle_filled(at, radius, UNDER[0]);
    for start in [0.0, std::f32::consts::PI] {
        let arc = (0..=6).map(|i| start + std::f32::consts::FRAC_PI_2 * i as f32 / 6.0);
        let arc = arc.map(|angle| at + radius * Vec2::angled(angle));
        let quarter = std::iter::once(at).chain(arc).collect();
        painter.add(Shape::convex_polygon(quarter, UNDER[1], Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAYS: [(u8, &str, &[Color32]); 3] = [
        (0, "Night", &[Color32::BLACK, Color32::WHITE]),
        (1, "Red", &[Color32::RED]),
        (2, "Plain", &[]),
    ];

    /// Clicks at each place in turn, a pass between: the value after them, and
    /// the height of the panel in each pass.
    fn click(places: &[Pos2]) -> (u8, bool, Vec<f32>) {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let (mut value, mut changed, mut heights) = (0, false, Vec::new());
        let mut pass = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                ui.set_max_width(200.0);
                let shown = ui.scope(|ui| changed |= select(ui, "it", &mut value, &WAYS));
                heights.push(shown.response.rect.height());
            });
        };
        pass(vec![]);
        for at in places {
            pass(vec![egui::Event::PointerMoved(*at)]);
            for pressed in [true, false] {
                pass(vec![egui::Event::PointerButton {
                    pos: *at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
            }
            // The list takes a pass to know its size.
            pass(vec![]);
            pass(vec![]);
        }
        (value, changed, heights)
    }

    #[test]
    fn a_line_of_the_open_list_is_chosen_and_nothing_moves() {
        let closed = pos2(100.0, 11.0);
        let (value, changed, heights) = click(&[closed]);
        assert_eq!((value, changed), (0, false));
        assert!(heights.iter().all(|height| *height == 22.0), "{heights:?}");
        // The second line, a line and a gap under the first.
        let (value, changed, heights) = click(&[closed, pos2(100.0, 65.0)]);
        assert_eq!((value, changed), (1, true));
        assert!(heights.iter().all(|height| *height == 22.0), "{heights:?}");
    }
}
