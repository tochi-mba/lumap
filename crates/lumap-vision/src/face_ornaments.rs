//! Wall-behind-you face ornaments (`face-halo-wings-and-crown`): Wings, Halo, Crown,
//! Antlers, and Speech bubble anchored to a followed [`FacePose`].
//!
//! Privacy invariant: **zero persistence**. None of the types here implement `Serialize` or
//! `Deserialize`; face positions and anchors stay strictly in memory on this computer.
//!
//! Safety invariants (Decision D1):
//! - Reuses [`EyePatchPair::for_face`] on every single pixel sample so no ornament ever lights
//!   either eye core (no switch to turn it off).
//! - Brightness defaults to [`DEFAULT_SKIN_CAP`] and never exceeds [`MAX_SKIN_CAP`] (never full
//!   white).
//! - Sharp brightening steps are limited to [`MAX_FLASH_STEPS_PER_SEC`] (3) per 1.0 s window.
//! - Supports up to [`MAX_ORNAMENT_PEOPLE`] (4) guests at once with the plain note
//!   [`FOUR_AT_A_TIME_MSG`] when more are present.

use crate::face_follow::{
    EyePatchPair, FacePose, DEFAULT_SKIN_CAP, MAX_FLASH_STEPS_PER_SEC, MAX_SKIN_CAP,
    SHARP_STEP_THRESHOLD,
};
use std::collections::VecDeque;

/// Maximum number of people who wear ornaments simultaneously.
pub const MAX_ORNAMENT_PEOPLE: usize = 4;
/// Unfold/fold ease duration in seconds when a person arrives or leaves.
pub const UNFOLD_SECS: f32 = 1.0;
/// Tile-row heading in the Library.
pub const BEHIND_ME_ROW_LABEL: &str = "Behind me";
/// One-time setup instruction shown on the card and wall.
pub const STAND_ONE_STEP_PROMPT: &str = "Stand one step from the wall.";
/// Plain card note shown when more than four faces are visible.
pub const FOUR_AT_A_TIME_MSG: &str = "Four at a time";

/// Which ornament is drawn on the wall behind a followed face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrnamentKind {
    /// Two unfolding soft wings behind the shoulders.
    Wings,
    /// Thin glowing elliptical ring floating above the head.
    Halo,
    /// Five-point crown resting above the brow.
    Crown,
    /// Symmetrical branching antlers behind the head.
    Antlers,
    /// Soft speech bubble showing what the companion heard (only when allowed).
    SpeechBubble,
}

impl OrnamentKind {
    /// All five ornaments in tile-row order.
    pub const ALL: [Self; 5] = [
        Self::Wings,
        Self::Halo,
        Self::Crown,
        Self::Antlers,
        Self::SpeechBubble,
    ];

    /// Plain tile name shown under **Behind me**.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Wings => "Wings",
            Self::Halo => "Halo",
            Self::Crown => "Crown",
            Self::Antlers => "Antlers",
            Self::SpeechBubble => "Speech bubble",
        }
    }
}

/// Optional gate controlling whether [`OrnamentKind::SpeechBubble`] may appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BubbleGate {
    /// True when the companion and its microphone are both switched on.
    pub companion_and_mic_on: bool,
    /// True when "Friends are here" privacy mode is active (suppresses speech bubble).
    pub friends_are_here: bool,
}

impl BubbleGate {
    /// Returns `true` only when the speech bubble is allowed to draw.
    #[must_use]
    pub const fn allows_bubble(self) -> bool {
        self.companion_and_mic_on && !self.friends_are_here
    }
}

/// Anchored wall positions computed from a [`FacePose`] and its [`crate::face_follow::HeadTurn`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrnamentAnchor {
    /// Midpoint between both eyes `[x, y]`.
    pub head_center: [f32; 2],
    /// Centre of the floating halo ring `[x, y]`.
    pub halo_center: [f32; 2],
    /// Base of the crown / antlers above the brow `[x, y]`.
    pub brow_center: [f32; 2],
    /// Left shoulder wing root `[x, y]`.
    pub shoulder_left: [f32; 2],
    /// Right shoulder wing root `[x, y]`.
    pub shoulder_right: [f32; 2],
    /// Centre of the side speech bubble `[x, y]`.
    pub bubble_center: [f32; 2],
    /// Scale unit derived from apparent face width (pixels).
    pub scale_px: f32,
    /// Roll tilt angle in radians.
    pub roll_rad: f32,
    /// Horizontal parallax shift derived from head yaw (pixels).
    pub yaw_offset_px: f32,
}

impl OrnamentAnchor {
    /// Computes placement points scaled and tilted to match `face`.
    #[must_use]
    pub fn from_face(face: &FacePose) -> Self {
        let mid_x = 0.5 * (face.left_eye[0] + face.right_eye[0]);
        let mid_y = 0.5 * (face.left_eye[1] + face.right_eye[1]);
        let scale = if face.face_width_px.is_finite() {
            face.face_width_px.max(24.0)
        } else {
            face.inter_ocular_px() * 2.4
        };
        let roll = if face.turn.roll_rad.is_finite() {
            face.turn.roll_rad.clamp(-0.8, 0.8)
        } else {
            0.0
        };
        let yaw = if face.turn.yaw_rad.is_finite() {
            face.turn.yaw_rad.clamp(-0.9, 0.9)
        } else {
            0.0
        };
        let yaw_shift = yaw.sin() * scale * 0.28;
        let rot = |lx: f32, ly: f32| -> [f32; 2] {
            let (s, c) = (roll.sin(), roll.cos());
            [mid_x + lx * c - ly * s, mid_y + lx * s + ly * c]
        };
        Self {
            head_center: [mid_x, mid_y],
            halo_center: rot(yaw_shift * 0.6, -scale * 0.92),
            brow_center: rot(yaw_shift * 0.4, -scale * 0.56),
            shoulder_left: [mid_x - scale * 0.72, mid_y + scale * 1.15],
            shoulder_right: [mid_x + scale * 0.72, mid_y + scale * 1.15],
            bubble_center: [mid_x + scale * 1.25, mid_y - scale * 0.55],
            scale_px: scale,
            roll_rad: roll,
            yaw_offset_px: yaw_shift,
        }
    }
}

/// Evaluates the raw ornament shape brightness (`0.0..=1.0`) at `point` before eye-patch masking.
#[must_use]
pub fn raw_shape_intensity(
    kind: OrnamentKind,
    anchor: &OrnamentAnchor,
    point: [f32; 2],
    unfold: f32,
    beat_pulse: f32,
) -> f32 {
    let open = if unfold.is_finite() {
        unfold.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if open <= 0.001 {
        return 0.0;
    }
    let pulse = if beat_pulse.is_finite() {
        beat_pulse.clamp(0.0, 0.35)
    } else {
        0.0
    };
    let s = anchor.scale_px;
    let raw = match kind {
        OrnamentKind::Halo => sample_halo(anchor, point, s),
        OrnamentKind::Wings => sample_wings(anchor, point, s, open, pulse),
        OrnamentKind::Crown => sample_crown(anchor, point, s),
        OrnamentKind::Antlers => sample_antlers(anchor, point, s),
        OrnamentKind::SpeechBubble => sample_bubble(anchor, point, s),
    };
    (raw * open * (1.0 + pulse * 0.45)).clamp(0.0, 1.0)
}

/// Per-sample rendering parameters passed to [`sample_ornament_safe`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrnamentDrawParams {
    /// Unfold amount (`0.0..=1.0`).
    pub unfold: f32,
    /// Optional music beat pulse (`0.0..=0.35`).
    pub beat_pulse: f32,
    /// Maximum allowed brightness (`0.0..=MAX_SKIN_CAP`).
    pub brightness_cap: f32,
    /// Privacy gate for [`OrnamentKind::SpeechBubble`].
    pub bubble_gate: BubbleGate,
}

impl Default for OrnamentDrawParams {
    fn default() -> Self {
        Self {
            unfold: 1.0,
            beat_pulse: 0.0,
            brightness_cap: DEFAULT_SKIN_CAP,
            bubble_gate: BubbleGate::default(),
        }
    }
}

/// Samples ornament brightness at `point` with **mandatory** always-on eye-patch exclusion and
/// skin brightness capping.
///
/// Guarantees `0.0` everywhere inside either eye core of `face` regardless of `kind`.
#[must_use]
pub fn sample_ornament_safe(
    kind: OrnamentKind,
    face: &FacePose,
    speed_px_per_sec: f32,
    point: [f32; 2],
    params: OrnamentDrawParams,
) -> f32 {
    if kind == OrnamentKind::SpeechBubble && !params.bubble_gate.allows_bubble() {
        return 0.0;
    }
    if !point[0].is_finite() || !point[1].is_finite() {
        return 0.0;
    }
    let cap = if params.brightness_cap.is_finite() {
        params.brightness_cap.clamp(0.0, MAX_SKIN_CAP)
    } else {
        DEFAULT_SKIN_CAP
    };
    let anchor = OrnamentAnchor::from_face(face);
    let raw = raw_shape_intensity(kind, &anchor, point, params.unfold, params.beat_pulse);
    let eyes = EyePatchPair::for_face(face, speed_px_per_sec);
    let eye_mask = eyes.light_multiplier(point);
    (raw * cap * eye_mask).clamp(0.0, cap)
}

/// Sliding-window 3 Hz brightness-rise limiter for ornaments (reuses `face_follow` limits).
#[derive(Debug, Clone, Default)]
pub struct OrnamentFlashGuard {
    rises: VecDeque<f64>,
    prev_level: f32,
}

impl OrnamentFlashGuard {
    /// Creates a new flash guard starting from dark (`0.0`).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Limits `requested` (`0.0..=MAX_SKIN_CAP`) at timestamp `now_secs`.
    pub fn limit(&mut self, requested: f32, now_secs: f64) -> f32 {
        let target = if requested.is_finite() {
            requested.clamp(0.0, MAX_SKIN_CAP)
        } else {
            0.0
        };
        if !now_secs.is_finite() {
            return self.prev_level;
        }
        while let Some(&front) = self.rises.front() {
            if now_secs - front > 1.0 {
                self.rises.pop_front();
            } else {
                break;
            }
        }
        let delta = target - self.prev_level;
        if delta >= SHARP_STEP_THRESHOLD {
            if self.rises.len() >= MAX_FLASH_STEPS_PER_SEC {
                return self.prev_level;
            }
            self.rises.push_back(now_secs);
        }
        self.prev_level = target;
        target
    }

    /// Clears output immediately (used for blackout `B`).
    pub fn blackout(&mut self) {
        self.prev_level = 0.0;
        self.rises.clear();
    }
}

/// Assignment binding one tracked guest slot (`1..=4`) to one ornament anchor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssignedOrnament {
    /// Stable slot id (`1..=4`).
    pub slot: u8,
    /// Matched index inside the input `faces` slice.
    pub face_index: usize,
    /// Head centre `[x, y]` of the matched face.
    pub head_center: [f32; 2],
    /// Computed ornament anchor for this face.
    pub anchor: OrnamentAnchor,
}

/// Output of [`assign_ornaments`].
#[derive(Debug, Clone, PartialEq)]
pub struct AssignmentBatch {
    /// Up to [`MAX_ORNAMENT_PEOPLE`] matched guest ornaments.
    pub items: Vec<AssignedOrnament>,
    /// Plain note ([`FOUR_AT_A_TIME_MSG`]) when more than four faces are visible.
    pub status_note: Option<&'static str>,
}

/// Matches visible `faces` to persistent previous slot centres (nearest-neighbour) so each
/// guest keeps their own halo over the right head without identity storage.
#[must_use]
pub fn assign_ornaments(faces: &[FacePose], prev_slots: &[(u8, [f32; 2])]) -> AssignmentBatch {
    let status_note = (faces.len() > MAX_ORNAMENT_PEOPLE).then_some(FOUR_AT_A_TIME_MSG);
    let take_n = faces.len().min(MAX_ORNAMENT_PEOPLE);
    let mut used_slots = [false; MAX_ORNAMENT_PEOPLE];
    let mut used_faces = vec![false; take_n];
    let mut items = Vec::with_capacity(take_n);

    let anchors: Vec<OrnamentAnchor> = faces
        .iter()
        .take(take_n)
        .map(OrnamentAnchor::from_face)
        .collect();

    // Pass 1: preserve previous slot bindings by nearest head centre.
    let mut pairs: Vec<(f32, usize, u8)> = Vec::new();
    for &(slot, prev_pos) in prev_slots {
        let s_idx = usize::from(slot.saturating_sub(1));
        if s_idx >= MAX_ORNAMENT_PEOPLE {
            continue;
        }
        for (fi, anchor) in anchors.iter().enumerate() {
            let d =
                (anchor.head_center[0] - prev_pos[0]).hypot(anchor.head_center[1] - prev_pos[1]);
            if d.is_finite() {
                pairs.push((d, fi, slot));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, fi, slot) in pairs {
        let s_idx = usize::from(slot.saturating_sub(1));
        if !used_faces[fi] && !used_slots[s_idx] {
            used_faces[fi] = true;
            used_slots[s_idx] = true;
            items.push(AssignedOrnament {
                slot,
                face_index: fi,
                head_center: anchors[fi].head_center,
                anchor: anchors[fi],
            });
        }
    }
    // Pass 2: assign remaining faces to lowest free slots.
    for (fi, anchor) in anchors.iter().enumerate() {
        if used_faces[fi] {
            continue;
        }
        let free = used_slots.iter().position(|&u| !u);
        if let Some(s_idx) = free {
            used_slots[s_idx] = true;
            items.push(AssignedOrnament {
                slot: (s_idx + 1) as u8,
                face_index: fi,
                head_center: anchor.head_center,
                anchor: *anchor,
            });
        }
    }
    items.sort_by_key(|item| item.slot);
    AssignmentBatch { items, status_note }
}

fn to_local(origin: [f32; 2], point: [f32; 2], roll: f32) -> [f32; 2] {
    let dx = point[0] - origin[0];
    let dy = point[1] - origin[1];
    let (s, c) = (roll.sin(), roll.cos());
    [dx * c + dy * s, -dx * s + dy * c]
}

fn sample_halo(anchor: &OrnamentAnchor, point: [f32; 2], s: f32) -> f32 {
    let [lx, ly] = to_local(anchor.halo_center, point, anchor.roll_rad);
    let rx = (s * 0.56).max(6.0);
    let ry = (s * 0.14).max(3.0);
    let ring = (lx / rx).hypot(ly / ry);
    let thick = 0.22;
    (1.0 - (ring - 1.0).abs() / thick).clamp(0.0, 1.0)
}

fn sample_wings(anchor: &OrnamentAnchor, point: [f32; 2], s: f32, open: f32, pulse: f32) -> f32 {
    let span = s * (0.65 + 0.95 * open) * (1.0 + pulse * 0.35);
    let wing_h = s * (0.55 + 0.35 * open);
    let test = |root: [f32; 2], dir: f32| -> f32 {
        let dx = (point[0] - root[0]) * dir;
        let dy = point[1] - root[1];
        if dx < 0.0 || dx > span {
            return 0.0;
        }
        let t = dx / span.max(1.0);
        let lift = -wing_h * (t * std::f32::consts::PI * 0.72).sin();
        let half_t = wing_h * (0.34 - 0.18 * t);
        let dist = (dy - lift).abs();
        (1.0 - dist / half_t.max(2.0)).clamp(0.0, 1.0)
    };
    test(anchor.shoulder_left, -1.0).max(test(anchor.shoulder_right, 1.0))
}

fn sample_crown(anchor: &OrnamentAnchor, point: [f32; 2], s: f32) -> f32 {
    let [lx, ly] = to_local(anchor.brow_center, point, anchor.roll_rad);
    let half_w = s * 0.48;
    if lx.abs() > half_w || ly > 4.0 {
        return 0.0;
    }
    let u = (lx / half_w + 1.0) * 0.5;
    let peak = s * (0.22 + 0.24 * ((u * std::f32::consts::PI * 4.0).cos().abs()));
    if -ly <= peak {
        let edge = 1.0 - ((-ly - peak).abs() / (s * 0.12).max(2.0)).clamp(0.0, 1.0);
        let band = if -ly <= s * 0.14 { 0.85 } else { 0.65 };
        edge.max(band)
    } else {
        0.0
    }
}

fn sample_antlers(anchor: &OrnamentAnchor, point: [f32; 2], s: f32) -> f32 {
    let [lx, ly] = to_local(anchor.brow_center, point, anchor.roll_rad);
    let ax = lx.abs();
    let base = [s * 0.24, -s * 0.04];
    let tip = [s * 0.78, -s * 0.78];
    let main_d = seg_dist([ax, ly], base, tip);
    let tine1 = seg_dist([ax, ly], [s * 0.44, -s * 0.30], [s * 0.36, -s * 0.64]);
    let tine2 = seg_dist([ax, ly], [s * 0.58, -s * 0.48], [s * 0.82, -s * 0.52]);
    let d = main_d.min(tine1).min(tine2);
    let width = (s * 0.08).max(2.5);
    (1.0 - d / width).clamp(0.0, 1.0)
}

fn sample_bubble(anchor: &OrnamentAnchor, point: [f32; 2], s: f32) -> f32 {
    let dx = (point[0] - anchor.bubble_center[0]) / (s * 0.55).max(8.0);
    let dy = (point[1] - anchor.bubble_center[1]) / (s * 0.34).max(6.0);
    let d = dx.hypot(dy);
    (1.0 - ((d - 0.82) / 0.25).clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

fn seg_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len2 = abx * abx + aby * aby;
    if len2 <= 1e-6 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
    (p[0] - (a[0] + abx * t)).hypot(p[1] - (a[1] + aby * t))
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::face_follow::HeadTurn;

    fn make_face(cx: f32, cy: f32, width: f32, roll_rad: f32) -> FacePose {
        let half_eye = width * 0.20;
        FacePose {
            outline: vec![[cx - width * 0.5, cy], [cx + width * 0.5, cy]],
            left_eye: [cx - half_eye, cy],
            right_eye: [cx + half_eye, cy],
            left_brow: [[cx - width * 0.1, cy - 12.0], [cx - width * 0.3, cy - 10.0]],
            right_brow: [[cx + width * 0.1, cy - 12.0], [cx + width * 0.3, cy - 10.0]],
            nose_tip: [cx, cy + width * 0.15],
            mouth_left: [cx - width * 0.15, cy + width * 0.3],
            mouth_right: [cx + width * 0.15, cy + width * 0.3],
            turn: HeadTurn {
                yaw_rad: 0.0,
                pitch_rad: 0.0,
                roll_rad,
            },
            face_width_px: width,
            confidence: 0.95,
        }
    }

    #[test]
    fn halo_wings_crown_antlers_and_bubble_follow_head_turn_and_scale() {
        let small = OrnamentAnchor::from_face(&make_face(200.0, 200.0, 60.0, 0.0));
        let large = OrnamentAnchor::from_face(&make_face(200.0, 200.0, 120.0, 0.0));
        assert!(large.halo_center[1] < small.halo_center[1]);

        let tilted = OrnamentAnchor::from_face(&make_face(200.0, 200.0, 100.0, 0.35));
        assert!(tilted.halo_center[0] > 200.0);

        let halo_rim = [
            tilted.halo_center[0] + 56.0 * 0.35_f32.cos(),
            tilted.halo_center[1] + 56.0 * 0.35_f32.sin(),
        ];
        assert!(raw_shape_intensity(OrnamentKind::Halo, &tilted, halo_rim, 1.0, 0.0) > 0.5);
        assert!(
            raw_shape_intensity(OrnamentKind::Crown, &small, small.brow_center, 1.0, 0.0) > 0.5
        );
        assert!(
            raw_shape_intensity(
                OrnamentKind::Wings,
                &small,
                [small.shoulder_left[0] - 25.0, small.shoulder_left[1] - 18.0],
                1.0,
                0.0
            ) > 0.1
        );
        assert!(
            raw_shape_intensity(
                OrnamentKind::Antlers,
                &small,
                [small.brow_center[0] + 15.0, small.brow_center[1] - 3.0],
                1.0,
                0.0
            ) > 0.5
        );
    }

    #[test]
    fn eye_patches_always_block_light_on_every_ornament() {
        let face = make_face(300.0, 220.0, 100.0, 0.0);
        let params = OrnamentDrawParams {
            unfold: 1.0,
            beat_pulse: 0.25,
            brightness_cap: MAX_SKIN_CAP,
            bubble_gate: BubbleGate {
                companion_and_mic_on: true,
                friends_are_here: false,
            },
        };
        for kind in OrnamentKind::ALL {
            for eye in [face.left_eye, face.right_eye] {
                let v = sample_ornament_safe(kind, &face, 0.0, eye, params);
                assert_eq!(v, 0.0, "{kind:?} lit eye core at {eye:?}");
            }
        }
    }

    #[test]
    fn brightness_never_exceeds_skin_cap_and_flash_guard_limits_three_hz() {
        let face = make_face(300.0, 220.0, 100.0, 0.0);
        let anchor = OrnamentAnchor::from_face(&face);
        let params = OrnamentDrawParams {
            unfold: 1.0,
            beat_pulse: 0.35,
            brightness_cap: 1.0,
            bubble_gate: BubbleGate {
                companion_and_mic_on: true,
                friends_are_here: false,
            },
        };
        let rim = [anchor.halo_center[0] + 56.0, anchor.halo_center[1]];
        let v = sample_ornament_safe(OrnamentKind::Halo, &face, 0.0, rim, params);
        assert!(v <= MAX_SKIN_CAP + 1e-6);

        let mut fg = OrnamentFlashGuard::new();
        let mut rises = 0usize;
        let mut prev = 0.0f32;
        for i in 0..10 {
            let t = f64::from(i) * 0.08;
            let req = if i % 2 == 0 { 0.33 } else { 0.0 };
            let out = fg.limit(req, t);
            if out - prev >= SHARP_STEP_THRESHOLD {
                rises += 1;
            }
            prev = out;
        }
        assert!(rises <= MAX_FLASH_STEPS_PER_SEC, "rises={rises}");
        fg.blackout();
        assert_eq!(fg.limit(0.0, 1.0), 0.0);
    }

    #[test]
    fn two_people_keep_each_halo_over_the_right_head() {
        let left_t0 = make_face(140.0, 200.0, 90.0, 0.0);
        let right_t0 = make_face(460.0, 200.0, 90.0, 0.0);
        let batch0 = assign_ornaments(&[left_t0, right_t0], &[]);
        assert_eq!(batch0.items.len(), 2);
        assert!(batch0.status_note.is_none());

        let prev: Vec<(u8, [f32; 2])> = batch0
            .items
            .iter()
            .map(|i| (i.slot, i.head_center))
            .collect();
        // Order swaps in input slice, but nearest-head matching keeps slot 1 on left, slot 2 on right.
        let right_t1 = make_face(470.0, 202.0, 90.0, 0.0);
        let left_t1 = make_face(150.0, 198.0, 90.0, 0.0);
        let batch1 = assign_ornaments(&[right_t1, left_t1], &prev);
        assert_eq!(batch1.items[0].slot, 1);
        assert_eq!(batch1.items[0].face_index, 1);
        assert_eq!(batch1.items[1].slot, 2);
        assert_eq!(batch1.items[1].face_index, 0);
    }

    #[test]
    fn more_than_four_people_caps_at_four_with_plain_note() {
        let faces: Vec<FacePose> = (0..6)
            .map(|i| make_face(80.0 + i as f32 * 90.0, 200.0, 70.0, 0.0))
            .collect();
        let batch = assign_ornaments(&faces, &[]);
        assert_eq!(batch.items.len(), MAX_ORNAMENT_PEOPLE);
        assert_eq!(batch.status_note, Some(FOUR_AT_A_TIME_MSG));
    }

    #[test]
    fn speech_bubble_hidden_when_friends_are_here_or_mic_off() {
        let face = make_face(200.0, 200.0, 80.0, 0.0);
        let anchor = OrnamentAnchor::from_face(&face);
        let mk = |companion_and_mic_on, friends_are_here| OrnamentDrawParams {
            bubble_gate: BubbleGate {
                companion_and_mic_on,
                friends_are_here,
            },
            ..OrnamentDrawParams::default()
        };
        assert_eq!(
            sample_ornament_safe(
                OrnamentKind::SpeechBubble,
                &face,
                0.0,
                anchor.bubble_center,
                mk(false, false)
            ),
            0.0
        );
        assert_eq!(
            sample_ornament_safe(
                OrnamentKind::SpeechBubble,
                &face,
                0.0,
                anchor.bubble_center,
                mk(true, true)
            ),
            0.0
        );
        assert!(
            sample_ornament_safe(
                OrnamentKind::SpeechBubble,
                &face,
                0.0,
                anchor.bubble_center,
                mk(true, false)
            ) > 0.0
        );
    }

    #[test]
    fn no_em_dashes_in_ui_copy() {
        for s in [
            BEHIND_ME_ROW_LABEL,
            STAND_ONE_STEP_PROMPT,
            FOUR_AT_A_TIME_MSG,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
        for k in OrnamentKind::ALL {
            assert!(!k.label().contains('\u{2014}'));
        }
    }
}
