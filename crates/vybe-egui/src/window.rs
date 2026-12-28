//! A window that is an interface and nothing else: the surface, the loop and
//! the clock, for a tool or a gallery. A program that draws a scene under its
//! panels opens its window with `vybe-window` and uses [`Panel`] directly.
//!
//! A program opens more windows by egui's own call, in every frame they
//! should be there: `ctx.show_viewport_deferred`. Each has its input and its
//! pace, and they share the device, the fonts and the pictures.

use std::sync::Arc;
use std::time::Duration;

use egui::{OrderedViewportIdMap, ViewportId, ViewportOutput};
pub use vybe_window::Error;
use vybe_window::{Gpu, Instant, Opening, Pane, RETRY};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::Panel;

/// What every window shares.
struct Shared {
    gpu: Gpu,
    panel: Panel,
}

/// One window, and the viewport of egui it shows.
struct Shown {
    id: ViewportId,
    pane: Pane,
    /// What draws it; the first window is drawn by the program itself.
    ui: Option<Arc<egui::DeferredViewportUiCallback>>,
    info: egui::ViewportInfo,
    /// When it is drawn again with no event.
    next: Option<Instant>,
}

struct App<F> {
    title: String,
    size: [f32; 2],
    ui: F,
    /// The GPU, until it is there: at once, but in a browser.
    opening: Option<Opening>,
    shared: Option<Shared>,
    /// The first is the program's: the others close with it.
    windows: Vec<Shown>,
    failed: Option<Error>,
}

/// Opens a window of `size` points and draws `ui` in it until it closes. It
/// draws when an event comes or egui asks, so a still window costs nothing. On
/// macOS, `Quit` in the menu ends the process before this returns.
///
/// In a browser, by `cargo web`, it fills the page and never returns, and the other windows of the
/// program are drawn inside this one.
pub fn run(title: &str, size: [f32; 2], ui: impl FnMut(&mut egui::Ui)) -> Result<(), Error> {
    let mut app = App {
        title: title.to_string(),
        size,
        ui,
        opening: None,
        shared: None,
        windows: Vec::new(),
        failed: None,
    };
    let event_loop = EventLoop::new().map_err(Error::Loop)?;
    event_loop.run_app(&mut app).map_err(Error::Loop)?;
    app.failed.map_or(Ok(()), Err)
}

impl Shown {
    fn new(id: ViewportId, pane: Pane) -> Self {
        pane.window().request_redraw();
        Self {
            id,
            pane,
            ui: None,
            info: Default::default(),
            next: None,
        }
    }
}

impl<F: FnMut(&mut egui::Ui)> App<F> {
    fn fail(&mut self, event_loop: &ActiveEventLoop, why: Error) {
        #[cfg(target_arch = "wasm32")]
        vybe_window::tell(&why);
        self.failed = Some(why);
        event_loop.exit();
    }

    /// Makes the interface, once the GPU is there.
    fn arrive(&mut self, event_loop: &ActiveEventLoop) {
        let Some(opened) = self.opening.as_ref().and_then(Opening::take) else {
            return;
        };
        self.opening = None;
        match opened {
            Ok((gpu, mut pane)) => {
                if cfg!(windows) {
                    pane.show_when_drawn();
                }
                let panel = Panel::new(&gpu.device, pane.format(), pane.window());
                // A viewport is a window of the system, not one drawn in this.
                // A browser has one window, and draws them in it.
                let embed = cfg!(target_arch = "wasm32");
                panel.ctx().set_embed_viewports(embed);
                self.shared = Some(Shared { gpu, panel });
                self.windows.push(Shown::new(ViewportId::ROOT, pane));
            }
            Err(e) => self.fail(event_loop, e),
        }
    }

    /// Draws one window, and says what egui asks of them all.
    fn frame(&mut self, at: usize) -> Option<OrderedViewportIdMap<ViewportOutput>> {
        let (Some(Shared { gpu, panel }), Some(shown)) =
            (&mut self.shared, self.windows.get_mut(at))
        else {
            return None;
        };
        let Some(picture) = shown.pane.next(gpu) else {
            shown.next = Some(Instant::now() + RETRY);
            return None;
        };
        let view = shown.pane.view(&picture);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let asked = panel.frame_in(
            shown.id,
            shown.pane.window(),
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &view,
            shown.pane.size(),
            |ui| match &shown.ui {
                Some(show) => show(ui),
                None => (self.ui)(ui),
            },
        );
        gpu.queue.submit([encoder.finish()]);
        shown.pane.present(gpu, picture);
        Some(asked)
    }

    /// Opens the windows the program shows for the first time, closes the
    /// ones it no longer shows, and does what it asked of each.
    fn arrange(
        &mut self,
        event_loop: &ActiveEventLoop,
        drawn: ViewportId,
        shown: OrderedViewportIdMap<ViewportOutput>,
    ) {
        let Some(Shared { gpu, panel }) = &mut self.shared else {
            return;
        };
        self.windows.retain(|window| {
            let stays = window.id == ViewportId::ROOT || shown.contains_key(&window.id);
            if !stays {
                panel.detach(window.id);
            }
            stays
        });
        for (id, asked) in shown {
            let at = match self.windows.iter().position(|window| window.id == id) {
                Some(at) => at,
                None => {
                    // On Windows the window appears with its first picture,
                    // and not the white it is painted before it.
                    let hidden = asked.builder.visible != Some(false) && cfg!(windows);
                    let builder = match hidden {
                        true => asked.builder.clone().with_visible(false),
                        false => asked.builder.clone(),
                    };
                    let made = egui_winit::create_window(panel.ctx(), event_loop, &builder);
                    let Ok(window) = made.map(Arc::new) else {
                        continue;
                    };
                    let Ok(mut pane) = Pane::new(gpu, window) else {
                        continue;
                    };
                    // The first window alone waits for the screen: where a
                    // present holds the loop until the screen turns, as on
                    // Windows, each window that waited would take a turn from
                    // the others, and what one changes would reach the other
                    // a frame late.
                    pane.wait_for_screen(false);
                    if hidden {
                        pane.show_when_drawn();
                    }
                    panel.attach(id, pane.window());
                    self.windows.push(Shown::new(id, pane));
                    self.windows.len() - 1
                }
            };
            let window = &mut self.windows[at];
            window.ui = asked.viewport_ui_cb;
            egui_winit::process_viewport_commands(
                panel.ctx(),
                &mut window.info,
                asked.commands,
                window.pane.window(),
                &mut Vec::new(),
            );
            if asked.repaint_delay == Duration::ZERO {
                window.pane.window().request_redraw();
            } else if id == drawn {
                // A tooltip or a caret that blinks asks for a later frame.
                window.next = Instant::now().checked_add(asked.repaint_delay);
            }
        }
    }
}

impl<F: FnMut(&mut egui::Ui)> ApplicationHandler for App<F> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shared.is_some() || self.opening.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(winit::dpi::LogicalSize::new(self.size[0], self.size[1]))
            // On Windows it appears with its first picture, not the white
            // it is painted before it.
            .with_visible(!cfg!(windows));
        #[cfg(target_arch = "wasm32")]
        let attributes = vybe_window::filling(attributes);
        match event_loop.create_window(attributes) {
            Ok(window) => {
                self.opening = Some(Gpu::begin(event_loop, Arc::new(window)));
                self.arrive(event_loop);
            }
            Err(e) => self.fail(event_loop, Error::Window(e)),
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            let now = Instant::now();
            for window in &mut self.windows {
                if window.next.take_if(|next| *next <= now).is_some() {
                    window.pane.window().request_redraw();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.arrive(event_loop);
        let found = (self.windows.iter()).position(|window| window.pane.window().id() == id);
        let (Some(at), Some(Shared { gpu, panel })) = (found, &mut self.shared) else {
            return;
        };
        let window = &mut self.windows[at];
        panel.event_in(window.id, window.pane.window(), &event);
        match event {
            WindowEvent::CloseRequested if window.id == ViewportId::ROOT => event_loop.exit(),
            WindowEvent::Resized(size) => window.pane.resize(gpu, size),
            WindowEvent::RedrawRequested => {
                let drawn = window.id;
                window.next = None;
                if let Some(shown) = self.frame(at) {
                    self.arrange(event_loop, drawn, shown);
                }
                return;
            }
            _ => {}
        }
        window.pane.window().request_redraw();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.shared.as_ref().is_some_and(|s| s.gpu.is_lost()) {
            self.fail(event_loop, Error::Lost);
        }
        // A hidden window is asked for no picture: its first is drawn here.
        while let Some(at) = (self.windows.iter()).position(|w| w.pane.hidden_until_drawn()) {
            let drawn = self.windows[at].id;
            match self.frame(at) {
                Some(shown) => self.arrange(event_loop, drawn, shown),
                // Minimised or out of sight: it is tried again on its watch.
                None => break,
            }
        }
        let next = self.windows.iter().filter_map(|window| window.next).min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // On macOS the process may end before `run_app` returns.
        self.windows.clear();
        self.shared = None;
    }
}
