//! The set at work: a small program with a bar, a tree, settings and a picture
//! they all change. Everything on it is a control of the crate, and nothing is
//! there for show: the river flows, a stone is dragged, an eye hides.

use vybe_egui::meter::Meter;
use vybe_egui::row::value;
use vybe_egui::section::{self, Section, Sections};
use vybe_egui::toast::{Toast, Tone};
use vybe_egui::tree::{Row, Tree};
use vybe_egui::widget::{self, Hint, IconButton, accent, keycap, scroll, segmented};
use vybe_egui::{egui, icon, theme};

use egui::epaint::{PathShape, PathStroke};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};

/// From the slow water to the fast.
const PALETTES: [(&str, [Color32; 3]); 3] = [
    (
        "Tide",
        [rgb(24, 62, 160), rgb(32, 190, 214), rgb(232, 255, 250)],
    ),
    (
        "Dusk",
        [rgb(96, 30, 190), rgb(238, 52, 150), rgb(255, 214, 160)],
    ),
    (
        "Ember",
        [rgb(120, 34, 24), rgb(240, 120, 32), rgb(255, 240, 190)],
    ),
];

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// In the picture's own space: its centre at zero, its height one, y down.
#[derive(Clone, Copy)]
struct Stone {
    name: &'static str,
    at: Vec2,
    radius: f32,
    shown: bool,
}

/// What moves the water, apart from the picture so the colour of a line can
/// ask it too.
#[derive(Clone)]
struct Water {
    stones: Vec<Stone>,
    swell: f32,
    time: f32,
}

impl Water {
    /// The velocity at `at`: a steady stream around each stone (the flow past
    /// a cylinder), with a slow swell across it.
    fn at(&self, at: Vec2) -> Vec2 {
        let wave = (at.x * 5.0 - self.time + at.y * 7.0).sin();
        let mut velocity = vec2(1.0, wave * self.swell);
        for stone in self.stones.iter().filter(|stone| stone.shown) {
            let d = at - stone.at;
            let far = d.length_sq().max(1e-4);
            let push = stone.radius * stone.radius / (far * far);
            velocity += push * vec2(d.y * d.y - d.x * d.x, -2.0 * d.x * d.y);
        }
        velocity
    }
}

pub struct Showcase {
    water: Water,
    chosen: usize,
    playing: bool,
    palette: usize,
    wind: f32,
    lines: usize,
    width: f32,
    lines_shown: bool,
    dots_shown: bool,
}

impl Showcase {
    pub fn new() -> Self {
        let stone = |name, x, y, radius| Stone {
            name,
            at: vec2(x, y),
            radius,
            shown: true,
        };
        Self {
            water: Water {
                stones: vec![
                    stone("large", -0.13, -0.09, 0.17),
                    stone("small", 0.21, 0.2, 0.1),
                ],
                swell: 0.12,
                time: 3.0,
            },
            chosen: 0,
            playing: true,
            palette: 1,
            wind: 0.6,
            lines: 84,
            width: 1.4,
            lines_shown: true,
            dots_shown: true,
        }
    }

    /// What makes the picture, as an address says it. The water's moment and
    /// whether it runs are not part of it.
    fn said(&self) -> Vec<(&'static str, String)> {
        let short = |value: f32| ((value * 1000.0).round() / 1000.0).to_string();
        let mut said = vec![
            ("palette", PALETTES[self.palette].0.to_lowercase()),
            ("wind", short(self.wind)),
            ("swell", short(self.water.swell)),
            ("lines", self.lines.to_string()),
            ("width", short(self.width)),
        ];
        let mut hidden = Vec::new();
        hidden.extend((!self.lines_shown).then_some("lines"));
        hidden.extend((!self.dots_shown).then_some("dots"));
        for stone in &self.water.stones {
            let place = [stone.at.x, stone.at.y, stone.radius].map(short);
            said.push((stone.name, place.join(",")));
            hidden.extend((!stone.shown).then_some(stone.name));
        }
        said.push(("hide", hidden.join(",")));
        said
    }

    /// Only what is not as the page starts, so that a link is short.
    pub fn params(&self) -> String {
        let (said, start) = (self.said(), Self::new().said());
        let changed = said.iter().zip(&start).filter(|(now, then)| now != then);
        let pairs = changed.map(|((name, value), _)| format!("{name}={value}"));
        pairs.collect::<Vec<_>>().join("&")
    }

    /// Takes what an address says, and the start for the rest. Anyone writes an
    /// address: what is not understood is left out, and a number is kept within
    /// what its control allows.
    pub fn read<'a>(&mut self, params: impl Iterator<Item = (&'a str, &'a str)>) {
        let (time, playing) = (self.water.time, self.playing);
        *self = Self::new();
        (self.water.time, self.playing) = (time, playing);
        let number = |said: &str| said.parse::<f32>().ok().filter(|n| n.is_finite());
        let set = |value: &mut f32, said: &str, least: f32, most: f32| {
            if let Some(n) = number(said) {
                *value = n.clamp(least, most);
            }
        };
        for (name, said) in params {
            match name {
                "palette" => {
                    let named = |(name, _): &(&str, _)| name.eq_ignore_ascii_case(said);
                    self.palette = PALETTES.iter().position(named).unwrap_or(self.palette);
                }
                "wind" => set(&mut self.wind, said, 0.0, 1.5),
                "swell" => set(&mut self.water.swell, said, 0.0, 0.5),
                "lines" => self.lines = said.parse().unwrap_or(self.lines).clamp(12, 140),
                "width" => set(&mut self.width, said, 0.5, 4.0),
                "hide" => {
                    for hidden in said.split(',') {
                        self.lines_shown &= hidden != "lines";
                        self.dots_shown &= hidden != "dots";
                        for stone in &mut self.water.stones {
                            stone.shown &= hidden != stone.name;
                        }
                    }
                }
                _ => {
                    let mut stones = self.water.stones.iter_mut();
                    if let Some(stone) = stones.find(|stone| stone.name == name) {
                        let mut place = said.split(',');
                        let mut next = || place.next().unwrap_or_default();
                        set(&mut stone.at.x, next(), -2.0, 2.0);
                        set(&mut stone.at.y, next(), -2.0, 2.0);
                        set(&mut stone.radius, next(), 0.03, 0.3);
                    }
                }
            }
        }
    }

    /// Draws the page. Returns where a toast stands, over the picture, and one
    /// to say, if there is.
    pub fn show(&mut self, ui: &mut egui::Ui, meter: &mut Meter) -> (Pos2, Option<Toast>) {
        // A control reached by the keyboard takes the key for itself.
        let free = ui.memory(|memory| memory.focused().is_none());
        if free && ui.input(|input| input.key_pressed(egui::Key::Space)) {
            self.playing = !self.playing;
        }
        if self.playing {
            self.water.time += ui.input(|input| input.stable_dt).min(0.1) * self.wind * 2.0;
            ui.ctx().request_repaint();
        }
        let panel = egui::Frame::new()
            .fill(theme::SURFACE)
            .inner_margin(egui::Margin::symmetric(theme::SIDE, 10));
        let bar = panel.inner_margin(egui::Margin::symmetric(theme::SIDE, 0));
        let bar = egui::Panel::top("river bar").frame(bar);
        let toast = bar.show(ui, |ui| self.bar(ui)).inner;
        let side = |panel: egui::Panel, width| panel.exact_size(width).resizable(false);
        let rows = panel.inner_margin(egui::Margin::symmetric(theme::SIDE / 2, 10));
        side(egui::Panel::left("river tree"), 176.0)
            .frame(rows)
            .show(ui, |ui| self.tree(ui));
        side(egui::Panel::right("river settings"), 276.0)
            .frame(panel)
            .show(ui, |ui| scroll(ui, |ui| self.settings(ui)));
        meter.done("panels");
        let picture = egui::CentralPanel::default().frame(egui::Frame::NONE);
        let picture = picture.show(ui, |ui| {
            let rect = self.picture(ui);
            meter.done("river");
            crate::meter::corner(ui, meter, rect.min + vec2(12.0, 12.0));
            rect
        });
        let rect = picture.inner;
        (rect.right_bottom() - vec2(16.0, 10.0), toast)
    }

    fn bar(&mut self, ui: &mut egui::Ui) -> Option<Toast> {
        let mut toast = None;
        widget::head(ui, |ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            widget::title(ui, "River");
            ui.add_space(12.0);
            let (shape, name) = match self.playing {
                true => (icon::PAUSE, "Pause"),
                false => (icon::PLAY, "Play"),
            };
            let space = egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::Space);
            let play = ui.add(IconButton::new(shape).edge().says(name));
            if Hint::new(name).keys(space).over(play).clicked() {
                self.playing = !self.playing;
            }
            let reset = ui.add(IconButton::new(icon::RESET).edge().says("Start over"));
            if Hint::new("Start over").over(reset).clicked() {
                *self = Self::new();
            }
            ui.add_space(4.0);
            let ways: Vec<_> = PALETTES
                .iter()
                .enumerate()
                .map(|(i, (name, _))| (i, *name, ""))
                .collect();
            segmented(ui, &mut self.palette, &ways);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let copy = accent(ui, |ui| ui.button(format!("{}  Copy settings", icon::COPY)));
                if copy.clicked() {
                    let says = self.says();
                    ui.ctx().copy_text(says.clone());
                    toast = Some(copied(says));
                }
            });
        });
        toast
    }

    /// The settings as text, which the button copies.
    fn says(&self) -> String {
        format!(
            "wind {:.2}, swell {:.2}, lines {}",
            self.wind, self.water.swell, self.lines
        )
    }

    /// The toast of the button, for the picture of the page.
    pub fn copied(&self) -> Toast {
        copied(self.says())
    }

    /// So many seconds back, for a picture taken after them.
    pub fn rewind(&mut self, seconds: f32) {
        self.water.time -= seconds * self.wind * 2.0;
    }

    fn tree(&mut self, ui: &mut egui::Ui) {
        let row = |name: &str, level, icon, shown: bool| Row {
            icon,
            faint: !shown,
            ..Row::new(name, level)
        };
        let mut rows = vec![
            row("water", 0, icon::DROPLETS, true),
            row("lines", 1, icon::WIND, self.lines_shown),
            row("dots", 1, icon::CIRCLE_DOT, self.dots_shown),
            row("stones", 0, icon::SHAPES, true),
        ];
        let first = rows.len();
        for (i, stone) in self.water.stones.iter().enumerate() {
            rows.push(Row {
                selected: i == self.chosen,
                ..row(stone.name, 1, icon::CIRCLE, stone.shown)
            });
        }
        let mut turned = None;
        let tree = Tree::new("river", &rows).tail(24.0).all_open(true);
        let asked = tree.show(ui, |ui, i| {
            if rows[i].level == 0 {
                return;
            }
            let (shape, colour) = match rows[i].faint {
                true => (icon::EYE_OFF, theme::TEXT),
                false => (icon::EYE, theme::BORDER),
            };
            let eye = IconButton::new(shape).side(20.0).colour(colour);
            if ui.add(eye.says("Shown or hidden")).clicked() {
                turned = Some(i);
            }
        });
        match turned {
            Some(1) => self.lines_shown = !self.lines_shown,
            Some(2) => self.dots_shown = !self.dots_shown,
            Some(i) => {
                let stone = &mut self.water.stones[i - first];
                stone.shown = !stone.shown;
            }
            None => {}
        }
        if let Some(i) = asked.clicked.filter(|i| *i >= first) {
            self.chosen = i - first;
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let group = Sections::new("river").look(section::Look::Card);
        group.show(ui, |list| {
            let says = format!("wind {:.2} · swell {:.2}", self.wind, self.water.swell);
            list.add(Section::new("Water").summary(says).open(), |ui| {
                slider(ui, "Wind", &mut self.wind, 0.0..=1.5);
                slider(ui, "Swell", &mut self.water.swell, 0.0..=0.5);
            });
            let says = format!("{} · {:.1} pt", self.lines, self.width);
            list.add(Section::new("Lines").summary(says).open(), |ui| {
                ui.label("How many");
                theme::slider(ui, egui::Slider::new(&mut self.lines, 12..=140));
                slider(ui, "Width", &mut self.width, 0.5..=4.0);
            });
            let stone = &mut self.water.stones[self.chosen];
            let says = format!("{} · {:.2}", stone.name, stone.radius);
            list.add(Section::new("Stone").summary(says).open(), |ui| {
                slider(ui, "Radius", &mut stone.radius, 0.03..=0.3);
                for (axis, at) in [("Across", &mut stone.at.x), ("Down", &mut stone.at.y)] {
                    let field = egui::DragValue::new(at).speed(0.002).max_decimals(2);
                    value(ui, axis, theme::VALUE, |ui| ui.add(field));
                }
            });
        });
    }

    fn picture(&mut self, ui: &mut egui::Ui) -> Rect {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let unit = rect.height();
        let centre = rect.center();
        let on_screen = move |at: Vec2| centre + at * unit;
        let in_water = move |at: Pos2| (at - centre) / unit;

        // The stone under the pointer is chosen as it is pressed, and follows.
        if (response.drag_started() || response.clicked())
            && let Some(at) = ui.input(|input| input.pointer.press_origin())
            && let Some(i) = self.stone_at(in_water(at))
        {
            self.chosen = i;
        }
        if response.dragged() {
            self.water.stones[self.chosen].at += response.drag_delta() / unit;
        }
        let over = response
            .hover_pos()
            .and_then(|at| self.stone_at(in_water(at)));
        if over.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_gray(7));
        let colours = PALETTES[self.palette].1;
        let half = rect.width() / unit * 0.5;
        for i in 0..self.lines {
            // Past the edges too, where a stone pushes the lines apart.
            let across = (i as f32 + 0.5) / self.lines as f32 * 1.3 - 0.65;
            let line = self.stream(vec2(-half - 0.02, across), half + 0.02);
            if self.lines_shown {
                let water = self.water.clone();
                let beat = i as f32 * 2.4;
                let stroke = PathStroke::new_uv(self.width, move |_, at| {
                    let at = in_water(at);
                    let light = 0.55 + 0.45 * (at.x * 9.0 - water.time * 1.6 + beat).sin();
                    fast(colours, water.at(at).length()).gamma_multiply(0.25 + 0.75 * light)
                });
                let points = line.iter().map(|at| on_screen(*at)).collect();
                painter.add(PathShape::line(points, stroke));
            }
            if self.dots_shown {
                // Each line's dots start apart from its neighbour's.
                let every = 46.0;
                let mut step = (self.water.time * 22.0 + i as f32 * 17.3) % every;
                while (step as usize) < line.len() {
                    let at = line[step as usize];
                    let colour = fast(colours, self.water.at(at).length() + 0.5);
                    painter.circle_filled(on_screen(at), self.width * 1.3, colour);
                    step += every;
                }
            }
        }
        for (i, stone) in self.water.stones.iter().enumerate() {
            if !stone.shown {
                continue;
            }
            let (at, radius) = (on_screen(stone.at), stone.radius * unit);
            painter.circle_filled(at, radius, theme::SURFACE_SUNKEN);
            let edge = match (i == self.chosen, over == Some(i)) {
                (true, _) => Stroke::new(1.5, theme::TEXT),
                (_, true) => Stroke::new(1.0, theme::BORDER),
                _ => Stroke::new(1.0, theme::RAIL),
            };
            painter.circle_stroke(at, radius, edge);
        }
        let foot = Rect::from_min_size(
            pos2(rect.left() + 14.0, rect.bottom() - 46.0),
            vec2(160.0, 20.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(foot), |ui| {
            let frame = egui::Frame::new().fill(theme::SURFACE).corner_radius(4);
            frame.inner_margin(6).show(ui, |ui| {
                ui.horizontal(|ui| {
                    keycap(ui, "Space");
                    ui.weak(if self.playing { "pauses" } else { "plays" });
                });
            });
        });
        rect
    }

    fn stone_at(&self, at: Vec2) -> Option<usize> {
        let stones = self.water.stones.iter();
        stones
            .enumerate()
            .find(|(_, stone)| stone.shown && (at - stone.at).length() < stone.radius)
            .map(|(i, _)| i)
    }

    /// The path of a drop of water, in steps of one length, up to `end`.
    fn stream(&self, start: Vec2, end: f32) -> Vec<Vec2> {
        let mut at = start;
        let mut path = vec![at];
        while at.x < end && path.len() < 400 {
            at += self.water.at(at).normalized() * 0.01;
            path.push(at);
        }
        path
    }
}

fn copied(settings: String) -> Toast {
    Toast::new(Tone::Success, "Settings copied")
        .hint(settings)
        .passes()
}

fn slider(ui: &mut egui::Ui, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.label(name);
    theme::slider(ui, egui::Slider::new(value, range).max_decimals(2));
}

/// The colour of water at `speed`, where the open stream runs at one.
fn fast(colours: [Color32; 3], speed: f32) -> Color32 {
    let t = ((speed - 0.5) / 1.2).clamp(0.0, 1.0) * 2.0;
    if t < 1.0 {
        colours[0].lerp_to_gamma(colours[1], t)
    } else {
        colours[1].lerp_to_gamma(colours[2], t - 1.0)
    }
}
