//! Controls of the Tekne DS that egui has no equivalent of.

use egui::scroll_area::ScrollAreaOutput;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Button, Color32, CornerRadius, FontId, KeyboardShortcut, Rect, Response, ScrollArea,
    Sense, Shape, Stroke, StrokeKind, TextEdit, TextStyle, TextWrapMode, Ui, UiBuilder, Widget,
    WidgetInfo, WidgetText, WidgetType, pos2, vec2,
};

use crate::{icon, theme};

/// An icon in a perfect square, as tall as the fields and the lists beside it
/// (`spacing.interact_size.y`). It keeps its size in every state: the edge
/// under the pointer is painted inside the square.
pub struct IconButton<'a> {
    icon: &'a str,
    on: Option<bool>,
    edge: bool,
    side: Option<f32>,
    colour: Option<Color32>,
    bare: Option<icon::Bare>,
    says: &'a str,
}

impl<'a> IconButton<'a> {
    pub fn new(icon: &'a str) -> Self {
        Self {
            icon,
            on: None,
            edge: false,
            side: None,
            colour: None,
            bare: None,
            says: "",
        }
    }

    /// Mutes a sound, and is lit while it is.
    pub fn mute(muted: bool) -> Self {
        match muted {
            true => Self::new(icon::VOLUME_OFF).says("Unmute"),
            false => Self::new(icon::VOLUME).says("Mute"),
        }
        .on(muted)
    }

    /// A tool or a switch: lit while `on`.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// With its edge at rest too, among buttons that have words.
    pub fn edge(mut self) -> Self {
        self.edge = true;
        self
    }

    pub fn side(mut self, side: f32) -> Self {
        self.side = Some(side);
        self
    }

    /// The icon's colour at rest.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = Some(colour);
        self
    }

    /// Straight over a picture, with no ground: lit, it is a square of the ink.
    pub fn bare(mut self, bare: icon::Bare) -> Self {
        self.bare = Some(bare);
        self
    }

    /// What it is called, for who does not see the icon.
    pub fn says(mut self, says: &'a str) -> Self {
        self.says = says;
        self
    }
}

impl Widget for IconButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let side = self.side.unwrap_or(ui.spacing().interact_size.y);
        let (square, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
        let on = self.on.unwrap_or(false);
        let look = ui.style().interact_selectable(&response, on);
        let rest = !response.hovered() && !response.has_focus();
        if self.bare.is_none() && (!rest || on || self.edge) {
            ui.painter().rect(
                square,
                look.corner_radius,
                look.weak_bg_fill,
                look.bg_stroke,
                StrokeKind::Inside,
            );
        }
        let colour = match self.colour {
            Some(colour) if rest && !on => colour,
            _ => look.text_color(),
        };
        // The proportion of the drawing to its square, at every size.
        let size = (side * 0.58).round();
        if let Some(bare) = self.bare {
            // With no ground, the pointer says it is a button.
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if on {
                let ground = square.shrink((side * 0.14).round());
                ui.painter()
                    .rect_filled(ground, look.corner_radius, bare.ink);
                icon::paint(ui, square.center(), self.icon, size, bare.paper);
            } else {
                let font = egui::FontId::proportional(size);
                bare.paint(ui, square.center(), font, self.icon, !rest);
            }
        } else {
            icon::paint(ui, square.center(), self.icon, size, colour);
        }
        response.widget_info(|| match self.on {
            Some(on) => WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), on, self.says),
            None => WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), self.says),
        });
        response
    }
}

/// A word that is chosen or not: a line of a list, one of a few, a word that
/// is on or off. Its edge is there at rest, with no colour, so nothing moves
/// under the pointer. It stands in the place of egui's own selectable
/// buttons, which grow by their edge when the pointer comes.
pub struct Choice {
    on: bool,
    word: WidgetText,
    sense: Sense,
}

impl Choice {
    pub fn new(on: bool, word: impl Into<WidgetText>) -> Self {
        Self {
            on,
            word: word.into(),
            sense: Sense::click(),
        }
    }

    /// For a line that is dragged too.
    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = sense;
        self
    }
}

impl Widget for Choice {
    fn ui(self, ui: &mut Ui) -> Response {
        let mut button = Button::new(self.word).selected(self.on).sense(self.sense);
        // In a line that wraps, a word with no room goes to the next line
        // whole. A scope would keep it in what is left of this one.
        if ui.layout().is_horizontal() && ui.layout().main_wrap() {
            button = button.wrap_mode(TextWrapMode::Extend);
        }
        let edge = ui.visuals().widgets.inactive.bg_stroke.color;
        if !self.on {
            ui.visuals_mut().widgets.inactive.bg_stroke.color = Color32::TRANSPARENT;
        }
        let response = ui.add(button);
        ui.visuals_mut().widgets.inactive.bg_stroke.color = edge;
        response
    }
}

/// A [`Choice`], in one call.
pub fn choice(ui: &mut Ui, on: bool, word: impl Into<WidgetText>) -> Response {
    ui.add(Choice::new(on, word))
}

/// A [`Choice`] that puts `this` in `value` when it is clicked.
pub fn choose<T: PartialEq>(
    ui: &mut Ui,
    value: &mut T,
    this: T,
    word: impl Into<WidgetText>,
) -> Response {
    let mut response = choice(ui, *value == this, word);
    if response.clicked() && *value != this {
        *value = this;
        response.mark_changed();
    }
    response
}

/// One of a few ways, each a word and what the pointer over it reads, in one
/// edge with the chosen one lit. As wide as its words, for a bar. True when
/// another was chosen.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    ways: &[(T, &str, &str)],
) -> bool {
    segments(ui, value, ways, false)
}

/// [`segmented`] as wide as the room it has, shared equally: for a panel.
pub fn segmented_wide<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    ways: &[(T, &str, &str)],
) -> bool {
    segments(ui, value, ways, true)
}

fn segments<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    ways: &[(T, &str, &str)],
    wide: bool,
) -> bool {
    // The edge, and the space between it and the chosen one.
    const RIM: f32 = 3.0;
    if ways.is_empty() {
        return false;
    }
    let height = ui.spacing().interact_size.y;
    let pad = ui.spacing().button_padding.x;
    let font = TextStyle::Body.resolve(ui.style());
    let share = (ui.available_width() - 2.0 * RIM) / ways.len() as f32;
    let words: Vec<_> = ways
        .iter()
        .map(|(_, word, _)| {
            let mut job =
                LayoutJob::simple_singleline(word.to_string(), font.clone(), Color32::PLACEHOLDER);
            if wide {
                job.wrap = TextWrapping::truncate_at_width((share - 4.0).max(0.0));
            }
            ui.painter().layout_job(job)
        })
        .collect();
    let widths: Vec<f32> = words
        .iter()
        .map(|word| match wide {
            true => share,
            false => (word.size().x + 2.0 * pad).ceil(),
        })
        .collect();
    let size = vec2(widths.iter().sum::<f32>() + 2.0 * RIM, height);
    let (id, whole) = ui.allocate_space(size);
    let radius = ui.visuals().widgets.inactive.corner_radius.nw;
    // Clear, as every field at rest.
    ui.painter().rect_stroke(
        whole,
        radius + 2,
        ui.visuals().widgets.inactive.bg_stroke,
        StrokeKind::Inside,
    );
    let mut picked = None;
    let mut left = whole.left() + RIM;
    for (i, ((way, name, hint), word)) in ways.iter().zip(words).enumerate() {
        let cell = Rect::from_min_size(
            pos2(left, whole.top() + RIM),
            vec2(widths[i], height - 2.0 * RIM),
        );
        left += widths[i];
        let on = *value == *way;
        // The full height answers, the edge too.
        let mut response = ui.interact(cell.expand2(vec2(0.0, RIM)), id.with(i), Sense::click());
        if on {
            ui.painter()
                .rect_filled(cell, radius, ui.visuals().selection.bg_fill);
        }
        if response.has_focus() {
            let edge = Stroke::new(1.0, theme::TEXT);
            ui.painter()
                .rect_stroke(cell, radius, edge, StrokeKind::Inside);
        }
        let lit = on || response.hovered() || response.has_focus();
        let colour = if lit { theme::TEXT } else { theme::TEXT_MUTED };
        let at = Align2::CENTER_CENTER.anchor_size(cell.center(), word.size());
        ui.painter().galley(at.min, word, colour);
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), on, *name)
        });
        if !hint.is_empty() {
            response = response.on_hover_text(*hint);
        }
        if response.clicked() && !on {
            picked = Some(*way);
        }
    }
    if let Some(way) = picked {
        *value = way;
    }
    picked.is_some()
}

/// A panel's contents, that scroll when they are taller than it. The bar runs
/// in the margin at the right, where egui's own lies over the contents and
/// covers their edge. The contents keep their width whether it shows or not.
/// The margin of a panel of the theme holds it; without one, the contents
/// give it the room.
pub fn scroll<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    beside(ui, add, |ui, area, add| area.show(ui, add))
}

/// [`scroll`] that goes on after the finger that threw it, for a program that runs on a
/// phone: see [`glide`](crate::glide). With a mouse the two are the same.
pub fn scroll_gliding<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    beside(ui, add, |ui, area, add| {
        crate::glide::glide(ui, [false, true], area, add)
    })
}

type Inside<'a, R> = Box<dyn FnOnce(&mut Ui) -> R + 'a>;

/// The contents in the room, and the bar of their area beside them.
fn beside<'a, R>(
    ui: &mut Ui,
    add: impl FnOnce(&mut Ui) -> R + 'a,
    show: impl FnOnce(&mut Ui, ScrollArea, Inside<'a, R>) -> ScrollAreaOutput<R>,
) -> R {
    const BAR: f32 = 8.0;
    let room = ui.available_rect_before_wrap();
    let margin = (ui.clip_rect().right() - room.right()).clamp(0.0, BAR);
    // At the end, as much room under the last thing as there is beside it, less what the
    // panel has there already.
    let clip = ui.clip_rect();
    let under = (room.left() - clip.left()) - (clip.bottom() - room.bottom());
    let under = under.clamp(0.0, 16.0);
    let mut whole = room;
    whole.max.x += margin;
    // A child of its own, so the panel is not widened by the bar.
    let mut inside = ui.new_child(UiBuilder::new().max_rect(whole));
    let look = &mut inside.spacing_mut().scroll;
    look.bar_width = BAR;
    // It covers nothing, so it stays in sight and says there is more.
    look.dormant_handle_opacity = look.active_handle_opacity;
    let contents: Inside<'a, R> = Box::new(move |ui| {
        ui.set_max_width(room.width() - (BAR - margin));
        let inner = add(ui);
        if under > 0.0 {
            // The gap the layout leaves after the last thing is part of it.
            let gap = ui.cursor().top() - ui.min_rect().bottom();
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.allocate_space(vec2(0.0, (under - gap).max(0.0)));
        }
        inner
    });
    let area = ScrollArea::vertical().auto_shrink(false);
    let shown = show(&mut inside, area, contents);
    ui.advance_cursor_after_rect(Rect::from_min_max(
        room.min,
        pos2(room.right(), shown.inner_rect.bottom()),
    ));
    shown.inner
}

/// A key of the keyboard, by the word on it, as tall as a line of text.
pub fn keycap(ui: &mut Ui, key: &str) -> Response {
    let font = FontId::monospace(11.0);
    let word = ui
        .painter()
        .layout_no_wrap(key.to_owned(), font, theme::TEXT);
    let size = vec2((word.size().x + 10.0).max(18.0), 18.0);
    let (cap, response) = ui.allocate_exact_size(size, Sense::hover());
    let edge = Stroke::new(1.0, theme::BORDER);
    ui.painter().rect_stroke(cap, 4, edge, StrokeKind::Inside);
    let at = Align2::CENTER_CENTER.anchor_size(cap.center(), word.size());
    ui.painter().galley(at.min, word, theme::TEXT);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, ui.is_enabled(), key));
    response
}

/// What the pointer over a control reads: its name, the keys that do the same
/// in caps after it, and under them what it does. The keys have one place in
/// every program, and are written as the system writes them.
pub struct Hint<'a> {
    name: &'a str,
    keys: Option<KeyboardShortcut>,
    more: &'a str,
}

impl<'a> Hint<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            keys: None,
            more: "",
        }
    }

    pub fn keys(mut self, keys: KeyboardShortcut) -> Self {
        self.keys = Some(keys);
        self
    }

    /// What the name does not say, in a sentence or two.
    pub fn more(mut self, more: &'a str) -> Self {
        self.more = more;
        self
    }

    /// Shows it while the pointer is over the control of `response`.
    pub fn over(self, response: Response) -> Response {
        response.on_hover_ui(|ui| self.show(ui))
    }

    /// Draws it in place: `over` puts it beside a control.
    pub fn show(self, ui: &mut Ui) {
        ui.set_max_width(280.0);
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.colored_label(theme::TEXT, self.name);
            if let Some(keys) = self.keys {
                ui.spacing_mut().item_spacing.x = 4.0;
                for key in ui.ctx().format_shortcut(&keys).split('+') {
                    keycap(ui, key);
                }
            }
        });
        if !self.more.is_empty() {
            ui.label(self.more);
        }
    }
}

/// The name of a value, over its control. While the value is not at `rest`, an
/// arrow at the end of the line puts it back; its place is kept, so nothing moves
/// as it comes and goes. True when it was put back.
pub fn named<T: PartialEq>(ui: &mut Ui, name: &str, value: &mut T, rest: T) -> bool {
    let line = ui.text_style_height(&egui::TextStyle::Body);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), line), Sense::hover());
    let mut words = ui.new_child(egui::UiBuilder::new().max_rect(row));
    words.label(name);
    // Taller than the line, and centred on it: the line stays as tall as it is.
    let side = line + 4.0;
    let middle = pos2(row.right() - side / 2.0, row.center().y);
    let square = egui::Rect::from_center_size(middle, vec2(side, side));
    // Its place is made with the arrow or without: egui knows the controls after
    // it by their order, and a slider let go of its drag when the arrow came.
    let mut end = ui.new_child(egui::UiBuilder::new().max_rect(square));
    if *value == rest {
        return false;
    }
    let says = format!("Reset {name}");
    let button = IconButton::new(icon::RESET).side(side).says(&says);
    let back = end.add(button).on_hover_text(&says).clicked();
    if back {
        *value = rest;
    }
    back
}

/// A value by its name, with a slider under it and a way back to `rest`.
pub fn slider<N: egui::emath::Numeric>(
    ui: &mut Ui,
    name: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    decimals: usize,
    rest: N,
) -> Response {
    let back = named(ui, name, value, rest);
    let slider = egui::Slider::new(value, range).max_decimals(decimals);
    let mut response = theme::slider(ui, slider);
    if back {
        response.mark_changed();
    }
    response
}

/// The title of a page or a panel: in capitals, bold and in the colour of what is
/// read first. Write the name as it is said.
pub fn title(ui: &mut Ui, name: &str) -> Response {
    ui.heading(egui::RichText::new(name.to_uppercase()).color(theme::TEXT))
}

/// The top of a panel: a title, a mark or a bar, centred in [`theme::HEAD`]. The
/// heads of panels side by side then stand on one line, whatever each holds. The
/// panel gives it no margin above.
pub fn head<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), theme::HEAD);
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, row, |ui| {
        ui.set_min_height(theme::HEAD);
        add(ui)
    })
    .inner
}

/// Buttons in the accent, for the one thing a bar or a panel is for.
pub fn accent<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        let near = Color32::from_gray(228);
        for (state, fill) in [
            (&mut widgets.inactive, theme::TEXT),
            (&mut widgets.hovered, near),
            (&mut widgets.open, near),
            (&mut widgets.active, theme::TEXT_MUTED),
        ] {
            state.weak_bg_fill = fill;
            state.bg_stroke.color = fill;
            state.fg_stroke.color = theme::SURFACE_SUNKEN;
        }
        add(ui)
    })
    .inner
}

/// A field for text: clear at rest, dark while it is typed in.
pub fn text_field(ui: &mut Ui, field: TextEdit<'_>) -> Response {
    let behind = ui.painter().add(Shape::Noop);
    let response = ui.add(field.background_color(Color32::TRANSPARENT));
    if response.has_focus() {
        let radius = ui.visuals().widgets.inactive.corner_radius;
        let fill = Shape::rect_filled(response.rect, radius, theme::SURFACE_SUNKEN);
        ui.painter().set(behind, fill);
    }
    response
}

/// How a [`Switch`] shows its two states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// A quiet icon while off; a filled pill, icon and word, while on. For a
    /// state that is the exception: hidden, locked, muted.
    #[default]
    IconToPill,
    /// The icon alone in both states, for a row or a bar short of room.
    Icon,
    /// A pill with its word in both states, where both are worth reading.
    Pill,
}

/// A state of two values with an icon and a word for each. It says how the
/// thing is, never what the click does; that goes in the hover text. A click
/// is reported by the response, and the caller changes the value.
pub struct Switch<'a> {
    on: bool,
    when_on: (&'a str, &'a str),
    when_off: (&'a str, &'a str),
    look: Look,
}

impl<'a> Switch<'a> {
    /// `when_on` and `when_off`: the icon and the word of each state.
    pub fn new(on: bool, when_on: (&'a str, &'a str), when_off: (&'a str, &'a str)) -> Self {
        Self {
            on,
            when_on,
            when_off,
            look: Look::default(),
        }
    }

    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (icon, word) = if self.on { self.when_on } else { self.when_off };
        let pill = match self.look {
            Look::IconToPill => self.on,
            Look::Icon => false,
            Look::Pill => true,
        };
        if !pill {
            return ui.add(
                IconButton::new(icon)
                    .on(self.on)
                    .colour(theme::TEXT_MUTED)
                    .says(word),
            );
        }
        let response = ui
            .scope(|ui| {
                let widgets = &mut ui.visuals_mut().widgets;
                for state in [
                    &mut widgets.inactive,
                    &mut widgets.hovered,
                    &mut widgets.active,
                ] {
                    state.corner_radius = CornerRadius::same(u8::MAX);
                }
                if self.on {
                    for (state, fill) in [
                        (&mut widgets.inactive, theme::TEXT),
                        (&mut widgets.hovered, Color32::from_gray(228)),
                        (&mut widgets.active, theme::TEXT_MUTED),
                    ] {
                        state.weak_bg_fill = fill;
                        state.bg_stroke = Stroke::new(1.0, fill);
                        state.fg_stroke = Stroke::new(1.0, theme::SURFACE_SUNKEN);
                    }
                }
                ui.add(Button::new(format!("{icon} {word}")))
            })
            .inner;
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), self.on, word)
        });
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(on: bool, look: Look) -> f32 {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut width = 0.0;
        // The fonts arrive with the first frame.
        for _ in 0..2 {
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                width = ui
                    .add(
                        Switch::new(on, (crate::icon::LOCK, "Locked"), ("\u{e10c}", "Unlocked"))
                            .look(look),
                    )
                    .rect
                    .width();
            });
        }
        width
    }

    #[test]
    fn what_scrolls_ends_with_the_margin_of_its_panel_whatever_is_last() {
        // The last thing may be there or not: the room under it is of what holds them.
        for last in [false, true] {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut under = 0.0;
            for frame in 0..40 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
                    time: Some(f64::from(frame) / 10.0),
                    ..Default::default()
                };
                let _ = ctx.run_ui(input, |ui| {
                    let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 0));
                    egui::Panel::right("panel").frame(frame).show(ui, |ui| {
                        let edge = ui.clip_rect().bottom();
                        scroll(ui, |ui| {
                            let mut bottom = 0.0;
                            for _ in 0..if last { 9 } else { 8 } {
                                let (_, row) = ui.allocate_space(vec2(100.0, 60.0));
                                bottom = row.bottom();
                            }
                            under = edge - bottom;
                            ui.scroll_with_delta(vec2(0.0, -900.0));
                        });
                    });
                });
            }
            assert!((under - 16.0).abs() < 0.6, "{under}");
        }
    }

    #[test]
    fn the_word_shows_when_the_look_asks_for_it() {
        let icon = width(false, Look::Icon);
        assert_eq!(width(false, Look::IconToPill), icon);
        assert!(width(true, Look::Icon) < icon + 4.0);
        assert!(width(true, Look::IconToPill) > icon + 30.0);
        assert_eq!(width(true, Look::IconToPill), width(true, Look::Pill));
        assert!(width(false, Look::Pill) > icon + 30.0);
    }

    #[test]
    fn a_value_goes_back_to_its_rest_and_nothing_moves() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut value = 3.0;
        let mut heights = Vec::new();
        let pos = pos2(191.0, 8.0);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(pos)],
            vec![button(true)],
            vec![button(false)],
            vec![],
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                ui.set_max_width(200.0);
                let top = ui.cursor().top();
                named(ui, "Distance", &mut value, -6.0);
                heights.push(ui.cursor().top() - top);
            });
        }
        assert_eq!(value, -6.0);
        assert_eq!(heights[1], heights[4]);
    }

    /// The arrow comes in the middle of the drag that takes the value away.
    #[test]
    fn a_slider_is_held_as_its_way_back_appears() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut value = 0.0;
        let mut rail = egui::Rect::NOTHING;
        for step in 0..12 {
            let at = |share: f32| pos2(rail.left() + 100.0 * share, rail.center().y);
            let events = match step {
                0 | 1 => vec![],
                2 => vec![egui::Event::PointerMoved(at(0.1))],
                3 => vec![egui::Event::PointerButton {
                    pos: at(0.1),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                }],
                _ => vec![egui::Event::PointerMoved(at(0.1 * (step - 2) as f32))],
            };
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                ui.set_max_width(300.0);
                named(ui, "Distance", &mut value, 0.0);
                rail = theme::slider(ui, egui::Slider::new(&mut value, 0.0..=1.0)).rect;
            });
        }
        assert!(value > 0.4, "it stopped at {value}");
    }

    #[test]
    fn heads_side_by_side_stand_on_one_line() {
        let middle = |add: fn(&mut Ui) -> Response| {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let (mut middle, mut below) = (0.0, 0.0);
            for _ in 0..2 {
                let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let top = ui.cursor().top();
                    middle = head(ui, add).rect.center().y - top;
                    below = ui.min_rect().bottom() - top;
                });
            }
            assert_eq!(below, theme::HEAD);
            middle
        };
        let title = middle(|ui| title(ui, "River"));
        let button = middle(|ui| ui.add(IconButton::new(crate::icon::LOCK).side(28.0)));
        assert!((title - theme::HEAD / 2.0).abs() <= 1.0, "{title}");
        assert!((title - button).abs() <= 1.0, "{title} {button}");
    }

    /// The size of what `add` shows, at rest and then under the pointer.
    fn sizes(mut add: impl FnMut(&mut Ui) -> Response) -> [egui::Vec2; 2] {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut rect = egui::Rect::NOTHING;
        [false, true].map(|over| {
            for _ in 0..3 {
                let mut input = egui::RawInput::default();
                if over {
                    input.events = vec![egui::Event::PointerMoved(rect.center())];
                }
                let _ = ctx.run_ui(input, |ui| {
                    ui.horizontal(|ui| {
                        let shown = add(ui);
                        rect = shown.rect;
                        assert!(!over || shown.hovered() || shown.contains_pointer());
                    });
                });
            }
            rect.size()
        })
    }

    #[test]
    fn nothing_moves_under_the_pointer_and_an_icon_is_a_square() {
        for on in [false, true] {
            let [rest, over] = sizes(|ui| ui.add(IconButton::new(icon::TAPE).on(on)));
            assert_eq!(rest, over);
            assert_eq!(rest.x, rest.y);
            let [rest, over] = sizes(|ui| choice(ui, on, "Realistic"));
            assert_eq!(rest, over);
            let [rest, over] = sizes(|ui| {
                let mut way = on;
                let ways = [(false, "Technical", ""), (true, "Realistic", "")];
                ui.scope(|ui| segmented(ui, &mut way, &ways)).response
            });
            assert_eq!(rest, over);
        }
    }

    #[test]
    fn a_wide_choice_fills_its_panel_and_any_part_of_a_share_picks_it() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut value = 0;
        let mut rect = Rect::NOTHING;
        // The last quarter, away from its number.
        let at = pos2(155.0, 11.0);
        for pressed in [None, None, Some(true), Some(false)] {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(at));
            if let Some(pressed) = pressed {
                input.events.push(egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run_ui(input, |ui| {
                ui.set_max_width(200.0);
                let ways = [(0, "1", ""), (1, "2", ""), (2, "3", ""), (3, "4", "")];
                let shown = ui.scope(|ui| segmented_wide(ui, &mut value, &ways));
                rect = shown.response.rect;
            });
        }
        assert_eq!(rect.width(), 200.0);
        assert_eq!(rect.height(), 22.0);
        assert_eq!(value, 3);
    }

    #[test]
    fn the_scroll_bar_runs_beside_the_contents_and_the_panel_keeps_its_width() {
        for margin in [0, 8, 14] {
            for rows in [1, 60] {
                let ctx = egui::Context::default();
                theme::apply(&ctx);
                let (mut panel, mut inside) = (Rect::NOTHING, Rect::NOTHING);
                for _ in 0..4 {
                    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                        let frame = egui::Frame::new().inner_margin(margin);
                        let side = egui::Panel::right("side").exact_size(200.0).frame(frame);
                        let shown = side.show(ui, |ui| {
                            scroll(ui, |ui| {
                                for _ in 0..rows {
                                    let size = vec2(ui.available_width(), 20.0);
                                    inside = ui.allocate_exact_size(size, Sense::hover()).0;
                                }
                            });
                        });
                        panel = shown.response.rect;
                    });
                }
                assert_eq!(panel.width(), 200.0);
                let edge = f32::from(margin).max(8.0);
                assert_eq!(panel.right() - inside.right(), edge, "{margin} {rows}");
            }
        }
    }

    #[test]
    fn a_list_is_as_tall_as_the_icon_beside_it() {
        let [list, _] = sizes(|ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            egui::ComboBox::from_id_salt("step")
                .selected_text("1 m")
                .show_ui(ui, |_| {})
                .response
        });
        assert_eq!(list.y, 28.0);
    }

    #[test]
    fn a_choice_with_no_room_goes_whole_to_the_next_line() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut words = Vec::new();
        for _ in 0..2 {
            let _ = ctx.run_ui(Default::default(), |ui| {
                ui.set_max_width(200.0);
                ui.horizontal_wrapped(|ui| {
                    words = ["Generative", "Yin Yang", "Drawing"]
                        .map(|word| choice(ui, false, word).rect)
                        .to_vec();
                });
            });
        }
        assert!(words[2].top() > words[1].top(), "{words:?}");
        assert_eq!(words[2].height(), words[0].height());
        assert_eq!(words[2].left(), words[0].left());
    }
}
