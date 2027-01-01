//! Any colour: by eye, by its hexadecimal, or by three numbers.

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::text::{CCursor, CCursorRange};
use egui::{
    Color32, DragValue, EventFilter, Id, Key, PopupCloseBehavior, Pos2, Rect, Response, Sense,
    Shape, TextEdit, TextStyle, Ui, WidgetInfo, WidgetType, lerp, pos2, remap_clamp, vec2,
};

use super::hex;
use crate::widget::{segmented_wide, text_field};
use crate::{row, select, theme};

/// As wide as the picker of a field.
const WIDTH: f32 = 236.0;
const SQUARE: f32 = 150.0;
const BAR: f32 = 16.0;
/// The dot of the place in use.
const DOT: f32 = 7.0;

/// A field with the colour in use and its hexadecimal, as wide as its room,
/// that opens the [`mixer`]. A click outside closes it. True when the colour
/// changed, which while a hand drags is at every frame.
///
/// `salt` tells it from the other lists of the panel.
pub fn any(ui: &mut Ui, salt: impl egui::AsId, value: &mut Color32) -> bool {
    let says = hex(*value);
    opened(ui, salt, &says, *value, |ui| mixer(ui, "mixer", value))
}

/// [`any`] with how much it covers: red, green, blue and alpha, the first three
/// not multiplied by the last. A `Color32` is, and forgets a colour as it fades.
pub fn any_alpha(ui: &mut Ui, salt: impl egui::AsId, value: &mut [u8; 4]) -> bool {
    let [r, g, b, a] = *value;
    let says = hex_alpha(*value);
    let seen = Color32::from_rgba_unmultiplied(r, g, b, a);
    opened(ui, salt, &says, seen, |ui| mixer_alpha(ui, "mixer", value))
}

fn opened(
    ui: &mut Ui,
    salt: impl egui::AsId,
    says: &str,
    seen: Color32,
    add: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    let (_, popup) = select::field(ui, salt, says, says, &[seen]);
    let popup = popup
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        // Fields and not the lines of a menu.
        .style(egui::style::StyleModifier::default());
    let shown = popup.show(|ui| {
        ui.set_width(WIDTH);
        add(ui)
    });
    shown.is_some_and(|shown| shown.inner)
}

/// Any opaque colour, in the open: a square of saturation and value, a bar of
/// hue, its hexadecimal, and its numbers in RGB, HSV or HSL. As wide as its
/// room. True when the colour changed.
pub fn mixer(ui: &mut Ui, salt: impl egui::AsId, value: &mut Color32) -> bool {
    let id = ui.make_persistent_id(salt);
    let before = *value;
    (*value, _) = mixed(ui, id, before, None);
    *value != before
}

/// [`mixer`] with a bar of how much the colour covers, for the value of
/// [`any_alpha`]. Its hexadecimal has eight digits; six change the colour and
/// leave what it covers.
pub fn mixer_alpha(ui: &mut Ui, salt: impl egui::AsId, value: &mut [u8; 4]) -> bool {
    let id = ui.make_persistent_id(salt);
    let before = *value;
    let [r, g, b, a] = before;
    let (colour, alpha) = mixed(ui, id, Color32::from_rgb(r, g, b), Some(a));
    *value = [colour.r(), colour.g(), colour.b(), alpha.unwrap_or(a)];
    *value != before
}

/// The mixer of an opaque colour, and of its alpha where it has one.
fn mixed(ui: &mut Ui, id: Id, colour: Color32, mut alpha: Option<u8>) -> (Color32, Option<u8>) {
    // What a colour alone does not say: the hue of a grey, the saturation of
    // black. Kept, so a walk through black comes back to the same colour.
    let kept = ui.data(|data| data.get_temp::<Mix>(id));
    let mut mix = kept.unwrap_or_else(|| Mix::of(colour));
    if mix.colour != colour {
        mix.set_colour(colour);
    }
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        square(ui, id.with("square"), &mut mix);
        hue(ui, id.with("hue"), &mut mix);
        if let Some(alpha) = &mut alpha {
            cover(ui, id.with("alpha"), mix.colour, alpha);
        }
        typed(ui, id.with("hex"), &mut mix, &mut alpha);
        numbers(ui, &mut mix, &mut alpha);
    });
    ui.data_mut(|data| data.insert_temp(id, mix));
    (mix.colour, alpha)
}

/// Saturation to the right, value up.
fn square(ui: &mut Ui, id: Id, mix: &mut Mix) {
    const CELLS: u32 = 16;
    let (rect, response) = place(ui, id, SQUARE);
    let [h, s, v] = mix.hsv;
    if let Some(at) = response.interact_pointer_pos() {
        let s = remap_clamp(at.x, rect.x_range(), 0.0..=1.0);
        let v = remap_clamp(at.y, rect.y_range(), 1.0..=0.0);
        mix.set_hsv([h, s, v]);
    }
    let steps = arrows(ui, &response);
    if steps != [0.0; 2] {
        let moved = [s + steps[0] * 0.01, v + steps[1] * 0.01];
        mix.set_hsv([h, moved[0].clamp(0.0, 1.0), moved[1].clamp(0.0, 1.0)]);
    }
    sheet(ui, rect, [CELLS, CELLS], |x, y| {
        rgb_of_hsv([mix.hsv[0], x, 1.0 - y])
    });
    let [_, s, v] = mix.hsv;
    let at = pos2(lerp(rect.x_range(), s), lerp(rect.bottom()..=rect.top(), v));
    dot(ui, at, mix.colour, response.has_focus());
    let says = format!("Saturation {:.0}%, value {:.0}%", s * 100.0, v * 100.0);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Other, ui.is_enabled(), &says));
}

fn hue(ui: &mut Ui, id: Id, mix: &mut Mix) {
    let (rect, response) = place(ui, id, BAR);
    let [h, s, v] = mix.hsv;
    if let Some(at) = response.interact_pointer_pos() {
        mix.set_hsv([remap_clamp(at.x, rect.x_range(), 0.0..=360.0), s, v]);
    }
    let [right, up] = arrows(ui, &response);
    if right + up != 0.0 {
        mix.set_hsv([(h + right + up).clamp(0.0, 360.0), s, v]);
    }
    // Between two of the six pure colours the way is straight.
    sheet(ui, rect, [6, 1], |x, _| rgb_of_hsv([x * 360.0, 1.0, 1.0]));
    let h = mix.hsv[0];
    let at = pos2(lerp(rect.x_range(), h / 360.0), rect.center().y);
    dot(ui, at, rgb_of_hsv([h, 1.0, 1.0]), response.has_focus());
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(h), "Hue"));
}

/// How much the colour covers, over squares that show through it.
fn cover(ui: &mut Ui, id: Id, colour: Color32, alpha: &mut u8) {
    let (rect, response) = place(ui, id, BAR);
    if let Some(at) = response.interact_pointer_pos() {
        *alpha = remap_clamp(at.x, rect.x_range(), 0.0..=255.0).round() as u8;
    }
    let [right, up] = arrows(ui, &response);
    if right + up != 0.0 {
        *alpha = of_percent(to_percent(*alpha).round() + right + up);
    }
    let side = BAR / 2.0;
    ui.painter().rect_filled(rect, 0.0, select::UNDER[0]);
    for i in 0..(rect.width() / side).ceil() as usize {
        let at = rect.min + vec2(i as f32, (i % 2) as f32) * side;
        let one = Rect::from_min_size(at, vec2(side, side)).intersect(rect);
        ui.painter().rect_filled(one, 0.0, select::UNDER[1]);
    }
    let [r, g, b, _] = colour.to_array();
    let of = |alpha: f32| Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.0).round() as u8);
    sheet(ui, rect, [1, 1], |x, _| of(x));
    let share = f32::from(*alpha) / 255.0;
    let at = pos2(lerp(rect.x_range(), share), rect.center().y);
    dot(ui, at, of(share), response.has_focus());
    let now = f64::from(to_percent(*alpha).round());
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), now, "Alpha"));
}

fn to_percent(alpha: u8) -> f32 {
    f32::from(alpha) / 2.55
}

fn of_percent(percent: f32) -> u8 {
    (percent * 2.55).round() as u8
}

/// The hexadecimal, chosen whole by a click, to copy it or paste another over
/// it. Six digits are taken as they are typed, and eight where there is an alpha;
/// three or four, which may be on their way to six, as the field is left.
fn typed(ui: &mut Ui, id: Id, mix: &mut Mix, alpha: &mut Option<u8>) {
    let kept = ui.data(|data| data.get_temp::<String>(id));
    let mut text = kept.unwrap_or_else(|| match *alpha {
        Some(a) => hex_alpha([mix.colour.r(), mix.colour.g(), mix.colour.b(), a]),
        None => hex(mix.colour),
    });
    let field = TextEdit::singleline(&mut text)
        .id(id)
        // Of the field that opens it, where no two letters join.
        .font(TextStyle::Button)
        .desired_width(f32::INFINITY);
    let response = text_field(ui, field);
    response.widget_info(|| WidgetInfo::text_edit(ui.is_enabled(), "", &text, "Hexadecimal"));
    if response.gained_focus()
        && let Some(mut state) = TextEdit::load_state(ui.ctx(), id)
    {
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
    }
    let left = response.lost_focus() && !ui.input(|input| input.key_pressed(Key::Escape));
    if (response.changed() || left)
        && let Some(read) = read(&text)
        && (read.whole || left)
        && (read.alpha.is_none() || alpha.is_some())
    {
        if read.colour != mix.colour {
            mix.set_colour(read.colour);
        }
        *alpha = read.alpha.or(*alpha);
    }
    let typing = response.has_focus();
    ui.data_mut(|data| {
        if typing {
            data.insert_temp(id, text);
        } else {
            data.remove::<String>(id);
        }
    });
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Numbers {
    #[default]
    Rgb,
    Hsv,
    Hsl,
}

fn numbers(ui: &mut Ui, mix: &mut Mix, alpha: &mut Option<u8>) {
    // One for every mixer: a person thinks in one of them.
    let id = Id::new("vybe-egui colour numbers");
    let mut way = ui.data(|data| data.get_temp::<Numbers>(id).unwrap_or_default());
    let ways = [
        (Numbers::Rgb, "RGB", "Red, green and blue, 0 to 255"),
        (Numbers::Hsv, "HSV", "Hue, saturation and value"),
        (Numbers::Hsl, "HSL", "Hue, saturation and lightness"),
    ];
    if segmented_wide(ui, &mut way, &ways) {
        ui.data_mut(|data| data.insert_temp(id, way));
    }
    let [r, g, b, _] = mix.colour.to_array();
    let (names, mut three) = match way {
        Numbers::Rgb => (["R ", "G ", "B "], [r, g, b].map(f32::from)),
        Numbers::Hsv => (["H ", "S ", "V "], percent(mix.hsv)),
        Numbers::Hsl => (["H ", "S ", "L "], percent(mix.hsl)),
    };
    let mut changed = false;
    let count = if alpha.is_some() { 4 } else { 3 };
    row::cells(ui, count, 48.0, |ui, i| {
        let field = |value, name, end, unit| {
            DragValue::new(value)
                .range(0.0..=end)
                .max_decimals(0)
                .prefix(name)
                .suffix(unit)
        };
        if let (3, Some(alpha)) = (i, &mut *alpha) {
            let mut percent = to_percent(*alpha);
            if ui.add(field(&mut percent, "A ", 100.0, "%")).changed() {
                *alpha = of_percent(percent);
            }
            return;
        }
        let (end, unit) = match (way, i) {
            (Numbers::Rgb, _) => (255.0, ""),
            (_, 0) => (360.0, "°"),
            _ => (100.0, "%"),
        };
        changed |= ui.add(field(&mut three[i], names[i], end, unit)).changed();
    });
    if changed {
        let [a, b, c] = three;
        match way {
            Numbers::Rgb => {
                let [r, g, b] = three.map(|part| part.round() as u8);
                mix.set_colour(Color32::from_rgb(r, g, b));
            }
            Numbers::Hsv => mix.set_hsv([a, b / 100.0, c / 100.0]),
            Numbers::Hsl => mix.set_hsl([a, b / 100.0, c / 100.0]),
        }
    }
}

fn percent([h, a, b]: [f32; 3]) -> [f32; 3] {
    [h, a * 100.0, b * 100.0]
}

/// As wide as the room, to press, drag and reach with the keys.
fn place(ui: &mut Ui, id: Id, height: f32) -> (Rect, Response) {
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), height));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    if response.is_pointer_button_down_on() {
        // The arrows go on from where the hand left it.
        response.request_focus();
    }
    (rect, response)
}

/// How many steps the arrows ask for, to the right and up; ten each with Shift.
fn arrows(ui: &Ui, response: &Response) -> [f32; 2] {
    if !response.has_focus() {
        return [0.0; 2];
    }
    let filter = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
    ui.input(|input| {
        let each = if input.modifiers.shift { 10.0 } else { 1.0 };
        let count = |key| input.num_presses(key) as f32 * each;
        [
            count(Key::ArrowRight) - count(Key::ArrowLeft),
            count(Key::ArrowUp) - count(Key::ArrowDown),
        ]
    })
}

/// A rectangle of cells with a colour at each corner, both from 0 to 1.
fn sheet(ui: &Ui, rect: Rect, cells: [u32; 2], colour: impl Fn(f32, f32) -> Color32) {
    let [across, down] = cells;
    let mut mesh = Mesh::default();
    for j in 0..=down {
        for i in 0..=across {
            let (x, y) = (i as f32 / across as f32, j as f32 / down as f32);
            mesh.vertices.push(Vertex {
                pos: rect.lerp_inside(vec2(x, y)),
                uv: WHITE_UV,
                color: colour(x, y),
            });
            if i < across && j < down {
                let at = j * (across + 1) + i;
                let under = at + across + 1;
                mesh.add_triangle(at, at + 1, under);
                mesh.add_triangle(at + 1, under, under + 1);
            }
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// White between two dark lines, so it shows on every colour.
fn dot(ui: &Ui, at: Pos2, colour: Color32, focus: bool) {
    let painter = ui.painter();
    painter.circle_filled(at, DOT + 1.0, theme::SURFACE_SUNKEN);
    painter.circle_filled(at, DOT, Color32::WHITE);
    painter.circle(at, DOT - 2.0, colour, (1.0, theme::SURFACE_SUNKEN));
    if focus {
        painter.circle_stroke(at, DOT + 3.0, (1.5, theme::TEXT));
    }
}

/// `#rrggbbaa`.
fn hex_alpha([r, g, b, a]: [u8; 4]) -> String {
    format!("{}{a:02x}", hex(Color32::from_rgb(r, g, b)))
}

/// What a hexadecimal says.
#[derive(Debug, PartialEq)]
struct Read {
    colour: Color32,
    alpha: Option<u8>,
    /// Two digits to a part, and not one.
    whole: bool,
}

/// A colour of three or six digits, or of four or eight with its alpha; the `#`
/// may be there or not.
fn read(text: &str) -> Option<Read> {
    // Two where one was pasted after the one of the field.
    let text = text.trim().trim_start_matches('#');
    let digits: Option<Vec<u8>> = text
        .chars()
        .map(|c| c.to_digit(16).map(|digit| digit as u8))
        .collect();
    let digits = digits?;
    let whole = digits.len() > 4;
    let parts: Vec<u8> = match digits.len() {
        3 | 4 => digits.iter().map(|digit| digit * 17).collect(),
        6 | 8 => digits.chunks(2).map(|two| two[0] * 16 + two[1]).collect(),
        _ => return None,
    };
    Some(Read {
        colour: Color32::from_rgb(parts[0], parts[1], parts[2]),
        alpha: parts.get(3).copied(),
        whole,
    })
}

/// One colour in its three ways. The hue is in degrees, the others from 0 to 1.
#[derive(Clone, Copy)]
struct Mix {
    colour: Color32,
    hsv: [f32; 3],
    hsl: [f32; 3],
}

impl Mix {
    fn of(colour: Color32) -> Self {
        let mut mix = Self {
            colour,
            hsv: [0.0; 3],
            hsl: [0.0; 3],
        };
        mix.set_colour(colour);
        mix
    }

    fn set_colour(&mut self, colour: Color32) {
        let [r, g, b] = [colour.r(), colour.g(), colour.b()].map(|part| f32::from(part) / 255.0);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let range = most - least;
        let hue = if range == 0.0 {
            self.hsv[0]
        } else if most == r {
            60.0 * ((g - b) / range).rem_euclid(6.0)
        } else if most == g {
            60.0 * ((b - r) / range + 2.0)
        } else {
            60.0 * ((r - g) / range + 4.0)
        };
        let s = if most == 0.0 {
            self.hsv[1]
        } else {
            range / most
        };
        self.set_hsv([hue, s, most]);
        // As it came, and not as it comes back from the numbers.
        self.colour = colour;
    }

    fn set_hsv(&mut self, hsv: [f32; 3]) {
        let [h, s, v] = hsv;
        let l = v * (1.0 - s / 2.0);
        let room = l.min(1.0 - l);
        // Black and white are of every saturation.
        let s = if room <= 0.0 {
            self.hsl[1]
        } else {
            (v - l) / room
        };
        self.hsv = hsv;
        self.hsl = [h, s.clamp(0.0, 1.0), l];
        self.colour = rgb_of_hsv(hsv);
    }

    fn set_hsl(&mut self, hsl: [f32; 3]) {
        let [h, s, l] = hsl;
        let v = l + s * l.min(1.0 - l);
        let s = if v <= 0.0 {
            self.hsv[1]
        } else {
            2.0 * (1.0 - l / v)
        };
        self.hsl = hsl;
        self.hsv = [h, s.clamp(0.0, 1.0), v];
        self.colour = rgb_of_hsv(self.hsv);
    }
}

fn rgb_of_hsv([h, s, v]: [f32; 3]) -> Color32 {
    let part = |from: f32| {
        let k = (from + h / 60.0).rem_euclid(6.0);
        let part = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (part * 255.0).round() as u8
    };
    Color32::from_rgb(part(5.0), part(3.0), part(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton};

    #[test]
    fn known_colours_have_their_known_numbers() {
        // Of CSS: crimson, teal and the orange of its own name.
        for (rgb, hsv, hsl) in [
            ([220, 20, 60], [348.0, 91.0, 86.0], [348.0, 83.0, 47.0]),
            ([0, 128, 128], [180.0, 100.0, 50.0], [180.0, 100.0, 25.0]),
            ([255, 165, 0], [39.0, 100.0, 100.0], [39.0, 100.0, 50.0]),
        ] {
            let [r, g, b] = rgb;
            let mix = Mix::of(Color32::from_rgb(r, g, b));
            assert_eq!(percent(mix.hsv).map(f32::round), hsv);
            assert_eq!(percent(mix.hsl).map(f32::round), hsl);
        }
    }

    #[test]
    fn every_way_leads_back_to_the_same_colour() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let colour = Color32::from_rgb(r, g, b);
                    let mut mix = Mix::of(colour);
                    mix.set_hsv(mix.hsv);
                    assert_eq!(mix.colour, colour);
                    mix.set_hsl(mix.hsl);
                    assert_eq!(mix.colour, colour);
                    let back = Read {
                        colour,
                        alpha: None,
                        whole: true,
                    };
                    assert_eq!(read(&hex(colour)), Some(back));
                }
            }
        }
    }

    #[test]
    fn a_walk_through_black_white_and_grey_keeps_the_colour() {
        let teal = Mix::of(Color32::from_rgb(40, 160, 150));
        let mut mix = teal;
        let [h, s, l] = mix.hsl;
        for end in [0.0, 1.0] {
            mix.set_hsl([h, s, end]);
            mix.set_hsl([mix.hsl[0], mix.hsl[1], l]);
            assert_eq!(mix.colour, teal.colour);
        }
        let [h, s, v] = mix.hsv;
        mix.set_hsv([h, s, 0.0]);
        mix.set_hsv([mix.hsv[0], mix.hsv[1], v]);
        assert_eq!(mix.colour, teal.colour);
        mix.set_colour(Color32::from_gray(90));
        assert!((mix.hsv[0] - h).abs() < 0.01);
    }

    #[test]
    fn a_hexadecimal_has_one_or_two_digits_to_a_part() {
        let colour = Color32::from_rgb(255, 170, 0);
        for (text, alpha, whole) in [
            ("#ffaa00", None, true),
            (" FFAA00 ", None, true),
            ("##ffaa00", None, true),
            ("fa0", None, false),
            ("#fa08", Some(0x88), false),
            ("#ffaa0080", Some(0x80), true),
        ] {
            let said = Read {
                colour,
                alpha,
                whole,
            };
            assert_eq!(read(text), Some(said), "{text}");
        }
        for text in ["", "#", "ffaa0", "ffaa000", "ggg", "éé"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_percent_of_alpha_comes_back() {
        for percent in 0..=100 {
            let back = to_percent(of_percent(percent as f32));
            assert_eq!(back.round(), percent as f32);
        }
    }

    /// A mixer 200 wide in a window of its own.
    struct Panel {
        ctx: egui::Context,
        value: Color32,
        /// Of the mixer that has one.
        alpha: Option<u8>,
    }

    impl Panel {
        fn new(value: Color32) -> Self {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut panel = Self {
                ctx,
                value,
                alpha: None,
            };
            panel.pass(vec![]);
            panel
        }

        fn pass(&mut self, events: Vec<Event>) {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
                ..Default::default()
            };
            let (value, alpha) = (&mut self.value, &mut self.alpha);
            let _ = self.ctx.run_ui(input, |ui| {
                ui.set_max_width(200.0);
                let before = *value;
                let Some(alpha) = alpha else {
                    assert_eq!(mixer(ui, "it", value), *value != before);
                    return;
                };
                let was = [before.r(), before.g(), before.b(), *alpha];
                let mut four = was;
                assert_eq!(mixer_alpha(ui, "it", &mut four), four != was);
                *value = Color32::from_rgb(four[0], four[1], four[2]);
                *alpha = four[3];
            });
        }

        fn click(&mut self, pos: Pos2) {
            self.pass(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.pass(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.pass(vec![]);
        }

        fn key(&mut self, key: Key) {
            self.pass(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
            self.pass(vec![]);
        }
    }

    #[test]
    fn the_square_and_the_bar_choose() {
        let mut panel = Panel::new(Color32::RED);
        // The bar, a third of its way: green.
        panel.click(pos2(200.0 / 3.0, SQUARE + 8.0 + BAR / 2.0));
        assert_eq!(panel.value, Color32::GREEN);
        // The middle of the square: half of each.
        panel.click(pos2(100.0, SQUARE / 2.0));
        assert_eq!(panel.value, Color32::from_rgb(64, 128, 64));
        panel.key(Key::ArrowUp);
        assert_eq!(panel.value, Color32::from_rgb(65, 130, 65));
    }

    #[test]
    fn a_typed_hexadecimal_takes_the_place_of_the_old() {
        let field = pos2(50.0, SQUARE + 8.0 + BAR + 8.0 + 11.0);
        let mut panel = Panel::new(Color32::RED);
        panel.click(field);
        panel.pass(vec![Event::Text("0a0".into())]);
        assert_eq!(panel.value, Color32::RED, "three may be half of six");
        panel.key(Key::Enter);
        assert_eq!(panel.value, Color32::from_rgb(0, 170, 0));
        panel.click(field);
        panel.pass(vec![Event::Paste("#3A63D8".into())]);
        assert_eq!(panel.value, Color32::from_rgb(0x3a, 0x63, 0xd8));
        panel.pass(vec![Event::Text("zz".into())]);
        panel.key(Key::Enter);
        assert_eq!(panel.value, Color32::from_rgb(0x3a, 0x63, 0xd8));
    }

    #[test]
    fn the_alpha_fades_and_leaves_the_colour() {
        let orange = Color32::from_rgb(243, 114, 44);
        let bar = SQUARE + 8.0 + BAR + 8.0 + BAR / 2.0;
        let mut panel = Panel::new(orange);
        panel.alpha = Some(255);
        panel.click(pos2(0.0, bar));
        assert_eq!((panel.value, panel.alpha), (orange, Some(0)));
        panel.key(Key::ArrowRight);
        assert_eq!((panel.value, panel.alpha), (orange, Some(3)));

        let field = pos2(50.0, bar + BAR / 2.0 + 8.0 + 11.0);
        panel.click(field);
        panel.pass(vec![Event::Paste("#3a63d880".into())]);
        let blue = Color32::from_rgb(0x3a, 0x63, 0xd8);
        assert_eq!((panel.value, panel.alpha), (blue, Some(0x80)));
        panel.key(Key::Enter);
        for _ in 0..30 {
            // Far enough from the last click to be no double one.
            panel.pass(vec![]);
        }
        panel.click(field);
        panel.pass(vec![Event::Paste("#f3722c".into())]);
        assert_eq!((panel.value, panel.alpha), (orange, Some(0x80)));
    }

    #[test]
    fn an_opaque_colour_takes_no_alpha() {
        let mut panel = Panel::new(Color32::RED);
        panel.click(pos2(50.0, SQUARE + 8.0 + BAR + 8.0 + 11.0));
        panel.pass(vec![Event::Paste("#3a63d880".into())]);
        panel.key(Key::Enter);
        assert_eq!(panel.value, Color32::RED);
    }
}
