//! The least a window needs: a colour that breathes. F fills the screen, and
//! Space holds it, when the window costs nothing.

use vybe_window::winit::event::{ElementState, WindowEvent};
use vybe_window::winit::keyboard::{Key, NamedKey};
use vybe_window::{App, Context, Error, Frame, Next, Setup, wgpu};

#[derive(Default)]
struct Pulse {
    time: f32,
    held: bool,
}

impl App for Pulse {
    fn frame(&mut self, frame: &mut Frame<'_>) -> Next {
        if !self.held {
            self.time += frame.dt;
        }
        let light = f64::from(0.5 + 0.5 * self.time.sin());
        let colour = wgpu::Color {
            r: 0.02,
            g: 0.1 * light,
            b: 0.3 * light,
            a: 1.0,
        };
        drop(vybe_core::pass::begin(
            &mut frame.encoder,
            &frame.view,
            "pulse",
            colour,
        ));
        if self.held { Next::Wait } else { Next::Now }
    }

    fn event(&mut self, cx: &mut Context, event: &WindowEvent) {
        let WindowEvent::KeyboardInput { event, .. } = event else {
            return;
        };
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }
        match event.logical_key.as_ref() {
            Key::Character("f" | "F") => cx.toggle_fullscreen(),
            Key::Named(NamedKey::Space) => self.held = !self.held,
            Key::Named(NamedKey::Escape) => cx.exit(),
            _ => {}
        }
    }
}

fn main() -> Result<(), Error> {
    Setup::new("Pulse")
        .size(640.0, 400.0)
        .run(|_| Ok(Pulse::default()))
}
