//! The menu bar macOS keeps at the top of the screen.

use winit::event_loop::EventLoopProxy;
use winit::keyboard::{KeyCode, ModifiersState};

/// The menu bar of a program on macOS, where a program is expected to have one.
/// What is chosen in it comes as a message, `M`, to
/// [`App::message`](crate::App::message). Elsewhere it is nothing, and the
/// program offers the same in its window.
///
/// The first menu has the name of the program and what every program has there:
/// `About`, the hiding of windows, and `Quit`.
///
/// ```no_run
/// use vybe_window::winit::keyboard::{KeyCode, ModifiersState};
/// use vybe_window::{Lines, Menu};
///
/// #[derive(Clone)]
/// enum Ask { About, Open }
///
/// let open = (ModifiersState::SUPER, KeyCode::KeyO);
/// let menu = Menu::new("Blue")
///     .about(Ask::About)
///     .list("File", Lines::new().keyed("Open…", open, Ask::Open).between().close());
/// ```
#[derive(Clone, Debug)]
#[must_use = "it is there once shown, by `Context::set_menu` or `show`"]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Menu<M> {
    name: String,
    about: Option<M>,
    own: Lines<M>,
    lists: Vec<(String, Lines<M>)>,
}

/// The lines of one menu, from the top.
#[derive(Clone, Debug)]
#[must_use = "it goes in a `Menu`"]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Lines<M>(Vec<Line<M>>);

#[derive(Clone, Debug)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Line<M> {
    Says(String, Option<(ModifiersState, KeyCode)>, M),
    Between,
    Close,
}

/// A menu in the bar: it is there while this is kept.
#[must_use = "the menu leaves with it"]
pub struct Shown {
    #[cfg(target_os = "macos")]
    _menu: muda::Menu,
}

impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shown")
    }
}

impl<M> Default for Lines<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> Lines<M> {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// A line that sends a message.
    pub fn line(mut self, text: impl Into<String>, message: M) -> Self {
        self.0.push(Line::Says(text.into(), None, message));
        self
    }

    /// A line that its keys choose too. They are the menu's: the window does not
    /// hear of them.
    pub fn keyed(
        mut self,
        text: impl Into<String>,
        keys: (ModifiersState, KeyCode),
        message: M,
    ) -> Self {
        self.0.push(Line::Says(text.into(), Some(keys), message));
        self
    }

    /// A thin rule between two lines.
    pub fn between(mut self) -> Self {
        self.0.push(Line::Between);
        self
    }

    /// The system's own line that closes the window.
    pub fn close(mut self) -> Self {
        self.0.push(Line::Close);
        self
    }
}

impl<M> Menu<M> {
    /// A menu for the program of this name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            about: None,
            own: Lines::new(),
            lists: Vec::new(),
        }
    }

    /// What `About` sends. Without it, the system's own panel opens.
    pub fn about(mut self, message: M) -> Self {
        self.about = Some(message);
        self
    }

    /// Lines of the program in its first menu, under `About`.
    pub fn own(mut self, lines: Lines<M>) -> Self {
        self.own = lines;
        self
    }

    /// Another menu, after those there are.
    pub fn list(mut self, name: impl Into<String>, lines: Lines<M>) -> Self {
        self.lists.push((name.into(), lines));
        self
    }
}

impl<M: Clone + Send + Sync + 'static> Menu<M> {
    /// Puts it in the bar, for a program that owns its loop. In the loop of a
    /// [`Setup`](crate::Setup), it is [`Context::set_menu`](crate::Context::set_menu).
    ///
    /// It is called once the loop runs, as from `resumed`: before that the
    /// system puts its own bar over it. A program shows one menu while it runs.
    #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
    pub fn show(self, proxy: &EventLoopProxy<M>) -> Shown {
        #[cfg(target_os = "macos")]
        return Shown {
            _menu: bar::show(self, proxy.clone()),
        };
        #[cfg(not(target_os = "macos"))]
        Shown {}
    }
}

#[cfg(target_os = "macos")]
mod bar {
    use muda::accelerator::{Accelerator, Code, Modifiers};
    use muda::{AboutMetadata, IsMenuItem, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

    use super::{EventLoopProxy, KeyCode, Line, Lines, Menu, ModifiersState};

    /// The keys, in the words of the menu. The names of a key are the same in both.
    pub(super) fn keys((held, key): (ModifiersState, KeyCode)) -> Option<Accelerator> {
        let code: Code = format!("{key:?}").parse().ok()?;
        let each = [
            (ModifiersState::SUPER, Modifiers::SUPER),
            (ModifiersState::SHIFT, Modifiers::SHIFT),
            (ModifiersState::ALT, Modifiers::ALT),
            (ModifiersState::CONTROL, Modifiers::CONTROL),
        ];
        let held = each.into_iter().filter(|(ours, _)| held.contains(*ours));
        let held = held.fold(Modifiers::empty(), |all, (_, theirs)| all | theirs);
        Some(Accelerator::new(Some(held), code))
    }

    /// Adds the lines, and what each says to `says`: its place there is its id.
    fn fill<M>(menu: &Submenu, lines: Lines<M>, says: &mut Vec<M>) {
        for line in lines.0 {
            match line {
                Line::Says(text, held, message) => {
                    let id = says.len().to_string();
                    says.push(message);
                    let held = held.and_then(keys);
                    add(menu, &MenuItem::with_id(id, text, true, held));
                }
                Line::Between => add(menu, &PredefinedMenuItem::separator()),
                Line::Close => add(menu, &PredefinedMenuItem::close_window(None)),
            }
        }
    }

    fn add(menu: &Submenu, line: &dyn IsMenuItem) {
        menu.append(line).expect("a menu takes a line of its kind");
    }

    pub(super) fn show<M: Clone + Send + Sync + 'static>(
        menu: Menu<M>,
        proxy: EventLoopProxy<M>,
    ) -> muda::Menu {
        let mut says = Vec::new();
        let bar = muda::Menu::new();
        let first = Submenu::new(&menu.name, true);
        let about = format!("About {}", menu.name);
        match menu.about {
            Some(message) => fill(&first, Lines::new().line(about, message), &mut says),
            None => {
                let system = AboutMetadata::default();
                add(
                    &first,
                    &PredefinedMenuItem::about(Some(&about), Some(system)),
                );
            }
        }
        add(&first, &PredefinedMenuItem::separator());
        if !menu.own.0.is_empty() {
            fill(&first, menu.own.between(), &mut says);
        }
        add(
            &first,
            &PredefinedMenuItem::hide(Some(&format!("Hide {}", menu.name))),
        );
        add(&first, &PredefinedMenuItem::hide_others(None));
        add(&first, &PredefinedMenuItem::show_all(None));
        add(&first, &PredefinedMenuItem::separator());
        add(
            &first,
            &PredefinedMenuItem::quit(Some(&format!("Quit {}", menu.name))),
        );
        bar.append(&first).expect("a bar takes a menu");
        for (name, lines) in menu.lists {
            let list = Submenu::new(name, true);
            fill(&list, lines, &mut says);
            bar.append(&list).expect("a bar takes a menu");
        }
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let place = event.id().as_ref().parse::<usize>().ok();
            if let Some(message) = place.and_then(|place| says.get(place)) {
                // A loop that is over takes nothing, and the program with it.
                let _ = proxy.send_event(message.clone());
            }
        }));
        bar.init_for_nsapp();
        bar
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_keys_of_the_window_are_the_keys_of_the_menu() {
            let both = ModifiersState::SUPER | ModifiersState::SHIFT;
            let ours = keys((both, KeyCode::KeyS)).unwrap();
            assert_eq!(ours, "super+shift+KeyS".parse().unwrap());
            for key in [KeyCode::Comma, KeyCode::Digit0, KeyCode::ArrowLeft] {
                assert!(keys((both, key)).is_some(), "{key:?}");
            }
        }
    }
}
