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
/// Sustained frames under this rate while live triggers the busy-computer warning.
pub const BUSY_FPS: f32 = 20.0;
/// Minimum editor frame rate required before starting a structured-light scan.
pub const SCAN_MIN_FPS: f32 = 20.0;
/// Number of consecutive 2-second windows under [`BUSY_FPS`] before flagging busy (~4 seconds).
const BUSY_REPORTS: u32 = 2;
/// Window frame-rate readout shifts to a warning colour below this FPS.
pub const WARN_FPS: f32 = 30.0;
/// How often a show that stays slow is said to be.
const SAY_EVERY: Duration = Duration::from_secs(10);
/// How many recent frame times the percentiles are read from (about five seconds at 60 fps).
pub const TIMES: usize = 300;

/// How long a frame of a moving wall lasts: a little under the 16.7 ms of a 60 Hz display, whose
/// own refresh then sets the pace.
pub const FRAME: Duration = Duration::from_millis(16);
/// How long one lasts while lumap is asked to save power.
pub const FRAME_ECO: Duration = Duration::from_millis(33);

/// How long to wait before the next frame, when frames are to start `frame` apart and this one
/// began at `started`: what its own work has left of that time. Waiting the whole of it after
/// the work would make every frame as long as both together, and no wall would ever reach the
/// rate its display has.
///
/// Never nothing, also when the work took longer: a frame asked for at once is one egui draws
/// twice.
#[must_use]
pub fn next_frame_in(started: Instant, now: Instant, frame: Duration) -> Duration {
    frame
        .saturating_sub(now.saturating_duration_since(started))
        .max(Duration::from_millis(1))
}

/// The 50th, 95th and 99th percentile of recent frame times, in milliseconds: what a frame
/// usually takes, and how long the worst one in twenty and in a hundred took.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Percentiles {
    /// The median frame.
    pub p50_ms: f32,
    /// One frame in twenty takes at least this long.
    pub p95_ms: f32,
    /// One frame in a hundred takes at least this long.
    pub p99_ms: f32,
    /// How many frame times they were read from.
    pub frames: usize,
}

/// The nearest-rank `p`th percentile (0 to 100) of `sorted`, which is in ascending order;
/// `None` when it is empty.
#[must_use]
pub fn percentile(sorted: &[f32], p: f32) -> Option<f32> {
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let rank = (p.clamp(0.0, 100.0) / 100.0 * n as f32).ceil() as usize;
    Some(sorted[rank.clamp(1, n) - 1])
}

/// The percentiles of `times` (milliseconds, any order; non-finite ones are left out), or
/// `None` when there is none.
#[must_use]
pub fn percentiles(times: impl IntoIterator<Item = f32>) -> Option<Percentiles> {
    let mut sorted: Vec<f32> = times.into_iter().filter(|t| t.is_finite()).collect();
    sorted.sort_by(f32::total_cmp);
    Some(Percentiles {
        p50_ms: percentile(&sorted, 50.0)?,
        p95_ms: percentile(&sorted, 95.0)?,
        p99_ms: percentile(&sorted, 99.0)?,
        frames: sorted.len(),
    })
}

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

    /// The slowest of lumap's own frame parts.
    #[must_use]
    pub fn slowest_part(&self) -> (Part, f32) {
        Part::ALL
            .into_iter()
            .map(|p| (p, self.part_ms(p)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((Part::Show, 0.0))
    }

    /// Short bottleneck label (`"show"`, `"camera"`, `"upkeep"`, `"panels"`, `"windows"`, or
    /// `"waiting"`) and its average milliseconds per frame.
    #[must_use]
    pub fn bottleneck(&self) -> (&'static str, f32) {
        let (part, ms) = self.slowest_part();
        let wait = self.waiting_ms();
        if wait > ms {
            ("waiting", wait)
        } else {
            let short = match part {
                Part::Show => "show",
                Part::Camera => "camera",
                Part::Upkeep => "upkeep",
                Part::Panels => "panels",
                Part::Windows => "windows",
            };
            (short, ms)
        }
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
    /// The last [`TIMES`] frame times (one start to the next), in milliseconds.
    times: VecDeque<f32>,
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
    busy_streak: u32,
    busy: bool,
    /// What the parts of the frame under way have taken so far.
    this: [Duration; 5],
    /// What the parts of the frame before it took, and how long after the one before that
    /// it began.
    last: ([Duration; 5], Duration),
    /// Every projector's missed pictures.
    pub missed: crate::missed::Ledger,
}

/// What weighs on a show that misses pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heavy<'a> {
    /// A source, by its name.
    Source(&'a str),
    /// A part of the frame.
    Part(Part),
}

/// A part or a source under this many milliseconds a frame is not what holds a show up.
pub const HEAVY_MS: f32 = 4.0;

/// The live line's words for how the show runs: "Smooth", or how many pictures the projectors
/// missed in the last minute and what is heavy ("Missed 12 pictures in the last minute: Aurora
/// is heavy"). The numbers behind it stay on hover and in `/lab/state`.
#[must_use]
pub fn said(missed_last_minute: u32, heavy: Option<Heavy<'_>>) -> String {
    if missed_last_minute == 0 {
        return "Smooth".to_string();
    }
    let missed = format!(
        "Missed {} in the last minute",
        lumap_core::words::count(missed_last_minute as usize, "picture")
    );
    match heavy {
        None => missed,
        Some(Heavy::Source(name)) => format!("{missed}: {name} is heavy"),
        Some(Heavy::Part(part)) => {
            let verb = match part {
                Part::Panels | Part::Windows => "are",
                Part::Show | Part::Camera | Part::Upkeep => "is",
            };
            format!("{missed}: {} {verb} heavy", part.name())
        }
    }
}

/// Content that draws too slowly to look like it moves, as [`Pace::said`] and the status bar name
/// it ("Winter window is slow here"), and what that means, for the hover. `None` while all of it
/// keeps up. A slow look slows only itself, so neither the frame rate nor the missed pictures
/// tell of it.
#[must_use]
pub fn slow_here(sources: &lumap_sources::SourceSet) -> Option<(String, String)> {
    slow_words(&sources.slow_looks())
}

/// [`slow_here`] for these looks and the milliseconds a picture of each takes, slowest first.
#[must_use]
pub fn slow_words(slow: &[(&str, f32)]) -> Option<(String, String)> {
    let (first, _) = slow.first()?;
    let words = match slow.len() {
        1 => format!("{first} is slow here"),
        n => format!("{first} and {} more are slow here", n - 1),
    };
    let rates: Vec<String> = slow
        .iter()
        .map(|(name, ms)| {
            let rate = (1000.0 / ms.max(1.0)).round().max(1.0) as usize;
            format!(
                "{name}: about {} a second",
                lumap_core::words::count(rate, "picture")
            )
        })
        .collect();
    Some((
        words,
        format!(
            "Too heavy for this computer to move smoothly. Films and cameras keep their pace.\n{}",
            rates.join("\n")
        ),
    ))
}

impl Pace {
    /// What the parts of the last finished frame took, and the time from its start to the
    /// start of the frame under way.
    #[must_use]
    pub fn last_frame(&self) -> ([Duration; 5], Duration) {
        self.last
    }

    /// What weighs on the show: the heaviest source when one takes [`HEAVY_MS`] or more a
    /// frame, otherwise the slowest part of the frame when that does.
    #[must_use]
    pub fn heavy<'a>(&self, sources: &'a lumap_sources::SourceSet) -> Option<Heavy<'a>> {
        if let Some((name, _)) = sources
            .heaviest_sources(1)
            .into_iter()
            .find(|(_, ms)| *ms >= HEAVY_MS)
        {
            return Some(Heavy::Source(name));
        }
        let (part, ms) = self.costs?.slowest_part();
        (ms >= HEAVY_MS).then_some(Heavy::Part(part))
    }

    /// [`said`] for this show at `now`, or [`slow_here`] when no picture was missed but a look is
    /// slow by itself.
    #[must_use]
    pub fn said(&self, now: Instant, sources: &lumap_sources::SourceSet) -> String {
        let missed = self.missed.last_minute(now);
        match slow_here(sources) {
            Some((words, _)) if missed == 0 => words,
            _ => said(missed, self.heavy(sources)),
        }
    }

    /// A frame starts at `now`; `on_air` says whether a show is running, the only time a slow
    /// frame matters. Returns a line for the log when the show has turned slow (and every so
    /// often while it stays slow) and when it has recovered.
    pub fn begin(&mut self, now: Instant, on_air: bool) -> Option<(log::Level, String)> {
        if let Some(last) = self.starts.back() {
            let gap = now.saturating_duration_since(*last);
            self.last = (std::mem::take(&mut self.this), gap);
            self.worst = self.worst.max(gap);
            self.times.push_back(gap.as_secs_f32() * 1000.0);
            while self.times.len() > TIMES {
                self.times.pop_front();
            }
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
            let report_on_air = self.aired && on_air;
            if report_on_air && costs.fps < BUSY_FPS {
                self.busy_streak = self.busy_streak.saturating_add(1);
                if self.busy_streak >= BUSY_REPORTS {
                    self.busy = true;
                }
            } else {
                self.busy_streak = 0;
                self.busy = false;
            }
            say = self.judge(&costs, now, report_on_air);
            self.opened = Some(now);
            self.frames = 0;
            self.spent = [Duration::ZERO; 5];
            self.worst = Duration::ZERO;
        }
        if !on_air {
            self.busy_streak = 0;
            self.busy = false;
        }
        self.aired = (self.frames == 0 || self.aired) && on_air;
        self.frames += 1;
        say
    }

    /// The part of the frame that began at the last mark is done at `now`.
    pub fn done(&mut self, part: Part, now: Instant) {
        if let Some(mark) = &mut self.mark {
            let took = now.saturating_duration_since(*mark);
            self.spent[part as usize] += took;
            self.this[part as usize] += took;
            *mark = now;
        }
    }

    /// Frames a second over the last `FRAMES` frames.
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

    /// The percentiles of the last [`TIMES`] frame times; `None` before a second frame.
    #[must_use]
    pub fn percentiles(&self) -> Option<Percentiles> {
        percentiles(self.times.iter().copied())
    }

    /// The last finished report.
    pub fn costs(&self) -> Option<Costs> {
        self.costs
    }

    /// True when the show has been playing under [`BUSY_FPS`] (20 fps) for several seconds while live.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// User-facing warning when [`Self::is_busy`] is true.
    #[must_use]
    pub fn busy_message(&self) -> Option<String> {
        self.busy.then(|| {
            let fps = self.costs.map_or_else(|| self.fps(), |c| c.fps).max(0.0);
            format!("The computer is busy: playing at {fps:.0} fps")
        })
    }

    /// Returns an actionable refusal message when the editor frame rate is below [`SCAN_MIN_FPS`],
    /// naming the slowest frame part and heaviest sources so a scan does not fail mid-stripes.
    #[must_use]
    pub fn slow_for_scan(&self, sources: &lumap_sources::SourceSet) -> Option<String> {
        let costs = self.costs?;
        if costs.fps >= SCAN_MIN_FPS {
            return None;
        }
        // An idle editor resting on OS events spends almost all its interval waiting with tiny
        // active work (`< 25 ms`); only refuse when active work actually threatens stripe timing.
        if costs.bottleneck().0 == "waiting" && costs.working_ms() < 25.0 {
            return None;
        }
        let (part, ms) = costs.bottleneck();
        let heavy = sources.heaviest_sources(3);
        let detail = if heavy.is_empty() {
            format!("slowest part: {part} ({ms:.0} ms)")
        } else {
            let list: Vec<String> = heavy
                .into_iter()
                .map(|(id, src_ms)| format!("{id} ({src_ms:.1} ms)"))
                .collect();
            format!(
                "slowest part: {part} ({ms:.0} ms); heaviest sources: {}",
                list.join(", ")
            )
        };
        Some(format!(
            "lumap is drawing too slowly to time scan stripes ({:.0} fps, a scan needs {SCAN_MIN_FPS:.0}). Live previews are paused during the scan; if it still misses stripes, pause the heaviest looks first ({detail}).",
            costs.fps.max(0.0)
        ))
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

    #[test]
    fn busy_computer_flags_sustained_sub_20_fps_while_live_and_clears_on_recovery() {
        let mut pace = Pace::default();
        let mut at = Instant::now();
        // Smooth 50 fps: not busy.
        run(&mut pace, &mut at, 4.02, 20, 2, true);
        assert!(!pace.is_busy());
        assert_eq!(pace.busy_message(), None);

        // One single slow window (~2.2 s at 10 fps) is not yet sustained.
        run(&mut pace, &mut at, 2.2, 100, 10, true);
        assert!(!pace.is_busy(), "a single 2s dip should not warn yet");

        // Second consecutive slow window triggers the busy warning with exact text.
        run(&mut pace, &mut at, 2.2, 100, 10, true);
        assert!(pace.is_busy());
        let msg = pace.busy_message().unwrap();
        assert!(
            msg.starts_with("The computer is busy: playing at "),
            "unexpected message: {msg}"
        );
        assert_eq!(pace.costs().unwrap().bottleneck().0, "waiting");

        // Leaving show mode clears the busy state immediately.
        at += Duration::from_millis(20);
        pace.begin(at, false);
        assert!(!pace.is_busy());

        // Slow frames while offline in editor never flag busy.
        run(&mut pace, &mut at, 5.0, 100, 10, false);
        assert!(!pace.is_busy());

        // Recovering back above 20 fps while live clears busy as well.
        run(&mut pace, &mut at, 6.5, 100, 10, true);
        assert!(pace.is_busy());
        run(&mut pace, &mut at, 3.0, 20, 2, true);
        assert!(!pace.is_busy());
    }

    #[test]
    fn slow_for_scan_flags_under_20_fps_and_names_slow_part() {
        let mut pace = Pace::default();
        let sources = lumap_sources::SourceSet::open(
            &lumap_core::project::Project::default(),
            std::path::Path::new("."),
        )
        .0;
        assert_eq!(pace.slow_for_scan(&sources), None);

        let mut at = Instant::now();
        run(&mut pace, &mut at, 4.02, 20, 2, false);
        assert_eq!(pace.slow_for_scan(&sources), None);

        // Drop to ~8 fps (125 ms per frame).
        run(&mut pace, &mut at, 2.5, 125, 10, false);
        let msg = pace.slow_for_scan(&sources).unwrap();
        assert!(msg.contains("too slowly to time scan stripes"), "{msg}");
        assert!(msg.contains("waiting"), "{msg}");
    }

    #[test]
    fn slow_for_scan_ignores_idle_rest_frames_below_20_fps() {
        let mut pace = Pace::default();
        let sources = lumap_sources::SourceSet::open(
            &lumap_core::project::Project::default(),
            std::path::Path::new("."),
        )
        .0;
        let mut at = Instant::now();
        // Idle editor repaints slowly (~5 fps) with tiny active work (5 * 2 = 10 ms): not busy.
        run(&mut pace, &mut at, 2.5, 200, 2, false);
        assert_eq!(pace.slow_for_scan(&sources), None);
    }

    #[test]
    fn the_next_frame_is_counted_from_the_start_of_this_one() {
        let started = Instant::now();
        let after =
            |work: u64| next_frame_in(started, started + Duration::from_millis(work), FRAME);
        assert_eq!(after(0), FRAME);
        assert_eq!(after(10), Duration::from_millis(6));
        // Late already: as soon as can be, but never at once.
        assert_eq!(after(16), Duration::from_millis(1));
        assert_eq!(after(40), Duration::from_millis(1));
        // A clock that reads before the start counts as no work done.
        assert_eq!(
            next_frame_in(started + Duration::from_millis(5), started, FRAME_ECO),
            FRAME_ECO
        );
    }

    #[test]
    fn percentiles_by_nearest_rank() {
        let sorted: Vec<f32> = (1..=100u8).map(f32::from).collect();
        assert_eq!(percentile(&sorted, 50.0), Some(50.0));
        assert_eq!(percentile(&sorted, 95.0), Some(95.0));
        assert_eq!(percentile(&sorted, 99.0), Some(99.0));
        assert_eq!(percentile(&sorted, 0.0), Some(1.0));
        assert_eq!(percentile(&sorted, 100.0), Some(100.0));
        assert_eq!(percentile(&sorted, 250.0), Some(100.0));
        assert_eq!(percentile(&[], 50.0), None);
        assert_eq!(percentile(&[7.0], 99.0), Some(7.0));
        // Any order in, non-finite times left out.
        let p = percentiles([3.0, f32::NAN, 1.0, 2.0, f32::INFINITY]).unwrap();
        assert_eq!((p.p50_ms, p.p95_ms, p.p99_ms, p.frames), (2.0, 3.0, 3.0, 3));
        assert!(percentiles([f32::NAN]).is_none());
        assert!(percentiles(Vec::new()).is_none());
    }

    #[test]
    fn the_pace_keeps_the_percentiles_of_its_last_frames() {
        let mut pace = Pace::default();
        assert!(pace.percentiles().is_none());
        let mut at = Instant::now();
        pace.begin(at, false);
        assert!(
            pace.percentiles().is_none(),
            "one frame has no frame time yet"
        );
        // 99 frames 10 ms apart, then one 100 ms hitch.
        for _ in 0..99 {
            at += Duration::from_millis(10);
            pace.begin(at, false);
        }
        at += Duration::from_millis(100);
        pace.begin(at, false);
        let p = pace.percentiles().unwrap();
        assert_eq!(p.frames, 100);
        assert!((p.p50_ms - 10.0).abs() < 0.01, "{p:?}");
        assert!((p.p95_ms - 10.0).abs() < 0.01, "{p:?}");
        assert!((p.p99_ms - 10.0).abs() < 0.01, "{p:?}");
        assert!(p.p99_ms <= 100.0);
        // The ring keeps only the last TIMES frames: the hitch ages out.
        for _ in 0..TIMES {
            at += Duration::from_millis(20);
            pace.begin(at, false);
        }
        let p = pace.percentiles().unwrap();
        assert_eq!(p.frames, TIMES);
        assert!((p.p99_ms - 20.0).abs() < 0.01, "{p:?}");
    }

    #[test]
    fn the_live_line_says_smooth_or_the_count_and_what_is_heavy() {
        assert_eq!(said(0, None), "Smooth");
        assert_eq!(said(0, Some(Heavy::Source("Aurora"))), "Smooth");
        assert_eq!(
            said(12, Some(Heavy::Source("Aurora"))),
            "Missed 12 pictures in the last minute: Aurora is heavy"
        );
        assert_eq!(
            said(1, Some(Heavy::Part(Part::Panels))),
            "Missed 1 picture in the last minute: the panels are heavy"
        );
        assert_eq!(
            said(3, Some(Heavy::Part(Part::Camera))),
            "Missed 3 pictures in the last minute: the camera is heavy"
        );
        assert_eq!(said(2, None), "Missed 2 pictures in the last minute");
    }

    #[test]
    fn slow_looks_are_named_with_the_pictures_a_second_they_reach() {
        assert_eq!(slow_words(&[]), None);
        let (words, why) = slow_words(&[("Winter window", 111.0)]).unwrap();
        assert_eq!(words, "Winter window is slow here");
        assert!(
            why.ends_with("Winter window: about 9 pictures a second"),
            "{why}"
        );
        let (words, why) =
            slow_words(&[("Snow", 3000.0), ("Fire", 100.0), ("Rain", 50.0)]).unwrap();
        assert_eq!(words, "Snow and 2 more are slow here");
        assert!(why.contains("Snow: about 1 picture a second"), "{why}");
        assert!(why.contains("Rain: about 20 pictures a second"), "{why}");
    }

    #[test]
    fn the_pace_keeps_the_last_frame_s_parts_and_names_a_heavy_part() {
        let sources = lumap_sources::SourceSet::open(
            &lumap_core::project::Project::default(),
            std::path::Path::new("."),
        )
        .0;
        let mut pace = Pace::default();
        let mut at = Instant::now();
        assert_eq!(pace.heavy(&sources), None);
        assert_eq!(pace.said(at, &sources), "Smooth");
        // Frames 20 ms apart, every part working 2 ms: nothing is heavy.
        run(&mut pace, &mut at, 2.1, 20, 2, true);
        let (parts, gap) = pace.last_frame();
        assert_eq!(parts, [Duration::from_millis(2); 5]);
        assert_eq!(gap, Duration::from_millis(20));
        assert_eq!(pace.heavy(&sources), None);
        // Every part working 6 ms: the first of the slowest is named.
        run(&mut pace, &mut at, 2.1, 40, 6, true);
        assert!(matches!(pace.heavy(&sources), Some(Heavy::Part(_))));
        let refresh = crate::missed::refresh_of(None);
        pace.missed.drawn("left", at, refresh, true);
        pace.missed
            .drawn("left", at + Duration::from_millis(50), refresh, true);
        let line = pace.said(at + Duration::from_millis(50), &sources);
        assert!(
            line.starts_with("Missed 2 pictures in the last minute: "),
            "{line}"
        );
        assert!(line.ends_with(" heavy"), "{line}");
    }
}
