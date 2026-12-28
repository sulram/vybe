//! Sections that open and close, for a panel of settings: the whole head is
//! the button, and the body opens under it in a short slide.
//!
//! [`Sections`] is the group. Its [`Look`] is a line or a card, and a section
//! may carry a summary, which says what is set in it without opening it. A
//! click opens or closes one; with Option (Alt elsewhere), all of them.

use egui::collapsing_header::CollapsingState;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id, Margin, Painter,
    Rect, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

use crate::{
    cycle::{self, Cycle},
    theme,
    widget::IconButton,
};

/// How the sections of a group stand apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// A thin line under each. The summary stands at the right of the title
    /// while the section is closed, and gives way as it opens.
    #[default]
    Line,
    /// For a group in the body of a card: a thin line over each, and none under the
    /// last, where the card ends.
    Inside,
    /// Each on a raised card, with its summary always under the title. It
    /// takes more height, and sets the sections further apart.
    Card,
}

/// The head of one section.
pub struct Section<'a> {
    title: &'a str,
    summary: String,
    clock: Option<Cycle<'a>>,
    trace: Vec<f32>,
    button: Option<(IconButton<'a>, &'a mut bool)>,
    open: bool,
}

impl<'a> Section<'a> {
    /// The title names the section in its group, so it stands there once.
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            summary: String::new(),
            clock: None,
            trace: Vec::new(),
            button: None,
            open: false,
        }
    }

    /// What is set inside, in a few words: "Diagonal · 16 strips".
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = summary.into();
        self
    }

    /// A clock inside, on the head too: a small dial by the chevron, and what
    /// it reads as the summary. In a group with no cards both go as the
    /// section opens.
    pub fn clock(mut self, cycle: Cycle<'a>) -> Self {
        self.summary = format!("{} {}", cycle.name(), cycle.reads());
        self.clock = Some(cycle);
        self
    }

    /// A line that moves inside, small on the head while the section is closed: its
    /// heights from -1 to 1, as [`scope::trace`](crate::scope::trace) gives them.
    pub fn trace(mut self, trace: Vec<f32>) -> Self {
        self.trace = trace;
        self
    }

    /// A button on the head, by the chevron, for what is wanted with the section closed
    /// too: a mute. `clicked` says whether it was, and the section stays as it is.
    pub fn button(mut self, button: IconButton<'a>, clicked: &'a mut bool) -> Self {
        self.button = Some((button, clicked));
        self
    }

    /// Open the first time it is shown; from then on the person's choice
    /// holds.
    pub fn open(mut self) -> Self {
        self.open = true;
        self
    }
}

/// A group of sections, one under the other.
pub struct Sections {
    salt: Id,
    look: Look,
    one: bool,
}

/// What a click asks of the whole group. It is carried out in the next pass,
/// since the sections above the click are already drawn.
#[derive(Clone, Copy, Default)]
enum Ask {
    #[default]
    Nothing,
    All(bool),
    Only(Id),
}

impl Sections {
    pub fn new(salt: impl egui::AsId) -> Self {
        Self {
            salt: Id::new(salt),
            look: Look::default(),
            one: false,
        }
    }

    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// Opening one closes the others. For steps read one at a time; settings
    /// that are compared stay independent.
    pub fn one(mut self, one: bool) -> Self {
        self.one = one;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut List<'_>) -> R) -> R {
        let id = ui.make_persistent_id(self.salt);
        let ask = ui
            .data_mut(|data| data.remove_temp::<Ask>(id))
            .unwrap_or_default();
        ui.scope(|ui| {
            let inside = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.y = match self.look {
                Look::Line | Look::Inside => 0.0,
                Look::Card => 8.0,
            };
            add(&mut List {
                ui,
                id,
                ask,
                inside,
                group: self,
            })
        })
        .inner
    }
}

/// Where the sections of a group are added.
pub struct List<'u> {
    ui: &'u mut Ui,
    id: Id,
    ask: Ask,
    /// The spacing of the panel, which the bodies keep.
    inside: Vec2,
    group: Sections,
}

impl List<'_> {
    pub fn ctx(&self) -> &egui::Context {
        self.ui.ctx()
    }

    /// Adds a section; what `body` gives, while any of it is in sight.
    pub fn add<R>(
        &mut self,
        mut section: Section<'_>,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        let id = self.id.with(section.title);
        let mut state = CollapsingState::load_with_default_open(self.ui.ctx(), id, section.open);
        match self.ask {
            Ask::All(open) => state.set_open(open),
            Ask::Only(only) => state.set_open(id == only),
            Ask::Nothing => {}
        }
        let card = self.group.look == Look::Card;
        let frame = if card {
            Frame::new()
                .fill(theme::SURFACE_RAISED)
                .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
                .corner_radius(RADIUS + 1)
        } else {
            Frame::new()
        };
        let inside = self.inside;
        let shown = frame.show(self.ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let edge = Stroke::new(1.0, theme::BORDER_SUBTLE);
            let line = |ui: &mut Ui| {
                let size = vec2(ui.available_width(), 1.0);
                let (line, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().hline(line.x_range(), line.center().y, edge);
            };
            if self.group.look == Look::Inside {
                line(ui);
            }
            let (rect, clicked) = head(ui, &mut state, &mut section, card);
            if clicked {
                let open = state.is_open();
                let ask = if self.group.one {
                    open.then_some(Ask::Only(id))
                } else {
                    let all = ui.input(|input| input.modifiers.alt);
                    all.then_some(Ask::All(open))
                };
                if let Some(ask) = ask {
                    ui.data_mut(|data| data.insert_temp(self.id, ask));
                }
                ui.request_repaint();
            }
            let shown = state.show_body_unindented(ui, |ui| {
                let margin = if card {
                    ui.painter().hline(rect.x_range(), rect.bottom(), edge);
                    Margin::same(12)
                } else {
                    Margin {
                        top: 2,
                        bottom: if self.group.look == Look::Line { 16 } else { 4 },
                        ..Margin::ZERO
                    }
                };
                Frame::new()
                    .inner_margin(margin)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = inside;
                        ui.set_min_width(ui.available_width());
                        // Two sections may each hold a list of one name.
                        ui.push_id(id, body).inner
                    })
                    .inner
            });
            if self.group.look == Look::Line {
                line(ui);
            }
            shown.map(|shown| shown.inner)
        });
        shown.inner
    }
}

/// The radius of a card's fill, inside its edge.
const RADIUS: u8 = 7;
/// Between the title, its summary and the chevron.
const GAP: f32 = 12.0;

/// Draws the head and turns the section on a click: where it stands, and
/// whether it was clicked.
fn head(
    ui: &mut Ui,
    state: &mut CollapsingState,
    section: &mut Section,
    card: bool,
) -> (Rect, bool) {
    let height = if card && !section.summary.is_empty() {
        46.0
    } else {
        40.0
    };
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), height));
    let response = ui
        .interact(rect, state.id().with("head"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let clicked = response.clicked();
    if clicked {
        state.toggle(ui);
    }
    let how = state.openness(ui.ctx());
    let near = response.hovered() || response.has_focus();
    if card && near {
        // Square below while the body follows it.
        let low = if how > 0.0 { 0 } else { RADIUS };
        let corners = CornerRadius {
            nw: RADIUS,
            ne: RADIUS,
            sw: low,
            se: low,
        };
        ui.painter()
            .rect_filled(rect, corners, theme::SURFACE_ACTIVE);
    }

    let edge = if card { 12.0 } else { 0.0 };
    let (left, right) = (rect.left() + edge, rect.right() - edge);
    let sign = pos2(right - 7.0, rect.center().y);
    let mut room = right - 14.0 - GAP - left;
    if let Some((button, clicked)) = section.button.take() {
        const SIDE: f32 = 24.0;
        let middle = pos2(left + room - SIDE / 2.0, rect.center().y);
        let place = Rect::from_center_size(middle, Vec2::splat(SIDE));
        // Over the head, which takes no click there, and out of the layout.
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(place));
        *clicked = over.add(button.side(SIDE)).clicked();
        room -= SIDE + GAP;
    }
    let painter = ui.painter();
    if let Some(clock) = &section.clock {
        // By the chevron, so it stands still whatever the summary reads.
        let middle = pos2(left + room - cycle::SMALL / 2.0, rect.center().y);
        let shown = if card { 1.0 } else { 1.0 - how };
        clock.paint_ring(painter, middle, cycle::SMALL, shown);
        room -= cycle::SMALL + 8.0;
    }
    if !section.trace.is_empty() {
        // Its room is kept while it is open, so the summary is cut at one place.
        let size = vec2(64.0, 22.0);
        let middle = pos2(left + room - size.x / 2.0, rect.center().y);
        let place = Rect::from_center_size(middle, size);
        let last = (section.trace.len() - 1).max(1) as f32;
        let points = section.trace.iter().enumerate().map(|(i, height)| {
            let x = place.left() + size.x * i as f32 / last;
            pos2(x, middle.y - height * size.y / 2.0)
        });
        let colour = theme::TEXT.gamma_multiply(1.0 - how);
        painter.add(Shape::line(points.collect(), Stroke::new(1.0, colour)));
        room -= size.x + GAP;
    }
    let title = FontId::new(13.0, FontFamily::Monospace);
    let summary = FontId::new(if card { 11.0 } else { 12.0 }, FontFamily::Proportional);
    if card && !section.summary.is_empty() {
        let (first, second) = (rect.top() + 16.0, rect.top() + 32.0);
        let words = [
            (first, section.title, title, theme::TEXT),
            (second, &section.summary, summary, theme::TEXT_SUBTLE),
        ];
        for (y, text, font, colour) in words {
            line(
                painter,
                Align2::LEFT_CENTER,
                [left, y],
                text,
                font,
                colour,
                room,
            );
        }
    } else {
        let y = rect.center().y;
        let taken = line(
            painter,
            Align2::LEFT_CENTER,
            [left, y],
            section.title,
            title,
            theme::TEXT,
            room,
        );
        let rest = room - taken - GAP;
        // Under this a cut summary says nothing.
        if rest > 32.0 && how < 1.0 {
            let colour = theme::TEXT_SUBTLE.gamma_multiply(1.0 - how);
            let at = [left + room, y];
            line(
                painter,
                Align2::RIGHT_CENTER,
                at,
                &section.summary,
                summary,
                colour,
                rest,
            );
        }
    }

    // It points down while closed and turns up as the section opens.
    let turn = egui::emath::Rot2::from_angle(how * std::f32::consts::PI);
    let points = [vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)].map(|p| sign + turn * p);
    let colour = if near {
        theme::TEXT
    } else {
        theme::TEXT_SUBTLE
    };
    painter.add(Shape::line(points.to_vec(), Stroke::new(1.5, colour)));

    let open = state.is_open();
    response.widget_info(|| {
        let kind = WidgetType::CollapsingHeader;
        WidgetInfo::selected(kind, ui.is_enabled(), open, section.title)
    });
    (rect, clicked)
}

/// One line of text, cut with an ellipsis at `room`; the width it takes.
fn line(
    painter: &Painter,
    anchor: Align2,
    [x, y]: [f32; 2],
    text: &str,
    font: FontId,
    colour: Color32,
    room: f32,
) -> f32 {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
    let galley = painter.layout_job(job);
    let width = galley.size().x;
    let place = anchor.anchor_size(pos2(x, y), galley.size());
    painter.galley(place.min, galley, colour);
    width
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

    const NAMES: [&str; 3] = ["Face", "Cloth", "Pass"];

    /// A panel with three sections, the first one open.
    struct Panel {
        ctx: egui::Context,
        look: Look,
        one: bool,
        width: f32,
        time: f64,
        bodies: [Option<Rect>; 3],
        bottom: f32,
    }

    impl Panel {
        fn new(look: Look, one: bool, width: f32) -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut panel = Self {
                ctx,
                look,
                one,
                width,
                time: 0.0,
                bodies: [None; 3],
                bottom: 0.0,
            };
            panel.settle(Vec::new(), Modifiers::NONE);
            panel
        }

        fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
            // Short enough for a press and its release to be one click.
            self.time += 0.1;
            let input = RawInput {
                time: Some(self.time),
                events,
                modifiers,
                ..Default::default()
            };
            let (look, one, width) = (self.look, self.one, self.width);
            let (bodies, bottom) = (&mut self.bodies, &mut self.bottom);
            let _ = self.ctx.run_ui(input, |ui| {
                ui.set_max_width(width);
                *bodies = [None; 3];
                Sections::new("test").look(look).one(one).show(ui, |list| {
                    for (i, name) in NAMES.into_iter().enumerate() {
                        let mut section = Section::new(name).summary("Diagonal · 16 strips");
                        if i == 0 {
                            section = section.open();
                        }
                        bodies[i] = list.add(section, |ui| ui.label("inside").rect);
                    }
                });
                *bottom = ui.min_rect().bottom();
                assert!(ui.min_rect().width() <= width + 0.5);
            });
        }

        fn settle(&mut self, events: Vec<Event>, modifiers: Modifiers) {
            self.frame(events, modifiers);
            for _ in 0..4 {
                self.frame(Vec::new(), modifiers);
            }
        }

        fn click(&mut self, at: Pos2, modifiers: Modifiers) {
            self.settle(vec![Event::PointerMoved(at)], modifiers);
            for pressed in [true, false] {
                let event = Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                };
                self.settle(vec![event], modifiers);
            }
        }

        fn open(&self) -> [bool; 3] {
            self.bodies.map(|body| body.is_some())
        }

        /// On the head of the last section, far from its title and chevron.
        fn last(&self) -> Pos2 {
            pos2(self.width / 2.0, self.bottom - 20.0)
        }
    }

    #[test]
    fn a_click_anywhere_on_the_head_opens_that_one_alone() {
        for look in [Look::Line, Look::Card] {
            let mut panel = Panel::new(look, false, 280.0);
            assert_eq!(panel.open(), [true, false, false]);
            panel.click(panel.last(), Modifiers::NONE);
            assert_eq!(panel.open(), [true, false, true]);
        }
    }

    #[test]
    fn the_button_on_a_head_is_clicked_and_the_section_stays() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let (mut clicks, mut open) = (0, false);
        let mut frame = |at: Pos2, pressed: Option<bool>, time: f64| {
            let mut events = vec![Event::PointerMoved(at)];
            events.extend(pressed.map(|pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }));
            let input = RawInput {
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                ui.set_max_width(280.0);
                let mut clicked = false;
                Sections::new("test").look(Look::Card).show(ui, |list| {
                    let button = IconButton::new(crate::icon::VOLUME).says("Mute");
                    let section = Section::new("Sound").button(button, &mut clicked);
                    open = list.add(section, |_| ()).is_some();
                });
                clicks += usize::from(clicked);
            });
            (clicks, open)
        };
        // The button is left of the chevron, and the rest is the head's.
        let mut after = (0, false);
        for (x, from) in [(236.0, 1.0), (100.0, 2.0)] {
            let at = pos2(x, 20.0);
            for (i, pressed) in [None, Some(true), Some(false), None, None]
                .iter()
                .enumerate()
            {
                after = frame(at, *pressed, from + i as f64 * 0.1);
            }
            assert_eq!(after, (1, x < 200.0), "{x}");
        }
        assert!(after.1);
    }

    #[test]
    fn option_and_a_click_open_and_close_them_all() {
        let mut panel = Panel::new(Look::Line, false, 280.0);
        let first = pos2(140.0, 20.0);
        panel.click(first, Modifiers::ALT);
        assert_eq!(panel.open(), [false; 3]);
        panel.click(first, Modifiers::ALT);
        assert_eq!(panel.open(), [true; 3]);
    }

    #[test]
    fn one_at_a_time_closes_the_others() {
        let mut panel = Panel::new(Look::Card, true, 280.0);
        panel.click(panel.last(), Modifiers::NONE);
        assert_eq!(panel.open(), [false, false, true]);
    }

    #[test]
    fn nothing_moves_under_the_pointer_and_narrow_panels_hold_it() {
        for look in [Look::Line, Look::Card] {
            for width in [90.0, 160.0, 300.0] {
                let mut panel = Panel::new(look, false, width);
                let rest = (panel.bodies, panel.bottom);
                panel.settle(vec![Event::PointerMoved(panel.last())], Modifiers::NONE);
                assert_eq!(rest, (panel.bodies, panel.bottom));
            }
        }
    }

    #[test]
    fn a_list_of_one_name_in_two_sections_is_two_lists() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut ids = Vec::new();
        let _ = ctx.run_ui(RawInput::default(), |ui| {
            ids.clear();
            for group in ["left", "right"] {
                Sections::new(group).show(ui, |list| {
                    for name in NAMES {
                        ids.extend(list.add(Section::new(name).open(), |ui| {
                            ui.make_persistent_id("weave")
                        }));
                    }
                });
            }
        });
        assert_eq!(ids.len(), 6);
        ids.sort_by_key(|id| id.value());
        ids.dedup();
        assert_eq!(ids.len(), 6);
    }
}
