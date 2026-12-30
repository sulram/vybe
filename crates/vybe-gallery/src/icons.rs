//! The page of the icons: those the crate names and the whole of Lucide, to search
//! and copy.

use vybe_egui::toast::{Toast, Tone};
use vybe_egui::widget::{choice, text_field};
use vybe_egui::{egui, icon, theme};

use crate::title;

const SIZES: [f32; 8] = [12.0, 14.0, 16.0, 20.0, 24.0, 32.0, 48.0, 64.0];

#[derive(Clone)]
struct Icon {
    name: String,
    character: char,
    /// What a program writes for it.
    write: String,
}

pub struct Icons {
    filter: String,
    size: f32,
    chosen: Icon,
    used: Vec<Icon>,
    lucide: Vec<Icon>,
}

impl Icons {
    pub fn new() -> Self {
        let used = used();
        Self {
            filter: String::new(),
            size: 24.0,
            chosen: used
                .iter()
                .find(|icon| icon.name == "EYE")
                .unwrap_or(&used[0])
                .clone(),
            used,
            lucide: lucide(),
        }
    }

    /// What it says of a click.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Toast> {
        title(
            ui,
            "Icons",
            "Lucide (lucide.dev, ISC licence), as characters of a font. A click copies what to write.",
        );
        ui.horizontal(|ui| {
            text_field(
                ui,
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text(format!("{}  filter", icon::SEARCH))
                    .desired_width(180.0),
            );
            ui.add_space(8.0);
            ui.label("size");
            for size in SIZES {
                if choice(ui, self.size == size, size.to_string()).clicked() {
                    self.size = size;
                }
            }
        });
        ui.add_space(6.0);
        // The one last clicked, at every size at once.
        ui.horizontal(|ui| {
            ui.set_min_height(104.0);
            for size in SIZES {
                ui.allocate_ui(egui::vec2(size.max(24.0) + 8.0, 104.0), |ui| {
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                        ui.small(size.to_string());
                        let text = egui::RichText::new(self.chosen.character.to_string());
                        ui.label(text.size(size).color(theme::TEXT));
                    });
                });
            }
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.add_space(44.0);
                ui.strong(&self.chosen.name);
                ui.monospace(&self.chosen.write);
            });
        });
        ui.separator();

        let plain = |name: &str| name.to_lowercase().replace([' ', '_'], "-");
        let wanted = plain(self.filter.trim());
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for (part, icons) in [
                    ("In use, named in vybe_egui::icon", &self.used),
                    ("The whole of Lucide", &self.lucide),
                ] {
                    let found: Vec<&Icon> = icons
                        .iter()
                        .filter(|icon| plain(&icon.name).contains(&wanted))
                        .collect();
                    ui.horizontal(|ui| {
                        ui.strong(part);
                        ui.weak(found.len().to_string());
                    });
                    clicked = tiles(ui, part, &found, self.size).or(clicked.take());
                    ui.add_space(16.0);
                }
            });
        let icon = clicked?;
        ui.ctx().copy_text(icon.write.clone());
        let copied = Toast::new(Tone::Success, format!("Copied {}", icon.write)).passes();
        self.chosen = icon;
        Some(copied)
    }
}

/// The icons the crate names.
fn used() -> Vec<Icon> {
    icon::ALL
        .iter()
        .filter_map(|(name, text)| {
            Some(Icon {
                name: name.to_string(),
                character: text.chars().next()?,
                write: format!("icon::{name}"),
            })
        })
        .collect()
}

/// Every icon of the font, by the names the font holds, each with the line
/// that names it in `icon.rs`.
fn lucide() -> Vec<Icon> {
    let face = ttf_parser::Face::parse(icon::FONT, 0).expect("the font reads");
    let names = glyph_names(&face);
    let mut named = std::collections::BTreeMap::new();
    for table in face
        .tables()
        .cmap
        .into_iter()
        .flat_map(|cmap| cmap.subtables)
    {
        table.codepoints(|code| {
            let Some(character) = char::from_u32(code) else {
                return;
            };
            // The icons stand in the private use area; the rest is a space.
            let private = ('\u{e000}'..='\u{f8ff}').contains(&character);
            let glyph = face.glyph_index(character);
            if let (true, Some(name)) = (
                private,
                glyph.and_then(|glyph| names.get(usize::from(glyph.0))),
            ) && !name.is_empty()
            {
                named.entry(name.clone()).or_insert(character);
            }
        });
    }
    named
        .into_iter()
        .map(|(name, character)| Icon {
            write: format!(
                "{} = \"\\u{{{:x}}}\";",
                name.to_uppercase().replace('-', "_"),
                u32::from(character)
            ),
            name,
            character,
        })
        .collect()
}

/// The name of each glyph, from the font's `post` table. `ttf-parser` stops
/// at the first empty name, and this font opens with one.
fn glyph_names(face: &ttf_parser::Face) -> Vec<String> {
    // The names every font shares, which a font of icons uses none of.
    const SHARED: usize = 258;
    let post = face
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"post"))
        .unwrap_or_default();
    let short = |at: usize| {
        let pair = post.get(at..at + 2).unwrap_or(&[0, 0]);
        usize::from(u16::from_be_bytes([pair[0], pair[1]]))
    };
    let count = short(32);
    let mut own = Vec::new();
    let mut at = 34 + 2 * count;
    while let Some(length) = post.get(at) {
        let end = at + 1 + usize::from(*length);
        let name = post.get(at + 1..end).unwrap_or_default();
        own.push(String::from_utf8_lossy(name).into_owned());
        at = end;
    }
    (0..count)
        .map(|glyph| {
            let index = short(34 + 2 * glyph).checked_sub(SHARED);
            index.and_then(|i| own.get(i).cloned()).unwrap_or_default()
        })
        .collect()
}

/// A grid of icons, of which only the rows in sight are drawn; the one
/// clicked.
fn tiles(ui: &mut egui::Ui, id: &str, icons: &[&Icon], size: f32) -> Option<Icon> {
    let least = (size + 24.0).max(108.0);
    let across = (ui.available_width() / least).floor().max(1.0);
    let tile = egui::vec2(ui.available_width() / across, size + 40.0);
    let rows = (icons.len() as f32 / across).ceil();
    let (all, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), rows * tile.y),
        egui::Sense::hover(),
    );
    let seen = ui.clip_rect().intersect(all);
    if !seen.is_positive() {
        return None;
    }
    let first = ((seen.top() - all.top()) / tile.y).floor() * across;
    let last = ((seen.bottom() - all.top()) / tile.y).ceil() * across;
    let mut clicked = None;
    for (i, icon) in icons
        .iter()
        .enumerate()
        .take(last as usize)
        .skip(first as usize)
    {
        let place = egui::vec2(i as f32 % across, (i as f32 / across).floor());
        let rect = egui::Rect::from_min_size(all.min + place * tile, tile).shrink(2.0);
        let response = ui
            .interact(rect, ui.id().with((id, &icon.name)), egui::Sense::click())
            .on_hover_text(format!("{}\n{}", icon.name, icon.write));
        let lit = response.hovered();
        if lit {
            ui.painter().rect_filled(rect, 4.0, theme::SURFACE_ACTIVE);
        }
        ui.painter().text(
            rect.center_top() + egui::vec2(0.0, 8.0 + size / 2.0),
            egui::Align2::CENTER_CENTER,
            icon.character,
            egui::FontId::proportional(size),
            theme::TEXT,
        );
        let mut name = egui::text::LayoutJob::simple_singleline(
            icon.name.clone(),
            egui::TextStyle::Small.resolve(ui.style()),
            if lit { theme::TEXT } else { theme::TEXT_MUTED },
        );
        name.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 6.0);
        let name = ui.painter().layout_job(name);
        let at = egui::pos2(
            rect.center().x - name.size().x / 2.0,
            rect.bottom() - name.size().y - 4.0,
        );
        ui.painter().galley(at, name, theme::TEXT_MUTED);
        if response.clicked() {
            clicked = Some((*icon).clone());
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_holds_every_icon_the_crate_names() {
        let lucide = lucide();
        assert!(lucide.len() > 1500, "{}", lucide.len());
        // By glyph: a few icons stand at two characters.
        let face = ttf_parser::Face::parse(icon::FONT, 0).unwrap();
        for icon in used() {
            let glyph = face.glyph_index(icon.character).expect("a glyph");
            assert!(
                lucide
                    .iter()
                    .any(|other| face.glyph_index(other.character) == Some(glyph)),
                "{} is not in the catalogue",
                icon.name
            );
        }
        let eye = lucide.iter().find(|icon| icon.name == "eye").unwrap();
        assert_eq!(eye.write, "EYE = \"\\u{e0ba}\";");
    }
}
