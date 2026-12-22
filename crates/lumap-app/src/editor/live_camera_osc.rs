//! Vision OSC multi-hand, wall-touch, viewer-pose, and external depth/body forwarding.

use super::{vision, LumapApp};
use lumap_core::cammap::Gesture;
use lumap_core::geom::Vec2;
use lumap_session::state::game_dev::OscDir;
use lumap_vision::depth_input::{BridgeTouch, BridgeViewerPose};
use lumap_vision::gestures::HandPose;
#[cfg(test)]
use lumap_vision::touch::TouchState;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Maximum hands emitted over Vision OSC (`/lumap/hand/<n>` and `/lumap/stage/hand/<n>`).
pub const MAX_OSC_HANDS: usize = 12;

/// Maximum controller pointers emitted over Vision OSC (`/lumap/stage/pointer/<n>`).
pub const MAX_OSC_POINTERS: usize = 8;

/// Exponential smoothing factor for `/lumap/stage/viewer/0` eye pose.
const VIEWER_SMOOTH_ALPHA: f32 = 0.35;

/// Minimum interval between Vision OSC live audio-reactivity bursts (~30 Hz).
pub const AUDIO_OSC_INTERVAL: Duration = Duration::from_millis(33);

/// OSC float arguments as the monitor shows them.
pub(super) fn floats_text(args: &[f32]) -> String {
    args.iter()
        .map(|a| format!("{a:.3}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Unified wall-touch event emitted to `/lumap/stage/touch/<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct StageTouchEvent {
    /// Touch or surface identifier (`<id>`).
    pub id: String,
    /// Normalised horizontal stage coordinate (`0..1`).
    pub x: f32,
    /// Normalised vertical stage coordinate (`0..1`).
    pub y: f32,
    /// Depth proximity in metres (when 3D/two-camera) or press strength (`0..1`).
    pub depth_m_or_strength: f32,
    /// True while physically touching/pressed, false once on release.
    pub touching: bool,
}

impl StageTouchEvent {
    /// Converts a two-camera 3D [`TouchState`] into a unified stage touch packet (`None` when `Away`).
    #[cfg(test)]
    #[must_use]
    pub fn from_two_camera_touch(id: impl Into<String>, state: TouchState) -> Option<Self> {
        match state {
            TouchState::Touch { u, v, distance_m } => Some(Self {
                id: id.into(),
                x: (u as f32).clamp(0.0, 1.0),
                y: (v as f32).clamp(0.0, 1.0),
                depth_m_or_strength: distance_m as f32,
                touching: true,
            }),
            TouchState::Hover { u, v, distance_m } => Some(Self {
                id: id.into(),
                x: (u as f32).clamp(0.0, 1.0),
                y: (v as f32).clamp(0.0, 1.0),
                depth_m_or_strength: distance_m as f32,
                touching: false,
            }),
            TouchState::Away => None,
        }
    }

    /// Creates a stage touch event from a dwell-hold button.
    #[must_use]
    pub fn from_dwell(
        id: impl Into<String>,
        x: f32,
        y: f32,
        strength: f32,
        touching: bool,
    ) -> Self {
        Self {
            id: id.into(),
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
            depth_m_or_strength: strength,
            touching,
        }
    }

    /// Creates a stage touch event from single-camera shadow touch detection.
    #[cfg(test)]
    #[must_use]
    pub fn from_shadow_touch(
        id: impl Into<String>,
        x: f32,
        y: f32,
        strength: f32,
        touching: bool,
    ) -> Self {
        Self::from_dwell(id, x, y, strength, touching)
    }

    /// Converts an external bridge touch into the unified stage touch schema.
    #[must_use]
    pub fn from_bridge(touch: &BridgeTouch) -> Self {
        Self {
            id: touch.id.clone(),
            x: touch.x.clamp(0.0, 1.0),
            y: touch.y.clamp(0.0, 1.0),
            depth_m_or_strength: touch.depth_m_or_strength,
            touching: touch.touching,
        }
    }

    /// Encodes as `("/lumap/stage/touch/<id>", [x, y, depth_m_or_strength, touching])`.
    #[must_use]
    pub fn to_osc(&self) -> (String, [f32; 4]) {
        (
            format!("/lumap/stage/touch/{}", self.id),
            [
                self.x,
                self.y,
                self.depth_m_or_strength,
                if self.touching { 1.0 } else { 0.0 },
            ],
        )
    }
}

/// Normalised tracked hand sample prepared for `/lumap/hand/<n>` and `/lumap/stage/hand/<n>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandOscSample {
    /// Camera-space X (`0..1`).
    pub cam_x: f32,
    /// Camera-space Y (`0..1`).
    pub cam_y: f32,
    /// Stage-space X (`0..1`).
    pub stage_x: f32,
    /// Stage-space Y (`0..1`).
    pub stage_y: f32,
    /// True while pinching.
    pub pinch: bool,
    /// Depth in metres (`0.0` when 2D webcam only).
    pub z_m: f32,
    /// Tracking confidence (`0..=1`).
    pub confidence: f32,
}

/// Tracks previous hand/touch/viewer/audio/layout state so disappearances send a clean zero once.
#[derive(Debug, Default)]
pub struct OscStreamTracker {
    prev_hands: usize,
    prev_touches: BTreeMap<String, [f32; 3]>,
    smoothed_viewer: Option<[f32; 5]>,
    viewer_seen: bool,
    prev_pointers: Vec<usize>,
    last_audio_osc: Option<Instant>,
    audio_was_active: bool,
    last_layout_sig: Option<Vec<f32>>,
}

/// Normalised gyro controller pointer sample prepared for `/lumap/stage/pointer/<n>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControllerPointerOscSample {
    /// Controller seat index (`0..7`).
    pub seat: usize,
    /// Stage X (`0..1`).
    pub x: f32,
    /// Stage Y (`0..1`).
    pub y: f32,
    /// True while trigger is held to aim/draw.
    pub trigger: bool,
    /// Player lightbar RGB colour (`0..255`).
    pub rgb: [u8; 3],
}

impl OscStreamTracker {
    /// Formats multi-hand, touch, and smoothed viewer OSC messages for the current frame.
    #[cfg(test)]
    #[must_use]
    pub fn build_packets(
        &mut self,
        hands: &[HandOscSample],
        touches: &[StageTouchEvent],
        viewer: Option<BridgeViewerPose>,
    ) -> Vec<(String, Vec<f32>)> {
        self.build_packets_with_pointers(hands, touches, viewer, &[])
    }

    /// Formats multi-hand, touch, smoothed viewer, and controller gyro pointer OSC messages.
    #[must_use]
    pub fn build_packets_with_pointers(
        &mut self,
        hands: &[HandOscSample],
        touches: &[StageTouchEvent],
        viewer: Option<BridgeViewerPose>,
        pointers: &[ControllerPointerOscSample],
    ) -> Vec<(String, Vec<f32>)> {
        let mut out = Vec::new();
        self.emit_hands(hands, &mut out);
        self.emit_touches(touches, &mut out);
        self.emit_viewer(viewer, &mut out);
        self.emit_pointers(pointers, &mut out);
        out
    }

    fn emit_hands(&mut self, hands: &[HandOscSample], out: &mut Vec<(String, Vec<f32>)>) {
        let count = hands.len().min(MAX_OSC_HANDS);
        for (idx, h) in hands.iter().take(count).enumerate() {
            let pinch = if h.pinch { 1.0 } else { 0.0 };
            out.push((
                format!("/lumap/hand/{idx}"),
                vec![h.cam_x, h.cam_y, pinch, 1.0, h.z_m, h.confidence],
            ));
            out.push((
                format!("/lumap/stage/hand/{idx}"),
                vec![h.stage_x, h.stage_y, pinch, 1.0, h.z_m, h.confidence],
            ));
        }
        for gone in count..self.prev_hands {
            out.push((format!("/lumap/hand/{gone}"), vec![0.0; 6]));
            out.push((format!("/lumap/stage/hand/{gone}"), vec![0.0; 6]));
        }
        self.prev_hands = count;
    }

    fn emit_touches(&mut self, touches: &[StageTouchEvent], out: &mut Vec<(String, Vec<f32>)>) {
        let mut active_ids = Vec::with_capacity(touches.len());
        for t in touches {
            if t.touching {
                let (addr, args) = t.to_osc();
                self.prev_touches
                    .insert(t.id.clone(), [t.x, t.y, t.depth_m_or_strength]);
                active_ids.push(t.id.as_str());
                out.push((addr, args.to_vec()));
            } else if self.prev_touches.remove(&t.id).is_some() {
                let (addr, args) = t.to_osc();
                out.push((addr, args.to_vec()));
            }
        }
        let disappeared: Vec<String> = self
            .prev_touches
            .keys()
            .filter(|id| !active_ids.contains(&id.as_str()))
            .cloned()
            .collect();
        for id in disappeared {
            if let Some([x, y, d]) = self.prev_touches.remove(&id) {
                out.push((format!("/lumap/stage/touch/{id}"), vec![x, y, d, 0.0]));
            }
        }
    }

    fn emit_viewer(&mut self, viewer: Option<BridgeViewerPose>, out: &mut Vec<(String, Vec<f32>)>) {
        if let Some(v) = viewer.filter(|pose| pose.seen) {
            let raw = [v.x, v.y, v.z, v.yaw, v.pitch];
            let next = match self.smoothed_viewer {
                Some(prev) => {
                    std::array::from_fn(|i| prev[i] + (raw[i] - prev[i]) * VIEWER_SMOOTH_ALPHA)
                }
                None => raw,
            };
            self.smoothed_viewer = Some(next);
            self.viewer_seen = true;
            out.push((
                "/lumap/stage/viewer/0".to_string(),
                vec![next[0], next[1], next[2], next[3], next[4], 1.0],
            ));
        } else if self.viewer_seen {
            self.viewer_seen = false;
            self.smoothed_viewer = None;
            out.push(("/lumap/stage/viewer/0".to_string(), vec![0.0; 6]));
        }
    }

    fn emit_pointers(
        &mut self,
        pointers: &[ControllerPointerOscSample],
        out: &mut Vec<(String, Vec<f32>)>,
    ) {
        let mut active_seats = Vec::new();
        for p in pointers
            .iter()
            .filter(|p| p.seat < MAX_OSC_POINTERS)
            .take(MAX_OSC_POINTERS)
        {
            active_seats.push(p.seat);
            let trig = if p.trigger { 1.0 } else { 0.0 };
            let r = f32::from(p.rgb[0]) / 255.0;
            let g = f32::from(p.rgb[1]) / 255.0;
            let b = f32::from(p.rgb[2]) / 255.0;
            out.push((
                format!("/lumap/stage/pointer/{}", p.seat),
                vec![p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0), 1.0, trig, r, g, b],
            ));
        }
        for gone in &self.prev_pointers {
            if !active_seats.contains(gone) {
                out.push((format!("/lumap/stage/pointer/{gone}"), vec![0.0; 7]));
            }
        }
        self.prev_pointers = active_seats;
    }

    /// Streams throttled `/lumap/stage/audio/beat`, `/lumap/stage/audio/energy`,
    /// `/lumap/stage/audio/bands` (`[low, mid, high]`) and `/lumap/stage/audio/heard` (1 for the
    /// sound of another program), emitting zeros once when audio stops.
    pub fn emit_stage_audio(
        &mut self,
        features: lumap_core::game::LiveAudioFeatures,
        now: Instant,
        out: &mut Vec<(String, Vec<f32>)>,
    ) {
        if features.active {
            if self
                .last_audio_osc
                .is_some_and(|prev| now.saturating_duration_since(prev) < AUDIO_OSC_INTERVAL)
            {
                return;
            }
            self.last_audio_osc = Some(now);
            self.audio_was_active = true;
            out.push((
                "/lumap/stage/audio/beat".to_string(),
                vec![features.beat.clamp(0.0, 1.0)],
            ));
            out.push((
                "/lumap/stage/audio/energy".to_string(),
                vec![features.energy.clamp(0.0, 1.0)],
            ));
            out.push((
                "/lumap/stage/audio/bands".to_string(),
                vec![
                    features.bands[0].clamp(0.0, 1.0),
                    features.bands[1].clamp(0.0, 1.0),
                    features.bands[2].clamp(0.0, 1.0),
                ],
            ));
            out.push((
                "/lumap/stage/audio/heard".to_string(),
                vec![f32::from(u8::from(features.heard))],
            ));
        } else if self.audio_was_active {
            self.audio_was_active = false;
            self.last_audio_osc = None;
            out.push(("/lumap/stage/audio/beat".to_string(), vec![0.0]));
            out.push(("/lumap/stage/audio/energy".to_string(), vec![0.0]));
            out.push(("/lumap/stage/audio/bands".to_string(), vec![0.0, 0.0, 0.0]));
            out.push(("/lumap/stage/audio/heard".to_string(), vec![0.0]));
        }
    }

    /// Emits `/lumap/stage/layout` live summary whenever the stage layout signature changes.
    pub fn emit_layout_if_changed(
        &mut self,
        kit: &lumap_core::game::StageKit,
        out: &mut Vec<(String, Vec<f32>)>,
    ) {
        let (addr, args) = lumap_core::game::stage_layout_osc_args(kit);
        if self.last_layout_sig.as_deref() != Some(args.as_slice()) {
            self.last_layout_sig = Some(args.clone());
            out.push((addr, args));
        }
    }

    /// Emits `/lumap/stage/audio/pointer/<n>` when controller gyro pointer audio is enabled.
    pub fn emit_pointer_audio(
        pointers: &[ControllerPointerOscSample],
        params: &lumap_core::game::PointerAudioParams,
        out: &mut Vec<(String, Vec<f32>)>,
    ) {
        if !params.enabled {
            return;
        }
        let layout = lumap_core::room_sound::active_room_layout();
        for p in pointers
            .iter()
            .filter(|p| p.seat < MAX_OSC_POINTERS)
            .take(MAX_OSC_POINTERS)
        {
            out.push(lumap_core::game::pointer_audio_osc_payload(
                p.seat, p.x, p.y, p.trigger, params, &layout,
            ));
        }
    }
}

/// Converts the active external depth mask in `seen` into a projector-space `BeamRaster`.
#[cfg(test)]
#[must_use]
pub(super) fn external_beam_dimming(
    seen: &vision::Seen,
    width: u32,
    height: u32,
) -> Option<lumap_render::scene::BeamRaster> {
    lumap_render::scene::BeamRaster::new(
        width,
        height,
        seen.depth.beam_dimming_bytes(width, height)?,
    )
}

/// Appends normalised `[x, y, w, h]` person avoidance rects from `seen.depth` into `clutter`.
#[cfg(test)]
pub(super) fn merge_depth_clutter(seen: &vision::Seen, clutter: &mut Vec<[f32; 4]>) {
    clutter.extend(seen.depth.person_clutter_rects());
}

fn trackers() -> &'static Mutex<HashMap<usize, OscStreamTracker>> {
    static TRACKERS: OnceLock<Mutex<HashMap<usize, OscStreamTracker>>> = OnceLock::new();
    TRACKERS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn hand_is_pinching(hand: &HandPose) -> bool {
    let wrist = hand.landmarks[0];
    let palm = wrist
        .distance(hand.landmarks[5])
        .max(wrist.distance(hand.landmarks[17]));
    if palm <= 1e-6 {
        return false;
    }
    hand.landmarks[4].distance(hand.landmarks[8]) / palm < 0.30
}

fn collect_hand_samples(
    seen: &vision::Seen,
    primary_pinching: bool,
    on_stage: impl Fn(Vec2) -> [f32; 2],
) -> Vec<HandOscSample> {
    let (w, h) = (f64::from(seen.size.0), f64::from(seen.size.1));
    let mut out = Vec::new();
    if w > 0.0 && h > 0.0 {
        for (idx, hand) in seen.hands.iter().take(MAX_OSC_HANDS).enumerate() {
            let tip = lumap_vision::gestures::pinch_point(hand);
            let stage = on_stage(tip);
            let pinch = if idx == 0 {
                primary_pinching
            } else {
                hand_is_pinching(hand)
            };
            out.push(HandOscSample {
                cam_x: (tip.x / w) as f32,
                cam_y: (tip.y / h) as f32,
                stage_x: stage[0],
                stage_y: stage[1],
                pinch,
                z_m: 0.0,
                confidence: (hand.score as f32).clamp(0.0, 1.0),
            });
        }
    }
    if seen.depth.active {
        for bh in &seen.depth.hands {
            if out.len() >= MAX_OSC_HANDS {
                break;
            }
            out.push(HandOscSample {
                cam_x: bh.x,
                cam_y: bh.y,
                stage_x: bh.x,
                stage_y: bh.y,
                pinch: bh.pinch,
                z_m: bh.z_m,
                confidence: bh.confidence,
            });
        }
    }
    out
}

impl LumapApp {
    /// Streams camera zones, light spots, multi-hand poses, wall touches, and viewer pose over
    /// UDP OSC to the active game, and steers the built-in game's paddle/cursor when one runs.
    pub(super) fn stream_game_vision_impl(&mut self, seen: &vision::Seen) {
        let (w, h) = (f64::from(seen.size.0), f64::from(seen.size.1));
        if self.editor.camera_plays_game() && w > 0.0 {
            let cam = self.vision.as_ref().map(|v| v.camera().to_string());
            let when = seen.at.unwrap_or_else(Instant::now);
            if let Some(hand) = lumap_vision::pointer::main_hand(&seen.hands) {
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
        let cam = self.vision.as_ref().map(|v| v.camera().to_string());
        if w > 0.0 && h > 0.0 {
            let light = seen.spot.map(|(at, s)| {
                (
                    self.editor.game_pointer_at(at, seen.size, cam.as_deref()),
                    s as f32,
                )
            });
            let news = self.editor.stage_osc(light, None);
            self.editor.game.pending_game_osc.extend(news);
            self.flush_phone_gamepad_osc();
        }
        let hands = collect_hand_samples(seen, pinching, |tip| {
            self.editor.game_pointer_at(tip, seen.size, cam.as_deref())
        });
        let mut touches: Vec<StageTouchEvent> = seen
            .depth
            .touches
            .iter()
            .map(StageTouchEvent::from_bridge)
            .collect();
        for id in &seen.staying {
            if !touches.iter().any(|t| t.id == *id) {
                let strength = seen
                    .zones
                    .iter()
                    .find(|(z, _)| z == id)
                    .map_or(1.0, |(_, v)| *v as f32);
                touches.push(StageTouchEvent::from_dwell(
                    id.clone(),
                    0.5,
                    0.5,
                    strength,
                    true,
                ));
            }
        }
        let pointers: Vec<ControllerPointerOscSample> = self
            .editor
            .controller_player_pointers()
            .into_iter()
            .map(|(seat, pos, trigger, rgb)| ControllerPointerOscSample {
                seat,
                x: pos[0],
                y: pos[1],
                trigger,
                rgb,
            })
            .collect();
        let fallback_point = fallback_controller_point(&pointers);
        let audio_features = self.editor.live_audio_features();
        let mut stage_kit = self.editor.stage_kit_for_engines();
        lumap_core::game::recompute_layout_profile(&mut stage_kit);
        let now = seen.at.unwrap_or_else(Instant::now);
        let key = std::ptr::from_ref(self) as usize;
        let mut osc_packets = {
            let mut map = trackers().lock().unwrap_or_else(PoisonError::into_inner);
            let tracker = map.entry(key).or_default();
            let mut pkts =
                tracker.build_packets_with_pointers(&hands, &touches, seen.depth.viewer, &pointers);
            tracker.emit_stage_audio(audio_features, now, &mut pkts);
            tracker.emit_layout_if_changed(&stage_kit, &mut pkts);
            OscStreamTracker::emit_pointer_audio(
                &pointers,
                &stage_kit.spatial_audio.pointer_audio,
                &mut pkts,
            );
            pkts.extend(self.editor.phone_pointer_osc_packets());
            pkts
        };
        if seen.depth.active {
            for j in &seen.depth.joints {
                osc_packets.push((
                    format!("/lumap/stage/body/{}/joint/{}", j.body_id, j.joint_index),
                    vec![j.x, j.y, j.z_m, j.confidence],
                ));
            }
        }
        self.send_vision_osc_packets(seen, osc_packets, fallback_point, w, h);
    }

    fn send_vision_osc_packets(
        &mut self,
        seen: &vision::Seen,
        extra: Vec<(String, Vec<f32>)>,
        fallback_point: Option<[f32; 3]>,
        w: f64,
        h: f64,
    ) {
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
            } else if let Some(args) = fallback_point {
                sender.send_floats("/lumap/point/0", &args);
                self.editor.game.osc_sent += 1;
                sent.push(("/lumap/point/0".into(), args.to_vec()));
            }
        } else if let Some(args) = fallback_point {
            sender.send_floats("/lumap/point/0", &args);
            self.editor.game.osc_sent += 1;
            sent.push(("/lumap/point/0".into(), args.to_vec()));
        }
        for (addr, args) in extra {
            sender.send_floats(&addr, &args);
            self.editor.game.osc_sent += 1;
            sent.push((addr, args));
        }
        for (addr, args) in sent {
            self.editor.note_osc(OscDir::Out, &addr, floats_text(&args));
        }
    }
}

/// Mirrors seat `0` (or first active controller pointer) onto `/lumap/point/0` when aiming
/// with trigger held and no camera torch/laser spot is visible.
#[must_use]
pub fn fallback_controller_point(pointers: &[ControllerPointerOscSample]) -> Option<[f32; 3]> {
    let pick = pointers
        .iter()
        .find(|p| p.seat == 0 && p.trigger)
        .or_else(|| pointers.iter().find(|p| p.trigger))?;
    Some([pick.x.clamp(0.0, 1.0), pick.y.clamp(0.0, 1.0), 1.0])
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use lumap_core::companion::{CellState, CompanionConfig, FollowCameraMode, SafeMap};
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::camera::{CameraBackend, CaptureSettings, FakeCamera};
    use lumap_sources::live_input::depth_bridge::{send_tcp_frame, DepthBridgeReceiver};
    use lumap_vision::depth_input::{
        encode_depth_frame, DepthMaskFrame, SensorKind, WATCHDOG_TIMEOUT_SECS,
    };
    use std::net::UdpSocket;
    use std::sync::Arc;
    use std::time::Duration;

    fn sample_hand(x: f32, y: f32, pinch: bool) -> HandOscSample {
        HandOscSample {
            cam_x: x,
            cam_y: y,
            stage_x: x,
            stage_y: y,
            pinch,
            z_m: 0.0,
            confidence: 0.92,
        }
    }

    #[test]
    fn emits_multi_hand_zero_one_and_caps_at_twelve_with_compatible_prefixes() {
        let mut tracker = OscStreamTracker::default();
        let many: Vec<HandOscSample> = (0..15)
            .map(|i| sample_hand(i as f32 * 0.05, 0.5, i % 2 == 0))
            .collect();
        let pkts = tracker.build_packets(&many, &[], None);
        // 12 hands * 2 addresses (/lumap/hand/<n> and /lumap/stage/hand/<n>).
        assert_eq!(pkts.len(), 24);
        assert_eq!(pkts[0].0, "/lumap/hand/0");
        assert_eq!(pkts[0].1.len(), 6);
        assert!((pkts[0].1[0] - 0.0).abs() < 1e-6);
        assert!((pkts[0].1[1] - 0.5).abs() < 1e-6);
        assert!((pkts[0].1[2] - 1.0).abs() < 1e-6);
        assert!((pkts[0].1[3] - 1.0).abs() < 1e-6);
        assert_eq!(pkts[1].0, "/lumap/stage/hand/0");
        assert_eq!(pkts[2].0, "/lumap/hand/1");
        assert_eq!(pkts[3].0, "/lumap/stage/hand/1");
        assert_eq!(pkts[22].0, "/lumap/hand/11");
        assert!(pkts.iter().all(|(a, _)| !a.ends_with("/12")));

        // Dropping to 1 hand emits zeroed `seen = 0` once for gone indices 1..12.
        let gone = tracker.build_packets(&[sample_hand(0.25, 0.75, false)], &[], None);
        assert_eq!(gone.iter().filter(|(a, _)| a == "/lumap/hand/1").count(), 1);
        let gone_hand_1 = gone.iter().find(|(a, _)| a == "/lumap/hand/1").unwrap();
        assert_eq!(gone_hand_1.1, vec![0.0; 6]);
    }

    #[test]
    fn emits_unified_stage_touch_and_smoothed_viewer_pose() {
        let mut tracker = OscStreamTracker::default();
        let two_cam = StageTouchEvent::from_two_camera_touch(
            "box",
            TouchState::Touch {
                u: 0.4,
                v: 0.6,
                distance_m: 0.015,
            },
        )
        .unwrap();
        let dwell = StageTouchEvent::from_dwell("btn", 0.1, 0.2, 0.95, true);
        let shadow = StageTouchEvent::from_shadow_touch("wall", 0.8, 0.3, 0.85, true);
        let pose = BridgeViewerPose {
            x: 1.0,
            y: 1.6,
            z: 2.5,
            yaw: 0.2,
            pitch: -0.1,
            seen: true,
        };
        let pkts = tracker.build_packets(&[], &[two_cam, dwell, shadow], Some(pose));
        let box_touch = pkts
            .iter()
            .find(|(a, _)| a == "/lumap/stage/touch/box")
            .unwrap();
        assert_eq!(box_touch.1, vec![0.4, 0.6, 0.015, 1.0]);
        assert!(pkts.iter().any(|(a, _)| a == "/lumap/stage/touch/btn"));
        assert!(pkts.iter().any(|(a, _)| a == "/lumap/stage/touch/wall"));
        let v0 = pkts
            .iter()
            .find(|(a, _)| a == "/lumap/stage/viewer/0")
            .unwrap();
        assert_eq!(v0.1, vec![1.0, 1.6, 2.5, 0.2, -0.1, 1.0]);

        // Smooths toward new viewer pose and sends `seen = 0` once when lost.
        let pose2 = BridgeViewerPose { x: 2.0, ..pose };
        let pkts2 = tracker.build_packets(&[], &[], Some(pose2));
        let v2 = pkts2
            .iter()
            .find(|(a, _)| a == "/lumap/stage/viewer/0")
            .unwrap();
        assert!(v2.1[0] > 1.0 && v2.1[0] < 2.0);
        // Touches disappeared -> emitted once with touching = 0.0.
        let released_box = pkts2
            .iter()
            .find(|(a, _)| a == "/lumap/stage/touch/box")
            .unwrap();
        assert_eq!(released_box.1[3], 0.0);

        let pkts3 = tracker.build_packets(&[], &[], None);
        let v3 = pkts3
            .iter()
            .find(|(a, _)| a == "/lumap/stage/viewer/0")
            .unwrap();
        assert_eq!(v3.1, vec![0.0; 6]);
    }

    #[test]
    fn external_depth_bridge_feeds_safemap_beam_dimming_and_vision_osc() {
        let rx = Arc::new(DepthBridgeReceiver::start(0, 0).unwrap());
        let tcp_addr = rx.tcp_addr();
        let udp_addr = rx.udp_addr();

        // Dark room camera (`[0, 0, 0, 255]`) so RGB camera sees pitch black.
        let fake = FakeCamera::solid("dark", 32, 18, [0, 0, 0, 255]);
        let stream = fake.open("dark", &CaptureSettings::default()).unwrap();
        let v = vision::Vision::start("dark", stream, None);
        *v.shared().depth_bridge.lock().unwrap() = Some(rx);
        v.want(vision::Wants {
            presence: true,
            ..vision::Wants::default()
        });

        let mut sil = vec![0u8; 32 * 18];
        for y in 4..14 {
            for x in 10..22 {
                sil[y * 32 + x] = 255;
            }
        }
        let wire = encode_depth_frame(&DepthMaskFrame {
            width: 32,
            height: 18,
            silhouette: sil,
            depth_mm: None,
            sensor: SensorKind::KinectV2,
            timestamp_ms: 100,
        })
        .unwrap();
        send_tcp_frame(tcp_addr, &wire).unwrap();

        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut osc_touch = Vec::new();
        osc_touch.extend_from_slice(b"/lumap/bridge/touch/wall\0\0\0\0");
        osc_touch.extend_from_slice(b",ffff\0\0\0");
        for val in [0.5f32, 0.5, 0.02, 1.0] {
            osc_touch.extend_from_slice(&val.to_be_bytes());
        }
        udp.send_to(&osc_touch, udp_addr).unwrap();

        let deadline = Instant::now() + Duration::from_secs(4);
        let seen = loop {
            let s = v.seen();
            if s.depth.active && !s.depth.touches.is_empty() {
                break s;
            }
            assert!(
                Instant::now() < deadline,
                "depth bridge did not arrive: {s:?}"
            );
            std::thread::sleep(Duration::from_millis(15));
        };
        assert!(
            !seen.cannot_see,
            "depth silhouette gives presence in dark room"
        );
        assert!(seen.presence.unwrap().energy > 0.1);

        // SafeMap avoidance from external person silhouette mask.
        let mut clutter = Vec::new();
        merge_depth_clutter(&seen, &mut clutter);
        assert!(!clutter.is_empty());
        let map = SafeMap::build_with_clutter(
            &CompanionConfig::default(),
            &[("wall".into(), [0.0, 0.0, 1.0, 1.0])],
            None,
            None,
            &clutter,
        );
        assert!(map.cells.contains(&CellState::AutoClutter));

        // Beam dimming raster from external person silhouette mask.
        let beam = external_beam_dimming(&seen, 32, 18).unwrap();
        assert_eq!(beam.data[9 * 32 + 16], 255);
        assert_eq!(beam.data[0], 0);

        // Watchdog fallback verified deterministically at 1.5 s.
        let mut ingest = lumap_vision::depth_input::DepthIngestState::default();
        ingest.ingest_frame(DepthMaskFrame::new(4, 4, vec![255; 16]), 0.0);
        assert!(ingest.tick_watchdog(WATCHDOG_TIMEOUT_SECS));
        assert!(!ingest.active);
    }

    #[test]
    fn companion_watching_receives_projected_light_floor_in_spot_inputs() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor
            .scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        let t0 = Instant::now();
        assert!(app.spot_inputs(t0).is_empty());
        app.editor.project.companion.enabled = true;
        app.editor.project.companion.follow_camera = FollowCameraMode::BesideUser;
        let told = app.spot_inputs(t0);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].projector, "left");
    }

    #[test]
    fn controller_pointer_emits_stage_pointer_and_falls_back_to_point_zero() {
        let mut tracker = OscStreamTracker::default();
        let pads = vec![
            ControllerPointerOscSample {
                seat: 0,
                x: 0.25,
                y: 0.75,
                trigger: true,
                rgb: [232, 111, 44],
            },
            ControllerPointerOscSample {
                seat: 1,
                x: 0.80,
                y: 0.40,
                trigger: false,
                rgb: [56, 189, 248],
            },
        ];
        let pkts = tracker.build_packets_with_pointers(&[], &[], None, &pads);
        let p0 = pkts
            .iter()
            .find(|(a, _)| a == "/lumap/stage/pointer/0")
            .unwrap();
        assert_eq!(p0.1.len(), 7);
        assert!((p0.1[0] - 0.25).abs() < 1e-6);
        assert!((p0.1[1] - 0.75).abs() < 1e-6);
        assert_eq!(p0.1[2], 1.0);
        assert_eq!(p0.1[3], 1.0);
        assert!((p0.1[4] - 232.0 / 255.0).abs() < 1e-4);

        let p1 = pkts
            .iter()
            .find(|(a, _)| a == "/lumap/stage/pointer/1")
            .unwrap();
        assert_eq!(p1.1[2], 1.0);
        assert_eq!(p1.1[3], 0.0);

        let fb = fallback_controller_point(&pads).unwrap();
        assert_eq!(fb, [0.25, 0.75, 1.0]);

        // Removing pointers emits a zero clear packet once per departed seat.
        let cleared = tracker.build_packets_with_pointers(&[], &[], None, &[]);
        assert_eq!(
            cleared
                .iter()
                .find(|(a, _)| a == "/lumap/stage/pointer/0")
                .unwrap()
                .1,
            vec![0.0; 7]
        );
        assert_eq!(
            cleared
                .iter()
                .find(|(a, _)| a == "/lumap/stage/pointer/1")
                .unwrap()
                .1,
            vec![0.0; 7]
        );
    }

    #[test]
    fn vision_osc_throttles_audio_emits_layout_on_change_and_places_sound() {
        let mut tracker = OscStreamTracker::default();
        let t0 = Instant::now();
        let features = lumap_core::game::LiveAudioFeatures {
            beat: 0.9,
            energy: 0.65,
            bands: [0.8, 0.5, 0.3],
            active: true,
            heard: false,
        };
        let mut out = Vec::new();
        tracker.emit_stage_audio(features, t0, &mut out);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].0, "/lumap/stage/audio/beat");
        assert_eq!(out[1].0, "/lumap/stage/audio/energy");
        assert_eq!(out[2].0, "/lumap/stage/audio/bands");
        assert_eq!(out[2].1, vec![0.8, 0.5, 0.3]);
        assert_eq!(out[3], ("/lumap/stage/audio/heard".to_string(), vec![0.0]));

        // Within AUDIO_OSC_INTERVAL it is throttled.
        let mut throttled = Vec::new();
        tracker.emit_stage_audio(features, t0 + Duration::from_millis(10), &mut throttled);
        assert!(throttled.is_empty());

        // After AUDIO_OSC_INTERVAL it emits again, then zeroes once when stopped.
        let mut after = Vec::new();
        tracker.emit_stage_audio(features, t0 + AUDIO_OSC_INTERVAL, &mut after);
        assert_eq!(after.len(), 4);

        let mut stopped = Vec::new();
        tracker.emit_stage_audio(
            lumap_core::game::LiveAudioFeatures::default(),
            t0 + AUDIO_OSC_INTERVAL * 2,
            &mut stopped,
        );
        assert_eq!(stopped.len(), 4);
        assert_eq!(stopped[2].1, vec![0.0, 0.0, 0.0]);

        // Layout emits once until changed.
        let mut proj = demo_project();
        let kit1 = lumap_core::game::build_stage_kit(&proj);
        let mut l1 = Vec::new();
        tracker.emit_layout_if_changed(&kit1, &mut l1);
        assert_eq!(l1.len(), 1);
        assert_eq!(l1[0].0, "/lumap/stage/layout");
        let mut l2 = Vec::new();
        tracker.emit_layout_if_changed(&kit1, &mut l2);
        assert!(l2.is_empty());
        proj.game.set_surface_role("wall-left", Some("door"));
        let kit2 = lumap_core::game::build_stage_kit(&proj);
        tracker.emit_layout_if_changed(&kit2, &mut l2);
        assert_eq!(l2.len(), 1);

        // /game/sound/place queues spatialized GameSound and OSC mix guidance.
        let mut ed = Editor::new(demo_project(), None);
        assert!(
            ed.game_sound_place_control(&lumap_core::params::ParamValue::Text(
                "brick 0.15 0.5 0.85".into()
            ))
        );
        let sfx = ed.take_game_sfx();
        assert_eq!(sfx.len(), 1);
        assert_eq!(sfx[0].at, Some([0.15, 0.5]));
        assert!(ed
            .game
            .pending_game_osc
            .iter()
            .any(|(a, args)| a == "/lumap/stage/audio/mix" && args[0] < -0.5));
    }
}
