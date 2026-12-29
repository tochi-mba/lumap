//! Runtime state machine driving the single-door second pass inside [`super::ScanSession`].
//!
//! Runs right after the main stripes finish on a full room scan when doubtful cells exist,
//! using at most [`MAX_SECOND_PASS_PHOTOS`] (20) photos per round and at most [`MAX_ROUNDS`] (2)
//! rounds. Patterns are still images held at least [`MIN_CHANGE_HOLD_MS`] (340 ms) so changes
//! over a quarter of the picture stay under three per second. Blackout, show mode, and Stop
//! end the pass immediately without harming the first-pass scan.

use super::session_tick::gray_frame;
use crate::scan::detail::{sure_to_show_local, Detail};
use crate::state::Editor;
use lumap_sources::live_input::camera::CameraStream;
use lumap_vision::second_pass::{
    check_flicker_safe, check_pair_sum, plan_second_pass, render_shot, shots_for_plan,
    should_run_next_round, wishes_from_wb, CellWish, SecondPassPlan, SecondPassShot, MAX_ROUNDS,
    MAX_SECOND_PASS_PHOTOS, MIN_CHANGE_HOLD_MS, MOVED_ONCE_LINE, PROGRESS_LINE,
};
use lumap_vision::Gray;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Extra settle margin added on top of camera lag when holding each second-pass pattern.
const LAG_MARGIN: Duration = Duration::from_millis(120);
/// Maximum automatic repeats per second-pass capture when motion breaks the sum check.
const MAX_PAIR_REPEATS: usize = 2;

/// Outcome of advancing [`SecondPassState`] by one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// Still showing or waiting for the next pattern photo.
    Continue,
    /// Current round completed (all shots collected within the 20-photo cap).
    Done,
}

/// Lifecycle of the one-time motion notice during a second pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MovedNotice {
    #[default]
    NotShown,
    ShowingNow,
    AlreadyShown,
}

/// Captures the single shared second pass for the active projector.
pub(super) struct SecondPassState {
    enabled: bool,
    plan: Option<SecondPassPlan>,
    shots: Vec<SecondPassShot>,
    shot_idx: usize,
    shown_at: Option<Instant>,
    seen_at_show: u64,
    photos: Vec<Gray>,
    pair_first: Option<Gray>,
    round: u8,
    began_at: Option<Instant>,
    moved_notice: MovedNotice,
    pair_repeats: usize,
    fallback_boxes: Vec<(u32, u32)>,
    done_for_projector: bool,
    detail: Option<Detail>,
}

impl Default for SecondPassState {
    fn default() -> Self {
        Self {
            enabled: true,
            plan: None,
            shots: Vec::new(),
            shot_idx: 0,
            shown_at: None,
            seen_at_show: 0,
            photos: Vec::new(),
            pair_first: None,
            round: 0,
            began_at: None,
            moved_notice: MovedNotice::NotShown,
            pair_repeats: 0,
            fallback_boxes: Vec::new(),
            done_for_projector: false,
            detail: None,
        }
    }
}

impl SecondPassState {
    /// Enables or disables automatic second-pass capture for this session.
    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// True while a second-pass round is actively projecting and capturing photos.
    pub(super) fn is_active(&self) -> bool {
        self.plan.is_some()
    }

    /// Current one-based round number (`0` when no round has started).
    pub(super) const fn round(&self) -> u8 {
        self.round
    }

    /// Photos captured so far and total scheduled for this round.
    pub(super) fn photos_progress(&self) -> (usize, usize) {
        (self.shot_idx, self.shots.len())
    }

    /// Plain-English progress line shown while the second pass is active.
    pub(super) fn progress_line(&self) -> Option<&'static str> {
        self.is_active().then_some(PROGRESS_LINE)
    }

    /// Shown once when motion causes a pair repeat; suppressed on subsequent repeats.
    pub(super) fn moved_line(&self) -> Option<&'static str> {
        (self.is_active() && self.moved_notice == MovedNotice::ShowingNow)
            .then_some(MOVED_ONCE_LINE)
    }

    /// Estimated time left in the current round.
    pub(super) fn eta(&self, lag: Duration) -> Option<Duration> {
        if !self.is_active() {
            return None;
        }
        let per_shot =
            Duration::from_millis(MIN_CHANGE_HOLD_MS).max(lag.saturating_add(LAG_MARGIN));
        let left = self.shots.len().saturating_sub(self.shot_idx);
        Some(per_shot.saturating_mul(left as u32))
    }

    /// Cells deferred to the single-box close-up fallback.
    pub(super) fn fallback_boxes(&self) -> &[(u32, u32)] {
        &self.fallback_boxes
    }

    /// Clears state for the next projector or after cancel/blackout/show interruption.
    pub(super) fn reset(&mut self) {
        let enabled = self.enabled;
        *self = Self {
            enabled,
            ..Self::default()
        };
    }

    /// True when this projector has not yet run its second pass and automatic capture is on.
    pub(super) fn can_start(&self) -> bool {
        self.enabled && !self.done_for_projector && !self.is_active() && self.round < MAX_ROUNDS
    }

    /// Plans and begins a round from explicit wishes (returning `false` if nothing qualifies).
    pub(super) fn begin_from_wishes(
        &mut self,
        (proj_w, proj_h): (u32, u32),
        wishes: &[CellWish],
        detail: Option<Detail>,
        now: Instant,
    ) -> bool {
        if !self.enabled || wishes.is_empty() || self.round >= MAX_ROUNDS {
            self.done_for_projector = true;
            return false;
        }
        let next_round = self.round + 1;
        let lit_area = f64::from(proj_w.max(1)) * f64::from(proj_h.max(1));
        let plan = plan_second_pass(proj_w, proj_h, lit_area, wishes, next_round);
        let shots = shots_for_plan(&plan);
        if plan.cells.is_empty() || shots.is_empty() {
            self.done_for_projector = true;
            return false;
        }
        debug_assert!(shots.len() <= MAX_SECOND_PASS_PHOTOS);
        self.fallback_boxes.clone_from(&plan.fallback_full_boxes);
        self.plan = Some(plan);
        self.shots = shots;
        self.shot_idx = 0;
        self.shown_at = None;
        self.seen_at_show = 0;
        self.photos.clear();
        self.pair_first = None;
        self.round = next_round;
        self.began_at = Some(now);
        if self.moved_notice == MovedNotice::ShowingNow {
            self.moved_notice = MovedNotice::AlreadyShown;
        }
        self.pair_repeats = 0;
        self.detail = detail;
        true
    }

    /// Derives wishes from the first pass's white/black/glow photos and starts round 1 if any
    /// cell needs extra light.
    pub(super) fn try_begin_from_wb(
        &mut self,
        proj_size: (u32, u32),
        white: &Gray,
        black: &Gray,
        glow: Option<&Gray>,
        footprint: Option<&Gray>,
        now: Instant,
    ) -> bool {
        if !self.can_start() {
            return false;
        }
        let wishes = wishes_from_wb(proj_size.0, proj_size.1, white, black, glow);
        if wishes.is_empty() {
            self.done_for_projector = true;
            return false;
        }
        let regions = regions_for_wishes(proj_size, &wishes, (white.width, white.height));
        let detail = footprint.and_then(|fp| Detail::for_cells(white, black, fp, &regions));
        self.begin_from_wishes(proj_size, &wishes, detail, now)
    }

    /// Decides whether another automatic round may run after the current round finishes.
    #[allow(dead_code)]
    pub(super) fn may_run_next_round(&self, improved_area_px: f64, lit_area_px: f64) -> bool {
        should_run_next_round(self.round, improved_area_px, lit_area_px)
    }

    /// Advances the active second pass by one frame.
    pub(super) fn tick(
        &mut self,
        editor: &mut Editor,
        stream: &dyn CameraStream,
        id: &str,
        white: Option<&Gray>,
        black: Option<&Gray>,
        lag: Duration,
        now: Instant,
    ) -> Step {
        if self.moved_notice == MovedNotice::ShowingNow {
            self.moved_notice = MovedNotice::AlreadyShown;
        }
        let (Some(plan), Some(&shot)) = (self.plan.as_ref(), self.shots.get(self.shot_idx)) else {
            self.finish();
            return Step::Done;
        };
        if self.shown_at.is_none() {
            let img = render_shot(plan, shot);
            editor.scan_pattern = Some((id.to_string(), Arc::new(gray_frame(&img))));
            self.shown_at = Some(now);
            self.seen_at_show = stream.frames_seen();
            if let Some(d) = &mut self.detail {
                d.pattern_up(stream.latest().as_deref());
            }
            return Step::Continue;
        }
        let Some(shown_at) = self.shown_at else {
            return Step::Continue;
        };
        let hold_ms = MIN_CHANGE_HOLD_MS;
        debug_assert!(check_flicker_safe(hold_ms, 1.0));
        let hold = Duration::from_millis(hold_ms).max(lag.saturating_add(LAG_MARGIN));
        if now.duration_since(shown_at) < hold || stream.frames_seen() <= self.seen_at_show {
            return Step::Continue;
        }
        let Some(fresh) = stream.latest() else {
            return Step::Continue;
        };
        let expect_visible = sure_to_show_local(shot.inverted, 1u32 << shot.bit.min(12), None);
        if expect_visible {
            if let Some(d) = &mut self.detail {
                let waited = now.duration_since(shown_at);
                if !d.arrived(&fresh) && waited < hold.saturating_mul(2) {
                    return Step::Continue;
                }
            }
        }
        let rgba = lumap_vision::Rgba {
            width: fresh.width,
            height: fresh.height,
            data: fresh.rgba.clone(),
        };
        let gray = Gray::from_rgba(&rgba);
        if !shot.inverted {
            self.pair_first = Some(gray.clone());
            self.photos.push(gray);
            self.shot_idx += 1;
            self.shown_at = None;
            return Step::Continue;
        }
        if let (Some(first), Some(w), Some(b)) = (self.pair_first.as_ref(), white, black) {
            if !check_pair_sum(first, &gray, w, b, 0.20) && self.pair_repeats < MAX_PAIR_REPEATS {
                self.pair_repeats += 1;
                if self.moved_notice == MovedNotice::NotShown {
                    self.moved_notice = MovedNotice::ShowingNow;
                }
                self.photos.pop();
                self.pair_first = None;
                self.shot_idx = self.shot_idx.saturating_sub(1);
                self.shown_at = None;
                return Step::Continue;
            }
        }
        self.pair_first = None;
        self.photos.push(gray);
        self.shot_idx += 1;
        self.shown_at = None;
        if self.shot_idx >= self.shots.len() {
            self.finish();
            return Step::Done;
        }
        Step::Continue
    }

    fn finish(&mut self) {
        self.plan = None;
        self.shots.clear();
        self.shown_at = None;
        self.pair_first = None;
        if self.moved_notice == MovedNotice::ShowingNow {
            self.moved_notice = MovedNotice::AlreadyShown;
        }
        self.detail = None;
        self.done_for_projector = true;
    }
}

fn regions_for_wishes(
    (proj_w, proj_h): (u32, u32),
    wishes: &[CellWish],
    (cam_w, cam_h): (u32, u32),
) -> Vec<[u32; 4]> {
    let pw = proj_w.max(1);
    let ph = proj_h.max(1);
    wishes
        .iter()
        .map(|w| {
            let x0 = (w.cell_x * lumap_vision::second_pass::CELL_PX * cam_w) / pw;
            let y0 = (w.cell_y * lumap_vision::second_pass::CELL_PX * cam_h) / ph;
            let x1 = ((w.cell_x + 1) * lumap_vision::second_pass::CELL_PX * cam_w) / pw;
            let y1 = ((w.cell_y + 1) * lumap_vision::second_pass::CELL_PX * cam_h) / ph;
            [
                x0.min(cam_w),
                y0.min(cam_h),
                x1.min(cam_w).saturating_sub(x0.min(cam_w)).max(1),
                y1.min(cam_h).saturating_sub(y0.min(cam_h)).max(1),
            ]
        })
        .collect()
}
