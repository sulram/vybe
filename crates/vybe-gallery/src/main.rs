//! The design system on screen: every colour, letter, icon and control the
//! crate gives, live, drawn by the crate itself.
//!
//! - `cargo run -p vybe-gallery` opens the window, and `-- cycle` after it
//!   opens it at a page.
//! - `vybe run --web -p vybe-gallery` opens it in a browser, each page at an
//!   address of its own: `#cycle`, or `#showcase?palette=ember&wind=1.2`.
//! - `cargo run -p vybe-gallery -- --png <folder>` writes a picture of each
//!   page, to compare before and after a change of the theme.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use vybe_core::{target::Capture, wgpu};
use vybe_egui::chips::{Chip, Chips};
use vybe_egui::cycle::{Count, Cycle};
use vybe_egui::floating::{self, Floating};
use vybe_egui::gizmo::{Place, Placer};
use vybe_egui::meter::Meter;
use vybe_egui::row::{cells, row, row_with, value};
use vybe_egui::ruler::Ruler;
use vybe_egui::section::{self, Section, Sections};
use vybe_egui::select::select;
use vybe_egui::text_area::TextArea;
use vybe_egui::toast::{self, Toast, Tone};
use vybe_egui::tree::{Row, Side, Tree};
use vybe_egui::widget::{
    self, Hint, IconButton, Look, Switch, accent, choice, choose, scroll, scroll_gliding,
    segmented, segmented_wide, text_field,
};
use vybe_egui::{Panel, egui, icon, keys, theme};

mod audio;
mod showcase;
use audio::Audio;
use showcase::Showcase;

const SIZE: [f32; 2] = [1200.0, 760.0];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Showcase,
    Controls,
    Keys,
    Switches,
    Audio,
    Ruler,
    Widths,
    Sections,
    Cycle,
    Scroll,
    Meter,
    Tree,
    Chips,
    Toasts,
    Windows,
    Gizmo,
    Colours,
    Letters,
    Icons,
}

const PAGES: [(Page, &str); 19] = [
    (Page::Showcase, "Showcase"),
    (Page::Controls, "Controls"),
    (Page::Keys, "Keys"),
    (Page::Switches, "Switches"),
    (Page::Audio, "Audio"),
    (Page::Ruler, "Ruler"),
    (Page::Widths, "Widths"),
    (Page::Sections, "Sections"),
    (Page::Cycle, "Cycle"),
    (Page::Scroll, "Scroll"),
    (Page::Meter, "Meter"),
    (Page::Tree, "Tree"),
    (Page::Chips, "Chips"),
    (Page::Toasts, "Toasts"),
    (Page::Windows, "Windows"),
    (Page::Gizmo, "Gizmo"),
    (Page::Colours, "Colours"),
    (Page::Letters, "Letters"),
    (Page::Icons, "Icons"),
];

impl Page {
    /// The page of an address, whatever follows its `?`; the first page where
    /// there is none of that name.
    fn at(address: &str) -> Self {
        let name = address.split('?').next().unwrap_or_default();
        let named = PAGES
            .iter()
            .find(|(_, page)| page.eq_ignore_ascii_case(name));
        named.map_or(PAGES[0].0, |(page, _)| *page)
    }

    fn address(self) -> String {
        let named = PAGES.iter().find(|(page, _)| *page == self);
        named.map_or_else(String::new, |(_, name)| name.to_lowercase())
    }
}

struct Gallery {
    page: Page,
    /// The address last read or written.
    at: Option<String>,
    showcase: Showcase,
    audio: Audio,
    /// Of its own page, with the parts in sight, and of the showcase.
    meter: Meter,
    river: Meter,
    enabled: bool,
    name: String,
    number: f64,
    amount: f32,
    choice: usize,
    look: usize,
    ticked: [bool; 2],
    hidden: bool,
    locked: bool,
    magnet: bool,
    filter: String,
    size: f32,
    chosen: Icon,
    used: Vec<Icon>,
    lucide: Vec<Icon>,
    width: f32,
    place: [f64; 3],
    turn: [f64; 3],
    /// The angles of the `Ruler` page, the inertia of the first and the step of the second.
    angles: [f64; 2],
    inertia: f32,
    step: u32,
    lumens: f64,
    one: bool,
    face: usize,
    side: usize,
    weave: usize,
    cloth: [f64; 4],
    steps: [f64; 3],
    rows: Vec<Row>,
    chips: Vec<Chip>,
    toasts: Vec<Toast>,
    far: f64,
    note: String,
    placer: Placer,
    /// Where the square of the `Gizmo` page is, from the middle, and its scale.
    placed: (egui::Vec2, f32),
    said: usize,
    second: Arc<Mutex<Second>>,
    help: bool,
    /// Seconds the button of the `Cycle` page put the clock ahead.
    skipped: f32,
}

/// The sheet of a small program that shows a scene.
const CAMERA: keys::Group = (
    "Camera",
    &[
        ("Orbit", "drag", "Around the middle of the picture."),
        ("Slide", "right drag / [Shift] drag", "Over a handle too."),
        ("Zoom", "scroll", "Nearer and further."),
        ("Go to the selected", "[F]", "As near as shows it whole."),
    ],
);
const EDIT: keys::Group = (
    "Edit",
    &[
        ("Select nothing", "[Esc]", "With no drag to give up."),
        (
            "Duplicate",
            "[Cmd][D]",
            "The copy is then the one selected.",
        ),
        (
            "Turn a step",
            "[Alt][←][→]",
            "A step is the snap's, or a degree with the snap off.",
        ),
        ("Undo", "[Cmd][Z]", "The last change."),
        ("Redo", "[Shift][Cmd][Z]", "What was undone."),
    ],
);

/// What the second window shows and changes, held by both windows.
#[derive(Default)]
struct Second {
    /// The window of the system.
    open: bool,
    /// The panel over the page.
    panel: bool,
    ticked: bool,
    amount: f32,
}

impl Gallery {
    fn new() -> Self {
        let used = used();
        let mut meter = Meter::default();
        (meter.on, meter.open) = (true, true);
        let mut river = Meter::default();
        river.on = true;
        Self {
            page: Page::Showcase,
            at: None,
            showcase: Showcase::new(),
            audio: Audio::new(),
            meter,
            river,
            enabled: true,
            name: "left".to_string(),
            number: -3.268,
            amount: 0.12,
            choice: 0,
            look: 0,
            far: 24.0,
            note: "Pull the corner to make it taller. A double click there puts it back. Text taller than the box scrolls inside it, and the bar ends over the corner."
                .into(),
            placer: Placer::default(),
            placed: (egui::Vec2::ZERO, 1.0),
            ticked: [false, true],
            hidden: false,
            locked: true,
            magnet: true,
            filter: String::new(),
            size: 24.0,
            chosen: used
                .iter()
                .find(|icon| icon.name == "EYE")
                .unwrap_or(&used[0])
                .clone(),
            used,
            lucide: lucide(),
            width: 324.0,
            place: [-3.268, 3.549, 3.016],
            turn: [0.0, -45.0, -180.0],
            angles: [222.0, 45.0],
            inertia: 0.5,
            step: 15,
            lumens: 4200.0,
            one: false,
            face: 2,
            side: 0,
            weave: 1,
            cloth: [16.0, 0.35, 0.62, 0.65],
            steps: [3.0, 2.0, 3.0],
            rows: rows(),
            chips: (0..9).map(chip).collect(),
            toasts: Vec::new(),
            said: 0,
            second: Arc::default(),
            help: false,
            skipped: 0.0,
        }
    }

    /// The interface at the address the person is at, which follows the page they
    /// choose and what they set on the showcase. Each is a step, taken as a control
    /// is let go, so the browser's back undoes the last one.
    fn at_address(&mut self, ui: &mut egui::Ui) {
        let now = vybe_window::address();
        if self.at.as_ref() != Some(&now) {
            self.page = Page::at(&now);
            if self.page == Page::Showcase {
                self.showcase.read(vybe_window::params(&now));
                // As the gallery writes it, and no step: back would end up here.
                vybe_window::restate(&self.address());
            }
            self.at = Some(vybe_window::address());
        }
        let asked = self.page;
        self.ui(ui);
        let set = self.page == Page::Showcase
            && !ui.input(|input| input.pointer.any_down())
            && self.at != Some(self.address());
        if self.page != asked || set {
            vybe_window::go_to(&self.address());
            self.at = Some(vybe_window::address());
        }
    }

    fn address(&self) -> String {
        let said = match self.page {
            Page::Showcase => self.showcase.params(),
            _ => String::new(),
        };
        let mark = if said.is_empty() { "" } else { "?" };
        format!("{}{mark}{said}", self.page.address())
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Meter => self.meter.begin(),
            Page::Showcase => self.river.begin(),
            _ => {}
        }
        let margin = |x| egui::Margin::symmetric(x, 0);
        let side = egui::Frame::side_top_panel(ui.style()).inner_margin(margin(theme::SIDE / 2));
        let page = egui::Frame::central_panel(ui.style()).inner_margin(margin(theme::SIDE));
        egui::Panel::left("pages")
            .frame(side)
            .default_size(150.0)
            .show(ui, |ui| {
                widget::head(ui, |ui| {
                    ui.add_space(f32::from(theme::SIDE / 2));
                    widget::title(ui, "vybe-egui");
                });
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    for (page, name) in PAGES {
                        if choice(ui, self.page == page, name).clicked() {
                            self.page = page;
                        }
                    }
                });
            });
        // The showcase is a program of its own, up to the edges.
        if self.page == Page::Showcase {
            let frame = egui::Frame::NONE;
            let central = egui::CentralPanel::default().frame(frame);
            let shown = central.show(ui, |ui| self.showcase.show(ui, &mut self.river));
            let (corner, toast) = shown.inner;
            self.toasts.extend(toast);
            self.show_toasts(ui.ctx(), corner, 290.0);
            return;
        }
        let central = egui::CentralPanel::default().frame(page);
        central.show(ui, |ui| {
            // The icons keep their controls in sight and scroll under them.
            if self.page == Page::Icons {
                self.icons(ui);
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| match self.page {
                        Page::Controls => self.controls(ui),
                        Page::Keys => self.keys(ui),
                        Page::Switches => self.switches(ui),
                        Page::Audio => {
                            title(
                                ui,
                                "Audio",
                                "The face of an instrument. A knob turns up as it is dragged up or to the right.",
                            );
                            self.audio.show(ui);
                        }
                        Page::Ruler => self.ruler(ui),
                        Page::Widths => self.widths(ui),
                        Page::Sections => self.sections(ui),
                        Page::Cycle => self.cycle(ui),
                        Page::Scroll => self.scroll(ui),
                        Page::Meter => self.meter(ui),
                        Page::Tree => self.tree(ui),
                        Page::Chips => self.chips(ui),
                        Page::Toasts => self.toasts(ui),
                        Page::Windows => self.windows(ui),
                        Page::Gizmo => self.gizmo(ui),
                        Page::Colours => colours(ui),
                        Page::Letters => letters(ui),
                        Page::Showcase | Page::Icons => {}
                    });
            }
            self.second(ui.ctx());
            // Over every page, as over a program's window.
            let corner = ui.max_rect().right_bottom() - egui::vec2(8.0, 4.0);
            self.show_toasts(ui.ctx(), corner, 360.0);
        });
    }

    fn show_toasts(&mut self, ctx: &egui::Context, corner: egui::Pos2, width: f32) {
        let gone = toast::show(ctx, corner, width, &self.toasts).gone;
        for i in gone.into_iter().rev() {
            self.toasts.remove(i);
        }
    }

    fn sections(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Sections",
            "The whole head opens and closes; with Option, all of them. A summary says what is set inside a closed one.",
        );
        ui.checkbox(&mut self.one, "one at a time");
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            for (name, look, summary) in [
                ("Look::Line", section::Look::Line, false),
                ("Look::Line, summary", section::Look::Line, true),
                ("Look::Card, summary", section::Look::Card, true),
            ] {
                let size = egui::vec2(244.0, 0.0);
                let down = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(size, down, |ui| {
                    ui.monospace(name);
                    let frame = egui::Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
                        .inner_margin(12);
                    frame.show(ui, |ui| {
                        ui.set_width(size.x - 26.0);
                        self.settings(ui, name, look, summary);
                    });
                });
            }
        });
    }

    fn gizmo(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Gizmo",
            "Drag the middle or an arrow to move the square, and the ring to scale it.",
        );
        let size = egui::vec2(ui.available_width(), 480.0);
        let (room, canvas) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let painter = ui.painter_at(room);
        painter.rect_filled(room, 6.0, theme::SURFACE_SUNKEN);
        const HALF: f32 = 80.0;
        let mut place = Place {
            at: room.center() + self.placed.0,
            scale: self.placed.1,
        };
        let square = egui::Vec2::splat(2.0 * HALF * place.scale);
        let square = egui::Rect::from_center_size(place.at, square);
        painter.rect_filled(square, 4.0, theme::SURFACE_ACTIVE);
        let radius = HALF * std::f32::consts::SQRT_2;
        self.placer.show(ui, &canvas, &mut place, radius);
        self.placed = (place.at - room.center(), place.scale);
    }

    fn cycle(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Cycle",
            "What takes turns. Each sector is as long as its time; the one that runs fills up.",
        );
        let time = ui.input(|input| input.time) as f32 + self.skipped;
        ui.ctx().request_repaint_after(Duration::from_millis(33));

        let show = [("Playing", 20.0), ("Silent", 40.0)];
        let show = Cycle::new(&show).at(time + 12.0);
        let breath = [("In", 4.0), ("Hold", 7.0), ("Out", 8.0), ("Rest", 3.0)];
        let breath = Cycle::new(&breath).at(time + 6.0);
        ui.monospace("Cycle::bar");
        ui.weak("A line of a panel. The pointer over a sector reads its time and its share.");
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.set_max_width(420.0);
            row(ui, "two", |ui| {
                show.bar_with(ui, |ui| {
                    let side = ui.spacing().interact_size.y;
                    let count = ui.available_width() - side - ui.spacing().item_spacing.x;
                    ui.add_sized([count, side], egui::Label::new(show.reads()));
                    let skip = ui.add(IconButton::new(icon::SKIP).edge().says("Skip"));
                    if (Hint::new("Skip")
                        .more("The next one starts now.")
                        .over(skip))
                    .clicked()
                    {
                        self.skipped += show.left();
                    }
                });
            });
            row(ui, "four", |ui| breath.bar(ui));
            row(ui, "at rest", |ui| {
                Cycle::new(&[("Playing", 20.0), ("Silent", 40.0)]).bar(ui)
            });
        });
        ui.add_space(20.0);

        ui.monospace("Cycle::ring");
        ui.weak("A dial, for a card or a screen read from afar. Its count is the time left, or a percent.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            show.ring(ui, 120.0);
            breath.ring(ui, 120.0);
            breath.count(Count::Percent).ring(ui, 72.0);
            breath.ring(ui, 24.0);
        });
        ui.add_space(20.0);

        ui.monospace("Section::clock");
        ui.weak("On the head of a section, read while it is closed.");
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.set_max_width(420.0);
            Sections::new("clocks").show(ui, |list| {
                list.add(Section::new("Music").clock(show), |ui| show.bar(ui));
                list.add(Section::new("Breath").clock(breath), |ui| breath.bar(ui));
            });
        });
    }

    fn meter(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Meter",
            "The pictures of a second: a late one is a dent in the line. A click opens the parts.",
        );
        self.meter.done("page");
        meter(ui, &mut self.meter, ui.next_widget_position());
        self.meter.done("meter");
    }

    fn scroll(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Scroll",
            "A panel shorter than what it holds. Scroll each, and put the pointer on each bar.",
        );
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 32.0;
            for (name, what, which) in [
                (
                    "egui::ScrollArea",
                    "The bar covers the edge of the cards.",
                    0,
                ),
                (
                    "widget::scroll",
                    "The bar runs in the margin, beside the cards.",
                    1,
                ),
                (
                    "widget::scroll_gliding",
                    "The same, and a finger throws it.",
                    2,
                ),
            ] {
                let down = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(egui::vec2(300.0, 0.0), down, |ui| {
                    ui.monospace(name);
                    ui.weak(what);
                    ui.add_space(4.0);
                    let size = egui::vec2(300.0, 340.0);
                    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    let edge = egui::Stroke::new(1.0, theme::BORDER_SUBTLE);
                    ui.painter()
                        .rect_stroke(rect, 0.0, edge, egui::StrokeKind::Outside);
                    // As a panel of a program: a margin, and nothing past it.
                    let within = egui::UiBuilder::new()
                        .id_salt(name)
                        .max_rect(rect.shrink2(egui::vec2(10.0, 0.0)));
                    ui.scope_builder(within, |ui| {
                        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                        let cards = |ui: &mut egui::Ui| {
                            ui.add_space(10.0);
                            self.settings(ui, name, section::Look::Card, true);
                            ui.add_space(10.0);
                        };
                        if which == 1 {
                            scroll(ui, cards);
                        } else if which == 2 {
                            scroll_gliding(ui, cards);
                        } else {
                            // In sight without the pointer, to compare.
                            let look = &mut ui.spacing_mut().scroll;
                            look.dormant_handle_opacity = look.active_handle_opacity;
                            egui::ScrollArea::vertical()
                                .auto_shrink(false)
                                .show(ui, cards);
                        }
                    });
                });
            }
        });
    }

    /// The settings of a woven picture, in three sections.
    fn settings(&mut self, ui: &mut egui::Ui, id: &str, look: section::Look, summary: bool) {
        const WEAVES: [&str; 3] = ["Chequered", "Diagonal", "Herringbone"];
        let head = |name, says: String| {
            let head = Section::new(name);
            if summary { head.summary(says) } else { head }
        };
        let group = Sections::new(id).look(look).one(self.one);
        group.show(ui, |list| {
            let says = format!("{} · {}", self.face + 1, ["A", "B"][self.side]);
            list.add(head("Face", says).open(), |ui| {
                let faces = [(0, "1", ""), (1, "2", ""), (2, "3", ""), (3, "4", "")];
                segmented_wide(ui, &mut self.face, &faces);
                let sides = [(0, "A", "The front"), (1, "B", "The lining")];
                segmented_wide(ui, &mut self.side, &sides);
                ui.weak("Work and city");
            });
            let says = format!("{} · {:.0} strips", WEAVES[self.weave], self.cloth[0]);
            list.add(head("Cloth", says).open(), |ui| {
                value(ui, "Weave", 120.0, |ui| {
                    egui::ComboBox::from_id_salt("weave")
                        .selected_text(WEAVES[self.weave])
                        .show_ui(ui, |ui| {
                            for (i, weave) in WEAVES.into_iter().enumerate() {
                                choose(ui, &mut self.weave, i, weave);
                            }
                        });
                });
                let names = ["Strips", "Uneven widths", "Relief", "Shadow"];
                for (i, name) in names.into_iter().enumerate() {
                    let field = egui::DragValue::new(&mut self.cloth[i]);
                    let field = match i {
                        0 => field.speed(0.1).max_decimals(0),
                        _ => field.speed(0.01).max_decimals(2),
                    };
                    value(ui, name, theme::VALUE, |ui| ui.add(field));
                }
            });
            let says = format!("{:.0} s", self.steps.iter().sum::<f64>());
            list.add(head("Passage", says), |ui| {
                for (i, name) in ["One picture", "Weaving", "Half and half"]
                    .into_iter()
                    .enumerate()
                {
                    let field = egui::DragValue::new(&mut self.steps[i]);
                    let field = field.speed(0.05).max_decimals(1).suffix(" s");
                    value(ui, name, theme::VALUE, |ui| ui.add(field));
                }
            });
        });
    }

    fn keys(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Keys",
            "What the keys and the mouse of a program do, in one sheet. Cmd and Alt are written as the keyboards of the system write them.",
        );
        if ui.button("Open it in its window").clicked() {
            self.help = true;
        }
        keys::help(ui.ctx(), "Controls", &[&[CAMERA], &[EDIT]], &mut self.help);
        ui.add_space(18.0);
        ui.strong("Drawn in place");
        ui.add_space(8.0);
        let width = ui.available_width().min(362.0);
        let read = ui
            .scope(|ui| {
                ui.set_max_width(width);
                keys::sheet(ui, &[CAMERA, EDIT])
            })
            .inner;
        ui.weak(read.unwrap_or("Point at a line to read more."));
    }

    fn windows(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // A page of a browser is one window, and opens no other.
        let one = ctx.embed_viewports();
        let says = match one {
            true => {
                "The same contents, in the page and in a panel over it. What one changes, the other shows."
            }
            false => {
                "The same contents, in a panel over this window or in a window of the system, which goes to another screen. What one changes, the other shows."
            }
        };
        title(ui, "Windows", says);
        ui.horizontal(|ui| {
            let mut second = self.second.lock().unwrap();
            if ui.button("Open inside this one").clicked() {
                second.panel = true;
            }
            if !one && ui.button("Open in its own window").clicked() {
                if second.open {
                    let id = egui::ViewportId::from_hash_of("second");
                    ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
                }
                second.open = true;
            }
        });
        ui.add_space(12.0);
        ui.strong("Over a picture");
        ui.weak("`floating::over`: the same buttons read the same over anything.");
        ui.horizontal(|ui| {
            // Both rooms first: what is put in one moves where the next would go.
            let rooms = [
                ("over black", egui::Color32::BLACK),
                ("over white", egui::Color32::WHITE),
            ]
            .map(|(name, paper)| {
                let size = egui::vec2(140.0, 64.0);
                let (room, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                (name, paper, room)
            });
            for (name, paper, room) in rooms {
                ui.painter().rect_filled(room, 4.0, paper);
                let place = egui::Rect::from_center_size(room.center(), egui::vec2(66.0, 32.0));
                floating::over(ui, name, place, |ui| {
                    let row = egui::UiBuilder::new().max_rect(place.shrink(5.0));
                    let row = row.layout(egui::Layout::left_to_right(egui::Align::Center));
                    ui.scope_builder(row, |ui| {
                        let _ = ui.add(IconButton::new(icon::LOCK).says("Lock"));
                        let _ = ui.add(IconButton::new(icon::MAXIMIZE).says("Hide the controls"));
                    });
                });
            }
        });
        ui.weak("`IconButton::bare`: no ground, in the colours of the picture, on its paper and over what is drawn.");
        ui.horizontal(|ui| {
            let orange = egui::Color32::from_rgb(218, 78, 48);
            let pairs = [
                (egui::Color32::BLACK, egui::Color32::WHITE),
                (egui::Color32::WHITE, egui::Color32::BLACK),
                (orange, egui::Color32::WHITE),
            ];
            for (paper, ink) in pairs {
                let (room, _) =
                    ui.allocate_exact_size(egui::vec2(140.0, 64.0), egui::Sense::hover());
                let painter = ui.painter_at(room);
                painter.rect_filled(room, 4.0, paper);
                painter.circle_filled(room.center() + egui::vec2(34.0, 30.0), 44.0, ink);
                let bare = icon::Bare {
                    ink,
                    paper,
                    under: None,
                };
                for (i, sign) in [icon::LOCK, icon::CROSSHAIR, icon::MAXIMIZE]
                    .iter()
                    .enumerate()
                {
                    let at = room.center() + egui::vec2(44.0 * (i as f32 - 1.0), 0.0);
                    let place = egui::Rect::from_center_size(at, egui::Vec2::splat(44.0));
                    let button = IconButton::new(sign).side(44.0).bare(bare).says("A sign");
                    ui.put(place, button);
                }
            }
        });
        ui.add_space(12.0);
        ui.strong("What both hold");
        shared(ui, &mut self.second.lock().unwrap());
    }

    /// The panel and the second window, on every page: each is there while it is
    /// shown.
    fn second(&self, ctx: &egui::Context) {
        {
            let mut second = self.second.lock().unwrap();
            let mut panel = second.panel;
            let floating = Floating::new("A second window").at([420.0, 240.0]);
            let floating = floating.width(352.0).open(&mut panel);
            floating.show(ctx, |ui| shared(ui, &mut second));
            second.panel = panel;
            if !second.open {
                return;
            }
        }
        let id = egui::ViewportId::from_hash_of("second");
        let builder = egui::ViewportBuilder::default()
            .with_title("A second window")
            .with_inner_size([360.0, 160.0]);
        let second = self.second.clone();
        ctx.show_viewport_deferred(id, builder, move |ui, _| {
            let mut second = second.lock().unwrap();
            egui::CentralPanel::default().show(ui, |ui| contents(ui, &mut second));
            if ui.input(|input| input.viewport().close_requested()) {
                second.open = false;
            }
            // The first window shows what this one changes.
            if ui.input(|input| !input.events.is_empty()) || !second.open {
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
            }
        });
        // And this one, what the first does.
        if ctx.input(|input| !input.events.is_empty()) {
            ctx.request_repaint_of(id);
        }
    }

    fn tree(&mut self, ui: &mut egui::Ui) {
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

    fn chips(&mut self, ui: &mut egui::Ui) {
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

    fn ruler(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Ruler",
            "An angle on a tape without an end. Drag it, throw it, or type: 450 is 90.",
        );
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            let [free, stiff] = &mut self.angles;
            card(ui, "Free", *free, |ui| {
                Ruler::new("Angle", free).inertia(self.inertia).show(ui);
                ui.add_space(8.0);
                let compact = Ruler::new("Compact", free).inertia(self.inertia);
                compact.compact().show(ui);
                ui.add_space(8.0);
                widget::named(ui, "Inertia", &mut self.inertia, 0.5);
                let inertia = egui::Slider::new(&mut self.inertia, 0.0..=5.0);
                theme::slider(ui, inertia.fixed_decimals(1).suffix(" s"));
            });
            card(ui, "By steps", *stiff, |ui| {
                Ruler::new("Angle", stiff)
                    .step(f64::from(self.step))
                    .show(ui);
                ui.add_space(8.0);
                let compact = Ruler::new("Compact", stiff).step(f64::from(self.step));
                compact.compact().show(ui);
                ui.add_space(8.0);
                ui.label("Step");
                let ways = [(5, "5°", ""), (15, "15°", ""), (45, "45°", "")];
                segmented_wide(ui, &mut self.step, &ways);
            });
        });
    }

    fn widths(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Widths",
            "A panel arranges its rows by the width it has. Drag the slider, or the right edge of the first panel.",
        );
        ui.horizontal(|ui| {
            for (width, what) in [
                (180.0, "one field a line"),
                (240.0, "label over"),
                (324.0, "label beside"),
                (446.0, "wide"),
            ] {
                if ui.button(format!("{width} · {what}")).clicked() {
                    self.width = width;
                }
            }
        });
        ui.scope(|ui| {
            ui.set_max_width(446.0);
            theme::slider(
                ui,
                egui::Slider::new(&mut self.width, 160.0..=446.0)
                    .fixed_decimals(0)
                    .suffix(" pt"),
            );
        });
        ui.add_space(8.0);
        let width = self.width;
        let shown = self.panel(ui, "dragged", width);
        let edge = egui::Rect::from_min_max(
            shown.right_top() - egui::vec2(4.0, 0.0),
            shown.right_bottom() + egui::vec2(4.0, 0.0),
        );
        let edge = ui
            .interact(edge, ui.id().with("edge"), egui::Sense::drag())
            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
        if edge.dragged() {
            self.width = (self.width + edge.drag_delta().x).clamp(160.0, 446.0);
        }
        ui.add_space(16.0);
        ui.strong("Three widths at once");
        ui.horizontal_top(|ui| {
            for width in [180.0, 240.0, 300.0] {
                self.panel(ui, "still", width);
            }
        });
    }

    /// A panel of a program, `width` wide; where it was drawn.
    fn panel(&mut self, ui: &mut egui::Ui, id: &str, width: f32) -> egui::Rect {
        let frame = egui::Frame::new()
            .fill(theme::SURFACE_RAISED)
            .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
            .corner_radius(6)
            .inner_margin(8);
        ui.push_id((id, width as u32), |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    frame.show(ui, |ui| {
                        ui.set_width(width - 18.0);
                        self.rows(ui);
                    })
                },
            )
            .inner
            .response
            .rect
        })
        .inner
    }

    fn rows(&mut self, ui: &mut egui::Ui) {
        let axis = ["x ", "y ", "z "];
        row(ui, "pos", |ui| {
            cells(ui, 3, 60.0, |ui, i| {
                ui.add(
                    egui::DragValue::new(&mut self.place[i])
                        .prefix(axis[i])
                        .speed(0.02)
                        .max_decimals(3),
                );
            });
        });
        let mut reset = false;
        row_with(
            ui,
            |ui| {
                ui.label("rot");
                reset = ui
                    .add(egui::Button::new(icon::RESET).frame(false))
                    .on_hover_text("No turn")
                    .clicked();
            },
            |ui| {
                cells(ui, 3, 60.0, |ui, i| {
                    ui.add(
                        egui::DragValue::new(&mut self.turn[i])
                            .prefix(axis[i])
                            .max_decimals(1),
                    );
                });
            },
        );
        if reset {
            self.turn = [0.0; 3];
        }
        row(ui, "lumens", |ui| {
            cells(ui, 1, 0.0, |ui, _| {
                ui.add(egui::DragValue::new(&mut self.lumens).speed(50.0));
            });
        });
        row(ui, "content", |ui| {
            egui::ComboBox::from_id_salt("content")
                .selected_text("syphon:TouchDesigner/s1")
                .width(ui.available_width())
                .truncate()
                .show_ui(ui, |ui| ui.weak("drop a file on the window to add one"));
        });
        row(ui, "flip", |ui| {
            for (i, name) in ["horizontal", "ceiling"].into_iter().enumerate() {
                ui.checkbox(&mut self.ticked[i], name);
            }
        });
        row(ui, "haze", |ui| {
            theme::slider(ui, egui::Slider::new(&mut self.amount, 0.0..=0.3));
        });
    }

    fn toasts(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Toasts",
            "What happened, over the window and in its tone, each with a button that copies its text. Press one to see it in the corner.",
        );
        for (tone, name, when, text, hint) in [
            (
                Tone::Busy,
                "Tone::Busy",
                "Work that goes on. The program takes it down when it ends.",
                "Copying show.mov into the scene",
                "1.2 of 3.4 GB",
            ),
            (
                Tone::Info,
                "Tone::Info",
                "Something to know.",
                "The file changed outside; this is how it is now",
                "",
            ),
            (
                Tone::Success,
                "Tone::Success",
                "Done as asked.",
                "Saved as blackbox-2.scene",
                "",
            ),
            (
                Tone::Warning,
                "Tone::Warning",
                "It goes on, short of something. It stays while that is so.",
                "No signal from TouchDesigner/s1",
                "The projector shows the test pattern until it comes",
            ),
            (
                Tone::Danger,
                "Tone::Danger",
                "Refused, or failed. It says the next step.",
                "`left` is not the name of an element",
                "Names in this scene: ground, back, cube",
            ),
        ] {
            ui.horizontal(|ui| {
                // Busy and Warning stand for something that lasts.
                let passes = !matches!(tone, Tone::Busy | Tone::Warning);
                if ui.button(name).clicked() {
                    self.said += 1;
                    let toast = Toast::new(tone, format!("{text} · {}", self.said)).hint(hint);
                    self.toasts
                        .push(if passes { toast.passes() } else { toast });
                }
                ui.colored_label(
                    tone.colour(),
                    if passes {
                        "passes in 5 s or on a click"
                    } else {
                        "stays"
                    },
                );
            });
            ui.weak(when);
            ui.add_space(12.0);
        }
        if ui
            .add_enabled(!self.toasts.is_empty(), egui::Button::new("Take all down"))
            .clicked()
        {
            self.toasts.clear();
        }
    }

    /// One toast of each tone, for the picture of the page.
    fn say_all(&mut self) {
        self.toasts = vec![
            Toast::new(Tone::Busy, "Copying show.mov into the scene").hint("1.2 of 3.4 GB"),
            Toast::new(
                Tone::Info,
                "The file changed outside; this is how it is now",
            )
            .passes(),
            Toast::new(Tone::Success, "Saved as blackbox-2.scene")
                .link("Open")
                .link("Show in Finder")
                .passes(),
            Toast::new(Tone::Warning, "No signal from TouchDesigner/s1")
                .hint("The projector shows the test pattern until it comes"),
            Toast::new(Tone::Danger, "`left` is not the name of an element")
                .hint("Names in this scene: ground, back, cube")
                .passes(),
        ];
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Controls",
            "egui's own, in the theme. A control at rest is an edge; it darkens while it is typed in or open.",
        );
        ui.checkbox(&mut self.enabled, "enabled");
        ui.add_space(12.0);
        // The same controls on the two surfaces a program puts them on.
        for (name, fill) in [
            ("On a panel", theme::SURFACE),
            ("On a card", theme::SURFACE_RAISED),
        ] {
            ui.strong(name);
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
                .corner_radius(6)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.add_enabled_ui(self.enabled, |ui| self.form(ui, name));
                });
            ui.add_space(12.0);
        }
    }

    fn form(&mut self, ui: &mut egui::Ui, id: &str) {
        egui::Grid::new(id)
            .num_columns(2)
            .min_col_width(90.0)
            .spacing([12.0, 10.0])
            .show(ui, |ui| {
                ui.label("button");
                ui.horizontal(|ui| {
                    let _ = ui.button("Save");
                    let _ = ui.button(format!("{}  Add object", icon::PLUS));
                    let undo = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
                    let button = ui.add(IconButton::new(icon::UNDO).edge());
                    Hint::new("Undo").keys(undo).over(button);
                });
                ui.end_row();

                ui.label("text");
                text_field(
                    ui,
                    egui::TextEdit::singleline(&mut self.name).desired_width(180.0),
                );
                ui.end_row();

                ui.label("text area");
                ui.scope(|ui| {
                    ui.set_max_width(260.0);
                    TextArea::new(("note", id), &mut self.note).show(ui);
                });
                ui.end_row();

                ui.label("number");
                ui.add(
                    egui::DragValue::new(&mut self.number)
                        .speed(0.02)
                        .suffix(" m"),
                )
                .on_hover_text("Drag it, or click to type");
                ui.end_row();

                ui.label("choice");
                let kinds = ["projector", "box", "wall"];
                egui::ComboBox::from_id_salt((id, "kind"))
                    .selected_text(kinds[self.choice])
                    .show_ui(ui, |ui| {
                        for (i, kind) in kinds.into_iter().enumerate() {
                            choose(ui, &mut self.choice, i, kind);
                        }
                    });
                ui.end_row();

                ui.label("colours");
                let looks: [(usize, &str, &[egui::Color32]); 4] = [
                    (0, "Night", &[egui::Color32::BLACK, theme::WARNING]),
                    (1, "Paper", &[egui::Color32::WHITE, egui::Color32::BLACK]),
                    (2, "One colour", &[theme::INFO]),
                    (3, "None", &[]),
                ];
                ui.scope(|ui| {
                    ui.set_max_width(180.0);
                    select(ui, (id, "colours"), &mut self.look, &looks);
                });
                ui.end_row();

                ui.label("one of a few");
                ui.horizontal(|ui| {
                    for (i, kind) in kinds.into_iter().enumerate() {
                        if choice(ui, self.choice == i, kind).clicked() {
                            self.choice = i;
                        }
                    }
                });
                ui.end_row();

                ui.label("one of two");
                ui.horizontal(|ui| {
                    let ways = [
                        (false, "Technical", "The one at rest"),
                        (true, "Realistic", "The other"),
                    ];
                    segmented(ui, &mut self.magnet, &ways);
                    accent(ui, |ui| ui.button(format!("{}  Add", icon::PLUS)));
                });
                ui.end_row();

                ui.label("one of four");
                ui.scope(|ui| {
                    ui.set_max_width(240.0);
                    let ways = [(0, "1", ""), (1, "2", ""), (2, "3", ""), (3, "4", "")];
                    segmented_wide(ui, &mut self.face, &ways);
                });
                ui.end_row();

                ui.label("a bar");
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (i, tool) in [icon::MOVE, icon::TURN, icon::TAPE].into_iter().enumerate() {
                        if ui.add(IconButton::new(tool).on(self.choice == i)).clicked() {
                            self.choice = i;
                        }
                    }
                    if ui
                        .add(IconButton::new(icon::MAGNET).on(self.magnet))
                        .clicked()
                    {
                        self.magnet = !self.magnet;
                    }
                    egui::ComboBox::from_id_salt((id, "step"))
                        .width(56.0)
                        .selected_text(format!("{} m", self.choice + 1))
                        .show_ui(ui, |ui| {
                            for i in 0..kinds.len() {
                                choose(ui, &mut self.choice, i, format!("{} m", i + 1));
                            }
                        });
                });
                ui.end_row();

                ui.label("ticks");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.ticked[0], "horizontal");
                    ui.checkbox(&mut self.ticked[1], "ceiling");
                });
                ui.end_row();

                ui.label("radio");
                ui.horizontal(|ui| {
                    for (i, kind) in kinds.into_iter().enumerate() {
                        ui.radio_value(&mut self.choice, i, kind);
                    }
                });
                ui.end_row();

                ui.label("slider");
                ui.scope(|ui| {
                    ui.set_max_width(200.0);
                    theme::slider(ui, egui::Slider::new(&mut self.amount, 0.0..=0.3));
                });
                ui.end_row();

                ui.label("named");
                ui.vertical(|ui| {
                    ui.set_max_width(200.0);
                    widget::slider(ui, "Distance", &mut self.far, -80.0..=80.0, 2, -6.0);
                });
                ui.end_row();

                ui.label("hint");
                ui.vertical(|ui| {
                    // As the pointer over a control shows it.
                    let pull = egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::P);
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.vertical(|ui| {
                            Hint::new("Pull")
                                .keys(pull)
                                .more("Pulls a face out, or pushes it in.")
                                .show(ui);
                        });
                    });
                });
                ui.end_row();

                ui.label("messages");
                ui.horizontal(|ui| {
                    ui.label("a note");
                    ui.weak("a detail");
                    ui.colored_label(theme::INFO, "information");
                    ui.colored_label(theme::DANGER, "a mistake");
                });
                ui.end_row();
            });
    }

    fn switches(&mut self, ui: &mut egui::Ui) {
        title(
            ui,
            "Switches",
            "A state of two values. It says how the thing is; the hover text says what a click does.",
        );
        for (look, name, when) in [
            (
                Look::IconToPill,
                "Look::IconToPill",
                "For a state that is the exception: quiet at rest, a pill when on.",
            ),
            (
                Look::Icon,
                "Look::Icon",
                "For a row of a list or a bar, short of room.",
            ),
            (
                Look::Pill,
                "Look::Pill",
                "Where both states are worth reading.",
            ),
        ] {
            ui.monospace(name);
            ui.weak(when);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (on, when_on, when_off) in [
                    (
                        &mut self.hidden,
                        (icon::EYE_OFF, "Hidden"),
                        (icon::EYE, "Visible"),
                    ),
                    (
                        &mut self.locked,
                        (icon::LOCK, "Locked"),
                        (icon::LOCK_OPEN, "Unlocked"),
                    ),
                    (
                        &mut self.magnet,
                        (icon::MAGNET, "Snaps"),
                        (icon::MAGNET, "Free"),
                    ),
                ] {
                    if ui
                        .add(Switch::new(*on, when_on, when_off).look(look))
                        .clicked()
                    {
                        *on = !*on;
                    }
                }
            });
            ui.add_space(20.0);
        }
    }

    fn icons(&mut self, ui: &mut egui::Ui) {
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
        if let Some(icon) = clicked {
            ui.ctx().copy_text(icon.write.clone());
            self.said += 1;
            self.toasts.clear();
            self.toasts
                .push(Toast::new(Tone::Success, format!("Copied {}", icon.write)).passes());
            self.chosen = icon;
        }
    }
}

/// A panel with a hand over it, turned to `angle`.
fn card(ui: &mut egui::Ui, name: &str, angle: f64, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::SURFACE_RAISED)
        .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(6)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                ui.strong(name);
                let size = egui::vec2(ui.available_width(), 150.0);
                let (place, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let (middle, far) = (place.center(), 60.0);
                let edge = egui::Stroke::new(1.0, theme::BORDER);
                ui.painter().circle_stroke(middle, far, edge);
                // 0 is up, and it goes as a clock does.
                let hand = middle + far * egui::Vec2::angled((angle as f32 - 90.0).to_radians());
                let line = egui::Stroke::new(2.0, theme::TEXT);
                ui.painter().line_segment([middle, hand], line);
                ui.painter().circle_filled(hand, 5.0, theme::TEXT);
                add(ui);
            });
        });
}

/// The contents of the page of windows, the same in each.
fn shared(ui: &mut egui::Ui, second: &mut Second) {
    ui.scope(|ui| {
        ui.set_max_width(320.0);
        theme::slider(ui, egui::Slider::new(&mut second.amount, 0.0..=1.0));
    });
    ui.checkbox(&mut second.ticked, "ticked in both");
}

/// What the second window holds, wherever it is.
fn contents(ui: &mut egui::Ui, second: &mut Second) {
    shared(ui, second);
    ui.add_space(12.0);
    let escape = egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::Escape);
    let close = Hint::new("Close").keys(escape).over(ui.button("Close"));
    if close.clicked() || ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        second.open = false;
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

/// A small scene, for the page of the tree.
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

const SIZES: [f32; 8] = [12.0, 14.0, 16.0, 20.0, 24.0, 32.0, 48.0, 64.0];

#[derive(Clone)]
struct Icon {
    name: String,
    character: char,
    /// What a program writes for it.
    write: String,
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

fn title(ui: &mut egui::Ui, name: &str, what: &str) {
    widget::head(ui, |ui| widget::title(ui, name));
    // What it says belongs to the title, nearer than the head leaves it.
    ui.add_space(-12.0);
    ui.label(what);
    ui.add_space(14.0);
}

fn colours(ui: &mut egui::Ui) {
    title(
        ui,
        "Colours",
        "The tokens, with their contrast on the panel. Text asks for 4.5, the edge of a control for 3.",
    );
    egui::Grid::new("colours")
        .num_columns(4)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            for (name, colour, role) in [
                (
                    "SURFACE_SUNKEN",
                    theme::SURFACE_SUNKEN,
                    "a field typed in, a list open",
                ),
                ("SURFACE", theme::SURFACE, "a panel"),
                ("SURFACE_RAISED", theme::SURFACE_RAISED, "a menu, a card"),
                ("SURFACE_ACTIVE", theme::SURFACE_ACTIVE, "under the pointer"),
                (
                    "BORDER_SUBTLE",
                    theme::BORDER_SUBTLE,
                    "a line between parts",
                ),
                ("RAIL", theme::RAIL, "a rail, a control pressed"),
                ("BORDER", theme::BORDER, "the edge of a control"),
                ("TEXT_SUBTLE", theme::TEXT_SUBTLE, "a detail"),
                ("TEXT_MUTED", theme::TEXT_MUTED, "a label"),
                ("TEXT", theme::TEXT, "a value, what is on"),
                ("INFO", theme::INFO, "information"),
                ("SUCCESS", theme::SUCCESS, "done"),
                ("WARNING", theme::WARNING, "it goes on, short of something"),
                ("DANGER", theme::DANGER, "a refusal, a mistake"),
            ] {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(64.0, 28.0), egui::Sense::hover());
                ui.painter().rect(
                    rect,
                    4.0,
                    colour,
                    egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                ui.monospace(name);
                ui.monospace(format!("{:5.2}", theme::contrast(colour, theme::SURFACE)));
                ui.label(role);
                ui.end_row();
            }
        });
}

fn letters(ui: &mut egui::Ui) {
    title(
        ui,
        "Letters",
        "Space Grotesk for what is read, JetBrains Mono for what is operated.",
    );
    egui::Grid::new("letters")
        .num_columns(2)
        .spacing([24.0, 16.0])
        .show(ui, |ui| {
            for (style, name) in [
                (egui::TextStyle::Heading, "Heading"),
                (egui::TextStyle::Body, "Body"),
                (egui::TextStyle::Small, "Small"),
                (egui::TextStyle::Button, "Button"),
                (egui::TextStyle::Monospace, "Monospace"),
            ] {
                let size = style.resolve(ui.style()).size;
                ui.monospace(format!("{name} {size}"));
                ui.label(
                    egui::RichText::new("Projeção à distância: 3.268 m × 1.84 m, 212 lux")
                        .text_style(style),
                );
                ui.end_row();
            }
        });
}

/// The meter with its corner there, or the button that brings it back.
fn meter(ui: &mut egui::Ui, meter: &mut Meter, corner: egui::Pos2) {
    if meter.show(ui, corner).is_some() {
        return;
    }
    let place = egui::Rect::from_min_size(corner, egui::Vec2::splat(32.0));
    let button = IconButton::new(icon::GAUGE).side(32.0).says("Performance");
    let button = floating::over(ui, "performance", place, |ui| ui.put(place, button));
    if Hint::new("Performance").over(button).clicked() {
        meter.on = true;
    }
}

/// A picture of each page, at two pixels a point.
fn pictures(folder: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let instance = wgpu::Instance::default();
    let (_, device, queue) = pollster::block_on(vybe_core::device::request(&instance, None));
    let size = SIZE.map(|side| side as u32 * 2);
    for (page, name) in PAGES {
        let capture = Capture::new(&device, size[0], size[1]);
        let mut panel = Panel::headless(&device, Capture::FORMAT);
        panel.ctx().set_pixels_per_point(2.0);
        let mut gallery = Gallery::new();
        gallery.page = page;
        gallery.second.lock().unwrap().panel = page == Page::Windows;
        match page {
            Page::Showcase => {
                gallery.toasts.push(gallery.showcase.copied());
                gallery.showcase.rewind(2.0);
            }
            Page::Toasts => gallery.say_all(),
            _ => {}
        }
        // egui measures in the first frames and settles in the last. A meter has its line
        // after two seconds, at the pace of a screen.
        let measured = matches!(page, Page::Showcase | Page::Meter);
        let (frames, pace) = if measured {
            (130, 1.0 / 60.0)
        } else {
            (4, 1.0)
        };
        let start = std::time::Instant::now();
        for frame in 0..frames {
            if measured {
                let due = std::time::Duration::from_secs_f64(f64::from(frame) * pace);
                std::thread::sleep(due.saturating_sub(start.elapsed()));
            }
            // The scale is there from the second frame, and with it the middle.
            gallery.help = page == Page::Keys && frame > 0;
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE.into())),
                // Far enough apart for what fades in to be there.
                time: Some(f64::from(frame) * pace),
                ..Default::default()
            };
            panel.frame_raw(
                input,
                &device,
                &queue,
                &mut encoder,
                capture.view(),
                size,
                |ui| gallery.ui(ui),
            );
            capture.copy(&mut encoder);
            queue.submit(Some(encoder.finish()));
        }
        let path = folder.join(format!("{}.png", name.to_lowercase()));
        let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        let mut png = png::Encoder::new(file, size[0], size[1]);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .and_then(|mut writer| writer.write_image_data(&capture.read(&device)))
            .map_err(|e| e.to_string())?;
        println!("{}", path.display());
    }
    Ok(())
}

const USAGE: &str = "usage: vybe-gallery [<page>[?<settings>] | --png <folder>]";

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--png", folder] => pictures(folder.as_ref()),
        [] | [_] => {
            if let [page] = &args[..] {
                let name = page.split('?').next().unwrap_or_default();
                if !PAGES
                    .iter()
                    .any(|(_, page)| page.eq_ignore_ascii_case(name))
                {
                    return Err(format!("no page {name}; {USAGE}"));
                }
                vybe_window::go_to(page);
            }
            let mut gallery = Gallery::new();
            vybe_egui::window::run("Vybe Gallery", SIZE, move |ui| gallery.at_address(ui))
                .map_err(|e| e.to_string())
        }
        _ => Err(USAGE.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_the_showcase_says_what_was_set() {
        let after = |address: &str| {
            let mut showcase = Showcase::new();
            showcase.read(vybe_window::params(address));
            showcase.params()
        };
        assert_eq!(after("showcase"), "");
        let set = "palette=ember&wind=1.2&lines=40&small=0.3,-0.125,0.2&hide=dots,large";
        assert_eq!(after(&format!("showcase?{set}")), set);
        let wrong = "palette=none&wind=nan&swell=&lines=-3&width=99&small=x&other=1";
        assert_eq!(after(&format!("showcase?{wrong}")), "width=4");
    }

    #[test]
    fn every_page_is_found_at_its_address() {
        for (page, _) in PAGES {
            assert!(Page::at(&page.address()) == page);
            assert!(Page::at(&format!("{}?size=4", page.address())) == page);
        }
        assert!(Page::at("") == Page::Showcase && Page::at("nowhere") == Page::Showcase);
    }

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
