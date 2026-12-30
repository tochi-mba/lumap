//! Names every camera-vs-expected difference on the wall as shadow, body, other light, or
//! unknown (too dark to tell), while slowly ageing the empty room's ambient picture and ignoring
//! sudden room-light changes.
//!
//! The scan's own `Arc<Gray>` calibration photos are never mutated; all ageing lives inside
//! [`WallClassifier`]'s private `ambient_delta` buffer.

use crate::Gray;
use std::collections::VecDeque;

/// Default classification grid width.
pub const GRID_W: u32 = 160;
/// Default classification grid height.
pub const GRID_H: u32 = 90;
/// Minimum projector headroom (`E - B`) in grey levels before a cell can be judged.
pub const MIN_CONTRAST: f32 = 18.0;
/// Noise tolerance in grey levels around expected brightness and ambient black.
pub const NOISE_MARGIN: f32 = 14.0;
/// Levels above aged white required to classify a pixel as external light (torch, headlights).
pub const OTHER_LIGHT_MARGIN: f32 = 24.0;
/// Fraction of valid cells differing at once that signals a room-light or exposure jump.
pub const LIGHT_CHANGE_SHARE: f32 = 0.60;
/// Seconds a detected global light change must hold steady before adopting the new baseline.
pub const LAMP_SETTLE_SECS: f64 = 1.0;
/// Exponential ageing time constant for slow ambient drift such as sunset (10 minutes).
pub const AMBIENT_TAU_SECS: f64 = 600.0;
/// Seconds a non-person static shape must stay unchanged before becoming tonight's furniture.
pub const FURNITURE_AGE_SECS: f64 = 600.0;
/// Minimum high-pass texture strength (grey levels) before wall pattern matching is trusted.
const MIN_TEXTURE: f32 = 4.0;
/// Residual difference allowed when comparing high-pass wall pattern under a shadow.
const PATTERN_TOL: f32 = 9.0;
/// Plain-English line shown when too much of the wall is dark content to tell shadows apart.
pub const TOO_DARK_MSG: &str =
    "The picture is too dark here for the camera to tell a shadow from the picture.";
/// Plain-English line shown while refitting after a room-light or exposure change.
pub const LIGHT_CHANGED_MSG: &str = "The light in the room changed: looking again...";
/// Plain-English line shown when no camera sees the wall.
pub const NO_CAMERA_MSG: &str = "This needs a camera that sees the wall";

/// Classification of one wall cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellLabel {
    /// Matches expected wall brightness and texture.
    #[default]
    Empty,
    /// Blocked projector light showing the wall's own ambient level and texture.
    Shadow,
    /// Occluding body whose brightness or local texture differs from the empty wall and shadow.
    Body,
    /// Dark projected content (`E - B < 18`): cannot be judged as empty or shadowed.
    Unknown,
    /// Brighter than the brightest projection the wall could show (torch, headlights).
    OtherLight,
}

/// Share of valid wall cells in each state, suitable for UI summaries and diagnostics.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CellShares {
    /// Fraction of valid cells matching the expected empty wall.
    pub empty: f32,
    /// Fraction of valid cells classified as cast shadow.
    pub shadow: f32,
    /// Fraction of valid cells classified as body.
    pub body: f32,
    /// Fraction of valid cells too dark to judge.
    pub unknown: f32,
    /// Fraction of valid cells brighter than maximum projection.
    pub other_light: f32,
    /// True while a global light/exposure jump (`> 60%`) is settling.
    pub light_changed: bool,
    /// True when more than half of reachable cells are too dark to judge.
    pub too_dark: bool,
}

/// Notice emitted when a static non-person object is absorbed as furniture for tonight.
#[derive(Debug, Clone, PartialEq)]
pub struct FurnitureNotice {
    /// Identifier that can be passed to [`WallClassifier::undo_furniture`].
    pub id: u64,
    /// Cell indices belonging to this furniture patch.
    pub cells: Vec<usize>,
    /// Plain-English editor notice.
    pub message: String,
    /// Ambient offset that was added to these cells (kept so undo restores cleanly).
    pub offsets: Vec<f32>,
}

/// Inputs for one frame of wall classification.
pub struct FrameInput<'a> {
    /// Observed camera luma frame matching the classifier dimensions.
    pub observed: &'a Gray,
    /// Exposure-fitted lower expected bound per pixel (from `ExpectedRange::lo`).
    pub expected_lo: &'a [u8],
    /// Exposure-fitted upper expected bound per pixel (from `ExpectedRange::hi`).
    pub expected_hi: &'a [u8],
    /// Projector-reach flag per pixel (from `ExpectedRange::reach`).
    pub reach: &'a [bool],
    /// Exposure gain applied to the scan basis (`observed ≈ gain * expected + offset`).
    pub gain: f32,
    /// Exposure offset applied to the scan basis.
    pub offset: f32,
    /// Monotonic frame timestamp in seconds.
    pub t_secs: f64,
    /// Optional binary person mask (`> 0` marks pixels belonging to a detected person).
    pub person_mask: Option<&'a Gray>,
}

/// Output of one call to [`WallClassifier::classify`].
#[derive(Debug, Clone)]
pub struct WhatIsItReport {
    /// Grid width.
    pub width: u32,
    /// Grid height.
    pub height: u32,
    /// Per-cell classification.
    pub labels: Vec<CellLabel>,
    /// Summary fractions and status flags.
    pub shares: CellShares,
    /// Binary mask (`255` where `Shadow` or `Body`, `0` elsewhere).
    pub people_mask: Gray,
    /// Emitted when a non-person static shape ages into tonight's furniture.
    pub furniture_added: Option<FurnitureNotice>,
}

#[derive(Debug, Clone)]
struct TrackedBlob {
    id: u64,
    centroid: (f32, f32),
    first_seen: f64,
    is_person: bool,
}

#[derive(Debug, Clone)]
struct FurnitureRecord {
    id: u64,
    cells: Vec<usize>,
    offsets: Vec<f32>,
}

/// Stateful per-projector wall classifier that ages ambient light and protects against jumps.
#[derive(Debug, Clone)]
pub struct WallClassifier {
    width: u32,
    height: u32,
    base_black: Vec<f32>,
    span: Vec<f32>,
    black_hp: Vec<f32>,
    texture_strength: Vec<f32>,
    ambient_delta: Vec<f32>,
    last_labels: Vec<CellLabel>,
    last_mask: Gray,
    last_t: Option<f64>,
    lamp_since: Option<f64>,
    blobs: Vec<TrackedBlob>,
    furniture: Vec<FurnitureRecord>,
    next_id: u64,
}

impl WallClassifier {
    /// Builds a classifier from immutable scan calibration photos (`white`, `black`).
    #[must_use]
    pub fn new(white: &Gray, black: &Gray) -> Self {
        let (width, height) = (black.width, black.height);
        let n = width as usize * height as usize;
        let base_black: Vec<f32> = black.data.iter().copied().map(f32::from).collect();
        let span: Vec<f32> = (0..n)
            .map(|i| {
                let w = white.data.get(i).copied().unwrap_or(0);
                let b = black.data.get(i).copied().unwrap_or(0);
                f32::from(w.saturating_sub(b))
            })
            .collect();
        let black_hp = high_pass(&base_black, width as usize, height as usize);
        let texture_strength = local_strength(&black_hp, width as usize, height as usize);
        Self {
            width,
            height,
            base_black,
            span,
            black_hp,
            texture_strength,
            ambient_delta: vec![0.0; n],
            last_labels: vec![CellLabel::Empty; n],
            last_mask: Gray::new(width, height),
            last_t: None,
            lamp_since: None,
            blobs: Vec::new(),
            furniture: Vec::new(),
            next_id: 1,
        }
    }

    /// True when this classifier's dimensions match `(width, height)`.
    #[must_use]
    pub fn matches_size(&self, width: u32, height: u32) -> bool {
        self.width == width && self.height == height
    }

    /// Current aged ambient delta at cell index `i` (0 for fresh scan).
    #[must_use]
    pub fn ambient_delta_at(&self, i: usize) -> f32 {
        self.ambient_delta.get(i).copied().unwrap_or(0.0)
    }

    /// Reverts a previously absorbed furniture patch so it is judged as a live shape again.
    pub fn undo_furniture(&mut self, id: u64) -> bool {
        let Some(pos) = self.furniture.iter().position(|r| r.id == id) else {
            return false;
        };
        let rec = self.furniture.remove(pos);
        for (&idx, &off) in rec.cells.iter().zip(&rec.offsets) {
            if let Some(d) = self.ambient_delta.get_mut(idx) {
                *d -= off;
            }
        }
        true
    }

    /// Classifies one observed frame, updating ambient ageing and tracking static non-person
    /// shapes.
    #[must_use]
    pub fn classify(&mut self, input: &FrameInput<'_>) -> WhatIsItReport {
        let (w, h) = (self.width as usize, self.height as usize);
        let n = w * h;
        if input.observed.width != self.width
            || input.observed.height != self.height
            || input.observed.data.len() != n
            || input.expected_lo.len() != n
            || input.expected_hi.len() != n
            || input.reach.len() != n
        {
            return self.empty_report();
        }
        let dt = self
            .last_t
            .map_or(0.0, |prev| (input.t_secs - prev).max(0.0));
        self.last_t = Some(input.t_secs);
        let obs_f: Vec<f32> = input.observed.data.iter().copied().map(f32::from).collect();
        let obs_hp = high_pass(&obs_f, w, h);

        let (differ_count, valid_count, deltas) = self.measure_residuals(input, &obs_f);
        let light_changed =
            valid_count > 0 && (differ_count as f32 / valid_count as f32) > LIGHT_CHANGE_SHARE;
        if light_changed {
            return self.handle_light_change(input.t_secs, &deltas);
        }
        self.lamp_since = None;

        let labels = self.label_cells(input, &obs_f, &obs_hp);
        let mut mask = Gray::new(self.width, self.height);
        for (i, &lbl) in labels.iter().enumerate() {
            if matches!(lbl, CellLabel::Shadow | CellLabel::Body) {
                mask.data[i] = 255;
            }
        }
        self.age_ambient(input, &obs_f, &labels, dt);
        let furniture_added = self.track_furniture(input, &obs_f, &labels);
        let shares = summarize_shares(&labels, input.reach, false);
        self.last_labels.clone_from(&labels);
        self.last_mask = mask.clone();
        WhatIsItReport {
            width: self.width,
            height: self.height,
            labels,
            shares,
            people_mask: mask,
            furniture_added,
        }
    }

    fn empty_report(&self) -> WhatIsItReport {
        WhatIsItReport {
            width: self.width,
            height: self.height,
            labels: vec![CellLabel::Unknown; self.width as usize * self.height as usize],
            shares: CellShares {
                unknown: 1.0,
                too_dark: true,
                ..CellShares::default()
            },
            people_mask: Gray::new(self.width, self.height),
            furniture_added: None,
        }
    }

    fn measure_residuals(&self, input: &FrameInput<'_>, obs: &[f32]) -> (usize, usize, Vec<f32>) {
        let mut differ = 0usize;
        let mut valid = 0usize;
        let mut deltas = Vec::with_capacity(obs.len() / 2);
        for (i, &o) in obs.iter().enumerate() {
            if !input.reach[i] {
                continue;
            }
            let drift = self.ambient_delta[i] * input.gain;
            let e_lo = (f32::from(input.expected_lo[i]) + drift).clamp(0.0, 255.0);
            let e_hi = (f32::from(input.expected_hi[i]) + drift).clamp(0.0, 255.0);
            let b_fit = ((self.base_black[i] + self.ambient_delta[i]) * input.gain + input.offset)
                .clamp(0.0, 255.0);
            if e_lo - b_fit < MIN_CONTRAST {
                continue;
            }
            valid += 1;
            let mid = 0.5 * (e_lo + e_hi);
            let raw_delta = (o - mid) / input.gain.max(0.1);
            deltas.push(raw_delta);
            if o < e_lo - NOISE_MARGIN || o > e_hi + NOISE_MARGIN {
                differ += 1;
            }
        }
        (differ, valid, deltas)
    }

    fn handle_light_change(&mut self, t_secs: f64, deltas: &[f32]) -> WhatIsItReport {
        let since = *self.lamp_since.get_or_insert(t_secs);
        if t_secs - since >= LAMP_SETTLE_SECS {
            let shift = median(deltas);
            for d in &mut self.ambient_delta {
                *d = (*d + shift).clamp(-200.0, 200.0);
            }
            self.lamp_since = None;
            let n = self.width as usize * self.height as usize;
            let labels = vec![CellLabel::Empty; n];
            let mask = Gray::new(self.width, self.height);
            self.last_labels.clone_from(&labels);
            self.last_mask = mask.clone();
            return WhatIsItReport {
                width: self.width,
                height: self.height,
                labels,
                shares: CellShares {
                    empty: 1.0,
                    ..CellShares::default()
                },
                people_mask: mask,
                furniture_added: None,
            };
        }
        let shares = CellShares {
            light_changed: true,
            ..summarize_shares(&self.last_labels, &vec![true; self.last_labels.len()], true)
        };
        WhatIsItReport {
            width: self.width,
            height: self.height,
            labels: self.last_labels.clone(),
            shares,
            people_mask: self.last_mask.clone(),
            furniture_added: None,
        }
    }

    fn label_cells(&self, input: &FrameInput<'_>, obs: &[f32], obs_hp: &[f32]) -> Vec<CellLabel> {
        let n = obs.len();
        let mut labels = vec![CellLabel::Empty; n];
        for i in 0..n {
            let depth_person = input
                .person_mask
                .is_some_and(|m| m.data.get(i).copied().unwrap_or(0) > 0);
            if !input.reach[i] {
                labels[i] = if depth_person {
                    CellLabel::Body
                } else {
                    CellLabel::Unknown
                };
                continue;
            }
            let drift = self.ambient_delta[i] * input.gain;
            let e_lo = (f32::from(input.expected_lo[i]) + drift).clamp(0.0, 255.0);
            let e_hi = (f32::from(input.expected_hi[i]) + drift).clamp(0.0, 255.0);
            let b_eff = self.base_black[i] + self.ambient_delta[i];
            let b_fit = (b_eff * input.gain + input.offset).clamp(0.0, 255.0);
            let w_fit = ((b_eff + self.span[i]) * input.gain + input.offset).clamp(0.0, 255.0);
            let o = obs[i];

            if o > w_fit + OTHER_LIGHT_MARGIN {
                labels[i] = CellLabel::OtherLight;
                continue;
            }
            if e_lo - b_fit < MIN_CONTRAST {
                labels[i] = if depth_person {
                    CellLabel::Body
                } else {
                    CellLabel::Unknown
                };
                continue;
            }
            let has_tex = self.texture_strength[i] >= MIN_TEXTURE;
            let tol = PATTERN_TOL.min(self.texture_strength[i] * 0.45).max(2.0);
            let pattern_fits = has_tex && (obs_hp[i] - self.black_hp[i] * input.gain).abs() <= tol;
            let in_expected = o >= e_lo - NOISE_MARGIN && o <= e_hi + NOISE_MARGIN;
            if in_expected {
                let tex_erased =
                    has_tex && !pattern_fits && obs_hp[i].abs() < self.black_hp[i].abs() * 0.5;
                labels[i] = if tex_erased {
                    CellLabel::Body
                } else {
                    CellLabel::Empty
                };
                continue;
            }
            let near_b = (o - b_fit).abs() <= NOISE_MARGIN;
            labels[i] = if near_b {
                if has_tex {
                    if pattern_fits {
                        CellLabel::Shadow
                    } else {
                        CellLabel::Body
                    }
                } else if b_fit - o > 4.0 {
                    CellLabel::Body
                } else {
                    CellLabel::Shadow
                }
            } else {
                CellLabel::Body
            };
        }
        labels
    }

    fn age_ambient(&mut self, input: &FrameInput<'_>, obs: &[f32], labels: &[CellLabel], dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let alpha = (1.0 - (-dt / AMBIENT_TAU_SECS).exp()) as f32;
        let gain = input.gain.max(0.1);
        for (i, &o) in obs.iter().enumerate() {
            if !input.reach[i] || labels[i] != CellLabel::Empty {
                continue;
            }
            let person = input
                .person_mask
                .is_some_and(|m| m.data.get(i).copied().unwrap_or(0) > 0);
            if person {
                continue;
            }
            let drift = self.ambient_delta[i] * input.gain;
            let mid = 0.5 * (f32::from(input.expected_lo[i]) + f32::from(input.expected_hi[i]));
            let resid = (o - (mid + drift)) / gain;
            if resid.abs() <= NOISE_MARGIN {
                self.ambient_delta[i] =
                    (self.ambient_delta[i] + alpha * resid).clamp(-200.0, 200.0);
            }
        }
    }

    fn track_furniture(
        &mut self,
        input: &FrameInput<'_>,
        obs: &[f32],
        labels: &[CellLabel],
    ) -> Option<FurnitureNotice> {
        let components = connected_diff_blobs(labels, self.width as usize, self.height as usize);
        let mut next_blobs = Vec::with_capacity(components.len());
        let mut added = None;
        for cells in components {
            let centroid = blob_centroid(&cells, self.width as usize);
            let person_hit = input.person_mask.is_some_and(|m| {
                cells
                    .iter()
                    .any(|&i| m.data.get(i).copied().unwrap_or(0) > 0)
            });
            let matched = self.blobs.iter().find(|b| {
                let dx = b.centroid.0 - centroid.0;
                let dy = b.centroid.1 - centroid.1;
                dx.hypot(dy) <= 6.0
            });
            let (id, first_seen, is_person) = if let Some(prev) = matched {
                (prev.id, prev.first_seen, prev.is_person || person_hit)
            } else {
                let id = self.next_id;
                self.next_id = self.next_id.saturating_add(1);
                (id, input.t_secs, person_hit)
            };
            if !is_person && input.t_secs - first_seen >= FURNITURE_AGE_SECS && added.is_none() {
                let offsets: Vec<f32> = cells
                    .iter()
                    .map(|&i| {
                        let mid = 0.5
                            * (f32::from(input.expected_lo[i]) + f32::from(input.expected_hi[i]));
                        let drift = self.ambient_delta[i] * input.gain;
                        (obs[i] - (mid + drift)) / input.gain.max(0.1)
                    })
                    .collect();
                for (&i, &off) in cells.iter().zip(&offsets) {
                    self.ambient_delta[i] = (self.ambient_delta[i] + off).clamp(-200.0, 200.0);
                }
                self.furniture.push(FurnitureRecord {
                    id,
                    cells: cells.clone(),
                    offsets: offsets.clone(),
                });
                added = Some(FurnitureNotice {
                    id,
                    cells,
                    message: "lumap now treats the new thing as furniture.".to_string(),
                    offsets,
                });
                continue;
            }
            next_blobs.push(TrackedBlob {
                id,
                centroid,
                first_seen,
                is_person,
            });
        }
        self.blobs = next_blobs;
        added
    }
}

fn summarize_shares(labels: &[CellLabel], reach: &[bool], light_changed: bool) -> CellShares {
    let mut counts = [0usize; 5];
    let mut total = 0usize;
    for (&lbl, &r) in labels.iter().zip(reach) {
        if !r {
            continue;
        }
        total += 1;
        match lbl {
            CellLabel::Empty => counts[0] += 1,
            CellLabel::Shadow => counts[1] += 1,
            CellLabel::Body => counts[2] += 1,
            CellLabel::Unknown => counts[3] += 1,
            CellLabel::OtherLight => counts[4] += 1,
        }
    }
    if total == 0 {
        return CellShares {
            unknown: 1.0,
            light_changed,
            too_dark: true,
            ..CellShares::default()
        };
    }
    let inv = 1.0 / total as f32;
    let unknown = counts[3] as f32 * inv;
    CellShares {
        empty: counts[0] as f32 * inv,
        shadow: counts[1] as f32 * inv,
        body: counts[2] as f32 * inv,
        unknown,
        other_light: counts[4] as f32 * inv,
        light_changed,
        too_dark: unknown > 0.5,
    }
}

fn high_pass(img: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h.saturating_sub(1));
        for x in 0..w {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w.saturating_sub(1));
            let mut sum = 0.0_f32;
            let mut count = 0usize;
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    sum += img[yy * w + xx];
                    count += 1;
                }
            }
            let mean = if count > 0 { sum / count as f32 } else { 0.0 };
            out[y * w + x] = img[y * w + x] - mean;
        }
    }
    out
}

fn local_strength(hp: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(1);
        let y1 = (y + 1).min(h.saturating_sub(1));
        for x in 0..w {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w.saturating_sub(1));
            let mut peak = 0.0_f32;
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    peak = peak.max(hp[yy * w + xx].abs());
                }
            }
            out[y * w + x] = peak;
        }
    }
    out
}

fn connected_diff_blobs(labels: &[CellLabel], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; w * h];
    let mut blobs = Vec::new();
    let mut queue = VecDeque::new();
    for start in 0..w * h {
        if seen[start] || !matches!(labels[start], CellLabel::Shadow | CellLabel::Body) {
            continue;
        }
        seen[start] = true;
        queue.push_back(start);
        let mut cells = Vec::new();
        while let Some(i) = queue.pop_front() {
            cells.push(i);
            let (x, y) = (i % w, i / w);
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < w && ny < h {
                    let j = ny * w + nx;
                    if !seen[j] && matches!(labels[j], CellLabel::Shadow | CellLabel::Body) {
                        seen[j] = true;
                        queue.push_back(j);
                    }
                }
            }
        }
        if cells.len() >= 12 {
            blobs.push(cells);
        }
    }
    blobs
}

fn blob_centroid(cells: &[usize], w: usize) -> (f32, f32) {
    let (mut sx, mut sy) = (0.0_f32, 0.0_f32);
    for &i in cells {
        sx += (i % w) as f32;
        sy += (i / w) as f32;
    }
    let inv = 1.0 / cells.len().max(1) as f32;
    (sx * inv, sy * inv)
}

fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[sorted.len() / 2]
}

#[cfg(test)]
#[path = "what_is_it_tests.rs"]
mod tests;
