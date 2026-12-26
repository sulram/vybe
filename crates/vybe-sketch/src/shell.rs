//! THE SHELL — the sketch in its window: opens it, draws each frame, and turns
//! the window's events into the core's own [`Event`]s. Hidden from the sketch,
//! like everything that isn't a knob.

use std::path::PathBuf;

use vybe_window::{App, Context, Frame, Next, Setup};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};

use crate::gpu::State;
use crate::input::{Binding, Event, Inputs, Io, Key, Value};
use crate::recipe::Recipe;
use crate::stage::{Clock, Render, Warp};

/// Whatever describes the picture, frame after frame.
pub(crate) enum Source {
    /// A chain, described once.
    Still(Recipe),
    /// A live sketch: the chain as a function, re-described whenever a tuned
    /// knob changes.
    Live(Box<dyn Fn() -> Recipe>),
    /// A performance: re-described *every* frame, from the inputs and the
    /// clock (the patch player).
    Play(Box<dyn Perform>),
}

/// Something that turns this frame's inputs and time into a recipe, holding
/// whatever state that takes (ramps, gates, which scene is showing).
pub(crate) trait Perform {
    fn frame(&mut self, inputs: &Inputs, time: f32, dt: f32) -> Recipe;
    /// This run is headless: no clock of its own, no sound, and whatever plays
    /// must give the frame that belongs at exactly the asked time.
    fn offline(&mut self) {}
    /// The image files it will show — loaded before the first frame.
    fn media(&self) -> Vec<PathBuf>;
}

/// Everything a run needs: what to show, who is listening, and the window's
/// wishes. Built by the terminal links and by `Stage`.
pub(crate) struct Show {
    pub source: Source,
    pub bindings: Vec<Box<dyn Binding>>,
    /// Logical window size.
    pub size: [f32; 2],
    /// The picture's own size in pixels, when it has one apart from its output
    /// — a square face on a 16:10 projector. The [`Warp`] lands it there, so a
    /// keystone's corners are the *picture's* corners. `None`: the picture is
    /// the output, whatever size that turns out to be.
    pub picture: Option<[u32; 2]>,
    pub title: Option<String>,
    /// Open on the whole screen, borderless.
    pub fullscreen: bool,
}

impl Show {
    pub(crate) fn new(source: Source) -> Self {
        Self {
            source,
            bindings: Vec::new(),
            size: [800.0, 800.0],
            picture: None,
            title: None,
            fullscreen: false,
        }
    }

    /// The recipe for this frame, or `None` when the picture's description
    /// hasn't changed (the GPU keeps animating it on its own).
    pub(crate) fn describe(
        &mut self,
        inputs: &Inputs,
        time: f32,
        dt: f32,
        first: bool,
    ) -> Option<Recipe> {
        match &mut self.source {
            Source::Still(recipe) => first.then(|| recipe.clone()),
            // A knob turned since last frame? Re-describe the sketch. (Taken
            // on the first frame too: describing registers the knobs.)
            Source::Live(sketch) => (crate::tune::take_dirty() || first).then(sketch),
            Source::Play(player) => Some(player.frame(inputs, time, dt)),
        }
    }

    /// Where the picture rests before anyone calibrates it: the whole output —
    /// or, with a size of its own, contained in an output of this shape.
    pub(crate) fn rest(&self, output: [f32; 2]) -> Warp {
        match self.picture {
            Some([w, h]) => Warp::fit([w as f32, h as f32], output),
            None => Warp::default(),
        }
    }

    pub(crate) fn media(&self) -> Vec<PathBuf> {
        match &self.source {
            Source::Play(player) => player.media(),
            _ => Vec::new(),
        }
    }

    /// Runs the show: in a window — or, when `VYBE_RENDER` is set, headless to
    /// PNGs, so every sketch can be rendered without a line of its own.
    pub(crate) fn run(self) {
        match Render::from_env() {
            Some(render) => match render.run(self) {
                Ok(frames) => frames.iter().for_each(|f| println!("{}", f.display())),
                Err(e) => eprintln!("vybe: {e}"),
            },
            None => {
                if let Err(e) = self.open() {
                    eprintln!("vybe: {e}");
                }
            }
        }
    }

    fn open(mut self) -> Result<(), vybe_window::Error> {
        let clock = Clock::wall();
        let inputs = Inputs::default();
        let recipe = self
            .describe(&inputs, 0.0, 0.0, true)
            .unwrap_or(Recipe::Shapes(Vec::new()));
        let title = self.title.as_deref().unwrap_or(recipe.title());
        let setup = Setup::new(title).size(self.size[0], self.size[1]);
        setup.run(move |cx| {
            if self.fullscreen {
                set_fullscreen(cx, true);
            }
            #[allow(unused_mut)]
            let mut state = State::new(cx, recipe, self.picture, self.size);
            state.engine().preload(&self.media());

            // A live sketch with picked knobs gets the tweak panel — an Overlay
            // like any other; the core below this point knows nothing of egui.
            #[cfg(feature = "tweak")]
            if matches!(self.source, Source::Live(_)) && crate::tune::any() {
                state.set_overlay(Box::new(crate::tweak::Panel::new(
                    cx.device(),
                    cx.format(),
                    cx.window(),
                )));
            }
            Ok(Player {
                warp: self.rest(self.size),
                show: self,
                state,
                clock,
                inputs,
                pointer: [1e9, 1e9],
                shift: false,
                last: (0.0, 0.0),
                fullscreen: None,
            })
        })
    }
}

/// The show on its window: each frame drawn, and the window's events routed to
/// the [`State`] and the bindings.
struct Player {
    show: Show,
    state: State,
    clock: Clock,
    inputs: Inputs,
    warp: Warp,
    /// Where the pointer last was, scene space.
    pointer: [f32; 2],
    shift: bool,
    /// The last frame's (time, dt) — what an event between frames is stamped with.
    last: (f32, f32),
    /// A binding asked for (or out of) the whole screen; applied next frame.
    fullscreen: Option<bool>,
}

impl Player {
    /// Hands an event to every binding, and mirrors it into the inputs.
    fn dispatch(&mut self, event: Event) {
        match event {
            Event::Key {
                key,
                pressed,
                repeat,
                ..
            } => {
                let held = if pressed { 1.0 } else { 0.0 };
                self.inputs
                    .set(&format!("/key/{}", key.name()), Value::Num(held));
                if pressed && !repeat {
                    crate::tune::cycle(key);
                }
            }
            Event::Pointer { at } => {
                self.inputs.set("/mouse/x", Value::Num(at[0]));
                self.inputs.set("/mouse/y", Value::Num(at[1]));
            }
            Event::Button { pressed, .. } => {
                let held = if pressed { 1.0 } else { 0.0 };
                self.inputs.set("/mouse/down", Value::Num(held));
            }
        }
        let mut io = Io {
            inputs: &mut self.inputs,
            warp: &mut self.warp,
            time: self.last.0,
            dt: self.last.1,
            title: None,
            fullscreen: None,
        };
        for binding in &mut self.show.bindings {
            binding.event(&event, &mut io);
        }
        self.fullscreen = io.fullscreen.or(self.fullscreen);
    }

    /// The bindings' turn: the clock moves, and each may change the inputs, the
    /// warp and the window.
    fn hear(&mut self, cx: &mut Context) {
        let (time, dt) = self.clock.tick();
        self.last = (time, dt);
        let mut io = Io {
            inputs: &mut self.inputs,
            warp: &mut self.warp,
            time,
            dt,
            title: None,
            fullscreen: None,
        };
        for binding in &mut self.show.bindings {
            binding.frame(&mut io);
        }
        if let Some(title) = io.title.take() {
            cx.window().set_title(&title);
        }
        if let Some(whole) = io.fullscreen.or(self.fullscreen.take()) {
            set_fullscreen(cx, whole);
        }
    }
}

impl App for Player {
    fn frame(&mut self, frame: &mut Frame<'_>) -> Next {
        self.hear(frame.cx);
        let (time, dt) = self.last;
        if let Some(recipe) = self.show.describe(&self.inputs, time, dt, false) {
            self.state.engine().set_recipe(recipe);
        }
        self.state.set_warp(self.warp);
        self.state.render(frame, time, dt);
        Next::Now
    }

    /// With no frame to draw the bindings still have their turn: a remote may
    /// ask a hidden window to come back.
    fn turn(&mut self, cx: &mut Context) {
        if cx.is_hidden() {
            self.hear(cx);
        }
    }

    fn event(&mut self, cx: &mut Context, event: &WindowEvent) {
        // The overlay sees events first; when it consumes one (pointer over
        // a slider), the scene's mouse doesn't move.
        let consumed = self.state.overlay_event(cx.window(), event);

        match event {
            WindowEvent::Resized(_) => self.state.resize(cx.size()),
            WindowEvent::ModifiersChanged(mods) => {
                self.shift = mods.state().contains(ModifiersState::SHIFT);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = self.state.pointer(*position, consumed);
                if !consumed {
                    self.dispatch(Event::Pointer { at: self.pointer });
                }
            }
            // Cursor left the window → the mouse signal returns to rest, so
            // at(mouse())/grow(mouse()) don't freeze at the last edge position.
            WindowEvent::CursorLeft { .. } => self.state.rest_mouse(),
            WindowEvent::MouseInput {
                state: button_state,
                button: MouseButton::Left,
                ..
            } if !consumed => self.dispatch(Event::Button {
                pressed: *button_state == ElementState::Pressed,
                at: self.pointer,
            }),
            // The way out that needs no remote: Escape leaves the whole screen.
            WindowEvent::KeyboardInput { event: key, .. }
                if key.logical_key == WinitKey::Named(NamedKey::Escape)
                    && key.state == ElementState::Pressed
                    && cx.is_fullscreen() =>
            {
                set_fullscreen(cx, false);
            }
            WindowEvent::KeyboardInput { event: key, .. } if !consumed => {
                if let Some(named) = translate(&key.logical_key) {
                    self.dispatch(Event::Key {
                        key: named,
                        pressed: key.state == ElementState::Pressed,
                        repeat: key.repeat,
                        shift: self.shift,
                    });
                }
            }
            _ => {}
        }
    }
}

/// The whole screen, borderless, on whichever monitor the window is on — with
/// the cursor out of the picture — or back to a window.
fn set_fullscreen(cx: &mut Context, whole: bool) {
    cx.set_fullscreen(whole);
    cx.window().set_cursor_visible(!whole);
}

/// winit's key -> ours. Keys we have no name for are simply not events.
fn translate(key: &WinitKey) -> Option<Key> {
    Some(match key {
        WinitKey::Named(NamedKey::ArrowLeft) => Key::Left,
        WinitKey::Named(NamedKey::ArrowRight) => Key::Right,
        WinitKey::Named(NamedKey::ArrowUp) => Key::Up,
        WinitKey::Named(NamedKey::ArrowDown) => Key::Down,
        WinitKey::Named(NamedKey::Tab) => Key::Tab,
        WinitKey::Named(NamedKey::Space) => Key::Space,
        WinitKey::Named(NamedKey::Enter) => Key::Enter,
        WinitKey::Named(NamedKey::Escape) => Key::Escape,
        WinitKey::Character(text) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(' '), None) => Key::Space,
                (Some(c), None) => Key::Char(c.to_ascii_lowercase()),
                _ => return None,
            }
        }
        _ => return None,
    })
}
