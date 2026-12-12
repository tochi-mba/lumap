//! Game Mode vision streaming, camera learn events, and hand pinch manipulation.

use super::panels::shell::Step;
use super::scan::{self, Kind, ScanSession};
use super::vision::{self, ShadowInput};
use super::{panels, LumapApp};
use eframe::egui;
use lumap_core::cammap::{CamEvent, CamKey, Gesture};
use lumap_core::geom::Vec2;
use lumap_core::midimap::MidiMode;
use lumap_core::project::SourceKind;
use lumap_core::warp::WarpKind;
use lumap_sources::live_input::awake::Awake;
use lumap_vision::Gray;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SHADOW_EVERY: Duration = Duration::from_millis(150);
const GRAB: f64 = 0.04;

impl LumapApp {
    /// Ensures the UDP OSC sender for Game Mode is open when enabled and configured.
    fn ensure_game_osc(&mut self, require_vision_stream: bool) -> bool {
        let game = &self.editor.project.game;
        if !game.enabled || game.osc_port == 0 || (require_vision_stream && !game.stream_vision) {
            return false;
        }
        let host = game.osc_host.clone();
        let port = game.osc_port;
        let needs_new = self
            .live
            .game_osc
            .as_ref()
            .is_none_or(|(h, p, _)| *h != host || *p != port);
        if needs_new {
            match lumap_control::feedback::OscFeedback::new((host.as_str(), port)) {
                Ok(fb) => self.live.game_osc = Some((host, port, fb)),
                Err(e) => {
                    log::debug!("game OSC {host}:{port}: {e}");
                    self.live.game_osc = None;
                    return false;
                }
            }
        }
        self.live.game_osc.is_some()
    }

    /// Sends any queued Phone Remote Gamepad inputs over UDP OSC to an external game.
    pub(super) fn flush_phone_gamepad_osc(&mut self) {
        let pending = std::mem::take(&mut self.editor.game.pending_game_osc);
        if pending.is_empty() || !self.ensure_game_osc(false) {
            return;
        }
        if let Some((_, _, sender)) = &self.live.game_osc {
            for (addr, args) in pending {
                sender.send_floats(&addr, &args);
                self.editor.game.osc_sent += 1;
            }
        }
    }

    /// Streams camera zones, light spots, and hand tips over UDP OSC to the active game,
    /// and feeds pointer X to the built-in Room Breaker game when active.
    pub(super) fn stream_game_vision(&mut self, seen: &vision::Seen) {
        let (w, h) = (f64::from(seen.size.0), f64::from(seen.size.1));
        if self.editor.builtin_game_active() && w > 0.0 {
            if let Some(hand) = seen.hands.first() {
                self.editor.game.pointer_x =
                    Some((lumap_vision::gestures::pinch_point(hand).x / w) as f32);
            } else if self.editor.project.game.stream_vision {
                if let Some((pos, _)) = seen.spot {
                    let nx = (pos.x / w) as f32;
                    let moved = self
                        .editor
                        .game
                        .last_camera_pointer_x
                        .is_none_or(|prev| (nx - prev).abs() > 0.015);
                    if moved {
                        self.editor.game.last_camera_pointer_x = Some(nx);
                        self.editor.game.pointer_x = Some(nx);
                    }
                }
            }
        }
        if !self.ensure_game_osc(true) {
            return;
        }
        let Some((_, _, sender)) = &self.live.game_osc else {
            return;
        };
        for (id, value) in &seen.zones {
            sender.send_floats(&format!("/lumap/zone/{id}"), &[*value as f32]);
            self.editor.game.osc_sent += 1;
        }
        if w > 0.0 && h > 0.0 {
            if let Some((pos, strength)) = seen.spot {
                sender.send_floats(
                    "/lumap/point/0",
                    &[(pos.x / w) as f32, (pos.y / h) as f32, strength as f32],
                );
                self.editor.game.osc_sent += 1;
            }
            if let Some(hand) = seen.hands.first() {
                let tip = lumap_vision::gestures::pinch_point(hand);
                let pinching = seen
                    .gestures
                    .iter()
                    .any(|g| g.gesture == Gesture::Pinch && g.value >= 0.5);
                sender.send_floats(
                    "/lumap/hand/0",
                    &[
                        (tip.x / w) as f32,
                        (tip.y / h) as f32,
                        if pinching { 1.0 } else { 0.0 },
                    ],
                );
                self.editor.game.osc_sent += 1;
            }
        }
    }

    /// What each projector with a shadow effect shows now, as its camera should see it.
    pub(super) fn shadow_inputs(&mut self, now: Instant) -> Vec<ShadowInput> {
        let mut out = Vec::new();
        for projector in self.room.shadow_projectors() {
            let Some(scan) = self.editor.scans.get(&projector) else {
                continue;
            };
            let fresh = self
                .live
                .shadows
                .get(&projector)
                .is_some_and(|(t, _)| now.duration_since(*t) < SHADOW_EVERY);
            if !fresh {
                let projected = super::scene_for(&mut self.editor, &projector)
                    .map(|scene| lumap_render::software::render_at(&scene, 160, 90))
                    .map_or_else(
                        || Gray::new(160, 90),
                        |img| {
                            Gray::from_rgba(&lumap_vision::Rgba {
                                width: img.width(),
                                height: img.height(),
                                data: img.into_raw(),
                            })
                        },
                    );
                let input = ShadowInput {
                    projector: projector.clone(),
                    white: Arc::new(scan.white.clone()),
                    black: Arc::new(scan.black.clone()),
                    projected: Arc::new(in_camera(&scan.corr, &projected)),
                };
                self.live.shadows.insert(projector.clone(), (now, input));
            }
            if let Some((_, input)) = self.live.shadows.get(&projector) {
                out.push(input.clone());
            }
        }
        out
    }

    /// Zones and gestures: learn the next one when asked, otherwise send what changed.
    pub(super) fn camera_events(&mut self, seen: &vision::Seen) {
        let mut events: Vec<CamEvent> = seen
            .zones
            .iter()
            .map(|(id, v)| CamEvent {
                key: CamKey::Zone { zone: id.clone() },
                value: *v,
            })
            .collect();
        events.extend(seen.gestures.iter().map(|g| CamEvent {
            key: CamKey::Gesture { gesture: g.gesture },
            value: g.value,
        }));
        if let Some((address, mode)) = self.editor.cam_learn.clone() {
            if let Some(e) = events.iter().find(|e| e.value >= 0.5) {
                let key = e.key.clone();
                let label = key.label();
                self.editor
                    .edit(move |p| p.camera.map.learn(key, &address, mode));
                self.editor.status = format!("Learned: {label}");
                self.editor.cam_learn = None;
            }
            self.live.previous = events;
            return;
        }
        let map = self.editor.project.camera.map.clone();
        let clock = self.editor.sources.time();
        let cam_edges = map.edges(&self.live.previous, &events);
        self.editor.dispatch_camera_rules(&cam_edges, clock);
        for e in cam_edges {
            for patch in map.translate(&e) {
                self.editor.handle_control(&patch, clock);
            }
        }
        // A fist clears hand-drawn paint.
        let was_fist = self.live.previous.iter().any(|e| {
            e.key
                == CamKey::Gesture {
                    gesture: Gesture::Fist,
                }
                && e.value >= 0.5
        });
        let fist = events.iter().any(|e| {
            e.key
                == CamKey::Gesture {
                    gesture: Gesture::Fist,
                }
                && e.value >= 0.5
        });
        if fist && !was_fist {
            for s in &self.editor.project.sources {
                if matches!(
                    s.kind,
                    SourceKind::Paint {
                        input: lumap_core::project::PaintInput::Hand,
                        ..
                    }
                ) {
                    super::room::clear_paint(&s.id);
                }
            }
        }
        self.live.previous = events;
    }

    /// Where the hand points on each scanned projector, and grabbing corners with a pinch.
    pub(super) fn hand_cursor(&mut self, seen: &vision::Seen) {
        self.editor.hand_cursor.clear();
        let Some(hand) = seen.hands.first() else {
            self.release_grab();
            return;
        };
        let pinching = seen
            .gestures
            .iter()
            .any(|g| g.gesture == Gesture::Pinch && g.value >= 0.5);
        let tip = lumap_vision::gestures::pinch_point(hand);
        let vision_cam = self.vision.as_ref().map(|v| v.camera().to_string());
        let mut on: Option<(String, Vec2)> = None;
        for scan in self.editor.scans.ready() {
            if let Some(n) =
                super::room::map_hand_to_projector(&scan, tip, seen.size, vision_cam.as_deref())
            {
                self.editor
                    .hand_cursor
                    .insert(scan.projector.clone(), (n, pinching));
                on = Some((scan.projector.clone(), n));
            }
        }
        if !(self.canvas.hands_map && self.editor.edit_on_wall && !self.editor.show_mode) {
            return;
        }
        let Some((projector, n)) = on else {
            self.release_grab();
            return;
        };
        if !pinching {
            self.release_grab();
            return;
        }
        if self.live.grab.is_none() {
            self.live.grab = nearest_corner(&self.editor, &projector, n);
        }
        if let Some((sid, corner)) = self.live.grab.clone() {
            let warp = self.editor.project.surface(&sid).map(|s| s.warp.clone());
            if let Some(WarpKind::Quad(mut q)) = warp {
                q.set_corner(corner, n);
                self.editor.set_warp(&sid, WarpKind::Quad(q));
            }
        }
    }

    fn release_grab(&mut self) {
        if self.live.grab.take().is_some() {
            self.editor.commit();
        }
    }

    /// Attaches the HTTP lab server if requested by `--lab` and ticks `LabCore` each frame.
    pub(crate) fn tick_lab(&mut self, ctx: &egui::Context, now: Instant) {
        if !self.lab.has_server() {
            if let Some(port) = self.lab_port.take() {
                match self.lab.attach_server(ctx, port) {
                    Ok(url) => self.editor.status = format!("Lab on {url}"),
                    Err(e) => self.panels.error = Some(format!("The lab could not start: {e}")),
                }
            }
        }
        let mut lab = std::mem::take(&mut self.lab);
        lab.tick(self, ctx, now);
        self.lab = lab;
    }

    /// Carries out what the panels asked of the scan: start one, or play its reveal again.
    pub(crate) fn run_scan_action(&mut self, actions: &panels::Actions, now: Instant) {
        if actions.scan_reveal {
            self.start_reveal(now);
        }
        if actions.check_placed {
            self.queue_placed_check(true);
        }
        if let Some((dx, dy)) = actions.follow_camera {
            self.follow_camera(dx, dy);
        }
        if let Some(ask) = actions.align.clone() {
            self.align_ask(ask, now);
        }
        if actions.closer_skip {
            self.live.closer.skip();
        }
        if let Some(on) = actions.scan_closeups {
            self.settings.scan_closeups = on;
            self.settings.save();
        }
        if let Some(id) = &actions.scan_closer {
            let target = scan::closer::Target::Surface(id.clone());
            if let Err(e) = self.scan_closer(&target, now) {
                self.panels.error = Some(e);
            }
        }
        if let Some(start) = actions.locate_controller {
            if start {
                if self.optical_scan_active() {
                    self.live.pending_controller_scan = true;
                    self.editor.status =
                        "Will locate controller right after the scan finishes.".into();
                } else {
                    self.live.beacon_dark_hold = false;
                    self.live.beacon = Some(scan::beacon::BeaconScan::start(now));
                }
            } else {
                self.live.beacon = None;
                self.live.reveal_after_beacon = false;
                self.editor.game.beacon_view = None;
                self.live.beacon_dark_hold = true;
                self.extinguish_controller_lightbar();
            }
        }
        let Some((kind, projector)) = actions.scan.clone() else {
            return;
        };
        self.live.careful = self.panels.scan_careful || actions.scan_careful;
        if let Err(e) = self.start_scan(kind, projector.as_deref(), now) {
            self.panels.error = Some(e);
        } else if kind != Kind::Drift
            && self.panels.locate_after_scan
            && self.editor.game.gamepad_state.connected
        {
            self.live.pending_controller_scan = true;
        }
    }

    /// The scan in progress or just finished.
    pub(crate) fn scan_session(&self) -> Option<&ScanSession> {
        self.scan.as_ref()
    }

    /// Stops a running scan.
    pub(crate) fn cancel_scan(&mut self) {
        if let Some(s) = &mut self.scan {
            s.cancel(&mut self.editor);
        }
    }

    /// Closes the scan sheet and forgets the finished session.
    pub(crate) fn close_scan(&mut self) {
        if self.scan.as_ref().is_none_or(ScanSession::finished) {
            self.scan = None;
        }
        self.panels.scan_sheet = false;
    }

    /// Puts measured blend widths from the scans on every overlapping projector.
    pub(crate) fn use_measured_blends(&mut self) -> usize {
        let scans = self.editor.scans.ready();
        if scans.len() < 2 {
            return 0;
        }
        let maps: Vec<lumap_vision::correspondence::ProjectorMap> =
            scans.iter().map(|s| s.map.clone()).collect();
        let (cw, ch) = (scans[0].corr.cam_w, scans[0].corr.cam_h);
        let overlaps = lumap_vision::overlap::blend_widths(&maps, cw, ch);
        let edits: Vec<(String, lumap_vision::correspondence::Edge, f64)> = overlaps
            .iter()
            .filter_map(|o| {
                scans
                    .get(o.projector)
                    .map(|s| (s.projector.clone(), o.edge, o.width))
            })
            .collect();
        let n = edits.len();
        self.editor.edit(move |p| {
            for (id, edge, width) in &edits {
                if let Some(out) = p.output_mut(id) {
                    let b = &mut out.blend;
                    let w = width.clamp(0.0, 0.5);
                    match edge {
                        lumap_vision::correspondence::Edge::Left => b.left.width = w,
                        lumap_vision::correspondence::Edge::Right => b.right.width = w,
                        lumap_vision::correspondence::Edge::Top => b.top.width = w,
                        lumap_vision::correspondence::Edge::Bottom => b.bottom.width = w,
                    }
                }
            }
        });
        n
    }

    /// The step the scan sheet sends people to when they want to see what was found.
    pub(crate) fn review_found(&mut self) {
        self.panels.step = panels::shell::Step::Map;
        self.canvas.wall_photo = true;
        self.canvas.show_found = true;
        self.close_scan();
    }

    /// Prompts for a folder and exports the Game Mode Stage Kit there.
    pub(crate) fn export_stage_kit_dialog(&mut self) {
        if let Some(dir) = self.panels.dialogs.pick_folder() {
            if let Err(e) = self.editor.export_stage_kit(&dir) {
                self.panels.error = Some(e.to_string());
            }
        }
    }

    /// Prompts for a folder and exports the `lumap.companion.v1` SDK bundle there.
    pub(crate) fn export_companion_sdk_dialog(&mut self) {
        if let Some(dir) = self.panels.dialogs.pick_folder() {
            if let Err(e) = self.editor.export_companion_sdk(&dir) {
                self.panels.error = Some(e.to_string());
            }
        }
    }

    /// Prompts for an image file and sets it as the AI Companion's uploaded face.
    pub(crate) fn pick_companion_avatar_dialog(&mut self) {
        if let Some(path) = self.panels.dialogs.pick_media().into_iter().next() {
            self.editor.apply_companion_command(
                lumap_core::companion::CompanionCommand::SetAvatar(path.display().to_string()),
            );
        }
    }

    /// True whenever an optical camera/projector scan is actively projecting stripes or checking
    /// alignment.
    pub(crate) fn optical_scan_active(&self) -> bool {
        self.scan_running()
            || self.live.align.busy()
            || self.live.auto_placed.is_some()
            || self.editor.scan_pattern.is_some()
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
                || (self.panels.step != Step::Setup && !self.panels.scan_sheet)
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

    /// Keeps the `DS4Windows` / `XInput` controller hub running whenever Game Mode, Step 4 (Show),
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
                || self.panels.step == panels::shell::Step::Show
                || self.panels.step == panels::shell::Step::Setup
                || optical_or_reveal
                || self.lab.has_server()
                || self.editor.rules_need_gamepad()
                || lamp_active);
        if !want {
            if let Some(hub) = self.live.gamepad.take() {
                hub.stop_rumble();
                self.editor.game.pending_rumble = None;
                self.editor.game.last_sent_lightbar = None;
                self.editor.game.last_lightbar_sent_at = None;
            }
            let pad = self.editor.game.gamepad_state;
            self.editor
                .tick_rule_edges(self.editor.sources.time(), pad.buttons.0, pad.connected);
            return pad;
        }
        let freshly_started = self.live.gamepad.is_none();
        let _ = self
            .live
            .gamepad
            .get_or_insert_with(lumap_sources::live_input::gamepad::GamepadHub::start);
        if freshly_started {
            self.editor.game.last_sent_lightbar = None;
        }
        let pad = self
            .live
            .gamepad
            .as_ref()
            .map_or(self.editor.game.gamepad_state, |hub| hub.state());
        self.editor.game.gamepad_state = pad;
        self.editor
            .tick_rule_edges(self.editor.sources.time(), pad.buttons.0, pad.connected);
        self.flush_gamepad_rumble();
        pad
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
        if suppressing_rumble {
            hub.stop_rumble();
            self.editor.game.pending_rumble = None;
            self.editor.game.rumble_flash_until = None;
            self.editor.game.active_rumble_motors = (0.0, 0.0);
        } else if let Some(pulse) = self.editor.game.pending_rumble.take() {
            if pulse.is_stop() {
                hub.stop_rumble();
            } else {
                hub.rumble_modulated(pulse.left, pulse.right, pulse.duration_ms, pulse.rate_hz);
            }
        }
        if self.editor.game.last_sent_lightbar != Some(target) {
            let due =
                self.editor.game.last_lightbar_sent_at.is_none_or(|at| {
                    now.saturating_duration_since(at) >= Duration::from_millis(50)
                });
            if immediate || due {
                hub.set_lightbar(target.0, target.1, target.2);
                self.editor.game.last_sent_lightbar = Some(target);
                self.editor.game.last_lightbar_sent_at = Some(now);
            }
        }
    }

    /// Updates `editor.room_light` from dark camera photos or scan black frames and syncs
    /// [`lumap_sources::SourceSet::set_room_light`] for Ambient room-light adaptation.
    pub(crate) fn sync_ambient_room_light(&mut self, _now: Instant) {
        use lumap_sources::room_light::{LightAdaptation, LightSource, RoomLightReading};
        if self.editor.scan_pattern.is_none()
            && !self.live.camera_busy
            && (self.editor.project.blackout || self.editor.open_outputs.is_empty())
        {
            if let Some(f) = self.camera.current().and_then(|s| s.latest()) {
                if !super::lab::warm::cold(Some(&f)) {
                    self.editor.room_light = Some(RoomLightReading::from_black_frame(&f));
                }
            }
        }
        if self.editor.room_light.is_none() {
            if let Some(scan) = self.editor.scans.ready().into_iter().next() {
                let mut sum = 0u64;
                let step = (scan.black.data.len() / 256).max(1);
                let mut n = 0u64;
                for &v in scan.black.data.iter().step_by(step) {
                    sum += u64::from(v);
                    n += 1;
                }
                if n > 0 {
                    #[allow(clippy::cast_precision_loss)]
                    let luma = ((sum as f32 / n as f32) / 255.0).clamp(0.0, 1.0);
                    self.editor.room_light = Some(RoomLightReading {
                        luma,
                        source: LightSource::CameraBlack,
                    });
                }
            }
        }
        let adapt = self
            .editor
            .project
            .ambient
            .adapt_to_room_light
            .then_some(self.editor.room_light)
            .flatten()
            .map(|r| LightAdaptation::for_luma(r.luma));
        self.editor.sources.set_room_light(adapt);

        let room_colour = self
            .editor
            .scans
            .ready()
            .into_iter()
            .next()
            .and_then(|s| lumap_core::style_pack::RoomColour::from_rgba_slice(&s.photo.data));
        let scene_pack = self
            .editor
            .project
            .ambient
            .style_pack
            .map(|sp| lumap_core::style_pack::PackStyle::resolve(sp, room_colour));
        let mut overrides = std::collections::HashMap::new();
        for piece in &self.editor.project.ambient.pieces {
            if let Some(ov) = piece.style_pack {
                overrides.insert(
                    piece.source.clone(),
                    lumap_core::style_pack::PackStyle::resolve(ov, room_colour),
                );
            }
        }
        self.editor.sources.set_style_pack(scene_pack, overrides);
    }

    /// Runs GUI lab-check / test-pattern / camera-hold / closeup / outline actions.
    pub(crate) fn run_lab_check_actions(&mut self, actions: &panels::Actions, now: Instant) {
        use lumap_control::lab::LabRequest;
        if let Some(proj) = &actions.check_placed_one {
            if !self.live.auto_placed_queue.contains(proj) {
                self.live.auto_placed_queue.push_back(proj.clone());
            }
        }
        if let Some((proj, maybe_pat)) = &actions.test_pattern {
            if !self.editor.wall_can_be_borrowed() {
                self.panels.error = Some(
                    "A show is running: wait for it to end, or leave show mode, to put up a pattern."
                        .into(),
                );
            } else if let Some(out) = self.editor.project.output(proj).cloned() {
                if !self.editor.open_outputs.contains(proj) {
                    self.editor.open_outputs.push(proj.clone());
                }
                self.editor.scan_pattern = match maybe_pat {
                    Some(lumap_control::lab::Pattern::Clear) | None => None,
                    Some(pat) => super::lab::act::pattern_frame(pat, out.width, out.height)
                        .ok()
                        .map(|f| (proj.clone(), Arc::new(f))),
                };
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
        if let Some(sid) = &actions.outline_check_surface {
            if let Some((proj, points)) = surface_projector_outline(&self.editor, sid) {
                let _ = self.lab.submit(LabRequest::OutlineCheck {
                    projector: proj,
                    outlines: vec![points],
                    many: false,
                    step: "either".into(),
                    reach: None,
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

fn surface_projector_box(editor: &super::Editor, sid: &str) -> Option<(String, [u32; 4])> {
    let s = editor.project.surface(sid)?;
    let out = editor.project.output(&s.output)?;
    let pts: Vec<Vec2> = match &s.warp {
        WarpKind::Quad(q) => q.corners.to_vec(),
        WarpKind::Bezier(b) => b.control_points.clone(),
    };
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, 0.0_f64, 0.0_f64);
    for p in pts {
        let px = (p.x * f64::from(out.width)).clamp(0.0, f64::from(out.width));
        let py = (p.y * f64::from(out.height)).clamp(0.0, f64::from(out.height));
        x0 = x0.min(px);
        y0 = y0.min(py);
        x1 = x1.max(px);
        y1 = y1.max(py);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let left = (x0.floor() as u32).min(out.width.saturating_sub(16));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let top = (y0.floor() as u32).min(out.height.saturating_sub(16));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let right = x1.ceil() as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bottom = y1.ceil() as u32;
    Some((
        s.output.clone(),
        [
            left,
            top,
            right
                .saturating_sub(left)
                .max(16)
                .min(out.width.saturating_sub(left)),
            bottom
                .saturating_sub(top)
                .max(16)
                .min(out.height.saturating_sub(top)),
        ],
    ))
}

fn surface_projector_outline(editor: &super::Editor, sid: &str) -> Option<(String, Vec<[f64; 2]>)> {
    let s = editor.project.surface(sid)?;
    let out = editor.project.output(&s.output)?;
    let corners = match &s.warp {
        WarpKind::Quad(q) => q.corners.to_vec(),
        WarpKind::Bezier(b) => b.outer_quad().corners.to_vec(),
    };
    let pts = corners
        .into_iter()
        .map(|p| [p.x * f64::from(out.width), p.y * f64::from(out.height)])
        .collect();
    Some((s.output.clone(), pts))
}

/// The nearest quad corner of a surface on `projector` to `n` (normalised), within reach.
fn nearest_corner(editor: &super::Editor, projector: &str, n: Vec2) -> Option<(String, usize)> {
    let mut best: Option<(String, usize, f64)> = None;
    for s in editor.project.surfaces_for_output(projector) {
        if editor.is_locked(&s.id) {
            continue;
        }
        if let WarpKind::Quad(q) = &s.warp {
            for (i, c) in q.corners.iter().enumerate() {
                let d = c.distance(n);
                if d < GRAB && best.as_ref().is_none_or(|b| d < b.2) {
                    best = Some((s.id.clone(), i, d));
                }
            }
        }
    }
    best.map(|(s, i, _)| (s, i))
}

/// A low-resolution projector picture as the camera would see it (camera-space luma).
fn in_camera(corr: &lumap_vision::correspondence::Correspondence, projected: &Gray) -> Gray {
    let (sx, sy) = (
        f64::from(projected.width) / f64::from(corr.proj_w.max(1)),
        f64::from(projected.height) / f64::from(corr.proj_h.max(1)),
    );
    Gray::from_fn(corr.cam_w, corr.cam_h, |x, y| match corr.get(x, y) {
        Some(p) => projected
            .sample(p.x * sx, p.y * sy)
            .round()
            .clamp(0.0, 255.0) as u8,
        None => 0,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use lumap_core::game::{ControllerLocation, LampMode};
    use lumap_core::project::demo_project;

    #[test]
    fn resolve_lightbar_enforces_scan_dark_hold_and_sweep_synced_reveal() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        let t0 = Instant::now();
        app.panels.step = Step::Setup;
        app.editor.project.game.lightbar.lamp_mode = LampMode::Manual;
        app.editor.project.game.lightbar.rgb = [10, 20, 30];
        app.editor.project.game.controller_location = Some(ControllerLocation {
            camera_pos: [0.5, 0.5],
            projector: Some("left".into()),
            projector_pos: Some([0.6, 0.5]),
            stage_pos: [0.6, 0.5],
            surface_id: None,
            confidence: 0.95,
        });

        // 1. Projector scan active -> forces controller completely dark even in Manual lamp mode.
        let frame = Arc::new(lumap_sources::Frame {
            width: 8,
            height: 8,
            rgba: vec![0; 8 * 8 * 4],
        });
        app.editor.scan_pattern = Some(("left".into(), frame));
        let ((rgb, ..), imm) = app.resolve_lightbar_target(t0);
        assert_eq!(rgb, [0, 0, 0]);
        assert!(imm);
        assert_eq!(app.editor.game.lamp_owner, "Scan dark");
        app.editor.scan_pattern = None;

        // 2. Post-beacon dark hold stays off on Setup until user leaves Setup or edits lamp.
        app.live.beacon_dark_hold = true;
        let ((rgb, ..), _) = app.resolve_lightbar_target(t0);
        assert_eq!(rgb, [0, 0, 0]);

        // 3. Active reveal overrides dark hold & sweeps SIGNAL colour + dims cleanly.
        app.editor.reveal = Some(scan::reveal::Reveal::new(
            vec!["left".into()],
            Vec::new(),
            t0,
        ));
        let ((before_hit, ..), _) = app.resolve_lightbar_target(t0 + Duration::from_millis(200));
        assert_eq!(before_hit, [0, 0, 0]);
        let ((at_hit, ..), _) = app.resolve_lightbar_target(t0 + Duration::from_millis(1210));
        assert!(at_hit[0] > 150 && at_hit[1] > 180, "got {at_hit:?}");
        assert_eq!(app.editor.game.lamp_owner, "Scan reveal");
        let ((fading, ..), _) = app.resolve_lightbar_target(t0 + Duration::from_millis(3200));
        assert!(fading[1] < at_hit[1] && fading[1] > 0);
        app.editor.reveal = None;

        // 4. Leaving Setup (with scan sheet closed) clears dark hold back to configured lamp.
        app.panels.step = Step::Show;
        app.panels.scan_sheet = false;
        let ((resumed, ..), _) = app.resolve_lightbar_target(t0 + Duration::from_secs(4));
        assert_eq!(resumed, [10, 20, 30]);
        assert!(!app.live.beacon_dark_hold);
    }

    #[test]
    fn finish_scan_pipeline_defers_reveal_until_post_scan_beacon_finishes() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor.game.gamepad_state.connected = true;
        app.live.pending_controller_scan = true;
        app.finish_scan_pipeline(Instant::now());
        assert!(app.live.beacon.is_some());
        assert!(app.live.reveal_after_beacon);
        assert!(app.editor.reveal.is_none());
    }
}
