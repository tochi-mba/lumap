//! Phone-drawn face paint mapped onto a live moving face with always-on eye-patch cutouts.
//!
//! A friend draws strokes, glow trails, or stickers on a plain face outline in normalized face
//! UV coordinates (`0..=1`). Every frame, those shapes map live onto the wearer's
//! [`FacePose`] and obey D1 safety invariants:
//! - **Eye patches always win:** even a stroke drawn straight across the eyes produces exact
//!   `0.0` light inside both eye cores ([`EyePatchPair::for_face`], no disable switch).
//! - **Role safety:** guests may paint only after the owner turns on
//!   [`GUESTS_MAY_PAINT_LABEL`] (off by default); otherwise they receive
//!   [`ASK_HOST_TO_PAINT_MSG`]. **Wipe it off** always works for the wearer and the laptop.
//! - **Privacy:** zero `Serialize` / `Deserialize` derives anywhere in this module. Live poses
//!   are never stored; [`FacePaintCanvas::export_mask_template`] returns only the user-drawn UV
//!   strokes with zero biometric or camera data when the user explicitly clicks
//!   [`KEEP_AS_MASK_LABEL`].

use crate::face_follow::{
    EyePatchPair, FacePose, AUTO_STOP_NO_FACE_SECS, DEFAULT_SKIN_CAP, GUARD_LOST_WALL_LEVEL,
    LOST_FADE_SECS, PILL_FOLLOWING_LABEL, PRIVACY_SENTENCE,
};

/// Seconds paint stays cached in memory after a face disappears so returning restores it.
pub const PAINT_KEEP_AFTER_LOST_SECS: f32 = 60.0;

/// Maximum strokes stored in one paint session.
pub const MAX_STROKES: usize = 64;

/// Maximum points accepted inside a single stroke.
pub const MAX_POINTS_PER_STROKE: usize = 256;

/// Maximum stickers placed in one paint session.
pub const MAX_STICKERS: usize = 32;

/// Normalized left-eye anchor in the phone's plain face outline UV space.
pub const UV_LEFT_EYE: [f32; 2] = [0.32, 0.38];

/// Normalized right-eye anchor in the phone's plain face outline UV space.
pub const UV_RIGHT_EYE: [f32; 2] = [0.68, 0.38];

/// Normalized mouth centre anchor in the phone's plain face outline UV space.
pub const UV_MOUTH: [f32; 2] = [0.50, 0.74];

/// Button label for regular paint brush.
pub const TOOL_BRUSH_LABEL: &str = "Brush";
/// Button label for soft glow brush.
pub const TOOL_GLOW_LABEL: &str = "Glow";
/// Button label for stickers drawer.
pub const TOOL_STICKERS_LABEL: &str = "Stickers";
/// Always-visible undo button label.
pub const UNDO_LABEL: &str = "Undo";
/// Always-visible clear button label.
pub const CLEAR_LABEL: &str = "Clear";
/// Always-visible button saving the UV drawing only when explicitly clicked.
pub const KEEP_AS_MASK_LABEL: &str = "Keep as a mask";
/// Wearer/owner emergency clear button that always works regardless of role settings.
pub const WIPE_IT_OFF_LABEL: &str = "Wipe it off";
/// Owner permission toggle (off by default).
pub const GUESTS_MAY_PAINT_LABEL: &str = "Guests may paint a face";
/// Plain-English message shown to guests when guest painting is off.
pub const ASK_HOST_TO_PAINT_MSG: &str = "Ask the host to let you paint.";

/// Six named paint colour dots with accessible labels (none full blinding white).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PaintColor {
    /// Warm golden yellow.
    #[default]
    WarmGold,
    /// Soft coral pink.
    Coral,
    /// Bright sky blue.
    SkyBlue,
    /// Fresh mint green.
    Mint,
    /// Soft violet.
    Violet,
    /// Gentle cream (kept below full white).
    MoonCream,
}

impl PaintColor {
    /// All six colours in phone picker order.
    pub const ALL: [Self; 6] = [
        Self::WarmGold,
        Self::Coral,
        Self::SkyBlue,
        Self::Mint,
        Self::Violet,
        Self::MoonCream,
    ];

    /// Accessible name read aloud by screen readers.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WarmGold => "Warm gold",
            Self::Coral => "Coral",
            Self::SkyBlue => "Sky blue",
            Self::Mint => "Mint",
            Self::Violet => "Violet",
            Self::MoonCream => "Moon cream",
        }
    }

    /// Linear RGB value capped safely under full white (`0..=0.92`).
    #[must_use]
    pub const fn rgb(self) -> [f32; 3] {
        match self {
            Self::WarmGold => [0.92, 0.72, 0.22],
            Self::Coral => [0.90, 0.42, 0.36],
            Self::SkyBlue => [0.30, 0.72, 0.92],
            Self::Mint => [0.32, 0.84, 0.58],
            Self::Violet => [0.68, 0.42, 0.90],
            Self::MoonCream => [0.88, 0.84, 0.76],
        }
    }
}

/// Built-in sticker shapes for the phone face-paint page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StickerKind {
    /// Five-point star.
    Star,
    /// Shimmering tear drop.
    Tear,
    /// Cheek whiskers.
    Whisker,
}

impl StickerKind {
    /// Plain-English sticker name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Star => "Star",
            Self::Tear => "Tear",
            Self::Whisker => "Whiskers",
        }
    }
}

/// Drawing tool chosen on the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PaintTool {
    /// Solid soft brush stroke.
    #[default]
    Brush,
    /// Soft glowing brush stroke.
    Glow,
    /// Stamp a sticker at a face UV point.
    Sticker(StickerKind),
}

/// Who is pressing a button or drawing on the face-paint page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PainterRole {
    /// Owner at the laptop or Full remote.
    Owner,
    /// The person wearing the face paint (may always wipe it off).
    Wearer,
    /// Guest phone link (allowed to paint only when owner enables it).
    Guest,
    /// Any other scoped role.
    Other,
}

/// One freehand stroke stored in normalized face UV coordinates (`0..=1`).
#[derive(Debug, Clone, PartialEq)]
pub struct PaintStroke {
    /// Brush colour.
    pub color: PaintColor,
    /// True for the soft glow brush.
    pub glow: bool,
    /// Stroke radius in normalized face UV units (`0.01..=0.12`).
    pub radius_uv: f32,
    /// Ordered polyline samples in `[0, 1]^2`.
    pub points_uv: Vec<[f32; 2]>,
}

/// One stamped sticker stored in normalized face UV coordinates (`0..=1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintSticker {
    /// Sticker shape.
    pub kind: StickerKind,
    /// Sticker tint colour.
    pub color: PaintColor,
    /// Center position in `[0, 1]^2`.
    pub center_uv: [f32; 2],
    /// Sticker scale in normalized face UV units (`0.03..=0.20`).
    pub size_uv: f32,
}

/// Undo history entry so **Undo** removes either the latest stroke or the latest sticker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaintAction {
    Stroke,
    Sticker,
}

/// Explicit, biometric-free UV template created only when the person clicks **Keep as a mask**.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskTemplate {
    /// Copied UV brush strokes (no face pose, no camera image).
    pub strokes: Vec<PaintStroke>,
    /// Copied UV stickers (no face pose, no camera image).
    pub stickers: Vec<PaintSticker>,
}

/// Maps a phone face-outline UV coordinate `(u, v)` onto live pixel space using `pose`.
#[must_use]
pub fn uv_to_face_px(uv: [f32; 2], pose: &FacePose) -> [f32; 2] {
    let eye_mid = [
        (pose.left_eye[0] + pose.right_eye[0]) * 0.5,
        (pose.left_eye[1] + pose.right_eye[1]) * 0.5,
    ];
    let mouth_mid = [
        (pose.mouth_left[0] + pose.mouth_right[0]) * 0.5,
        (pose.mouth_left[1] + pose.mouth_right[1]) * 0.5,
    ];
    let dx = pose.right_eye[0] - pose.left_eye[0];
    let dy = pose.right_eye[1] - pose.left_eye[1];
    let iod = dx.hypot(dy).max(1.0);
    let ax = [dx / iod, dy / iod];
    let ay = [-ax[1], ax[0]];

    let uv_eye_span = (UV_RIGHT_EYE[0] - UV_LEFT_EYE[0]).max(0.05);
    let uv_eye_to_mouth = (UV_MOUTH[1] - UV_LEFT_EYE[1]).max(0.05);
    let live_eye_to_mouth =
        ((mouth_mid[0] - eye_mid[0]) * ay[0] + (mouth_mid[1] - eye_mid[1]) * ay[1]).max(iod * 0.45);

    let local_x = ((uv[0] - 0.5) / uv_eye_span) * iod;
    let local_y = ((uv[1] - UV_LEFT_EYE[1]) / uv_eye_to_mouth) * live_eye_to_mouth;
    [
        eye_mid[0] + ax[0] * local_x + ay[0] * local_y,
        eye_mid[1] + ax[1] * local_x + ay[1] * local_y,
    ]
}

/// Evaluates drawn stroke brightness at pixel `px` with **always-on** eye-patch exclusion.
#[must_use]
pub fn stroke_light_at_px(
    stroke: &PaintStroke,
    pose: &FacePose,
    eye_patches: &EyePatchPair,
    skin_cap: f32,
    px: [f32; 2],
) -> f32 {
    if stroke.points_uv.is_empty() {
        return 0.0;
    }
    let eye_mul = eye_patches.light_multiplier(px);
    if eye_mul <= 0.0 {
        return 0.0;
    }
    let iod = pose.inter_ocular_px();
    let radius_px = (stroke.radius_uv / 0.36 * iod).max(2.0);
    let mut min_dist = f32::INFINITY;
    for w in stroke.points_uv.windows(2) {
        let a = uv_to_face_px(w[0], pose);
        let b = uv_to_face_px(w[1], pose);
        min_dist = min_dist.min(dist_to_segment(px, a, b));
    }
    if stroke.points_uv.len() == 1 {
        let a = uv_to_face_px(stroke.points_uv[0], pose);
        min_dist = (px[0] - a[0]).hypot(px[1] - a[1]);
    }
    if min_dist > radius_px * if stroke.glow { 1.8 } else { 1.0 } {
        return 0.0;
    }
    let coverage = if stroke.glow {
        (1.0 - min_dist / (radius_px * 1.8)).clamp(0.0, 1.0).powi(2)
    } else if min_dist <= radius_px * 0.7 {
        1.0
    } else {
        (1.0 - (min_dist - radius_px * 0.7) / (radius_px * 0.3)).clamp(0.0, 1.0)
    };
    let cap = if skin_cap.is_finite() {
        skin_cap.clamp(0.0, DEFAULT_SKIN_CAP)
    } else {
        DEFAULT_SKIN_CAP
    };
    (coverage * eye_mul * cap).clamp(0.0, cap)
}

/// Frame status returned by [`FacePaintCanvas::step`].
#[derive(Debug, Clone, PartialEq)]
pub struct PaintFrameStatus {
    /// True while paint should be projected on the face.
    pub projecting: bool,
    /// Smooth fade multiplier (`0.0..=1.0`, fades out over 0.5 s when face leaves).
    pub fade: f32,
    /// Mandatory always-on eye patches when a face is visible.
    pub eye_patches: Option<EyePatchPair>,
    /// Wall fallback (`Some(0.30)`) if the guard camera was lost.
    pub wall_fallback_level: Option<f32>,
    /// Camera pill text while actively following a face.
    pub pill_label: Option<&'static str>,
}

/// In-memory canvas holding phone-drawn strokes, stickers, guest permission, and lost-face timer.
#[derive(Debug, Clone, Default)]
pub struct FacePaintCanvas {
    strokes: Vec<PaintStroke>,
    stickers: Vec<PaintSticker>,
    history: Vec<PaintAction>,
    guests_may_paint: bool,
    lost_elapsed_secs: f32,
    fade: f32,
}

impl FacePaintCanvas {
    /// Creates an empty canvas with guest painting turned **off** by default.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Privacy wording shared with UI and docs.
    #[must_use]
    pub const fn privacy_sentence() -> &'static str {
        PRIVACY_SENTENCE
    }

    /// Enables or disables guest painting (owner-controlled only).
    pub fn set_guests_may_paint(&mut self, role: PainterRole, allowed: bool) -> bool {
        if role != PainterRole::Owner {
            return false;
        }
        self.guests_may_paint = allowed;
        true
    }

    /// True when guest painting is currently allowed by the owner.
    #[must_use]
    pub const fn guests_may_paint(&self) -> bool {
        self.guests_may_paint
    }

    /// True when `role` is allowed to paint right now.
    #[must_use]
    pub const fn may_paint(&self, role: PainterRole) -> bool {
        match role {
            PainterRole::Owner | PainterRole::Wearer => true,
            PainterRole::Guest => self.guests_may_paint,
            PainterRole::Other => false,
        }
    }

    /// Adds a brush/glow stroke if permitted by role. Returns plain-English refusal otherwise.
    pub fn add_stroke(
        &mut self,
        role: PainterRole,
        color: PaintColor,
        glow: bool,
        radius_uv: f32,
        raw_points_uv: &[[f32; 2]],
    ) -> Result<(), &'static str> {
        if !self.may_paint(role) {
            return Err(ASK_HOST_TO_PAINT_MSG);
        }
        if self.strokes.len() >= MAX_STROKES {
            return Err("Too many strokes. Clear or undo one first.");
        }
        let points_uv: Vec<[f32; 2]> = raw_points_uv
            .iter()
            .copied()
            .filter(|p| p[0].is_finite() && p[1].is_finite())
            .take(MAX_POINTS_PER_STROKE)
            .map(|p| [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)])
            .collect();
        if points_uv.is_empty() {
            return Err("Draw on the face outline first.");
        }
        let safe_r = if radius_uv.is_finite() {
            radius_uv.clamp(0.01, 0.12)
        } else {
            0.035
        };
        self.strokes.push(PaintStroke {
            color,
            glow,
            radius_uv: safe_r,
            points_uv,
        });
        self.history.push(PaintAction::Stroke);
        Ok(())
    }

    /// Places a sticker at `center_uv` if permitted by role.
    pub fn add_sticker(
        &mut self,
        role: PainterRole,
        kind: StickerKind,
        color: PaintColor,
        center_uv: [f32; 2],
        size_uv: f32,
    ) -> Result<(), &'static str> {
        if !self.may_paint(role) {
            return Err(ASK_HOST_TO_PAINT_MSG);
        }
        if self.stickers.len() >= MAX_STICKERS {
            return Err("Too many stickers. Clear or undo one first.");
        }
        if !center_uv[0].is_finite() || !center_uv[1].is_finite() {
            return Err("Tap on the face outline to place a sticker.");
        }
        let safe_size = if size_uv.is_finite() {
            size_uv.clamp(0.03, 0.20)
        } else {
            0.08
        };
        self.stickers.push(PaintSticker {
            kind,
            color,
            center_uv: [center_uv[0].clamp(0.0, 1.0), center_uv[1].clamp(0.0, 1.0)],
            size_uv: safe_size,
        });
        self.history.push(PaintAction::Sticker);
        Ok(())
    }

    /// Undoes the most recent stroke or sticker if permitted.
    pub fn undo(&mut self, role: PainterRole) -> bool {
        if !self.may_paint(role) {
            return false;
        }
        match self.history.pop() {
            Some(PaintAction::Stroke) => self.strokes.pop().is_some(),
            Some(PaintAction::Sticker) => self.stickers.pop().is_some(),
            None => false,
        }
    }

    /// Clears all paint if permitted.
    pub fn clear(&mut self, role: PainterRole) -> bool {
        if !self.may_paint(role) {
            return false;
        }
        self.wipe_now();
        true
    }

    /// **Wipe it off**: always clears everything for the wearer or owner, regardless of settings.
    pub fn wipe_it_off(&mut self, role: PainterRole) -> bool {
        if matches!(role, PainterRole::Owner | PainterRole::Wearer) {
            self.wipe_now();
            true
        } else {
            false
        }
    }

    fn wipe_now(&mut self) {
        self.strokes.clear();
        self.stickers.clear();
        self.history.clear();
        self.fade = 0.0;
    }

    /// Current stroke slice (in-memory only).
    #[must_use]
    pub fn strokes(&self) -> &[PaintStroke] {
        &self.strokes
    }

    /// Current sticker slice (in-memory only).
    #[must_use]
    pub fn stickers(&self) -> &[PaintSticker] {
        &self.stickers
    }

    /// Exports only the user-drawn UV shapes for **Keep as a mask** (zero face pose data).
    #[must_use]
    pub fn export_mask_template(&self) -> MaskTemplate {
        MaskTemplate {
            strokes: self.strokes.clone(),
            stickers: self.stickers.clone(),
        }
    }

    /// Steps lost-face timing, guard-camera loss, blackout, and mandatory eye patches.
    pub fn step(
        &mut self,
        pose: Option<&FacePose>,
        speed_px_per_sec: f32,
        guard_camera_ok: bool,
        blackout: bool,
        dt_secs: f32,
    ) -> PaintFrameStatus {
        if !guard_camera_ok {
            self.fade = 0.0;
            return PaintFrameStatus {
                projecting: false,
                fade: 0.0,
                eye_patches: None,
                wall_fallback_level: Some(GUARD_LOST_WALL_LEVEL),
                pill_label: None,
            };
        }
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if blackout {
            self.fade = 0.0;
            return PaintFrameStatus {
                projecting: false,
                fade: 0.0,
                eye_patches: None,
                wall_fallback_level: None,
                pill_label: None,
            };
        }
        if let Some(face) = pose {
            self.lost_elapsed_secs = 0.0;
            self.fade = (self.fade + dt / LOST_FADE_SECS.max(0.05)).min(1.0);
            PaintFrameStatus {
                projecting: true,
                fade: self.fade,
                eye_patches: Some(EyePatchPair::for_face(face, speed_px_per_sec)),
                wall_fallback_level: None,
                pill_label: Some(PILL_FOLLOWING_LABEL),
            }
        } else {
            self.lost_elapsed_secs += dt;
            self.fade = (self.fade - dt / LOST_FADE_SECS.max(0.05)).max(0.0);
            // Clear paint after 60 s absent; stop projecting after 10 s absent.
            if self.lost_elapsed_secs >= PAINT_KEEP_AFTER_LOST_SECS {
                self.wipe_now();
            }
            let still_active = self.lost_elapsed_secs < AUTO_STOP_NO_FACE_SECS && self.fade > 1e-4;
            PaintFrameStatus {
                projecting: still_active,
                fade: self.fade,
                eye_patches: None,
                wall_fallback_level: None,
                pill_label: still_active.then_some(PILL_FOLLOWING_LABEL),
            }
        }
    }
}

fn dist_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-6 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len_sq).clamp(0.0, 1.0);
    let proj = [a[0] + abx * t, a[1] + aby * t];
    (p[0] - proj[0]).hypot(p[1] - proj[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face_follow::HeadTurn;

    fn sample_face(dx: f32) -> FacePose {
        FacePose {
            outline: vec![
                [80.0 + dx, 60.0],
                [160.0 + dx, 60.0],
                [160.0 + dx, 180.0],
                [80.0 + dx, 180.0],
            ],
            left_eye: [100.0 + dx, 100.0],
            right_eye: [140.0 + dx, 100.0],
            left_brow: [[92.0 + dx, 88.0], [108.0 + dx, 88.0]],
            right_brow: [[132.0 + dx, 88.0], [148.0 + dx, 88.0]],
            nose_tip: [120.0 + dx, 124.0],
            mouth_left: [104.0 + dx, 152.0],
            mouth_right: [136.0 + dx, 152.0],
            turn: HeadTurn::default(),
            face_width_px: 80.0,
            confidence: 0.95,
        }
    }

    #[test]
    fn guest_cannot_paint_until_owner_allows_and_wearer_can_always_wipe() {
        let mut canvas = FacePaintCanvas::new();
        assert!(!canvas.guests_may_paint());
        let refused = canvas.add_stroke(
            PainterRole::Guest,
            PaintColor::Coral,
            false,
            0.04,
            &[[0.4, 0.6], [0.6, 0.6]],
        );
        assert_eq!(refused, Err("Ask the host to let you paint."));

        assert!(!canvas.set_guests_may_paint(PainterRole::Guest, true));
        assert!(canvas.set_guests_may_paint(PainterRole::Owner, true));
        assert!(canvas
            .add_stroke(
                PainterRole::Guest,
                PaintColor::Coral,
                false,
                0.04,
                &[[0.4, 0.6], [0.6, 0.6]],
            )
            .is_ok());
        assert_eq!(canvas.strokes().len(), 1);

        // Wearer can always wipe off even when guest painting is disabled again.
        assert!(canvas.set_guests_may_paint(PainterRole::Owner, false));
        assert!(canvas.wipe_it_off(PainterRole::Wearer));
        assert!(canvas.strokes().is_empty());
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn eye_patches_always_block_stroke_drawn_across_eyes() {
        let mut canvas = FacePaintCanvas::new();
        assert!(canvas
            .add_stroke(
                PainterRole::Owner,
                PaintColor::WarmGold,
                true,
                0.08,
                &[UV_LEFT_EYE, UV_RIGHT_EYE],
            )
            .is_ok());
        let face = sample_face(0.0);
        let patches = EyePatchPair::for_face(&face, 0.0);
        let stroke = &canvas.strokes()[0];
        assert_eq!(
            stroke_light_at_px(stroke, &face, &patches, DEFAULT_SKIN_CAP, face.left_eye),
            0.0
        );
        assert_eq!(
            stroke_light_at_px(stroke, &face, &patches, DEFAULT_SKIN_CAP, face.right_eye),
            0.0
        );
        let bridge = [
            (face.left_eye[0] + face.right_eye[0]) * 0.5,
            face.left_eye[1],
        ];
        assert!(stroke_light_at_px(stroke, &face, &patches, DEFAULT_SKIN_CAP, bridge) > 0.0);
    }

    #[test]
    fn three_strokes_follow_moving_face_and_undo_works() {
        let mut canvas = FacePaintCanvas::new();
        for c in [PaintColor::SkyBlue, PaintColor::Mint, PaintColor::Violet] {
            assert!(canvas
                .add_stroke(
                    PainterRole::Owner,
                    c,
                    false,
                    0.03,
                    &[[0.4, 0.7], [0.6, 0.7]]
                )
                .is_ok());
        }
        assert!(canvas
            .add_sticker(
                PainterRole::Owner,
                StickerKind::Star,
                PaintColor::WarmGold,
                [0.3, 0.6],
                0.07
            )
            .is_ok());
        let f1 = sample_face(0.0);
        let f2 = sample_face(50.0);
        let p1 = uv_to_face_px([0.5, 0.7], &f1);
        let p2 = uv_to_face_px([0.5, 0.7], &f2);
        assert!((p2[0] - p1[0] - 50.0).abs() < 1e-4);

        assert!(canvas.undo(PainterRole::Owner));
        assert!(canvas.stickers().is_empty());
        assert_eq!(canvas.strokes().len(), 3);
        let tpl = canvas.export_mask_template();
        assert_eq!(tpl.strokes.len(), 3);
    }

    #[test]
    fn lost_face_fades_keeps_paint_for_one_minute_then_clears() {
        let mut canvas = FacePaintCanvas::new();
        assert!(canvas
            .add_stroke(
                PainterRole::Owner,
                PaintColor::Coral,
                false,
                0.03,
                &[[0.5, 0.7]]
            )
            .is_ok());
        let face = sample_face(0.0);
        let on = canvas.step(Some(&face), 0.0, true, false, 0.5);
        assert!(on.projecting);
        assert_eq!(on.pill_label, Some("Following a face"));

        let lost_short = canvas.step(None, 0.0, true, false, 1.0);
        assert!(!lost_short.projecting);
        assert_eq!(canvas.strokes().len(), 1, "kept during first minute");

        for _ in 0..60 {
            let _ = canvas.step(None, 0.0, true, false, 1.0);
        }
        assert!(canvas.strokes().is_empty(), "cleared after 60 s absent");
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn guard_camera_loss_and_blackout_stop_immediately_and_no_em_dashes() {
        let mut canvas = FacePaintCanvas::new();
        let face = sample_face(0.0);
        let guard_lost = canvas.step(Some(&face), 0.0, false, false, 0.1);
        assert!(!guard_lost.projecting);
        assert_eq!(guard_lost.wall_fallback_level, Some(GUARD_LOST_WALL_LEVEL));
        let black = canvas.step(Some(&face), 0.0, true, true, 0.1);
        assert!(!black.projecting);
        assert_eq!(black.fade, 0.0);

        for c in PaintColor::ALL {
            assert!(!c.label().contains('\u{2014}'));
            assert!(c.rgb().iter().all(|&v| v < 0.95));
        }
    }
}
