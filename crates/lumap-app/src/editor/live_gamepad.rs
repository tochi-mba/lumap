//! Gamepad HID/DS4 lightbar & rumble runtime and lab check actions for [`LumapApp`].

use super::live_camera::surface_projector_box;
use super::panels::shell::Workspace;
use super::{panels, scan, LumapApp};
use lumap_session::state::pads::{PadTarget, IDENTIFY_MS};
use std::time::{Duration, Instant};

/// How long the controller hub is kept after nothing needs it, so moving between steps does
/// not restart (and recompile) the Windows helper each time.
pub(crate) const HUB_LINGER: Duration = Duration::from_mins(2);
/// How long each streamed clip command keeps the motors going (refreshed every frame).
const CLIP_STEP_MS: u32 = 120;
/// How often an unchanged clip level is sent again.
const CLIP_REFRESH: Duration = Duration::from_millis(50);

impl LumapApp {
    /// True whenever an optical camera/projector scan, alignment check, beacon locator, glare
    /// check, or close-up pass has control of the wall and camera.
    pub(crate) fn optical_scan_active(&self) -> bool {
        self.scan_running()
            || self.live.align.busy()
            || self.live.beacon.is_some()
            || self.live.auto_placed.is_some()
            || self.editor.scan_pattern.is_some()
            || self.lab.checking_the_wall()
    }

    /// Immediately extinguishes the controller lightbar so no controller glow can pollute a scan.
    pub(crate) fn extinguish_controller_lightbar(&mut self) {
        self.editor.game.active_lightbar = [0, 0, 0];
        self.editor.game.active_flash = (0, 0);
        self.editor.game.lamp_owner = "Scan dark";
        self.editor.game.pending_lightbar = None;
        if let Some(hub) = &self.live.gamepad {
            if self.editor.game.last_sent_lightbar != Some(([0, 0, 0], 0, 0)) {
                hub.set_lightbar([0, 0, 0], 0, 0);
                self.editor.game.last_sent_lightbar = Some(([0, 0, 0], 0, 0));
                self.editor.game.last_lightbar_sent_at = Some(Instant::now());
            }
        }
    }

    /// Resolves `(target_rgb, flash_on, flash_off)` and whether to push immediately over HID,
    /// enforcing the optical-scan dark lock, post-beacon dark hold, and scan reveal sweep sync.
    pub(crate) fn resolve_lightbar_target(&mut self, now: Instant) -> (([u8; 3], u8, u8), bool) {
        if let Some(over) = self
            .live
            .beacon
            .as_ref()
            .and_then(scan::beacon::BeaconScan::lightbar_override)
        {
            self.editor.game.active_lightbar = over.0;
            self.editor.game.active_flash = (over.1, over.2);
            self.editor.game.lamp_owner = "Locating controller";
            self.editor.game.pending_lightbar = None;
            return (over, true);
        }
        if self.editor.project.blackout {
            self.editor.game.active_lightbar = [0, 0, 0];
            self.editor.game.active_flash = (0, 0);
            self.editor.game.lamp_owner = "Blackout";
            self.editor.game.pending_lightbar = None;
            return (([0, 0, 0], 0, 0), true);
        }
        if self.optical_scan_active() {
            self.editor.game.active_lightbar = [0, 0, 0];
            self.editor.game.active_flash = (0, 0);
            self.editor.game.lamp_owner = "Scan dark";
            self.editor.game.pending_lightbar = None;
            return (([0, 0, 0], 0, 0), true);
        }
        let reveal_rgb = self.editor.reveal.as_ref().and_then(|r| {
            let moment = r.at(now)?;
            let cx = self
                .editor
                .project
                .game
                .controller_location
                .as_ref()
                .and_then(|loc| scan::reveal::controller_reveal_x(loc, r, &self.editor.scans))?;
            Some(scan::reveal::controller_lightbar(moment, cx))
        });
        if let Some(rgb) = reveal_rgb {
            self.editor.game.active_lightbar = rgb;
            self.editor.game.active_flash = (0, 0);
            self.editor.game.lamp_owner = "Scan reveal";
            self.editor.game.pending_lightbar = None;
            let was_dark =
                self.editor.game.last_sent_lightbar.map(|(c, _, _)| c) == Some([0, 0, 0]);
            let is_dark = rgb == [0, 0, 0];
            return ((rgb, 0, 0), was_dark != is_dark);
        }
        if self.live.beacon_dark_hold {
            if self.editor.show_mode
                || self.editor.project.game.enabled
                || self.editor.builtin_game_active()
                || self.editor.game.pending_lightbar.is_some()
                || (self.panels.workspace != Workspace::Rig && !self.panels.scan_sheet)
            {
                self.live.beacon_dark_hold = false;
            } else {
                self.editor.game.active_lightbar = [0, 0, 0];
                self.editor.game.active_flash = (0, 0);
                self.editor.game.lamp_owner = "Scan dark";
                return (([0, 0, 0], 0, 0), true);
            }
        }
        let explicit = self.editor.game.pending_lightbar.take().is_some();
        let target = self.editor.eval_lamp(self.editor.sources.time());
        (target, explicit)
    }

    /// Keeps the `DS4Windows` / `XInput` controller hub running whenever Game Mode, Ambient/Interactive/Perform,
    /// optical scan/reveal sync, or the Room Lamp is active, flushes rumble + 20 Hz throttled
    /// lightbar updates, and returns live controller state.
    pub(crate) fn sync_gamepad(&mut self) -> lumap_sources::live_input::gamepad::GamepadState {
        let cfg = &self.editor.project.game;
        let lamp_active = cfg.lightbar.lamp_mode != lumap_core::game::LampMode::Off
            && (cfg.lightbar.lamp_mode != lumap_core::game::LampMode::FollowShow
                || cfg.lightbar.ambient_lamp != lumap_core::game::AmbientLampMode::Off
                || cfg.lightbar.effect != lumap_core::game::LampEffect::Solid
                || self.editor.show_mode);
        let optical_or_reveal = self.optical_scan_active()
            || self.live.beacon.is_some()
            || self.live.beacon_dark_hold
            || self.editor.reveal.is_some();
        let want = self.live.keep_awake
            && (!self.panels.home || cfg.enabled || lamp_active || optical_or_reveal)
            && (cfg.enabled
                || matches!(
                    self.panels.workspace,
                    Workspace::Rig
                        | Workspace::Ambient
                        | Workspace::Interactive
                        | Workspace::Perform
                )
                || optical_or_reveal
                || self.lab.has_server()
                || self.editor.rules_need_gamepad()
                || lamp_active);
        if !want {
            self.idle_gamepad(Instant::now());
            let remote = self.editor.remote_pad();
            self.editor.tick_rule_edges(
                self.editor.sources.time(),
                remote.buttons.0,
                remote.connected,
            );
            return self.editor.game.gamepad_state;
        }
        self.live.gamepad_idle_since = None;
        let freshly_started = self.live.gamepad.is_none();
        let hub = self
            .live
            .gamepad
            .get_or_insert_with(lumap_sources::live_input::gamepad::GamepadHub::start);
        let devices = hub.devices();
        let hints = hub.hints(&devices);
        if freshly_started {
            self.editor.game.last_sent_lightbar = None;
        }
        let pad = self.editor.set_pads(&devices);
        self.editor.game.pads.hints = hints;
        let remote = self.editor.remote_pad();
        self.editor.tick_rule_edges(
            self.editor.sources.time(),
            remote.buttons.0,
            remote.connected,
        );
        self.flush_gamepad_rumble();
        pad
    }

    /// Nothing needs the hub this frame: stop its rumble once, keep it for [`HUB_LINGER`],
    /// then drop it.
    fn idle_gamepad(&mut self, now: Instant) {
        let Some(hub) = &self.live.gamepad else {
            self.live.gamepad_idle_since = None;
            return;
        };
        let since = if let Some(since) = self.live.gamepad_idle_since {
            since
        } else {
            hub.stop_rumble();
            self.editor.game.pending_rumble = None;
            self.editor.game.pads.pending_room_rumble = None;
            self.editor.game.pads.clip = None;
            self.live.gamepad_idle_since = Some(now);
            now
        };
        if now.saturating_duration_since(since) >= HUB_LINGER {
            self.live.gamepad = None;
            self.live.gamepad_idle_since = None;
            self.editor.game.last_sent_lightbar = None;
            self.editor.game.last_lightbar_sent_at = None;
        }
    }

    /// Sends pending rumble pulses immediately and throttles Room Lamp HID writes to 20 Hz.
    pub(crate) fn flush_gamepad_rumble(&mut self) {
        self.flush_gamepad_rumble_at(Instant::now());
    }

    /// Sends pending rumble pulses immediately and throttles Room Lamp HID writes to 20 Hz at `now`.
    pub(crate) fn flush_gamepad_rumble_at(&mut self, now: Instant) {
        if self.live.gamepad.is_none() {
            return;
        }
        let suppressing_rumble = (self.editor.project.blackout || self.optical_scan_active())
            && self.live.beacon.is_none();
        let (target, immediate) = self.resolve_lightbar_target(now);
        let Some(hub) = &self.live.gamepad else {
            return;
        };
        let pads = &mut self.editor.game.pads;
        if suppressing_rumble {
            hub.stop_rumble();
            self.editor.game.pending_rumble = None;
            self.editor.game.rumble_flash_until = None;
            self.editor.game.active_rumble_motors = (0.0, 0.0);
            pads.pending_room_rumble = None;
            pads.pending_identify = None;
            pads.clip = None;
        } else {
            if let Some(pulse) = self.editor.game.pending_rumble.take() {
                if pulse.is_stop() {
                    hub.stop_rumble();
                } else {
                    hub.rumble_on(
                        pads.rumble_slot(&PadTarget::Player),
                        pulse.left,
                        pulse.right,
                        pulse.duration_ms,
                        pulse.rate_hz,
                    );
                }
            }
            if let Some(p) = pads.pending_room_rumble.take() {
                let slot = pads.rumble_slot(&PadTarget::Room);
                hub.rumble_on(slot, p.left, p.right, p.duration_ms, p.rate_hz);
            }
            if let Some(id) = pads.pending_identify.take() {
                let slot = pads.rumble_slot(&PadTarget::Id(id));
                hub.rumble_on(slot, 0.8, 0.8, IDENTIFY_MS, 0.0);
            }
            stream_clip(hub, pads, now);
        }
        if self.editor.game.last_sent_lightbar != Some(target) {
            let due =
                self.editor.game.last_lightbar_sent_at.is_none_or(|at| {
                    now.saturating_duration_since(at) >= Duration::from_millis(50)
                });
            if immediate || due {
                // The room pad's own light bar, when it is a Sony pad lumap reads directly.
                let room = self.editor.game.pads.rumble_slot(&PadTarget::Room);
                hub.set_lightbar_on(room, target.0, target.1, target.2);
                self.editor.game.last_sent_lightbar = Some(target);
                self.editor.game.last_lightbar_sent_at = Some(now);
            }
        }
    }

    /// Runs GUI lab-check / camera-hold / closeup / outline actions.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn run_lab_check_actions(&mut self, actions: &panels::Actions, now: Instant) {
        use lumap_control::lab::LabRequest;
        if let Some(proj) = &actions.check_placed_one {
            if !self.live.auto_placed_queue.contains(proj) {
                self.live.auto_placed_queue.push_back(proj.clone());
            }
        }
        if actions.camera_release_hold {
            self.live.camera_hold = None;
        } else if actions.camera_hold_toggle {
            if self.live.camera_hold.is_some() {
                self.live.camera_hold = None;
            } else if self.live.camera_busy {
                self.editor.status = "The camera is busy until it is released.".into();
            } else {
                self.hold_camera(now, super::lab::rig::LONGEST_HOLD);
            }
        }
        if actions.camera_release_busy {
            self.live.camera_busy = false;
        } else if actions.camera_busy_toggle {
            self.live.camera_busy = !self.live.camera_busy;
            if self.live.camera_busy {
                self.live.camera_hold = None;
                self.live.camera_warm_until = None;
                self.camera.close();
            }
        }
        if let Some((sid, slow)) = &actions.closeup_surface {
            if let Some((proj, area)) = surface_projector_box(&self.editor, sid) {
                let _ = self.lab.submit(LabRequest::Closeup {
                    projector: proj,
                    area,
                    levels: None,
                    finest: None,
                    slow: *slow,
                });
            }
        }
        if let Some(proj) = &actions.glare_check {
            let _ = self.lab.submit(LabRequest::GlareCheck {
                projector: proj.clone(),
                white_field: false,
            });
        }
        if let Some(sid) = &actions.glare_dim {
            super::lab::glare::dim_glare_surface(&mut self.editor, sid);
        }
        if let Some((proj, sid, norm_rect)) = &actions.glare_mask {
            super::lab::glare::mask_glare_spot(&mut self.editor, proj, sid.as_deref(), *norm_rect);
        }
        if actions.ambient_lint_all {
            super::lab::lint::refresh_all_ambient(&mut self.editor);
        }
        if actions.follow_open_wizard {
            if let Some(a) = &mut self.live.moved_alert {
                a.wizard_open = true;
            }
        }
        if actions.follow_close_wizard {
            if let Some(a) = &mut self.live.moved_alert {
                a.wizard_open = false;
            }
        }
        if actions.follow_ignore {
            self.live.moved_alert = None;
        }
        if actions.follow_refit {
            if let Some(alert) = self.live.moved_alert.take() {
                super::follow::refit_from_alert(&mut self.editor, &alert);
            }
        }
        if actions.follow_apply_redesign {
            if let Some(alert) = self.live.moved_alert.take() {
                super::follow::apply_redesign(&mut self.editor, &alert);
            }
        }
        if actions.follow_hand_to_lab {
            if let Some(alert) = &mut self.live.moved_alert {
                alert.wizard_open = false;
                self.editor.status = format!(
                    "Lab redesign ready for {} ({:.0} px slide)",
                    alert.projector, alert.px
                );
            }
        }
    }
}

/// Sends this frame's level of the clip being played to its pad: when it changed, or every
/// [`CLIP_REFRESH`] (each command keeps the motors going for [`CLIP_STEP_MS`]); a stop once
/// the clip has ended.
fn stream_clip(
    hub: &lumap_sources::live_input::gamepad::GamepadHub,
    pads: &mut lumap_session::state::pads::PadRoster,
    now: Instant,
) {
    let Some(target) = pads.clip.as_ref().map(|c| c.target.clone()) else {
        return;
    };
    let slot = pads.rumble_slot(&target);
    if let Some((l, r)) = pads.clip_motors(now) {
        let due = pads.clip_sent.is_none_or(|(at, pl, pr)| {
            now.saturating_duration_since(at) >= CLIP_REFRESH
                || (pl - l).abs() > 0.02
                || (pr - r).abs() > 0.02
        });
        if due {
            hub.rumble_on(slot, l, r, CLIP_STEP_MS, 0.0);
            pads.clip_sent = Some((now, l, r));
        }
    } else {
        hub.rumble_on(slot, 0.0, 0.0, 0, 0.0);
        pads.clip_sent = None;
    }
}
