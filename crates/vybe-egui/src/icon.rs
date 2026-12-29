//! Icons, as characters of the Lucide font the theme embeds (ISC licence,
//! in `fonts/`): an icon is text, so it goes wherever a label goes.
//!
//! The font holds every Lucide icon (lucide.dev); this names the ones in
//! use. The `Icons` page of the gallery shows them all, and a click there
//! copies the line that names one here.

/// The font itself.
pub const FONT: &[u8] = include_bytes!("../fonts/Lucide.ttf");

macro_rules! icons {
    ($($name:ident = $character:literal;)*) => {
        $(pub const $name: &str = $character;)*

        /// Every icon named here, with its name, for a page that shows them.
        pub const ALL: &[(&str, &str)] = &[$((stringify!($name), $character)),*];
    };
}

icons! {
    CHECK = "\u{e06c}";
    CIRCLE_CHECK = "\u{e07c}";
    CHEVRON_RIGHT = "\u{e06f}";
    CHEVRON_DOWN = "\u{e06d}";
    CHEVRON_UP = "\u{e070}";
    COPY = "\u{e09e}";
    WARNING = "\u{e193}";
    ERROR = "\u{e084}";
    INFO = "\u{e0f9}";
    VOLUME = "\u{e1ab}";
    VOLUME_OFF = "\u{e1ac}";
    MAXIMIZE = "\u{e112}";
    MINIMIZE = "\u{e11a}";
    WAVE = "\u{e55b}";
    WAVES = "\u{e283}";
    BARS = "\u{e068}";
    LANES = "\u{e624}";
    ANGLE = "\u{e4ed}";
    AXES = "\u{e2fe}";
    GLOBE = "\u{e0e8}";
    EYE = "\u{e0ba}";
    EYE_OFF = "\u{e0bb}";
    LOCK = "\u{e10b}";
    LOCK_OPEN = "\u{e10c}";
    MAGNET = "\u{e2b5}";
    MENU = "\u{e115}";
    HELP = "\u{e082}";
    SEARCH = "\u{e151}";
    X = "\u{e1b2}";
    FILE_PLUS = "\u{e0c9}";
    FOLDER_OPEN = "\u{e247}";
    PLUS = "\u{e13d}";
    SAVE = "\u{e14d}";
    REDO = "\u{e143}";
    UNDO = "\u{e19b}";
    RESET = "\u{e148}";
    TRASH = "\u{e18e}";
    RECTANGLE = "\u{e376}";
    GAUGE = "\u{e1bf}";
    PHONE = "\u{e163}";
    BOX = "\u{e061}";
    FLOOR = "\u{e167}";
    WALL = "\u{e581}";
    SHAPES = "\u{e4b3}";
    PERSON = "\u{e19f}";
    PROJECTOR = "\u{e4af}";
    CROSSHAIR = "\u{e0ac}";
    SUN = "\u{e178}";
    TAPE = "\u{e662}";
    PULL = "\u{e45a}";
    RULER = "\u{e14b}";
    MOVE = "\u{e2e5}";
    SCALE = "\u{e2eb}";
    TURN = "\u{e2ea}";
    PLAY = "\u{e13c}";
    PAUSE = "\u{e12e}";
    SKIP = "\u{e160}";
    CIRCLE = "\u{e076}";
    CIRCLE_DOT = "\u{e345}";
    DROPLETS = "\u{e0b5}";
    WIND = "\u{e1b0}";
}

/// Signs with no ground of their own, over a picture: in its ink, with a line of its
/// paper around them. On the paper the line is not seen, and over what is drawn it cuts
/// the sign out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bare {
    pub ink: egui::Color32,
    pub paper: egui::Color32,
    /// How wide the line of paper is, in points: 0 for none, over a flat ground.
    pub line: f32,
    /// Where the lines of paper go, when something is drawn between the picture and the
    /// signs, such as a veil: a shape [kept](Self::under) before it. The veil falls on
    /// the paper and on the lines alike.
    pub under: Option<egui::layers::ShapeIdx>,
}

impl Bare {
    /// The line that cuts a sign out of what is drawn under it.
    pub const LINE: f32 = 1.0;

    pub fn new(ink: egui::Color32, paper: egui::Color32) -> Self {
        Self {
            ink,
            paper,
            line: Self::LINE,
            under: None,
        }
    }

    /// Keeps the place of the lines here, for signs of this layer painted later in the
    /// frame.
    pub fn under(mut self, ui: &egui::Ui) -> Self {
        self.under = Some(ui.painter().add(egui::Shape::Vec(Vec::new())));
        self
    }

    /// Paints an icon or a few words centred at `at`, quiet or whole.
    pub fn paint(
        &self,
        ui: &egui::Ui,
        at: egui::Pos2,
        font: egui::FontId,
        sign: &str,
        whole: bool,
    ) {
        let quiet = if whole { 1.0 } else { 0.75 };
        let ink = self.paper.lerp_to_gamma(self.ink, quiet);
        let galley = ui
            .painter()
            .layout_no_wrap(sign.to_owned(), font, egui::Color32::PLACEHOLDER);
        let corner = at - galley.mesh_bounds.center().to_vec2();
        let copies = if self.line > 0.0 { 16 } else { 0 };
        let lines = (0..copies).map(|step| {
            let turn = egui::Vec2::angled(step as f32 / copies as f32 * std::f32::consts::TAU);
            let at = corner + turn * self.line;
            egui::epaint::TextShape::new(at, galley.clone(), self.paper).into()
        });
        self.cut(ui, lines);
        ui.painter().galley(corner, galley, ink);
    }

    /// Paints the square of a sign that is on, whose sign is then in the paper.
    pub fn ground(&self, ui: &egui::Ui, square: egui::Rect, round: egui::CornerRadius) {
        if self.line > 0.0 {
            let around = egui::StrokeKind::Outside;
            let line = egui::Stroke::new(self.line, self.paper);
            let line = egui::epaint::RectShape::stroke(square, round, line, around);
            self.cut(ui, [line.into()]);
        }
        ui.painter().rect_filled(square, round, self.ink);
    }

    /// Paints what cuts a sign out of the picture, in the place kept for it.
    fn cut(&self, ui: &egui::Ui, lines: impl IntoIterator<Item = egui::Shape>) {
        let Some(under) = self.under else {
            ui.painter().extend(lines);
            return;
        };
        ui.ctx().graphics_mut(|graphics| {
            let layer = graphics.entry(ui.layer_id());
            layer.mutate_shape(under, |kept| {
                if let egui::Shape::Vec(kept) = &mut kept.shape {
                    kept.extend(lines);
                }
            });
        });
    }
}

/// Paints an icon with its drawing centred at `at`: a character's own box has
/// the room of a line of text around it, more on one side than on the other.
pub fn paint(ui: &egui::Ui, at: egui::Pos2, icon: &str, size: f32, colour: egui::Color32) {
    let font = egui::FontId::proportional(size);
    let galley = ui.painter().layout_no_wrap(icon.to_owned(), font, colour);
    let corner = at - galley.mesh_bounds.center().to_vec2();
    ui.painter().galley(corner, galley, colour);
}
