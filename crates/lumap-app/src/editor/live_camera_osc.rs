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
/// First OSC hand index reserved for external depth-bridge hands so they never collide with
/// webcam hands (`0..BRIDGE_HAND_INDEX_BASE`).
pub const BRIDGE_HAND_INDEX_BASE: usize = 6;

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
    prev_bridge_hands: Vec<usize>,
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

    fn emit_bridge_hands(
        &mut self,
        hands: &[(usize, HandOscSample)],
        out: &mut Vec<(String, Vec<f32>)>,
    ) {
        let mut active = Vec::with_capacity(hands.len());
        for &(slot, h) in hands {
            if !(BRIDGE_HAND_INDEX_BASE..MAX_OSC_HANDS).contains(&slot) {
                continue;
            }
            active.push(slot);
            let pinch = if h.pinch { 1.0 } else { 0.0 };
            out.push((
                format!("/lumap/hand/{slot}"),
                vec![h.cam_x, h.cam_y, pinch, 1.0, h.z_m, h.confidence],
            ));
            out.push((
                format!("/lumap/stage/hand/{slot}"),
                vec![h.stage_x, h.stage_y, pinch, 1.0, h.z_m, h.confidence],
            ));
        }
        for gone in &self.prev_bridge_hands {
            if !active.contains(gone) {
                out.push((format!("/lumap/hand/{gone}"), vec![0.0; 6]));
                out.push((format!("/lumap/stage/hand/{gone}"), vec![0.0; 6]));
            }
        }
        self.prev_bridge_hands = active;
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

    /// Streams throttled `/lumap/stage/audio/beat`, `/lumap/stage/audio/energy`, and
    /// `/lumap/stage/audio/bands` (`[low, mid, high]`), emitting zeros once when audio stops.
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
        } else if self.audio_was_active {
            self.audio_was_active = false;
            self.last_audio_osc = None;
            out.push(("/lumap/stage/audio/beat".to_string(), vec![0.0]));
            out.push(("/lumap/stage/audio/energy".to_string(), vec![0.0]));
            out.push(("/lumap/stage/audio/bands".to_string(), vec![0.0, 0.0, 0.0]));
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
    let cap = if seen.depth.active {
        BRIDGE_HAND_INDEX_BASE
    } else {
        MAX_OSC_HANDS
    };
    let mut out = Vec::new();
    if w > 0.0 && h > 0.0 {
        for (idx, hand) in seen.hands.iter().take(cap).enumerate() {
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
    out
}

/// Collects depth-bridge hands in their own fixed OSC slots (`BRIDGE_HAND_INDEX_BASE + bh.id`),
/// mapped through `on_stage`. Returns empty until a scan exists so uncalibrated coordinates are
/// never sent as stage positions.
fn collect_bridge_hand_samples(
    seen: &vision::Seen,
    has_scan: bool,
    on_stage: impl Fn(Vec2) -> [f32; 2],
) -> Vec<(usize, HandOscSample)> {
    let (w, h) = (f64::from(seen.size.0), f64::from(seen.size.1));
    if !seen.depth.active || !has_scan || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    seen.depth
        .hands
        .iter()
        .filter_map(|bh| {
            let slot = BRIDGE_HAND_INDEX_BASE + bh.id as usize;
            if slot >= MAX_OSC_HANDS {
                return None;
            }
            let stage = on_stage(Vec2::new(f64::from(bh.x) * w, f64::from(bh.y) * h));
            Some((
                slot,
                HandOscSample {
                    cam_x: bh.x,
                    cam_y: bh.y,
                    stage_x: stage[0],
                    stage_y: stage[1],
                    pinch: bh.pinch,
                    z_m: bh.z_m,
                    confidence: bh.confidence,
                },
            ))
        })
        .collect()
}

impl LumapApp {
    /// Streams camera zones, light spots, multi-hand poses, wall touches, and viewer pose over
    /// UDP OSC to the active game, and steers the built-in game's paddle/cursor when one runs.
    #[allow(
        clippy::too_many_lines,
        reason = "streams zones, light, hands, touches, and viewer OSC in one pass"
    )]
    pub(super) fn stream_game_vision_impl(&mut self, seen: &vision::Seen) {
        let (w, h) = (f64::from(seen.size.0), f64::from(seen.size.1));
        if self.editor.camera_plays_game() {
            let cam = self.vision.as_ref().map(|v| v.camera().to_string());
            let when = seen.at.unwrap_or_else(Instant::now);
            let depth_pt = seen
                .depth
                .active
                .then(|| {
                    seen.depth
                        .touches
                        .iter()
                        .find(|t| t.touching)
                        .map(|t| [t.x, t.y])
                        .or_else(|| {
                            seen.depth
                                .hands
                                .iter()
                                .max_by(|a, b| a.confidence.total_cmp(&b.confidence))
                                .map(|bh| [bh.x, bh.y])
                        })
                })
                .flatten();
            if w > 0.0 {
                if let Some(hand) = lumap_vision::pointer::main_hand(&seen.hands) {
                    let tip = lumap_vision::gestures::pinch_point(hand);
                    let at = self.editor.game_pointer_at(tip, seen.size, cam.as_deref());
                    self.editor.camera_points(at, when);
                } else if let Some([dx, dy]) = depth_pt {
                    let tip = Vec2::new(f64::from(dx) * w, f64::from(dy) * h);
                    let at = self.editor.game_pointer_at(tip, seen.size, cam.as_deref());
                    self.editor.camera_points(at, when);
                } else if let Some((pos, _)) = seen.spot {
                    let at = self.editor.game_pointer_at(pos, seen.size, cam.as_deref());
                    self.editor.camera_sees_light(at, when);
                }
            } else if let Some([dx, dy]) = depth_pt {
                self.editor.camera_points([dx, dy], when);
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
        let has_scan = !self.editor.scans.ready().is_empty();
        let hands = collect_hand_samples(seen, pinching, |tip| {
            self.editor.game_pointer_at(tip, seen.size, cam.as_deref())
        });
        let bridge_hands = collect_bridge_hand_samples(seen, has_scan, |tip| {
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
            tracker.emit_bridge_hands(&bridge_hands, &mut pkts);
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
#[path = "live_camera_osc_tests.rs"]
mod tests;
