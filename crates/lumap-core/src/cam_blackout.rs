//! Tracks which camera zones or hand signs currently hold Blackout on, so a camera report
//! can never end a Blackout that a person pressed, never ends one while another sign still
//! holds it, and lets go cleanly even when teaching starts mid-hold.

use crate::cammap::{CamEvent, CamKey, PRESS_AT, RELEASE_AT};

/// Remembers which camera keys turned Blackout on (or joined an existing camera-held Blackout),
/// guarding against ending a person-pressed Blackout or re-triggering on a sign still held.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlackoutHolders {
    /// Keys that currently hold Blackout on. Empty when nobody holds it or a person pressed it.
    holders: Vec<CamKey>,
    /// The `Editor::blackout_epoch` observed when `holders` was last synced.
    seen_epoch: u64,
    /// Keys that must fall below [`RELEASE_AT`] before they are allowed to press Blackout again.
    disarmed: Vec<CamKey>,
    /// True after a camera stop or hands-off transition: every key >= [`RELEASE_AT`] in the next
    /// report is disarmed until lowered below [`RELEASE_AT`].
    disarm_on_return: bool,
    /// True after hands were switched off: gesture keys >= [`RELEASE_AT`] are disarmed when
    /// hands come back on.
    disarm_gestures_on_return: bool,
}

impl BlackoutHolders {
    /// Returns true while at least one camera zone or sign currently holds Blackout.
    #[must_use]
    pub fn has_holders(&self) -> bool {
        !self.holders.is_empty()
    }

    /// Returns the active holders.
    #[must_use]
    pub fn holders(&self) -> &[CamKey] {
        &self.holders
    }

    fn value_of(events: &[CamEvent], key: &CamKey) -> f64 {
        events
            .iter()
            .find(|e| &e.key == key)
            .map_or(0.0, |e| e.value)
    }

    fn sync_epoch(&mut self, events: &[CamEvent], blackout: bool, blackout_epoch: u64) {
        if !blackout || self.seen_epoch != blackout_epoch {
            if !self.holders.is_empty() || self.seen_epoch != blackout_epoch {
                for e in events {
                    if e.value >= RELEASE_AT && !self.disarmed.contains(&e.key) {
                        self.disarmed.push(e.key.clone());
                    }
                }
            }
            self.holders.clear();
            self.seen_epoch = blackout_epoch;
        }
        if self.disarm_on_return {
            self.disarm_on_return = false;
            for e in events {
                if e.value >= RELEASE_AT && !self.disarmed.contains(&e.key) {
                    self.disarmed.push(e.key.clone());
                }
            }
        }
        if self.disarm_gestures_on_return
            && events
                .iter()
                .any(|e| matches!(e.key, CamKey::Gesture { .. }))
        {
            self.disarm_gestures_on_return = false;
            for e in events {
                if matches!(e.key, CamKey::Gesture { .. })
                    && e.value >= RELEASE_AT
                    && !self.disarmed.contains(&e.key)
                {
                    self.disarmed.push(e.key.clone());
                }
            }
        }
        // Any disarmed key lowered below RELEASE_AT is armed again.
        self.disarmed
            .retain(|k| Self::value_of(events, k) >= RELEASE_AT);
    }

    /// Processes camera readings for all keys tied to `/show/blackout` (switch or coerced fader).
    ///
    /// Returns:
    /// - `Some(true)` when a key turns Blackout on (and joins `holders`).
    /// - `Some(false)` ONLY when the last holder drops below [`RELEASE_AT`] while Blackout is
    ///   still on at the same `blackout_epoch`.
    /// - `None` otherwise (including when a person pressed Blackout).
    pub fn update(
        &mut self,
        bound_keys: &[CamKey],
        events: &[CamEvent],
        blackout: bool,
        blackout_epoch: u64,
    ) -> Option<bool> {
        self.sync_epoch(events, blackout, blackout_epoch);

        let had_holders = !self.holders.is_empty();
        // Release any holder whose reading dropped below RELEASE_AT (0.35). A dip to 0.45 keeps holding.
        self.holders
            .retain(|k| bound_keys.contains(k) && Self::value_of(events, k) >= RELEASE_AT);

        let camera_owns_blackout = blackout && had_holders;
        let can_join = !blackout || camera_owns_blackout;
        let mut turned_on = false;

        if can_join {
            for key in bound_keys {
                if self.holders.contains(key) || self.disarmed.contains(key) {
                    continue;
                }
                if Self::value_of(events, key) >= PRESS_AT {
                    self.holders.push(key.clone());
                    if !blackout {
                        turned_on = true;
                    }
                }
            }
        } else {
            // Blackout was pressed by a person: never join holders, and disarm any key currently
            // held so lowering it is required before it can ever press Blackout later.
            for key in bound_keys {
                if Self::value_of(events, key) >= RELEASE_AT && !self.disarmed.contains(key) {
                    self.disarmed.push(key.clone());
                }
            }
        }

        if turned_on {
            Some(true)
        } else if had_holders && self.holders.is_empty() && blackout {
            Some(false)
        } else {
            None
        }
    }

    /// Runs while camera learn is active: only releases existing holders when they drop below
    /// [`RELEASE_AT`]. Never turns Blackout on while teaching.
    pub fn release_while_teaching(
        &mut self,
        events: &[CamEvent],
        blackout: bool,
        blackout_epoch: u64,
    ) -> Option<bool> {
        self.sync_epoch(events, blackout, blackout_epoch);
        if self.holders.is_empty() {
            return None;
        }
        self.holders
            .retain(|k| Self::value_of(events, k) >= RELEASE_AT);
        (self.holders.is_empty() && blackout).then_some(false)
    }

    /// Call right after `Editor` applies `Some(true)` returned by [`Self::update`] so
    /// `seen_epoch` matches the epoch bumped by turning Blackout on.
    pub fn note_epoch(&mut self, blackout_epoch: u64) {
        self.seen_epoch = blackout_epoch;
    }

    /// The camera stopped, froze, or closed. Returns `true` ONLY when a camera-held Blackout
    /// should be lifted. A person-pressed Blackout is never lifted. Marks keys to be disarmed on
    /// return so a hand still up when the camera resumes cannot re-trigger Blackout.
    pub fn on_camera_stop(&mut self, blackout: bool, blackout_epoch: u64) -> bool {
        let should_lift = !self.holders.is_empty() && blackout && self.seen_epoch == blackout_epoch;
        self.holders.clear();
        self.disarm_on_return = true;
        should_lift
    }

    /// Hands were switched off. Drops gesture holders WITHOUT sending Blackout off (so the wall
    /// stays dark if a sign was holding it; only a person lifts it), and marks gestures to be
    /// disarmed when hands are turned back on.
    pub fn on_hands_off(&mut self) {
        self.holders
            .retain(|k| !matches!(k, CamKey::Gesture { .. }));
        self.disarm_gestures_on_return = true;
    }

    /// Hands were just switched back on: disarm any gestures still held right now.
    pub fn on_hands_on(&mut self) {
        self.disarm_gestures_on_return = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cammap::Gesture;

    fn fist(v: f64) -> CamEvent {
        CamEvent {
            key: CamKey::Gesture {
                gesture: Gesture::Fist,
            },
            value: v,
        }
    }

    fn palm(v: f64) -> CamEvent {
        CamEvent {
            key: CamKey::Gesture {
                gesture: Gesture::OpenPalm,
            },
            value: v,
        }
    }

    fn zone(id: &str, v: f64) -> CamEvent {
        CamEvent {
            key: CamKey::Zone { zone: id.into() },
            value: v,
        }
    }

    #[test]
    fn person_pressed_blackout_is_never_ended_by_sign_or_camera_stop() {
        let mut h = BlackoutHolders::default();
        let keys = vec![fist(0.0).key];

        // Person presses B (epoch 1, blackout true).
        assert_eq!(h.update(&keys, &[fist(0.9)], true, 1), None);
        assert_eq!(h.update(&keys, &[fist(0.0)], true, 1), None);
        assert!(!h.on_camera_stop(true, 1));
    }

    #[test]
    fn two_signs_and_dip_to_045_keep_blackout_until_last_truly_releases() {
        let mut h = BlackoutHolders::default();
        let keys = vec![fist(0.0).key, palm(0.0).key];

        assert_eq!(
            h.update(&keys, &[fist(0.9), palm(0.0)], false, 0),
            Some(true)
        );
        h.note_epoch(1);
        // Open palm joins while fist drops to 0.45 (still above RELEASE_AT = 0.35).
        assert_eq!(h.update(&keys, &[fist(0.45), palm(0.9)], true, 1), None);
        // Fist truly lets go, palm still held -> stays dark.
        assert_eq!(h.update(&keys, &[fist(0.1), palm(0.9)], true, 1), None);
        // Palm drops to 0.40 -> still above 0.35 -> stays dark.
        assert_eq!(h.update(&keys, &[fist(0.0), palm(0.40)], true, 1), None);
        // Palm truly lets go -> lifts blackout.
        assert_eq!(
            h.update(&keys, &[fist(0.0), palm(0.30)], true, 1),
            Some(false)
        );
    }

    #[test]
    fn person_press_off_and_on_between_reports_takes_ownership() {
        let mut h = BlackoutHolders::default();
        let keys = vec![fist(0.0).key];

        assert_eq!(h.update(&keys, &[fist(0.9)], false, 0), Some(true));
        h.note_epoch(1);
        // Person pressed B off (epoch 2) and on again (epoch 3) before next camera report.
        assert_eq!(h.update(&keys, &[fist(0.0)], true, 3), None);
        assert!(!h.on_camera_stop(true, 3));
    }

    #[test]
    fn release_while_teaching_lifts_camera_held_blackout_only() {
        let mut h = BlackoutHolders::default();
        let keys = vec![zone("door", 0.0).key];

        assert_eq!(h.update(&keys, &[zone("door", 0.8)], false, 0), Some(true));
        h.note_epoch(1);
        assert_eq!(
            h.release_while_teaching(&[zone("door", 0.45)], true, 1),
            None
        );
        assert_eq!(
            h.release_while_teaching(&[zone("door", 0.2)], true, 1),
            Some(false)
        );
    }

    #[test]
    fn hands_off_keeps_blackout_and_hands_on_disarms_held_sign() {
        let mut h = BlackoutHolders::default();
        let keys = vec![fist(0.0).key];

        assert_eq!(h.update(&keys, &[fist(0.9)], false, 0), Some(true));
        h.note_epoch(1);
        h.on_hands_off();
        assert!(!h.has_holders());

        // Hands back on while fist is still up: does not re-press or lift blackout.
        h.on_hands_on();
        assert_eq!(h.update(&keys, &[fist(0.9)], true, 1), None);
        assert_eq!(h.update(&keys, &[fist(0.0)], true, 1), None);

        // Even if blackout was lifted meanwhile, held fist must drop first.
        h.on_hands_on();
        assert_eq!(h.update(&keys, &[fist(0.9)], false, 2), None);
        assert_eq!(h.update(&keys, &[fist(0.1)], false, 2), None);
        assert_eq!(h.update(&keys, &[fist(0.9)], false, 2), Some(true));
    }

    #[test]
    fn camera_stop_disarms_hand_still_up_when_camera_returns() {
        let mut h = BlackoutHolders::default();
        let keys = vec![fist(0.0).key];

        assert_eq!(h.update(&keys, &[fist(0.9)], false, 0), Some(true));
        h.note_epoch(1);
        assert!(h.on_camera_stop(true, 1));
        // Person lifted blackout or camera lifted it (epoch 2, blackout false). Hand still up.
        assert_eq!(h.update(&keys, &[fist(0.9)], false, 2), None);
        assert_eq!(h.update(&keys, &[fist(0.1)], false, 2), None);
        assert_eq!(h.update(&keys, &[fist(0.9)], false, 2), Some(true));
    }
}
