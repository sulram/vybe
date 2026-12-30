//! The page of the chips: things in an order.

use vybe_egui::chips::{Chip, Chips};
use vybe_egui::egui;

use crate::title;

pub struct Order {
    chips: Vec<Chip>,
}

impl Order {
    pub fn new() -> Self {
        Self {
            chips: (0..9).map(chip).collect(),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Chips",
            "Things in an order. A click chooses, a drag takes one to where the line shows. Every one is an outline, and the shape says which of two kinds it is.",
        );
        let size = egui::vec2(280.0, 0.0);
        let chips = Chips::new("demo", &self.chips).adds("Add one");
        let asked = ui.allocate_ui(size, |ui| chips.show(ui)).inner;
        if let Some(i) = asked.clicked {
            for (other, chip) in self.chips.iter_mut().enumerate() {
                chip.selected = other == i && !chip.selected;
            }
        }
        if let Some((from, to)) = asked.moved {
            let chip = self.chips.remove(from);
            self.chips.insert(to, chip);
        }
        if asked.added {
            self.chips.push(chip(self.chips.len()));
        }
    }
}

/// The chip of a number: A to Z, and the number after those.
fn chip(i: usize) -> Chip {
    let letter = u8::try_from(i).ok().filter(|i| *i < 26);
    Chip {
        name: letter.map_or(i.to_string(), |i| char::from(b'A' + i).to_string()),
        round: i % 5 == 2 || i % 5 == 3,
        selected: i == 3,
        ..Chip::default()
    }
}
