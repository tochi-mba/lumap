//! The scan as the sheet tells it: what it is doing with the pattern that is up, how clearly
//! the camera read each stripe pair, how long is left, and, while the scan is paused for the
//! camera to be aimed, what the camera sees right now.
//!
//! Nothing here decides anything about the scan itself, with one exception: a camera that has
//! been aimed well for a moment starts the framing check again by itself, once a projector.

use super::{DriftReport, Phase, ScanSession};
use crate::camera::{self, CameraHub};
use crate::scan::preview::Preview;
use crate::scan::verdict::Checked;
use crate::scan::ScanData;
use lumap_vision::framing::{self, Framing, Problem, Side};
use lumap_vision::graycode::{Axis, PatternFrame};
use lumap_vision::sighting::{AimArrow, AimGuide, AimKind};
use lumap_vision::Gray;
use std::time::{Duration, Instant};

/// How often the camera's view is checked while it is being aimed.
const AIM_EVERY: Duration = Duration::from_millis(300);
/// How long the view must have looked right before the scan checks again by itself.
pub const AIM_HOLD: Duration = Duration::from_millis(1500);
/// Patterns photographed before the pace so far says anything about the time left.
const PACE_AFTER: usize = 3;

/// Why a stripe pair was photographed again (or flagged as suspect).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatReason {
    /// A late camera frame left one photo showing the wrong pattern.
    Late,
    /// Something moved inside the lit view during the pair.
    MovedObject,
    /// The camera moved between the baseline and this pair.
    CameraMoved,
    /// Daylight or a room lamp changed smoothly across the scene.
    Daylight,
}

impl RepeatReason {
    /// Short plain-English phrase describing why the pair was repeated.
    pub fn words(self) -> &'static str {
        match self {
            Self::Late => "a late camera frame",
            Self::MovedObject => "something moved in the light",
            Self::CameraMoved => "the camera moved",
            Self::Daylight => "the room's light changed",
        }
    }

    /// What the person can do about it while the scan takes the photos again.
    pub fn advice(self) -> &'static str {
        match self {
            Self::Late => "Nothing to do: lumap waits longer for the camera from here on.",
            Self::MovedObject => "Stay out of the light until the scan is done.",
            Self::CameraMoved => "Leave the camera where it is and do not touch it.",
            Self::Daylight => "Keep the room's lights and curtains as they are now.",
        }
    }

    /// The sentence the scan sheet shows while a pair is being photographed again.
    pub fn retake_note(self) -> String {
        format!("Taking photos again: {}. {}", self.words(), self.advice())
    }
}

/// A stripe pair that still failed the sum-rule check after its allowed repeats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuspectPair {
    /// Across the projector or down it.
    pub axis: Axis,
    /// Which stripe of the code: the larger, the coarser.
    pub bit: u32,
    /// Why the pair failed verification.
    pub reason: RepeatReason,
    /// Share of lit thumbnail cells whose residual exceeded the alarm threshold.
    pub alarm_fraction: f64,
    /// Largest absolute relative residual observed across the lit thumbnail.
    pub peak_error: f64,
    /// Number of repeats attempted for this pair.
    pub repeats: u8,
}

/// A white and black baseline snapshot recorded during a projector scan, for nearest-in-time use.
#[derive(Debug, Clone)]
pub struct BaselineSnapshot {
    /// Pattern frame index from which this baseline became active.
    pub from_frame: usize,
    /// Camera photo of solid white projection.
    pub white: Gray,
    /// Camera photo of solid black projection.
    pub black: Gray,
}

/// One stripe pair, once both its photos are taken.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pair {
    /// Across the projector or down it.
    pub axis: Axis,
    /// Which stripe of the code: the larger, the coarser.
    pub bit: u32,
    /// How clearly the camera read it: near 1 for crisp stripes, falling towards 0 as they
    /// get finer than it can tell apart.
    pub contrast: f64,
    /// Photographed twice: a problem spoiled the first attempt.
    pub reshot: bool,
    /// Why this pair was repeated, when it was.
    pub repeat_reason: Option<RepeatReason>,
}

/// What the scan is doing with the pattern that is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Waiting for the camera to start and settle.
    Starting,
    /// The pattern is on the wall; the camera has not shown it yet.
    Projected,
    /// The camera shows it; waiting for the picture to hold still.
    Seen,
    /// Taking the photo: frames gathered, of how many.
    Photographing(usize, usize),
    /// The camera is sending a blank picture.
    Blank,
}

/// What the story keeps for the projector being scanned, and what it found out about the ones
/// before.
#[derive(Debug, Clone, Default)]
pub struct Story {
    /// The stripe pairs photographed so far.
    pairs: Vec<Pair>,
    /// The camera's view as it is now, while it is being aimed.
    aim: Option<Framing>,
    /// When that was last checked.
    aimed_at: Option<Instant>,
    /// Since when the view has looked right.
    good_since: Option<Instant>,
    /// The black photo at half size, for the checks while aiming.
    black: Option<Gray>,
    /// The projector (by position) whose one automatic re-check has been used.
    auto_checked: Option<usize>,
    /// How many times the view has been checked while aiming.
    aims: u64,
    /// Per-pair sum-rule verification state for this projector.
    pub(super) verify: super::verify::VerifyState,
    /// Why the pair being photographed now is a retake, until it is accepted.
    pub(super) retake: Option<RepeatReason>,
    /// What each projector's scan found out about itself, kept once its photos are taken.
    pub(super) checked: Vec<Checked>,
}

impl Story {
    /// Starts over for a projector, or for the same one photographed again from white. The
    /// automatic re-check stays used, or a view that looks right live and wrong in the photos
    /// would check again for ever. A retake's reason stays too: stripes started over because
    /// the camera moved still say so until the next pair is accepted. What the projectors before
    /// found out about themselves is for the results, and stays.
    pub(super) fn reset(&mut self) {
        *self = Self {
            auto_checked: self.auto_checked,
            retake: self.retake,
            checked: std::mem::take(&mut self.checked),
            ..Self::default()
        };
    }

    /// Records a stripe pair.
    pub(super) fn pair(&mut self, pair: Pair) {
        self.pairs.push(pair);
    }
}

impl ScanSession {
    /// The stripe pairs photographed so far for this projector.
    pub fn pairs(&self) -> &[Pair] {
        &self.story.pairs
    }

    /// Why the scan is photographing a pair (or white and black, or all the stripes) again
    /// right now, from the moment the check finds it until the retake is accepted.
    pub fn retaking(&self) -> Option<RepeatReason> {
        self.story.retake
    }

    /// What projector `id`'s scan found out about itself while it ran. `None` until its photos
    /// are taken, for photos read again, and for a scan that was not taken in.
    pub fn checked(&self, id: &str) -> Option<&Checked> {
        self.story.checked.iter().find(|c| c.projector == id)
    }

    /// Keeps what projector `id`'s scan found out about itself, before the next one's story
    /// starts over.
    pub(super) fn keep_checked(&mut self, id: &str) {
        let verify = &self.story.verify;
        let checked = Checked {
            projector: id.to_string(),
            closing: verify.closing_check,
            suspects: verify.suspect_pairs.clone(),
            unchecked: verify.disabled,
            placed: self.preview.as_ref().and_then(Preview::precision),
        };
        self.story.checked.push(checked);
    }

    /// Says what a projector's scan found out about itself, for headless UI tests of the
    /// results.
    #[doc(hidden)]
    pub fn check_for_test(&mut self, checked: Checked) {
        self.story.checked.push(checked);
    }

    /// Lands `reports` as what this finished drift check found, for headless UI tests.
    #[doc(hidden)]
    pub fn drift_for_test(&mut self, reports: Vec<DriftReport>) {
        self.drifts = reports;
        self.phase = Phase::Done;
    }

    /// Puts the scan at its projector number `at`, from 0, for headless UI tests of stopping it.
    #[doc(hidden)]
    pub fn reach_for_test(&mut self, at: usize) {
        self.current = at;
    }

    /// Cumulative sub-4 px camera shift correction applied to later photos, in camera pixels.
    pub fn camera_shift(&self) -> (f64, f64) {
        self.story.verify.camera_shift
    }

    /// White and black baseline snapshots captured during this projector scan, oldest first.
    pub fn baselines(&self) -> &[BaselineSnapshot] {
        &self.story.verify.baselines
    }

    /// Stripe pairs this projector's scan shows, across and down.
    pub fn stripes(&self) -> (u32, u32) {
        let at = self.current.min(self.projectors.len().saturating_sub(1));
        self.projectors
            .get(at)
            .map_or((0, 0), |(_, w, h)| self.code_for(*w, *h).bits())
    }

    /// The pattern on the wall now.
    pub fn pattern(&self) -> Option<PatternFrame> {
        let code = self.code.as_ref()?;
        (self.shown && self.phase == Phase::Showing)
            .then(|| {
                self.story
                    .verify
                    .closing_pattern()
                    .or_else(|| code.frames().get(self.frame).copied())
            })
            .flatten()
    }

    /// What the scan is doing with it.
    pub fn stage(&self) -> Stage {
        if self.blank_since.is_some() {
            Stage::Blank
        } else if self.camera_wait.is_some() || (self.frame == 0 && !self.shown) {
            Stage::Starting
        } else if self.changed_at.is_none() {
            Stage::Projected
        } else if self.collected.is_empty() {
            Stage::Seen
        } else {
            Stage::Photographing(self.collected.len(), self.frames_per_pattern())
        }
    }

    /// How long the pattern that is up has been on the wall.
    pub fn waited(&self, now: Instant) -> Duration {
        if self.shown {
            now.saturating_duration_since(self.shown_at)
        } else {
            Duration::ZERO
        }
    }

    /// Every delay measured between a pattern going up and the camera showing it.
    pub fn lags(&self) -> &[Duration] {
        &self.lags
    }

    /// Stripe pairs photographed twice so far for this projector.
    pub fn reshoots(&self) -> u32 {
        self.tally.reshoots
    }

    /// How long the scan still takes at the pace it has kept so far, for this projector and
    /// the ones after it. `None` until a few patterns are in; a careful scan, slow from the
    /// start, guesses from its settle and frames until then. A projector that turned careful
    /// part-way is paced by its careful photos alone.
    pub fn time_left(&self, now: Instant) -> Option<Duration> {
        let frames = self.code.as_ref()?.frames().len();
        if self.phase != Phase::Showing {
            return None;
        }
        let (from, since) = self.pace.unwrap_or((0, self.began));
        let paced = self.frame.saturating_sub(from);
        let each = if paced >= PACE_AFTER {
            now.saturating_duration_since(since).as_secs_f64() / paced as f64
        } else if self.careful {
            self.careful_each().as_secs_f64()
        } else {
            return None;
        };
        let after = self.projectors.len().saturating_sub(self.current + 1);
        let left = frames.saturating_sub(self.frame) + after * frames;
        Some(Duration::from_secs_f64(each * left as f64))
    }

    /// The projectors of this scan, in the order they are scanned.
    pub fn projectors(&self) -> impl Iterator<Item = &str> {
        self.projectors.iter().map(|(id, _, _)| id.as_str())
    }

    /// Scans that have finished decoding and are not yet in the show.
    pub fn scanned(&self) -> &[ScanData] {
        &self.scans
    }

    /// The camera's view as it is now, while the scan is paused for it to be aimed.
    pub fn aim_view(&self) -> Option<&Framing> {
        matches!(self.phase, Phase::Adjust(_))
            .then_some(self.story.aim.as_ref())
            .flatten()
    }

    /// Unified camera-perspective aiming guide for the scan sheet's adjust view (`Aim it` style).
    pub fn aim_guide(&self) -> Option<AimGuide> {
        let view = self.aim_view().or(self.framing())?;
        Some(guide_from_framing(view))
    }

    /// Counts the checks of the view while aiming, so the sheet knows when it changed.
    pub fn aim_count(&self) -> u64 {
        self.story.aims
    }

    /// How long until the scan checks the view again by itself: counting down while the view
    /// looks right, `None` when it does not or this projector's automatic check is used.
    pub fn auto_check_in(&self, now: Instant) -> Option<Duration> {
        let since = self.story.good_since?;
        (self.story.auto_checked != Some(self.current))
            .then(|| AIM_HOLD.saturating_sub(now.saturating_duration_since(since)))
    }

    /// While the scan is paused for the camera to be aimed: keeps the camera running, checks
    /// what it sees a few times a second against the black photo, and once the view has looked
    /// right for a moment starts the real check again (once a projector).
    pub(super) fn aim(&mut self, hub: &mut CameraHub, now: Instant) {
        let Some(stream) = hub.ensure(&self.camera, now) else {
            return;
        };
        let stream = self.watched(stream);
        let due = self
            .story
            .aimed_at
            .is_none_or(|t| now.saturating_duration_since(t) >= AIM_EVERY);
        let (true, Some(frame), Some(black)) = (due, stream.latest(), &self.black_gray) else {
            return;
        };
        self.story.aimed_at = Some(now);
        let black = self.story.black.get_or_insert_with(|| halved(black));
        let live = halved(&Gray::from_rgba(&camera::to_rgba(&frame)));
        if (live.width, live.height) != (black.width, black.height) {
            // The camera came back at another size: only the real check can judge it.
            self.story.aim = None;
            self.story.good_since = None;
            return;
        }
        let view = framing::check(&live, black);
        let good = view.good();
        self.story.aim = Some(view);
        self.story.aims += 1;
        if !good {
            self.story.good_since = None;
            return;
        }
        let since = *self.story.good_since.get_or_insert(now);
        let held = now.saturating_duration_since(since) >= AIM_HOLD;
        if held && self.story.auto_checked != Some(self.current) {
            self.story.auto_checked = Some(self.current);
            log::info!(target: "lumap::scan", "the camera's view looks right now; checking again");
            self.retry();
        }
    }
}

/// Converts live [`Framing`] into an [`AimGuide`] with camera-perspective arrow and short words.
fn guide_from_framing(view: &Framing) -> AimGuide {
    if view.good() {
        return AimGuide {
            kind: AimKind::GotIt,
            words: "Got it".into(),
            detail: view
                .far()
                .unwrap_or_else(|| "Every projector edge is inside the camera's view.".to_string()),
            arrow: AimArrow::None,
            border_signal: true,
            squares: None,
            corners: None,
            turn: None,
            delay: None,
            floor: 0.0,
            doubt: None,
        };
    }
    let Some(first) = view.problems.iter().find(|p| p.pauses()) else {
        return AimGuide::searching();
    };
    let (kind, arrow, words) = match first {
        Problem::Blind => (
            AimKind::NoSignal,
            AimArrow::None,
            "Can you read this? Then turn the camera towards it.".to_string(),
        ),
        Problem::CutOff(sides) => {
            let has = |s: Side| sides.contains(&s);
            if (has(Side::Left) && has(Side::Right)) || (has(Side::Top) && has(Side::Bottom)) {
                (AimKind::Guided, AimArrow::Back, "Move it back".to_string())
            } else {
                match sides[0] {
                    Side::Left => (AimKind::Guided, AimArrow::Left, "Turn it left".to_string()),
                    Side::Right => (
                        AimKind::Guided,
                        AimArrow::Right,
                        "Turn it right".to_string(),
                    ),
                    Side::Top => (AimKind::Guided, AimArrow::Up, "Turn it up".to_string()),
                    Side::Bottom => (AimKind::Guided, AimArrow::Down, "Turn it down".to_string()),
                }
            }
        }
        Problem::Bars(_) => (
            AimKind::Guided,
            AimArrow::None,
            "Turn the phone".to_string(),
        ),
        Problem::Small(_) | Problem::Far(_) => {
            (AimKind::Guided, AimArrow::None, "Move closer".to_string())
        }
        Problem::Blocked(_) => (
            AimKind::Guided,
            AimArrow::None,
            "Something in the light".to_string(),
        ),
        Problem::Burnt(_) | Problem::Overlit(_) => {
            (AimKind::Unsure, AimArrow::None, "Too bright".to_string())
        }
        Problem::Dim | Problem::Washed(_) => {
            (AimKind::Unsure, AimArrow::None, "Cannot tell".to_string())
        }
    };
    AimGuide {
        kind,
        words,
        detail: first.advice(),
        arrow,
        border_signal: false,
        squares: None,
        corners: None,
        turn: None,
        delay: None,
        floor: 0.0,
        doubt: None,
    }
}

/// A picture at half its size: each pixel the mean of four.
fn halved(g: &Gray) -> Gray {
    let (w, h) = ((g.width / 2).max(1), (g.height / 2).max(1));
    Gray::from_fn(w, h, |x, y| {
        let at = |dx: u32, dy: u32| u32::from(g.at(i64::from(x * 2 + dx), i64::from(y * 2 + dy)));
        ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8
    })
}

#[cfg(test)]
#[path = "story_tests.rs"]
mod tests;
