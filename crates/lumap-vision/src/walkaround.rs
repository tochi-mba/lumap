//! Guided single-camera walkaround mode (`one-camera-walkaround`):
//!
//! Guides the user from spot to spot with one camera (e.g. a phone moved around the room),
//! checks framing/blockers/daylight contrast (`white - black` lift) and per-spot Wi-Fi lag
//! before spending minutes scanning, detects bumped vs new spots, fuses multi-view surface fits,
//! supports `"I watch from here"` seat markers, and maintains an interactive 3D room preview.

use crate::correspondence::Correspondence;
use crate::{shift, Gray};
use lumap_core::geom::Vec2;
use lumap_core::words::count;
use std::collections::HashMap;

/// Minimum projector-on minus projector-off brightness lift (0..255 levels) required before
/// scanning a spot (prevents 8-minute daylight bed scans that only decode a few hundred pixels).
pub const MIN_SPOT_LIFT_LEVELS: f64 = 3.0;

/// The wall's cells the room map draws, across and down.
const CELLS: (u32, u32) = (24, 16);
/// How wide the projector's picture is drawn in the room map.
const PICTURE_WIDTH: f32 = 2.2;

/// Detected relationship between two consecutive camera spots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpotChange {
    /// Camera stayed at the previous spot (`< 2 px` drift).
    SameSpot,
    /// Camera was slightly bumped (`2..12 px` shift).
    Bumped(f64),
    /// Camera moved to a genuinely new viewpoint (`>= 12 px` or low correlation).
    NewSpot(f64),
}

/// Pre-scan live spot check result: framing, blockers, daylight contrast, and measured Wi-Fi lag.
#[derive(Debug, Clone, PartialEq)]
pub struct FramingCheck {
    /// True when projector lift, framing, and obstacles are clear enough to scan.
    pub good_spot: bool,
    /// Measured top-quartile `(white - black)` brightness lift in 8-bit levels.
    pub lift_levels: f64,
    /// Measured per-spot camera pipeline lag in milliseconds (for scan stripe pacing).
    pub measured_lag_ms: u32,
    /// Plain-language warnings (daylight glare, cut-off edges, blockers).
    pub warnings: Vec<String>,
}

/// One captured walkaround camera position sharing projector pixel space.
#[derive(Debug, Clone)]
pub struct WalkaroundSpot {
    /// Unique spot identifier (`"spot-1"`, etc.).
    pub id: String,
    /// Human-readable label (`"Front, 35 degrees left"`, etc.).
    pub label: String,
    /// Nominal room azimuth in degrees relative to the projector axis (`-90..=+90`).
    pub azimuth_deg: f32,
    /// True when the user marked `"I watch from here"` on this spot.
    pub is_seat: bool,
    /// Measured camera lag at this spot in ms.
    pub lag_ms: u32,
    /// Measured `(white - black)` contrast lift in levels.
    pub lift_levels: f64,
    /// Decoded camera-to-projector correspondence map for this spot.
    pub corr: Correspondence,
    /// White reference photo from this spot.
    pub white: Gray,
    /// Black reference photo from this spot.
    pub black: Gray,
    /// Fraction of camera pixels with valid projector correspondences.
    pub coverage: f64,
}

/// Guidance telling the user where to carry the camera next.
#[derive(Debug, Clone, PartialEq)]
pub struct NextPoseSuggestion {
    /// Suggested azimuth angle in degrees (`-60..=+60`).
    pub azimuth_deg: f32,
    /// Plain walking directions (`"Walk about 2 big steps to your left, ..."`).
    pub label: String,
    /// Why this next pose reduces doubt / unseen surfaces.
    pub reason: String,
    /// Estimated fraction of projector space still seen by 0 or 1 views (`0..=1`).
    pub doubt_fraction: f64,
}

/// Multi-view surface corner fit fused across walkaround spots into projector coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct FusedFace {
    /// Surface / face id.
    pub id: String,
    /// Weighted average `[x, y]` projector corners (`[top-left, top-right, bottom-right, bottom-left]`).
    pub corners_proj: [[f64; 2]; 4],
    /// How many camera spots contributed valid samples to this face.
    pub views_used: usize,
    /// Largest pairwise corner disagreement in projector pixels across spots.
    pub max_disagreement_px: f64,
    /// True when views disagreed by more than `2.0` projector pixels.
    pub flagged_disagreement: bool,
}

/// State backing the live orbitable 3D walkaround room preview.
#[derive(Debug, Clone, PartialEq)]
pub struct Room3dPreview {
    /// Camera orbit azimuth in degrees.
    pub orbit_yaw_deg: f32,
    /// Camera orbit elevation pitch in degrees.
    pub orbit_pitch_deg: f32,
    /// Orbit zoom scale (`1.0` default).
    pub zoom: f32,
    /// Currently targeted seat spot id after clicking `"Fly to seat"`.
    pub active_seat: Option<String>,
    /// Reconstructed 3D points `[x, y, z]` with per-point view coverage count (`0..=3+`).
    pub points_3d: Vec<([f32; 3], u8)>,
    /// How far each of the wall's cells stands off it, as a share of the picture's width
    /// (see [`crate::stereo_pose::StereoRoom::relief`]). Empty while that is not known: the
    /// wall is drawn flat then.
    pub depth: Vec<f32>,
    /// Captured spot frustums `(label, [x, y, z], azimuth_deg, is_seat)`.
    pub frustums: Vec<(String, [f32; 3], f32, bool)>,
    /// Suggested next-spot ghost camera position `[x, y, z]`.
    pub ghost_next: Option<[f32; 3]>,
    /// Current turntable animation phase in degrees (`0..360`).
    pub turntable_angle_deg: f32,
}

impl Default for Room3dPreview {
    fn default() -> Self {
        Self {
            orbit_yaw_deg: 22.0,
            orbit_pitch_deg: 16.0,
            zoom: 1.0,
            active_seat: None,
            points_3d: Vec::new(),
            depth: Vec::new(),
            frustums: Vec::new(),
            ghost_next: Some([1.2, 0.2, 1.8]),
            turntable_angle_deg: 0.0,
        }
    }
}

impl Room3dPreview {
    /// Rebuilds the room map from `spots`: each spot where it stood, and the wall's cells in
    /// projector space, each counted by how many spots really saw it (a spot without a map of
    /// the wall adds none). The wall is drawn flat until [`Self::set_depth`] says how far its
    /// cells stand off it: one spot's map does not, and no depth is made up.
    pub fn rebuild_from_spots(&mut self, spots: &[WalkaroundSpot], next: &NextPoseSuggestion) {
        self.points_3d.clear();
        self.frustums.clear();
        for spot in spots {
            let rad = spot.azimuth_deg.to_radians();
            let dist = 2.0_f32;
            let pos = [rad.sin() * dist, 0.15, rad.cos() * dist];
            self.frustums
                .push((spot.label.clone(), pos, spot.azimuth_deg, spot.is_seat));
        }
        let (cols, rows) = CELLS;
        let mut cells: Vec<((u32, u32), u8)> = spot_views(spots, cols, rows).into_iter().collect();
        cells.sort_unstable();
        for ((gx, gy), views) in cells {
            let nx = (gx as f32 / (cols - 1) as f32 - 0.5) * PICTURE_WIDTH;
            let ny = (0.5 - gy as f32 / (rows - 1) as f32) * 1.4;
            let off = self.depth.get((gy * cols + gx) as usize);
            let nz = off.map_or(0.0, |d| d * PICTURE_WIDTH);
            self.points_3d.push(([nx, ny, nz], views));
        }
        let nrad = next.azimuth_deg.to_radians();
        self.ghost_next = Some([nrad.sin() * 2.1, 0.15, nrad.cos() * 2.1]);
    }

    /// Takes how far the room stands off the wall, on a grid `across` wide over the projector's
    /// picture (`None`: not known), for the next [`Self::rebuild_from_spots`]. True when that
    /// changes the picture.
    pub fn set_depth(&mut self, relief: Option<&[Option<f32>]>, across: usize) -> bool {
        let (cols, rows) = (CELLS.0 as usize, CELLS.1 as usize);
        let depth = match relief {
            Some(r) if across > 0 && r.len() >= across => {
                let down = r.len() / across;
                let cell = |gx: usize, gy: usize| {
                    let (x0, x1) = (gx * across / cols, (gx + 1) * across / cols);
                    let (y0, y1) = (gy * down / rows, (gy + 1) * down / rows);
                    let mut seen: Vec<f32> = (y0..y1.max(y0 + 1))
                        .flat_map(|y| (x0..x1.max(x0 + 1)).map(move |x| y * across + x))
                        .filter_map(|i| r.get(i).copied().flatten())
                        .collect();
                    seen.sort_by(f32::total_cmp);
                    seen.get(seen.len() / 2).copied().unwrap_or(0.0)
                };
                (0..rows)
                    .flat_map(|gy| (0..cols).map(move |gx| (gx, gy)))
                    .map(|(gx, gy)| cell(gx, gy))
                    .collect()
            }
            _ => Vec::new(),
        };
        let changed = depth != self.depth;
        self.depth = depth;
        changed
    }

    /// Rotates the orbit view from pointer drag deltas.
    pub fn orbit(&mut self, dyaw_deg: f32, dpitch_deg: f32) {
        self.orbit_yaw_deg = (self.orbit_yaw_deg + dyaw_deg).clamp(-175.0, 175.0);
        self.orbit_pitch_deg = (self.orbit_pitch_deg + dpitch_deg).clamp(-75.0, 75.0);
    }

    /// Zooms the 3D orbit view cleanly.
    pub fn zoom_by(&mut self, delta: f32) {
        self.zoom = (self.zoom + delta).clamp(0.45, 2.8);
    }

    /// Moves the 3D preview eye onto `spot_id` when it is present and marked as a seat.
    pub fn fly_to_seat(&mut self, spot_id: &str, spots: &[WalkaroundSpot]) -> bool {
        let Some(spot) = spots.iter().find(|s| s.id == spot_id && s.is_seat) else {
            return false;
        };
        self.orbit_yaw_deg = spot.azimuth_deg;
        self.orbit_pitch_deg = 8.0;
        self.zoom = 1.25;
        self.active_seat = Some(spot.id.clone());
        true
    }

    /// Advances the turntable clip rotation angle by `step_deg`.
    pub fn step_turntable(&mut self, step_deg: f32) {
        self.turntable_angle_deg = (self.turntable_angle_deg + step_deg).rem_euclid(360.0);
        self.orbit_yaw_deg = self.turntable_angle_deg - 180.0;
    }

    /// Projects a world `[x, y, z]` point into normalized `[0..1, 0..1]` preview coordinates.
    #[must_use]
    pub fn project_norm(&self, p: [f32; 3]) -> [f32; 2] {
        let yaw = self.orbit_yaw_deg.to_radians();
        let pitch = self.orbit_pitch_deg.to_radians();
        let x1 = p[0] * yaw.cos() - p[2] * yaw.sin();
        let z1 = p[0] * yaw.sin() + p[2] * yaw.cos();
        let y2 = p[1] * pitch.cos() - z1 * pitch.sin();
        let z2 = (p[1] * pitch.sin() + z1 * pitch.cos() + 4.2).max(0.8);
        let scale = 1.45 * self.zoom / z2;
        [(0.5 + x1 * scale), (0.5 - y2 * scale)]
    }
}

/// Interactive state for Walkaround Mode in Setup & Scan UI.
#[derive(Debug, Clone, Default)]
pub struct WalkaroundState {
    /// Whether guided 1-camera walkaround controls are expanded and active.
    pub enabled: bool,
    /// Captured spots in scan order.
    pub spots: Vec<WalkaroundSpot>,
    /// Most recent pre-scan check result.
    pub last_check: Option<FramingCheck>,
    /// Most recent suggested next pose.
    pub next_pose: Option<NextPoseSuggestion>,
    /// Interactive 3D room orbit preview state.
    pub preview: Room3dPreview,
    /// Short feedback line rendered below controls.
    pub status: String,
    /// What the spots' fused view says, in lines (empty until a spot has a map of the wall).
    pub fused: Vec<String>,
    /// The folder the spots were loaded from, once they were.
    pub loaded: Option<std::path::PathBuf>,
    /// A spot waiting for a scan from where it stands, and when (seconds since 1970) the scan
    /// was asked for: the first scan that lands after gives the spot its map.
    pub pending_scan: Option<(String, u64)>,
}

impl WalkaroundState {
    /// Checks a live candidate frame pair and updates `last_check`.
    pub fn check_spot(
        &mut self,
        white: &Gray,
        black: &Gray,
        lag_samples_ms: &[u32],
    ) -> FramingCheck {
        let check = check_spot_before_scan(white, black, lag_samples_ms);
        self.status = if check.good_spot {
            "Good spot - take the photo.".into()
        } else {
            check
                .warnings
                .first()
                .cloned()
                .unwrap_or_else(|| "Adjust camera spot before scanning.".into())
        };
        self.last_check = Some(check.clone());
        check
    }

    /// Records a newly scanned spot, refreshes next-pose suggestion and rebuilds the 3D preview.
    pub fn record_spot(&mut self, spot: WalkaroundSpot) -> NextPoseSuggestion {
        self.spots.push(spot);
        let suggestion = self.refresh();
        let mapped = self.spots.iter().filter(|s| s.coverage > 0.0).count();
        self.status = if mapped > 0 {
            format!(
                "{spots} scanned - next: {}",
                suggestion.label,
                spots = count(mapped, "spot")
            )
        } else {
            "Photo saved - scan from this spot to map it.".into()
        };
        suggestion
    }

    /// Rebuilds the next-spot suggestion, the room map and the fused view from the spots (after
    /// spots were loaded, or a spot got its map from a scan).
    pub fn refresh(&mut self) -> NextPoseSuggestion {
        let suggestion = suggest_next_pose(&self.spots);
        self.preview.rebuild_from_spots(&self.spots, &suggestion);
        self.next_pose = Some(suggestion.clone());
        self.fused = fuse_spots(&self.spots)
            .map(|m| m.summary_lines())
            .unwrap_or_default();
        suggestion
    }

    /// The two spots with a map of the wall that stand furthest apart: what depth is worked
    /// out from.
    #[must_use]
    pub fn widest_pair(&self) -> Option<(&WalkaroundSpot, &WalkaroundSpot)> {
        let mapped: Vec<&WalkaroundSpot> = self.spots.iter().filter(|s| s.coverage > 0.0).collect();
        let by_side =
            |a: &&&WalkaroundSpot, b: &&&WalkaroundSpot| a.azimuth_deg.total_cmp(&b.azimuth_deg);
        let (first, last) = (
            mapped.iter().min_by(by_side)?,
            mapped.iter().max_by(by_side)?,
        );
        (first.id != last.id).then_some((first, last))
    }

    /// Takes how far the room stands off the wall (see [`Room3dPreview::set_depth`]) and draws
    /// the room map again when that changed it.
    pub fn set_depth(&mut self, relief: Option<&[Option<f32>]>, across: usize) {
        if self.preview.set_depth(relief, across) {
            self.refresh();
        }
    }

    /// Gives spot `id` the map of the wall a scan from where it stands made.
    pub fn give_map(&mut self, id: &str, corr: Correspondence, white: Gray, black: Gray) -> bool {
        let Some(spot) = self.spots.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        let read = corr.proj.iter().filter(|p| p[0].is_finite()).count();
        spot.coverage = read as f64 / corr.proj.len().max(1) as f64;
        spot.corr = corr;
        spot.white = white;
        spot.black = black;
        self.refresh();
        true
    }

    /// Toggles `"I watch from here"` on `spot_id` and updates the 3D room preview.
    pub fn toggle_seat(&mut self, spot_id: &str, is_seat: bool) {
        if let Some(spot) = self.spots.iter_mut().find(|s| s.id == spot_id) {
            spot.is_seat = is_seat;
        }
        let next = suggest_next_pose(&self.spots);
        self.preview.rebuild_from_spots(&self.spots, &next);
        self.next_pose = Some(next);
    }
}

/// The wall cut into a `cols` by `rows` grid of projector space: for every cell some spot saw,
/// how many different spots saw it (at most 255).
#[must_use]
pub fn spot_views(spots: &[WalkaroundSpot], cols: u32, rows: u32) -> HashMap<(u32, u32), u8> {
    let mut counts: HashMap<(u32, u32), u8> = HashMap::new();
    for spot in spots {
        let mut seen: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
        let pw = f64::from(spot.corr.proj_w.max(1));
        let ph = f64::from(spot.corr.proj_h.max(1));
        let step_x = (spot.corr.cam_w / (cols * 2)).max(1) as usize;
        let step_y = (spot.corr.cam_h / (rows * 2)).max(1) as usize;
        for cy in (0..spot.corr.cam_h).step_by(step_y) {
            for cx in (0..spot.corr.cam_w).step_by(step_x) {
                if let Some(p) = spot.corr.get(cx, cy) {
                    let gx = (p.x / pw * f64::from(cols)).floor();
                    let gy = (p.y / ph * f64::from(rows)).floor();
                    let gx = gx.clamp(0.0, f64::from(cols - 1)) as u32;
                    let gy = gy.clamp(0.0, f64::from(rows - 1)) as u32;
                    seen.insert((gx, gy));
                }
            }
        }
        for cell in seen {
            let c = counts.entry(cell).or_insert(0);
            *c = c.saturating_add(1);
        }
    }
    counts
}

/// Fuses every spot that has a map of the wall into one view of projector space: which spot
/// reads each projector pixel best, where only one spot reached and where none did (see
/// [`crate::merge::merge_projector_views`]). `None` when no spot has a map.
#[must_use]
pub fn fuse_spots(spots: &[WalkaroundSpot]) -> Option<crate::merge::MergedProjectorMap> {
    let views: Vec<crate::merge::CameraViewInput<'_>> = spots
        .iter()
        .filter(|s| {
            s.coverage > 0.0
                && s.corr.cam_w > 0
                && s.corr.proj_w > 0
                && (s.white.width, s.white.height) == (s.corr.cam_w, s.corr.cam_h)
        })
        .map(|s| crate::merge::CameraViewInput {
            camera_id: s.id.as_str(),
            corr: &s.corr,
            white: &s.white,
            black: &s.black,
            unread: None,
        })
        .collect();
    (!views.is_empty()).then(|| crate::merge::merge_projector_views(&views))
}

/// Detects whether the camera stayed still, was bumped, or moved to a new walkaround spot.
#[must_use]
pub fn detect_spot_change(prev: &Gray, now: &Gray) -> SpotChange {
    if prev.width != now.width || prev.height != now.height {
        return SpotChange::NewSpot(0.0);
    }
    let Some(s) = shift::estimate(prev, now, 40) else {
        return SpotChange::NewSpot(0.0);
    };
    let dist = s.distance();
    if !s.sure() || dist >= 12.0 {
        SpotChange::NewSpot(dist)
    } else if dist >= 2.0 {
        SpotChange::Bumped(dist)
    } else {
        SpotChange::SameSpot
    }
}

/// Evaluates daylight contrast (`white - black` lift), edge cut-offs, blockers, and camera lag.
#[must_use]
pub fn check_spot_before_scan(white: &Gray, black: &Gray, lag_samples_ms: &[u32]) -> FramingCheck {
    let n = (white.width * white.height) as usize;
    let mut lifts = Vec::with_capacity(n.max(1));
    let mut lit_positions = Vec::new();
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (white.width, white.height, 0u32, 0u32);

    for y in 0..white.height {
        for x in 0..white.width {
            let diff = white
                .get(x, y)
                .saturating_sub(black.at(i64::from(x), i64::from(y)));
            lifts.push(f64::from(diff));
            if diff >= 3 {
                lit_positions.push((x, y));
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }

    lifts.sort_by(f64::total_cmp);
    // Average top 25% brightest projector lift pixels so narrow framing isn't washed out by dark border.
    let q_start = (lifts.len() * 3) / 4;
    let top_slice = &lifts[q_start.min(lifts.len().saturating_sub(1))..];
    let lift_levels = if top_slice.is_empty() {
        0.0
    } else {
        top_slice.iter().sum::<f64>() / top_slice.len() as f64
    };

    let mut warnings = Vec::new();
    if lift_levels < MIN_SPOT_LIFT_LEVELS {
        warnings.push(format!(
            "Too bright from here ({lift_levels:.1} levels lift): scan this spot after dark."
        ));
    }

    if !lit_positions.is_empty() && white.width >= 4 && white.height >= 4 {
        let touches_border =
            min_x == 0 || min_y == 0 || max_x + 1 == white.width || max_y + 1 == white.height;
        if touches_border {
            warnings.push(
                "Projected picture is cut off at the frame edge: step back or aim wider.".into(),
            );
        }
        // Check center of lit bbox for an unlit foreground blocker (knee/laptop/chair).
        let span_x = (max_x - min_x + 1) as usize;
        let span_y = (max_y - min_y + 1) as usize;
        if span_x >= 6 && span_y >= 6 {
            let hole = (min_y + 2..=max_y - 2)
                .flat_map(|y| (min_x + 2..=max_x - 2).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    white
                        .get(x, y)
                        .saturating_sub(black.at(i64::from(x), i64::from(y)))
                        < 2
                })
                .count();
            if hole * 3 > span_x * span_y {
                warnings.push(
                    "Something dark blocks the middle of the projection (blocker in view).".into(),
                );
            }
        }
    }

    let measured_lag_ms = if lag_samples_ms.is_empty() {
        0
    } else {
        let mut sorted = lag_samples_ms.to_vec();
        sorted.sort_unstable();
        sorted[sorted.len() / 2].max(50)
    };

    FramingCheck {
        good_spot: warnings.is_empty(),
        lift_levels,
        measured_lag_ms,
        warnings,
    }
}

/// One big walking step, in degrees around the wall, for a camera about 2 m from it.
const STEP_DEG: f32 = 21.5;

/// Plain walking directions from the last photo spot (`from` degrees) to the next (`to`).
fn walk_instruction(from: f32, to: f32) -> String {
    let turn = to - from;
    if to.abs() <= 5.0 {
        return "Go back to the middle, in front of the wall, aim the camera at it, then take \
                the next photo"
            .into();
    }
    let steps = (turn.abs() / STEP_DEG).round().max(1.0);
    let side = if turn < 0.0 { "left" } else { "right" };
    let plural = if steps > 1.0 { "s" } else { "" };
    format!(
        "Walk about {steps:.0} big step{plural} to your {side}, aim the camera at the wall, then \
         take the next photo"
    )
}

/// Suggests where to place the single camera next based on covered projector angles and doubt.
#[must_use]
pub fn suggest_next_pose(spots: &[WalkaroundSpot]) -> NextPoseSuggestion {
    if spots.is_empty() {
        return NextPoseSuggestion {
            azimuth_deg: 0.0,
            label: "Stand in front of the wall, facing it".into(),
            reason: "Scan straight-on first so every surface has a crisp baseline.".into(),
            doubt_fraction: 1.0,
        };
    }

    let mut cell_hits: HashMap<(u32, u32), usize> = HashMap::new();
    for s in spots {
        let sx = (s.corr.cam_w / 16).max(1);
        let sy = (s.corr.cam_h / 12).max(1);
        let pw = f64::from(s.corr.proj_w.max(1));
        let ph = f64::from(s.corr.proj_h.max(1));
        for cy in (0..s.corr.cam_h).step_by(sy as usize) {
            for cx in (0..s.corr.cam_w).step_by(sx as usize) {
                if let Some(p) = s.corr.get(cx, cy) {
                    let gx = (p.x / pw * 16.0).floor().clamp(0.0, 15.0) as u32;
                    let gy = (p.y / ph * 12.0).floor().clamp(0.0, 11.0) as u32;
                    *cell_hits.entry((gx, gy)).or_insert(0) += 1;
                }
            }
        }
    }
    let total_cells = 16.0 * 12.0;
    let multi_view = cell_hits.values().filter(|&&c| c >= 2).count() as f64;
    let doubt_fraction = (1.0 - multi_view / total_cells).clamp(0.0, 1.0);

    // Choose the unvisited azimuth among [-35, +35, -55, +55, 0].
    let candidates = [-35.0_f32, 35.0, -55.0, 55.0, 0.0];
    let best_az = candidates
        .into_iter()
        .max_by(|a, b| {
            let min_dist = |ang: f32| {
                spots
                    .iter()
                    .map(|s| (s.azimuth_deg - ang).abs())
                    .fold(f32::MAX, f32::min)
            };
            min_dist(*a).total_cmp(&min_dist(*b))
        })
        .unwrap_or(35.0);

    let from = spots.last().map_or(0.0, |s| s.azimuth_deg);
    NextPoseSuggestion {
        azimuth_deg: best_az,
        label: walk_instruction(from, best_az),
        reason: format!(
            "{:.0}% of the wall has only been seen from one place. One more photo from {} lets lumap see around objects and judge depth.",
            doubt_fraction * 100.0,
            if best_az < -5.0 {
                "the left"
            } else if best_az > 5.0 {
                "the right"
            } else {
                "the middle"
            }
        ),
        doubt_fraction,
    }
}

/// Fuses per-spot camera-space corner observations `[(face_id, spot_id, corners_cam)]` into
/// quality-weighted projector coordinates, flagging disagreements `> 2.0` projector px.
#[must_use]
pub fn fuse_walkaround_faces(
    spots: &[WalkaroundSpot],
    face_obs: &[(&str, &str, [[f64; 2]; 4])],
) -> Vec<FusedFace> {
    let mut by_face: Vec<String> = Vec::new();
    for (fid, _, _) in face_obs {
        let s = (*fid).to_string();
        if !by_face.contains(&s) {
            by_face.push(s);
        }
    }

    let mut out = Vec::with_capacity(by_face.len());
    for fid in by_face {
        let mut per_view_corners: Vec<(f64, [[f64; 2]; 4])> = Vec::new();
        for &(obs_fid, spot_id, cam_corners) in face_obs {
            if obs_fid != fid {
                continue;
            }
            let Some(spot) = spots.iter().find(|s| s.id == spot_id) else {
                continue;
            };
            let mut proj_corners = [[0.0; 2]; 4];
            let mut ok = true;
            for (idx, &[cx, cy]) in cam_corners.iter().enumerate() {
                if let Some(p) = spot.corr.sample(Vec2::new(cx, cy)) {
                    proj_corners[idx] = [p.x, p.y];
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                let weight = spot.lift_levels.max(1.0) * spot.coverage.max(0.1);
                per_view_corners.push((weight, proj_corners));
            }
        }
        if per_view_corners.is_empty() {
            continue;
        }
        let w_sum: f64 = per_view_corners.iter().map(|(w, _)| *w).sum();
        let mut fused = [[0.0; 2]; 4];
        for ci in 0..4 {
            for (w, cs) in &per_view_corners {
                fused[ci][0] += cs[ci][0] * (*w / w_sum);
                fused[ci][1] += cs[ci][1] * (*w / w_sum);
            }
        }
        let mut max_disagreement = 0.0_f64;
        for i in 0..per_view_corners.len() {
            for j in i + 1..per_view_corners.len() {
                for ci in 0..4 {
                    let dx = per_view_corners[i].1[ci][0] - per_view_corners[j].1[ci][0];
                    let dy = per_view_corners[i].1[ci][1] - per_view_corners[j].1[ci][1];
                    max_disagreement = max_disagreement.max(dx.hypot(dy));
                }
            }
        }
        out.push(FusedFace {
            id: fid,
            corners_proj: fused,
            views_used: per_view_corners.len(),
            max_disagreement_px: max_disagreement,
            flagged_disagreement: max_disagreement > 2.0,
        });
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::graycode::{DecodeSettings, Decoder, GrayCode};
    use crate::Gray;

    fn render_shifted_pose(
        code: &GrayCode,
        cw: u32,
        ch: u32,
        map_fn: impl Fn(u32, u32) -> (f64, f64),
    ) -> Correspondence {
        let (pw, ph) = code.size();
        let frames: Vec<Gray> = code
            .frames()
            .iter()
            .map(|p| {
                let pf = code.render(p);
                Gray::from_fn(cw, ch, |cx, cy| {
                    let (px, py) = map_fn(cx, cy);
                    let ix = px.round().clamp(0.0, f64::from(pw - 1)) as u32;
                    let iy = py.round().clamp(0.0, f64::from(ph - 1)) as u32;
                    pf.get(ix, iy)
                })
            })
            .collect();
        let mut dec = Decoder::new(code, cw, ch);
        for (i, frame) in frames.iter().enumerate() {
            dec.add(i, frame);
        }
        dec.finish(&DecodeSettings::default()).correspondence
    }

    #[test]
    fn daylight_low_lift_is_refused_and_spot_lag_is_measured() {
        // Late-afternoon daylight on the bed: only ~0.7-1.0 levels lift -> must be refused.
        let black = Gray::from_fn(40, 30, |_, _| 190);
        let daylight_white = Gray::from_fn(40, 30, |x, y| {
            if (8..32).contains(&x) && (6..24).contains(&y) && (x + y) % 2 == 0 {
                191
            } else {
                190
            }
        });
        let slow_lag_check = check_spot_before_scan(&daylight_white, &black, &[2950, 3000, 3100]);
        assert!(!slow_lag_check.good_spot);
        assert!(slow_lag_check.lift_levels < MIN_SPOT_LIFT_LEVELS);
        assert_eq!(slow_lag_check.measured_lag_ms, 3000);
        assert!(
            slow_lag_check
                .warnings
                .iter()
                .any(|w| w.contains("after dark")),
            "expected after-dark refusal: {:?}",
            slow_lag_check.warnings
        );

        // Close clean spot (~40 levels lift, well inside frame borders): accepted cleanly.
        let night_white = Gray::from_fn(40, 30, |x, y| {
            if (6..34).contains(&x) && (5..25).contains(&y) {
                230
            } else {
                20
            }
        });
        let night_black = Gray::from_fn(40, 30, |_, _| 20);
        let good = check_spot_before_scan(&night_white, &night_black, &[980, 1000, 1020]);
        assert!(good.good_spot, "warnings: {:?}", good.warnings);
        assert_eq!(good.measured_lag_ms, 1000);
    }

    #[test]
    fn the_room_map_stands_off_the_wall_by_the_depth_it_is_given() {
        let mut p = Room3dPreview::default();
        // The right half stands off by a tenth of the picture's width.
        let relief: Vec<Option<f32>> = (0..160 * 90)
            .map(|i| (i % 7 != 0).then_some(if i % 160 < 80 { 0.0 } else { 0.1 }))
            .collect();
        assert!(p.set_depth(Some(&relief), 160));
        assert!(!p.set_depth(Some(&relief), 160), "the same again");
        assert_eq!(p.depth.len(), 24 * 16);
        assert_eq!((p.depth[0], p.depth[23]), (0.0, 0.1));
        let spot = WalkaroundSpot {
            id: "spot-1".into(),
            label: "spot-1".into(),
            azimuth_deg: -30.0,
            is_seat: false,
            lag_ms: 0,
            lift_levels: 40.0,
            corr: Correspondence {
                cam_w: 48,
                cam_h: 32,
                proj_w: 48,
                proj_h: 32,
                proj: (0..32u32)
                    .flat_map(|y| (0..48u32).map(move |x| [x as f32, y as f32]))
                    .collect(),
                confidence: vec![200; 48 * 32],
                band: Vec::new(),
            },
            white: Gray::from_fn(48, 32, |_, _| 220),
            black: Gray::from_fn(48, 32, |_, _| 20),
            coverage: 0.9,
        };
        let mut wk = WalkaroundState {
            preview: p,
            ..WalkaroundState::default()
        };
        wk.record_spot(spot.clone());
        assert!(wk.widest_pair().is_none(), "one spot is no pair");
        let depths: Vec<f32> = wk.preview.points_3d.iter().map(|(p, _)| p[2]).collect();
        assert!(depths.contains(&0.0));
        assert!(depths.iter().any(|z| (z - 0.22).abs() < 1e-6));
        for (id, azimuth_deg, coverage) in [
            ("spot-2", 10.0, 0.9),
            ("spot-3", 40.0, 0.9),
            ("spot-4", 80.0, 0.0),
        ] {
            wk.record_spot(WalkaroundSpot {
                id: id.into(),
                azimuth_deg,
                coverage,
                ..spot.clone()
            });
        }
        let (a, b) = wk.widest_pair().unwrap();
        assert_eq!((a.id.as_str(), b.id.as_str()), ("spot-1", "spot-3"));
        wk.set_depth(None, 0);
        assert!(wk.preview.points_3d.iter().all(|(p, _)| p[2] == 0.0));
    }

    #[test]
    fn the_room_map_counts_spots_not_samples_and_makes_no_depth_up() {
        let code = GrayCode::new(32, 32);
        let c1 = render_shifted_pose(&code, 32, 32, |x, y| (f64::from(x), f64::from(y)));
        let spot = |id: &str, corr: Correspondence, coverage: f64| WalkaroundSpot {
            id: id.into(),
            label: id.into(),
            azimuth_deg: 0.0,
            is_seat: false,
            lag_ms: 300,
            lift_levels: 40.0,
            corr,
            white: Gray::from_fn(32, 32, |_, _| 220),
            black: Gray::from_fn(32, 32, |_, _| 20),
            coverage,
        };
        let one = vec![spot("spot-1", c1.clone(), 0.9)];
        // Many samples of one spot in a cell still make one view.
        assert!(spot_views(&one, 24, 16).values().all(|&v| v == 1));
        let two = vec![spot("spot-1", c1.clone(), 0.9), spot("spot-2", c1, 0.9)];
        let counts = spot_views(&two, 24, 16);
        assert!(!counts.is_empty() && counts.values().all(|&v| v == 2));
        let mut state = WalkaroundState::default();
        for s in two.clone() {
            state.record_spot(s);
        }
        assert!(!state.preview.points_3d.is_empty());
        assert!(state
            .preview
            .points_3d
            .iter()
            .all(|(p, v)| p[2] == 0.0 && *v == 2));
        // Fusing: both spots take part; a spot with no map of the wall adds nothing.
        let merged = fuse_spots(&two).unwrap();
        assert_eq!(merged.camera_ids, vec!["spot-1", "spot-2"]);
        let blind = spot(
            "spot-3",
            Correspondence {
                cam_w: 32,
                cam_h: 32,
                proj_w: 32,
                proj_h: 32,
                proj: vec![[f32::NAN, f32::NAN]; 32 * 32],
                confidence: vec![0; 32 * 32],
                band: Vec::new(),
            },
            0.0,
        );
        assert!(fuse_spots(std::slice::from_ref(&blind)).is_none());
        assert!(spot_views(&[blind], 24, 16).is_empty());
    }

    #[test]
    fn next_spot_is_given_as_walking_directions() {
        // From the middle to 35 degrees right is about 1.2 m: two big steps.
        let right = walk_instruction(0.0, 35.0);
        assert!(
            right.starts_with("Walk about 2 big steps to your right"),
            "{right}"
        );
        // From 35 degrees left across to 35 degrees right is further: three steps.
        let across = walk_instruction(-35.0, 35.0);
        assert!(
            across.starts_with("Walk about 3 big steps to your right"),
            "{across}"
        );
        let left = walk_instruction(0.0, -55.0);
        assert!(
            left.starts_with("Walk about 3 big steps to your left"),
            "{left}"
        );
        // A short hop is one step, with no plural.
        let hop = walk_instruction(35.0, 55.0);
        assert!(
            hop.starts_with("Walk about 1 big step to your right"),
            "{hop}"
        );
        assert!(walk_instruction(35.0, 0.0).starts_with("Go back to the middle"));
        for text in [right, across, left, hop] {
            assert!(text.is_ascii() && text.ends_with("take the next photo"));
        }
    }

    #[test]
    fn fake_rig_three_pose_walkaround_suggests_scans_and_fuses_within_one_pixel() {
        let code = GrayCode::new(32, 32);
        // Pose 1 (0°): camera (x, y) -> projector (x, y).
        let c1 = render_shifted_pose(&code, 32, 32, |x, y| (f64::from(x), f64::from(y)));
        // Pose 2 (-35°): shifted +2 px in x, +1 px in y.
        let c2 = render_shifted_pose(&code, 32, 32, |x, y| {
            (f64::from(x) + 2.0, f64::from(y) + 1.0)
        });
        // Pose 3 (+35°): shifted -2 px in x, +2 px in y (seat view).
        let c3 = render_shifted_pose(&code, 32, 32, |x, y| {
            (f64::from(x) - 2.0, f64::from(y) + 2.0)
        });

        let white = Gray::from_fn(32, 32, |_, _| 220);
        let black = Gray::from_fn(32, 32, |_, _| 20);

        let mut state = WalkaroundState::default();
        let s1 = state.record_spot(WalkaroundSpot {
            id: "spot-1".into(),
            label: "Front 0°".into(),
            azimuth_deg: 0.0,
            is_seat: false,
            lag_ms: 950,
            lift_levels: 40.0,
            corr: c1,
            white: white.clone(),
            black: black.clone(),
            coverage: 0.92,
        });
        assert!(s1.azimuth_deg.abs() >= 30.0);

        let s2 = state.record_spot(WalkaroundSpot {
            id: "spot-2".into(),
            label: "Left -35°".into(),
            azimuth_deg: -35.0,
            is_seat: false,
            lag_ms: 1400,
            lift_levels: 35.0,
            corr: c2,
            white: white.clone(),
            black: black.clone(),
            coverage: 0.88,
        });
        assert!(
            s2.azimuth_deg > 0.0,
            "expected right-side suggestion next: {s2:?}"
        );

        let _ = state.record_spot(WalkaroundSpot {
            id: "spot-3".into(),
            label: "Right seat +35°".into(),
            azimuth_deg: 35.0,
            is_seat: true,
            lag_ms: 2100,
            lift_levels: 32.0,
            corr: c3,
            white,
            black,
            coverage: 0.85,
        });

        // True object face in projector space: [10..20, 8..18].
        let truth = [[10.0, 8.0], [20.0, 8.0], [20.0, 18.0], [10.0, 18.0]];
        let fused = fuse_walkaround_faces(
            &state.spots,
            &[
                ("door", "spot-1", truth),
                (
                    "door",
                    "spot-2",
                    [[8.0, 7.0], [18.0, 7.0], [18.0, 17.0], [8.0, 17.0]],
                ),
                (
                    "door",
                    "spot-3",
                    [[12.0, 6.0], [22.0, 6.0], [22.0, 16.0], [12.0, 16.0]],
                ),
            ],
        );
        assert_eq!(fused.len(), 1);
        assert_eq!(fused[0].views_used, 3);
        assert!(!fused[0].flagged_disagreement);
        for (got, exp) in fused[0].corners_proj.iter().zip(truth.iter()) {
            let err = (got[0] - exp[0]).hypot(got[1] - exp[1]);
            assert!(err <= 1.0, "expected <= 1 px fit error, got {err:.2}");
        }

        assert!(state.preview.fly_to_seat("spot-3", &state.spots));
        assert_eq!(state.preview.active_seat.as_deref(), Some("spot-3"));
        assert_eq!(state.preview.orbit_yaw_deg, 35.0);
    }
}
