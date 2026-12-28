//! egui over a texture, with or without a winit window: the context, optional
//! translation of a window's events, and the renderer in one value.

use vybe_core::wgpu;
#[cfg(feature = "winit")]
use winit::window::Window;

use crate::Renderer;

pub struct Panel {
    ctx: egui::Context,
    /// The input of each window that shows a part of the interface: one, or
    /// more where the program gives egui's viewports windows of their own.
    #[cfg(feature = "winit")]
    inputs: egui::OrderedViewportIdMap<egui_winit::State>,
    renderer: Renderer,
}

impl Panel {
    /// `format`: the format of the views `frame` draws into.
    #[cfg(feature = "winit")]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, window: &Window) -> Self {
        let mut panel = Self::headless(device, format);
        panel.attach(egui::ViewportId::ROOT, window);
        panel
    }

    /// Gives a viewport of egui a window of its own, which shares the
    /// context, the fonts and the pictures with the others. Its format is the
    /// panel's.
    #[cfg(feature = "winit")]
    pub fn attach(&mut self, id: egui::ViewportId, window: &Window) {
        let scale = Some(window.scale_factor() as f32);
        let input = egui_winit::State::new(self.ctx.clone(), id, window, scale, None, None);
        self.inputs.insert(id, input);
    }

    /// Forgets the window of a viewport, once it closes.
    #[cfg(feature = "winit")]
    pub fn detach(&mut self, id: egui::ViewportId) {
        self.inputs.remove(&id);
    }

    /// A panel with no window behind it, driven by [`Panel::frame_raw`].
    /// `format`: the format of the views `frame_raw` draws into.
    pub fn headless(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            ctx: Self::context(),
            #[cfg(feature = "winit")]
            inputs: Default::default(),
            renderer: Renderer::new(device, format),
        }
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        // egui thickens light letters for a mix of the values as they are stored.
        // This renderer mixes light, which thickens them already: both at once
        // blur them.
        ctx.all_styles_mut(|style| {
            style.visuals.text_options.color_transfer_function =
                egui::epaint::FontColorTransferFunction::Off;
        });
        #[cfg(feature = "theme")]
        crate::theme::apply(&ctx);
        ctx
    }

    pub fn ctx(&self) -> &egui::Context {
        &self.ctx
    }

    /// Hands a window event to egui. True when egui took it, so what is
    /// under the interface never sees it.
    #[cfg(feature = "winit")]
    pub fn event(&mut self, window: &Window, event: &winit::event::WindowEvent) -> bool {
        self.event_in(egui::ViewportId::ROOT, window, event)
    }

    /// [`Panel::event`] for the window of any viewport. A close is told to
    /// the viewport, whose program stops showing it.
    #[cfg(feature = "winit")]
    pub fn event_in(
        &mut self,
        id: egui::ViewportId,
        window: &Window,
        event: &winit::event::WindowEvent,
    ) -> bool {
        let Some(input) = self.inputs.get_mut(&id) else {
            return false;
        };
        if matches!(event, winit::event::WindowEvent::CloseRequested) {
            let info = input.egui_input_mut().viewports.entry(id).or_default();
            info.events.push(egui::ViewportEvent::Close);
        }
        // A browser names each finger as a device of its own, and egui sees a pinch
        // only in two fingers of the same one.
        #[cfg(target_arch = "wasm32")]
        if let winit::event::WindowEvent::Touch(touch) = event {
            let device_id = winit::event::DeviceId::dummy();
            let touch = winit::event::Touch {
                device_id,
                ..*touch
            };
            let event = winit::event::WindowEvent::Touch(touch);
            return input.on_window_event(window, &event).consumed;
        }
        input.on_window_event(window, event).consumed
    }

    /// Gives egui an event for the next frame that did not come through the
    /// window, such as a shortcut the system's menu took.
    #[cfg(feature = "winit")]
    pub fn push(&mut self, event: egui::Event) {
        if let Some(input) = self.inputs.get_mut(&egui::ViewportId::ROOT) {
            input.egui_input_mut().events.push(event);
        }
    }

    /// Runs `ui` and draws it over what `view` already holds. `ui` gets
    /// egui's transparent layer over the whole view.
    #[cfg(feature = "winit")]
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        window: &Window,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size_px: [u32; 2],
        ui: impl FnMut(&mut egui::Ui),
    ) -> std::time::Duration {
        let shown = self.frame_in(
            egui::ViewportId::ROOT,
            window,
            device,
            queue,
            encoder,
            view,
            size_px,
            ui,
        );
        wait(&shown)
    }

    /// [`Panel::frame`] for the window of any viewport: what egui asks of
    /// every one, the viewports a program shows for the first time too.
    #[cfg(feature = "winit")]
    #[allow(clippy::too_many_arguments)]
    pub fn frame_in(
        &mut self,
        id: egui::ViewportId,
        window: &Window,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size_px: [u32; 2],
        ui: impl FnMut(&mut egui::Ui),
    ) -> egui::OrderedViewportIdMap<egui::ViewportOutput> {
        const ATTACHED: &str = "a frame in a window asks for a panel attached to it";
        let input = self.inputs.get_mut(&id).expect(ATTACHED);
        let raw = input.take_egui_input(window);
        let mut output = self.ctx.run_ui(raw, ui);
        let platform = std::mem::take(&mut output.platform_output);
        let input = self.inputs.get_mut(&id).expect(ATTACHED);
        input.handle_platform_output(window, platform);
        self.paint(device, queue, encoder, view, size_px, output)
    }

    /// Runs `ui` from a caller-built `egui::RawInput` and draws it over what
    /// `view` already holds, with no window.
    #[allow(clippy::too_many_arguments)]
    pub fn frame_raw(
        &mut self,
        mut raw: egui::RawInput,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size_px: [u32; 2],
        ui: impl FnMut(&mut egui::Ui),
    ) -> std::time::Duration {
        if raw.screen_rect.is_none() {
            let ppp = match raw
                .viewports
                .get(&egui::ViewportId::ROOT)
                .and_then(|v| v.native_pixels_per_point)
            {
                Some(native) => native * self.ctx.zoom_factor(),
                None => self.ctx.pixels_per_point(),
            };
            raw.screen_rect = Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size_px[0] as f32 / ppp, size_px[1] as f32 / ppp),
            ));
        }
        let output = self.ctx.run_ui(raw, ui);
        wait(&self.paint(device, queue, encoder, view, size_px, output))
    }

    fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size_px: [u32; 2],
        output: egui::FullOutput,
    ) -> egui::OrderedViewportIdMap<egui::ViewportOutput> {
        // Of this window: two can stand on screens of different density.
        let ppp = output.pixels_per_point;
        let primitives = self.ctx.tessellate(output.shapes, ppp);
        self.renderer.paint(
            device,
            queue,
            encoder,
            view,
            size_px,
            ppp,
            &primitives,
            &output.textures_delta,
        );
        output.viewport_output
    }
}

/// How long egui can wait for its next frame: zero while something of its own
/// moves (a menu opening, a hover lighting up).
fn wait(shown: &egui::OrderedViewportIdMap<egui::ViewportOutput>) -> std::time::Duration {
    shown
        .get(&egui::ViewportId::ROOT)
        .map_or(std::time::Duration::MAX, |viewport| viewport.repaint_delay)
}
