//! Wall join-screen state machine combining controllers and phone seats
//! (`game-join-screen-on-the-wall`).
//!
//! Avoids duplicating `arcade/lobby.rs`'s HTTP seat/cookie storage: manages the wall's shared
//! seat chips, accessible spoken names, smooth 1 s ready-ring, 2 s solo auto-start countdown,
//! 20 s idle hint, Crowd overflow message, disconnect cleanup, and Blackout/level safety.
//!
//! Pure, deterministic, no internal clock, no I/O.

/// Maximum active player seats displayed on the wall.
pub const MAX_WALL_SEATS: usize = 8;

/// Smooth hold time required when every joined player holds confirm (`Cross` / `A`).
pub const READY_RING_SECS: f64 = 1.0;

/// Automatic countdown when a single controller joins alone (seconds).
pub const SOLO_AUTO_START_SECS: f64 = 2.0;

/// Idle time with zero joined players before adding the Wi-Fi / controller hint (seconds).
pub const EMPTY_HINT_SECS: f64 = 20.0;

/// Main prompt shown on black in the middle of the largest surface.
pub const PRESS_ANY_BUTTON_LINE: &str = "Press any button to join";

/// Hint added after [`EMPTY_HINT_SECS`] with nobody joined.
pub const EMPTY_JOIN_HINT: &str = "Switch a controller on, or scan the code with a phone";

/// Message returned to a ninth or later player.
pub const FULL_CROWD_LINE: &str = "Full: you play in the crowd";

/// Maximum text brightness channel on black (capped below full white `255`).
pub const MAX_WORD_LEVEL: u8 = 220;

/// Distinct shape paired with each seat colour so nobody depends on colour alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerShape {
    /// Seat 1 shape.
    Circle,
    /// Seat 2 shape.
    Triangle,
    /// Seat 3 shape.
    Square,
    /// Seat 4 shape.
    Diamond,
    /// Seat 5 shape.
    Hexagon,
    /// Seat 6 shape.
    Star,
    /// Seat 7 shape.
    Pentagon,
    /// Seat 8 shape.
    Cross,
}

impl PlayerShape {
    /// Ordered shapes assigned to seats `1..=8`.
    pub const ALL: [Self; MAX_WALL_SEATS] = [
        Self::Circle,
        Self::Triangle,
        Self::Square,
        Self::Diamond,
        Self::Hexagon,
        Self::Star,
        Self::Pentagon,
        Self::Cross,
    ];

    /// Plain lowercase name used in spoken chip labels.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Triangle => "triangle",
            Self::Square => "square",
            Self::Diamond => "diamond",
            Self::Hexagon => "hexagon",
            Self::Star => "star",
            Self::Pentagon => "pentagon",
            Self::Cross => "cross",
        }
    }

    /// Shape for a 1-based seat number.
    #[must_use]
    pub const fn for_seat(seat: u8) -> Self {
        let idx = (seat.saturating_sub(1) as usize) % MAX_WALL_SEATS;
        Self::ALL[idx]
    }
}

/// Colour name for a 1-based seat number.
#[must_use]
pub const fn seat_color_name(seat: u8) -> &'static str {
    const NAMES: [&str; MAX_WALL_SEATS] = [
        "lime", "blue", "coral", "amber", "violet", "teal", "pink", "mint",
    ];
    NAMES[(seat.saturating_sub(1) as usize) % MAX_WALL_SEATS]
}

/// Whether a seat belongs to a hardware controller or a joined phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeatInputKind {
    /// Physical game controller.
    Controller,
    /// Phone remote web seat.
    Phone,
}

impl SeatInputKind {
    /// Short spoken word for accessibility labels.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Controller => "controller",
            Self::Phone => "phone",
        }
    }
}

/// Controller button layout used to name the confirm button accurately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PadFace {
    /// `PlayStation` Cross (`X`).
    PlayStation,
    /// Xbox `A`.
    Xbox,
    /// Generic fallback.
    #[default]
    Generic,
}

impl PadFace {
    /// Exact ready prompt naming the pad's own confirm button.
    #[must_use]
    pub const fn ready_prompt(self) -> &'static str {
        match self {
            Self::PlayStation => "Hold X when everybody is in",
            Self::Xbox => "Hold A when everybody is in",
            Self::Generic => "Hold confirm when everybody is in",
        }
    }
}

/// One player displayed on the wall join screen and Game card chip list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallSeat {
    /// Unique player/device identifier.
    pub id: String,
    /// 1-based seat number (`1..=8`).
    pub seat: u8,
    /// Display name (controller name or seat colour fallback).
    pub name: String,
    /// Shape paired with colour.
    pub shape: PlayerShape,
    /// Plain colour word.
    pub color_name: &'static str,
    /// Hardware controller or phone seat.
    pub kind: SeatInputKind,
    /// True while this player is holding the confirm button.
    pub holding_confirm: bool,
}

impl WallSeat {
    /// Spoken label shown to screen readers (e.g. `"Player 2, blue triangle, phone"`).
    #[must_use]
    pub fn spoken_label(&self) -> String {
        format!(
            "Player {}, {} {}, {}",
            self.seat,
            self.color_name,
            self.shape.name(),
            self.kind.word()
        )
    }
}

/// Result of attempting to join the wall join screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinSlotResult {
    /// Joined at the assigned 1-based seat number.
    Joined {
        /// Assigned seat (`1..=8`).
        seat: u8,
    },
    /// Already seated.
    AlreadyJoined {
        /// Existing seat number.
        seat: u8,
    },
    /// Lobby is full (8 seats); ninth+ player joins the Crowd.
    FullCrowd {
        /// Exact crowd message ([`FULL_CROWD_LINE`]).
        message: &'static str,
    },
    /// Join screen is no longer accepting new players.
    NotWaiting,
}

/// Lifecycle state of [`WallJoinScreen`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JoinPhase {
    /// Waiting for players and ready confirmation.
    Waiting,
    /// Transitioned to playing with the joined seat list.
    Started,
    /// Dismissed via `Stop game` or `Esc`.
    Stopped,
}

/// Snapshot consumed by the wall renderer and Game card UI.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinView {
    /// Current lifecycle phase.
    pub phase: JoinPhase,
    /// Whether pixels should be drawn (`false` during Blackout or after stopping).
    pub visible: bool,
    /// Main headline text (`"Press any button to join"` or `"Starting in 2"`).
    pub headline: String,
    /// Optional hint line after 20 s empty.
    pub hint: Option<&'static str>,
    /// True only while the phone remote is running so the corner code shows conditionally.
    pub show_phone_code: bool,
    /// Smooth ring fill (`0.0..=1.0`, never flashing).
    pub ready_ring: f64,
    /// Active text brightness ceiling (`<= MAX_WORD_LEVEL`).
    pub word_level: u8,
}

/// Pure wall join-screen state machine.
#[derive(Debug, Clone, PartialEq)]
pub struct WallJoinScreen {
    phase: JoinPhase,
    seats: Vec<WallSeat>,
    elapsed_empty_secs: f64,
    ready_ring: f64,
    solo_countdown: Option<f64>,
    pad_face: PadFace,
}

impl Default for WallJoinScreen {
    fn default() -> Self {
        Self::new(PadFace::default())
    }
}

impl WallJoinScreen {
    /// Opens a fresh join screen waiting for players.
    #[must_use]
    pub const fn new(pad_face: PadFace) -> Self {
        Self {
            phase: JoinPhase::Waiting,
            seats: Vec::new(),
            elapsed_empty_secs: 0.0,
            ready_ring: 0.0,
            solo_countdown: None,
            pad_face,
        }
    }

    /// Current phase.
    #[must_use]
    pub const fn phase(&self) -> JoinPhase {
        self.phase
    }

    /// Joined seats ordered by seat number.
    #[must_use]
    pub fn seats(&self) -> &[WallSeat] {
        &self.seats
    }

    /// Adds a controller or phone player to the lowest free seat (`1..=8`).
    pub fn join_player(
        &mut self,
        id: &str,
        kind: SeatInputKind,
        display_name: Option<&str>,
    ) -> JoinSlotResult {
        if self.phase != JoinPhase::Waiting {
            return JoinSlotResult::NotWaiting;
        }
        if let Some(existing) = self.seats.iter().find(|s| s.id == id) {
            return JoinSlotResult::AlreadyJoined {
                seat: existing.seat,
            };
        }
        let Some(seat_num) = self.next_free_seat() else {
            return JoinSlotResult::FullCrowd {
                message: FULL_CROWD_LINE,
            };
        };
        let color_name = seat_color_name(seat_num);
        let name = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(color_name)
            .to_owned();
        self.seats.push(WallSeat {
            id: id.to_owned(),
            seat: seat_num,
            name,
            shape: PlayerShape::for_seat(seat_num),
            color_name,
            kind,
            holding_confirm: false,
        });
        self.seats.sort_by_key(|s| s.seat);
        self.elapsed_empty_secs = 0.0;
        self.update_solo_timer();
        JoinSlotResult::Joined { seat: seat_num }
    }

    /// Removes a disconnected player immediately so remaining players are never held up.
    pub fn leave_player(&mut self, id: &str) -> bool {
        let before = self.seats.len();
        self.seats.retain(|s| s.id != id);
        if self.seats.len() == before {
            return false;
        }
        self.update_solo_timer();
        true
    }

    /// Records whether `id` is currently holding the confirm button (`Cross` / `A`).
    pub fn set_holding_confirm(&mut self, id: &str, holding: bool) {
        if let Some(seat) = self.seats.iter_mut().find(|s| s.id == id) {
            seat.holding_confirm = holding;
        }
    }

    /// Starts immediately when the host presses **Play** (requires at least one player).
    pub fn host_press_play(&mut self) -> bool {
        if self.phase == JoinPhase::Waiting && !self.seats.is_empty() {
            self.phase = JoinPhase::Started;
            self.ready_ring = 1.0;
            return true;
        }
        false
    }

    /// Leaves the join screen cleanly (`Stop game` or `Esc`).
    pub fn stop(&mut self) {
        self.phase = JoinPhase::Stopped;
        self.ready_ring = 0.0;
        self.solo_countdown = None;
    }

    /// Advances smooth timers and returns the current wall/card snapshot.
    pub fn step(&mut self, dt_secs: f64, remote_running: bool, blackout: bool) -> JoinView {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(1.0)
        } else {
            0.0
        };
        if self.phase == JoinPhase::Waiting {
            if self.seats.is_empty() {
                self.elapsed_empty_secs += dt;
                self.ready_ring = 0.0;
            } else if let Some(left) = &mut self.solo_countdown {
                *left = (*left - dt).max(0.0);
                self.ready_ring = (1.0 - *left / SOLO_AUTO_START_SECS).clamp(0.0, 1.0);
                if *left <= 0.0 {
                    self.phase = JoinPhase::Started;
                }
            } else if self.seats.iter().all(|s| s.holding_confirm) {
                self.ready_ring = (self.ready_ring + dt / READY_RING_SECS).clamp(0.0, 1.0);
                if self.ready_ring >= 1.0 {
                    self.phase = JoinPhase::Started;
                }
            } else {
                self.ready_ring = (self.ready_ring - dt * 2.0).max(0.0);
            }
        }
        let headline = if let Some(left) = self
            .solo_countdown
            .filter(|_| self.phase == JoinPhase::Waiting)
        {
            format!("Starting in {}", left.ceil().max(1.0) as u32)
        } else if self.seats.is_empty() {
            PRESS_ANY_BUTTON_LINE.to_owned()
        } else {
            self.pad_face.ready_prompt().to_owned()
        };
        let hint = (self.phase == JoinPhase::Waiting
            && self.seats.is_empty()
            && self.elapsed_empty_secs >= EMPTY_HINT_SECS)
            .then_some(EMPTY_JOIN_HINT);
        JoinView {
            phase: self.phase,
            visible: self.phase == JoinPhase::Waiting && !blackout,
            headline,
            hint,
            show_phone_code: self.phase == JoinPhase::Waiting && remote_running,
            ready_ring: self.ready_ring,
            word_level: MAX_WORD_LEVEL,
        }
    }

    fn next_free_seat(&self) -> Option<u8> {
        (1..=MAX_WALL_SEATS as u8).find(|num| !self.seats.iter().any(|s| s.seat == *num))
    }

    fn update_solo_timer(&mut self) {
        if self.seats.len() == 1 && self.seats[0].kind == SeatInputKind::Controller {
            self.solo_countdown = Some(SOLO_AUTO_START_SECS);
        } else {
            self.solo_countdown = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_three_of_four_pads_and_starts_with_three() {
        let mut s = WallJoinScreen::new(PadFace::Xbox);
        assert_eq!(
            s.join_player("pad-1", SeatInputKind::Controller, Some("Red Pad")),
            JoinSlotResult::Joined { seat: 1 }
        );
        assert_eq!(
            s.join_player("pad-2", SeatInputKind::Phone, None),
            JoinSlotResult::Joined { seat: 2 }
        );
        assert_eq!(
            s.join_player("pad-3", SeatInputKind::Controller, None),
            JoinSlotResult::Joined { seat: 3 }
        );

        assert_eq!(
            s.seats()[1].spoken_label(),
            "Player 2, blue triangle, phone"
        );
        let mid = s.step(0.5, true, false);
        assert!(mid.show_phone_code);
        assert_eq!(mid.headline, "Hold A when everybody is in");
        assert!(mid.word_level < 255);

        // Only all three holding confirm for 1 s starts the game.
        s.set_holding_confirm("pad-1", true);
        s.set_holding_confirm("pad-2", true);
        s.set_holding_confirm("pad-3", true);
        let half = s.step(0.5, true, false);
        assert_eq!(half.phase, JoinPhase::Waiting);
        assert!((half.ready_ring - 0.5).abs() < 1e-6);
        let done = s.step(0.6, true, false);
        assert_eq!(done.phase, JoinPhase::Started);
        assert_eq!(s.seats().len(), 3);
    }

    #[test]
    fn one_pad_alone_auto_starts_after_two_seconds() {
        let mut s = WallJoinScreen::new(PadFace::PlayStation);
        assert_eq!(
            s.join_player("solo", SeatInputKind::Controller, None),
            JoinSlotResult::Joined { seat: 1 }
        );
        let v1 = s.step(0.2, false, false);
        assert_eq!(v1.headline, "Starting in 2");
        assert!(!v1.show_phone_code);
        let v2 = s.step(1.0, false, false);
        assert_eq!(v2.headline, "Starting in 1");
        let v3 = s.step(0.9, false, false);
        assert_eq!(v3.phase, JoinPhase::Started);
    }

    #[test]
    fn crowd_overflow_empty_hint_disconnect_blackout_and_stop_all_hold() {
        let mut s = WallJoinScreen::new(PadFace::Generic);
        for _ in 0..20 {
            let _ = s.step(1.0, true, false);
        }
        assert_eq!(s.step(0.1, true, false).hint, Some(EMPTY_JOIN_HINT));

        for i in 1..=8 {
            assert!(matches!(
                s.join_player(&format!("p{i}"), SeatInputKind::Phone, None),
                JoinSlotResult::Joined { .. }
            ));
        }
        assert_eq!(
            s.join_player("p9", SeatInputKind::Phone, None),
            JoinSlotResult::FullCrowd {
                message: FULL_CROWD_LINE
            }
        );
        assert!(s.leave_player("p2"));
        assert_eq!(s.seats().len(), 7);
        assert!(!s.step(0.1, true, true).visible);
        s.stop();
        assert_eq!(s.phase(), JoinPhase::Stopped);
    }
}
