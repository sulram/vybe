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

/// Paints an icon with its drawing centred at `at`: a character's own box has
/// the room of a line of text around it, more on one side than on the other.
pub fn paint(ui: &egui::Ui, at: egui::Pos2, icon: &str, size: f32, colour: egui::Color32) {
    let font = egui::FontId::proportional(size);
    let galley = ui.painter().layout_no_wrap(icon.to_owned(), font, colour);
    let corner = at - galley.mesh_bounds.center().to_vec2();
    ui.painter().galley(corner, galley, colour);
}
