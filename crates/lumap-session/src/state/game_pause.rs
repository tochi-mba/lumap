//! Pause, hold-to-restart, hold-Share-to-end, and blackout hold for running built-in games.
//!
//! Any player can press Options (Start) to pause or resume the round, naming who paused it on
//! the wall. Holding Options (Start) restarts the round (never a single tap or the R key).
//! Holding Share (Back) while paused ends the game and latches Share so it does not trigger
//! companion push-to-talk until released once. A blackout stops the game clock, blocks
//! in-game resume/restart/end, and never silently resumes when the blackout lifts.

use super::Editor;
use lumap_core::arcade::player_rgb;
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How long Options (Start) must be held to restart the running built-in game.
pub const RESTART_HOLD: Duration = Duration::from_secs(1);
/// How long Share (Back) must be held while paused to end the running built-in game.
pub const SHARE_END_HOLD: Duration = Duration::from_millis(1500);

#[derive(Debug, Default, Clone)]
struct ButtonHold {
    down: bool,
    pressed_at: Option<Instant>,
    fired: bool,
}

#[derive(Debug, Default)]
struct GamePauseState {
    paused_by: Option<String>,
    paused_by_blackout: bool,
    share_ended_game: bool,
    wall_said: Option<String>,
    options: HashMap<String, ButtonHold>,
    share: HashMap<String, ButtonHold>,
}

impl GamePauseState {
    fn reset_round(&mut self) {
        self.paused_by = None;
        self.paused_by_blackout = false;
        self.wall_said = None;
        self.options.clear();
        self.share.clear();
        // `share_ended_game` intentionally survives round reset so companion PTT stays blocked
        // until the player releases Share after ending the game.
    }
}

fn pause_store() -> &'static Mutex<HashMap<u64, GamePauseState>> {
    static STORE: OnceLock<Mutex<HashMap<u64, GamePauseState>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = pause_store().lock() {
        guard.remove(&session_id);
    }
}

fn with_pause<R>(session_id: u64, f: impl FnOnce(&GamePauseState) -> R) -> R {
    let guard = pause_store().lock().unwrap_or_else(PoisonError::into_inner);
    match guard.get(&session_id) {
        Some(st) => f(st),
        None => f(&GamePauseState::default()),
    }
}

fn with_pause_mut<R>(session_id: u64, f: impl FnOnce(&mut GamePauseState) -> R) -> R {
    let mut guard = pause_store().lock().unwrap_or_else(PoisonError::into_inner);
    f(guard.entry(session_id).or_default())
}

/// Marks that holding Share just ended the game for `session_id`, blocking companion
/// push-to-talk until Share is released once.
pub(crate) fn mark_share_ended_game(session_id: u64) {
    with_pause_mut(session_id, |st| {
        st.share_ended_game = true;
    });
}

/// Returns `true` when Share must NOT trigger companion push-to-talk because it was held down
/// when ending a game. Clears the latch as soon as `share_down` becomes `false`.
pub(crate) fn consume_share_ptt_block(session_id: u64, share_down: bool) -> bool {
    with_pause_mut(session_id, |st| {
        if !st.share_ended_game {
            return false;
        }
        if share_down {
            true
        } else {
            st.share_ended_game = false;
            false
        }
    })
}

struct PadSample {
    id: String,
    name: String,
    place: u8,
    options: bool,
    share: bool,
}

impl Editor {
    /// Who paused the running built-in game, if recorded (for example `"Pad 2"` or `"Blackout"`).
    #[must_use]
    pub fn game_paused_by(&self) -> Option<String> {
        if !self.builtin_game_paused() {
            return None;
        }
        with_pause(self.session_id, |st| st.paused_by.clone())
    }

    /// True while the running built-in game is being held specifically because of blackout.
    #[must_use]
    pub fn game_held_for_blackout(&self) -> bool {
        self.builtin_game_active()
            && self.project.blackout
            && with_pause(self.session_id, |st| st.paused_by_blackout)
    }

    pub(in crate::state) fn reset_game_pause(&mut self) {
        let said = with_pause_mut(self.session_id, |st| {
            let said = st.wall_said.clone();
            st.reset_round();
            said
        });
        self.clear_pause_toast(said.as_deref());
    }

    pub(in crate::state) fn clear_game_pause_actor(&mut self) {
        let said = with_pause_mut(self.session_id, |st| {
            st.paused_by = None;
            st.paused_by_blackout = false;
            st.wall_said.take()
        });
        self.clear_pause_toast(said.as_deref());
    }

    fn clear_pause_toast(&mut self, said: Option<&str>) {
        let Some(said) = said else {
            return;
        };
        if self
            .rules
            .wall_toast
            .as_ref()
            .is_some_and(|(w, ..)| w == said)
        {
            self.rules.wall_toast = None;
        }
    }

    /// Pauses the running built-in game on behalf of `who` (for example `"Pad 2"` or `"Owner"`),
    /// showing who paused it on the wall and in the editor status line. Never overrides an active
    /// blackout hold.
    pub fn pause_builtin_game_by(&mut self, who: &str, place: u8, now: Instant) {
        if !self.builtin_game_active() || self.project.blackout {
            return;
        }
        let _ = self.stop_waiting();
        let _ = self.owner_takes_phone_pause();
        self.game.paused = true;
        let words = format!("Paused by {who}. Options resumes, hold Share to end.");
        with_pause_mut(self.session_id, |st| {
            st.paused_by = Some(who.to_string());
            st.paused_by_blackout = false;
            st.wall_said = Some(words.clone());
        });
        self.status = format!("{} paused by {who}", self.builtin_game_title());
        let until = now + Duration::from_secs(4);
        self.rules.wall_toast = Some((words, player_rgb(place.max(1)), now, until));
    }

    /// Pauses the running built-in game on behalf of a seated phone (`seat_id`).
    /// Unseated phones and active blackouts are refused.
    pub fn pause_builtin_game_by_phone(
        &mut self,
        seat_id: &str,
        now: Instant,
    ) -> Result<bool, String> {
        if !self.builtin_game_active() {
            return Ok(false);
        }
        if self.project.blackout {
            return Err("The room is blacked out.".into());
        }
        let Some((seat, who)) = self.phone_seat_display_name(seat_id) else {
            return Err("Press Play to take a seat before pausing the game.".into());
        };
        if self.game.paused {
            return Ok(false);
        }
        self.pause_builtin_game_by(&who, seat, now);
        self.remote_dirty = true;
        Ok(true)
    }

    /// Resumes the running built-in game on behalf of a seated phone (`seat_id`).
    /// Unseated phones and active blackouts are refused (blackout always wins).
    pub fn resume_builtin_game_by_phone(&mut self, seat_id: &str) -> Result<bool, String> {
        if !self.builtin_game_active() {
            return Ok(false);
        }
        if self.project.blackout {
            return Err("The room is blacked out.".into());
        }
        if self.phone_seat_display_name(seat_id).is_none() {
            return Err("Press Play to take a seat before resuming the game.".into());
        }
        if !self.game.paused {
            return Ok(false);
        }
        self.pause_builtin_game(false);
        self.remote_dirty = true;
        Ok(true)
    }

    /// Dispatches `/game/pause` and `/game/resume` from OSC, `Full` remote, or a seated phone
    /// (whose server-verified `seat_id` is passed in `ParamValue::Text`).
    pub(in crate::state) fn game_pause_control(
        &mut self,
        pause: bool,
        value: &lumap_core::params::ParamValue,
    ) -> bool {
        if value.as_bool() == Some(false) {
            return true;
        }
        if let lumap_core::params::ParamValue::Text(seat_id) = value {
            let sid = seat_id.trim();
            if !sid.is_empty() {
                let res = if pause {
                    self.pause_builtin_game_by_phone(sid, Instant::now())
                } else {
                    self.resume_builtin_game_by_phone(sid)
                };
                return match res {
                    Ok(changed) => changed,
                    Err(why) => {
                        self.status = why;
                        false
                    }
                };
            }
        }
        if pause {
            if self.project.blackout || !self.builtin_game_active() {
                return false;
            }
            self.pause_builtin_game_by("Owner", 1, Instant::now());
            self.remote_dirty = true;
            true
        } else {
            let was_paused = self.builtin_game_paused();
            self.pause_builtin_game(false);
            let changed = was_paused && !self.builtin_game_paused();
            if changed {
                self.remote_dirty = true;
            }
            changed
        }
    }

    /// Synchronises the built-in game clock with `self.project.blackout`.
    /// Returns `true` while blackout holds the game (callers must stop advancing the round,
    /// waiting timers, phone timeouts, and controller actions). Never resumes silently when
    /// blackout lifts.
    pub(in crate::state) fn sync_game_blackout(&mut self, now: Instant) -> bool {
        if !self.builtin_game_active() {
            return false;
        }
        if self.project.blackout {
            let newly_held = with_pause_mut(self.session_id, |st| {
                let first = !st.paused_by_blackout;
                st.paused_by_blackout = true;
                st.paused_by = Some("Blackout".into());
                st.options.clear();
                st.share.clear();
                first
            });
            let _ = self.stop_waiting();
            if newly_held || !self.game.paused {
                let _ = self.owner_takes_phone_pause();
                self.game.paused = true;
                self.game.queued_input = None;
                self.game.phone_launch = false;
                self.game.phone_restart = false;
                self.status = format!("{} held for blackout", self.builtin_game_title());
            }
            let _ = now;
            return true;
        }
        let lifted = with_pause_mut(self.session_id, |st| {
            let was = st.paused_by_blackout;
            st.paused_by_blackout = false;
            if was && st.paused_by.as_deref() == Some("Blackout") {
                st.paused_by = None;
            }
            was
        });
        if lifted {
            // Blackout never resumes the game silently on lift.
            self.game.paused = true;
            self.status = format!(
                "{} stays paused after blackout: Resume game to play on",
                self.builtin_game_title()
            );
        }
        false
    }

    fn pause_pad_samples(&self) -> Vec<PadSample> {
        let mut samples = Vec::new();
        for pad in &self.game.pads.pads {
            if let Some(place) = pad
                .role
                .player()
                .or_else(|| (pad.id == "local").then_some(1))
            {
                samples.push(PadSample {
                    id: pad.id.clone(),
                    name: pad.label.clone(),
                    place,
                    options: pad.state.buttons.has(GamepadButtons::OPTIONS),
                    share: pad.state.buttons.has(GamepadButtons::SHARE),
                });
            }
        }
        if samples.is_empty() && self.game.gamepad_state.connected {
            samples.push(PadSample {
                id: "local".into(),
                name: "Pad 1".into(),
                place: 1,
                options: self.game.gamepad_state.buttons.has(GamepadButtons::OPTIONS),
                share: self.game.gamepad_state.buttons.has(GamepadButtons::SHARE),
            });
        }
        samples
    }

    /// Evaluates Options (Start) press/hold and Share (Back) hold across all player pads.
    /// Must only be called when `!self.project.blackout`.
    pub(in crate::state) fn poll_game_pause_buttons(&mut self, now: Instant) {
        if !self.builtin_game_active() || self.project.blackout {
            return;
        }
        let samples = self.pause_pad_samples();
        let paused_now = self.game.paused;
        let mut toggle_pause_by: Option<(String, u8)> = None;
        let mut restart_by: Option<String> = None;
        let mut end_by: Option<String> = None;

        with_pause_mut(self.session_id, |st| {
            st.options
                .retain(|id, _| samples.iter().any(|s| &s.id == id));
            st.share.retain(|id, _| samples.iter().any(|s| &s.id == id));

            for s in &samples {
                let opt = st.options.entry(s.id.clone()).or_default();
                if s.options {
                    if !opt.down {
                        opt.down = true;
                        opt.pressed_at = Some(now);
                        opt.fired = false;
                    } else if !opt.fired
                        && opt
                            .pressed_at
                            .is_some_and(|at| now.saturating_duration_since(at) >= RESTART_HOLD)
                    {
                        opt.fired = true;
                        if restart_by.is_none() {
                            restart_by = Some(s.name.clone());
                        }
                    }
                } else if opt.down {
                    let was_tap = !opt.fired;
                    opt.down = false;
                    opt.pressed_at = None;
                    opt.fired = false;
                    if was_tap && toggle_pause_by.is_none() {
                        toggle_pause_by = Some((s.name.clone(), s.place));
                    }
                }

                let sh = st.share.entry(s.id.clone()).or_default();
                if s.share && paused_now {
                    if !sh.down {
                        sh.down = true;
                        sh.pressed_at = Some(now);
                        sh.fired = false;
                    } else if !sh.fired
                        && sh
                            .pressed_at
                            .is_some_and(|at| now.saturating_duration_since(at) >= SHARE_END_HOLD)
                    {
                        sh.fired = true;
                        if end_by.is_none() {
                            end_by = Some(s.name.clone());
                        }
                    }
                } else if !s.share || !paused_now {
                    sh.down = false;
                    sh.pressed_at = None;
                    sh.fired = false;
                }
            }
        });

        if let Some(who) = end_by {
            let title = self.builtin_game_title();
            mark_share_ended_game(self.session_id);
            self.exit_arcade_to_wall();
            self.status = format!("{title} ended by {who}");
            return;
        }
        if let Some(who) = restart_by {
            self.restart_builtin_game();
            self.status = format!("{} restarted by {who}", self.builtin_game_title());
            return;
        }
        if let Some((who, place)) = toggle_pause_by {
            if self.game.paused {
                self.pause_builtin_game(false);
            } else {
                self.pause_builtin_game_by(&who, place, now);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::companion_mic::{CompanionMicHub, FakeMicStt};
    use crate::state::player_seats::PhoneGamePacket;
    use lumap_core::arcade::{ArcadeInput, GameKind};
    use lumap_core::companion::PrivacyTier;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{
        ControllerDevice, ControllerKey, GamepadSource, GamepadState,
    };

    fn xbox(slot: u8, buttons: u16) -> ControllerDevice {
        ControllerDevice {
            key: ControllerKey::Slot(slot),
            slot,
            rumble_slot: Some(slot),
            light: None,
            state: GamepadState {
                connected: true,
                source: GamepadSource::XInput,
                buttons: GamepadButtons(buttons),
                battery: Some("High"),
                ..GamepadState::default()
            },
        }
    }

    fn step_pads(e: &mut Editor, pads: &[ControllerDevice], now: Instant) {
        e.set_pads_at(pads, now);
        e.tick_builtin_game(now, ArcadeInput::default());
    }

    #[test]
    fn any_player_can_pause_and_resume_with_options_and_hold_restarts() {
        let mut e = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        let two = [xbox(0, 0), xbox(1, 0)];
        e.start_room_game(GameKind::LightChase);
        step_pads(&mut e, &two, t0);
        assert!(!e.builtin_game_paused());

        // Player 2 taps Options: pauses and names Pad 2 on the wall.
        let p2_opt = [xbox(0, 0), xbox(1, GamepadButtons::OPTIONS)];
        step_pads(&mut e, &p2_opt, t0 + Duration::from_millis(16));
        step_pads(&mut e, &two, t0 + Duration::from_millis(80));
        assert!(e.builtin_game_paused());
        assert_eq!(e.game_paused_by().as_deref(), Some("Pad 2"));
        let (toast, ..) = e.active_wall_toast(t0 + Duration::from_millis(80)).unwrap();
        assert!(toast.contains("Pad 2"), "{toast}");

        // Player 1 taps Options again: resumes.
        let p1_opt = [xbox(0, GamepadButtons::OPTIONS), xbox(1, 0)];
        step_pads(&mut e, &p1_opt, t0 + Duration::from_millis(120));
        step_pads(&mut e, &two, t0 + Duration::from_millis(180));
        assert!(!e.builtin_game_paused());
        assert_eq!(e.game_paused_by(), None);

        // Holding Options for 1 s restarts rather than pausing.
        let ticks_before = e.game.ticks;
        step_pads(&mut e, &p1_opt, t0 + Duration::from_millis(200));
        assert!(!e.builtin_game_paused());
        step_pads(&mut e, &p1_opt, t0 + Duration::from_millis(1250));
        assert!(!e.builtin_game_paused());
        assert!(e.status.contains("restarted by Pad 1"), "{}", e.status);
        // Releasing after hold must NOT toggle pause.
        step_pads(&mut e, &two, t0 + Duration::from_millis(1300));
        assert!(!e.builtin_game_paused());
        assert!(e.game.ticks >= ticks_before);
    }

    #[test]
    fn blackout_stops_the_game_clock_blocks_controls_and_never_resumes_silently() {
        let mut e = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        let one = [xbox(0, 0)];
        e.start_room_game(GameKind::LightChase);
        step_pads(&mut e, &one, t0);
        let ticks_before = e.game.ticks;

        e.project.blackout = true;
        step_pads(&mut e, &one, t0 + Duration::from_millis(16));
        assert!(e.builtin_game_paused());
        assert!(e.game_held_for_blackout());
        assert_eq!(e.game.ticks, ticks_before);

        // Resume, Options, and Share hold cannot resume or end the game during blackout.
        e.pause_builtin_game(false);
        assert!(e.builtin_game_paused());
        let share = [xbox(0, GamepadButtons::SHARE)];
        step_pads(&mut e, &share, t0 + Duration::from_millis(100));
        step_pads(&mut e, &share, t0 + Duration::from_secs(2));
        assert!(e.builtin_game_active());
        assert!(e.builtin_game_paused());

        // Lifting blackout keeps the game paused until someone explicitly resumes.
        e.project.blackout = false;
        step_pads(&mut e, &one, t0 + Duration::from_millis(2100));
        assert!(e.builtin_game_paused());
        assert!(!e.game_held_for_blackout());
        assert_eq!(e.game.ticks, ticks_before);

        e.pause_builtin_game(false);
        assert!(!e.builtin_game_paused());
        step_pads(&mut e, &one, t0 + Duration::from_millis(2120));
        assert_eq!(e.game.ticks, ticks_before + 1);
    }

    #[test]
    fn ending_a_game_with_share_held_does_not_open_companion_push_to_talk() {
        for use_remote in [false, true] {
            let mut e = Editor::new(demo_project(), None);
            let mut hub = CompanionMicHub::default();
            let fake = FakeMicStt::default();
            hub.set_bridge(Box::new(fake.clone()));
            e.project.companion.enabled = true;
            e.project.companion.speak_audio = false;
            PrivacyTier::AskFirst.apply(&mut e.project.companion);

            let t0 = Instant::now();
            let share_pad = if use_remote {
                ControllerDevice {
                    key: ControllerKey::Slot(0),
                    slot: 0,
                    rumble_slot: Some(0),
                    light: None,
                    state: GamepadState {
                        connected: true,
                        source: GamepadSource::XInput,
                        buttons: GamepadButtons(GamepadButtons::SHARE),
                        ..GamepadState::default()
                    },
                }
            } else {
                xbox(0, GamepadButtons::SHARE)
            };
            let idle_pad = xbox(0, 0);

            e.start_room_game(GameKind::LightChase);
            e.pause_builtin_game(true);
            // Hold Share for 1.5 s while paused to end the game.
            step_pads(&mut e, &[share_pad], t0);
            step_pads(&mut e, &[share_pad], t0 + Duration::from_millis(1600));
            assert!(!e.builtin_game_active(), "Share hold ended the game");

            // In the next frame, Share is still held down: PTT MUST stay off.
            e.game.gamepad_state = if use_remote {
                GamepadState::default()
            } else {
                share_pad.state
            };
            if use_remote {
                e.set_pads_at(&[share_pad], t0 + Duration::from_millis(1616));
            }
            hub.set_clock_for_test(1.0);
            let _ = e.poll_companion_mic(&mut hub);
            assert!(
                !hub.push_to_talk_active,
                "PTT must stay off while ending Share is held (remote={use_remote})"
            );

            // Release Share once.
            e.set_pads_at(&[idle_pad], t0 + Duration::from_millis(1700));
            hub.set_clock_for_test(1.1);
            let _ = e.poll_companion_mic(&mut hub);
            assert!(!hub.push_to_talk_active);

            // Press Share again: PTT turns on.
            e.set_pads_at(&[share_pad], t0 + Duration::from_millis(1800));
            hub.set_clock_for_test(1.2);
            let _ = e.poll_companion_mic(&mut hub);
            assert!(
                hub.push_to_talk_active,
                "PTT must turn on after Share is released and pressed again (remote={use_remote})"
            );
        }
    }

    #[test]
    fn quiet_phone_is_named_on_the_wall_resume_sticks_and_blackout_holds_the_wait() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::LightChase);
        let t0 = Instant::now();
        e.reset_phone_seats(GameKind::LightChase, 0.0);
        e.join_phone_seat("sam-cookie", false, t0, 1.0);
        e.set_phone_seat_name("sam-cookie", "Sam");

        // Quiet for 10 s: wall says "Waiting for Sam's phone - 10".
        e.tick_builtin_game(t0 + Duration::from_secs(10), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        let (toast, ..) = e.active_wall_toast(t0 + Duration::from_secs(10)).unwrap();
        assert!(
            toast.starts_with("Waiting for Sam's phone - 10"),
            "unexpected wall toast: {toast}"
        );
        let away = e.waiting_for_players().unwrap();
        assert!(away.is_phone());
        assert_eq!(away.name, "Sam's phone");

        // Blackout during the wait holds the game and prevents timeout release.
        e.project.blackout = true;
        e.tick_builtin_game(t0 + Duration::from_secs(25), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        assert!(e.game_held_for_blackout());
        assert_eq!(
            e.phone_seat_map().get("sam-cookie"),
            Some(&1),
            "blackout must not drop the waiting phone's seat"
        );
        e.project.blackout = false;
        e.tick_builtin_game(t0 + Duration::from_secs(26), ArcadeInput::default());
        assert!(
            e.builtin_game_paused(),
            "lifting blackout must not resume silently"
        );

        // Resume plays on.
        e.pause_builtin_game(false);
        assert!(!e.builtin_game_paused());
        e.tick_builtin_game(t0 + Duration::from_secs(27), ArcadeInput::default());
        assert!(!e.builtin_game_paused(), "Resume must stick");

        // Waiting again without blackout: Resume gives the quiet phone's seat back at once.
        e.tick_builtin_game(t0 + Duration::from_secs(31), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        assert!(e
            .waiting_for_players()
            .is_some_and(crate::state::game_players::AwayPlayers::is_phone));
        e.pause_builtin_game(false);
        assert!(!e.builtin_game_paused());
        assert!(e.phone_seat_map().is_empty());
        e.tick_builtin_game(t0 + Duration::from_secs(32), ArcadeInput::default());
        assert!(
            !e.builtin_game_paused(),
            "Resume after phone wait must stick"
        );

        // Rejoining starts fresh.
        assert!(e
            .apply_phone_seat_input(
                "sam-cookie",
                false,
                PhoneGamePacket {
                    heartbeat: true,
                    ..Default::default()
                },
                t0 + Duration::from_secs(33),
                33.0,
            )
            .unwrap());
        assert_eq!(e.phone_seat_map().get("sam-cookie"), Some(&1));
    }

    #[test]
    fn show_mode_blackout_lift_while_waiting_for_quiet_phone_never_resumes_silently() {
        let mut e = Editor::new(demo_project(), None);
        e.show_mode = true;
        e.start_room_game(GameKind::LightChase);
        let t0 = Instant::now();
        e.reset_phone_seats(GameKind::LightChase, 0.0);
        e.join_phone_seat("sam-cookie", false, t0, 1.0);
        e.set_phone_seat_name("sam-cookie", "Sam");

        // Quiet for 4 s: paused and waiting for Sam's phone.
        e.tick_builtin_game(t0 + Duration::from_secs(4), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        assert!(e
            .waiting_for_players()
            .is_some_and(crate::state::game_players::AwayPlayers::is_phone));

        // Blackout starts during the wait: clears the stale wait banner and holds the seat.
        e.project.blackout = true;
        e.tick_builtin_game(t0 + Duration::from_secs(6), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        assert!(e.game_held_for_blackout());
        assert!(
            e.waiting_for_players().is_none(),
            "blackout must clear stale waiting_phone_hint state"
        );
        assert_eq!(e.phone_seat_map().get("sam-cookie"), Some(&1));

        // Past both SHOW_WAITS (5 s) and PHONE_SEAT_RELEASE_SECS (20 s) in blackout.
        e.tick_builtin_game(t0 + Duration::from_secs(30), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        assert_eq!(e.phone_seat_map().get("sam-cookie"), Some(&1));

        // Lifting blackout in show_mode must NEVER silently resume or show a stale wait hint.
        e.project.blackout = false;
        for secs in [31, 36, 40] {
            e.tick_builtin_game(t0 + Duration::from_secs(secs), ArcadeInput::default());
            assert!(
                e.builtin_game_paused(),
                "lifting blackout in show_mode silently resumed at {secs} s"
            );
            assert!(
                e.waiting_for_players().is_none(),
                "stale waiting_phone_hint remained at {secs} s"
            );
            assert_eq!(e.phone_seat_map().get("sam-cookie"), Some(&1));
        }

        // Only an explicit Resume lets the game go on.
        e.pause_builtin_game(false);
        assert!(!e.builtin_game_paused());
    }

    #[test]
    fn seated_phone_can_pause_and_resume_and_never_over_blackout() {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(GameKind::LightChase);
        let t0 = Instant::now();
        e.reset_phone_seats(GameKind::LightChase, 0.0);

        // Unseated phone cannot pause or resume.
        assert!(e.pause_builtin_game_by_phone("unseated", t0).is_err());
        assert!(!e.builtin_game_paused());

        // Seat a named phone and pause: wall names "Sam's phone", never bare "Remote".
        e.join_phone_seat("seat-a", false, t0, 1.0);
        e.set_phone_seat_name("seat-a", "Sam");
        assert_eq!(e.pause_builtin_game_by_phone("seat-a", t0), Ok(true));
        assert!(e.builtin_game_paused());
        assert_eq!(e.game_paused_by().as_deref(), Some("Sam's phone"));
        let (toast, ..) = e.active_wall_toast(t0).unwrap();
        assert!(
            toast.contains("Sam's phone"),
            "unexpected wall toast: {toast}"
        );
        assert!(!toast.contains("Remote"), "unexpected bare Remote: {toast}");

        // Second pause while already paused is a no-op; unseated phone still cannot resume.
        assert_eq!(e.pause_builtin_game_by_phone("seat-a", t0), Ok(false));
        assert!(e.resume_builtin_game_by_phone("unseated").is_err());
        assert!(e.builtin_game_paused());

        // Seated phone resumes cleanly.
        assert_eq!(e.resume_builtin_game_by_phone("seat-a"), Ok(true));
        assert!(!e.builtin_game_paused());
        assert_eq!(e.game_paused_by(), None);

        // Blackout always wins: phone cannot overwrite blackout or resume during blackout.
        e.project.blackout = true;
        e.tick_builtin_game(t0 + Duration::from_millis(16), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        assert!(e.game_held_for_blackout());
        assert!(e
            .pause_builtin_game_by_phone("seat-a", t0 + Duration::from_millis(20))
            .is_err());
        assert_eq!(e.game_paused_by().as_deref(), Some("Blackout"));
        assert!(e.resume_builtin_game_by_phone("seat-a").is_err());
        assert!(e.builtin_game_paused());

        // After blackout lifts, the game stays paused until the seated phone resumes.
        e.project.blackout = false;
        e.tick_builtin_game(t0 + Duration::from_millis(40), ArcadeInput::default());
        assert!(e.builtin_game_paused());
        assert_eq!(e.resume_builtin_game_by_phone("seat-a"), Ok(true));
        assert!(!e.builtin_game_paused());
    }
}
