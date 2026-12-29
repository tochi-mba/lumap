//! Blackout ownership, teaching-time release, hands-off safety, and hand-sign enforcement
//! for camera events (`live_camera.rs`).

use super::vision;
use super::LumapApp;
use lumap_core::camlearn::{is_blackout, is_camera_hands, starts_a_recording};
use lumap_core::cammap::{CamEvent, CamKey, RELEASE_AT};
use lumap_core::midimap::MidiMode;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use std::time::Instant;

impl LumapApp {
    /// Syncs hands-off / hands-on transitions from `Editor` into `BlackoutHolders`.
    pub(super) fn sync_hands_blackout_transitions(&mut self) {
        if self.editor.hands.just_turned_off {
            self.editor.hands.just_turned_off = false;
            self.live.blackout_holders.on_hands_off();
        }
        if self.editor.hands.just_turned_on {
            self.editor.hands.just_turned_on = false;
            self.live.blackout_holders.on_hands_on();
        }
    }

    /// Processes camera events while teaching: still lets go of a camera-held Blackout when its
    /// sign or zone drops below `RELEASE_AT`.
    pub(super) fn release_blackout_while_teaching(&mut self, events: &[CamEvent], clock: f64) {
        let epoch = self.editor.sync_blackout_epoch();
        if self.live.blackout_holders.release_while_teaching(
            events,
            self.editor.project.blackout,
            epoch,
        ) == Some(false)
        {
            self.apply_blackout_patch(false, clock);
        }
    }

    /// Drives all Camera Learn mappings with blackout ownership, fader coercion, recording block,
    /// blackout opt-in, and `/camera/hands` block applied. Zones are never blocked by hands-off.
    pub(super) fn send_camera_patches_safe(
        &mut self,
        events: &[CamEvent],
        pressed: &[CamEvent],
        clock: f64,
    ) {
        let hands_on = self.editor.hands_enabled();
        let allow_hand_blackout = self.editor.project.camera.hand_signs_may_blackout;
        let epoch = self.editor.sync_blackout_epoch();

        let mappings = self.editor.project.camera.map.mappings.clone();
        let mut bound_blackout: Vec<CamKey> = Vec::new();
        for m in &mappings {
            if !is_blackout(&m.address) || m.effective_mode() != MidiMode::Switch {
                continue;
            }
            if matches!(m.key, CamKey::Gesture { .. }) && !(hands_on && allow_hand_blackout) {
                continue;
            }
            if !bound_blackout.contains(&m.key) {
                bound_blackout.push(m.key.clone());
            }
        }

        if let Some(next) = self.live.blackout_holders.update(
            &bound_blackout,
            events,
            self.editor.project.blackout,
            epoch,
        ) {
            self.apply_blackout_patch(next, clock);
            if next {
                self.live
                    .blackout_holders
                    .note_epoch(self.editor.blackout_epoch);
            }
        }

        let previous = self.live.previous.clone();
        for m in &mappings {
            let is_gesture = matches!(m.key, CamKey::Gesture { .. });
            if is_gesture && !hands_on {
                continue;
            }
            // Blackout switches (and faders coerced to switches) are owned by BlackoutHolders.
            if is_blackout(&m.address) && m.effective_mode() == MidiMode::Switch {
                continue;
            }
            let single = lumap_core::cammap::CamMap {
                mappings: vec![m.clone()],
            };
            for patch in single.patches(&previous, events, pressed) {
                let addr = patch.address.to_string();
                let addr = addr.as_str();
                if is_gesture && starts_a_recording(addr) {
                    self.editor.handle_control_as(
                        &patch,
                        lumap_core::recording_consent::RecordingAsker::HandSign,
                        clock,
                    );
                    self.editor.warn_hand_sign_record_once();
                    continue;
                }
                if is_gesture && is_blackout(addr) && !allow_hand_blackout {
                    continue;
                }
                if is_gesture && is_camera_hands(addr) && patch.value.as_bool() == Some(true) {
                    continue;
                }
                let asker = if is_gesture {
                    lumap_core::recording_consent::RecordingAsker::HandSign
                } else {
                    lumap_core::recording_consent::RecordingAsker::CameraMovement
                };
                self.editor.handle_control_as(&patch, asker, clock);
            }
        }
    }

    /// Sends non-blackout, non-master release patches when the camera stops, and lifts Blackout
    /// ONLY if a camera sign or zone was holding it (never a person-pressed Blackout or one kept
    /// when hands went off). Returns `true` when Blackout remains on because a held mapping was
    /// kept.
    pub(super) fn let_go_safe(&mut self, seen: &mut vision::Seen, clock: f64) -> bool {
        let _ = seen;
        if !self.editor.project.ambient.presence.enabled {
            let zones_active = !self.editor.project.camera.zones.is_empty();
            let _ = self.editor.feed_zone_frame(clock, zones_active, false);
        }
        self.sync_hands_blackout_transitions();
        let epoch = self.editor.sync_blackout_epoch();
        let lift_blackout = self
            .live
            .blackout_holders
            .on_camera_stop(self.editor.project.blackout, epoch);
        if lift_blackout {
            self.apply_blackout_patch(false, clock);
        }

        let nothing: Vec<CamEvent> = self
            .live
            .previous
            .iter()
            .map(|e| CamEvent {
                key: e.key.clone(),
                value: 0.0,
            })
            .collect();
        let previous = self.live.previous.clone();
        let mappings = self.editor.project.camera.map.mappings.clone();
        let had_blackout_mapping = mappings.iter().any(|m| {
            is_blackout(&m.address)
                && previous
                    .iter()
                    .any(|e| e.key == m.key && e.value >= RELEASE_AT)
        });
        let blackout_kept = self.editor.project.blackout && !lift_blackout && had_blackout_mapping;
        for m in &mappings {
            if is_blackout(&m.address) || is_master(&m.address) {
                continue;
            }
            let single = lumap_core::cammap::CamMap {
                mappings: vec![m.clone()],
            };
            for patch in single.patches(&previous, &nothing, &[]) {
                if matches!(m.key, CamKey::Gesture { .. }) {
                    let addr = patch.address.to_string();
                    let addr = addr.as_str();
                    if starts_a_recording(addr)
                        || (is_camera_hands(addr) && patch.value.as_bool() == Some(true))
                    {
                        continue;
                    }
                }
                let asker = if matches!(m.key, CamKey::Gesture { .. }) {
                    lumap_core::recording_consent::RecordingAsker::HandSign
                } else {
                    lumap_core::recording_consent::RecordingAsker::CameraMovement
                };
                self.editor.handle_control_as(&patch, asker, clock);
            }
        }
        self.live.previous = nothing;
        blackout_kept
    }

    fn apply_blackout_patch(&mut self, on: bool, clock: f64) {
        if let Ok(address) = ParamAddress::parse("/show/blackout") {
            let patch = ParamPatch {
                address,
                value: ParamValue::Bool(on),
            };
            self.editor.handle_control(&patch, clock);
        }
    }
}

/// Whether `address` is the show's Master level (`/show/master`).
fn is_master(address: &str) -> bool {
    ParamAddress::parse(address)
        .is_ok_and(|a| a.seg(0) == Some("show") && a.seg(1) == Some("master") && a.seg(2).is_none())
}

impl LumapApp {
    /// Ensures camera events read `self.signs` at `Instant::now()` cleanly.
    pub(super) fn camera_events_now(&mut self, seen: &vision::Seen) {
        self.camera_events_at(seen, Instant::now());
    }

    pub(super) fn camera_events_at(&mut self, seen: &vision::Seen, now: Instant) {
        self.sync_hands_blackout_transitions();
        let mut events: Vec<CamEvent> = seen
            .zones
            .iter()
            .map(|(id, v)| CamEvent {
                key: CamKey::Zone { zone: id.clone() },
                value: *v,
            })
            .collect();
        events.extend(self.signs(seen, now));
        let pressed = self.live.presses.tick(&events, &seen.staying);
        if self.editor.show_mode {
            self.editor.cam_learn = None;
        }
        let clock = self.editor.sources.time();
        if let Some(learn) = &mut self.editor.cam_learn {
            let picture = self.live.hands.picture(seen, now);
            if learn.hear(&pressed, picture) {
                self.editor.status = super::panels::steps::camera_learn::ASKS.into();
            }
            self.release_blackout_while_teaching(&events, clock);
            self.live.previous = events;
            return;
        }
        let zones_allowed = if self.editor.project.ambient.presence.enabled {
            true
        } else {
            let zones_active = !self.editor.project.camera.zones.is_empty();
            if !zones_active {
                true
            } else {
                self.editor
                    .feed_zone_frame(clock, true, true)
                    .allows_trigger()
            }
        };
        let mut pressed = pressed;
        if !zones_allowed {
            events.retain(|e| !matches!(e.key, CamKey::Zone { .. }));
            pressed.retain(|e| !matches!(e.key, CamKey::Zone { .. }));
        }
        let rule_pressed: Vec<CamEvent> = pressed
            .iter()
            .filter(|e| self.editor.hands_enabled() || !matches!(e.key, CamKey::Gesture { .. }))
            .filter(|e| zones_allowed || !matches!(e.key, CamKey::Zone { .. }))
            .cloned()
            .collect();
        self.editor.dispatch_camera_rules(&rule_pressed, clock);
        self.editor.note_room_levels(&events, clock);
        self.send_camera_patches_safe(&events, &pressed, clock);
        self.live.previous = events;
    }
}
