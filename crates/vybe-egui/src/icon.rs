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

/// Signs with no ground of their own, over a picture: in its ink, with a soft shadow of
/// its paper. On the paper the shadow is not seen, and over what is drawn it sets the
/// sign apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bare {
    pub ink: egui::Color32,
    pub paper: egui::Color32,
    /// Where the shadows go, when something is drawn between the picture and the signs,
    /// such as a veil: a shape [kept](Self::under) before it. The veil falls on the paper
    /// and on the shadows alike.
    pub under: Option<egui::layers::ShapeIdx>,
}

impl Bare {
    /// How far the shadow goes, in points, and in how many steps it fades. A wider one
    /// thickens the sign.
    const SOFT: f32 = 1.0;
    const STEPS: u8 = 3;

    pub fn new(ink: egui::Color32, paper: egui::Color32) -> Self {
        Self {
            ink,
            paper,
            under: None,
        }
    }

    /// Keeps the place of the shadows here, for signs of this layer painted later in the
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
        const TURNS: u8 = 12;
        let quiet = if whole { 1.0 } else { 0.75 };
        let ink = self.paper.lerp_to_gamma(self.ink, quiet);
        let galley = ui
            .painter()
            .layout_no_wrap(sign.to_owned(), font, egui::Color32::PLACEHOLDER);
        let corner = at - galley.mesh_bounds.center().to_vec2();
        let thin = faint(self.paper, 0.12);
        let shadow = Self::steps().flat_map(|far| {
            let galley = galley.clone();
            (0..TURNS).map(move |turn| {
                let turn = f32::from(turn) / f32::from(TURNS) * std::f32::consts::TAU;
                let at = corner + egui::Vec2::angled(turn) * far;
                egui::epaint::TextShape::new(at, galley.clone(), thin).into()
            })
        });
        self.shade(ui, shadow);
        ui.painter().galley(corner, galley, ink);
    }

    /// Paints the square of a sign that is on, whose sign is then in the paper.
    pub fn ground(&self, ui: &egui::Ui, square: egui::Rect, round: egui::CornerRadius) {
        let thin = faint(self.paper, 0.4);
        let shadow = Self::steps().map(|far| {
            let round = egui::epaint::CornerRadiusF32::from(round) + far.into();
            egui::Shape::rect_filled(square.expand(far), round, thin)
        });
        self.shade(ui, shadow);
        ui.painter().rect_filled(square, round, self.ink);
    }

    /// How far from the sign each step of the shadow is.
    fn steps() -> impl Iterator<Item = f32> {
        (1..=Self::STEPS).map(|step| Self::SOFT * f32::from(step) / f32::from(Self::STEPS))
    }

    /// Paints a shadow, in the place kept for it.
    fn shade(&self, ui: &egui::Ui, shadow: impl IntoIterator<Item = egui::Shape>) {
        let Some(under) = self.under else {
            ui.painter().extend(shadow);
            return;
        };
        ui.ctx().graphics_mut(|graphics| {
            let layer = graphics.entry(ui.layer_id());
            layer.mutate_shape(under, |kept| {
                if let egui::Shape::Vec(kept) = &mut kept.shape {
                    kept.extend(shadow);
                }
            });
        });
    }
}

/// A colour let through, to be mixed in light: `gamma_multiply` mixes darker, and a
/// shadow of the paper would show on the paper.
fn faint(colour: egui::Color32, through: f32) -> egui::Color32 {
    let whole = egui::Rgba::from(colour);
    let part = |light: f32| egui::ecolor::gamma_u8_from_linear_f32(light * through);
    let [r, g, b] = [whole.r(), whole.g(), whole.b()].map(part);
    egui::Color32::from_rgba_premultiplied(r, g, b, (through * 255.0).round() as u8)
}

/// Paints an icon with its drawing centred at `at`: a character's own box has
/// the room of a line of text around it, more on one side than on the other.
pub fn paint(ui: &egui::Ui, at: egui::Pos2, icon: &str, size: f32, colour: egui::Color32) {
    let font = egui::FontId::proportional(size);
    let galley = ui.painter().layout_no_wrap(icon.to_owned(), font, colour);
    let corner = at - galley.mesh_bounds.center().to_vec2();
    ui.painter().galley(corner, galley, colour);
}
