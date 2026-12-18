//! Game Mode vision streaming, camera learn events, and hand pinch manipulation.

use super::scan::{self, Kind, ScanSession};
use super::vision::{self, ShadowInput};
use super::{panels, LumapApp};
use eframe::egui;
use lumap_core::cammap::{CamEvent, CamKey, Gesture, PRESS_AT};
use lumap_core::geom::Vec2;
use lumap_core::project::{CameraRole, SourceKind};
use lumap_core::warp::WarpKind;
use lumap_vision::Gray;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumap_session::state::game_dev::OscDir;

const SHADOW_EVERY: Duration = Duration::from_millis(150);
/// A picture of what a game lit that is older than this says nothing about now.
const LIT_FADES: Duration = Duration::from_secs(2);

/// Keeps in `now` what was lit in `before`, a little darker: light the camera may still see.
fn afterglow(now: &mut Gray, before: &Gray) {
    if now.data.len() != before.data.len() {
        return;
    }
    for (n, b) in now.data.iter_mut().zip(&before.data) {
        *n = (*n).max((f32::from(*b) * 0.9) as u8);
    }
}
const GRAB: f64 = 0.04;

/// OSC float arguments as the monitor shows them.
fn floats_text(args: &[f32]) -> String {
    args.iter()
        .map(|a| format!("{a:.3}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// How old the vision worker's last report may be and still say who is in the room. A camera
/// that froze or went quiet says nothing either ([`super::camera::CameraHub::seeing`]), so the
/// room is not darkened on a picture that stopped changing.
const PRESENCE_FRESH: Duration = Duration::from_secs(3);

/// Room presence's reading from the worker's report `seen` at `now`, while presence `wanted`
/// it: `None` when the report is stale or has no motion measured, which leaves the room to be
/// run by hand.
pub(super) fn presence_reading(
    seen: &vision::Seen,
    wanted: bool,
    now: Instant,
) -> Option<crate::editor::state::ambient_presence::PresenceReading> {
    let fresh = seen
        .at
        .is_some_and(|at| now.saturating_duration_since(at) <= PRESENCE_FRESH);
    if !(wanted && fresh) {
        return None;
    }
    if seen.cannot_see {
        return Some(crate::editor::state::ambient_presence::PresenceReading::cannot_see());
    }
    let room = seen.presence?;
    Some(crate::editor::state::ambient_presence::PresenceReading {
        motion: room.energy,
        at: room.centre.map(|c| [c.x, c.y]),
    })
}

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

    /// Sends what is queued for an external game over UDP OSC: the phone remote's gamepad, the
    /// players and what the camera sees on the stage.
    pub(super) fn flush_phone_gamepad_osc(&mut self) {
        let pending = std::mem::take(&mut self.editor.game.pending_game_osc);
        if pending.is_empty() || !self.ensure_game_osc(false) {
            return;
        }
        if let Some((_, _, sender)) = &self.live.game_osc {
            for (addr, args) in pending {
                sender.send_floats(&addr, &args);
                self.editor.game.osc_sent += 1;
                self.editor.note_osc(OscDir::Out, &addr, floats_text(&args));
            }
        }
    }

    /// Streams camera zones, light spots, and hand tips over UDP OSC to the active game,
    /// and points the built-in game's paddle or cursor when one runs.
    pub(super) fn stream_game_vision(&mut self, seen: &vision::Seen) {
        let (w, h) = (f64::from(seen.size.0), f64::from(seen.size.1));
        if self.editor.camera_plays_game() && w > 0.0 {
            // Where the hand or the light is along the stage, through the scan: the camera
            // seldom looks square at the wall, and its picture is not the stage.
            let cam = self.vision.as_ref().map(|v| v.camera().to_string());
            let when = seen.at.unwrap_or_else(Instant::now);
            if let Some(hand) = seen.hands.first() {
                let tip = lumap_vision::gestures::pinch_point(hand);
                let at = self.editor.game_pointer_at(tip, seen.size, cam.as_deref());
                self.editor.camera_points(at, when);
            } else if let Some((pos, _)) = seen.spot {
                let at = self.editor.game_pointer_at(pos, seen.size, cam.as_deref());
                self.editor.camera_sees_light(at, when);
            }
        }
        if !self.ensure_game_osc(true) {
            return;
        }
        let pinching = seen
            .gestures
            .iter()
            .any(|g| g.gesture == Gesture::Pinch && g.value >= 0.5);
        if w > 0.0 && h > 0.0 {
            // Where they are on the stage, as the game's own picture has it.
            let cam = self.vision.as_ref().map(|v| v.camera().to_string());
            let on_stage = |at| self.editor.game_pointer_at(at, seen.size, cam.as_deref());
            let light = seen.spot.map(|(at, s)| (on_stage(at), s as f32));
            let hand = seen.hands.first();
            let hand = hand.map(|h| (on_stage(lumap_vision::gestures::pinch_point(h)), pinching));
            let news = self.editor.stage_osc(light, hand);
            self.editor.game.pending_game_osc.extend(news);
            self.flush_phone_gamepad_osc();
        }
        let Some((_, _, sender)) = &self.live.game_osc else {
            return;
        };
        let mut sent: Vec<(String, Vec<f32>)> = Vec::new();
        for (id, value) in &seen.zones {
            let addr = format!("/lumap/zone/{id}");
            sender.send_floats(&addr, &[*value as f32]);
            self.editor.game.osc_sent += 1;
            sent.push((addr, vec![*value as f32]));
        }
        if w > 0.0 && h > 0.0 {
            if let Some((pos, strength)) = seen.spot {
                let args = [(pos.x / w) as f32, (pos.y / h) as f32, strength as f32];
                sender.send_floats("/lumap/point/0", &args);
                self.editor.game.osc_sent += 1;
                sent.push(("/lumap/point/0".into(), args.to_vec()));
            }
            if let Some(hand) = seen.hands.first() {
                let tip = lumap_vision::gestures::pinch_point(hand);
                let args = [
                    (tip.x / w) as f32,
                    (tip.y / h) as f32,
                    if pinching { 1.0 } else { 0.0 },
                ];
                sender.send_floats("/lumap/hand/0", &args);
                self.editor.game.osc_sent += 1;
                sent.push(("/lumap/hand/0".into(), args.to_vec()));
            }
        }
        for (addr, args) in sent {
            self.editor.note_osc(OscDir::Out, &addr, floats_text(&args));
        }
    }

    /// The camera being watched, as the hub opens it.
    fn watching(&self) -> String {
        self.vision
            .as_ref()
            .map(|v| v.camera().to_string())
            .unwrap_or_default()
    }

    /// What each projector with a shadow effect shows now, as its camera should see it.
    pub(super) fn shadow_inputs(&mut self, now: Instant) -> Vec<ShadowInput> {
        let camera = self.watching();
        let mut out = Vec::new();
        for projector in self.room.shadow_projectors() {
            let Some(scan) = self.editor.scans.get(&projector) else {
                continue;
            };
            // A camera the scan has no map of cannot say what is on this wall.
            let Some(eye) = scan.eye(&camera) else {
                continue;
            };
            // What one camera should see says nothing about another's picture.
            let kept = format!("{projector}\n{camera}");
            let fresh = self
                .live
                .shadows
                .get(&kept)
                .is_some_and(|(t, _)| now.duration_since(*t) < SHADOW_EVERY);
            if !fresh {
                // What the camera should see where nobody stands: the show behind the effects
                // that follow the shadows, under their backlight, and never what they draw in
                // a shadow. A fill in this picture changes what its own shadow is expected to
                // look like, and the room strobes at the pace it is refreshed.
                let watchers = self.room.shadow_watchers(&projector);
                let expect = super::scene_for(&mut self.editor, &projector)
                    .map(|scene| super::room::expectation(&scene, &watchers, (160, 90)));
                let steady = match expect {
                    Some(expect) => {
                        self.room
                            .set_backdrop(&projector, Arc::new(expect.backdrop), now);
                        expect.steady
                    }
                    None => Gray::new(160, 90),
                };
                let input = ShadowInput {
                    projector: projector.clone(),
                    white: Arc::new(eye.white.clone()),
                    black: Arc::new(eye.black.clone()),
                    projected: Arc::new(in_camera(eye.corr, &steady)),
                    paint: Vec::new(),
                };
                self.live.shadows.insert(kept.clone(), (now, input));
            }
            if let Some((_, input)) = self.live.shadows.get(&kept) {
                out.push(input.clone());
            }
        }
        out
    }

    /// What each projector somebody paints on with a light shows now, at its brightest, as
    /// the camera should see it. The spot tracker takes nothing that dim for the torch, so
    /// the paint is never followed as if it were the pen that drew it. The paint itself is
    /// read from its own canvas at every camera frame (see `vision::PaintFloor`), sharp and
    /// current; the rest of the picture is drawn small every [`SHADOW_EVERY`].
    ///
    /// While the camera plays a built-in game it is told so for every scanned projector: the
    /// game's white cursor and its flashes are small and bright, as a torch is. They move, and
    /// the camera sees them late, so what was lit a moment ago fades from this picture slowly.
    pub(super) fn spot_inputs(&mut self, now: Instant) -> Vec<ShadowInput> {
        let camera = self.watching();
        self.feed_expect(&camera, now);
        let mut out = Vec::new();
        let painters = self.room.spot_projectors();
        let mut projectors = painters.clone();
        let (game, comp) = (&self.editor.project.game, &self.editor.project.companion);
        let comp_on =
            comp.enabled && comp.follow_camera != lumap_core::companion::FollowCameraMode::Off;
        if self.editor.camera_plays_game() || (game.enabled && game.stream_vision) || comp_on {
            projectors.extend(
                self.editor
                    .scans
                    .ready()
                    .into_iter()
                    .map(|s| s.projector.clone()),
            );
            projectors.sort();
            projectors.dedup();
        }
        for projector in projectors {
            let Some(scan) = self.editor.scans.get(&projector) else {
                continue;
            };
            // A camera the scan has no map of cannot say what is on this wall.
            let Some(eye) = scan.eye(&camera) else {
                continue;
            };
            // What one camera should see says nothing about another's picture.
            let kept = format!("{projector}\n{camera}");
            let fresh = self
                .live
                .lit
                .get(&kept)
                .is_some_and(|(t, _)| now.duration_since(*t) < SHADOW_EVERY);
            if !fresh {
                let (painted, paint): (Vec<String>, Vec<vision::PaintFloor>) =
                    self.room.paint_floors(&projector).into_iter().unzip();
                let shown = super::scene_for(&mut self.editor, &projector).map_or_else(
                    || Gray::new(160, 90),
                    |scene| {
                        let mut rest = (*scene).clone();
                        rest.draws.retain(|d| !painted.contains(&d.source_id));
                        super::room::brightest(&rest, (160, 90))
                    },
                );
                let mut projected = in_camera(eye.corr, &shown);
                if !painters.contains(&projector) {
                    if let Some((at, before)) = self.live.lit.get(&kept) {
                        if now.duration_since(*at) < LIT_FADES {
                            afterglow(&mut projected, &before.projected);
                        }
                    }
                }
                let input = ShadowInput {
                    projector: projector.clone(),
                    white: Arc::new(eye.white.clone()),
                    black: Arc::new(eye.black.clone()),
                    projected: Arc::new(projected),
                    // The paint is read through the map of the scan's own camera.
                    paint: if eye.main { paint } else { Vec::new() },
                };
                self.live.lit.insert(kept.clone(), (now, input));
            }
            if let Some((_, input)) = self.live.lit.get(&kept) {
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
        let clock = self.editor.sources.time();
        // The automations hear of every press, tied to something with Camera learn or not.
        let pressed = self.live.presses.tick(&events, &seen.staying);
        self.editor.dispatch_camera_rules(&pressed, clock);
        self.editor.note_room_levels(&events, clock);
        self.send_camera_patches(&events, &pressed, clock);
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

    /// Sends what Camera learn has tied to the zones and gestures that changed.
    fn send_camera_patches(&mut self, events: &[CamEvent], pressed: &[CamEvent], clock: f64) {
        let map = &self.editor.project.camera.map;
        for patch in map.patches(&self.live.previous, events, pressed) {
            self.editor.handle_control(&patch, clock);
        }
    }

    /// The camera stopped, froze or is not watched any more: whatever a zone or a hand held (a
    /// blackout, a fader, a corner of the map) is let go, as if they had gone. `seen` is the
    /// last report, emptied here.
    pub(super) fn let_go(&mut self, seen: &mut vision::Seen) {
        seen.let_go();
        let held = self.live.previous.iter().any(|e| e.value >= PRESS_AT);
        let nothing: Vec<CamEvent> = (self.live.previous.iter())
            .map(|e| CamEvent {
                key: e.key.clone(),
                value: 0.0,
            })
            .collect();
        let clock = self.editor.sources.time();
        self.live.presses.let_go();
        self.send_camera_patches(&nothing, &[], clock);
        self.live.previous = nothing;
        if held {
            self.editor.status =
                "The camera stopped, so what a hand or a zone was holding is let go.".into();
        }
    }

    /// Ends the vision worker, when there is one, and lets go of what it held.
    pub(super) fn stop_watching(&mut self) {
        let Some(v) = self.vision.take() else {
            self.editor.hand_cursor.clear();
            return;
        };
        let mut seen = v.seen();
        self.let_go(&mut seen);
        self.hand_cursor(&seen);
        self.stream_game_vision(&seen);
        self.live.previous.clear();
    }

    /// Where the hand points on each scanned projector, and grabbing corners with a pinch.
    pub(super) fn hand_cursor(&mut self, seen: &vision::Seen) {
        self.editor.hand_cursor.clear();
        if !self.allow_hand_cursor(seen) {
            self.release_grab();
            return;
        }
        let Some(hand) = seen.hands.first() else {
            self.release_grab();
            return;
        };
        let pinching = seen
            .gestures
            .iter()
            .any(|g| g.gesture == Gesture::Pinch && g.value >= 0.5);
        let tip = lumap_vision::gestures::pinch_point(hand);
        // A camera the show keeps for drawing is the whole wall, mirrored: somebody said so.
        let draws = !seen.camera.is_empty()
            && self
                .editor
                .project
                .camera
                .camera_for(CameraRole::Drawing)
                .and_then(|d| self.camera.resolve(&d))
                .is_some_and(|d| d == seen.camera);
        let mut on: Option<(String, Vec2)> = None;
        for scan in self.editor.scans.ready() {
            if let Some(n) = super::room::map_hand_to_projector(&scan, seen, tip, draws) {
                self.editor
                    .hand_cursor
                    .insert(scan.projector.clone(), (n, pinching));
                on = Some((scan.projector.clone(), n));
            }
        }
        if !(self.canvas.hands_map && self.editor.edit_on_wall_active()) {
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
        self.run_sees_actions(actions, now);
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
        if actions.closer_unsure {
            if let Err(e) = self.sharpen_unsure_spots(now) {
                self.panels.error = Some(e);
            }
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
                    let lamps = self.editor.lamps_to_locate();
                    self.start_locating(lamps, now);
                }
            } else {
                self.live.beacon = None;
                self.live.reveal_after_beacon = false;
                self.editor.game.beacon_view = None;
                // The lamps light up again, unless a scan may follow.
                self.live.beacon_dark_hold = self.panels.scan_sheet;
            }
        }
        if let Some(id) = &actions.locate_lamp {
            if self.optical_scan_active() {
                self.editor.status = "The camera is busy: locate the lamp when it is done.".into();
            } else {
                self.start_locating(vec![id.clone()], now);
            }
        }
        let Some((kind, projector)) = actions.scan.clone() else {
            return;
        };
        self.live.careful = self.panels.scan_careful || actions.scan_careful;
        if actions.scan_spot.is_some() && self.scan.as_ref().is_some_and(|s| !s.finished()) {
            self.panels.error = Some("Finish the current scan first.".into());
            return;
        }
        if self.scan_waits(kind, projector.as_deref()) {
            self.wait_for_spot(actions.scan_spot.clone());
            return;
        }
        if let Err(e) = self.start_scan(kind, projector.as_deref(), now) {
            self.panels.error = Some(e);
        } else if let Some(id) = &actions.scan_spot {
            self.capture_for_spot(id.clone());
        } else if kind != Kind::Drift
            && self.panels.locate_after_scan
            && self.editor.lamps_to_look_for()
        {
            self.live.pending_controller_scan = true;
        }
    }

    /// Starts finding the controllers `lamps` by their light bars, one after another.
    fn start_locating(&mut self, lamps: Vec<String>, now: Instant) {
        self.live.beacon_dark_hold = false;
        self.live.beacon = Some(scan::beacon::BeaconScan::start(lamps, now));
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

    /// The workspace the scan sheet sends people to when they want to see what was found.
    pub(crate) fn review_found(&mut self) {
        self.panels.workspace = panels::shell::Workspace::Design;
        self.panels.design_tab = panels::DesignTab::Surfaces;
        self.canvas.wall_photo = true;
        self.canvas.show_found = true;
        self.close_scan();
    }

    /// Prompts for a folder and exports the Complete Game Kit there.
    pub(crate) fn export_game_kit_dialog(&mut self, packs: lumap_session::stage_kit::KitPacks) {
        self.choose(
            move |dialogs| dialogs.pick_folder(),
            move |app, answer| {
                if let Some(dir) = answer {
                    match app.editor.export_game_kit(&dir, packs) {
                        Ok(_) => app.panels.game_kit = None,
                        Err(e) => app.panels.error = Some(e.to_string()),
                    }
                }
            },
        );
    }

    /// Prompts for a folder and exports the `lumap.companion.v1` SDK bundle there.
    pub(crate) fn export_companion_sdk_dialog(&mut self) {
        self.choose(
            move |dialogs| dialogs.pick_folder(),
            move |app, answer| {
                if let Some(dir) = answer {
                    if let Err(e) = app.editor.export_companion_sdk(&dir) {
                        app.panels.error = Some(e.to_string());
                    }
                }
            },
        );
    }

    /// Prompts for an image file and sets it as the AI Companion's uploaded face.
    pub(crate) fn pick_companion_avatar_dialog(&mut self) {
        self.choose(
            move |dialogs| dialogs.pick_media().into_iter().next(),
            move |app, answer| {
                if let Some(path) = answer {
                    app.editor.apply_companion_command(
                        lumap_core::companion::CompanionCommand::SetAvatar(
                            path.display().to_string(),
                        ),
                    );
                }
            },
        );
    }

    /// Prompts for an image file and puts it in `slot` of the companion's animated face.
    pub(crate) fn pick_companion_rig_dialog(
        &mut self,
        slot: panels::steps::companion_rig_ui::RigSlot,
    ) {
        self.choose(
            move |dialogs| dialogs.pick_media().into_iter().next(),
            move |app, answer| {
                if let Some(path) = answer {
                    let mut rig = app
                        .editor
                        .project
                        .companion
                        .avatar_rig
                        .clone()
                        .unwrap_or_else(|| slot.empty_rig());
                    slot.set(&mut rig, path.display().to_string());
                    app.editor.apply_companion_command(
                        lumap_core::companion::CompanionCommand::SetAvatarRig(Some(rig)),
                    );
                }
            },
        );
    }
}

pub(super) fn surface_projector_box(
    editor: &super::Editor,
    sid: &str,
) -> Option<(String, [u32; 4])> {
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
    use crate::editor::panels::shell::Workspace;
    use crate::editor::Editor;
    use lumap_core::game::{ControllerLocation, LampMode};
    use lumap_core::project::demo_project;
    use lumap_session::state::lamps::Lighting;

    #[test]
    fn presence_reads_only_a_fresh_report_that_measured_the_room() {
        let t0 = Instant::now();
        let seen = vision::Seen {
            presence: Some(vision::RoomMotion {
                energy: 0.4,
                centre: Some(Vec2::new(0.25, 0.75)),
            }),
            at: Some(t0),
            ..vision::Seen::default()
        };
        let r = presence_reading(&seen, true, t0 + Duration::from_secs(1)).unwrap();
        assert!((r.motion - 0.4).abs() < 1e-12);
        assert_eq!(r.at, Some([0.25, 0.75]));
        // A frozen camera's old report says nothing; nor does one presence did not ask for.
        assert!(presence_reading(&seen, true, t0 + Duration::from_secs(10)).is_none());
        assert!(presence_reading(&seen, false, t0).is_none());
        let unmeasured = vision::Seen {
            at: Some(t0),
            ..vision::Seen::default()
        };
        assert!(presence_reading(&unmeasured, true, t0).is_none());
        assert!(presence_reading(&vision::Seen::default(), true, t0).is_none());
    }

    /// What the lamp shows at `now`.
    fn shown(app: &mut LumapApp, now: Instant) -> [u8; 3] {
        let _ = app.resolve_lighting(now);
        app.editor.game.active_lightbar
    }

    #[test]
    fn resolve_lightbar_enforces_scan_dark_hold_and_sweep_synced_reveal() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        let t0 = Instant::now();
        app.panels.workspace = Workspace::Rig;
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
        assert_eq!(app.resolve_lighting(t0), (Lighting::Dark, true));
        assert_eq!(app.editor.game.lamp_owner, "Scan dark");
        app.editor.scan_pattern = None;

        // 2. After locating, the light stays out while the scan sheet is up.
        app.live.beacon_dark_hold = true;
        app.panels.scan_sheet = true;
        assert_eq!(app.resolve_lighting(t0).0, Lighting::Dark);

        // 3. Active reveal overrides dark hold & sweeps SIGNAL colour + dims cleanly.
        app.editor.reveal = Some(scan::reveal::Reveal::new(
            vec!["left".into()],
            Vec::new(),
            t0,
        ));
        let before_hit = shown(&mut app, t0 + Duration::from_millis(200));
        assert_eq!(before_hit, [0, 0, 0]);
        let at_hit = shown(&mut app, t0 + Duration::from_millis(1210));
        assert!(at_hit[0] > 150 && at_hit[1] > 180, "got {at_hit:?}");
        assert_eq!(app.editor.game.lamp_owner, "Scan reveal");
        let fading = shown(&mut app, t0 + Duration::from_millis(3200));
        assert!(fading[1] < at_hit[1] && fading[1] > 0);
        app.editor.reveal = None;

        // 4. With the scan sheet closed the configured lamp comes back.
        app.panels.scan_sheet = false;
        let resumed = shown(&mut app, t0 + Duration::from_secs(4));
        assert_eq!(resumed, [10, 20, 30]);
        assert!(!app.live.beacon_dark_hold);
    }

    #[test]
    fn a_hand_or_a_light_steers_room_breaker_by_where_it_is_on_the_stage() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor.start_builtin_game();
        // Far to the right of the camera's picture: all there is to go by without a scan.
        let at = Vec2::new(140.0, 45.0);
        let hand = lumap_vision::gestures::HandPose {
            landmarks: [at; 21],
            handedness: 1.0,
            score: 1.0,
        };
        let mut seen = vision::Seen {
            hands: vec![hand],
            size: (160, 90),
            ..vision::Seen::default()
        };
        app.stream_game_vision(&seen);
        assert_eq!(app.editor.game.pointer_x, None, "nobody chose the camera");
        app.editor.game.camera_plays = true;
        app.stream_game_vision(&seen);
        assert!((app.editor.game.pointer_x.unwrap() - 0.875).abs() < 1e-6);

        // The scan knows the camera sees that place near the right edge of the left
        // projector, which is the middle of the two projectors' stage.
        app.editor
            .scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        app.stream_game_vision(&seen);
        let by_hand = app.editor.game.pointer_x.unwrap();
        assert!((by_hand - 0.48).abs() < 0.02, "{by_hand}");

        // A light is placed the same way, once it has moved.
        seen.hands.clear();
        seen.spot = Some((Vec2::new(80.0, 40.0), 1.0));
        app.stream_game_vision(&seen);
        seen.spot = Some((Vec2::new(30.0, 40.0), 1.0));
        app.stream_game_vision(&seen);
        let by_light = app.editor.game.pointer_x.unwrap();
        assert!((by_light - 0.065).abs() < 0.02, "{by_light}");
        assert!(app.editor.game.camera_pointed.is_some());
    }

    #[test]
    fn the_light_finder_is_told_what_a_game_played_by_camera_lights() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor
            .scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        let t0 = Instant::now();
        app.editor.start_builtin_game();
        assert!(app.spot_inputs(t0).is_empty(), "nobody plays by camera");
        app.editor.game.camera_plays = true;
        let told = app.spot_inputs(t0);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].projector, "left");

        // What was lit a moment ago is still known, a little darker.
        let mut now = Gray::from_fn(2, 1, |x, _| if x == 0 { 10 } else { 250 });
        afterglow(&mut now, &Gray::from_fn(2, 1, |_, _| 200));
        assert_eq!(now.data, [180, 250]);
        afterglow(&mut now, &Gray::new(5, 5));
        assert_eq!(now.data, [180, 250]);
    }

    #[test]
    fn only_a_camera_the_scan_knows_moves_the_dot_on_the_wall() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        let mut scan = crate::editor::wall::tests::leaning_scan("left");
        scan.stats.camera = "Wall camera (dot test)".into();
        app.editor.scans.put(scan);
        let hand = lumap_vision::gestures::HandPose {
            landmarks: [Vec2::new(80.0, 45.0); 21],
            handedness: 1.0,
            score: 1.0,
        };
        let mut seen = vision::Seen {
            camera: "Wall camera (dot test)".into(),
            hands: vec![hand],
            size: (160, 90),
            ..vision::Seen::default()
        };
        app.hand_cursor(&seen);
        assert!(app.editor.hand_cursor.contains_key("left"));
        seen.camera = "Sofa camera (dot test)".into();
        app.hand_cursor(&seen);
        assert!(app.editor.hand_cursor.is_empty());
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
