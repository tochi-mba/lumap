//! The scan as the sheet tells it: what it is doing with the pattern that is up, how clearly
//! the camera read each stripe pair, how long is left, and, while the scan is paused for the
//! camera to be aimed, what the camera sees right now.
//!
//! Nothing here decides anything about the scan itself, with one exception: a camera that has
//! been aimed well for a moment starts the framing check again by itself, once a projector.

use super::{Phase, ScanSession};
use crate::camera::{self, CameraHub};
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

/// What the story keeps for the projector being scanned.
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
}

impl Story {
    /// Starts over for a projector, or for the same one photographed again from white. The
    /// automatic re-check stays used, or a view that looks right live and wrong in the photos
    /// would check again for ever. A retake's reason stays too: stripes started over because
    /// the camera moved still say so until the next pair is accepted.
    pub(super) fn reset(&mut self) {
        *self = Self {
            auto_checked: self.auto_checked,
            retake: self.retake,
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

    /// Stripe pairs that remained suspect after their allowed repeats, for the next stage.
    pub fn suspect_pairs(&self) -> &[SuspectPair] {
        &self.story.verify.suspect_pairs
    }

    /// Cumulative sub-4 px camera shift correction applied to later photos, in camera pixels.
    pub fn camera_shift(&self) -> (f64, f64) {
        self.story.verify.camera_shift
    }

    /// True when over a third of pairs failed the sum-rule check and verification switched off.
    pub fn verify_disabled(&self) -> bool {
        self.story.verify.disabled
    }

    /// Why the closing white and black photos differed from the first, if they did.
    pub fn closing_check(&self) -> Option<RepeatReason> {
        self.story.verify.closing_check
    }

    /// Sets the closing-check result directly for headless UI tests.
    #[doc(hidden)]
    pub fn set_closing_check_for_test(&mut self, reason: Option<RepeatReason>) {
        self.story.verify.closing_check = reason;
    }

    /// Records any frozen-stream finding from the closing check or suspect pairs onto `scan`
    /// so it persists in `scan.toml` and displays on the finished scan sheet.
    pub fn record_stream_troubles(&self, scan: &mut ScanData) {
        self.story.verify.attach_frozen_trouble(scan);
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
        Problem::Bars(b) => (
            AimKind::Guided,
            AimArrow::None,
            if b.upright {
                "Turn the phone".to_string()
            } else {
                "Wider camera picture".to_string()
            },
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
    let detail = match first {
        Problem::Blocked(area) => format!("Something is in the light, {area}. {}", first.advice()),
        _ => first.advice(),
    };
    AimGuide {
        kind,
        words,
        detail,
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

/// Projector coverage at or above this share earns a **Good** scan verdict when contrast and
/// stability are clean. Matches the practical bar where most mapped walls fill the frame.
pub const MIN_GOOD_COVERAGE: f64 = 0.70;
/// Minimum projector coverage for a **Usable** scan; below this both the results card and the
/// assistant pre-flight check tell the user to scan again.
pub const MIN_USABLE_COVERAGE: f64 = 0.15;
/// Minimum mean white-minus-black brightness difference (0..=255 levels) for a **Usable** scan;
/// shared between the results card and the assistant pre-flight check.
pub const MIN_GOOD_CONTRAST: f64 = 12.0;

/// Overall quality word shown at the top of a finished scan's results card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanQuality {
    /// Clean coverage, contrast, and stability.
    Good,
    /// Works, with a noted caution so surfaces may sit slightly off or need another try.
    Usable,
    /// Too little read, too dim, or the camera moved during capture.
    ScanAgain,
}

impl ScanQuality {
    /// Plain-English verdict label.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Good => "Good",
            Self::Usable => "Usable",
            Self::ScanAgain => "Scan again",
        }
    }

    /// Short non-colour shape cue paired with [`Self::word`].
    #[must_use]
    pub const fn mark(self) -> &'static str {
        match self {
            Self::Good => "OK",
            Self::Usable => "!",
            Self::ScanAgain => "X",
        }
    }
}

/// Top-level scan verdict and one plain-English sentence naming the main fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanVerdict {
    /// Good / Usable / Scan again.
    pub quality: ScanQuality,
    /// Single actionable sentence shown under the verdict.
    pub sentence: String,
}

/// Trouble `kind` written to `scan.toml` when the camera stream froze mid-scan.
pub const FROZEN_TROUBLE_KIND: &str = "frozen";
/// Plain-English trouble line shown when the camera stream froze mid-scan.
pub const FROZEN_TROUBLE_TEXT: &str =
    "The camera's picture froze during the scan. Scan again, and keep the phone awake and on Wi-Fi.";

/// Records a frozen-stream trouble entry into `scan.stats.troubles` (idempotent) so it persists
/// in `scan.toml` and surfaces in the finish sheet with Scan again.
pub fn record_frozen_trouble(scan: &mut ScanData) {
    if scan
        .stats
        .troubles
        .iter()
        .any(|t| t.kind == FROZEN_TROUBLE_KIND)
    {
        return;
    }
    scan.stats.troubles.push(crate::scan::data::Trouble {
        kind: FROZEN_TROUBLE_KIND.to_string(),
        area: [0, 0, scan.corr.cam_w, scan.corr.cam_h],
        clipped: 0.0,
        unread: 0,
        text: FROZEN_TROUBLE_TEXT.to_string(),
    });
}

/// Whole-scan quality warnings (exposure swings, high ambient floor, collapsed decode).
#[must_use]
pub fn scan_warnings(scan: &ScanData) -> Vec<lumap_vision::doubt::ScanWarning> {
    lumap_vision::doubt::scan_quality_warnings(
        &scan.stats.gains,
        &scan.black,
        crate::scan::store::room_model_io::effective_valid_fraction(scan),
        scan.stats.lens.is_some(),
    )
}

fn closing_verdict(reason: RepeatReason) -> ScanVerdict {
    let sentence = match reason {
        RepeatReason::CameraMoved => {
            "Scan again. The camera moved during the scan. Stand it on something firm."
        }
        RepeatReason::Daylight => {
            "Scan again. The room light changed during the scan. Close curtains or hold lamps steady."
        }
        RepeatReason::MovedObject => {
            "Scan again. Something moved in front of the wall during the scan. Keep the light clear."
        }
        RepeatReason::Late => {
            "Scan again. The camera fell behind during the scan. Close other apps and try again."
        }
    };
    ScanVerdict {
        quality: ScanQuality::ScanAgain,
        sentence: sentence.to_string(),
    }
}

/// Judges a finished scan using the shared coverage, contrast, closing-check, and suspect-pair
/// thresholds.
#[must_use]
pub fn judge_scan(
    scan: &ScanData,
    closing_check: Option<RepeatReason>,
    suspect_pairs: usize,
) -> ScanVerdict {
    let pct = scan.stats.coverage * 100.0;
    if let Some(reason) = closing_check {
        return closing_verdict(reason);
    }
    if scan
        .stats
        .troubles
        .iter()
        .any(|t| t.kind == FROZEN_TROUBLE_KIND)
    {
        return ScanVerdict {
            quality: ScanQuality::ScanAgain,
            sentence: FROZEN_TROUBLE_TEXT.to_string(),
        };
    }
    if let Some(w) = lumap_vision::doubt::collapsed_decode_warning(
        crate::scan::store::room_model_io::effective_valid_fraction(scan),
        scan.stats.lens.is_some(),
    ) {
        return ScanVerdict {
            quality: ScanQuality::ScanAgain,
            sentence: format!("Scan again. {}", w.text),
        };
    }
    if scan.stats.coverage < MIN_USABLE_COVERAGE {
        return ScanVerdict {
            quality: ScanQuality::ScanAgain,
            sentence: format!(
                "Scan again. Only {pct:.0} % of the wall was read. Darken the room or turn the projector up."
            ),
        };
    }
    if scan.stats.mean_contrast < MIN_GOOD_CONTRAST {
        return ScanVerdict {
            quality: ScanQuality::ScanAgain,
            sentence: "Scan again. The room was too bright for the stripes to stand out. Darken the room or turn the projector up."
                .to_string(),
        };
    }
    if let Some(w) = lumap_vision::doubt::exposure_swing_warning(&scan.stats.gains) {
        return ScanVerdict {
            quality: ScanQuality::Usable,
            sentence: format!("Usable. {}", w.text),
        };
    }
    if scan.stats.troubles.iter().any(|t| t.kind == "washed") {
        return ScanVerdict {
            quality: ScanQuality::Usable,
            sentence: "Usable. Daylight washed out part of the wall. Close the curtains or scan after dark."
                .to_string(),
        };
    }
    if let Some(w) = lumap_vision::doubt::ambient_floor_warning(&scan.black) {
        return ScanVerdict {
            quality: ScanQuality::Usable,
            sentence: format!("Usable. {}", w.text),
        };
    }
    if suspect_pairs > 0 {
        return ScanVerdict {
            quality: ScanQuality::Usable,
            sentence: format!(
                "Usable. {pairs} needed extra tries during the scan. Hold still and keep the light steady next time.",
                pairs = lumap_core::words::count(suspect_pairs, "stripe pair")
            ),
        };
    }
    if scan.stats.coverage < MIN_GOOD_COVERAGE {
        return ScanVerdict {
            quality: ScanQuality::Usable,
            sentence: format!(
                "Usable. Only {pct:.0} % of the lit wall was read. Aim the camera so more of the wall fills the picture."
            ),
        };
    }
    if !scan.stats.troubles.is_empty() {
        return ScanVerdict {
            quality: ScanQuality::Usable,
            sentence:
                "Usable. Part of the wall was soft or bright. Surfaces there may sit a little off."
                    .to_string(),
        };
    }
    ScanVerdict {
        quality: ScanQuality::Good,
        sentence: format!("Good. lumap read {pct:.0} % of the lit wall."),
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod verdict_tests {
    use super::*;

    fn sample(coverage: f64, contrast: f64) -> ScanData {
        let mut scan = crate::scan::leaning_scan("left");
        scan.stats.coverage = coverage;
        scan.stats.mean_contrast = contrast;
        scan.stats.troubles.clear();
        scan
    }

    #[test]
    fn judge_scan_returns_good_usable_and_scan_again_with_shared_thresholds() {
        let good = judge_scan(&sample(0.92, 40.0), None, 0);
        assert_eq!(good.quality, ScanQuality::Good);
        assert!(good.sentence.contains("92 %"));

        let partial = judge_scan(&sample(0.45, 40.0), None, 0);
        assert_eq!(partial.quality, ScanQuality::Usable);
        assert!(partial.sentence.contains("45 %"));

        let suspect = judge_scan(&sample(0.92, 40.0), None, 2);
        assert_eq!(suspect.quality, ScanQuality::Usable);
        assert!(suspect.sentence.contains("2 stripe pairs"));

        let low_cov = judge_scan(&sample(0.06, 40.0), None, 0);
        assert_eq!(low_cov.quality, ScanQuality::ScanAgain);
        assert!(low_cov.sentence.contains("6 %"));

        let dim = judge_scan(&sample(0.92, 8.0), None, 0);
        assert_eq!(dim.quality, ScanQuality::ScanAgain);
        assert!(dim.sentence.contains("too bright"));

        let moved = judge_scan(&sample(0.96, 40.0), Some(RepeatReason::CameraMoved), 0);
        assert_eq!(moved.quality, ScanQuality::ScanAgain);
        assert!(moved.sentence.contains("camera moved"));

        // Collapsed decode (< 8% valid decode, missing lens) always judges Scan again.
        let mut collapsed = sample(0.90, 40.0);
        collapsed.stats.valid_fraction = 0.036;
        collapsed.stats.lens = None;
        let cv = judge_scan(&collapsed, None, 0);
        assert_eq!(cv.quality, ScanQuality::ScanAgain);
        assert!(cv.sentence.contains("3.6 %"), "{}", cv.sentence);

        // Frozen stream recorded in stats persists across save/load and judges Scan again.
        let dir = tempfile::tempdir().unwrap();
        let mut frozen = sample(0.92, 40.0);
        frozen.folder = dir.path().join("frozen-scan");
        record_frozen_trouble(&mut frozen);
        record_frozen_trouble(&mut frozen); // idempotent
        assert_eq!(frozen.stats.troubles.len(), 1);
        let photo = frozen.camera_photo();
        frozen.save(&photo).unwrap();
        let loaded = ScanData::load("left", &frozen.folder).unwrap();
        assert_eq!(loaded.stats.troubles.len(), 1);
        assert_eq!(loaded.stats.troubles[0].kind, FROZEN_TROUBLE_KIND);
        let fv = judge_scan(&loaded, None, 0);
        assert_eq!(fv.quality, ScanQuality::ScanAgain);
        assert_eq!(fv.sentence, FROZEN_TROUBLE_TEXT);

        // Exposure swing and high ambient floor surface in scan_warnings.
        let mut bad = sample(0.92, 40.0);
        bad.stats.gains = vec![0.33, 1.35];
        bad.black = Gray::from_fn(bad.black.width, bad.black.height, |_, _| 31);
        let warns = scan_warnings(&bad);
        assert!(warns.iter().any(|w| w.kind == "exposure_swing"));
        assert!(warns.iter().any(|w| w.kind == "ambient_floor"));
        assert_eq!(judge_scan(&bad, None, 0).quality, ScanQuality::Usable);
    }

    #[test]
    fn aim_guide_reports_upright_bars_and_burnt_wall_before_cut_off() {
        let wall = |x: u32, y: u32| 60 + ((x * 7 + y * 3) % 40) as u8;
        let black = Gray::from_fn(320, 180, |x, y| {
            if (110..210).contains(&x) {
                wall(x, y)
            } else {
                2
            }
        });
        let white = Gray::from_fn(320, 180, |x, y| {
            let lit = (118..202).contains(&x) && (30..150).contains(&y);
            match ((110..210).contains(&x), lit) {
                (true, true) => wall(x, y).saturating_add(110),
                (true, false) => wall(x, y),
                (false, _) => 3,
            }
        });
        let guide = guide_from_framing(&framing::check(&white, &black));
        assert_eq!(guide.words, "Turn the phone");
        assert_eq!(
            guide.detail,
            "The camera's picture is upright. Turn the phone on its side."
        );

        let bw = Gray::from_fn(160, 90, |x, y| {
            if x < 110 && (15..75).contains(&y) {
                255
            } else {
                20
            }
        });
        let bb = Gray::from_fn(160, 90, |_, _| 20);
        let burnt_guide = guide_from_framing(&framing::check(&bw, &bb));
        assert_eq!(burnt_guide.words, "Too bright");
        assert!(burnt_guide.detail.contains("pure white"));
    }
}
