//! The Tekne DS look on egui: its dark `mono` theme. Neutral greys, white as
//! the accent, Space Grotesk for what is read and JetBrains Mono for what is
//! operated: controls, values, code.
//!
//! The colours are the theme's tokens, named here as the design system
//! names them, so a change there is one line here.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

const fn grey(value: u8) -> Color32 {
    Color32::from_rgb(value, value, value)
}

/// `--surface-sunken`: a field while it is typed in, a list while it is open.
pub const SURFACE_SUNKEN: Color32 = grey(13);
/// `--surface`: the panels.
pub const SURFACE: Color32 = grey(29);
/// `--surface-raised`, `--surface-hover`: menus, cards, a row under the pointer.
pub const SURFACE_RAISED: Color32 = grey(38);
/// `--surface-active`, `--surface-selected`.
pub const SURFACE_ACTIVE: Color32 = grey(48);
/// `--border-subtle`: decorative lines.
pub const BORDER_SUBTLE: Color32 = grey(48);
/// `--border`: the edge of a control, 3:1 or more against what it sits on.
pub const BORDER: Color32 = grey(134);
/// The empty part of a rail, and a control while it is pressed.
pub const RAIL: Color32 = grey(72);
/// `--text`.
pub const TEXT: Color32 = grey(255);
/// `--text-muted`.
pub const TEXT_MUTED: Color32 = grey(174);
/// `--text-subtle`.
pub const TEXT_SUBTLE: Color32 = grey(152);
/// `--danger-text`: a refusal, a mistake.
pub const DANGER: Color32 = Color32::from_rgb(228, 170, 164);
/// `--warning-text`: it goes on, short of something.
pub const WARNING: Color32 = Color32::from_rgb(232, 206, 153);
/// `--success-text`: it is done.
pub const SUCCESS: Color32 = Color32::from_rgb(160, 210, 177);
/// `--info-text`.
pub const INFO: Color32 = Color32::from_rgb(167, 187, 226);

/// The height of what stands at the top of a panel ([`crate::widget::head`]).
pub const HEAD: f32 = 48.0;
/// From the side of a panel to what is read in it: about what a title has above
/// it in its head. Rows with a box of their own stand at half of it, and their
/// words then line up with the title.
pub const SIDE: i8 = 16;

/// JetBrains Mono, the file of the font, for a program that sets letters of its own.
pub const MONO: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");

/// The family of the bold cut of Space Grotesk, for headings.
pub fn heading() -> FontFamily {
    FontFamily::Name("heading".into())
}

/// Sets the fonts and the style of a context. [`crate::Panel`] calls it.
pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "space-grotesk",
            &include_bytes!("../fonts/SpaceGrotesk-Regular.ttf")[..],
        ),
        (
            "space-grotesk-bold",
            &include_bytes!("../fonts/SpaceGrotesk-Bold.ttf")[..],
        ),
        ("jetbrains-mono", MONO),
        ("lucide", crate::icon::FONT),
    ] {
        fonts
            .font_data
            .insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }
    // The icons answer in every family, before egui's own symbols.
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "lucide".to_string());
    }
    // A sign that one of ours lacks comes from the other: the mono has ♯ and ♭. egui's
    // own stay behind both.
    for (family, other) in [
        (FontFamily::Proportional, "jetbrains-mono"),
        (FontFamily::Monospace, "space-grotesk"),
    ] {
        let names = fonts.families.entry(family).or_default();
        names.insert(0, other.to_string());
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (family, first) in [
        (FontFamily::Proportional, "space-grotesk"),
        (FontFamily::Monospace, "jetbrains-mono"),
    ] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, first.to_string());
    }
    let mut bold = vec!["space-grotesk-bold".to_string()];
    bold.extend(fallback);
    fonts.families.insert(heading(), bold);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        // Text reads in the sans; what is pressed or dragged is in the mono,
        // as `--font-control` asks.
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(11.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(12.0, FontFamily::Monospace)),
            (
                TextStyle::Monospace,
                FontId::new(12.0, FontFamily::Monospace),
            ),
            (TextStyle::Heading, FontId::new(16.0, heading())),
        ]
        .into();
        style.drag_value_text_style = TextStyle::Monospace;
        // `--tk-duration-fast`: what opens, closes and fades.
        style.animation_time = 0.14;

        let spacing = &mut style.spacing;
        spacing.item_spacing = egui::vec2(8.0, 6.0);
        spacing.button_padding = egui::vec2(8.0, 3.0);
        spacing.interact_size.y = 22.0;
        spacing.indent = 12.0;

        let radius = CornerRadius::same(4);
        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.panel_fill = SURFACE;
        visuals.window_fill = SURFACE_RAISED;
        visuals.window_stroke = Stroke::new(1.0, BORDER_SUBTLE);
        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.menu_corner_radius = CornerRadius::same(6);
        visuals.extreme_bg_color = SURFACE_SUNKEN;
        visuals.faint_bg_color = grey(33);
        visuals.code_bg_color = SURFACE_SUNKEN;
        visuals.hyperlink_color = INFO;
        visuals.error_fg_color = DANGER;
        visuals.weak_text_color = Some(TEXT_SUBTLE);
        visuals.selection.bg_fill = RAIL;
        visuals.selection.stroke = Stroke::new(1.0, TEXT);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = SURFACE;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_MUTED);
        // A control at rest is an edge on whatever it stands on, so a row of
        // values is as quiet as the icons beside it. It darkens while it is
        // open or typed in.
        widgets.inactive.bg_fill = Color32::TRANSPARENT;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.inactive.fg_stroke = Stroke::new(1.0, grey(228));
        widgets.hovered.bg_fill = SURFACE_ACTIVE;
        widgets.hovered.weak_bg_fill = SURFACE_ACTIVE;
        widgets.hovered.bg_stroke = Stroke::new(1.0, TEXT_MUTED);
        widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.active.bg_fill = RAIL;
        widgets.active.weak_bg_fill = RAIL;
        widgets.active.bg_stroke = Stroke::new(1.0, TEXT);
        widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.open.bg_fill = SURFACE_SUNKEN;
        widgets.open.weak_bg_fill = SURFACE_SUNKEN;
        widgets.open.bg_stroke = Stroke::new(1.0, TEXT);
        widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
        for state in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            state.corner_radius = radius;
            state.expansion = 0.0;
        }
    });
}

/// How far apart two opaque colours read, from 1 to 21, by the WCAG 2.1
/// formula. Text asks for 4.5, the edge of a control for 3.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |colour: Color32| {
        let [r, g, b, _] = egui::Rgba::from(colour).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// The width of the box of a value: a slider's own, and what `row::value`
/// takes where its rows stand near sliders, so every box of a panel lines up.
pub const VALUE: f32 = 84.0;

/// A slider whose rail shows: egui paints the rail in the colour of a
/// resting control, which this theme leaves clear. The part up to
/// the handle is lighter, so the value reads at a glance. It fills the width
/// it is given, and the boxes of the values line up from row to row.
pub fn slider(ui: &mut egui::Ui, slider: egui::Slider<'_>) -> egui::Response {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = RAIL;
        visuals.selection.bg_fill = grey(150);
        let rail = ui.available_width() - VALUE - ui.spacing().item_spacing.x;
        ui.spacing_mut().interact_size.x = VALUE;
        ui.spacing_mut().slider_width = rail.max(48.0);
        ui.add(slider.trailing_fill(true))
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_edges_stand_out_from_every_surface() {
        for surface in [SURFACE_SUNKEN, SURFACE, SURFACE_RAISED] {
            for text in [
                TEXT,
                TEXT_MUTED,
                TEXT_SUBTLE,
                DANGER,
                WARNING,
                SUCCESS,
                INFO,
            ] {
                let ratio = contrast(text, surface);
                assert!(ratio >= 4.5, "{text:?} on {surface:?} reads {ratio:.2}");
            }
        }
    }

    #[test]
    fn the_signs_of_music_are_in_every_family() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let _ = ctx.run_ui(egui::RawInput::default(), |_| ());
        for family in [FontFamily::Proportional, FontFamily::Monospace, heading()] {
            let font = FontId::new(12.0, family.clone());
            assert!(
                ctx.fonts_mut(|fonts| fonts.has_glyphs(&font, "♯♭")),
                "{family:?}"
            );
        }
    }

    #[test]
    fn a_control_at_rest_shows_on_a_panel_and_on_a_card() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let style = ctx.style_of(egui::Theme::Dark);
        let edge = style.visuals.widgets.inactive.bg_stroke;
        assert!(edge.width >= 1.0);
        for behind in [style.visuals.panel_fill, style.visuals.window_fill] {
            let ratio = contrast(edge.color, behind);
            assert!(ratio >= 3.0, "the edge on {behind:?} reads {ratio:.2}");
        }
    }
}
