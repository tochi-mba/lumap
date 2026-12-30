//! Which camera watches for what. The wall's camera reads lights, shadows, zones and gestures;
//! a desk with a camera of its own reads the hands that draw there; a camera that is there for
//! the people in the room reads presence. Each has a worker of its own, only while it is used.

use super::camera::CameraHub;
use super::panels::steps::camera_light::unasked;
use super::state::ambient_presence::PresenceReading;
use super::vision::{self, Seen, Vision, Wants};
use super::LumapApp;
use lumap_core::cammap::CamKey;
use lumap_core::geom::Vec2;
use lumap_core::project::CameraRole;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// What the parts of the show ask of the cameras in this frame.
#[allow(clippy::struct_excessive_bools)]
struct Asked {
    spot: bool,
    /// Hands at the desk's own camera, and which camera that is.
    desk: Option<String>,
    /// Hands at the wall's camera.
    hands: bool,
    shadows: bool,
    zones: Vec<(String, Vec<Vec2>, f64)>,
    /// Presence, and the camera that is there for the people.
    people: Option<String>,
    presence: bool,
    /// Anything of the wall's camera.
    wall: bool,
}

/// Keeps `worker` on `device` while there is one to watch, and ends it when there is none.
fn keep_watching(
    worker: &mut Option<Vision>,
    hub: &mut CameraHub,
    device: Option<&str>,
    (wants, delay): (Wants, Duration),
    now: Instant,
) {
    let stream = device.and_then(|d| Some((d, hub.ensure(d, now)?)));
    let Some((device, stream)) = stream else {
        *worker = None;
        return;
    };
    let other = |v: &Vision| v.camera() != device || !v.watches(&stream);
    if worker.as_ref().is_none_or(other) {
        *worker = Some(Vision::start(device, stream, vision::models_dir()));
    }
    if let Some(v) = worker {
        v.set_delay(delay);
        v.want(wants);
    }
}

impl LumapApp {
    /// Runs the workers while something wants them and feeds their reports to Camera learn,
    /// gestures, paint clearing, the hand cursor and room presence. With no fresh picture
    /// presence gets nothing and the room is run by hand. A camera that only looks at something
    /// else for a while (a scan, a position check) holds presence still instead.
    pub(crate) fn tick_vision(&mut self, now: Instant) {
        let presence = self.editor.presence_wants_camera();
        let reading = self.watch_vision(now, presence);
        let clock = self.editor.sources.time();
        if self.camera_is_busy_elsewhere(reading.is_some(), now) {
            self.editor.pause_presence(clock);
        } else {
            self.editor.feed_presence(clock, reading);
        }
    }

    /// What is asked of the cameras now.
    fn asked(&mut self, presence: bool) -> Asked {
        self.editor.hands.trying = self.only_trying();
        let (spot, hand_paint, shadows) = self.room.needs_camera();
        let setup = &self.editor.project.camera;
        let main = self.camera.resolve(&setup.main_camera());
        let other = |key: Option<String>, hub: &mut CameraHub| {
            let device = hub.resolve(&key?)?;
            (Some(&device) != main.as_ref()).then_some(device)
        };
        let desk = other(setup.desk_camera().filter(|_| hand_paint), &mut self.camera);
        // An action camera gives one picture each time it is switched on: presence never
        // spends it by itself.
        let people = other(
            setup
                .people_camera()
                .filter(|key| presence && !key.starts_with("actioncam://")),
            &mut self.camera,
        );
        let zones: Vec<(String, Vec<Vec2>, f64)> = setup
            .zones
            .iter()
            .filter(|z| z.is_valid())
            .map(|z| (z.id.clone(), z.points.clone(), z.sensitivity))
            .collect();
        let mapped = !setup.map.mappings.is_empty();
        let gesture_mapped = setup
            .map
            .mappings
            .iter()
            .any(|m| matches!(m.key, CamKey::Gesture { .. }));
        let learning = self.editor.cam_learn.is_some();
        let game_camera = self.editor.camera_plays_game();
        self.editor.game.camera_lag = self.live.camera_lag;
        // Zones are watched while they drive something, or while their meters are on screen.
        let meters = std::mem::take(&mut self.panels.camera_meters);
        let game = &self.editor.project.game;
        let game_osc_vision =
            game.enabled && game.stream_vision && self.editor.game_messages_may_go();
        let game_vision = game_osc_vision || game_camera;
        let companion = &self.editor.project.companion;
        let companion_vision = companion.enabled
            && companion.follow_camera != lumap_core::companion::FollowCameraMode::Off;
        // Switched off, no camera looks for hands, whatever would use them.
        let off = self.editor.hands.off;
        let desk = desk.filter(|_| !off);
        let trying = self.panels.try_hand.open && desk.is_none();
        let signs = gesture_mapped || learning || self.editor.rules_need_hands();
        let points = game_camera || companion_vision;
        let draws = hand_paint || self.canvas.hands_map;
        self.live.hands.wall_matters = draws || !(signs || points);
        let consumers = lumap_core::game_auto_hands::HandsConsumers {
            game_mode_on: game.enabled && self.editor.game_messages_may_go(),
            stream_vision_ticked: game.stream_vision,
            try_your_hands: trying,
            hand_rule_active: signs,
            builtin_game_needs_hands: game_camera,
        };
        let (auto_hands, _) = self.evaluate_game_auto_hands(consumers);
        let hands = (hand_paint && desk.is_none())
            || trying
            || self.canvas.hands_map
            || signs
            || points
            || auto_hands.follow_hands;
        let hands = hands && !off;
        self.live.hands.wanted = hands || desk.is_some();
        let spot = spot || game_vision || companion_vision;
        let presence = presence && people.is_none();
        let zones_used =
            !zones.is_empty() && (mapped || learning || meters || self.editor.rules_need_zones());
        Asked {
            spot,
            wall: spot || hands || shadows || presence || zones_used,
            desk,
            hands,
            shadows,
            zones,
            people,
            presence,
        }
    }

    pub(super) fn watch_vision(&mut self, now: Instant, presence: bool) -> Option<PresenceReading> {
        self.flush_phone_gamepad_osc();
        let mut asked = self.asked(presence);
        if self.optical_scan_active() {
            (asked.desk, asked.people, asked.wall) = (None, None, false);
        }
        self.watch_desk(asked.desk.as_deref(), now);
        let elsewhere = self.watch_people(asked.people.as_deref(), now);
        let here = self.watch_wall(asked, now);
        let mut standalone_presence = None;
        if self.vision.is_none() {
            // Nothing at the wall: the cursor follows the hand at the desk, and Kinect depth plus
            // controller pointers still stream OSC to Game Mode with zero camera attached.
            self.desk_cursor(now);
            let depth = self.live.kinect.latest_report.clone();
            let size = depth.mask.as_ref().map_or((0, 0), |m| (m.width, m.height));
            self.stream_game_vision(&Seen {
                size,
                depth,
                ..Seen::default()
            });
            if presence && !self.optical_scan_active() {
                standalone_presence = self.live.kinect.standalone_ingest.fallback_presence().map(
                    |(energy, centre)| PresenceReading {
                        motion: energy,
                        at: centre.map(|c| [c.x, c.y]),
                    },
                );
            }
        }
        self.end_unwatched_hands();
        self.watch_fist(now);
        self.set_the_camera_for_hands(now);
        elsewhere.or(here).or(standalone_presence)
    }

    /// Hands that draw at a desk, through the desk's own camera.
    fn watch_desk(&mut self, device: Option<&str>, now: Instant) {
        let wants = Wants {
            hands: true,
            ..Wants::default()
        };
        let delay = self.lag_of(device).unwrap_or_default();
        let desk = &mut self.live.desk;
        keep_watching(desk, &mut self.camera, device, (wants, delay), now);
    }

    fn desk_cursor(&mut self, now: Instant) {
        let Some(desk) = &self.live.desk else {
            return;
        };
        let (mut seen, delay) = (desk.seen(), desk.shared().delay());
        if seen.stale(now, delay) {
            seen.let_go();
            self.live.hands.camera_gone(&seen.camera);
        }
        self.hand_cursor(&seen);
    }

    /// Who is in the room, through the camera that is there for the people.
    fn watch_people(&mut self, device: Option<&str>, now: Instant) -> Option<PresenceReading> {
        let wants = Wants {
            presence: true,
            ..Wants::default()
        };
        let delay = self.lag_of(device).unwrap_or_default();
        let people = &mut self.live.people;
        keep_watching(people, &mut self.camera, device, (wants, delay), now);
        let seen = self.live.people.as_ref()?.seen();
        let seeing = self.camera.seeing(device?);
        super::live_camera::presence_reading(&seen, seeing, now)
    }

    /// Everything else, through the show's camera.
    fn watch_wall(&mut self, asked: Asked, now: Instant) -> Option<PresenceReading> {
        let main = self.editor.project.camera.main_camera();
        let device = asked.wall.then(|| self.camera.resolve(&main)).flatten();
        // An action camera gives one picture each time it is switched on: somebody asks for it.
        let device = device.filter(|d| !unasked(&self.camera, d));
        let stream = device.and_then(|d| Some((self.camera.ensure(&d, now)?, d)));
        let Some((stream, device)) = stream else {
            self.stop_watching();
            return None;
        };
        let other = |v: &Vision| v.camera() != device || !v.watches(&stream);
        if self.vision.as_ref().is_none_or(other) {
            self.stop_watching();
            self.vision = Some(Vision::start(&device, stream, vision::models_dir()));
        }
        let shadows = if asked.shadows {
            self.shadow_inputs(now)
        } else {
            Vec::new()
        };
        let lit = self.spot_inputs(now);
        let delay = self.lag_of(Some(&device)).unwrap_or_default();
        let v = self.vision.as_ref()?;
        let kinect_rx = self.live.kinect.receiver();
        {
            let shared = v.shared();
            let mut guard = shared
                .depth_bridge
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let changed = match (&*guard, &kinect_rx) {
                (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            };
            if changed {
                *guard = kinect_rx;
            }
        }
        v.set_delay(delay);
        v.want(Wants {
            spot: asked.spot,
            zones: asked.zones,
            shadows,
            hands: asked.hands,
            lit,
            presence: asked.presence,
        });
        let mut seen = v.seen();
        // A camera that repeats one picture shows no motion, which is not an empty room,
        // unless an active depth sensor is supplying live presence in the dark.
        let presence = asked.presence && (self.camera.seeing(&device) || seen.depth.active);
        if seen.stale(now, delay) {
            self.let_go(&mut seen);
        } else if seen.at.is_some() {
            self.camera_events(&seen);
        }
        self.hand_cursor(&seen);
        self.fuse_wall_reports(&seen, now);
        if self.editor.hand_cursor.is_empty() || self.desk_holds_a_corner() {
            self.desk_cursor(now);
        }
        let heard = self.for_the_show(&seen);
        self.stream_game_vision(&heard);
        super::live_camera::presence_reading(&seen, presence, now)
    }

    /// Feeds fresh main and backup camera reports into [`lumap_session::eyes::RoomFusion`],
    /// updates [`lumap_session::Editor::people`] / [`lumap_session::Editor::hands`], surfaces any
    /// persistent camera disagreement sentence on the status line, and keeps the wall hand cursor
    /// alive through a backup camera when the primary misses the hand.
    fn fuse_wall_reports(&mut self, main_seen: &Seen, now: Instant) {
        let scans = self.editor.scans.ready();
        if scans.is_empty() {
            return;
        }
        let backup = self.live.moved.backup_seen();
        let now_secs = self.editor.sources.time();
        let draws_cam = self
            .editor
            .project
            .camera
            .camera_for(CameraRole::Drawing)
            .and_then(|d| self.camera.resolve(&d));
        let mut reports: Vec<&Seen> = Vec::with_capacity(2);
        if main_seen.at.is_some() {
            reports.push(main_seen);
        }
        if let Some(ref b) = backup {
            if b.at.is_some() && b.camera != main_seen.camera {
                reports.push(b);
            }
        }
        let trusted: HashSet<&str> = reports
            .iter()
            .filter(|r| !self.live.moved.untrusted(&r.camera))
            .map(|r| r.camera.as_str())
            .collect();
        let allow_cursor = !self.editor.hands.trying && !trusted.is_empty();
        let mut best_snapshot = None;
        let mut disagreement: Option<String> = None;
        let mut fused_cursors: Vec<(String, Vec2, bool)> = Vec::new();
        for scan in &scans {
            for r in &reports {
                let proof_ok = trusted.contains(r.camera.as_str());
                self.live
                    .fusion
                    .take_report(&scan.projector, r, scan, proof_ok);
            }
            let snap = self.live.fusion.evaluate_wall(&scan.projector, now).clone();
            if best_snapshot.is_none() || !snap.people.is_empty() || !snap.hands.is_empty() {
                best_snapshot = Some(snap);
            }
            if allow_cursor {
                if let Some(fused) = self.live.fusion.best_hand_on(
                    &scan.projector,
                    scan,
                    &reports,
                    |cam| trusted.contains(cam),
                    draws_cam.as_deref(),
                    None,
                    now,
                    now_secs,
                ) {
                    if let Some(msg) = fused.disagreement.clone() {
                        disagreement.get_or_insert(msg);
                    }
                    fused_cursors.push((scan.projector.clone(), fused.norm_pos, fused.pinching));
                }
            }
        }
        if let Some(snap) = best_snapshot {
            self.editor.set_people_snapshot(snap);
        }
        if let Some(msg) = disagreement {
            if self.editor.status != msg {
                self.editor.status = msg;
            }
        }
        if self.editor.hand_cursor.is_empty() {
            for (projector, pos, pinching) in fused_cursors {
                self.editor.hand_cursor.insert(projector, (pos, pinching));
            }
        }
    }
}

#[cfg(test)]
#[path = "watching_tests.rs"]
mod tests;
