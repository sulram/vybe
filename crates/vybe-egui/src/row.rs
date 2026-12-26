//! The rows of a panel, arranged by the width the panel has: egui lays a
//! panel out every frame, so a row asks for the room and takes the shape
//! that fits, wherever the panel is docked.
//!
//! - From [`BESIDE`] points up, the label stands beside its fields.
//! - Under it, the label stands over them.
//! - [`value`] is a label with one short field at the right edge, so a column
//!   of numbers lines up whatever the labels say.
//! - [`cells`] shares the line between fields of one kind, and gives each a
//!   line of its own when they do not fit.

use egui::{Align, Layout, Ui, vec2};

/// The width a panel needs for the label beside the fields.
pub const BESIDE: f32 = 280.0;
/// The width of the label beside the fields.
const LABEL: f32 = 66.0;
/// Between two fields of one row.
const GAP: f32 = 4.0;

/// A row with a word for a label. An empty one keeps the row under the fields
/// of the row above.
pub fn row<R>(ui: &mut Ui, label: &str, fields: impl FnOnce(&mut Ui) -> R) -> R {
    if label.is_empty() && ui.available_width() < BESIDE {
        return line(ui, fields);
    }
    row_with(
        ui,
        |ui| {
            ui.label(label);
        },
        fields,
    )
}

/// A row whose label holds more than a word, as a button that resets it.
/// What does not fit a line of `fields` goes on to the next.
pub fn row_with<R>(
    ui: &mut Ui,
    label: impl FnOnce(&mut Ui),
    fields: impl FnOnce(&mut Ui) -> R,
) -> R {
    let height = ui.spacing().interact_size.y;
    if ui.available_width() < BESIDE {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(label);
            line(ui, fields)
        })
        .inner
    } else {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(LABEL, height),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(vec2(LABEL, height));
                    label(ui);
                },
            );
            line(ui, fields)
        })
        .inner
    }
}

/// Fields one after the other, on to the next line where they do not fit.
fn line<R>(ui: &mut Ui, fields: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let wrapped = Layout::left_to_right(Align::Center).with_main_wrap(true);
    ui.allocate_ui_with_layout(size, wrapped, |ui| {
        ui.set_max_width(size.x);
        fields(ui)
    })
    .inner
}

/// A label at the left and one field `width` wide at the right edge. The label
/// is cut where the panel is too narrow for both.
pub fn value<R>(ui: &mut Ui, label: &str, width: f32, field: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let from_right = Layout::right_to_left(Align::Center);
    ui.allocate_ui_with_layout(size, from_right, |ui| {
        let width = width.min(size.x);
        let one = vec2(width, size.y);
        let shown = ui
            .allocate_ui_with_layout(one, Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(one);
                ui.spacing_mut().interact_size.x = width;
                ui.spacing_mut().combo_width = width;
                field(ui)
            })
            .inner;
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(label).truncate());
        });
        shown
    })
    .inner
}

/// `count` fields of the same width that fill the line, or one on each line
/// when a field would have less than `least`. A number fills its cell.
pub fn cells(ui: &mut Ui, count: usize, least: f32, mut cell: impl FnMut(&mut Ui, usize)) {
    let count = count.max(1);
    let width = ui.available_width();
    let needed = least * count as f32 + GAP * (count - 1) as f32;
    let across = if needed <= width { count } else { 1 };
    let each = ((width - GAP * (across - 1) as f32) / across as f32).floor();
    let height = ui.spacing().interact_size.y;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for first in (0..count).step_by(across) {
            ui.horizontal_top(|ui| {
                for i in first..(first + across).min(count) {
                    ui.allocate_ui_with_layout(
                        vec2(each, height),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(each);
                            ui.set_max_width(each);
                            ui.spacing_mut().interact_size.x = each;
                            ui.spacing_mut().button_padding.x = 4.0;
                            cell(ui, i);
                        },
                    );
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boxes of three numbers in a row of a panel `width` wide.
    fn place(width: f32) -> Vec<egui::Rect> {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut boxes = Vec::new();
        // The fonts arrive with the first frame.
        for _ in 0..2 {
            boxes.clear();
            let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_max_width(width);
                row(ui, "pos", |ui| {
                    cells(ui, 3, 60.0, |ui, i| {
                        let mut value = [-3.268, 3.549, 3.016][i];
                        let field = egui::DragValue::new(&mut value).prefix("x ");
                        boxes.push(ui.add(field).rect);
                    });
                });
                assert!(
                    ui.min_rect().width() <= width + 0.5,
                    "at {width} the row takes {}",
                    ui.min_rect().width()
                );
            });
        }
        boxes
    }

    #[test]
    fn a_row_stays_inside_its_panel_at_every_width() {
        for width in 120..=600 {
            for field in place(width as f32) {
                assert!(field.right() <= width as f32 + 0.5, "{field:?} at {width}");
            }
        }
    }

    #[test]
    fn values_line_up_whatever_their_labels_say() {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        for width in [120.0, 200.0, 300.0] {
            let mut boxes = Vec::new();
            for _ in 0..2 {
                boxes.clear();
                let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.set_max_width(width);
                    for (label, mut number) in [("Relief", 0.5), ("Wait with nobody there", 1200.0)]
                    {
                        let field = egui::DragValue::new(&mut number).suffix(" s");
                        boxes.push(value(ui, label, 72.0, |ui| ui.add(field)).rect);
                    }
                    assert!(ui.min_rect().width() <= width + 0.5);
                });
            }
            for field in boxes {
                assert_eq!((field.left(), field.right()), (width - 72.0, width));
            }
        }
    }

    #[test]
    fn three_fields_share_a_line_when_they_fit_and_stack_when_they_do_not() {
        let same_line = |width: f32| {
            let boxes = place(width);
            (boxes[0].top() - boxes[2].top()).abs() < 2.0
        };
        assert!(!same_line(150.0));
        assert!(same_line(200.0));
        assert!(same_line(300.0));
        // Beside the label the fields begin after it.
        assert!(place(300.0)[0].left() > LABEL);
        assert!(place(270.0)[0].left() < LABEL);
    }
}
