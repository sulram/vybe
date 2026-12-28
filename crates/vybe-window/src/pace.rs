//! When the next frame is due, and how fast they go: the part of the loop that
//! needs no window, and is tested without one.

use std::time::Duration;

use web_time::Instant;

use crate::pane::RETRY;

/// The most a frame is said to take, so what moves by it does not jump when a
/// window comes back or the machine wakes.
const LONGEST: Duration = Duration::from_millis(100);
/// How long frames are counted for a reading of their rate.
const COUNTED: Duration = Duration::from_millis(500);

/// When a program needs its next frame. An event draws one in any case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Next {
    /// With the screen's next: something moves.
    Now,
    /// After a while: a caret that blinks, a clock.
    After(Duration),
    /// When something happens. A window in sight costs nothing until then.
    Wait,
}

#[derive(Debug)]
pub(crate) struct Pace {
    /// When a frame is due with no event asking for it.
    due: Option<Instant>,
    /// The last frame that was shown.
    last: Option<Instant>,
    hidden: bool,
    counted: (Instant, u32),
    rate: f32,
}

impl Pace {
    pub fn new(now: Instant) -> Self {
        Self {
            due: Some(now),
            last: None,
            hidden: false,
            counted: (now, 0),
            rate: 0.0,
        }
    }

    /// A frame begins. Returns the seconds since the one before.
    pub fn begin(&mut self, now: Instant) -> f32 {
        let gone = self.last.map_or(Duration::ZERO, |last| now - last);
        self.last = Some(now);
        self.due = None;
        self.hidden = false;
        let (since, frames) = &mut self.counted;
        if gone > COUNTED {
            // It rested: the rest is no part of the rate.
            (*since, *frames) = (now, 0);
        }
        *frames += 1;
        let over = now - *since;
        if over >= COUNTED {
            self.rate = (*frames - 1) as f32 / over.as_secs_f32();
            self.counted = (now, 1);
        }
        gone.min(LONGEST).as_secs_f32()
    }

    /// The frame was shown, and this is what the program said of the next.
    pub fn shown(&mut self, now: Instant, next: Next) {
        self.due = match next {
            Next::Now => Some(now),
            // Too far to count is never.
            Next::After(wait) => now.checked_add(wait),
            Next::Wait => None,
        };
    }

    /// The window had no picture to draw on.
    pub fn missed(&mut self, now: Instant) {
        self.due = Some(now + RETRY);
        self.hidden = true;
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// If a frame is due. It is then as good as asked for.
    pub fn take(&mut self, now: Instant) -> bool {
        self.due.take_if(|due| *due <= now).is_some()
    }

    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(10);

    #[test]
    fn a_window_that_moves_is_due_at_once_and_one_that_waits_never() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        assert!(pace.take(start), "the first frame needs no event");
        assert!(!pace.take(start), "and is asked for once");
        pace.begin(start);
        pace.shown(start, Next::Now);
        assert!(pace.take(start));
        pace.begin(start);
        pace.shown(start, Next::Wait);
        assert_eq!(pace.due(), None);
        pace.shown(start, Next::After(FRAME));
        assert!(!pace.take(start));
        assert!(pace.take(start + FRAME));
        pace.shown(start, Next::After(Duration::MAX));
        assert_eq!(pace.due(), None);
    }

    #[test]
    fn a_hidden_window_is_tried_a_few_times_a_second() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        let tries = (0..1000)
            .filter(|ms| {
                let now = start + Duration::from_millis(*ms);
                let tried = pace.take(now);
                if tried {
                    pace.missed(now);
                }
                tried
            })
            .count();
        assert_eq!(tries, 4);
        assert!(pace.hidden());
        pace.begin(start + Duration::from_secs(1));
        assert!(!pace.hidden());
    }

    #[test]
    fn a_frame_after_a_long_rest_is_a_short_one() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        assert_eq!(pace.begin(start), 0.0);
        assert_eq!(pace.begin(start + FRAME), 0.01);
        assert_eq!(pace.begin(start + Duration::from_secs(60)), 0.1);
    }

    #[test]
    fn the_rate_counts_the_frames_shown_and_not_the_rest() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        for i in 0..=60 {
            pace.begin(start + FRAME * i);
        }
        assert!((pace.rate() - 100.0).abs() < 0.5, "{}", pace.rate());
        let back = start + Duration::from_secs(60);
        for i in 0..=60 {
            pace.begin(back + FRAME * 2 * i);
        }
        assert!((pace.rate() - 50.0).abs() < 0.5, "{}", pace.rate());
    }
}
