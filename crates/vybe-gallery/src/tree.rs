//! The page of the tree: what a scene holds, to open, rename, hide and drag.

use vybe_egui::tree::{Row, Side, Tree};
use vybe_egui::widget::IconButton;
use vybe_egui::{egui, icon, theme};

use crate::title;

pub struct Scene {
    rows: Vec<Row>,
}

impl Scene {
    pub fn new() -> Self {
        Self { rows: rows() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Tree",
            "An arrow opens and closes; with Option, all it holds too. Two clicks rename. Drag a row to where the line shows.",
        );
        let mut faint = None;
        let rows = self.rows.clone();
        let tree = Tree::new("demo", &rows).tail(24.0).renames();
        let end = |ui: &mut egui::Ui, i: usize| {
            let (shape, colour) = match rows[i].faint {
                true => (icon::EYE_OFF, theme::TEXT),
                false => (icon::EYE, theme::BORDER),
            };
            let eye = IconButton::new(shape).side(20.0).colour(colour);
            if ui.add(eye).on_hover_text("Shown or hidden").clicked() {
                faint = Some(i);
            }
        };
        let size = egui::vec2(280.0, 0.0);
        let asked = ui.allocate_ui(size, |ui| tree.show(ui, end)).inner;
        if let Some(i) = faint {
            self.rows[i].faint = !self.rows[i].faint;
        }
        if let Some(i) = asked.clicked {
            for (other, row) in self.rows.iter_mut().enumerate() {
                row.selected = other == i && !row.selected;
            }
        }
        if let Some((i, name)) = asked.renamed {
            self.rows[i].name = name;
        }
        if let Some(moved) = asked.moved {
            let past = |rows: &[Row], i: usize| {
                let held = rows[i + 1..].iter();
                i + 1 + held.take_while(|row| row.level > rows[i].level).count()
            };
            let place = match (moved.beside, moved.holder) {
                (Some((Side::Before, other)), _) => other,
                (Some((Side::After, other)), _) => past(&rows, other),
                (None, Some(holder)) => past(&rows, holder),
                (None, None) => rows.len(),
            };
            let level = moved.holder.map_or(0, |holder| rows[holder].level + 1);
            let end = past(&rows, moved.row);
            let mut taken: Vec<Row> = self.rows.drain(moved.row..end).collect();
            for row in &mut taken {
                row.level = row.level + level - rows[moved.row].level;
            }
            let place = if place >= end {
                place - taken.len()
            } else {
                place
            };
            self.rows.splice(place..place, taken);
        }
    }
}

/// A small scene.
fn rows() -> Vec<Row> {
    [
        ("ground", 0, icon::FLOOR),
        ("rig", 0, icon::CROSSHAIR),
        ("left", 1, icon::PROJECTOR),
        ("right", 1, icon::PROJECTOR),
        ("stage", 0, icon::BOX),
        ("screen", 1, icon::WALL),
        ("ana", 2, icon::PERSON),
        ("arch", 1, icon::SHAPES),
        ("house-light", 0, icon::SUN),
    ]
    .map(|(name, level, icon)| Row {
        icon,
        moves: true,
        selected: name == "screen",
        faint: name == "right",
        ..Row::new(name, level)
    })
    .to_vec()
}
