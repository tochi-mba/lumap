//! Calm "step aside" state machine for readable wall pieces (`clock-steps-aside`).
//!
//! When someone stands in front of a clock, timer, message, or now-playing readout:
//! - Only pieces marked [`PeoplePolicy::KeepReadable`] may step aside.
//! - Over [`BLOCKED_SHARE`] (25%) covered for [`BLOCKED_HOLD_SECS`] (2 s) fades out over at least
//!   [`MIN_FADE_SECS`] and fades in at the nearest free safe spot (smaller if needed).
//! - Returns home after the home spot stays clear for [`RETURN_CLEAR_SECS`] (10 s).
//! - Enforces at most one move per [`MOVE_COOLDOWN_SECS`] (20 s), never moves a message twice
//!   while it is being read, never slides or flashes, never lands on a keep-out zone, window, or
//!   mirror, and stays at full light if no free spot exists.
//! - Camera gaps and live shows (unless the cue allows it) trigger no moves; Blackout hides in
//!   both places.
//!
//! Pure, deterministic, no internal clock, no I/O.

/// Fraction of a readable piece covered before considering a move (25%).
pub const BLOCKED_SHARE: f64 = 0.25;

/// Continuous seconds the piece must stay blocked before stepping aside (2 s).
pub const BLOCKED_HOLD_SECS: f64 = 2.0;

/// Continuous seconds home must stay clear before returning (10 s).
pub const RETURN_CLEAR_SECS: f64 = 10.0;

/// Minimum seconds between two moves (20 s).
pub const MOVE_COOLDOWN_SECS: f64 = 20.0;

/// Hard minimum fade duration on each side of a move (0.4 s).
pub const MIN_FADE_SECS: f64 = 0.4;

/// Default calm fade duration for leaving and returning (0.5 s).
pub const DEFAULT_FADE_SECS: f64 = 0.5;

/// UI switch label in the piece's Ambient settings.
pub const SWITCH_LABEL: &str = "Steps aside when somebody stands in front";

/// UI label for staying fixed in place.
pub const STAY_LABEL: &str = "Stays put";

/// UI label for welcoming shadows.
pub const SHADOWS_LABEL: &str = "Shadows are welcome";

/// UI reason shown when no camera or scan is available.
pub const NEEDS_CAMERA_LABEL: &str = "Needs a camera that sees the wall";

/// Status text shown on the card while the piece is displayed beside a person.
pub const ASIDE_STATUS_LINE: &str = "Showing beside you. Goes home when the way is clear.";

/// How a piece feels about people standing in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PeoplePolicy {
    /// Keep readable: clock, timer, message, now playing.
    #[default]
    KeepReadable,
    /// Never move: looks mapped onto a real door or object.
    StayPut,
    /// Shadows are part of the look.
    ShadowsWelcome,
}

impl PeoplePolicy {
    /// Plain-English label shown beside the option.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::KeepReadable => SWITCH_LABEL,
            Self::StayPut => STAY_LABEL,
            Self::ShadowsWelcome => SHADOWS_LABEL,
        }
    }
}

/// Candidate free spot on the wall evaluated when stepping aside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CandidateSpot {
    /// Normalised horizontal centre (`0.0..=1.0`).
    pub x: f64,
    /// Normalised vertical centre (`0.0..=1.0`).
    pub y: f64,
    /// Scale relative to home (`0.4..=1.0`; never larger than home).
    pub scale: f64,
    /// Fraction covered by people/shadows (`0.0..=1.0`).
    pub blocked_share: f64,
    /// True when overlapping a companion keep-out zone or face.
    pub is_keep_out: bool,
    /// True when overlapping a marked window or mirror.
    pub is_window_or_mirror: bool,
}

/// Chosen wall placement returned by [`pick_best_free_spot`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChosenSpot {
    /// Normalised horizontal centre (`0.0..=1.0`).
    pub x: f64,
    /// Normalised vertical centre (`0.0..=1.0`).
    pub y: f64,
    /// Scale relative to home (`<= 1.0`).
    pub scale: f64,
}

/// Picks the nearest free safe spot from `candidates`, respecting keep-out zones, windows, and
/// mirrors. Returns `None` when no safe free spot exists.
#[must_use]
pub fn pick_best_free_spot(home: [f64; 2], candidates: &[CandidateSpot]) -> Option<ChosenSpot> {
    candidates
        .iter()
        .filter(|c| {
            c.x.is_finite()
                && c.y.is_finite()
                && c.scale.is_finite()
                && c.blocked_share.is_finite()
                && !c.is_keep_out
                && !c.is_window_or_mirror
                && c.blocked_share < 0.10
                && (0.05..=0.95).contains(&c.x)
                && (0.05..=0.95).contains(&c.y)
        })
        .min_by(|a, b| {
            let da = (a.x - home[0]).hypot(a.y - home[1]);
            let db = (b.x - home[0]).hypot(b.y - home[1]);
            da.total_cmp(&db).then_with(|| b.scale.total_cmp(&a.scale))
        })
        .map(|c| ChosenSpot {
            x: c.x,
            y: c.y,
            scale: c.scale.clamp(0.4, 1.0),
        })
}

/// Current phase of the step-aside transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AsidePhase {
    /// Drawn at home at full brightness.
    AtHome,
    /// Fading out at home before appearing beside the person.
    FadingOutToAside,
    /// Drawn at the chosen aside spot.
    ShownAside,
    /// Fading out at the aside spot before reappearing at home.
    FadingBackHome,
}

/// Per-frame output returned by [`ClockAsideState::step`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsideFrame {
    /// Where to draw this frame (`home` or chosen aside spot).
    pub pos: [f64; 2],
    /// Scale relative to home (`<= 1.0`).
    pub scale: f64,
    /// Brightness gain (`0.0..=1.0`; strictly `0.0` under Blackout, never brighter than home).
    pub gain: f64,
    /// Active transition phase.
    pub phase: AsidePhase,
    /// Optional status line for the card (`Some(ASIDE_STATUS_LINE)` while stepped aside).
    pub status_line: Option<&'static str>,
}

/// Inputs for one step of [`ClockAsideState::step`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct AsideInput<'a> {
    /// Elapsed time (seconds).
    pub dt: f64,
    /// Caller monotonic time (seconds).
    pub now_secs: f64,
    /// Share of the home rectangle covered by a person/shadow (`0.0..=1.0`).
    pub home_blocked_share: f64,
    /// True when the camera delivered fresh frames (gaps cause no move).
    pub camera_has_frame: bool,
    /// True when a live show is running.
    pub live_show_running: bool,
    /// True when the running cue explicitly permits moving.
    pub cue_allows_move: bool,
    /// True when Blackout is active (hides in both places).
    pub blackout: bool,
    /// Candidate free spots on the wall (searched only when about to move).
    pub candidates: &'a [CandidateSpot],
}

/// Pure step-aside controller for one readable ambient piece.
#[derive(Debug, Clone, PartialEq)]
pub struct ClockAsideState {
    policy: PeoplePolicy,
    home: [f64; 2],
    aside: Option<ChosenSpot>,
    phase: AsidePhase,
    fade_secs: f64,
    gain: f64,
    blocked_secs: f64,
    clear_secs: f64,
    last_move_secs: Option<f64>,
    is_message: bool,
    message_moved: bool,
    total_moves: u64,
}

impl ClockAsideState {
    /// Creates a new controller resting at `home` (normalised `0.0..=1.0`).
    #[must_use]
    pub fn new(policy: PeoplePolicy, home: [f64; 2], is_message: bool) -> Self {
        Self {
            policy,
            home: [unit(home[0]), unit(home[1])],
            aside: None,
            phase: AsidePhase::AtHome,
            fade_secs: DEFAULT_FADE_SECS,
            gain: 1.0,
            blocked_secs: 0.0,
            clear_secs: 0.0,
            last_move_secs: None,
            is_message,
            message_moved: false,
            total_moves: 0,
        }
    }

    /// Sets the fade duration (clamped to at least [`MIN_FADE_SECS`]).
    #[must_use]
    pub fn with_fade_secs(mut self, fade_secs: f64) -> Self {
        self.fade_secs = if fade_secs.is_finite() {
            fade_secs.max(MIN_FADE_SECS)
        } else {
            DEFAULT_FADE_SECS
        };
        self
    }

    /// Updates the people policy; turning stepping aside off returns home at once.
    pub fn set_policy(&mut self, policy: PeoplePolicy) {
        self.policy = policy;
        if policy != PeoplePolicy::KeepReadable {
            self.return_home_immediately();
        }
    }

    /// Marks that a new message replaced the previous one, re-arming one move.
    pub fn reset_message_read(&mut self) {
        self.message_moved = false;
    }

    /// Total number of moves performed away from home.
    #[must_use]
    pub const fn total_moves(&self) -> u64 {
        self.total_moves
    }

    /// Current transition phase.
    #[must_use]
    pub const fn phase(&self) -> AsidePhase {
        self.phase
    }

    /// Advances the step-aside state machine by `input.dt` seconds.
    pub fn step(&mut self, input: &AsideInput<'_>) -> AsideFrame {
        let dt = if input.dt.is_finite() && input.dt > 0.0 {
            input.dt.min(10.0)
        } else {
            0.0
        };
        let now = if input.now_secs.is_finite() {
            input.now_secs.max(0.0)
        } else {
            0.0
        };
        let blocked = input.camera_has_frame
            && input.home_blocked_share.is_finite()
            && input.home_blocked_share > BLOCKED_SHARE;
        let can_move = self.policy == PeoplePolicy::KeepReadable
            && input.camera_has_frame
            && (!input.live_show_running || input.cue_allows_move)
            && !(self.is_message && self.message_moved)
            && self
                .last_move_secs
                .is_none_or(|prev| now - prev >= MOVE_COOLDOWN_SECS);

        match self.phase {
            AsidePhase::AtHome => {
                self.gain = 1.0;
                self.clear_secs = 0.0;
                if blocked && can_move {
                    self.blocked_secs += dt;
                    if self.blocked_secs >= BLOCKED_HOLD_SECS {
                        if let Some(spot) = pick_best_free_spot(self.home, input.candidates) {
                            self.aside = Some(spot);
                            self.phase = AsidePhase::FadingOutToAside;
                            self.blocked_secs = 0.0;
                            self.last_move_secs = Some(now);
                            self.total_moves = self.total_moves.saturating_add(1);
                            if self.is_message {
                                self.message_moved = true;
                            }
                        }
                    }
                } else {
                    self.blocked_secs = 0.0;
                }
            }
            AsidePhase::FadingOutToAside => {
                self.gain = (self.gain - dt / self.fade_secs).max(0.0);
                if self.gain <= 0.0 {
                    self.phase = AsidePhase::ShownAside;
                }
            }
            AsidePhase::ShownAside => {
                self.gain = (self.gain + dt / self.fade_secs).min(1.0);
                if input.camera_has_frame && !blocked {
                    self.clear_secs += dt;
                    if self.clear_secs >= RETURN_CLEAR_SECS {
                        self.phase = AsidePhase::FadingBackHome;
                        self.clear_secs = 0.0;
                    }
                } else {
                    self.clear_secs = 0.0;
                }
            }
            AsidePhase::FadingBackHome => {
                self.gain = (self.gain - dt / self.fade_secs).max(0.0);
                if self.gain <= 0.0 {
                    self.aside = None;
                    self.phase = AsidePhase::AtHome;
                    self.gain = 1.0;
                }
            }
        }

        let (pos, scale, status_line) = match (self.phase, self.aside) {
            (AsidePhase::ShownAside, Some(s)) => ([s.x, s.y], s.scale, Some(ASIDE_STATUS_LINE)),
            (AsidePhase::FadingBackHome, Some(s)) => ([s.x, s.y], s.scale, Some(ASIDE_STATUS_LINE)),
            _ => (self.home, 1.0, None),
        };
        let gain = if input.blackout {
            0.0
        } else {
            self.gain.clamp(0.0, 1.0)
        };
        AsideFrame {
            pos,
            scale,
            gain,
            phase: self.phase,
            status_line,
        }
    }

    fn return_home_immediately(&mut self) {
        self.aside = None;
        self.phase = AsidePhase::AtHome;
        self.gain = 1.0;
        self.blocked_secs = 0.0;
        self.clear_secs = 0.0;
    }
}

#[inline]
fn unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    fn free_spot() -> CandidateSpot {
        CandidateSpot {
            x: 0.72,
            y: 0.30,
            scale: 0.85,
            blocked_share: 0.0,
            is_keep_out: false,
            is_window_or_mirror: false,
        }
    }

    fn input(
        dt: f64,
        now_secs: f64,
        home_blocked_share: f64,
        camera_has_frame: bool,
        candidates: &[CandidateSpot],
    ) -> AsideInput<'_> {
        AsideInput {
            dt,
            now_secs,
            home_blocked_share,
            camera_has_frame,
            live_show_running: false,
            cue_allows_move: false,
            blackout: false,
            candidates,
        }
    }

    #[test]
    fn thirty_percent_blocked_for_three_seconds_moves_once_then_returns_after_ten_clear() {
        let spots = [free_spot()];
        let mut st = ClockAsideState::new(PeoplePolicy::KeepReadable, [0.3, 0.3], false);
        // Passer-by for 1 s does not move.
        let _ = st.step(&input(1.0, 1.0, 0.30, true, &spots));
        assert_eq!(st.phase(), AsidePhase::AtHome);
        assert_eq!(st.total_moves(), 0);

        // Held blocked 3 s -> moves aside via fade out and fade in.
        let _ = st.step(&input(1.0, 2.0, 0.30, true, &spots));
        assert_eq!(st.phase(), AsidePhase::FadingOutToAside);
        let _ = st.step(&input(0.6, 2.6, 0.30, true, &spots));
        assert_eq!(st.phase(), AsidePhase::ShownAside);
        let shown = st.step(&input(0.6, 3.2, 0.30, true, &spots));
        assert_eq!(shown.pos, [0.72, 0.30]);
        assert_eq!(shown.scale, 0.85);
        assert_eq!(shown.status_line, Some(ASIDE_STATUS_LINE));
        assert_eq!(st.total_moves(), 1);

        // Clear for 10 s returns home.
        let _ = st.step(&input(10.0, 13.2, 0.0, true, &spots));
        assert_eq!(st.phase(), AsidePhase::FadingBackHome);
        let home = st.step(&input(0.6, 13.8, 0.0, true, &spots));
        assert_eq!(home.phase, AsidePhase::AtHome);
        assert_eq!(home.pos, [0.3, 0.3]);
        assert_eq!(home.status_line, None);
    }

    #[test]
    fn no_free_spot_keeps_piece_home_at_full_light_and_avoids_keep_out_and_windows() {
        let bad = [
            CandidateSpot {
                is_keep_out: true,
                ..free_spot()
            },
            CandidateSpot {
                is_window_or_mirror: true,
                ..free_spot()
            },
            CandidateSpot {
                blocked_share: 0.4,
                ..free_spot()
            },
        ];
        let mut st = ClockAsideState::new(PeoplePolicy::KeepReadable, [0.3, 0.3], false);
        let f = st.step(&input(3.0, 3.0, 0.5, true, &bad));
        assert_eq!(f.phase, AsidePhase::AtHome);
        assert_eq!(f.gain, 1.0);
        assert_eq!(st.total_moves(), 0);
    }

    #[test]
    fn cooldown_camera_gap_live_show_blackout_and_message_once_all_hold() {
        let spots = [free_spot()];
        // Camera gap causes no move.
        let mut gap = ClockAsideState::new(PeoplePolicy::KeepReadable, [0.3, 0.3], false);
        let _ = gap.step(&input(5.0, 5.0, 0.9, false, &spots));
        assert_eq!(gap.total_moves(), 0);

        // Live show without cue permission causes no move.
        let mut live = ClockAsideState::new(PeoplePolicy::KeepReadable, [0.3, 0.3], false);
        let live_in = AsideInput {
            live_show_running: true,
            ..input(5.0, 5.0, 0.9, true, &spots)
        };
        let _ = live.step(&live_in);
        assert_eq!(live.total_moves(), 0);

        // Message never moves twice even after cooldown expires.
        let mut msg = ClockAsideState::new(PeoplePolicy::KeepReadable, [0.3, 0.3], true);
        let _ = msg.step(&input(3.0, 3.0, 0.5, true, &spots));
        let _ = msg.step(&input(0.6, 3.6, 0.5, true, &spots));
        let _ = msg.step(&input(10.0, 13.6, 0.0, true, &spots));
        let _ = msg.step(&input(0.6, 14.2, 0.0, true, &spots));
        assert_eq!(msg.total_moves(), 1);
        let _ = msg.step(&input(5.0, 40.0, 0.5, true, &spots));
        assert_eq!(msg.total_moves(), 1);

        // Blackout hides in both places.
        let black = msg.step(&AsideInput {
            blackout: true,
            ..input(0.1, 41.0, 0.0, true, &spots)
        });
        assert_eq!(black.gain, 0.0);

        // Turning off returns home immediately.
        msg.set_policy(PeoplePolicy::StayPut);
        assert_eq!(msg.phase(), AsidePhase::AtHome);
    }
}
