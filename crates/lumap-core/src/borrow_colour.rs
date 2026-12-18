//! Camera and phone colour borrowing: bare-wall white calibration, skin-vs-object
//! separation, household colour naming, waiting-ring latch, and undoable `Project::extra` state.

use crate::project::{Project, SourceKind};
use crate::undo::Command;
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Key under [`Project::extra`] storing [`BorrowedColourState`] with zero schema bump.
pub const BORROW_COLOUR_EXTRA_KEY: &str = "borrow_colour";
/// Default boost percentage applied to borrowed colours so they read well as projected light.
pub const DEFAULT_BOOST_PCT: f32 = 50.0;
/// Default number of recent borrowed colours retained for solo drift.
pub const DEFAULT_KEEPS: u8 = 2;
/// Maximum number of borrowed colours retained in `keeps` history.
pub const MAX_KEEPS: u8 = 5;
/// Default seam position between primary and secondary borrowed colours (`0.0..=1.0`).
pub const DEFAULT_SEAM: f32 = 0.5;
/// Default seconds an object is held steady inside the waiting ring before latching.
pub const DEFAULT_HOLD_SECONDS: f64 = 1.0;

/// Where the camera waiting ring sits while waiting for someone to hold up an object.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RingPlacement {
    /// Left side of the camera frame.
    Left,
    /// Right side of the camera frame (default).
    #[default]
    Right,
    /// Centered on a specific mapped surface id.
    Surface(String),
}

impl RingPlacement {
    /// Normalised `[x, y]` centre of the waiting ring in `0.0..=1.0`.
    #[must_use]
    pub fn normalized_center(&self) -> [f32; 2] {
        match self {
            Self::Left => [0.14, 0.50],
            Self::Right => [0.86, 0.50],
            Self::Surface(_) => [0.50, 0.50],
        }
    }
    /// Plain-English label for UI menus.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Left => "Left".to_string(),
            Self::Right => "Right".to_string(),
            Self::Surface(id) => format!("Surface: {id}"),
        }
    }
}

/// How a borrowed colour swatch entered the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorrowOrigin {
    /// Sampled from the waiting ring on the live camera.
    #[default]
    CameraRing,
    /// Sampled from the phone camera palette matcher.
    PhonePalette,
    /// Picked manually on the phone remote.
    ManualPick,
}

/// One borrowed colour entry kept for dual-colour spilling and solo drift.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BorrowedSwatch {
    /// Calibrated and boosted sRGB colour in `0.0..=1.0`.
    pub rgb: [f32; 3],
    /// Lowercase `#rrggbb` hex string.
    pub hex: String,
    /// Plain household colour name (e.g. `"yellow"`, `"green"`, `"crimson"`).
    pub name: String,
    /// Where the swatch came from.
    #[serde(default)]
    pub origin: BorrowOrigin,
}

impl BorrowedSwatch {
    /// Builds a swatch from sRGB `[0..=1]` values and an origin.
    #[must_use]
    pub fn new(rgb: [f32; 3], origin: BorrowOrigin) -> Self {
        let clamped = clamp_rgb(rgb);
        Self {
            rgb: clamped,
            hex: rgb_to_hex(clamped),
            name: name_colour(clamped).to_string(),
            origin,
        }
    }
}

/// Persistent settings and swatch history for Borrow a Colour stored in [`Project::extra`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BorrowedColourState {
    /// Where the waiting ring sits (`left`, `right`, or a specific surface).
    pub ring: RingPlacement,
    /// Saturation/luminance boost (`0..=100%`, default `50%`).
    pub boost_pct: f32,
    /// Number of borrowed colours kept for solo drift (`1..=5`, default `2`).
    pub keeps: u8,
    /// Active primary borrowed swatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<BorrowedSwatch>,
    /// Optional second borrowed swatch meeting `primary` along `seam`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<BorrowedSwatch>,
    /// Draggable seam position in `0.0..=1.0` separating `primary` and `secondary`.
    pub seam: f32,
    /// Most recent borrowed swatches, newest first, capped to `keeps`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<BorrowedSwatch>,
}

impl Default for BorrowedColourState {
    fn default() -> Self {
        Self {
            ring: RingPlacement::Right,
            boost_pct: DEFAULT_BOOST_PCT,
            keeps: DEFAULT_KEEPS,
            primary: None,
            secondary: None,
            seam: DEFAULT_SEAM,
            history: Vec::new(),
        }
    }
}

fn clamp_finite(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

fn to_rgba(swatch: Option<&BorrowedSwatch>) -> Option<[f32; 4]> {
    swatch.map(|s| [s.rgb[0], s.rgb[1], s.rgb[2], 1.0])
}

impl BorrowedColourState {
    /// Clamps numeric fields and trims `history` to `keeps`.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.boost_pct = clamp_finite(self.boost_pct, 0.0, 100.0, DEFAULT_BOOST_PCT);
        self.keeps = self.keeps.clamp(1, MAX_KEEPS);
        self.seam = clamp_finite(self.seam, 0.0, 1.0, DEFAULT_SEAM);
        self.history.truncate(usize::from(self.keeps));
        self
    }
    /// True when the state matches defaults and carries no borrowed colours.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self.ring == RingPlacement::Right
            && (self.boost_pct - DEFAULT_BOOST_PCT).abs() < 1e-4
            && self.keeps == DEFAULT_KEEPS
            && self.primary.is_none()
            && self.secondary.is_none()
            && (self.seam - DEFAULT_SEAM).abs() < 1e-4
            && self.history.is_empty()
    }
    /// Records a newly borrowed colour, keeping `primary` + `secondary` and trimming `history` to `keeps`.
    pub fn record_borrow(&mut self, rgb: [f32; 3], origin: BorrowOrigin) -> BorrowedSwatch {
        let swatch = BorrowedSwatch::new(rgb, origin);
        if self.primary.is_some() {
            self.secondary = Some(swatch.clone());
        } else {
            self.primary = Some(swatch.clone());
        }
        self.keeps = self.keeps.clamp(1, MAX_KEEPS);
        self.history.retain(|s| s.hex != swatch.hex);
        self.history.insert(0, swatch.clone());
        self.history.truncate(usize::from(self.keeps));
        swatch
    }
    /// Updates `boost_pct` clamped to `0..=100`.
    pub fn set_boost(&mut self, boost_pct: f32) {
        self.boost_pct = clamp_finite(boost_pct, 0.0, 100.0, DEFAULT_BOOST_PCT);
    }
    /// Updates `keeps` clamped to `1..=5` and trims existing history.
    pub fn set_keeps(&mut self, keeps: u8) {
        self.keeps = keeps.clamp(1, MAX_KEEPS);
        self.history.truncate(usize::from(self.keeps));
    }
    /// Updates the dual-colour `seam` clamped to `0.0..=1.0`.
    pub fn set_seam(&mut self, seam: f32) {
        self.seam = clamp_finite(seam, 0.0, 1.0, DEFAULT_SEAM);
    }
    /// Primary colour as RGBA `[r, g, b, 1.0]` for `SourceKind::Solid`.
    #[must_use]
    pub fn primary_rgba(&self) -> Option<[f32; 4]> {
        to_rgba(self.primary.as_ref())
    }
    /// Secondary colour as RGBA `[r, g, b, 1.0]`.
    #[must_use]
    pub fn secondary_rgba(&self) -> Option<[f32; 4]> {
        to_rgba(self.secondary.as_ref())
    }
}

/// Reads [`BorrowedColourState`] from `project.extra`, falling back to defaults when absent.
#[must_use]
pub fn read_borrow_colour_state(project: &Project) -> BorrowedColourState {
    project
        .extra
        .get(BORROW_COLOUR_EXTRA_KEY)
        .and_then(|v| v.clone().try_into::<BorrowedColourState>().ok())
        .map_or_else(BorrowedColourState::default, BorrowedColourState::sanitized)
}

/// Persists `state` into `project.extra`, removing the key when equal to default.
pub fn write_borrow_colour_state(project: &mut Project, state: &BorrowedColourState) {
    let clean = state.clone().sanitized();
    if clean.is_default() {
        project.extra.remove(BORROW_COLOUR_EXTRA_KEY);
    } else if let Ok(v) = toml::Value::try_from(&clean) {
        project.extra.insert(BORROW_COLOUR_EXTRA_KEY.into(), v);
    }
}

/// Undoable command recording a borrowed colour into `Project::extra` and optionally updating a
/// `SourceKind::Solid` source in the same undo step.
#[derive(Debug, Clone)]
pub struct RecordBorrowedColour {
    /// Optional `Source::id` whose `SourceKind::Solid` colour updates alongside `extra`.
    pub solid_source_id: Option<String>,
    /// Previous `BorrowedColourState`.
    pub before_state: BorrowedColourState,
    /// Updated `BorrowedColourState`.
    pub after_state: BorrowedColourState,
    /// Previous solid RGBA if `solid_source_id` matched a `Solid` source.
    pub before_solid: Option<[f32; 4]>,
    /// Updated solid RGBA.
    pub after_solid: Option<[f32; 4]>,
    /// Optional coalesce key (used for live `seam` / `boost` slider drags).
    pub coalesce: Option<String>,
}

impl RecordBorrowedColour {
    fn write(&self, model: &mut Project, state: &BorrowedColourState, solid: Option<[f32; 4]>) {
        write_borrow_colour_state(model, state);
        if let (Some(id), Some(rgba)) = (&self.solid_source_id, solid) {
            if let Some(src) = model.sources.iter_mut().find(|s| s.id == *id) {
                if let SourceKind::Solid { color } = &mut src.kind {
                    *color = rgba;
                }
            }
        }
    }
}

impl Command<Project> for RecordBorrowedColour {
    fn apply(&self, model: &mut Project) {
        self.write(model, &self.after_state, self.after_solid);
    }
    fn revert(&self, model: &mut Project) {
        self.write(model, &self.before_state, self.before_solid);
    }
    fn coalesce_key(&self) -> Option<String> {
        self.coalesce.clone()
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        let Some(key) = &self.coalesce else {
            return false;
        };
        match later.as_any().downcast_ref::<Self>() {
            Some(l) if l.coalesce.as_deref() == Some(key.as_str()) => {
                self.after_state = l.after_state.clone();
                self.after_solid = l.after_solid;
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Bare-wall white balance and projector white-scan luminance reference for the ring region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BareWallReference {
    /// Camera RGB of the bare wall (`0.0..=1.0`) under the current ambient/AWB tint.
    pub wall_rgb: [f32; 3],
    /// Baseline white reflectance from `ScanData::white` (`0.05..=1.0`) at the ring.
    pub scan_white_luma: f32,
}

impl Default for BareWallReference {
    fn default() -> Self {
        Self {
            wall_rgb: [0.85, 0.85, 0.85],
            scan_white_luma: 0.85,
        }
    }
}

fn ring_bounds(cx: f32, cy: f32, rx: f32, ry: f32, w: u32, h: u32) -> [u32; 4] {
    [
        (cx - rx).floor().max(0.0) as u32,
        (cx + rx).ceil().min((w - 1) as f32) as u32,
        (cy - ry).floor().max(0.0) as u32,
        (cy + ry).ceil().min((h - 1) as f32) as u32,
    ]
}

/// Estimates bare-wall calibration inside `ring` from an empty camera frame and optional
/// `ScanData::white` grayscale reflectance map `(width, height, data)`.
#[must_use]
pub fn bare_wall_from_ring(
    rgba: &[u8],
    width: u32,
    height: u32,
    ring: &RingPlacement,
    scan_white: Option<(u32, u32, &[u8])>,
) -> BareWallReference {
    let (w, h) = (width.max(1), height.max(1));
    if rgba.len() < (w as usize) * (h as usize) * 4 {
        return BareWallReference::default();
    }
    let center = ring.normalized_center();
    let (cx, cy) = (center[0] * w as f32, center[1] * h as f32);
    let rad = (w.min(h) as f32 * 0.12).max(4.0);
    let [x0, x1, y0, y1] = ring_bounds(cx, cy, rad, rad, w, h);
    let (mut sum, mut count) = ([0.0_f32; 3], 0_u32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) <= rad {
                let px = pixel_rgb(rgba, ((y * w + x) as usize) * 4);
                sum = [sum[0] + px[0], sum[1] + px[1], sum[2] + px[2]];
                count += 1;
            }
        }
    }
    if count == 0 {
        return BareWallReference::default();
    }
    let wall_rgb = sum.map(|s| (s / count as f32).clamp(0.08, 1.0));
    let luma =
        (0.2126 * wall_rgb[0] + 0.7152 * wall_rgb[1] + 0.0722 * wall_rgb[2]).clamp(0.30, 0.92);
    let scan_white_luma = scan_white
        .and_then(|(sw, sh, data)| sample_scan_white(sw, sh, data, center))
        .unwrap_or(luma);
    BareWallReference {
        wall_rgb,
        scan_white_luma,
    }
}

fn sample_scan_white(sw: u32, sh: u32, data: &[u8], center: [f32; 2]) -> Option<f32> {
    if sw == 0 || sh == 0 || data.len() < (sw as usize) * (sh as usize) {
        return None;
    }
    let x = ((center[0].clamp(0.0, 1.0)) * (sw - 1) as f32).round() as i32;
    let y = ((center[1].clamp(0.0, 1.0)) * (sh - 1) as f32).round() as i32;
    let (mut sum, mut n) = (0.0_f32, 0_u32);
    for dy in -2_i32..=2 {
        for dx in -2_i32..=2 {
            let sx = (x + dx).clamp(0, sw as i32 - 1) as u32;
            let sy = (y + dy).clamp(0, sh as i32 - 1) as u32;
            sum += f32::from(data[(sy * sw + sx) as usize]) / 255.0;
            n += 1;
        }
    }
    (n > 0).then(|| (sum / n as f32).clamp(0.15, 1.0))
}

/// Normalises a camera pixel against `cal` to cancel warm/cool camera white-balance shifts
/// while preserving hue ratios when highlights approach 1.0.
#[must_use]
pub fn calibrate_pixel(rgb: [f32; 3], cal: &BareWallReference) -> [f32; 3] {
    let scale = cal.scan_white_luma.clamp(0.15, 1.0);
    let mut out = [
        (rgb[0] / cal.wall_rgb[0].max(0.06)) * scale,
        (rgb[1] / cal.wall_rgb[1].max(0.06)) * scale,
        (rgb[2] / cal.wall_rgb[2].max(0.06)) * scale,
    ];
    let peak = out[0].max(out[1]).max(out[2]);
    if peak > 1.0 {
        // Uniform gamut compression preserves hue angle instead of clipping channels unevenly.
        out = [out[0] / peak, out[1] / peak, out[2] / peak];
    }
    clamp_rgb(out)
}

/// Why the waiting ring asks the user to hold up a different object or try again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryReason {
    /// No distinct object colour found inside the ring yet.
    NoObject,
    /// Only skin/hand tones were seen inside the ring.
    SkinOnly,
    /// The sampled object was too grey/desaturated to name or project cleanly.
    TooGrey,
}

/// Result of inspecting one camera frame inside the waiting ring.
#[derive(Debug, Clone, PartialEq)]
pub enum SampleOutcome {
    /// A clear non-skin, non-grey object colour was extracted.
    Sampled {
        /// White-calibrated unboosted colour.
        raw_rgb: [f32; 3],
        /// Boosted colour ready to light the wall.
        boosted_rgb: [f32; 3],
        /// Household colour name.
        name: &'static str,
        /// Sampling confidence in `0.0..=1.0`.
        confidence: f32,
    },
    /// Prompt the user gently to reposition or hold a coloured object instead of a bare hand.
    AskAgain(RetryReason),
}

/// Detects skin-like colours across light, olive, tan, and deep complexions without rejecting
/// high-chroma orange (tangerine/carrot) or red (jumper/berry) objects.
#[must_use]
pub fn is_skin_tone(rgb: [f32; 3]) -> bool {
    let [r, g, b] = clamp_rgb(rgb);
    if !(r > g && r > b && (r - b) >= 0.03) {
        return false;
    }
    let (h, s, v) = rgb_to_hsv([r, g, b]);
    if v < 0.12 {
        return false;
    }
    let [_, oa, ob] = srgb_to_oklab([r, g, b]);
    let chroma = oa.hypot(ob);
    let cb = 128.0 + (-0.168_736 * r - 0.331_264 * g + 0.5 * b) * 255.0;
    let cr = 128.0 + (0.5 * r - 0.418_688 * g - 0.081_312 * b) * 255.0;
    let ycbcr_skin = (76.0..=130.0).contains(&cb) && (132.0..=175.0).contains(&cr);
    ((3.0..=45.0).contains(&h) || ycbcr_skin) && s < 0.59 && chroma < 0.145
}

/// Samples the waiting ring inside an RGBA8 camera frame, rejecting lower-edge finger colours,
/// skin tones, bare-wall pixels, and near-grey desaturated pixels.
#[must_use]
pub fn sample_ring_object(
    rgba: &[u8],
    width: u32,
    height: u32,
    ring: &RingPlacement,
    cal: &BareWallReference,
    boost_pct: f32,
) -> SampleOutcome {
    let w = width.max(1);
    let h = height.max(1);
    if rgba.len() < (w as usize) * (h as usize) * 4 {
        return SampleOutcome::AskAgain(RetryReason::NoObject);
    }
    let center = ring.normalized_center();
    let cx = center[0] * w as f32;
    let cy = center[1] * h as f32;
    let rad = (w.min(h) as f32 * 0.12).max(6.0);
    let wall_lab = srgb_to_oklab(calibrate_pixel(cal.wall_rgb, cal));
    let finger_lab = measure_lower_edge_finger(rgba, w, h, cx, cy, rad, cal, wall_lab);
    let cands = collect_core_candidates(rgba, w, h, cx, cy, rad, cal, wall_lab, finger_lab);
    if cands.selected.is_empty() {
        let reason = if cands.skin_hits > cands.grey_hits && cands.skin_hits > 0 {
            RetryReason::SkinOnly
        } else if cands.grey_hits > 0 {
            RetryReason::TooGrey
        } else {
            RetryReason::NoObject
        };
        return SampleOutcome::AskAgain(reason);
    }
    let raw_rgb = strongest_chroma_average(&cands.selected);
    SampleOutcome::Sampled {
        raw_rgb,
        boosted_rgb: boost_colour(raw_rgb, boost_pct),
        name: name_colour(raw_rgb),
        confidence: (cands.selected.len() as f32 / 16.0).clamp(0.25, 1.0),
    }
}

struct CoreCandidates {
    /// `(chroma, weight, oklab)`
    selected: Vec<(f32, f32, [f32; 3])>,
    skin_hits: usize,
    grey_hits: usize,
}

fn measure_lower_edge_finger(
    rgba: &[u8],
    w: u32,
    h: u32,
    cx: f32,
    cy: f32,
    rad: f32,
    cal: &BareWallReference,
    wall_lab: [f32; 3],
) -> Option<[f32; 3]> {
    let y0 = (cy + 0.50 * rad).floor().max(0.0) as u32;
    let y1 = (cy + rad).ceil().min((h - 1) as f32) as u32;
    let [x0, x1, _, _] = ring_bounds(cx, cy, 0.75 * rad, rad, w, h);
    let (mut sum, mut n) = ([0.0_f32; 3], 0_u32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let px = calibrate_pixel(pixel_rgb(rgba, ((y * w + x) as usize) * 4), cal);
            let lab = srgb_to_oklab(px);
            if oklab_dist(lab, wall_lab) > 0.05 && is_skin_tone(px) {
                for c in 0..3 {
                    sum[c] += lab[c];
                }
                n += 1;
            }
        }
    }
    (n >= 3).then(|| sum.map(|s| s / n as f32))
}

#[allow(clippy::too_many_arguments)]
fn collect_core_candidates(
    rgba: &[u8],
    w: u32,
    h: u32,
    cx: f32,
    cy: f32,
    rad: f32,
    cal: &BareWallReference,
    wall_lab: [f32; 3],
    finger_lab: Option<[f32; 3]>,
) -> CoreCandidates {
    let core_r = rad * 0.62;
    let [x0, x1, y0, y1] = ring_bounds(cx, cy, core_r, core_r, w, h);
    let (mut selected, mut skin_hits, mut grey_hits) = (Vec::new(), 0_usize, 0_usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dist = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
            if dist > core_r {
                continue;
            }
            let px = calibrate_pixel(pixel_rgb(rgba, ((y * w + x) as usize) * 4), cal);
            let lab = srgb_to_oklab(px);
            if oklab_dist(lab, wall_lab) < 0.05 {
                continue;
            }
            let chroma = lab[1].hypot(lab[2]);
            let (_, sat, _) = rgb_to_hsv(px);
            if chroma < 0.045 || sat < 0.14 {
                grey_hits += 1;
                continue;
            }
            if finger_lab.is_some_and(|fl| {
                oklab_dist(lab, fl) < 0.085 && chroma <= fl[1].hypot(fl[2]) + 0.08
            }) || is_skin_tone(px)
            {
                skin_hits += 1;
                continue;
            }
            let core_weight = (1.0 - (dist / core_r) * 0.5).max(0.3);
            selected.push((chroma, chroma * core_weight, lab));
        }
    }
    CoreCandidates {
        selected,
        skin_hits,
        grey_hits,
    }
}

fn strongest_chroma_average(items: &[(f32, f32, [f32; 3])]) -> [f32; 3] {
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| b.0.total_cmp(&a.0));
    let keep = (sorted.len() * 3 / 10).max(1).min(sorted.len());
    let (mut acc, mut w_sum) = ([0.0_f32; 3], 0.0_f32);
    for &(_, w, lab) in &sorted[..keep] {
        let wt = w.max(1e-4);
        acc = [
            acc[0] + lab[0] * wt,
            acc[1] + lab[1] * wt,
            acc[2] + lab[2] * wt,
        ];
        w_sum += wt;
    }
    oklab_to_srgb(acc.map(|v| v / w_sum))
}

/// Applies `boost_pct` (`0..=100`) in perceptual `OKLab` without shifting hue.
#[must_use]
pub fn boost_colour(rgb: [f32; 3], boost_pct: f32) -> [f32; 3] {
    let t = clamp_finite(boost_pct, 0.0, 100.0, DEFAULT_BOOST_PCT) / 100.0;
    let [l, a, b] = srgb_to_oklab(clamp_rgb(rgb));
    oklab_to_srgb([
        (l + (0.72 - l) * (0.28 * t)).clamp(0.18, 0.94),
        a * (1.0 + 0.65 * t),
        b * (1.0 + 0.65 * t),
    ])
}

/// Maps a calibrated colour to a plain household colour name.
#[must_use]
pub fn name_colour(rgb: [f32; 3]) -> &'static str {
    let (h, s, v) = rgb_to_hsv(clamp_rgb(rgb));
    if v < 0.10 {
        return "black";
    }
    if s < 0.14 {
        return if v > 0.78 { "white" } else { "grey" };
    }
    if !(15.0..335.0).contains(&h) {
        return if v < 0.68 || h >= 335.0 {
            "crimson"
        } else {
            "red"
        };
    }
    match h {
        h if h < 41.0 => "orange",
        h if h < 72.0 => "yellow",
        h if h < 168.0 => "green",
        h if h < 255.0 => "blue",
        h if h < 315.0 => "purple",
        _ => "crimson",
    }
}

/// Progress of holding an object steady inside the waiting ring.
#[derive(Debug, Clone, PartialEq)]
pub enum RingProgress {
    /// Waiting / closing ring (`0.0..1.0`).
    Closing(f32),
    /// Held steady long enough; colour latched.
    Locked {
        /// Latched colour ready to project.
        swatch: BorrowedSwatch,
    },
    /// Asked to try again (e.g. skin-only or near-grey).
    AskAgain(RetryReason),
}

/// Stateful hold-to-lock tracker for the waiting ring (~1 s steady hold).
#[derive(Debug, Clone, PartialEq)]
pub struct RingHoldTracker {
    hold_seconds: f64,
    elapsed: f64,
    pending_lab: Option<[f32; 3]>,
}

impl Default for RingHoldTracker {
    fn default() -> Self {
        Self::new(DEFAULT_HOLD_SECONDS)
    }
}

impl RingHoldTracker {
    /// Creates a ring latch requiring `hold_seconds` steady seconds.
    #[must_use]
    pub fn new(hold_seconds: f64) -> Self {
        let hold_seconds = if hold_seconds.is_finite() {
            hold_seconds.max(0.1)
        } else {
            DEFAULT_HOLD_SECONDS
        };
        Self {
            hold_seconds,
            elapsed: 0.0,
            pending_lab: None,
        }
    }

    /// Resets ring progress back to open/waiting.
    pub fn reset(&mut self) {
        self.elapsed = 0.0;
        self.pending_lab = None;
    }

    /// Advances the ring by `dt_secs` with the latest [`SampleOutcome`].
    pub fn step(&mut self, dt_secs: f64, outcome: &SampleOutcome) -> RingProgress {
        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        match outcome {
            SampleOutcome::AskAgain(reason) => {
                self.reset();
                RingProgress::AskAgain(*reason)
            }
            SampleOutcome::Sampled {
                raw_rgb,
                boosted_rgb,
                ..
            } => {
                let lab = srgb_to_oklab(*raw_rgb);
                let steady = self.pending_lab.is_some_and(|p| oklab_dist(p, lab) < 0.09);
                self.elapsed = if steady { self.elapsed + dt } else { dt };
                self.pending_lab = Some(lab);
                if self.elapsed >= self.hold_seconds {
                    self.reset();
                    RingProgress::Locked {
                        swatch: BorrowedSwatch::new(*boosted_rgb, BorrowOrigin::CameraRing),
                    }
                } else {
                    RingProgress::Closing((self.elapsed / self.hold_seconds) as f32)
                }
            }
        }
    }
}

fn pixel_rgb(rgba: &[u8], idx: usize) -> [f32; 3] {
    [rgba[idx], rgba[idx + 1], rgba[idx + 2]].map(|v| f32::from(v) / 255.0)
}

fn clamp_rgb(rgb: [f32; 3]) -> [f32; 3] {
    rgb.map(|c| clamp_finite(c, 0.0, 1.0, 0.0))
}

/// Formats `[0..=1]` RGB into lowercase `#rrggbb`.
#[must_use]
pub fn rgb_to_hex(rgb: [f32; 3]) -> String {
    let [r, g, b] = clamp_rgb(rgb).map(|v| (v * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn rgb_to_hsv([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (
        h.rem_euclid(360.0),
        if max < 1e-6 { 0.0 } else { d / max },
        max,
    )
}

fn srgb_to_oklab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let to_lin = |c: f32| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (rl, gl, bl) = (to_lin(r), to_lin(g), to_lin(b));
    let l = (0.412_221_46 * rl + 0.536_332_55 * gl + 0.051_445_995 * bl).cbrt();
    let m = (0.211_903_5 * rl + 0.680_699_5 * gl + 0.107_396_96 * bl).cbrt();
    let s = (0.088_302_46 * rl + 0.281_718_85 * gl + 0.629_978_7 * bl).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn oklab_to_srgb([l, a, b]: [f32; 3]) -> [f32; 3] {
    let to_srgb = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    };
    let (l_, m_, s_) = (
        l + 0.396_337_78 * a + 0.215_803_76 * b,
        l - 0.105_561_346 * a - 0.063_854_17 * b,
        l - 0.089_484_18 * a - 1.291_485_5 * b,
    );
    let (lc, mc, sc) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    clamp_rgb([
        to_srgb(4.076_741_7 * lc - 3.307_711_6 * mc + 0.230_969_94 * sc),
        to_srgb(-1.268_438 * lc + 2.609_757_4 * mc - 0.341_319_38 * sc),
        to_srgb(-0.004_196_086_3 * lc - 0.703_418_6 * mc + 1.707_614_7 * sc),
    ])
}

fn oklab_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::{Source, SourceKind};
    use crate::undo::History;

    fn ring_frame(
        ring: &RingPlacement,
        obj: Option<[f32; 3]>,
        finger: Option<[f32; 3]>,
        tint: [f32; 3],
    ) -> Vec<u8> {
        let mut rgba = vec![0_u8; 160 * 90 * 4];
        let c = ring.normalized_center();
        let (cx, cy, rad) = (c[0] * 160.0, c[1] * 90.0, 90.0 * 0.12);
        for y in 0..90_u32 {
            for x in 0..160_u32 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let mut rgb = [0.85, 0.85, 0.85];
                if let (Some(f), true) = (
                    finger,
                    dx.abs() <= 0.65 * rad && dy >= 0.48 * rad && dy <= rad,
                ) {
                    rgb = f;
                }
                if let (Some(o), true) = (obj, dx.hypot(dy) <= 0.46 * rad) {
                    rgb = o;
                }
                let i = ((y * 160 + x) as usize) * 4;
                rgba[i..i + 3].copy_from_slice(
                    &[0, 1, 2].map(|k| ((rgb[k] * tint[k]).clamp(0.0, 1.0) * 255.0).round() as u8),
                );
                rgba[i + 3] = 255;
            }
        }
        rgba
    }

    #[test]
    fn borrow_rejects_skin_and_names_six_household_objects() {
        let ring = RingPlacement::Right;
        let scan_white = vec![217_u8; 64 * 36];
        let skins = [[0.92, 0.74, 0.62], [0.76, 0.56, 0.42], [0.54, 0.36, 0.25]];
        let tints = [
            ("warm 3000K", [1.0, 0.74, 0.44]),
            ("cool 6500K", [0.76, 0.88, 1.0]),
        ];
        let objects = [
            ("lemon", [0.95, 0.88, 0.12], &["yellow"][..]),
            ("lime/leaf", [0.22, 0.74, 0.24], &["green"][..]),
            ("jumper/berry", [0.82, 0.14, 0.20], &["red", "crimson"][..]),
            ("denim/sky", [0.18, 0.42, 0.85], &["blue"][..]),
            ("tangerine/carrot", [0.95, 0.48, 0.10], &["orange"][..]),
            ("lavender/plum", [0.58, 0.32, 0.76], &["purple"][..]),
        ];
        for (tint_name, tint) in tints {
            let bare = ring_frame(&ring, None, None, tint);
            let cal = bare_wall_from_ring(&bare, 160, 90, &ring, Some((64, 36, &scan_white)));
            for skin in skins {
                let hand = ring_frame(&ring, Some(skin), Some(skin), tint);
                assert_eq!(
                    sample_ring_object(&hand, 160, 90, &ring, &cal, 50.0),
                    SampleOutcome::AskAgain(RetryReason::SkinOnly)
                );
            }
            let grey = ring_frame(&ring, Some([0.48, 0.49, 0.50]), None, tint);
            assert_eq!(
                sample_ring_object(&grey, 160, 90, &ring, &cal, 50.0),
                SampleOutcome::AskAgain(RetryReason::TooGrey)
            );
            for (item, obj_rgb, expected) in objects {
                let frame = ring_frame(&ring, Some(obj_rgb), Some(skins[1]), tint);
                let SampleOutcome::Sampled { name, .. } =
                    sample_ring_object(&frame, 160, 90, &ring, &cal, 50.0)
                else {
                    panic!("{item} under {tint_name} was rejected");
                };
                assert!(
                    expected.contains(&name),
                    "{item} under {tint_name} => {name:?}"
                );
            }
        }
    }

    #[test]
    fn extra_persistence_and_undoable_solid_history_work_without_schema_bump() {
        let mut p = Project::default();
        p.sources.push(Source {
            id: "wall-solid".into(),
            kind: SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
        });
        let before = read_borrow_colour_state(&p);
        assert_eq!(
            (before.ring.clone(), before.boost_pct, before.keeps),
            (RingPlacement::Right, 50.0, 2)
        );
        let mut after = before.clone();
        after.record_borrow([0.95, 0.88, 0.12], BorrowOrigin::CameraRing);
        let cmd = RecordBorrowedColour {
            solid_source_id: Some("wall-solid".into()),
            before_state: before,
            after_state: after.clone(),
            before_solid: Some([1.0, 1.0, 1.0, 1.0]),
            after_solid: after.primary_rgba(),
            coalesce: None,
        };
        let mut history = History::default();
        history.push_named(&mut p, "Borrow lemon", Box::new(cmd));
        let loaded = read_borrow_colour_state(&Project::from_toml(&p.to_toml().unwrap()).unwrap());
        assert_eq!(
            loaded.primary.as_ref().map(|s| s.name.as_str()),
            Some("yellow")
        );
        assert!(
            matches!(p.source("wall-solid").map(|s| &s.kind), Some(SourceKind::Solid { color }) if (color[0] - 0.95).abs() < 1e-4)
        );
        assert!(history.undo(&mut p));
        assert!(read_borrow_colour_state(&p).primary.is_none());
        let solid = p.source("wall-solid").map(|s| &s.kind);
        assert_eq!(
            solid,
            Some(&SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0]
            })
        );
    }

    #[test]
    fn ring_hold_tracker_closes_over_one_second_and_resets_on_skin() {
        let mut tracker = RingHoldTracker::new(1.0);
        let lemon = SampleOutcome::Sampled {
            raw_rgb: [0.95, 0.88, 0.12],
            boosted_rgb: [0.98, 0.91, 0.10],
            name: "yellow",
            confidence: 0.9,
        };
        assert!(matches!(tracker.step(0.4, &lemon), RingProgress::Closing(p) if p > 0.3));
        assert_eq!(
            tracker.step(0.2, &SampleOutcome::AskAgain(RetryReason::SkinOnly)),
            RingProgress::AskAgain(RetryReason::SkinOnly)
        );
        assert!(matches!(
            tracker.step(0.6, &lemon),
            RingProgress::Closing(_)
        ));
        assert!(matches!(
            tracker.step(0.5, &lemon),
            RingProgress::Locked { .. }
        ));
    }
}
