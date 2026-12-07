//! Where a frame's time goes.
//!
//! A show that stutters is either lumap working too long on a frame or lumap waiting: for the
//! graphics card, for a display's refresh, for a camera. The two look the same on the wall and
//! are mended in different places. So the frame loop marks its parts here, and when a show runs
//! slow the log says which part it was.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How many frame starts the frame rate is read from.
const FRAMES: usize = 60;
/// How long one report covers.
const WINDOW: Duration = Duration::from_secs(2);
/// A show under this many frames a second runs slow.
const SLOW: f32 = 24.0;
/// How often a show that stays slow is said to be.
const SAY_EVERY: Duration = Duration::from_secs(10);

/// The parts of a frame, in the order the frame loop does them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The clock, the sources, the controllers, the cues and the music.
    Show,
    /// The camera and everything that looks through it: scans, vision, the recording.
    Camera,
    /// The journal, autosave, shortcuts and the window's own requests.
    Upkeep,
    /// The editor's panels, or the show-mode screen.
    Panels,
    /// The projector windows: what they show, drawn.
    Windows,
}

impl Part {
    /// Every part, in order.
    pub const ALL: [Self; 5] = [
        Self::Show,
        Self::Camera,
        Self::Upkeep,
        Self::Panels,
        Self::Windows,
    ];

    /// What the log calls it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Show => "the show",
            Self::Camera => "the camera",
            Self::Upkeep => "upkeep",
            Self::Panels => "the panels",
            Self::Windows => "the projector windows",
        }
    }
}

/// What the frames of one report cost: averages, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Costs {
    /// Frames a second.
    pub fps: f32,
    /// From one frame's start to the next.
    pub frame_ms: f32,
    /// lumap's own work, by [`Part`].
    pub parts_ms: [f32; 5],
    /// The longest frame of the report.
    pub worst_ms: f32,
}

impl Costs {
    /// What one part took.
    pub fn part_ms(&self, part: Part) -> f32 {
        self.parts_ms[part as usize]
    }

    /// lumap's own work in a frame.
    pub fn working_ms(&self) -> f32 {
        self.parts_ms.iter().sum()
    }

    /// The rest of a frame: waiting for the frame to be shown, or for the next to be asked for.
    pub fn waiting_ms(&self) -> f32 {
        (self.frame_ms - self.working_ms()).max(0.0)
    }

    /// The report in a sentence.
    fn story(&self) -> String {
        let parts: Vec<String> = Part::ALL
            .iter()
            .map(|p| format!("{} {:.0}", p.name(), self.part_ms(*p)))
            .collect();
        format!(
            "the show runs at {:.0} frames a second: a frame takes {:.0} ms; lumap works {:.0} ms \
             of it ({}) and waits {:.0} ms, for the graphics card or a display; the longest frame \
             took {:.0} ms",
            self.fps,
            self.frame_ms,
            self.working_ms(),
            parts.join(", "),
            self.waiting_ms(),
            self.worst_ms
        )
    }
}

/// Times the frame loop.
#[derive(Debug, Default)]
pub struct Pace {
    starts: VecDeque<Instant>,
    /// Where the part being timed began.
    mark: Option<Instant>,
    /// When the report being gathered began.
    opened: Option<Instant>,
    frames: u32,
    spent: [Duration; 5],
    worst: Duration,
    /// Every frame of the report being gathered was on air.
    aired: bool,
    costs: Option<Costs>,
    said: Option<Instant>,
    slow: bool,
}

impl Pace {
    /// A frame starts at `now`; `on_air` says whether a show is running, the only time a slow
    /// frame matters. Returns a line for the log when the show has turned slow (and every so
    /// often while it stays slow) and when it has recovered.
    pub fn begin(&mut self, now: Instant, on_air: bool) -> Option<(log::Level, String)> {
        if let Some(last) = self.starts.back() {
            self.worst = self.worst.max(now.saturating_duration_since(*last));
        }
        self.starts.push_back(now);
        while self.starts.len() > FRAMES {
            self.starts.pop_front();
        }
        self.mark = Some(now);
        let opened = *self.opened.get_or_insert(now);
        let span = now.saturating_duration_since(opened);
        let mut say = None;
        if span >= WINDOW && self.frames > 0 {
            let n = self.frames as f32;
            let costs = Costs {
                fps: n / span.as_secs_f32(),
                frame_ms: span.as_secs_f32() * 1000.0 / n,
                parts_ms: self.spent.map(|d| d.as_secs_f32() * 1000.0 / n),
                worst_ms: self.worst.as_secs_f32() * 1000.0,
            };
            self.costs = Some(costs);
            say = self.judge(&costs, now, self.aired && on_air);
            self.opened = Some(now);
            self.frames = 0;
            self.spent = [Duration::ZERO; 5];
            self.worst = Duration::ZERO;
        }
        self.aired = (self.frames == 0 || self.aired) && on_air;
        self.frames += 1;
        say
    }

    /// The part of the frame that began at the last mark is done at `now`.
    pub fn done(&mut self, part: Part, now: Instant) {
        if let Some(mark) = &mut self.mark {
            self.spent[part as usize] += now.saturating_duration_since(*mark);
            *mark = now;
        }
    }

    /// Frames a second over the last [`FRAMES`] frames.
    pub fn fps(&self) -> f32 {
        let (Some(first), Some(last)) = (self.starts.front(), self.starts.back()) else {
            return 0.0;
        };
        let span = last.saturating_duration_since(*first).as_secs_f32();
        if span <= 0.0 {
            0.0
        } else {
            (self.starts.len() - 1) as f32 / span
        }
    }

    /// The last finished report.
    pub fn costs(&self) -> Option<Costs> {
        self.costs
    }

    fn judge(&mut self, costs: &Costs, now: Instant, on_air: bool) -> Option<(log::Level, String)> {
        if on_air && costs.fps < SLOW {
            self.slow = true;
            let due = self
                .said
                .is_none_or(|at| now.saturating_duration_since(at) >= SAY_EVERY);
            if due {
                self.said = Some(now);
                return Some((log::Level::Warn, costs.story()));
            }
            return None;
        }
        if std::mem::take(&mut self.slow) {
            self.said = None;
            if on_air {
                return Some((
                    log::Level::Info,
                    format!("the show is back at {:.0} frames a second", costs.fps),
                ));
            }
        }
        None
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// Runs frames `gap` ms apart for `seconds`, each working `work` ms in every part.
    fn run(
        pace: &mut Pace,
        at: &mut Instant,
        seconds: f64,
        gap: u64,
        work: u64,
        on_air: bool,
    ) -> Vec<(log::Level, String)> {
        let mut said = Vec::new();
        let end = *at + Duration::from_secs_f64(seconds);
        while *at < end {
            said.extend(pace.begin(*at, on_air));
            let mut t = *at;
            for part in Part::ALL {
                t += Duration::from_millis(work);
                pace.done(part, t);
            }
            *at += Duration::from_millis(gap);
        }
        said
    }

    #[test]
    fn a_frame_rate_and_what_each_part_costs() {
        let mut pace = Pace::default();
        assert_eq!(pace.fps(), 0.0);
        assert!(pace.costs().is_none());
        let mut at = Instant::now();
        let said = run(&mut pace, &mut at, 5.0, 20, 2, true);
        assert!(said.is_empty(), "50 frames a second is not slow: {said:?}");
        assert!((pace.fps() - 50.0).abs() < 0.5, "{}", pace.fps());
        let costs = pace.costs().unwrap();
        assert!((costs.fps - 50.0).abs() < 0.5, "{costs:?}");
        assert!((costs.frame_ms - 20.0).abs() < 0.1);
        for part in Part::ALL {
            assert!((costs.part_ms(part) - 2.0).abs() < 0.01, "{part:?}");
        }
        assert!((costs.working_ms() - 10.0).abs() < 0.05);
        assert!((costs.waiting_ms() - 10.0).abs() < 0.1);
        assert!((costs.worst_ms - 20.0).abs() < 0.01);
    }

    #[test]
    fn a_slow_show_is_said_once_then_now_and_then_and_when_it_is_back() {
        let mut pace = Pace::default();
        let mut at = Instant::now();
        assert!(run(&mut pace, &mut at, 4.0, 16, 1, true).is_empty());
        // Six frames a second, and lumap hardly working: it waits.
        let said = run(&mut pace, &mut at, 25.0, 170, 4, true);
        assert_eq!(said.len(), 3, "at once, then every ten seconds: {said:?}");
        let (level, line) = &said[1];
        assert_eq!(*level, log::Level::Warn);
        assert!(line.contains("6 frames a second"), "{line}");
        assert!(line.contains("a frame takes 170 ms"), "{line}");
        assert!(line.contains("lumap works 20 ms"), "{line}");
        assert!(line.contains("the camera 4"), "{line}");
        assert!(line.contains("waits 150 ms"), "{line}");
        assert!(line.contains("longest frame took 170 ms"), "{line}");
        let said = run(&mut pace, &mut at, 6.0, 16, 1, true);
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].0, log::Level::Info);
        assert!(said[0].1.contains("back at"), "{}", said[0].1);
        assert!(run(&mut pace, &mut at, 6.0, 16, 1, true).is_empty());
    }

    #[test]
    fn slow_frames_matter_only_while_a_show_runs() {
        let mut pace = Pace::default();
        let mut at = Instant::now();
        // The editor at rest draws when something moves: that is not a slow show.
        assert!(run(&mut pace, &mut at, 12.0, 400, 3, false).is_empty());
        // Going on air in the middle of a report does not blame the show for the rest of it.
        let said = run(&mut pace, &mut at, 6.0, 16, 1, true);
        assert!(said.is_empty(), "{said:?}");
        // A show that was slow and then ended says nothing more.
        assert_eq!(run(&mut pace, &mut at, 5.0, 200, 3, true).len(), 1);
        assert!(run(&mut pace, &mut at, 5.0, 16, 1, false).is_empty());
        assert_eq!(run(&mut pace, &mut at, 5.0, 200, 3, true).len(), 1);
    }

    #[test]
    fn a_part_marked_before_any_frame_costs_nothing() {
        let mut pace = Pace::default();
        let at = Instant::now();
        pace.done(Part::Show, at);
        pace.done(Part::Windows, at + Duration::from_millis(5));
        assert!(pace.costs().is_none());
        assert_eq!(pace.fps(), 0.0);
        assert!(pace.begin(at + Duration::from_millis(9), true).is_none());
        assert_eq!(pace.fps(), 0.0, "one frame is no rate");
    }
}
