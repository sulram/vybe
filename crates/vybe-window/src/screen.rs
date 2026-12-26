//! The screens of the machine, and a window that covers one: what a show asks of
//! a window, and a tool seldom does.

use winit::dpi::PhysicalPosition;
use winit::monitor::MonitorHandle;
use winit::window::Window;

/// A screen, by a name a person can choose and a file can keep.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Screen {
    /// As winit has it from the system: on macOS, the number of its model. Two
    /// of one name are told apart by a number.
    pub name: String,
    pub monitor: MonitorHandle,
}

/// The screens there are now, the main one first and the others from left to
/// right. One may come or go at any time: ask again every second or two.
pub fn screens(window: &Window) -> Vec<Screen> {
    let main = window.primary_monitor();
    let mut all: Vec<_> = window.available_monitors().collect();
    all.sort_by_key(|monitor| {
        let at = monitor.position();
        (Some(monitor) != main.as_ref(), at.x, at.y)
    });
    let names = all.iter().map(|monitor| monitor.name());
    let names = numbered(names.map(|name| name.unwrap_or_else(|| "Screen".to_string())));
    let made = names.into_iter().zip(all);
    made.map(|(name, monitor)| Screen { name, monitor })
        .collect()
}

/// Names with a number after each that was there before.
fn numbered(names: impl Iterator<Item = String>) -> Vec<String> {
    let names: Vec<String> = names.collect();
    let told = names.iter().enumerate().map(|(i, name)| {
        match names[..i].iter().filter(|before| *before == name).count() {
            0 => name.clone(),
            before => format!("{name} ({})", before + 1),
        }
    });
    told.collect()
}

/// Puts a window on a screen, half way down, and from its left edge at 0 to its
/// right at 1. On Wayland a window goes where the system says.
pub fn place(window: &Window, on: &MonitorHandle, across: f32) {
    let (at, room, size) = (on.position(), on.size(), window.outer_size());
    let left = room.width.saturating_sub(size.width) as f32 * across.clamp(0.0, 1.0);
    let top = room.height.saturating_sub(size.height) / 2;
    window.set_outer_position(PhysicalPosition::new(at.x + left as i32, at.y + top as i32));
}

/// Covers a screen with a window and no border, or with `None` gives the window
/// back as it was, from any full screen.
///
/// On macOS it covers the screen where it stands, with no space of its own:
/// nothing slides, and the program's other windows stay on their screens. For the
/// full screen a person expects of a tool there, with its space, use
/// [`Context::set_fullscreen`](crate::Context::set_fullscreen).
///
/// Call it with no picture of the window in hand: its size changes.
pub fn cover(window: &Window, on: Option<&MonitorHandle>) {
    let Some(on) = on else {
        // Asked in the middle of the way in, winit does it after.
        window.set_fullscreen(None);
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::WindowExtMacOS;
            window.set_simple_fullscreen(false);
        }
        return;
    };
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowExtMacOS;
        // It covers the screen it is on, and moves only as a window.
        if window.current_monitor().as_ref() != Some(on) {
            window.set_simple_fullscreen(false);
            place(window, on, 0.5);
        }
        window.set_simple_fullscreen(true);
    }
    #[cfg(not(target_os = "macos"))]
    window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(
        on.clone(),
    ))));
}

/// Whether the window has the whole of a screen, by [`cover`] or as the system
/// does it.
pub fn covers(window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowExtMacOS;
        if window.simple_fullscreen() {
            return true;
        }
    }
    window.fullscreen().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screens_of_one_name_are_told_apart_and_a_longer_name_is_another() {
        let names = ["LG", "LG HDR", "LG", "LG"].map(String::from);
        let told = numbered(names.into_iter());
        assert_eq!(told, ["LG", "LG HDR", "LG (2)", "LG (3)"]);
    }
}
