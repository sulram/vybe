//! A window that puts itself to the test and says what it found: what `cargo
//! test` cannot check, for a window needs a screen. It takes some ten
//! seconds and no hand; leave the machine alone meanwhile.

use std::sync::Arc;
use std::time::{Duration, Instant};

use vybe_window::winit::dpi::PhysicalSize;
use vybe_window::winit::event::WindowEvent;
use vybe_window::winit::event_loop::EventLoopProxy;
use vybe_window::winit::window::{Window, WindowLevel};
use vybe_window::{App, Context, Frame, Gpu, Next, Pane, Setup, wgpu};

const STEPS: [&str; 11] = [
    "moves with the screen",
    "waits, and draws nothing",
    "draws on a timer",
    "draws for a message",
    "takes a new size",
    "fills the screen",
    "comes back from it",
    "covers its screen where it stands",
    "comes back from that",
    "rests while minimised",
    "comes back, with a short frame",
];
/// How long a step lasts. A system takes its time to animate a window into its
/// full screen and out of it.
fn lasts(step: usize) -> Duration {
    Duration::from_millis(if matches!(step, 5 | 6) { 2000 } else { 700 })
}

struct Trial {
    proxy: EventLoopProxy<()>,
    step: usize,
    since: Instant,
    /// Of this step, from half way on: what came before still settles.
    frames: u32,
    /// Each asks for a frame of its own, as a pointer over the window does.
    events: u32,
    turns: u32,
    longest: f32,
    small: [u32; 2],
    failed: u32,
}

impl Trial {
    fn settled(&self) -> bool {
        self.since.elapsed() > lasts(self.step) / 2
    }

    fn passed(&self, cx: &Context) -> bool {
        match self.step {
            0 => self.frames > 10 && cx.rate() > 20.0,
            1 => self.frames <= self.events,
            2 => (2..=5 + self.events).contains(&self.frames),
            3 => (1..=1 + self.events).contains(&self.frames),
            4 => cx.size() == [900, 500],
            5 => cx.is_fullscreen() && cx.size()[0] > 900 && self.frames > 10,
            7 => cx.is_fullscreen() && cx.size()[0] > 900 && self.frames > 10,
            6 | 8 => !cx.is_fullscreen() && cx.size() == self.small,
            // A pointer that moves turns the loop too, at the pace of the screen: a
            // loop that spins turns it thousands of times.
            9 => cx.is_hidden() && self.frames == 0 && self.turns < 1000,
            _ => !cx.is_hidden() && self.frames > 10 && self.longest <= 0.1,
        }
    }

    fn begin(&mut self, cx: &mut Context) {
        match self.step {
            4 => {
                let _ = cx.window().request_inner_size(PhysicalSize::new(900, 500));
            }
            5 => {
                self.small = cx.size();
                cx.set_fullscreen(true);
            }
            6 | 8 => cx.set_fullscreen(false),
            7 => {
                let screens = vybe_window::screens(cx.window());
                println!(
                    "     {:?}",
                    screens.iter().map(|s| &s.name).collect::<Vec<_>>()
                );
                if let Some(on) = cx.window().current_monitor() {
                    cx.cover(&on);
                }
            }
            9 => cx.window().set_minimized(true),
            10 => cx.window().set_minimized(false),
            _ => cx.redraw(),
        }
    }
}

impl App for Trial {
    fn event(&mut self, _: &mut Context, _: &WindowEvent) {
        if self.settled() {
            self.events += 1;
        }
    }

    fn frame(&mut self, frame: &mut Frame<'_>) -> Next {
        if self.settled() {
            self.frames += 1;
            self.longest = self.longest.max(frame.dt);
        }
        assert_eq!(frame.size, frame.cx.size());
        // Two submits in one frame, as a program that reads something back.
        frame.submit();
        let colour = wgpu::Color::BLUE;
        drop(vybe_core::pass::begin(
            &mut frame.encoder,
            &frame.view,
            "trial",
            colour,
        ));
        match self.step {
            1 | 3 => Next::Wait,
            2 => Next::After(Duration::from_millis(100)),
            _ => Next::Now,
        }
    }

    fn turn(&mut self, cx: &mut Context) {
        if self.settled() {
            self.turns += 1;
        }
        if self.since.elapsed() < lasts(self.step) {
            return;
        }
        let passed = self.passed(cx);
        self.failed += u32::from(!passed);
        println!(
            "{} {} ({} frames, {} events, {} turns, {:.0} a second, {:?})",
            if passed { "ok  " } else { "FAIL" },
            STEPS[self.step],
            self.frames,
            self.events,
            self.turns,
            cx.rate(),
            cx.size(),
        );
        self.step += 1;
        (self.frames, self.events, self.turns, self.longest) = (0, 0, 0, 0.0);
        self.since = Instant::now();
        if self.step == STEPS.len() {
            cx.exit();
            return;
        }
        self.begin(cx);
        if self.step == 3 {
            // It comes once this step has settled.
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(lasts(3) * 3 / 4);
                let _ = proxy.send_event(());
            });
        }
    }
}

/// The pieces alone, with no loop of the crate: two windows on one device.
fn pieces(events: &vybe_window::winit::event_loop::ActiveEventLoop) -> bool {
    let window = || {
        let made = events.create_window(Window::default_attributes().with_title("Piece"));
        Arc::new(made.expect("a window"))
    };
    let (gpu, mut one) = Gpu::open(events, window()).expect("a device");
    let mut two = Pane::new(&gpu, window()).expect("another pane");
    two.wait_for_screen(false);
    [&mut one, &mut two].into_iter().all(|pane| {
        // With no area it gives no picture, and takes the next size as it comes.
        pane.resize(&gpu, PhysicalSize::new(0, 0));
        let none = pane.next(&gpu).is_none();
        pane.resize(&gpu, PhysicalSize::new(300, 200));
        if let Some(picture) = pane.next(&gpu) {
            pane.present(&gpu, picture);
        }
        none && pane.size() == [300, 200]
    })
}

struct Pieces(Option<bool>);

impl vybe_window::winit::application::ApplicationHandler for Pieces {
    fn resumed(&mut self, events: &vybe_window::winit::event_loop::ActiveEventLoop) {
        self.0 = Some(pieces(events));
        events.exit();
    }

    fn window_event(
        &mut self,
        _: &vybe_window::winit::event_loop::ActiveEventLoop,
        _: vybe_window::winit::window::WindowId,
        _: vybe_window::winit::event::WindowEvent,
    ) {
    }
}

fn main() {
    // A process has one loop: the pieces are tried in a run of their own.
    if std::env::args().any(|arg| arg == "refusal") {
        let refused = Setup::new("Refusal").run(|_| Err::<Watched<'_>, _>("no sea today".into()));
        println!("{refused:?}");
        std::process::exit(i32::from(!matches!(
            refused,
            Err(vybe_window::Error::App(_))
        )));
    }
    if std::env::args().any(|arg| arg == "pieces") {
        let mut pieces = Pieces(None);
        let events = vybe_window::winit::event_loop::EventLoop::new().expect("a loop");
        events.run_app(&mut pieces).expect("the loop");
        let passed = pieces.0 == Some(true);
        println!("{} the pieces alone", if passed { "ok  " } else { "FAIL" });
        std::process::exit(i32::from(!passed));
    }
    let mut failed = 0;
    let result = Setup::new("Trial")
        .size(640.0, 400.0)
        // Another window over it would hide it, and it would rest.
        .window(|window| window.with_window_level(WindowLevel::AlwaysOnTop))
        .every(Duration::from_millis(50))
        .run_with(|_, proxy| {
            Ok(Watched {
                trial: Trial {
                    proxy,
                    step: 0,
                    since: Instant::now(),
                    frames: 0,
                    events: 0,
                    turns: 0,
                    longest: 0.0,
                    small: [0; 2],
                    failed: 0,
                },
                failed: &mut failed,
            })
        });
    if let Err(e) = result {
        eprintln!("{e}");
        failed += 1;
    }
    std::process::exit(i32::from(failed > 0));
}

/// Hands the count over when the window closes.
struct Watched<'a> {
    trial: Trial,
    failed: &'a mut u32,
}

impl App for Watched<'_> {
    fn event(&mut self, cx: &mut Context, event: &WindowEvent) {
        self.trial.event(cx, event);
    }

    fn frame(&mut self, frame: &mut Frame<'_>) -> Next {
        self.trial.frame(frame)
    }

    fn turn(&mut self, cx: &mut Context) {
        self.trial.turn(cx);
        *self.failed = self.trial.failed;
    }
}
