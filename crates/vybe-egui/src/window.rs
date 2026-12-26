//! A window that is an interface and nothing else: the surface, the loop and
//! the clock, for a tool or a gallery. A program that draws a scene under its
//! panels owns its loop and uses [`Panel`] directly.
//!
//! A program opens more windows by egui's own call, in every frame they
//! should be there: `ctx.show_viewport_deferred`. Each has its input and its
//! pace, and they share the device, the fonts and the pictures.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{OrderedViewportIdMap, ViewportId, ViewportOutput};
use vybe_core::wgpu;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::Panel;

/// What every window shares.
struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    panel: Panel,
}

/// One window, and the viewport of egui it shows.
struct Pane {
    id: ViewportId,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// What draws it; the first window is drawn by the program itself.
    ui: Option<Arc<egui::DeferredViewportUiCallback>>,
    info: egui::ViewportInfo,
    /// When egui wants it drawn again with no event.
    next: Option<Instant>,
}

struct App<F> {
    title: String,
    size: [f32; 2],
    ui: F,
    gpu: Option<Gpu>,
    /// The first is the program's: the others close with it.
    panes: Vec<Pane>,
}

/// Opens a window of `size` points and draws `ui` in it until it closes. It
/// draws when an event comes or egui asks, so a still window costs nothing.
pub fn run(title: &str, size: [f32; 2], ui: impl FnMut(&mut egui::Ui)) -> Result<(), String> {
    let mut app = App {
        title: title.to_string(),
        size,
        ui,
        gpu: None,
        panes: Vec::new(),
    };
    let failed = |e: winit::error::EventLoopError| format!("no window: {e}");
    let event_loop = EventLoop::new().map_err(failed)?;
    event_loop.run_app(&mut app).map_err(failed)
}

impl Pane {
    fn new(
        gpu: &Gpu,
        id: ViewportId,
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
    ) -> Self {
        let size = window.inner_size();
        let caps = surface.get_capabilities(&gpu.adapter);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: gpu.format,
            color_space: wgpu::SurfaceColorSpace::default(),
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&gpu.device, &config);
        window.request_redraw();
        Self {
            id,
            window,
            surface,
            config,
            ui: None,
            info: Default::default(),
            next: None,
        }
    }
}

impl<F: FnMut(&mut egui::Ui)> App<F> {
    /// Draws one window, and says what egui asks of them all.
    fn frame(&mut self, at: usize) -> Option<OrderedViewportIdMap<ViewportOutput>> {
        let (Some(gpu), Some(pane)) = (&mut self.gpu, self.panes.get_mut(at)) else {
            return None;
        };
        use wgpu::CurrentSurfaceTexture::*;
        let frame = match pane.surface.get_current_texture() {
            Success(frame) | Suboptimal(frame) => frame,
            Outdated | Lost => {
                pane.surface.configure(&gpu.device, &pane.config);
                pane.window.request_redraw();
                return None;
            }
            // Out of sight: the event that brings it back draws it.
            Timeout | Occluded | Validation => return None,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("window frame"),
            });
        let size = [pane.config.width, pane.config.height];
        let shown = gpu.panel.frame_in(
            pane.id,
            &pane.window,
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &view,
            size,
            |ui| match &pane.ui {
                Some(show) => show(ui),
                None => (self.ui)(ui),
            },
        );
        gpu.queue.submit(Some(encoder.finish()));
        gpu.queue.present(frame);
        Some(shown)
    }

    /// Opens the windows the program shows for the first time, closes the
    /// ones it no longer shows, and does what it asked of each.
    fn arrange(
        &mut self,
        event_loop: &ActiveEventLoop,
        drawn: ViewportId,
        shown: OrderedViewportIdMap<ViewportOutput>,
    ) {
        let Some(gpu) = &mut self.gpu else { return };
        self.panes.retain(|pane| {
            let stays = pane.id == ViewportId::ROOT || shown.contains_key(&pane.id);
            if !stays {
                gpu.panel.detach(pane.id);
            }
            stays
        });
        for (id, asked) in shown {
            let at = match self.panes.iter().position(|pane| pane.id == id) {
                Some(at) => at,
                None => {
                    let made =
                        egui_winit::create_window(gpu.panel.ctx(), event_loop, &asked.builder);
                    let Ok(window) = made.map(Arc::new) else {
                        continue;
                    };
                    let Ok(surface) = gpu.instance.create_surface(window.clone()) else {
                        continue;
                    };
                    gpu.panel.attach(id, &window);
                    self.panes.push(Pane::new(gpu, id, window, surface));
                    self.panes.len() - 1
                }
            };
            let pane = &mut self.panes[at];
            pane.ui = asked.viewport_ui_cb;
            egui_winit::process_viewport_commands(
                gpu.panel.ctx(),
                &mut pane.info,
                asked.commands,
                &pane.window,
                &mut Vec::new(),
            );
            if asked.repaint_delay == Duration::ZERO {
                pane.window.request_redraw();
            } else if id == drawn {
                // A tooltip or a caret that blinks asks for a later frame.
                pane.next = Instant::now().checked_add(asked.repaint_delay);
            }
        }
    }
}

impl<F: FnMut(&mut egui::Ui)> ApplicationHandler for App<F> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(winit::dpi::LogicalSize::new(self.size[0], self.size[1]));
        let window = Arc::new(event_loop.create_window(attributes).expect("a window"));
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).expect("a surface");
        let (adapter, device, queue) =
            pollster::block_on(vybe_core::device::request(&instance, Some(&surface)));
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let panel = Panel::new(&device, format, &window);
        // A viewport is a window of the system, not one drawn in this.
        panel.ctx().set_embed_viewports(false);
        let gpu = Gpu {
            instance,
            adapter,
            device,
            queue,
            format,
            panel,
        };
        self.panes
            .push(Pane::new(&gpu, ViewportId::ROOT, window, surface));
        self.gpu = Some(gpu);
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            let now = Instant::now();
            for pane in &mut self.panes {
                if pane.next.take_if(|next| *next <= now).is_some() {
                    pane.window.request_redraw();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let found = self.panes.iter().position(|p| p.window.id() == window);
        let (Some(at), Some(gpu)) = (found, self.gpu.as_mut()) else {
            return;
        };
        let pane = &mut self.panes[at];
        gpu.panel.event_in(pane.id, &pane.window, &event);
        match event {
            WindowEvent::CloseRequested if pane.id == ViewportId::ROOT => event_loop.exit(),
            WindowEvent::Resized(size) => {
                pane.config.width = size.width.max(1);
                pane.config.height = size.height.max(1);
                pane.surface.configure(&gpu.device, &pane.config);
            }
            WindowEvent::RedrawRequested => {
                let drawn = pane.id;
                pane.next = None;
                if let Some(shown) = self.frame(at) {
                    self.arrange(event_loop, drawn, shown);
                }
                return;
            }
            _ => {}
        }
        pane.window.request_redraw();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next = self.panes.iter().filter_map(|pane| pane.next).min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
