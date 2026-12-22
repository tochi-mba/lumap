//! Per-seat phone game controller state replacing the single shared `phone_steer` bottleneck.
//!
//! Each joining phone receives an independent seat (`1..=8`, or Crowd overflow beyond 8),
//! player colour, pad kind (`paddle`, `stick`, `tap`), monotonic `seq` packet protection,
//! `0.2 s` center decay on late network, `3.0 s` heartbeat timeout pause, a seat given back after
//! `20 s` of silence (a phone waiting in the Crowd is let go after as long), host authority
//! checks, every seat but the owner's and the whole Crowd emptied at **Party's over**,
//! and a `20 s` `nics.rs` Wi-Fi diagnostic hint when nobody has joined yet.

use super::Editor;
use lumap_core::arcade::lobby::{ArcadeLobby, PHONE_HEARTBEAT_TIMEOUT_SECS, PHONE_LATE_DECAY_SECS};
use lumap_core::arcade::lobby_seat::{JoinOutcome, PadKind, PhoneSeatInfo, SeqGuard};
use lumap_core::arcade::{ArcadeInput, Difficulty, GameKind, Held, PadAim, MAX_PLAYERS};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Decoded game input packet from one phone's `HttpOnly` seat cookie.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PhoneGamePacket {
    /// Horizontal velocity steer (`-1.0..=1.0`).
    pub steer: Option<f32>,
    /// Vertical velocity steer (`-1.0..=1.0`, positive up).
    pub steer_y: Option<f32>,
    /// Normalised horizontal touch position (`0.0..=1.0`).
    pub pointer_x: Option<f32>,
    /// Normalised vertical touch position (`0.0..=1.0`).
    pub pointer_y: Option<f32>,
    /// Launch / action / tap button press.
    pub launch: bool,
    /// Restart round request (permitted only for host / `Full` controller).
    pub restart: bool,
    /// Monotonic packet sequence counter so stale packets never overwrite newer ones.
    pub seq: Option<u64>,
    /// True when this packet is a periodic 2 Hz keepalive heartbeat.
    pub heartbeat: bool,
}

#[derive(Debug, Clone)]
struct SeatInputState {
    seat_id: String,
    steer_x: f32,
    steer_y: f32,
    pointer_x: Option<f32>,
    pointer_y: Option<f32>,
    last_pointer: [f32; 2],
    launch: bool,
    until: Option<Instant>,
    last_heartbeat: Instant,
    seq_guard: SeqGuard,
}

impl SeatInputState {
    fn new(seat_id: String, now: Instant) -> Self {
        Self {
            seat_id,
            steer_x: 0.0,
            steer_y: 0.0,
            pointer_x: None,
            pointer_y: None,
            last_pointer: [0.5, 0.5],
            launch: false,
            until: None,
            last_heartbeat: now,
            seq_guard: SeqGuard::new(),
        }
    }

    fn decay_if_late(&mut self, now: Instant) {
        if self.until.is_none_or(|until| now > until) {
            self.steer_x = 0.0;
            self.steer_y = 0.0;
            self.pointer_x = None;
            self.pointer_y = None;
            self.until = None;
        }
    }

    fn take_pad_aim(&mut self, now: Instant) -> Option<PadAim> {
        self.decay_if_late(now);
        let launch = std::mem::take(&mut self.launch);
        if self.until.is_none() && !launch {
            return None;
        }
        let mut ax = self.steer_x;
        let mut ay = self.steer_y;
        if ax.abs() < 0.01 && ay.abs() < 0.01 {
            if let Some(px) = self.pointer_x {
                ax = ((px - 0.5) * 2.0).clamp(-1.0, 1.0);
            }
            if let Some(py) = self.pointer_y {
                ay = ((0.5 - py) * 2.0).clamp(-1.0, 1.0);
            }
        }
        Some(PadAim {
            axis_x: ax.clamp(-1.0, 1.0),
            axis_y: ay.clamp(-1.0, 1.0),
            launch,
        })
    }
}

#[derive(Debug, Default)]
struct PhoneSeatsHub {
    lobby: ArcadeLobby,
    inputs: HashMap<u8, SeatInputState>,
    paused_by_phone_timeout: bool,
    /// The phones waiting in the Crowd, each with when it was last heard. The lobby keeps the
    /// Crowd's order; this is what lets a phone that went quiet there be let go.
    crowd_heard: HashMap<String, Instant>,
    /// The count of **Party's over** these seats were last checked against.
    party_seen: Option<u64>,
    /// The number each phone that pressed Leave game gave its leaving.
    left_at: HashMap<String, u64>,
}

/// The most phones whose leaving is remembered; past it all are forgotten.
const MAX_LEFT: usize = 256;

impl PhoneSeatsHub {
    /// Notes that `seat_id` was just heard in the Crowd, or that it has a seat now.
    fn heard(&mut self, seat_id: &str, in_crowd: bool, now: Instant) {
        if in_crowd {
            self.crowd_heard.insert(seat_id.to_string(), now);
        } else {
            self.crowd_heard.remove(seat_id);
        }
    }

    /// Lets go of every Crowd phone not heard from for `after`. Returns how many went.
    fn let_quiet_crowd_go(&mut self, now: Instant, after: Duration) -> usize {
        let quiet: Vec<String> = self
            .crowd_heard
            .iter()
            .filter(|(_, heard)| now.saturating_duration_since(**heard) >= after)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &quiet {
            self.crowd_heard.remove(id);
            self.lobby.leave(id);
        }
        quiet.len()
    }

    /// At a **Party's over** since the last look (`parties` is the count now), empties every
    /// seat but those of the owner's own link, and the whole Crowd. The phones that came by
    /// the QR codes are let in no more, so their seats would only hold the game for nobody.
    /// Returns whether there was a **Party's over** since the last look, and whether anyone
    /// was let go.
    fn after_party(&mut self, parties: u64) -> (bool, bool) {
        let seen = self.party_seen.replace(parties);
        if seen.is_none_or(|s| s == parties) {
            return (false, false);
        }
        let guests: Vec<(u8, String)> = self
            .lobby
            .entries()
            .iter()
            .filter(|e| !e.is_full_controller)
            .map(|e| (e.seat, e.seat_id.clone()))
            .collect();
        for (seat, id) in &guests {
            self.lobby.leave(id);
            self.inputs.remove(seat);
        }
        let crowd: Vec<String> = self.crowd_heard.drain().map(|(id, _)| id).collect();
        for id in &crowd {
            self.lobby.leave(id);
        }
        (true, !guests.is_empty() || !crowd.is_empty())
    }
}

fn seats_store() -> &'static Mutex<HashMap<u64, PhoneSeatsHub>> {
    static STORE: OnceLock<Mutex<HashMap<u64, PhoneSeatsHub>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_seats<R>(session_id: u64, f: impl FnOnce(&PhoneSeatsHub) -> R) -> R {
    match seats_store().lock() {
        Ok(guard) => match guard.get(&session_id) {
            Some(hub) => f(hub),
            None => f(&PhoneSeatsHub::default()),
        },
        Err(_) => f(&PhoneSeatsHub::default()),
    }
}

fn with_seats_mut<R>(session_id: u64, f: impl FnOnce(&mut PhoneSeatsHub) -> R) -> R {
    match seats_store().lock() {
        Ok(mut guard) => f(guard.entry(session_id).or_default()),
        Err(_) => f(&mut PhoneSeatsHub::default()),
    }
}

fn decay_duration() -> Duration {
    Duration::from_secs_f32(PHONE_LATE_DECAY_SECS)
}

/// Seconds a joined phone may stay silent before it gives its seat back. Long enough for a
/// screen that locked or a Wi-Fi blip to come back (a phone sends a heartbeat twice a second),
/// short enough that the others are not kept waiting for a phone that has gone: the 2026-12-20
/// review of the phone remote asked for "about 20 s".
pub const PHONE_SEAT_RELEASE_SECS: f32 = 20.0;

fn heartbeat_timeout() -> Duration {
    Duration::from_secs_f32(PHONE_HEARTBEAT_TIMEOUT_SECS)
}

impl Editor {
    /// Makes a pause that is in place for a quiet phone the owner's own: it then ends only when
    /// the owner resumes, not when the phone comes back. Returns whether there was one.
    pub(super) fn owner_takes_phone_pause(&mut self) -> bool {
        with_seats_mut(self.session_id, |hub| {
            std::mem::take(&mut hub.paused_by_phone_timeout)
        })
    }

    /// Resets per-seat phone inputs and lobby tracking when a room game starts or stops.
    pub fn reset_phone_seats(&mut self, kind: GameKind, now_s: f64) {
        with_seats_mut(self.session_id, |hub| {
            hub.lobby.reset_for_game(kind, now_s);
            hub.inputs.clear();
            hub.crowd_heard.clear();
            hub.paused_by_phone_timeout = false;
        });
        self.remote_dirty = true;
    }

    /// **Party's over** empties the game at once: every seat but the owner's and the whole
    /// Crowd, so the game neither waits for nor counts the phones whose links it just made
    /// dead. Looks at the [`Self::phone_store`]'s count, so a **Party's over** from the
    /// owner's phone is seen too: [`Self::poll_remote`] asks after the commands of each frame,
    /// so a seat asked for just before the party is emptied with the rest. The crowd's open
    /// vote ends too, uncounted, and the crowd forgets its phones: its votes are of
    /// phones sent home. Returns whether anyone was let go.
    pub fn empty_seats_after_partys_over(&mut self) -> bool {
        let parties = self.phone_store().parties();
        let (ended, emptied) = with_seats_mut(self.session_id, |hub| hub.after_party(parties));
        if ended {
            self.end_crowd_round_at_partys_over();
        }
        if emptied {
            self.remote_dirty = true;
        }
        emptied
    }

    /// Runs a guest's `command` the web route stamped with the **Party's over** count `party`
    /// ([`lumap_control::web::RemoteCommand::OfParty`]), unless that party has ended since:
    /// then the command would act for a phone that has been sent home (seat or move it, draw
    /// its stroke, count its vote), so it is refused in words before anything looks at what
    /// it asks. This is the one place that decides. Only a guest's or player's link is stamped:
    /// the owner's links keep their place at **Party's over**, so theirs are never stale.
    pub(super) fn run_of_party(
        &mut self,
        party: u64,
        command: lumap_control::web::RemoteCommand,
        now: f64,
    ) -> Result<bool, String> {
        let parties = self.phone_store().parties();
        if party < parties {
            log::info!(
                "phone remote: dropped a guest's request from before Party's over ({party} < {parties})"
            );
            return Err("The party is over, so this was not done.".into());
        }
        self.run_remote_command(command, now)
    }

    /// Joins a phone identified by its in-memory `HttpOnly` `seat_id` into the active game.
    pub fn join_phone_seat(
        &mut self,
        seat_id: &str,
        is_full_controller: bool,
        now: Instant,
        now_s: f64,
    ) -> JoinOutcome {
        let kind = self.builtin_game_kind().unwrap_or_default();
        let parties = self.phone_store().parties();
        let outcome = with_seats_mut(self.session_id, |hub| {
            hub.left_at.remove(seat_id);
            // The first seat taken is the party the next Party's over ends.
            hub.party_seen.get_or_insert(parties);
            if hub.lobby.game_kind() != kind && hub.lobby.player_count() == 0 {
                hub.lobby.reset_for_game(kind, now_s);
            }
            let out = hub.lobby.join(seat_id, is_full_controller, now_s);
            // Only a phone the lobby put in line is remembered: one turned away at a full
            // line (`MAX_CROWD`) is not, so a flood grows neither.
            let in_line = hub.lobby.is_crowd(seat_id);
            hub.heard(seat_id, in_line, now);
            if !out.overflowed_to_crowd && out.seat > 0 {
                let entry = hub
                    .inputs
                    .entry(out.seat)
                    .or_insert_with(|| SeatInputState::new(seat_id.to_string(), now));
                entry.seat_id = seat_id.to_string();
                entry.last_heartbeat = now;
            }
            out
        });
        self.remote_dirty = true;
        outcome
    }

    /// Removes a phone seat cleanly (e.g. when the player taps Leave game). `seq` is the number
    /// the phone gave its leaving: input numbered before it takes no seat again.
    pub fn leave_phone_seat(&mut self, seat_id: &str, seq: Option<u64>) -> bool {
        let left = with_seats_mut(self.session_id, |hub| {
            if let Some(seq) = seq {
                if hub.left_at.len() >= MAX_LEFT {
                    hub.left_at.clear();
                }
                hub.left_at.insert(seat_id.to_string(), seq);
            }
            let seat = hub.lobby.seat_of(seat_id).map(|e| e.seat);
            let removed = hub.lobby.leave(seat_id);
            hub.crowd_heard.remove(seat_id);
            if let Some(s) = seat {
                hub.inputs.remove(&s);
            }
            removed
        });
        if left {
            self.remote_dirty = true;
        }
        left
    }

    /// True when `seq` numbers input from before `seat_id` left the game.
    fn sent_before_leaving(&self, seat_id: &str, seq: Option<u64>) -> bool {
        with_seats(self.session_id, |hub| {
            let left = hub.left_at.get(seat_id);
            left.zip(seq).is_some_and(|(left, seq)| seq <= *left)
        })
    }

    /// True when `seat_id` (or a `Full` controller) holds host authority for round controls.
    #[must_use]
    pub fn is_phone_host(&self, seat_id: &str, is_full_controller: bool) -> bool {
        with_seats(self.session_id, |hub| {
            hub.lobby.can_control_round(seat_id, is_full_controller)
        })
    }

    /// Active pad kind (`paddle`, `stick`, `tap`) for the running built-in game.
    #[must_use]
    pub fn active_pad_kind(&self) -> PadKind {
        PadKind::for_game(self.builtin_game_kind().unwrap_or_default())
    }

    /// Applies a sequenced per-seat phone gamepad packet. Enforces host-only restart and
    /// monotonic `seq` ordering, and applies `0.2 s` center decay on late network.
    pub fn apply_phone_seat_input(
        &mut self,
        seat_id: &str,
        is_full_controller: bool,
        pkt: PhoneGamePacket,
        now: Instant,
        now_s: f64,
    ) -> Result<bool, String> {
        if !self.project.game.enabled && !self.builtin_game_active() {
            return Ok(false);
        }
        if pkt.restart && is_full_controller && self.restart_without_a_seat(seat_id) {
            return Ok(true);
        }
        if self.sent_before_leaving(seat_id, pkt.seq) {
            return Ok(false);
        }
        let joined = self.join_phone_seat(seat_id, is_full_controller, now, now_s);
        let is_host = joined.is_host || is_full_controller;

        if pkt.restart && !is_host {
            return Err("Only the host can restart the game.".into());
        }
        if joined.overflowed_to_crowd {
            return Ok(false);
        }
        let seat = joined.seat;

        let accepted = with_seats_mut(self.session_id, |hub| {
            hub.lobby.heartbeat(seat_id, now_s);
            hub.inputs
                .entry(seat)
                .or_insert_with(|| SeatInputState::new(seat_id.to_string(), now))
                .last_heartbeat = now;
            if hub.paused_by_phone_timeout
                && hub
                    .inputs
                    .values()
                    .all(|i| now.saturating_duration_since(i.last_heartbeat) < heartbeat_timeout())
            {
                hub.paused_by_phone_timeout = false;
                self.game.paused = false;
            }
            let Some(input) = hub.inputs.get_mut(&seat) else {
                return false;
            };
            if !pkt.heartbeat && !input.seq_guard.accept(pkt.seq) {
                return false;
            }
            let hold_until = now + decay_duration();
            if let Some(s) = pkt.steer.filter(|v| v.is_finite()) {
                input.steer_x = s.clamp(-1.0, 1.0);
                input.until = Some(hold_until);
            }
            if let Some(sy) = pkt.steer_y.filter(|v| v.is_finite()) {
                input.steer_y = sy.clamp(-1.0, 1.0);
                input.until = Some(hold_until);
            }
            if let Some(px) = pkt.pointer_x.filter(|v| v.is_finite()) {
                let c = px.clamp(0.0, 1.0);
                input.pointer_x = Some(c);
                input.last_pointer[0] = c;
                input.until = Some(hold_until);
            }
            if let Some(py) = pkt.pointer_y.filter(|v| v.is_finite()) {
                let c = py.clamp(0.0, 1.0);
                input.pointer_y = Some(c);
                input.last_pointer[1] = c;
                input.until = Some(hold_until);
            }
            if pkt.launch {
                input.launch = true;
            }
            true
        });

        if !accepted {
            return Ok(false);
        }
        self.queue_phone_seat_osc(seat, &pkt);
        if pkt.restart {
            self.restart_from_phone();
        }
        Ok(true)
    }

    fn restart_from_phone(&mut self) {
        if self.builtin_game_active() {
            self.restart_builtin_game();
        } else {
            self.game.phone_restart = true;
        }
    }

    /// The owner's phone restarts the game while it does not play: it takes no seat for that,
    /// which a player could want. False when the phone has a seat (the packet is a player's).
    fn restart_without_a_seat(&mut self, seat_id: &str) -> bool {
        if with_seats(self.session_id, |hub| hub.lobby.seat_of(seat_id).is_some()) {
            return false;
        }
        let only = PhoneGamePacket {
            restart: true,
            ..PhoneGamePacket::default()
        };
        self.queue_phone_seat_osc(1, &only);
        self.restart_from_phone();
        true
    }

    fn queue_phone_seat_osc(&mut self, seat: u8, pkt: &PhoneGamePacket) {
        if let Some(s) = pkt.steer.filter(|v| v.is_finite()) {
            let clamped = s.clamp(-1.0, 1.0);
            self.game
                .pending_game_osc
                .push((format!("/lumap/gamepad/p{seat}/steer"), vec![clamped]));
            if seat == 1 {
                self.game
                    .pending_game_osc
                    .push(("/lumap/gamepad/steer".into(), vec![clamped]));
            }
        }
        if let Some(px) = pkt.pointer_x.filter(|v| v.is_finite()) {
            let clamped = px.clamp(0.0, 1.0);
            self.game
                .pending_game_osc
                .push((format!("/lumap/gamepad/p{seat}/pointer"), vec![clamped]));
            if seat == 1 {
                self.game
                    .pending_game_osc
                    .push(("/lumap/gamepad/pointer".into(), vec![clamped]));
            }
        }
        if pkt.launch {
            self.game
                .pending_game_osc
                .push((format!("/lumap/gamepad/p{seat}/launch"), vec![1.0]));
            if seat == 1 {
                self.game
                    .pending_game_osc
                    .push(("/lumap/gamepad/launch".into(), vec![1.0]));
            }
        }
        if pkt.restart {
            self.game
                .pending_game_osc
                .push(("/lumap/gamepad/restart".into(), vec![1.0]));
        }
    }

    /// Host-guarded difficulty mutation, by the rule the web routes use
    /// ([`lumap_control::web::roles::may_change_round`]).
    pub fn apply_phone_difficulty(
        &mut self,
        seat_id: &str,
        is_full_controller: bool,
        difficulty: Difficulty,
    ) -> Result<bool, String> {
        let (anyone_seated, is_host) = with_seats(self.session_id, |hub| {
            (
                hub.lobby.player_count() > 0,
                hub.lobby.can_control_round(seat_id, false),
            )
        });
        let running = self
            .build_remote_game_state()
            .is_some_and(|g| g.active && !g.game_over);
        let who = lumap_control::web::roles::RoundCaller::of(is_full_controller, is_host);
        if !lumap_control::web::roles::may_change_round(who, anyone_seated, running) {
            return Err("Only the host can change game difficulty, between rounds.".into());
        }
        self.project.game.difficulty = difficulty;
        self.remote_dirty = true;
        Ok(true)
    }

    /// Merges every active phone seat (`1..=MAX_PLAYERS`) into `input` for the current frame.
    pub fn merge_phone_seats_input(&mut self, now: Instant, input: &mut ArcadeInput) {
        let mut any_phone = false;
        with_seats_mut(self.session_id, |hub| {
            if let Some(p1) = hub.inputs.get_mut(&1) {
                p1.decay_if_late(now);
                let launch = std::mem::take(&mut p1.launch);
                if p1.until.is_some() || launch {
                    any_phone = true;
                    if input.axis_x.abs() < f32::EPSILON {
                        input.axis_x = p1.steer_x;
                    }
                    if input.axis_y.abs() < f32::EPSILON {
                        input.axis_y = p1.steer_y;
                    }
                    if input.pointer_x.is_none() {
                        input.pointer_x = p1.pointer_x;
                    }
                    if input.pointer_y.is_none() {
                        input.pointer_y = p1.pointer_y;
                    }
                    input.launch |= launch;
                }
            }
            for seat in 2..=MAX_PLAYERS as u8 {
                if let Some(st) = hub.inputs.get_mut(&seat) {
                    if let Some(aim) = st.take_pad_aim(now) {
                        any_phone = true;
                        let idx = usize::from(seat - 2);
                        if idx == 0 {
                            input.player2 = Some(aim);
                        } else if let Some(slot) = input.more.get_mut(idx - 1) {
                            *slot = Some(aim);
                        }
                    }
                }
            }
        });
        if any_phone {
            input.held = Held::Phone;
        }
    }

    /// Checks phone heartbeats (`3.0 s` timeout). Pauses the game when any joined phone goes
    /// silent and resumes once all joined phones are back. A phone silent for
    /// [`PHONE_SEAT_RELEASE_SECS`] gives its seat back, so another phone can take it and the
    /// game is not held for one that has gone. Runs while the game is paused too, or a game
    /// paused for a phone would never let go of it. Returns timed-out 1-based seats.
    ///
    /// A pause this check did not make (the owner pressed Pause, or the game waits for a
    /// gamepad player) is never ended here, and while it lasts no phone is timed out at all:
    /// people put their phones down on a break and the screens lock. Every phone's clock
    /// starts again from the moment the game goes on. Between rounds (the game is over) it is
    /// the same: the phones stop sending then, and their players keep their seats for the next.
    ///
    /// A phone waiting in the Crowd that is quiet as long is let go too, so the Crowd's count
    /// is of phones still there.
    pub fn check_phone_heartbeats(&mut self, now: Instant) -> Vec<u8> {
        let timeout = heartbeat_timeout();
        let release_after = Duration::from_secs_f32(PHONE_SEAT_RELEASE_SECS);
        let paused_by_someone_else = self.game.paused;
        let between_rounds = self.builtin_game_hud().is_some_and(|h| h.game_over);
        let (away, released, resumed) = with_seats_mut(self.session_id, |hub| {
            if (paused_by_someone_else || between_rounds) && !hub.paused_by_phone_timeout {
                for st in hub.inputs.values_mut() {
                    st.last_heartbeat = st.last_heartbeat.max(now);
                }
                for heard in hub.crowd_heard.values_mut() {
                    *heard = (*heard).max(now);
                }
                return (Vec::new(), Vec::new(), false);
            }
            if hub.let_quiet_crowd_go(now, release_after) > 0 {
                self.remote_dirty = true;
            }
            let mut released: Vec<u8> = hub
                .inputs
                .iter()
                .filter(|(_, st)| now.saturating_duration_since(st.last_heartbeat) >= release_after)
                .map(|(&seat, _)| seat)
                .collect();
            released.sort_unstable();
            for seat in &released {
                if let Some(st) = hub.inputs.remove(seat) {
                    hub.lobby.leave(&st.seat_id);
                }
            }
            let mut away: Vec<u8> = hub
                .inputs
                .iter()
                .filter(|(_, st)| now.saturating_duration_since(st.last_heartbeat) >= timeout)
                .map(|(&seat, _)| seat)
                .collect();
            away.sort_unstable();
            if !away.is_empty() {
                hub.paused_by_phone_timeout = true;
                (away, released, false)
            } else if hub.paused_by_phone_timeout {
                hub.paused_by_phone_timeout = false;
                (Vec::new(), released, true)
            } else {
                (Vec::new(), released, false)
            }
        });
        if let Some(first) = released.first() {
            self.status = format!(
                "Phone {first} was quiet for {PHONE_SEAT_RELEASE_SECS:.0} seconds and gave its seat back."
            );
            self.remote_dirty = true;
        }
        if !away.is_empty() {
            self.game.paused = true;
            let first = away[0];
            self.status = format!("Phone {first} went away. The game waits.");
            self.remote_dirty = true;
        } else if resumed {
            self.game.paused = false;
            self.status = format!("{} goes on.", self.builtin_game_title());
            self.remote_dirty = true;
        }
        away
    }

    /// Surfaces the `nics.rs` diagnostic hint (`"Is the phone on the same Wi-Fi?"`) once
    /// `20 s` have elapsed on the join screen with zero joined phones.
    #[must_use]
    pub fn phone_join_diagnostic(&self, now_s: f64) -> Option<String> {
        if !self.builtin_game_active() {
            return None;
        }
        let show = with_seats(self.session_id, |hub| {
            hub.lobby.should_show_wifi_hint(now_s)
        });
        if !show {
            return None;
        }
        Some(format_wifi_diagnostic())
    }

    /// Snapshot of all joined phone player seats for wire state / desktop UI.
    #[must_use]
    pub fn phone_seats_snapshot(&self, now_s: f64) -> Vec<PhoneSeatInfo> {
        let scores = self
            .builtin_game_hud()
            .map_or([None; MAX_PLAYERS], |h| h.scores);
        with_seats(self.session_id, |hub| hub.lobby.snapshot(&scores, now_s))
    }

    /// Number of overflowed Crowd phones (`> 8` players).
    #[must_use]
    pub fn phone_crowd_count(&self) -> usize {
        with_seats(self.session_id, |hub| hub.lobby.crowd_count())
    }

    /// Mapping from secret per-phone cookie code to 1-based player seat number (`1..=8`).
    #[must_use]
    pub fn phone_seat_map(&self) -> std::collections::BTreeMap<String, u8> {
        with_seats(self.session_id, |hub| {
            hub.inputs
                .iter()
                .map(|(&seat, st)| (st.seat_id.clone(), seat))
                .collect()
        })
    }
}

fn format_wifi_diagnostic() -> String {
    let ifaces = lumap_control::web::lan_interfaces();
    let ip = lumap_control::web::lan_ip();
    match (ip, ifaces.first()) {
        (Some(addr), Some(nic)) => format!(
            "Is the phone on the same Wi-Fi? Lumap is listening on {} ({}).",
            addr,
            nic.label()
        ),
        (Some(addr), None) => {
            format!("Is the phone on the same Wi-Fi? Lumap is listening on {addr}.")
        }
        (None, _) => {
            "Is the phone on the same Wi-Fi? No active Wi-Fi or Ethernet address was found.".into()
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "player_seats_party_tests.rs"]
mod party_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "player_seats_round_tests.rs"]
mod round_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_control::web::RemoteCommand;
    use lumap_core::project::demo_project;

    #[test]
    fn two_cookies_move_independent_cursors_third_copied_link_gets_own_seat_and_guest_restart_rejected(
    ) {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::LightChase);
        let t0 = Instant::now();
        e.reset_phone_seats(GameKind::LightChase, 0.0);

        let j1 = e.join_phone_seat("cookie-a", false, t0, 1.0);
        let j2 = e.join_phone_seat("cookie-b", false, t0, 2.0);
        let j3 = e.join_phone_seat("cookie-c", false, t0, 3.0);
        assert_eq!((j1.seat, j2.seat, j3.seat), (1, 2, 3));
        assert!(j1.is_host && !j2.is_host && !j3.is_host);
        assert_ne!(j1.rgb, j2.rgb);
        assert_ne!(j2.rgb, j3.rgb);

        let pkt = |steer: Option<f32>, steer_y: Option<f32>, seq: u64| PhoneGamePacket {
            steer,
            steer_y,
            seq: Some(seq),
            ..Default::default()
        };
        let mut launch_pkt = pkt(None, None, 1);
        launch_pkt.launch = true;
        assert!(e
            .apply_phone_seat_input("cookie-a", false, launch_pkt, t0, 3.1)
            .unwrap());

        assert!(e
            .apply_phone_seat_input("cookie-a", false, pkt(Some(-1.0), None, 2), t0, 3.2)
            .unwrap());
        assert!(e
            .apply_phone_seat_input("cookie-b", false, pkt(Some(1.0), None, 1), t0, 3.2)
            .unwrap());
        assert!(e
            .apply_phone_seat_input("cookie-c", false, pkt(Some(0.5), Some(1.0), 1), t0, 3.2)
            .unwrap());
        // Stale packet on cookie-a (seq 1 <= 2) must NOT overwrite steer = -1.0.
        assert!(!e
            .apply_phone_seat_input("cookie-a", false, pkt(Some(1.0), None, 1), t0, 3.25)
            .unwrap());

        let mut frame = ArcadeInput::default();
        e.merge_phone_seats_input(t0 + Duration::from_millis(50), &mut frame);
        assert!((frame.axis_x + 1.0).abs() < 1e-5);
        assert!((frame.player2.unwrap().axis_x - 1.0).abs() < 1e-5);
        assert!((frame.more[0].unwrap().axis_x - 0.5).abs() < 1e-5);
        assert!((frame.more[0].unwrap().axis_y - 1.0).abs() < 1e-5);

        // 0.2 s center decay on late network.
        let mut decayed = ArcadeInput::default();
        e.merge_phone_seats_input(t0 + Duration::from_millis(250), &mut decayed);
        assert!(decayed.axis_x.abs() < 1e-5);
        assert!(decayed.player2.is_none());

        // Non-host guest restart must be rejected.
        let err = e
            .apply_phone_seat_input(
                "cookie-b",
                false,
                PhoneGamePacket {
                    restart: true,
                    seq: Some(2),
                    ..Default::default()
                },
                t0,
                3.5,
            )
            .unwrap_err();
        assert!(err.contains("host"));

        // Host restart succeeds.
        assert!(e
            .apply_phone_seat_input(
                "cookie-a",
                false,
                PhoneGamePacket {
                    restart: true,
                    seq: Some(3),
                    ..Default::default()
                },
                t0,
                3.6
            )
            .unwrap());
    }

    #[test]
    fn twenty_second_empty_join_shows_wifi_hint_and_missing_heartbeat_pauses_at_three_seconds() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::LightChase);
        let t0 = Instant::now();
        e.reset_phone_seats(GameKind::LightChase, 10.0);

        assert_eq!(e.phone_join_diagnostic(25.0), None);
        let hint = e.phone_join_diagnostic(30.5).unwrap();
        assert!(hint.contains("Is the phone on the same Wi-Fi?"));

        e.join_phone_seat("p1", false, t0, 31.0);
        assert_eq!(e.phone_join_diagnostic(32.0), None);
        assert!(e
            .check_phone_heartbeats(t0 + Duration::from_secs(2))
            .is_empty());
        assert_eq!(
            e.check_phone_heartbeats(t0 + Duration::from_secs(3)),
            vec![1]
        );
        assert!(e.game.paused);

        // Heartbeat resumes play cleanly.
        assert!(e
            .apply_phone_seat_input(
                "p1",
                false,
                PhoneGamePacket {
                    heartbeat: true,
                    ..Default::default()
                },
                t0 + Duration::from_millis(3100),
                34.1
            )
            .unwrap());
        assert!(!e.game.paused);

        // Quiet again: the game waits, and the waiting runs through the game's own tick while
        // paused, until the phone gives its seat back and the game goes on without it.
        let quiet_from = t0 + Duration::from_millis(3100);
        e.tick_builtin_game(quiet_from + Duration::from_secs(4), ArcadeInput::default());
        assert!(e.game.paused, "a phone quiet for 4 s is waited for");
        assert_eq!(e.phone_seat_map().get("p1"), Some(&1));
        e.tick_builtin_game(quiet_from + Duration::from_secs(19), ArcadeInput::default());
        assert!(e.game.paused, "still within its 20 s");
        e.tick_builtin_game(quiet_from + Duration::from_secs(20), ArcadeInput::default());
        assert!(!e.game.paused, "the game goes on without the quiet phone");
        assert!(e.phone_seat_map().is_empty());
        assert!(e.phone_seats_snapshot(60.0).is_empty());
    }

    fn remote_join(e: &mut Editor, seat_id: &str) {
        e.run_remote_command(
            RemoteCommand::GameJoin {
                seat_id: seat_id.into(),
                is_full: false,
            },
            1.0,
        )
        .unwrap();
    }

    fn remote_heartbeat(e: &mut Editor, seat_id: &str) {
        e.run_remote_command(
            RemoteCommand::GameInput {
                steer: None,
                pointer_x: None,
                launch: false,
                restart: false,
                steer_y: None,
                pointer_y: None,
                seat_id: Some(seat_id.into()),
                seq: None,
                heartbeat: true,
                is_full: false,
            },
            2.0,
        )
        .unwrap();
    }

    #[test]
    fn a_quiet_phone_gives_its_seat_back_and_the_waiting_phone_plays() {
        let mut e = Editor::new(demo_project(), None);
        // One seat: Room Breaker is a one-player game, so the second phone waits in the crowd.
        e.start_room_game(GameKind::RoomBreaker);
        remote_join(&mut e, "quiet");
        let t0 = Instant::now();
        remote_heartbeat(&mut e, "waiting");
        assert_eq!(e.phone_seat_map().get("quiet"), Some(&1));
        assert_eq!(e.phone_crowd_count(), 1);

        e.tick_builtin_game(t0 + Duration::from_secs(4), ArcadeInput::default());
        assert!(e.game.paused, "the quiet phone is waited for");

        // Restart by hand: the next tick waits for the phone again, it is within its 20 s.
        e.restart_builtin_game();
        assert!(!e.game.paused);
        e.tick_builtin_game(t0 + Duration::from_secs(5), ArcadeInput::default());
        assert!(
            e.game.paused,
            "restart alone does not forget a phone that may come back"
        );

        // Ticks go on while paused; at 20 s of silence the seat is given back.
        e.tick_builtin_game(t0 + Duration::from_secs(21), ArcadeInput::default());
        assert!(
            !e.game.paused,
            "the game no longer waits for the quiet phone"
        );
        assert!(!e.phone_seat_map().contains_key("quiet"));
        e.tick_builtin_game(t0 + Duration::from_secs(22), ArcadeInput::default());
        assert!(!e.game.paused, "and does not pause for it again");

        // The phone that waited in the crowd takes the seat with its next packet.
        remote_heartbeat(&mut e, "waiting");
        assert_eq!(e.phone_seat_map().get("waiting"), Some(&1));
        assert_eq!(e.phone_crowd_count(), 0);
        assert!(e.is_phone_host("waiting", false));

        // The quiet phone coming back is a new player: it waits now, the seat is taken.
        remote_heartbeat(&mut e, "quiet");
        assert_eq!(e.phone_crowd_count(), 1);
        assert_eq!(e.phone_seat_map().get("waiting"), Some(&1));
    }

    #[test]
    fn a_game_the_owner_paused_stays_paused_however_long_the_phones_are_down() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::RoomBreaker);
        let t0 = Instant::now();
        remote_join(&mut e, "player");
        e.tick_builtin_game(t0, ArcadeInput::default());
        assert!(!e.game.paused);

        // The owner pauses for a break; the phone is put down and goes quiet.
        e.pause_builtin_game(true);
        for s in [1, 4, 10, 21, 25, 60] {
            e.tick_builtin_game(t0 + Duration::from_secs(s), ArcadeInput::default());
            assert!(
                e.builtin_game_paused(),
                "still paused by the owner at {s} s"
            );
        }
        assert_eq!(
            e.phone_seat_map().get("player"),
            Some(&1),
            "no phone is timed out while the owner has paused"
        );

        // The owner resumes: the phone's clock starts again from here, so the game neither
        // waits for it straight away nor takes its seat.
        e.pause_builtin_game(false);
        e.tick_builtin_game(t0 + Duration::from_secs(61), ArcadeInput::default());
        assert!(!e.game.paused, "a fresh 3 s from the resume");
        e.tick_builtin_game(t0 + Duration::from_secs(64), ArcadeInput::default());
        assert!(
            e.game.paused,
            "quiet 3 s after the resume: waited for again"
        );
        assert_eq!(e.phone_seat_map().get("player"), Some(&1));
    }

    #[test]
    fn the_owner_pausing_while_the_game_waits_for_a_phone_makes_the_pause_theirs() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::RoomBreaker);
        let t0 = Instant::now();
        remote_join(&mut e, "player");
        e.tick_builtin_game(t0 + Duration::from_secs(4), ArcadeInput::default());
        assert!(e.game.paused, "waiting for the quiet phone");

        e.pause_builtin_game(true);
        // The phone comes back: only the owner's Resume ends the pause now.
        remote_heartbeat(&mut e, "player");
        e.tick_builtin_game(t0 + Duration::from_secs(5), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        e.tick_builtin_game(t0 + Duration::from_secs(30), ArcadeInput::default());
        assert!(e.builtin_game_paused(), "nor every seat being given back");
        e.pause_builtin_game(false);
        assert!(!e.game.paused);
    }
}
