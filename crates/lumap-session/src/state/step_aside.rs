//! Step-aside runtime for readable ambient pieces (`Clock`, `Widget`, `NowPlaying`, `Notifications`).
//!
//! When a shadow or body covers more than 25 % of a readable piece's home region (averaged over
//! 2 s), the piece fades out over 0.5 s, resolves the nearest free spot on the companion's
//! [`SafeMap`], and fades back in there (never brighter than home, smaller if needed). Ten
//! seconds after its home region clears, it fades back home.
//!
//! Calm guarantees:
//! - Both fades take at least 0.5 s (`>= 0.4 s`).
//! - At most one move in 20 s.
//! - A message being read is never moved twice.
//! - If no free spot exists, the piece stays home at full light.
//! - A camera gap causes no move.
//! - Nothing moves during a running show unless the cue allows it.

use super::Editor;
use crate::vision::Seen;
use lumap_core::companion::SafeMap;
use lumap_core::project::{PeoplePolicy, SourceKind, WidgetKind};
use lumap_vision::Gray;
use std::collections::{HashMap, VecDeque};

/// Fraction of piece pixels blocked before stepping aside.
pub const BLOCK_THRESHOLD: f32 = 0.25;
/// Rolling window (seconds) over which blockage is averaged.
pub const BLOCK_WINDOW_SECS: f64 = 2.0;
/// Continuous clear duration (seconds) before returning home.
pub const RETURN_CLEAR_SECS: f64 = 10.0;
/// Minimum interval (seconds) between step-aside moves for the same piece.
pub const MOVE_COOLDOWN_SECS: f64 = 20.0;
/// Duration (seconds) of each fade-out and fade-in transition (`>= 0.4 s`).
pub const FADE_SECS: f32 = 0.5;
/// Status label shown in the piece inspector while showing beside the person.
pub const SHOWING_BESIDE_MSG: &str = "Showing beside you. Goes home when the way is clear.";
/// Reason shown when the switch is greyed because no camera sees the wall.
pub const NEEDS_CAMERA_MSG: &str = "Needs a camera that sees the wall";

/// Current transition phase of a single piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AsidePhase {
    /// Drawn at its home position.
    #[default]
    Home,
    /// Fading out at home before appearing at the alternate spot.
    FadingOutToAside,
    /// Drawn at the alternate spot (fading in or steady).
    Aside,
    /// Fading out at the alternate spot before returning home.
    FadingOutToHome,
}

/// Runtime placement and opacity state for one ambient piece.
#[derive(Debug, Clone, PartialEq)]
pub struct PieceAsideState {
    /// Current phase.
    pub phase: AsidePhase,
    /// Current normalised position `[x, y]` (home or safe alternate).
    pub position: [f32; 2],
    /// Home normalised position `[x, y]`.
    pub home: [f32; 2],
    /// Scale multiplier (`<= 1.0`).
    pub scale: f32,
    /// Transition opacity multiplier (`0.0..=1.0`, never brighter than home).
    pub opacity: f32,
    /// Elapsed seconds in the current fade transition.
    fade_elapsed: f32,
    /// Rolling `(t_secs, blocked_share)` samples inside `BLOCK_WINDOW_SECS`.
    samples: VecDeque<(f64, f32)>,
    /// Timestamp when home continuously fell below `BLOCK_THRESHOLD` while aside.
    clear_since: Option<f64>,
    /// Timestamp of the last move aside (enforces `MOVE_COOLDOWN_SECS`).
    last_move_at: Option<f64>,
    /// Total number of moves aside performed for this piece.
    pub move_count: u32,
    /// Number of returns home completed for this piece.
    pub return_count: u32,
}

impl PieceAsideState {
    /// Creates a new state resting at `home`.
    #[must_use]
    pub fn at_home(home: [f32; 2]) -> Self {
        Self {
            phase: AsidePhase::Home,
            position: home,
            home,
            scale: 1.0,
            opacity: 1.0,
            fade_elapsed: 0.0,
            samples: VecDeque::new(),
            clear_since: None,
            last_move_at: None,
            move_count: 0,
            return_count: 0,
        }
    }

    /// True while the piece is currently shown aside or transitioning away from home.
    #[must_use]
    pub const fn is_aside(&self) -> bool {
        !matches!(self.phase, AsidePhase::Home)
    }

    /// Plain-English inspector status while showing beside the person.
    #[must_use]
    pub const fn status_text(&self) -> Option<&'static str> {
        match self.phase {
            AsidePhase::FadingOutToAside | AsidePhase::Aside => Some(SHOWING_BESIDE_MSG),
            AsidePhase::Home | AsidePhase::FadingOutToHome => None,
        }
    }

    /// Immediately returns this piece to home (used when the user switches *Steps aside* off).
    pub fn go_home_now(&mut self) {
        self.phase = AsidePhase::Home;
        self.position = self.home;
        self.scale = 1.0;
        self.opacity = 1.0;
        self.fade_elapsed = 0.0;
        self.samples.clear();
        self.clear_since = None;
    }

    /// Effective opacity after applying blackout and home opacity ceiling (never brighter).
    #[must_use]
    pub fn effective_opacity(&self, home_opacity: f32, blackout: bool) -> f32 {
        if blackout {
            0.0
        } else {
            (self.opacity * home_opacity).clamp(0.0, home_opacity.max(0.0))
        }
    }

    fn average_blocked(&mut self, t_secs: f64, blocked_share: f32) -> f32 {
        self.samples
            .push_back((t_secs, blocked_share.clamp(0.0, 1.0)));
        while self
            .samples
            .front()
            .is_some_and(|&(t, _)| t_secs - t > BLOCK_WINDOW_SECS)
        {
            self.samples.pop_front();
        }
        let sum: f32 = self.samples.iter().map(|&(_, s)| s).sum();
        if self.samples.is_empty() {
            0.0
        } else {
            sum / self.samples.len() as f32
        }
    }

    /// Advances one piece by one frame step.
    ///
    /// Returns `true` when the piece's position or phase changed.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        t_secs: f64,
        dt_secs: f32,
        blocked_share: Option<f32>,
        enabled: bool,
        allow_in_show: bool,
        is_message: bool,
        safe_map: Option<&SafeMap>,
    ) -> bool {
        if !enabled {
            if self.is_aside() || self.opacity < 1.0 {
                self.go_home_now();
                return true;
            }
            self.samples.clear();
            return false;
        }
        if !allow_in_show {
            // Running show without cue permission: never move.
            return false;
        }
        let Some(blocked) = blocked_share else {
            // Camera gap: hold current state, cause no move.
            return false;
        };
        let avg = self.average_blocked(t_secs, blocked);
        let window_full = self
            .samples
            .front()
            .is_some_and(|&(first, _)| t_secs - first >= BLOCK_WINDOW_SECS - 1e-3);

        match self.phase {
            AsidePhase::Home => self.step_home(t_secs, window_full, avg, is_message, safe_map),
            AsidePhase::FadingOutToAside => self.step_fading_out_to_aside(dt_secs, safe_map),
            AsidePhase::Aside => self.step_aside(t_secs, dt_secs, blocked),
            AsidePhase::FadingOutToHome => self.step_fading_out_to_home(dt_secs),
        }
    }

    fn step_home(
        &mut self,
        t_secs: f64,
        window_full: bool,
        avg: f32,
        is_message: bool,
        safe_map: Option<&SafeMap>,
    ) -> bool {
        self.opacity = 1.0;
        self.position = self.home;
        self.scale = 1.0;
        if is_message && self.move_count >= 1 {
            return false;
        }
        let cooled_down = self
            .last_move_at
            .is_none_or(|prev| t_secs - prev >= MOVE_COOLDOWN_SECS);
        if window_full && avg > BLOCK_THRESHOLD && cooled_down {
            // Spot is re-resolved when fade-out completes so the piece snaps only while dark.
            if find_alternate_spot(safe_map, self.home).is_some() {
                self.phase = AsidePhase::FadingOutToAside;
                self.fade_elapsed = 0.0;
                self.position = self.home;
                self.clear_since = None;
                self.last_move_at = Some(t_secs);
                self.move_count = self.move_count.saturating_add(1);
                return true;
            }
        }
        false
    }

    fn step_fading_out_to_aside(&mut self, dt_secs: f32, safe_map: Option<&SafeMap>) -> bool {
        self.fade_elapsed += dt_secs.max(0.0);
        let frac = (self.fade_elapsed / FADE_SECS).clamp(0.0, 1.0);
        if frac < 1.0 {
            self.opacity = 1.0 - frac;
            return true;
        }
        if let Some(spot) = find_alternate_spot(safe_map, self.home) {
            self.position = spot.0;
            self.scale = spot.1;
            self.phase = AsidePhase::Aside;
            self.fade_elapsed = 0.0;
            self.opacity = 0.0;
        } else {
            self.go_home_now();
        }
        true
    }

    fn step_aside(&mut self, t_secs: f64, dt_secs: f32, blocked: f32) -> bool {
        if self.opacity < 1.0 {
            self.fade_elapsed += dt_secs.max(0.0);
            self.opacity = (self.fade_elapsed / FADE_SECS).clamp(0.0, 1.0);
        }
        if blocked < BLOCK_THRESHOLD {
            let since = *self.clear_since.get_or_insert(t_secs);
            if t_secs - since >= RETURN_CLEAR_SECS {
                self.phase = AsidePhase::FadingOutToHome;
                self.fade_elapsed = 0.0;
                self.clear_since = None;
                return true;
            }
        } else {
            self.clear_since = None;
        }
        false
    }

    fn step_fading_out_to_home(&mut self, dt_secs: f32) -> bool {
        self.fade_elapsed += dt_secs.max(0.0);
        let frac = (self.fade_elapsed / FADE_SECS).clamp(0.0, 1.0);
        if frac < 1.0 {
            self.opacity = 1.0 - frac;
            return true;
        }
        self.position = self.home;
        self.scale = 1.0;
        self.opacity = 1.0;
        self.phase = AsidePhase::Home;
        self.fade_elapsed = 0.0;
        self.return_count = self.return_count.saturating_add(1);
        true
    }
}

/// Normalised piece footprint passed to [`SafeMap::resolve`] and [`SafeMap::safe_spots`].
const STEP_ASIDE_FOOTPRINT: [f32; 2] = [0.24, 0.24];

/// Finds the nearest free spot on `safe_map` away from `home` (never onto faces, windows, or
/// mirrors kept out by `SafeMap`). Returns `None` when no free alternative exists.
#[must_use]
pub fn find_alternate_spot(safe_map: Option<&SafeMap>, home: [f32; 2]) -> Option<([f32; 2], f32)> {
    let map = safe_map?;
    let candidates = [
        [home[0] + 0.28, home[1]],
        [home[0] - 0.28, home[1]],
        [home[0], home[1] - 0.22],
        [home[0] + 0.35, home[1] - 0.15],
        [home[0] - 0.35, home[1] - 0.15],
    ];
    for cand in candidates {
        let clamped = [cand[0].clamp(0.1, 0.9), cand[1].clamp(0.1, 0.9)];
        let res = map.resolve(clamped, STEP_ASIDE_FOOTPRINT);
        let dist = (res.position[0] - home[0]).hypot(res.position[1] - home[1]);
        if !res.clamped && dist >= 0.14 && res.legibility > 0.2 {
            return Some((res.position, 0.85));
        }
    }
    // Fall back to SafeMap's recommended safe spots when cardinal offsets are blocked.
    for spot in map.safe_spots(STEP_ASIDE_FOOTPRINT, 4) {
        let dist = (spot.x - home[0]).hypot(spot.y - home[1]);
        if dist >= 0.14 && spot.legibility > 0.2 {
            return Some(([spot.x, spot.y], 0.80));
        }
    }
    None
}

/// Computes the fraction of pixels inside normalised rectangle `rect` (`[x0, y0, x1, y1]`) that
/// are marked as shadow or body (`> 0`) in `mask`.
#[must_use]
pub fn blocked_share_in_rect(mask: &Gray, rect: [f32; 4]) -> f32 {
    if mask.width == 0 || mask.height == 0 || mask.data.is_empty() {
        return 0.0;
    }
    let w = mask.width as usize;
    let h = mask.height as usize;
    let x0 = ((rect[0].clamp(0.0, 1.0) * w as f32).floor() as usize).min(w);
    let y0 = ((rect[1].clamp(0.0, 1.0) * h as f32).floor() as usize).min(h);
    let x1 = ((rect[2].clamp(0.0, 1.0) * w as f32).ceil() as usize).clamp(x0, w);
    let y1 = ((rect[3].clamp(0.0, 1.0) * h as f32).ceil() as usize).clamp(y0, h);
    let (mut hit, mut total) = (0usize, 0usize);
    for y in y0..y1 {
        for x in x0..x1 {
            total += 1;
            if mask.data.get(y * w + x).copied().unwrap_or(0) > 0 {
                hit += 1;
            }
        }
    }
    if total == 0 {
        0.0
    } else {
        hit as f32 / total as f32
    }
}

/// Runtime table of step-aside states keyed by ambient piece id.
#[derive(Debug, Default)]
pub struct StepAsideRuntime {
    /// Per-piece step-aside state.
    pub pieces: HashMap<String, PieceAsideState>,
    last_t: Option<f64>,
}

impl StepAsideRuntime {
    /// Immediately returns `piece_id` home (e.g. when the user toggles *Steps aside* off).
    pub fn go_home(&mut self, piece_id: &str) {
        if let Some(st) = self.pieces.get_mut(piece_id) {
            st.go_home_now();
        }
    }

    /// Plain-English inspector status text for `piece_id`, if currently aside.
    #[must_use]
    pub fn status_text(&self, piece_id: &str) -> Option<&'static str> {
        self.pieces
            .get(piece_id)
            .and_then(PieceAsideState::status_text)
    }
}

fn is_message_source(kind: &SourceKind) -> bool {
    match kind {
        SourceKind::Notifications { .. } => true,
        SourceKind::Widget(cfg) => matches!(cfg.kind, WidgetKind::MessageBoard),
        _ => false,
    }
}

impl Editor {
    /// True when the show has a scan for the projector showing `source_id` and a camera report.
    #[must_use]
    pub fn camera_sees_wall_for_source(&self, source_id: &str) -> bool {
        let Some(piece) = self
            .project
            .ambient
            .pieces
            .iter()
            .find(|p| p.source == source_id)
        else {
            return false;
        };
        let Some(surface) = self.project.surface(&piece.surface) else {
            return false;
        };
        self.scans.get(&surface.output).is_some() && !self.project.camera.main_camera().is_empty()
    }

    /// Sets the `PeoplePolicy` for the ambient piece showing `source_id` as one undo step and
    /// immediately returns the piece home when `StepAside` is turned off.
    pub fn set_piece_people_policy(&mut self, source_id: &str, policy: PeoplePolicy) {
        let piece_id = self
            .project
            .ambient
            .pieces
            .iter()
            .find(|p| p.source == source_id)
            .map(|p| p.id.clone());
        let Some(piece_id) = piece_id else {
            return;
        };
        self.edit_ambient(|p| {
            if let Some(piece) = p
                .ambient
                .pieces
                .iter_mut()
                .find(|piece| piece.id == piece_id)
            {
                piece.people_policy = Some(policy);
            }
        });
        if policy != PeoplePolicy::StepAside {
            self.step_aside.go_home(&piece_id);
        }
    }

    /// Advances step-aside states for all ambient pieces from the latest camera report.
    pub fn tick_step_aside(&mut self, t_secs: f64, seen: Option<&Seen>, cue_allows_move: bool) {
        let dt = self
            .step_aside
            .last_t
            .map_or(0.0, |prev| (t_secs - prev).max(0.0)) as f32;
        self.step_aside.last_t = Some(t_secs);
        let allow_in_show = !self.show_mode || cue_allows_move;
        let safe_map = self.companion.safe_map.clone();
        let pieces: Vec<_> = self.project.ambient.pieces.clone();
        self.step_aside
            .pieces
            .retain(|id, _| pieces.iter().any(|p| &p.id == id));

        for piece in pieces {
            let Some(src) = self.project.source(&piece.source) else {
                continue;
            };
            let policy = piece.effective_people_policy(&src.kind);
            let enabled = policy == PeoplePolicy::StepAside;
            let home = piece.zone.map_or([0.5, 0.45], |z| {
                let c = z.centre();
                [c.x as f32, c.y as f32]
            });
            let rect = piece.zone.map_or([0.35, 0.30, 0.65, 0.60], |z| {
                [
                    z.x as f32,
                    z.y as f32,
                    (z.x + z.w) as f32,
                    (z.y + z.h) as f32,
                ]
            });
            let output = self
                .project
                .surface(&piece.surface)
                .map(|s| s.output.as_str());
            let blocked = seen.and_then(|s| {
                let out = output?;
                let mask = s.shadows.get(out)?;
                Some(blocked_share_in_rect(mask, rect))
            });
            let st = self
                .step_aside
                .pieces
                .entry(piece.id.clone())
                .or_insert_with(|| PieceAsideState::at_home(home));
            st.home = home;
            let _ = st.step(
                t_secs,
                dt,
                blocked,
                enabled,
                allow_in_show,
                is_message_source(&src.kind),
                safe_map.as_ref(),
            );
        }
    }
}

#[cfg(test)]
#[path = "step_aside_tests.rs"]
mod tests;
