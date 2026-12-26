//! Gamepad HID/DS4 lightbar & rumble runtime (every controller's own light and buzz) and lab
//! check actions for [`LumapApp`].

use super::live_camera::surface_projector_box;
use super::panels::shell::Workspace;
use super::scan::beacon::BeaconScan;
use super::{panels, scan, LumapApp};
use lumap_core::haptics::RumblePulse;
use lumap_session::state::lamps::Lighting;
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
    /// check, close-up pass or put-back has control of the wall and camera.
    pub(crate) fn optical_scan_active(&self) -> bool {
        self.scan_running()
            || self.live.align.busy()
            || self.live.sight.busy()
            || self.live.beacon.is_some()
            || self.live.auto_placed.is_some()
            || self.live.spot_test.is_some()
            || self.live.follow_run.is_some()
            || self.editor.scan_pattern.is_some()
            || self.lab.checking_the_wall()
            || self.live.put_back.under_way()
    }

    /// Immediately puts every controller's light bar out so no glow can pollute a scan.
    pub(crate) fn extinguish_controller_lightbar(&mut self) {
        self.hold_lamp([0, 0, 0], "Scan dark");
        self.light_pads(&Lighting::Dark, true, Instant::now());
    }

    /// The room's lamp shows `rgb` because of `owner`, whatever the show says.
    fn hold_lamp(&mut self, rgb: [u8; 3], owner: &'static str) {
        let game = &mut self.editor.game;
        game.active_lightbar = rgb;
        game.active_flash = (0, 0);
        game.lamp_owner = owner;
    }

    /// Tells every light bar that is to change what to show.
    fn light_pads(&mut self, lighting: &Lighting, urgent: bool, now: Instant) {
        // Worked out even with no hub: the wall, the simulator and the cards show it too.
        let told = self.editor.pad_lights(lighting, urgent, now);
        if let Some(hub) = &self.live.gamepad {
            for (link, (rgb, on, off)) in told {
                hub.set_lightbar_on(Some(link), rgb, on, off);
            }
        }
    }

    /// Gives the light bars back before lumap closes: a lamp being located, or put out for a
    /// scan, would otherwise stay as it is until it is switched off and on.
    pub(crate) fn leave_lights_on(&mut self) {
        if self.live.gamepad.is_none() || self.editor.project.blackout {
            return;
        }
        self.live.beacon = None;
        let light = self.editor.eval_lamp(self.editor.sources.time());
        self.light_pads(&Lighting::Room(light), true, Instant::now());
    }

    /// Resolves what every controller's light bar is for now and whether it must be told
    /// without delay, enforcing the lamp being located, the blackout, the optical-scan dark
    /// lock, the hold after locating and the scan reveal's sweep.
    pub(crate) fn resolve_lighting(&mut self, now: Instant) -> (Lighting, bool) {
        if let Some(over) = self.live.beacon.as_ref().map(BeaconScan::lighting) {
            let lit = matches!(&over, Lighting::Only(_, (rgb, _, _)) if *rgb != [0, 0, 0]);
            let rgb = if lit { [255, 255, 255] } else { [0, 0, 0] };
            self.hold_lamp(rgb, "Locating controller");
            self.editor.game.pending_lightbar = None;
            return (over, true);
        }
        if self.editor.project.blackout {
            self.hold_lamp([0, 0, 0], "Blackout");
            self.editor.game.pending_lightbar = None;
            return (Lighting::Dark, true);
        }
        if self.optical_scan_active() {
            self.hold_lamp([0, 0, 0], "Scan dark");
            self.editor.game.pending_lightbar = None;
            return (Lighting::Dark, true);
        }
        let sweep = self.sweep_lights(now);
        if let Some(first) = sweep.first() {
            let rgb = first.1;
            self.hold_lamp(rgb, "Scan reveal");
            self.editor.game.pending_lightbar = None;
            return (Lighting::Sweep(sweep.into_iter().collect()), false);
        }
        if self.live.beacon_dark_hold {
            if self.editor.show_mode
                || self.editor.project.game.enabled
                || self.editor.builtin_game_active()
                || self.editor.game.pending_lightbar.is_some()
                || !self.panels.scan_sheet
            {
                self.live.beacon_dark_hold = false;
            } else {
                self.hold_lamp([0, 0, 0], "Scan dark");
                return (Lighting::Dark, true);
            }
        }
        let explicit = self.editor.game.pending_lightbar.take().is_some();
        let target = self.editor.eval_lamp(self.editor.sources.time());
        (Lighting::Room(target), explicit)
    }

    /// The colour a playing reveal's sweep gives each lamp it passes, by controller id.
    fn sweep_lights(&self, now: Instant) -> Vec<(String, [u8; 3])> {
        let Some((reveal, moment)) = self
            .editor
            .reveal
            .as_ref()
            .and_then(|r| Some((r, r.at(now)?)))
        else {
            return Vec::new();
        };
        self.editor
            .room_lamps()
            .into_iter()
            .filter_map(|lamp| {
                let place = lamp.place.as_ref()?;
                let x = scan::reveal::controller_reveal_x(place, reveal, &self.editor.scans)?;
                Some((lamp.id, scan::reveal::controller_lightbar(moment, x)))
            })
            .collect()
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
                || self.editor.light_match()
                    == Some(lumap_session::room_lights::MatchState::Matching)
                || self.editor.show_mode);
        let optical_or_reveal = self.optical_scan_active()
            || self.live.beacon.is_some()
            || self.live.beacon_dark_hold
            || self.editor.reveal.is_some();
        // A running game is played from any page, Design and Home too.
        let playing = cfg.enabled || self.editor.builtin_game_active();
        // A lamp is pointed at its place from any page, and an effect follows where one points.
        let placing = self.editor.game.pads.placing.is_some();
        let want = self.live.keep_awake
            && (!self.panels.home || playing || lamp_active || optical_or_reveal || placing)
            && (playing
                || placing
                || panels::steps::room::plays_round_lamps(&self.editor)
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
                || lumap_core::snow_dome::has_controller_shake_dome(&self.editor.project)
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
        if self
            .live
            .gamepad_closing
            .as_ref()
            .is_some_and(|t| !t.is_finished())
        {
            // The last helper is still saying goodbye to the controllers: not two at once.
            return self.editor.game.gamepad_state;
        }
        self.live.gamepad_closing = None;
        let freshly_started = self.live.gamepad.is_none();
        let hub = self
            .live
            .gamepad
            .get_or_insert_with(lumap_sources::live_input::gamepad::GamepadHub::start);
        let devices = hub.devices();
        let hints = hub.hints(&devices);
        self.editor.game.pads.spare_light = hub.spare_light(&devices);
        if freshly_started {
            self.editor.game.pads.forget_lights();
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
            self.editor.let_go_of_pads();
            self.editor.game.pending_rumble = None;
            self.editor.game.pads.live.hush();
            self.editor.game.pads.clip = None;
            self.live.gamepad_idle_since = Some(now);
            now
        };
        if now.saturating_duration_since(since) >= HUB_LINGER {
            // Its helper is given a moment to stop the motors: not on this thread.
            let hub = self.live.gamepad.take();
            self.live.gamepad_closing = std::thread::Builder::new()
                .name("lumap-pads-rest".into())
                .spawn(move || drop(hub))
                .ok();
            self.live.gamepad_idle_since = None;
            self.editor.game.pads.forget_lights();
        }
    }

    /// Sends pending rumble pulses immediately and throttles light bar writes to 20 Hz.
    pub(crate) fn flush_gamepad_rumble(&mut self) {
        self.flush_gamepad_rumble_at(Instant::now());
    }

    /// Sends pending rumble pulses immediately and throttles light bar writes to 20 Hz, each
    /// controller's on its own, at `now`.
    pub(crate) fn flush_gamepad_rumble_at(&mut self, now: Instant) {
        if self.live.gamepad.is_none() {
            return;
        }
        let suppressing_rumble = (self.editor.project.blackout || self.optical_scan_active())
            && self.live.beacon.is_none();
        let (lighting, immediate) = self.resolve_lighting(now);
        self.light_pads(&lighting, immediate, now);
        let Some(hub) = &self.live.gamepad else {
            return;
        };
        let player = self.editor.rumble_slots(&PadTarget::Player);
        let clip_to = self
            .editor
            .game
            .pads
            .clip
            .as_ref()
            .map(|c| c.target.clone());
        let clip_slots = clip_to.map_or_else(Vec::new, |to| self.editor.rumble_slots(&to));
        let pads = &mut self.editor.game.pads;
        if suppressing_rumble {
            hub.stop_rumble();
            self.editor.game.pending_rumble = None;
            self.editor.game.rumble_flash_until = None;
            self.editor.game.active_rumble_motors = (0.0, 0.0);
            pads.live.hush();
            pads.pending_identify = None;
            pads.clip = None;
        } else {
            if let Some(pulse) = self.editor.game.pending_rumble.take() {
                if pulse.is_stop() {
                    hub.stop_rumble();
                } else {
                    for slot in player {
                        send(hub, slot, pulse);
                    }
                }
            }
            for (slot, pulse) in pads.take_buzzes(now) {
                send(hub, Some(slot), pulse);
            }
            if let Some(id) = pads.pending_identify.take() {
                if let Some(slot) = pads.rumble_slot(&PadTarget::Id(id)) {
                    send(hub, Some(slot), RumblePulse::new(0.8, 0.8, IDENTIFY_MS));
                }
            }
            stream_clip(hub, pads, &clip_slots, now);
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
        if actions.put_back {
            self.ask_put_back(None);
        }
        if actions.realign {
            self.ask_realign();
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
            if self.settings.camera_off {
                self.settings.camera_off = false;
                self.settings.save();
            }
            self.lend_cameras();
        } else if actions.camera_busy_toggle {
            self.live.camera_busy = !self.live.camera_busy;
            self.settings.camera_off = self.live.camera_busy;
            self.settings.save();
            if self.live.camera_busy {
                self.live.camera_hold = None;
                self.live.camera_warm_until = None;
                if self.record.wants_camera() {
                    // A film of a camera that is off would only go on with its last picture.
                    self.editor.record_ask = Some(super::record::Ask::Stop);
                }
            }
            self.lend_cameras();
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
        if actions.proof_sheet {
            let _ = self.lab.submit(LabRequest::Proof {
                cues: lumap_control::lab::ProofCues::All,
                surfaces: Vec::new(),
            });
        }
        if let Some(fix) = &actions.proof_apply_fix {
            let _ = self.lab.submit(LabRequest::Act(vec![fix.clone()]));
        }
        if actions.proof_dismiss {
            self.live.last_proof = None;
        }
        if actions.ambient_lint_all {
            super::lab::lint::refresh_all_ambient(&mut self.editor);
        }
        if actions.light_scan_again || actions.light_stays {
            self.answer_light_notice(actions.light_stays);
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
            if let Some(alert) = self.live.moved_alert.take() {
                super::follow::ignore_alert(&mut self.editor, &alert);
            }
        }
        if actions.follow_refit {
            // The two-photo put-back, which keeps curved meshes; the flat slide of
            // `follow::refit_from_alert` is no longer offered here.
            self.put_back_from_alert();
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

/// Sends one rumble to the pad on `slot` (`None`: the hub's first).
fn send(hub: &lumap_sources::live_input::gamepad::GamepadHub, slot: Option<u8>, p: RumblePulse) {
    hub.rumble_on(slot, p.left, p.right, p.duration_ms, p.rate_hz);
}

/// Sends this frame's level of the clip being played to its pads (`slots`): when it changed, or every
/// [`CLIP_REFRESH`] (each command keeps the motors going for [`CLIP_STEP_MS`]); a stop once
/// the clip has ended.
fn stream_clip(
    hub: &lumap_sources::live_input::gamepad::GamepadHub,
    pads: &mut lumap_session::state::pads::PadRoster,
    slots: &[Option<u8>],
    now: Instant,
) {
    if pads.clip.is_none() {
        return;
    }
    if let Some((l, r)) = pads.clip_motors(now) {
        let due = pads.clip_sent.is_none_or(|(at, pl, pr)| {
            now.saturating_duration_since(at) >= CLIP_REFRESH
                || (pl - l).abs() > 0.02
                || (pr - r).abs() > 0.02
        });
        if due {
            for slot in slots {
                hub.rumble_on(*slot, l, r, CLIP_STEP_MS, 0.0);
            }
            pads.clip_sent = Some((now, l, r));
        }
    } else {
        for slot in slots {
            hub.rumble_on(*slot, 0.0, 0.0, 0, 0.0);
        }
        pads.clip_sent = None;
    }
}
