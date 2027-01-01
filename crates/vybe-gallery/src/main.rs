//! The design system on screen: every colour, letter, icon and control the
//! crate gives, live, drawn by the crate itself.
//!
//! - `cargo run -p vybe-gallery` opens the window, and `-- cycle` after it
//!   opens it at a page.
//! - `vybe run --web -p vybe-gallery` opens it in a browser, each page at an
//!   address of its own: `#cycle`, or `#showcase?palette=ember&wind=1.2`.
//! - `cargo run -p vybe-gallery -- --png <folder>` writes a picture of each
//!   page, to compare before and after a change of the theme.

use vybe_core::{target::Capture, wgpu};
use vybe_egui::meter::Meter;
use vybe_egui::toast::{self, Toast};
use vybe_egui::widget::{self, choice};
use vybe_egui::{Panel, egui, theme};

mod audio;
mod chips;
mod colour_selection;
mod colours;
mod controls;
mod cycle;
mod gizmo;
mod groups;
mod icons;
mod keys;
mod letters;
mod meter;
mod ruler;
mod sections;
mod showcase;
mod switches;
mod toasts;
mod tree;
mod widths;
mod windows;

const SIZE: [f32; 2] = [1200.0, 760.0];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Showcase,
    Controls,
    ColourSelection,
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
    Groups,
    Windows,
    Gizmo,
    Colours,
    Letters,
    Icons,
}

const PAGES: [(Page, &str); 21] = [
    (Page::Showcase, "Showcase"),
    (Page::Controls, "Controls"),
    (Page::ColourSelection, "Colour selection"),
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
    (Page::Groups, "Floating buttons"),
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
            .find(|(_, page)| word(page).eq_ignore_ascii_case(name));
        named.map_or(PAGES[0].0, |(page, _)| *page)
    }

    fn address(self) -> String {
        let named = PAGES.iter().find(|(page, _)| *page == self);
        named.map_or_else(String::new, |(_, name)| word(name))
    }
}

/// The name of a page as its address has it.
fn word(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}

/// What each page holds, and what stands over them all.
struct Gallery {
    page: Page,
    /// The address last read or written.
    at: Option<String>,
    showcase: showcase::Showcase,
    controls: controls::Controls,
    chosen: colour_selection::Chosen,
    keys: keys::Keys,
    switches: switches::Switches,
    audio: audio::Audio,
    rulers: ruler::Rulers,
    widths: widths::Widths,
    cloth: sections::Cloth,
    turns: cycle::Turns,
    scene: tree::Scene,
    order: chips::Order,
    said: toasts::Toasts,
    groups: groups::Groups,
    windows: windows::Windows,
    gizmo: gizmo::Gizmo,
    icons: icons::Icons,
    /// Of its own page, with the parts in sight, and of the showcase.
    meter: Meter,
    river: Meter,
    toasts: Vec<Toast>,
}

impl Gallery {
    fn new() -> Self {
        let mut meter = Meter::default();
        (meter.on, meter.open) = (true, true);
        let mut river = Meter::default();
        river.on = true;
        Self {
            page: Page::Showcase,
            at: None,
            showcase: showcase::Showcase::new(),
            controls: controls::Controls::new(),
            chosen: colour_selection::Chosen::new(),
            keys: keys::Keys::default(),
            switches: switches::Switches::new(),
            audio: audio::Audio::new(),
            rulers: ruler::Rulers::new(),
            widths: widths::Widths::new(),
            cloth: sections::Cloth::new(),
            turns: cycle::Turns::default(),
            scene: tree::Scene::new(),
            order: chips::Order::new(),
            said: toasts::Toasts::default(),
            groups: groups::Groups::new(),
            windows: windows::Windows::default(),
            gizmo: gizmo::Gizmo::new(),
            icons: icons::Icons::new(),
            meter,
            river,
            toasts: Vec::new(),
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
                if let Some(copied) = self.icons.show(ui) {
                    self.toasts = vec![copied];
                }
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| match self.page {
                        Page::Controls => self.controls.show(ui),
                        Page::ColourSelection => self.chosen.show(ui),
                        Page::Keys => self.keys.show(ui),
                        Page::Switches => self.switches.show(ui),
                        Page::Audio => self.audio.show(ui),
                        Page::Ruler => self.rulers.show(ui),
                        Page::Widths => self.widths.show(ui),
                        Page::Sections => self.cloth.show(ui),
                        Page::Cycle => self.turns.show(ui),
                        Page::Scroll => self.cloth.scrolled(ui),
                        Page::Meter => meter::show(ui, &mut self.meter),
                        Page::Tree => self.scene.show(ui),
                        Page::Chips => self.order.show(ui),
                        Page::Toasts => self.said.show(ui, &mut self.toasts),
                        Page::Groups => self.groups.show(ui),
                        Page::Windows => self.windows.show(ui),
                        Page::Gizmo => self.gizmo.show(ui),
                        Page::Colours => colours::show(ui),
                        Page::Letters => letters::show(ui),
                        Page::Showcase | Page::Icons => {}
                    });
            }
            self.windows.over(ui.ctx());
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
}

/// The head of a page: its name, and what it shows.
fn title(ui: &mut egui::Ui, name: &str, what: &str) {
    widget::head(ui, |ui| widget::title(ui, name));
    // What it says belongs to the title, nearer than the head leaves it.
    ui.add_space(-12.0);
    ui.label(what);
    ui.add_space(14.0);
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
        match page {
            Page::Showcase => {
                gallery.toasts.push(gallery.showcase.copied());
                gallery.showcase.rewind(2.0);
            }
            Page::Toasts => gallery.toasts = toasts::each(),
            Page::Windows => gallery.windows.open(),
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
            gallery.keys.help = page == Page::Keys && frame > 0;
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
                    .any(|(_, page)| word(page).eq_ignore_ascii_case(name))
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
            let mut showcase = showcase::Showcase::new();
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
}
