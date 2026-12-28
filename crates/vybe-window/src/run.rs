//! One window and its loop.

use std::sync::Arc;
use std::time::Duration;

use vybe_core::wgpu;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowAttributes, WindowId};

use crate::menu::{Menu, Shown};
use crate::pace::{Next, Pace};
use crate::pane::{Error, Gpu, Opening, Pane};
use crate::screen;

/// A program in a window. `M` is what other threads and the system's menu tell
/// it, through the proxy of [`Setup::run_with`].
pub trait App<M = ()> {
    /// Draws a frame, and says when it needs another. It is not called while
    /// the window has no picture to draw on: minimised, or on macOS out of sight.
    fn frame(&mut self, frame: &mut Frame<'_>) -> Next;

    /// Something happened to the window. A new size is already taken, and a
    /// frame follows every event.
    fn event(&mut self, _cx: &mut Context, _event: &WindowEvent) {}

    /// A message came. A frame follows it.
    fn message(&mut self, _cx: &mut Context, _message: M) {}

    /// Every turn of the loop, hidden or not, and as often as
    /// [`Setup::every`] says when nothing else turns it: for what the window
    /// does not tell, such as a file that changed, and for what goes on while the
    /// window [is hidden](Context::is_hidden), such as sound. It draws by
    /// [`Context::redraw`].
    fn turn(&mut self, _cx: &mut Context) {}
}

/// What a window is asked to become.
#[derive(Debug)]
enum Shape {
    Window,
    Fullscreen,
    Cover(MonitorHandle),
}

/// The window and the device, as the program finds them at every call.
#[derive(Debug)]
pub struct Context {
    gpu: Gpu,
    pane: Pane,
    pace: Pace,
    /// Done after the call that asked: a window that changes size while a
    /// picture of it is held loses it.
    shape: Option<Shape>,
    exit: bool,
    /// The menu bar, there while it is kept.
    menu: Option<Shown>,
}

impl Context {
    pub fn window(&self) -> &Arc<Window> {
        self.pane.window()
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.gpu.queue
    }

    /// The format of the frames.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.pane.format()
    }

    /// The size of the frames, in pixels. No side is 0.
    pub fn size(&self) -> [u32; 2] {
        self.pane.size()
    }

    /// Pixels to a point.
    pub fn scale(&self) -> f32 {
        self.window().scale_factor() as f32
    }

    /// Frames shown in a second, of late. 0 until there is a reading.
    pub fn rate(&self) -> f32 {
        self.pace.rate()
    }

    /// The window had no picture to draw on the last time it was asked, so frames
    /// stopped. A show goes on by [`App::turn`] meanwhile.
    pub fn is_hidden(&self) -> bool {
        self.pace.hidden()
    }

    /// Asks for a frame.
    pub fn redraw(&self) {
        self.window().request_redraw();
    }

    pub fn is_fullscreen(&self) -> bool {
        screen::covers(self.window())
    }

    /// Takes the whole of the screen the window is on, as the system does it, or
    /// goes back to a window.
    pub fn set_fullscreen(&mut self, whole: bool) {
        self.shape = Some(if whole {
            Shape::Fullscreen
        } else {
            Shape::Window
        });
    }

    /// Covers a screen, chosen from [`screens`](crate::screens), as a show does:
    /// see [`cover`](crate::cover).
    pub fn cover(&mut self, monitor: &MonitorHandle) {
        self.shape = Some(Shape::Cover(monitor.clone()));
    }

    pub fn toggle_fullscreen(&mut self) {
        self.set_fullscreen(!self.is_fullscreen());
    }

    /// Gives the program its menu bar on macOS, in place of the plain one every
    /// program has there. The proxy is that of [`Setup::run_with`], and what is
    /// chosen comes to [`App::message`].
    pub fn set_menu<M>(&mut self, menu: Menu<M>, proxy: &EventLoopProxy<M>)
    where
        M: Clone + Send + Sync + 'static,
    {
        self.menu = Some(menu.show(proxy));
    }

    /// Closes the window, and the loop ends.
    pub fn exit(&mut self) {
        self.exit = true;
    }
}

/// A frame to draw. What is recorded in `encoder` is submitted and shown when
/// [`App::frame`] returns.
#[derive(Debug)]
#[non_exhaustive]
pub struct Frame<'a> {
    pub cx: &'a mut Context,
    pub encoder: wgpu::CommandEncoder,
    /// The picture of the window. It holds nothing: the first pass clears it.
    pub view: wgpu::TextureView,
    /// Its size, in pixels.
    pub size: [u32; 2],
    /// Seconds since the last frame, a tenth at the most: what moves by it goes
    /// on from where it was when a window comes back.
    pub dt: f32,
}

impl Frame<'_> {
    /// Sends what was recorded so far to the GPU, for work that comes after it
    /// and before the end of the frame, such as a copy back to the program.
    pub fn submit(&mut self) {
        let next = encoder(&self.cx.gpu);
        let done = std::mem::replace(&mut self.encoder, next);
        self.cx.gpu.queue.submit([done.finish()]);
    }
}

fn encoder(gpu: &Gpu) -> wgpu::CommandEncoder {
    gpu.device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame"),
        })
}

/// A window to open.
#[derive(Clone, Debug)]
#[must_use = "it opens by `run`"]
pub struct Setup {
    window: WindowAttributes,
    every: Option<Duration>,
}

impl Setup {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            window: Window::default_attributes().with_title(title),
            every: None,
        }
    }

    /// The window's icon on Windows and Linux, from a PNG: see [`icon`](crate::icon).
    /// macOS shows the application's.
    pub fn icon(mut self, png: &[u8]) -> Self {
        self.window = crate::with_icon(self.window, png);
        self
    }

    /// The size of what is inside the window, in points.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.window = self.window.with_inner_size(LogicalSize::new(width, height));
        self
    }

    /// The least size a hand can give it, in points.
    pub fn least(mut self, width: f32, height: f32) -> Self {
        self.window = self
            .window
            .with_min_inner_size(LogicalSize::new(width, height));
        self
    }

    /// Any other wish of winit's for the window.
    pub fn window(mut self, change: impl FnOnce(WindowAttributes) -> WindowAttributes) -> Self {
        self.window = change(self.window);
        self
    }

    /// Calls [`App::turn`] at least this often.
    pub fn every(mut self, time: Duration) -> Self {
        self.every = Some(time);
        self
    }

    /// Opens the window, makes the program once there is a device to draw with,
    /// and returns when the window closes.
    ///
    /// What fails in `make` is returned, and comes back from here. On macOS a
    /// panic there ends the process at once, for the system's code is below it.
    ///
    /// Also on macOS, `Quit` in the menu ends the process from inside this call:
    /// the program is dropped, and what comes after the call does not run. What
    /// has to be done at the end goes in the program's `Drop`.
    ///
    /// In a browser it never returns: the page goes on with the program, and what
    /// failed goes to its console.
    pub fn run<A: App>(
        self,
        make: impl FnOnce(&mut Context) -> Result<A, Box<dyn std::error::Error>>,
    ) -> Result<(), Error> {
        self.run_with(|cx, _| make(cx))
    }

    /// [`run`](Setup::run) for a program that is told things from outside: the
    /// proxy goes to another thread or to the system's menu, and what they send
    /// comes to [`App::message`].
    pub fn run_with<M: 'static, A: App<M>>(
        self,
        make: impl FnOnce(&mut Context, EventLoopProxy<M>) -> Result<A, Box<dyn std::error::Error>>,
    ) -> Result<(), Error> {
        let events = EventLoop::<M>::with_user_event()
            .build()
            .map_err(Error::Loop)?;
        let mut shell = Shell {
            proxy: events.create_proxy(),
            make: Some(make),
            opening: None,
            open: None,
            failed: None,
            setup: self,
        };
        events.run_app(&mut shell).map_err(Error::Loop)?;
        shell.failed.map_or(Ok(()), Err)
    }
}

struct Shell<M: 'static, A, F> {
    setup: Setup,
    proxy: EventLoopProxy<M>,
    /// Makes the program, once.
    make: Option<F>,
    /// The GPU, until it is there: at once, but in a browser.
    opening: Option<Opening>,
    open: Option<Open<A>>,
    failed: Option<Error>,
}

/// The program goes before what it draws with.
struct Open<A> {
    app: A,
    cx: Context,
}

impl<A> Open<A> {
    /// Does what the program asked for during a call.
    fn settle(&mut self, event_loop: &ActiveEventLoop) {
        match self.cx.shape.take() {
            Some(Shape::Window) => screen::cover(self.cx.window(), None),
            Some(Shape::Cover(on)) => screen::cover(self.cx.window(), Some(&on)),
            // Asked while the window still goes the other way, winit does it after.
            Some(Shape::Fullscreen) => {
                let on = Some(Fullscreen::Borderless(None));
                self.cx.window().set_fullscreen(on);
            }
            None => {}
        }
        if self.cx.exit {
            event_loop.exit();
        }
    }

    fn frame<M>(&mut self)
    where
        A: App<M>,
    {
        let cx = &mut self.cx;
        let Some(picture) = cx.pane.next(&cx.gpu) else {
            cx.pace.missed(Instant::now());
            return;
        };
        let dt = cx.pace.begin(Instant::now());
        let mut frame = Frame {
            encoder: encoder(&cx.gpu),
            view: cx.pane.view(&picture),
            size: cx.size(),
            dt,
            cx,
        };
        let next = self.app.frame(&mut frame);
        let Frame { encoder, cx, .. } = frame;
        cx.gpu.queue.submit([encoder.finish()]);
        cx.pane.present(&cx.gpu, picture);
        let next = if cx.pane.is_stale() { Next::Now } else { next };
        cx.pace.shown(Instant::now(), next);
    }
}

impl<M, A, F> Shell<M, A, F>
where
    A: App<M>,
    F: FnOnce(&mut Context, EventLoopProxy<M>) -> Result<A, Box<dyn std::error::Error>>,
{
    fn fail(&mut self, event_loop: &ActiveEventLoop, why: Error) {
        #[cfg(target_arch = "wasm32")]
        crate::browser::tell(&why);
        self.failed = Some(why);
        event_loop.exit();
    }

    /// Makes the program, once the GPU is there.
    fn arrive(&mut self, event_loop: &ActiveEventLoop) {
        let Some(opened) = self.opening.as_ref().and_then(Opening::take) else {
            return;
        };
        self.opening = None;
        let (gpu, mut pane) = match opened {
            Ok(opened) => opened,
            Err(e) => return self.fail(event_loop, e),
        };
        if cfg!(windows) && self.setup.window.visible {
            pane.show_when_drawn();
        }
        let mut cx = Context {
            gpu,
            pane,
            pace: Pace::new(Instant::now()),
            shape: None,
            exit: false,
            menu: None,
        };
        let make = self.make.take().expect("the GPU arrives once");
        match make(&mut cx, self.proxy.clone()) {
            Ok(app) => self.open.insert(Open { app, cx }).settle(event_loop),
            Err(e) => self.fail(event_loop, Error::App(e)),
        }
    }
}

impl<M, A, F> ApplicationHandler<M> for Shell<M, A, F>
where
    A: App<M>,
    F: FnOnce(&mut Context, EventLoopProxy<M>) -> Result<A, Box<dyn std::error::Error>>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.make.is_none() || self.opening.is_some() {
            return;
        }
        // On Windows the window appears with its first picture, and not the
        // white it is painted before it.
        let visible = self.setup.window.visible;
        let hidden = visible && cfg!(windows);
        let attributes = self.setup.window.clone().with_visible(visible && !hidden);
        #[cfg(target_arch = "wasm32")]
        let attributes = crate::browser::filling(attributes);
        match event_loop.create_window(attributes) {
            Ok(window) => {
                self.opening = Some(Gpu::begin(event_loop, Arc::new(window)));
                self.arrive(event_loop);
            }
            Err(e) => self.fail(event_loop, Error::Window(e)),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.arrive(event_loop);
        let Some(open) = &mut self.open else { return };
        match &event {
            WindowEvent::RedrawRequested => open.frame(),
            _ => {
                if let WindowEvent::Resized(size) = &event {
                    open.cx.pane.resize(&open.cx.gpu, *size);
                }
                open.app.event(&mut open.cx, &event);
                if event == WindowEvent::CloseRequested {
                    open.cx.exit();
                }
                open.cx.redraw();
            }
        }
        open.settle(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, message: M) {
        if let Some(open) = &mut self.open {
            open.app.message(&mut open.cx, message);
            open.cx.redraw();
            open.settle(event_loop);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        if open.cx.gpu.is_lost() {
            return self.fail(event_loop, Error::Lost);
        }
        open.app.turn(&mut open.cx);
        open.settle(event_loop);
        // A hidden window is asked for no picture: its first is drawn here.
        if open.cx.pane.hidden_until_drawn() {
            open.frame();
            open.settle(event_loop);
        }
        let now = Instant::now();
        if open.cx.pace.take(now) {
            open.cx.redraw();
        }
        let turn = self.setup.every.and_then(|every| now.checked_add(every));
        let wake = open.cx.pace.due().into_iter().chain(turn).min();
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // On macOS the process may end before `run_app` returns.
        self.open = None;
    }
}
