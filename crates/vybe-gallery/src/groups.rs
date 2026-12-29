//! The page of the buttons that stand over a picture: one picture twice, with the
//! same buttons made in two ways, and a shape to drag under them.

use vybe_egui::widget::{IconButton, segmented};
use vybe_egui::{egui, floating, icon, theme};

const PAPERS: [(usize, &str, &str); 4] = [
    (0, "White", "Black on white"),
    (1, "Black", "White on black"),
    (2, "Orange", "Low white on orange"),
    (3, "Sand", "Black on sand"),
];
/// How wide the line around a sign is, in points.
const LINES: [(f32, &str, &str); 6] = [
    (0.0, "0", "No line"),
    (0.5, "0.5", "Half a point"),
    (0.75, "0.75", "Three quarters of a point"),
    (1.0, "1", "A point"),
    (1.5, "1.5", "A point and a half"),
    (2.0, "2", "Two points"),
];
const COLOURS: [[egui::Color32; 2]; 4] = [
    [egui::Color32::WHITE, egui::Color32::BLACK],
    [egui::Color32::BLACK, egui::Color32::WHITE],
    [
        egui::Color32::from_rgb(218, 78, 48),
        egui::Color32::from_rgb(230, 225, 214),
    ],
    [egui::Color32::from_rgb(184, 158, 130), egui::Color32::BLACK],
];

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Line,
    Ground,
}

const WAYS: [(Way, &str, &str); 2] = [
    (
        Way::Line,
        "No ground, with a line",
        "`IconButton::bare`: a line of the paper cuts the sign out of what is drawn",
    ),
    (
        Way::Ground,
        "An opaque ground",
        "`floating::over`, for words and over a photograph",
    ),
];

/// A room for each picture, and what its buttons have around them.
const ROOM: egui::Vec2 = egui::vec2(284.0, 260.0);
const EDGE: f32 = 8.0;
const DISC: f32 = 74.0;

pub struct Groups {
    paper: usize,
    line: f32,
    /// Where the shape is, from the middle of its picture.
    at: egui::Vec2,
    locked: bool,
    framed: bool,
}

impl Groups {
    pub fn new() -> Self {
        Self {
            paper: 2,
            line: icon::Bare::LINE,
            at: egui::vec2(-28.0, 56.0),
            locked: false,
            framed: true,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            segmented(ui, &mut self.paper, &PAPERS);
            ui.add_space(12.0);
            ui.label("Line");
            segmented(ui, &mut self.line, &LINES);
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 20.0);
            for (way, name, says) in WAYS {
                let size = ROOM + egui::vec2(0.0, 64.0);
                let (whole, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let room = egui::Rect::from_min_size(whole.min, ROOM);
                let inside = egui::UiBuilder::new().id_salt(name).max_rect(room);
                self.picture(&mut ui.new_child(inside), room, way);
                let words = egui::UiBuilder::new()
                    .max_rect(whole.with_min_y(room.bottom() + 8.0))
                    .layout(egui::Layout::top_down(egui::Align::Min));
                let words = &mut ui.new_child(words);
                words.spacing_mut().item_spacing.y = 2.0;
                words.strong(name);
                words.weak(says);
            }
        });
    }

    fn picture(&mut self, ui: &mut egui::Ui, room: egui::Rect, way: Way) {
        ui.set_clip_rect(room.intersect(ui.clip_rect()));
        let [paper, ink] = COLOURS[self.paper];
        let held = ui.interact(room, ui.id().with("shape"), egui::Sense::drag());
        if !self.locked {
            self.at += held.drag_delta();
            self.at = self.at.clamp(-ROOM / 2.0, ROOM / 2.0);
        }
        ui.painter().rect_filled(room, 0.0, paper);
        ui.painter()
            .circle_filled(room.center() + self.at, DISC, ink);
        if self.framed {
            let frame = egui::Rect::from_center_size(room.center(), egui::Vec2::splat(180.0));
            let edge = egui::Stroke::new(1.0, theme::BORDER);
            (ui.painter()).rect_stroke(frame, 0.0, edge, egui::StrokeKind::Outside);
        }

        let (side, gap) = match way {
            Way::Ground => (32.0, 5.0),
            _ => (44.0, 0.0),
        };
        let bare = icon::Bare {
            line: self.line,
            ..icon::Bare::new(ink, paper)
        };
        let button = |sign| {
            let button = IconButton::new(sign);
            match way {
                Way::Ground => button.side(side - 2.0 * gap),
                _ => button.side(side).bare(bare),
            }
        };
        let square = egui::Vec2::splat(side);
        let place = egui::Rect::from_min_size(room.min + egui::Vec2::splat(EDGE), square);
        let gauge = button(icon::GAUGE).says("Performance");
        match way {
            Way::Ground => floating::over(ui, "one", place, |ui| ui.put(place.shrink(gap), gauge)),
            _ => ui.put(place, gauge),
        };

        let signs = [
            button(icon::CROSSHAIR).says("Centre"),
            button(icon::LOCK).on(self.locked).says("Hold the shape"),
            button(icon::RECTANGLE).on(self.framed).says("Frame"),
            button(icon::MAXIMIZE).says("Hide the controls"),
        ];
        let step = side - gap;
        let wide = step * signs.len() as f32 + gap;
        let corner = room.max - egui::Vec2::splat(EDGE);
        let group = egui::Rect::from_min_max(corner - egui::vec2(wide, side), corner);
        let mut clicked = [false; 4];
        let add = |ui: &mut egui::Ui| {
            for (i, sign) in signs.into_iter().enumerate() {
                let at = group.min + egui::vec2(gap + step * i as f32, gap);
                let place = egui::Rect::from_min_size(at, egui::Vec2::splat(side - 2.0 * gap));
                clicked[i] = ui.put(place, sign).clicked();
            }
        };
        match way {
            Way::Ground => floating::over(ui, "group", group, add),
            _ => add(ui),
        }
        if clicked[0] {
            self.at = egui::Vec2::ZERO;
        }
        self.locked ^= clicked[1];
        self.framed ^= clicked[2];
    }
}
