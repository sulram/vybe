//! A tree of rows: what holds others opens and closes, and a row dragged to
//! another place goes there, with a line that shows where and at which level.
//!
//! The program gives the rows in the order they read, each with its level, and
//! is told what a click or a drag asks for; the tree keeps only what is closed.

use std::collections::HashSet;

use egui::{
    Align, Align2, Color32, DragAndDrop, Id, Key, LayerId, Layout, Order, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextEdit, TextStyle, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;

use crate::widget::text_field;
use crate::{icon, theme};

/// How tall a row is, where the program does not say.
const HEIGHT: f32 = 24.0;
/// How far a held row stands to the right of what holds it.
const STEP: f32 = 14.0;
/// The column of the arrow.
const ARROW: f32 = 18.0;

/// A row: what it is called, and how it is shown.
#[derive(Clone, Debug, Default)]
pub struct Row {
    /// Its name, which is also how the tree knows it from one frame to the
    /// next.
    pub name: String,
    /// How many rows hold it, one in the other.
    pub level: usize,
    /// The icon of its kind, or an empty text.
    pub icon: &'static str,
    /// What the pointer over it reads.
    pub hint: String,
    pub selected: bool,
    /// Its name is weaker: not in sight in the program, or listed only for
    /// what it holds.
    pub faint: bool,
    /// It can be carried, and hold others.
    pub moves: bool,
    /// It only names what it holds: a click on it opens and closes it, and asks
    /// for nothing.
    pub group: bool,
}

impl Row {
    pub fn new(name: impl Into<String>, level: usize) -> Self {
        Self {
            name: name.into(),
            level,
            ..Self::default()
        }
    }

    /// A row that only names what it holds.
    pub fn group(name: impl Into<String>, level: usize) -> Self {
        Self {
            group: true,
            ..Self::new(name, level)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// Where a row was let go. The numbers are places in the rows given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub row: usize,
    /// What holds it now; with none, the root.
    pub holder: Option<usize>,
    /// The row it stands beside, at the same level; with none, only what
    /// holds it was chosen.
    pub beside: Option<(Side, usize)>,
}

/// What the pointer asked for in this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub clicked: Option<usize>,
    /// The row and the name typed for it, never empty nor the one it had.
    pub renamed: Option<(usize, String)>,
    pub moved: Option<Move>,
}

pub struct Tree<'a> {
    id: Id,
    rows: &'a [Row],
    root: &'a str,
    all_open: bool,
    renames: bool,
    tail: f32,
    height: f32,
}

/// What a tree keeps between frames.
#[derive(Clone, Default)]
struct Kept {
    closed: HashSet<String>,
    selected: Option<String>,
    /// The name being typed over, and what is typed so far.
    typing: Option<(String, String)>,
}

/// The name a drag carries, and the tree it is from.
struct Carried(Id, String);

impl<'a> Tree<'a> {
    pub fn new(id: impl egui::AsId, rows: &'a [Row]) -> Self {
        Self {
            id: Id::new(("vybe-egui tree", id)),
            rows,
            root: "the root",
            all_open: false,
            renames: false,
            tail: 0.0,
            height: HEIGHT,
        }
    }

    /// What the program calls the outside of every row.
    pub fn root(mut self, root: &'a str) -> Self {
        self.root = root;
        self
    }

    /// Shows what is closed too, as a filter needs: no row it finds is out of
    /// sight. The arrows come back, as they were, when it ends.
    pub fn all_open(mut self, all_open: bool) -> Self {
        self.all_open = all_open;
        self
    }

    /// Two clicks on a row open its name to type.
    pub fn renames(mut self) -> Self {
        self.renames = true;
        self
    }

    /// The width kept at the right end of a row for what `end` puts there.
    pub fn tail(mut self, tail: f32) -> Self {
        self.tail = tail;
        self
    }

    /// How tall a row is: 24 for a pointer, and 40 for a finger.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Shows the rows; `end` adds the controls at the right end of each.
    pub fn show(self, ui: &mut Ui, mut end: impl FnMut(&mut Ui, usize)) -> Asked {
        let mut kept: Kept = ui.data(|data| data.get_temp(self.id)).unwrap_or_default();
        let mut asked = Asked::default();
        // What is chosen elsewhere is brought into sight.
        let chosen = self.rows.iter().position(|row| row.selected);
        let name = chosen.map(|i| self.rows[i].name.clone());
        let reveal = name.is_some() && name != kept.selected;
        if let (true, Some(mut at)) = (reveal, chosen) {
            while let Some(holder) = holder(self.rows, at) {
                kept.closed.remove(&self.rows[holder].name);
                at = holder;
            }
        }
        kept.selected = name;

        let seen = match self.all_open {
            true => (0..self.rows.len()).collect(),
            false => open_rows(self.rows, &kept.closed),
        };
        let in_sight = |name: &String| seen.iter().any(|i| self.rows[*i].name == *name);
        kept.typing = kept.typing.filter(|(of, _)| in_sight(of));
        let mut drawn = Vec::with_capacity(seen.len());
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for &i in &seen {
                drawn.push(self.row(ui, i, &mut kept, &mut asked, &mut end));
            }
        });
        if let (true, Some(place)) = (reveal, seen.iter().position(|i| Some(*i) == chosen)) {
            ui.scroll_to_rect(drawn[place], None);
        }
        self.carry(ui, &seen, &drawn, &mut kept, &mut asked);
        ui.data_mut(|data| data.insert_temp(self.id, kept));
        asked
    }

    fn row(
        &self,
        ui: &mut Ui,
        i: usize,
        kept: &mut Kept,
        asked: &mut Asked,
        end: &mut impl FnMut(&mut Ui, usize),
    ) -> Rect {
        let row = &self.rows[i];
        let id = self.id.with((i, &row.name));
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), self.height), Sense::hover());
        // The whole row is the row: its buttons come after, on top of it.
        let sense = match row.moves {
            true => Sense::click_and_drag(),
            false => Sense::click(),
        };
        let response = ui.interact(rect, id, sense);
        response.widget_info(|| {
            let kind = WidgetType::SelectableLabel;
            WidgetInfo::selected(kind, ui.is_enabled(), row.selected, &row.name)
        });
        // The first of two clicks was a click too: the second leaves the row
        // chosen, whatever the first did.
        let twice = self.renames && response.double_clicked();
        let named = row.group && response.clicked();
        if response.clicked() && !row.group && !(twice && row.selected) {
            asked.clicked = Some(i);
        }
        if twice {
            kept.typing = Some((row.name.clone(), row.name.clone()));
        }
        if response.drag_started() {
            DragAndDrop::set_payload(ui.ctx(), Carried(self.id, row.name.clone()));
        }

        let over = response.contains_pointer();
        let fill = match () {
            () if row.selected => Some(theme::RAIL),
            () if over => Some(theme::SURFACE_ACTIVE),
            // What goes with the selected row, when it moves or is removed.
            () if self.under_selected(i) => Some(theme::SURFACE_RAISED),
            () => None,
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, 4.0, fill);
        }
        let column = |level: usize| rect.left() + level as f32 * STEP;
        for level in 0..row.level {
            let x = column(level) + ARROW / 2.0;
            let stroke = Stroke::new(1.0, theme::RAIL);
            ui.painter().vline(x, rect.y_range(), stroke);
        }

        let text = match (row.faint, row.selected) {
            (true, _) => theme::TEXT_SUBTLE,
            _ if row.group => theme::TEXT_MUTED,
            (false, true) => theme::TEXT,
            (false, false) => Color32::from_gray(228),
        };
        let mut x = column(row.level);
        if self.holds(i) && !self.all_open {
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(ARROW, self.height));
            let arrow = ui.interact(cell, id.with("arrow"), Sense::click());
            let open = !kept.closed.contains(&row.name);
            let shape = if open {
                icon::CHEVRON_DOWN
            } else {
                icon::CHEVRON_RIGHT
            };
            let colour = match arrow.hovered() {
                true => theme::TEXT,
                false => theme::TEXT_MUTED,
            };
            icon::paint(ui, cell.center(), shape, 13.0, colour);
            if arrow.clicked() || named {
                // With Option, everything it holds too.
                let all = ui.input(|input| input.modifiers.alt);
                let last = if all { self.end(i) } else { i + 1 };
                for held in (i..last).filter(|held| self.holds(*held)) {
                    let name = &self.rows[held].name;
                    match open {
                        true => kept.closed.insert(name.clone()),
                        false => kept.closed.remove(name),
                    };
                }
            }
        }
        x += ARROW;
        if !row.icon.is_empty() {
            let at = pos2(x + 8.0, rect.center().y);
            let colour = if row.selected {
                text
            } else {
                theme::TEXT_MUTED
            };
            icon::paint(ui, at, row.icon, 14.0, colour);
            x += 22.0;
        }
        let right = rect.right() - self.tail;
        let typing = kept.typing.as_ref().is_some_and(|(of, _)| *of == row.name);
        if typing {
            let place = Rect::from_min_max(pos2(x - 4.0, rect.top()), pos2(right, rect.bottom()));
            self.type_name(ui, i, place, kept, asked);
        }
        let font = TextStyle::Body.resolve(ui.style());
        let mut job = egui::text::LayoutJob::simple_singleline(row.name.clone(), font, text);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x - 4.0).max(0.0));
        let galley = ui.painter().layout_job(job);
        let corner = pos2(x, rect.center().y - galley.size().y / 2.0);
        if !typing {
            ui.painter().galley(corner, galley, text);
        }

        if self.tail > 0.0 {
            let place = Rect::from_min_max(pos2(right, rect.top()), rect.max);
            let layout = Layout::left_to_right(Align::Center);
            let builder = UiBuilder::new()
                .id_salt(id.with("end"))
                .max_rect(place)
                .layout(layout);
            ui.scope_builder(builder, |ui| {
                // An end that adds nothing still fills the row's height.
                ui.set_min_size(place.size());
                ui.spacing_mut().item_spacing.x = 2.0;
                end(ui, i);
            });
        }
        // Over what stands at the end of the row, that has its own to say.
        let at_end = ui
            .input(|input| input.pointer.hover_pos())
            .is_some_and(|at| self.tail > 0.0 && at.x >= right);
        if !row.hint.is_empty() && !typing && !at_end {
            response.on_hover_text(&row.hint);
        }
        rect
    }

    /// The field over a name that is being typed. Enter or a click elsewhere
    /// gives the name, and Escape leaves the one it had.
    fn type_name(&self, ui: &mut Ui, i: usize, place: Rect, kept: &mut Kept, asked: &mut Asked) {
        let Some((of, mut typed)) = kept.typing.take() else {
            return;
        };
        let id = self.id.with("name");
        let opening = ui.memory(|memory| !memory.has_focus(id) && !memory.had_focus_last_frame(id));
        if opening {
            // All of it is chosen, so the first letter takes its place.
            let all = CCursorRange::two(CCursor::new(0), CCursor::new(typed.chars().count()));
            let mut state = TextEditState::default();
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), id);
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        let layout = Layout::left_to_right(Align::Center);
        let builder = UiBuilder::new().max_rect(place).layout(layout);
        let field = ui
            .scope_builder(builder, |ui| {
                let edit = TextEdit::singleline(&mut typed)
                    .id(id)
                    .desired_width(place.width())
                    .margin(vec2(4.0, 1.0));
                text_field(ui, edit)
            })
            .inner;
        if opening || !field.lost_focus() {
            kept.typing = Some((of, typed));
            return;
        }
        let typed = typed.trim();
        let left = ui.input(|input| input.key_pressed(Key::Escape));
        if !left && !typed.is_empty() && typed != of {
            // A closed row stays closed under its new name.
            if kept.closed.remove(&of) {
                kept.closed.insert(typed.to_string());
            }
            asked.renamed = Some((i, typed.to_string()));
        }
    }

    /// Shows where the row that is dragged would go, and says so when it is
    /// let go.
    fn carry(&self, ui: &Ui, seen: &[usize], drawn: &[Rect], kept: &mut Kept, asked: &mut Asked) {
        let Some(carried) = DragAndDrop::payload::<Carried>(ui.ctx()) else {
            return;
        };
        let Some(at) = ui.ctx().pointer_interact_pos() else {
            return;
        };
        let name = |i: usize| self.rows[seen[i]].name.as_str();
        let me = (0..seen.len()).find(|i| name(*i) == carried.1);
        let Some(me) = me.filter(|_| carried.0 == self.id) else {
            return;
        };
        let levels: Vec<usize> = seen.iter().map(|i| self.rows[*i].level).collect();
        let landing = ui.clip_rect().contains(at).then(|| {
            let holds = |i: usize| self.rows[seen[i]].moves;
            landing(&levels, drawn, me, at, holds)
        });
        let landing = landing.flatten();
        let stroke = Stroke::new(2.0, theme::TEXT);
        let mut says = carried.1.clone();
        if let Some(Landing { holder, mark, .. }) = &landing {
            match *mark {
                Mark::Row(rect) => {
                    ui.painter()
                        .rect_stroke(rect, 4.0, stroke, StrokeKind::Inside);
                }
                Mark::Line { from, y } => {
                    let to = drawn[0].right();
                    ui.painter().hline(from + 3.0..=to, y, stroke);
                    ui.painter().circle_stroke(pos2(from, y), 3.0, stroke);
                }
            }
            says = format!("{says}  →  {}", holder.map_or(self.root, name));
        }
        // What is carried follows the pointer, with where it would go.
        let layer = LayerId::new(Order::Tooltip, self.id.with("carried"));
        let painter = ui.ctx().layer_painter(layer);
        let font = TextStyle::Body.resolve(ui.style());
        let text = painter.layout_no_wrap(says, font, theme::TEXT);
        let place = Align2::LEFT_TOP.anchor_size(at + vec2(16.0, 10.0), text.size());
        painter.rect_filled(place.expand2(vec2(6.0, 3.0)), 4.0, theme::SURFACE_RAISED);
        painter.galley(place.min, text, theme::TEXT);

        if ui.input(|input| input.pointer.any_released())
            && let Some(Landing { holder, beside, .. }) = landing
        {
            // What it went in opens, so it is seen there.
            if let Some(holder) = holder {
                kept.closed.remove(name(holder));
            }
            asked.moved = Some(Move {
                row: seen[me],
                holder: holder.map(|i| seen[i]),
                beside: beside.map(|(side, i)| (side, seen[i])),
            });
        }
    }

    fn holds(&self, i: usize) -> bool {
        self.end(i) > i + 1
    }

    /// The row after the last one that `i` holds.
    fn end(&self, i: usize) -> usize {
        let level = self.rows[i].level;
        let held = self.rows[i + 1..].iter();
        i + 1 + held.take_while(|row| row.level > level).count()
    }

    fn under_selected(&self, i: usize) -> bool {
        let mut at = i;
        while let Some(holder) = holder(self.rows, at) {
            if self.rows[holder].selected {
                return true;
            }
            at = holder;
        }
        false
    }
}

/// What holds the row `i`: the closest one before it, of a lower level.
fn holder(rows: &[Row], i: usize) -> Option<usize> {
    (0..i).rev().find(|over| rows[*over].level < rows[i].level)
}

/// The rows in sight: all but those that something closed holds.
fn open_rows(rows: &[Row], closed: &HashSet<String>) -> Vec<usize> {
    let mut seen = Vec::with_capacity(rows.len());
    let mut under: Option<usize> = None;
    for (i, row) in rows.iter().enumerate() {
        if under.is_some_and(|level| row.level > level) {
            continue;
        }
        under = closed.contains(&row.name).then_some(row.level);
        seen.push(i);
    }
    seen
}

/// Where the carried row goes when it is let go. The numbers are rows in
/// sight.
#[derive(Debug, PartialEq)]
struct Landing {
    holder: Option<usize>,
    beside: Option<(Side, usize)>,
    mark: Mark,
}

/// How the tree shows it: a frame round the row it goes in, or a line where
/// it will stand, from the level it will have.
#[derive(Debug, PartialEq)]
enum Mark {
    Row(Rect),
    Line { from: f32, y: f32 },
}

/// What letting go at `at` would do, for the row `me`; nothing where it would
/// change nothing. The middle of a row is what it names; its edges are the
/// places over and under it.
fn landing(
    rows: &[usize],
    drawn: &[Rect],
    me: usize,
    at: Pos2,
    holds: impl Fn(usize) -> bool,
) -> Option<Landing> {
    let last = drawn.last()?;
    let mine = me..within(rows, me);
    let row = drawn
        .iter()
        .position(|rect| at.y < rect.bottom())
        .unwrap_or(rows.len());
    let middle = drawn
        .get(row)
        .is_some_and(|rect| rect.shrink2(vec2(0.0, 6.0)).y_range().contains(at.y));
    if row < rows.len() && !mine.contains(&row) && holds(row) && middle {
        let already = rows[me] > 0 && above(rows, me, rows[me] - 1) == Some(row);
        return (!already).then(|| Landing {
            holder: Some(row),
            beside: None,
            mark: Mark::Row(drawn[row]),
        });
    }
    // Where the names of a level start, after the arrow.
    let start = |level: usize| last.left() + level as f32 * STEP + ARROW;
    let lower = drawn.get(row).is_some_and(|rect| at.y > rect.center().y);
    let gap = row + usize::from(lower);
    // The pointer's place across chooses between the levels that meet here;
    // well under the list there is only the root.
    let clear = at.y > last.bottom() + 12.0;
    let levels = levels(rows, me, gap);
    let (level, holder, beside) = levels
        .iter()
        .rev()
        .find(|(level, ..)| !clear && start(*level) <= at.x)
        .or(levels.first())?;
    Some(Landing {
        holder: *holder,
        beside: Some(*beside),
        mark: Mark::Line {
            from: start(*level),
            y: drawn.get(gap).map_or(last.bottom(), |rect| rect.top()),
        },
    })
}

/// A level, what holds a row there, and the row it stands beside.
type Level = (usize, Option<usize>, (Side, usize));

/// The levels at which the row `me` could stand just over the row `gap`, the
/// outermost first: after the row above, or after anything that ends with it.
/// Its own place and the places inside it are not among them.
fn levels(rows: &[usize], me: usize, gap: usize) -> Vec<Level> {
    let below = rows.get(gap).copied();
    let all: Vec<Level> = match (gap.checked_sub(1), below) {
        (None, _) => vec![(0, None, (Side::Before, 0))],
        (Some(up), Some(below)) if below > rows[up] => {
            vec![(below, Some(up), (Side::Before, gap))]
        }
        (Some(up), below) => (below.unwrap_or(0)..=rows[up])
            .filter_map(|level| {
                let holder = level.checked_sub(1).and_then(|over| above(rows, up, over));
                Some((level, holder, (Side::After, above(rows, up, level)?)))
            })
            .collect(),
    };
    let mine = me..within(rows, me);
    all.into_iter()
        .filter(|(level, holder, (_, other))| {
            let inside = holder.is_some_and(|holder| mine.contains(&holder));
            let same = *other == me || gap == me && *level == rows[me];
            !inside && !same
        })
        .collect()
}

/// The row `from`, or what holds it, at `level`.
fn above(rows: &[usize], from: usize, level: usize) -> Option<usize> {
    (0..=from).rev().find(|i| rows[*i] <= level)
}

/// The row after the last one that `row` holds.
fn within(rows: &[usize], row: usize) -> usize {
    let held = rows[row + 1..]
        .iter()
        .take_while(|level| **level > rows[row]);
    row + 1 + held.count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a, b holding c holding d, then e, then f holding g, by their levels.
    const ROWS: [usize; 7] = [0, 0, 1, 2, 0, 0, 1];

    #[test]
    fn a_gap_offers_every_level_that_meets_there() {
        // Between d and e: in the room after b, in b after c, in c after d.
        assert_eq!(
            levels(&ROWS, 0, 4),
            [
                (0, None, (Side::After, 1)),
                (1, Some(1), (Side::After, 2)),
                (2, Some(2), (Side::After, 3)),
            ]
        );
        assert_eq!(levels(&ROWS, 0, 2), [(1, Some(1), (Side::Before, 2))]);
        assert_eq!(levels(&ROWS, 4, 0), [(0, None, (Side::Before, 0))]);
    }

    #[test]
    fn a_held_row_leaves_by_the_gap_under_it_and_never_goes_in_itself() {
        // g under itself: out of f, the one place there that is not its own.
        assert_eq!(levels(&ROWS, 6, 7), [(0, None, (Side::After, 5))]);
        // c, with d inside it: out of b, and not in c or in d.
        assert_eq!(levels(&ROWS, 2, 4), [(0, None, (Side::After, 1))]);
        assert_eq!(levels(&ROWS, 2, 3), []);
        // Over and under itself at its own level nothing changes.
        assert_eq!(levels(&ROWS, 4, 5), []);
        assert_eq!(levels(&ROWS, 0, 0), []);
        assert_eq!(levels(&ROWS, 0, 1), []);
    }

    #[test]
    fn a_closed_row_hides_all_it_holds_and_nothing_else() {
        let rows: Vec<Row> = ["a", "b", "c", "d", "e", "f", "g"]
            .into_iter()
            .zip(ROWS)
            .map(|(name, level)| Row::new(name, level))
            .collect();
        let seen = |closed: &[&str]| -> String {
            let closed = closed.iter().map(ToString::to_string).collect();
            let seen = open_rows(&rows, &closed).into_iter();
            seen.map(|i| rows[i].name.as_str()).collect()
        };
        assert_eq!(seen(&[]), "abcdefg");
        assert_eq!(seen(&["b"]), "abefg");
        assert_eq!(seen(&["c", "f"]), "abcef");
        // A row that holds nothing has nothing to hide.
        assert_eq!(seen(&["a", "g"]), "abcdefg");
    }

    #[test]
    fn a_row_with_nothing_at_its_end_keeps_its_height() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let rows = [Row::new("a", 0), Row::new("b", 1), Row::new("c", 0)];
        let mut tall = 0.0;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let top = ui.cursor().top();
            Tree::new("t", &rows).tail(24.0).show(ui, |_, _| {});
            tall = ui.cursor().top() - top;
        });
        assert_eq!(tall, 3.0 * HEIGHT);
    }

    #[test]
    fn what_is_chosen_elsewhere_opens_what_holds_it() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut rows: Vec<Row> = (0..7).map(|i| Row::new(format!("{i}"), ROWS[i])).collect();
        let id = Tree::new("t", &rows).id;
        let closed: HashSet<String> = ["1", "2", "5"].map(String::from).into();
        let kept = Kept {
            closed,
            ..Kept::default()
        };
        ctx.data_mut(|data| data.insert_temp(id, kept));
        let show = |rows: &[Row]| {
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                Tree::new("t", rows).show(ui, |_, _| {});
            });
            let kept: Kept = ctx.data(|data| data.get_temp(id)).unwrap();
            let mut closed: Vec<String> = kept.closed.into_iter().collect();
            closed.sort();
            closed
        };
        assert_eq!(show(&rows), ["1", "2", "5"]);
        // The row 3 is in 2, which is in 1.
        rows[3].selected = true;
        assert_eq!(show(&rows), ["5"]);
    }

    #[test]
    fn two_clicks_type_a_name_that_enter_gives_and_escape_leaves() {
        let rename = |typed: &str, key: Key| {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let rows = [Row::new("left", 0), Row::new("right", 0)];
            let mut told = Vec::new();
            let mut frame = |events: Vec<egui::Event>, time: f64| {
                let input = egui::RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run_ui(input, |ui| {
                    let asked = Tree::new("t", &rows).renames().show(ui, |_, _| {});
                    told.extend(asked.renamed);
                });
            };
            let button = |pressed| egui::Event::PointerButton {
                pos: pos2(60.0, 12.0),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let press = egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(pos2(60.0, 12.0))], 0.0);
            for (i, pressed) in [true, false, true, false].into_iter().enumerate() {
                frame(vec![button(pressed)], 0.05 * (i + 1) as f64);
            }
            frame(Vec::new(), 0.3);
            frame(vec![egui::Event::Text(typed.into())], 0.4);
            frame(vec![press], 0.6);
            frame(Vec::new(), 0.7);
            told
        };
        assert_eq!(rename("stage", Key::Enter), [(0, "stage".to_string())]);
        assert_eq!(rename("stage", Key::Escape), []);
        assert_eq!(rename("left", Key::Enter), []);
    }

    #[test]
    fn a_click_on_a_group_closes_it_and_asks_for_nothing() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let rows = [Row::group("a", 0), Row::new("b", 1)];
        let shows = |events: Vec<egui::Event>| {
            let mut seen = (0.0, Asked::default());
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                let shown = ui.scope(|ui| Tree::new("t", &rows).height(40.0).show(ui, |_, _| {}));
                seen = (shown.response.rect.height(), shown.inner);
            });
            seen
        };
        assert_eq!(shows(Vec::new()).0, 80.0);
        let at = pos2(60.0, 20.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        shows(vec![egui::Event::PointerMoved(at)]);
        shows(vec![button(true)]);
        assert_eq!(shows(vec![button(false)]).1, Asked::default());
        assert_eq!(shows(Vec::new()).0, 40.0);
    }
}
