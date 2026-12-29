//! The device, and a window with the surface it shows.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use vybe_core::{device, wgpu};
use winit::dpi::PhysicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

/// Why there is no window to draw in.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The system runs no loop of events.
    Loop(winit::error::EventLoopError),
    /// The system opened no window.
    Window(winit::error::OsError),
    /// The window gave no surface to draw on.
    Surface(wgpu::CreateSurfaceError),
    /// The GPU does not draw on the surface of this window.
    Unsupported,
    /// There is no GPU to draw with, or it refused.
    Device(device::Error),
    /// The GPU went away while the program ran: it was unplugged, or its driver
    /// started again. All that was made on it is gone.
    Lost,
    /// The program could not be made, in its own words.
    App(Box<dyn std::error::Error>),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Loop(e) => write!(f, "no event loop: {e}"),
            Error::Window(e) => write!(f, "no window: {e}"),
            Error::Surface(e) => write!(f, "no surface on the window: {e}"),
            Error::Unsupported => write!(f, "the GPU does not draw on this window"),
            Error::Device(e) => e.fmt(f),
            Error::Lost => write!(f, "the GPU went away"),
            Error::App(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // Its own words are above: what is told next is what caused it.
            Error::Loop(e) => e.source(),
            Error::Window(e) => e.source(),
            Error::Surface(e) => e.source(),
            Error::Device(e) => e.source(),
            Error::App(e) => e.source(),
            Error::Unsupported | Error::Lost => None,
        }
    }
}

/// How long a window that shows no picture is left before it is tried again. Most
/// systems say when it is back; this is for those that do not.
pub const RETRY: Duration = Duration::from_millis(250);

/// The device every window of a program shares.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    /// A device the program asked for by itself, with features or limits of its
    /// own. It takes the device's lost callback.
    pub fn new(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Self {
        let lost = Arc::new(AtomicBool::new(false));
        let tell = lost.clone();
        device.set_device_lost_callback(move |_, _| tell.store(true, Ordering::Relaxed));
        Self {
            instance,
            adapter,
            device,
            queue,
            lost,
        }
    }

    /// The GPU went away, and nothing made on it draws any more. The way back is
    /// to open another and make it all again.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Brings up a GPU that draws on `window`, and the window's pane. The other
    /// windows of the program come by [`Pane::new`].
    ///
    /// The variables of wgpu are heard, such as `WGPU_BACKEND`.
    ///
    /// It waits for the GPU, which a browser forbids: a program that runs there
    /// too uses [`Gpu::begin`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(events: &ActiveEventLoop, window: Arc<Window>) -> Result<(Self, Pane), Error> {
        pollster::block_on(Self::bring_up(described(events), window))
    }

    /// [`Gpu::open`] everywhere: done at once on a desktop, and in a browser
    /// while the page goes on.
    pub fn begin(events: &ActiveEventLoop, window: Arc<Window>) -> Opening {
        #[cfg(target_arch = "wasm32")]
        crate::browser::follow_address(window.clone());
        let opened = Opening::default();
        let (into, bring_up) = (
            opened.0.clone(),
            Self::bring_up(described(events), window.clone()),
        );
        let work = async move {
            *into.borrow_mut() = Some(bring_up.await);
            // The loop wakes and finds it.
            window.request_redraw();
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(work);
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(work);
        opened
    }

    async fn bring_up(
        described: wgpu::InstanceDescriptor,
        window: Arc<Window>,
    ) -> Result<(Self, Pane), Error> {
        // A browser may name WebGPU and have no GPU for it: it is asked first.
        #[cfg(target_arch = "wasm32")]
        let instance = wgpu::util::new_instance_with_webgpu_detection(described).await;
        #[cfg(not(target_arch = "wasm32"))]
        let instance = wgpu::Instance::new(described);
        let surface = instance
            .create_surface(window.clone())
            .map_err(Error::Surface)?;
        let (adapter, device, queue) = device::try_request(&instance, Some(&surface))
            .await
            .map_err(Error::Device)?;
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            #[cfg(target_arch = "wasm32")]
            crate::browser::tell_slow();
            #[cfg(not(target_arch = "wasm32"))]
            eprintln!("vybe: this machine draws without a graphics card, so it will be slow");
        }
        let gpu = Self::new(instance, adapter, device, queue);
        let pane = Pane::on(&gpu, window, surface)?;
        Ok((gpu, pane))
    }
}

fn described(events: &ActiveEventLoop) -> wgpu::InstanceDescriptor {
    // OpenGL on Wayland draws only by the system's own connection.
    let display = Box::new(events.owned_display_handle());
    wgpu::InstanceDescriptor::new_with_display_handle_from_env(display)
}

/// A GPU on its way, from [`Gpu::begin`].
#[derive(Debug, Default)]
pub struct Opening(Rc<RefCell<Option<Opened>>>);

type Opened = Result<(Gpu, Pane), Error>;

impl Opening {
    /// The GPU and the pane, once, when they are there. The window is asked for a
    /// redraw then: look on each of its events until this gives something.
    pub fn take(&self) -> Option<Result<(Gpu, Pane), Error>> {
        self.0.borrow_mut().take()
    }
}

/// A window and the surface it shows.
///
/// The caller tells it a new size by [`resize`](Pane::resize), takes a picture
/// to draw on by [`next`](Pane::next), and shows it by
/// [`present`](Pane::present).
#[derive(Debug)]
pub struct Pane {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// What the pictures are drawn as.
    format: wgpu::TextureFormat,
    /// The window has an area: a minimised one may have none.
    open: bool,
    /// The surface is to be configured before it gives another picture.
    stale: bool,
    /// It was, for a picture that did not fit. Some systems say so of every
    /// picture: it is put right once for each size.
    mended: bool,
    /// The window is shown by the next present: see
    /// [`show_when_drawn`](Pane::show_when_drawn).
    reveal: std::cell::Cell<bool>,
}

impl Pane {
    /// Another window on the same device.
    pub fn new(gpu: &Gpu, window: Arc<Window>) -> Result<Self, Error> {
        let surface = gpu
            .instance
            .create_surface(window.clone())
            .map_err(Error::Surface)?;
        Self::on(gpu, window, surface)
    }

    fn on(gpu: &Gpu, window: Arc<Window>, surface: wgpu::Surface<'static>) -> Result<Self, Error> {
        let can = surface.get_capabilities(&gpu.adapter);
        // Shaders write light, and an sRGB format turns it into what a screen
        // takes. A browser's WebGPU lists none, and draws one of its own as such;
        // elsewhere the first one serves, and looks darker.
        let srgb = can.formats.iter().copied().find(|f| f.is_srgb());
        let own = srgb
            .or(can.formats.first().copied())
            .ok_or(Error::Unsupported)?;
        let seen_as = gpu.adapter.get_info().backend == wgpu::Backend::BrowserWebGpu;
        let format = if seen_as { own.add_srgb_suffix() } else { own };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: own,
            color_space: wgpu::SurfaceColorSpace::default(),
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: if format == own { vec![] } else { vec![format] },
            desired_maximum_frame_latency: 2,
        };
        let size = window.inner_size();
        let mut pane = Self {
            window,
            surface,
            config,
            format,
            open: false,
            stale: false,
            mended: false,
            reveal: std::cell::Cell::new(false),
        };
        pane.resize(gpu, size);
        Ok(pane)
    }

    pub fn window(&self) -> &Arc<Window> {
        &self.window
    }

    /// The format of what [`view`](Pane::view) gives.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// The view of a picture to draw into, in the pane's [`format`](Pane::format).
    pub fn view(&self, picture: &wgpu::SurfaceTexture) -> wgpu::TextureView {
        picture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.format),
            ..Default::default()
        })
    }

    /// The size of the pictures, in pixels. No side is 0.
    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// Fits the surface to the window: on every `WindowEvent::Resized`.
    pub fn resize(&mut self, gpu: &Gpu, size: PhysicalSize<u32>) {
        self.open = size.width > 0 && size.height > 0;
        if self.open {
            let most = gpu.device.limits().max_texture_dimension_2d;
            [self.config.width, self.config.height] = fitted([size.width, size.height], most);
            self.mended = false;
            // A canvas that changes size is emptied at once: in a browser it
            // changes with the next picture, and the last one stays until then.
            match cfg!(target_arch = "wasm32") {
                true => self.stale = true,
                false => _ = self.configure(gpu),
            }
        }
    }

    /// Makes the surface as `config` says. A driver may refuse, as it does for a
    /// moment while a window changes screens: the next picture tries again.
    #[cfg(not(target_arch = "wasm32"))]
    fn configure(&mut self, gpu: &Gpu) -> bool {
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.surface.configure(&gpu.device, &self.config);
        self.stale = pollster::block_on(scope.pop()).is_some();
        !self.stale
    }

    /// A browser answers later than a frame can wait for, and does not refuse.
    #[cfg(target_arch = "wasm32")]
    fn configure(&mut self, gpu: &Gpu) -> bool {
        self.surface.configure(&gpu.device, &self.config);
        self.stale = false;
        true
    }

    /// Whether presenting waits for the screen, as it does from the start. Of
    /// several windows drawn by one loop, one alone waits: each wait would take
    /// a turn of the screen from the others.
    pub fn wait_for_screen(&mut self, wait: bool) {
        self.config.present_mode = if wait {
            wgpu::PresentMode::Fifo
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        // The next picture takes it.
        self.stale = true;
    }

    /// The next picture to draw on, or `None` while the window shows none: it is
    /// minimised, or on macOS out of sight. Ask again after [`RETRY`], and not at
    /// once: there is no screen to wait for, so a loop that insists spins.
    ///
    /// Give the picture back by [`present`](Pane::present) before asking for
    /// another or changing the pane.
    pub fn next(&mut self, gpu: &Gpu) -> Option<wgpu::SurfaceTexture> {
        // Where minimising gives no other sign, such as X11, the window is asked.
        let seen = self.open && !self.window.is_minimized().unwrap_or(false);
        let picture = if seen { self.acquire(gpu) } else { None };
        if picture.is_none() {
            // What was written to the queue for this frame waits in memory until
            // a submit takes it, and a hidden window would pile it up.
            gpu.queue.submit([]);
        }
        picture
    }

    fn acquire(&mut self, gpu: &Gpu) -> Option<wgpu::SurfaceTexture> {
        use wgpu::CurrentSurfaceTexture::*;
        if self.stale && !self.configure(gpu) {
            return None;
        }
        // A surface that was put right gives a picture at once, or the next time.
        for _ in 0..2 {
            match self.surface.get_current_texture() {
                Success(picture) => return Some(picture),
                Suboptimal(picture) => {
                    self.stale = !self.mended;
                    self.mended = true;
                    return Some(picture);
                }
                Outdated => {
                    if !self.configure(gpu) {
                        return None;
                    }
                }
                Lost => {
                    // This one is gone: the window gives another.
                    self.surface = gpu.instance.create_surface(self.window.clone()).ok()?;
                    if !self.configure(gpu) {
                        return None;
                    }
                }
                Timeout | Occluded | Validation => return None,
            }
        }
        None
    }

    /// The surface is to be put right: another picture should follow, even in a
    /// window that is still.
    pub(crate) fn is_stale(&self) -> bool {
        self.stale
    }

    /// Shows a picture, after what draws it was submitted.
    pub fn present(&self, gpu: &Gpu, picture: wgpu::SurfaceTexture) {
        self.window.pre_present_notify();
        gpu.queue.present(picture);
        #[cfg(target_arch = "wasm32")]
        crate::browser::drawn();
        if self.reveal.take() {
            self.window.set_visible(true);
        }
    }

    /// Shows the window once its first picture is presented. A window made
    /// with `with_visible(false)` and this shows its first picture and
    /// nothing before it, where Windows would paint it white until then.
    ///
    /// Windows asks no picture of a hidden window: the loop draws the first
    /// one by itself while [`hidden_until_drawn`](Pane::hidden_until_drawn).
    pub fn show_when_drawn(&mut self) {
        self.reveal.set(true);
    }

    /// The window waits for its first picture to be shown: the loop draws it
    /// without waiting for `WindowEvent::RedrawRequested`.
    pub fn hidden_until_drawn(&self) -> bool {
        self.reveal.get()
    }
}

/// A size the device can draw: each side from 1 to `most`.
fn fitted(size: [u32; 2], most: u32) -> [u32; 2] {
    size.map(|side| side.clamp(1, most))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_stays_within_what_the_device_draws() {
        assert_eq!(fitted([1920, 1080], 8192), [1920, 1080]);
        assert_eq!(fitted([0, 9000], 8192), [1, 8192]);
    }
}
