//! Waiting for a player's phone that went quiet, and playing on without it.

use super::{heartbeat_timeout, with_seats_mut, PHONE_SEAT_RELEASE_SECS};
use crate::state::game_pause::PhonesAway;
use crate::state::Editor;
use std::time::{Duration, Instant};

impl Editor {
    /// Checks phone heartbeats (`3.0 s` timeout). Pauses the game when any joined phone goes
    /// silent and resumes once all joined phones are back. A phone silent for
    /// [`PHONE_SEAT_RELEASE_SECS`] gives its seat back, so another phone can take it and the
    /// game is not held for one that has gone. Runs while the game is paused too, or a game
    /// paused for a phone would never let go of it. Returns timed-out 1-based seats.
    ///
    /// A pause this check did not make (the owner pressed Pause, or the game waits for a
    /// gamepad player) is never ended here, and while it lasts no phone is timed out at all:
    /// people put their phones down on a break and the screens lock. A blackout is such a
    /// pause too: nobody can play in the dark. Every phone's clock
    /// starts again from the moment the game goes on. Between rounds (the game is over) it is
    /// the same: the phones stop sending then, and their players keep their seats for the next.
    ///
    /// A phone waiting in the Crowd that is quiet as long is let go too, so the Crowd's count
    /// is of phones still there.
    pub fn check_phone_heartbeats(&mut self, now: Instant) -> Vec<u8> {
        let timeout = heartbeat_timeout();
        let release_after = Duration::from_secs_f32(PHONE_SEAT_RELEASE_SECS);
        let paused_by_someone_else = self.game.paused || self.waits_for_light(now);
        let between_rounds = self.builtin_game_hud().is_some_and(|h| h.game_over);
        let (away, left, released, resumed) = with_seats_mut(self.session_id, |hub| {
            if (paused_by_someone_else || between_rounds) && !hub.paused_by_phone_timeout {
                for st in hub.inputs.values_mut() {
                    st.last_heartbeat = st.last_heartbeat.max(now);
                }
                for heard in hub.crowd_heard.values_mut() {
                    *heard = (*heard).max(now);
                }
                return (Vec::new(), Duration::ZERO, Vec::new(), false);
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
            let quiet: Vec<(u8, Duration)> = hub
                .inputs
                .iter()
                .map(|(&seat, st)| (seat, now.saturating_duration_since(st.last_heartbeat)))
                .filter(|(_, quiet)| *quiet >= timeout)
                .collect();
            let longest = quiet.iter().map(|(_, quiet)| *quiet).max();
            let left = release_after.saturating_sub(longest.unwrap_or_default());
            let mut away: Vec<u8> = quiet.into_iter().map(|(seat, _)| seat).collect();
            away.sort_unstable();
            if !away.is_empty() {
                hub.paused_by_phone_timeout = true;
                (away, left, released, false)
            } else if hub.paused_by_phone_timeout {
                hub.paused_by_phone_timeout = false;
                (Vec::new(), left, released, true)
            } else {
                (Vec::new(), left, released, false)
            }
        });
        if let Some(first) = released.first() {
            self.status = format!(
                "Phone {first} was quiet for {PHONE_SEAT_RELEASE_SECS:.0} seconds and gave its seat back."
            );
            self.remote_dirty = true;
        }
        self.game.pause.phones = PhonesAway::new(&away, left);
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

    /// The phones the running game waits for, if it waits for any.
    #[must_use]
    pub fn waiting_for_phones(&self) -> Option<&PhonesAway> {
        let waits = self.game.paused;
        self.game.pause.phones.as_ref().filter(|_| waits)
    }

    /// Plays on without the phones that went quiet: they give their seats back now, as they
    /// would after [`PHONE_SEAT_RELEASE_SECS`]. Going on with them still seated would pause the
    /// game again at its next step.
    pub fn play_on_without_phones(&mut self) {
        let Some(away) = self.game.pause.phones.take() else {
            return;
        };
        with_seats_mut(self.session_id, |hub| {
            for seat in away.seats() {
                if let Some(st) = hub.inputs.remove(seat) {
                    hub.lobby.leave(&st.seat_id);
                }
            }
            hub.paused_by_phone_timeout = false;
        });
        self.game.paused = false;
        self.game.release_focus = true;
        self.remote_dirty = true;
        self.status = format!(
            "{} goes on without {}.",
            self.builtin_game_title(),
            away.name()
        );
    }
}
