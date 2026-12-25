//! Guided single-camera walkaround mode (`one-camera-walkaround`):
//!
//! Guides the user from spot to spot with one camera (e.g. a phone moved around the room),
//! judges a spot by what the projector's light looks like from it ([`check_spot`]), says where
//! to stand next from what the spots so far lack ([`crate::next_place`]), detects bumped vs new
//! spots, fuses multi-view surface fits, supports `"I watch from here"` seat markers, and
//! maintains an interactive 3D room preview.

mod check;

pub use check::{check_spot, Earlier, SpotCheck, SpotPhotos, Verdict};

use crate::correspondence::Correspondence;
use crate::next_place::{self, Next, Stand};
use crate::{shift, Gray};
use lumap_core::geom::Vec2;
use lumap_core::words::count;
use std::collections::HashMap;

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

/// One captured walkaround camera position sharing projector pixel space.
#[derive(Debug, Clone)]
pub struct WalkaroundSpot {
    /// Unique spot identifier (`"spot-1"`, etc.).
    pub id: String,
    /// Human-readable label (`"Front, 35 degrees left"`, etc.).
    pub label: String,
    /// Where the camera stood, in degrees round the middle of the lit picture (left of it below
    /// zero), as measured from its map of the wall ([`next_place::stood_at`]). `None`: not known.
    pub azimuth_deg: Option<f32>,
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
    /// The angle to stand at in degrees (`-60..=+60`), when it is known where the last photo was
    /// taken from.
    pub azimuth_deg: Option<f32>,
    /// Where to stand (`"Stand about two big steps to the left ..."`), or that no more photos
    /// are needed.
    pub label: String,
    /// What a photo from there brings.
    pub reason: String,
    /// False when the spots so far are enough.
    pub needed: bool,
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
            ghost_next: None,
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
            // A spot nobody measured is not drawn at a place it may not have been.
            let Some(angle) = spot.azimuth_deg else {
                continue;
            };
            let rad = angle.to_radians();
            let dist = 2.0_f32;
            let pos = [rad.sin() * dist, 0.15, rad.cos() * dist];
            self.frustums
                .push((spot.label.clone(), pos, angle, spot.is_seat));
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
        self.ghost_next = next.azimuth_deg.filter(|_| next.needed).map(|angle| {
            let rad = angle.to_radians();
            [rad.sin() * 2.1, 0.15, rad.cos() * 2.1]
        });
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

    /// Moves the 3D preview eye onto `spot_id` when it is present, marked as a seat and known to
    /// stand somewhere.
    pub fn fly_to_seat(&mut self, spot_id: &str, spots: &[WalkaroundSpot]) -> bool {
        let Some(spot) = spots.iter().find(|s| s.id == spot_id && s.is_seat) else {
            return false;
        };
        let Some(angle) = spot.azimuth_deg else {
            return false;
        };
        self.orbit_yaw_deg = angle;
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
    /// What the last test of the place the camera stands in found.
    pub last_check: Option<SpotCheck>,
    /// How far a test of this place has got, in words, while one runs.
    pub testing: Option<String>,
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
    /// Records a newly scanned spot, refreshes next-pose suggestion and rebuilds the 3D preview.
    pub fn record_spot(&mut self, spot: WalkaroundSpot) -> NextPoseSuggestion {
        self.spots.push(spot);
        let suggestion = self.refresh();
        let mapped = self.spots.iter().filter(|s| s.coverage > 0.0).count();
        self.status = if mapped > 0 {
            format!("{} scanned.", count(mapped, "spot"))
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
    /// out from. While it is not known where they stand, the first and the last.
    #[must_use]
    pub fn widest_pair(&self) -> Option<(&WalkaroundSpot, &WalkaroundSpot)> {
        let mapped: Vec<&WalkaroundSpot> = self.spots.iter().filter(|s| s.coverage > 0.0).collect();
        let mut known: Vec<(f32, &WalkaroundSpot)> = mapped
            .iter()
            .filter_map(|s| Some((s.azimuth_deg?, *s)))
            .collect();
        known.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (first, last) = if let [(_, first), .., (_, last)] = known.as_slice() {
            (*first, *last)
        } else {
            (*mapped.first()?, *mapped.last()?)
        };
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
        spot.azimuth_deg = next_place::stood_at(&corr);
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

/// Where to stand for the next photo, from what the photos so far lack.
#[must_use]
pub fn suggest_next_pose(spots: &[WalkaroundSpot]) -> NextPoseSuggestion {
    let mapped: Vec<&WalkaroundSpot> = spots.iter().filter(|s| s.coverage > 0.0).collect();
    let Some(last) = mapped.last() else {
        return NextPoseSuggestion {
            azimuth_deg: Some(0.0),
            label: "Stand in front of the wall, facing it".into(),
            reason: "The first look reads most from straight in front.".into(),
            needed: true,
        };
    };
    let looks: Vec<&Correspondence> = mapped.iter().map(|s| &s.corr).collect();
    match next_place::next_place(&looks, last.azimuth_deg, &[], &[]) {
        Next::Go(place) => NextPoseSuggestion {
            azimuth_deg: place.angle,
            label: place.go(),
            reason: format!("That brings {} into view.", place.brings),
            needed: true,
        },
        Next::ByHand(why) => NextPoseSuggestion {
            azimuth_deg: None,
            label: "No more photos needed".into(),
            reason: why,
            needed: false,
        },
        Next::Enough if mapped.len() > 1 => NextPoseSuggestion {
            azimuth_deg: None,
            label: "No more photos needed".into(),
            reason: "The photos so far read every part of the picture.".into(),
            needed: false,
        },
        Next::Enough => {
            // From the other side of the middle, where it is known which side that is.
            let stand = if last.azimuth_deg.is_some_and(|a| a > 0.0) {
                Stand::Left
            } else {
                Stand::Right
            };
            let place = next_place::aside(stand, last.azimuth_deg);
            NextPoseSuggestion {
                azimuth_deg: place.angle,
                label: place.go(),
                reason: "One photo read every part of the picture. A second one from the side \
                         shows how far things stand off the wall."
                    .into(),
                needed: true,
            }
        }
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
            azimuth_deg: Some(-30.0),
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
            ("spot-2", Some(10.0), 0.9),
            ("spot-3", Some(40.0), 0.9),
            ("spot-4", Some(80.0), 0.0),
            ("spot-5", None, 0.9),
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
            azimuth_deg: None,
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

    /// A 320 by 180 camera's map of a flat wall, without the columns `lost` of a projector's
    /// 1920 by 1080 picture.
    fn flat(lost: std::ops::Range<f32>) -> Correspondence {
        let proj: Vec<[f32; 2]> = (0..320 * 180)
            .map(|i| {
                let (x, y) = ((i % 320) as f32 * 6.0 + 3.0, (i / 320) as f32 * 6.0 + 3.0);
                if lost.contains(&x) {
                    [f32::NAN, f32::NAN]
                } else {
                    [x, y]
                }
            })
            .collect();
        Correspondence {
            cam_w: 320,
            cam_h: 180,
            proj_w: 1920,
            proj_h: 1080,
            confidence: vec![200; proj.len()],
            band: Vec::new(),
            proj,
        }
    }

    fn mapped(id: &str, azimuth_deg: Option<f32>, corr: Correspondence) -> WalkaroundSpot {
        WalkaroundSpot {
            id: id.into(),
            label: id.into(),
            azimuth_deg,
            is_seat: false,
            lag_ms: 0,
            lift_levels: 40.0,
            corr,
            white: Gray::new(320, 180),
            black: Gray::new(320, 180),
            coverage: 0.9,
        }
    }

    #[test]
    fn the_next_spot_comes_from_what_the_spots_lack() {
        // Nothing yet, or only a photo without a map: in front.
        let first = suggest_next_pose(&[]);
        assert!(first.needed && first.label.starts_with("Stand in front"));
        // One spot that read it all: the other side, for depth. Two: enough.
        let one = [mapped("spot-1", Some(20.0), flat(0.0..0.0))];
        let next = suggest_next_pose(&one);
        assert_eq!(next.azimuth_deg, Some(-35.0));
        assert_eq!(
            next.label,
            "Stand about three big steps to the left of where the camera stood, facing the wall"
        );
        let two = [one[0].clone(), mapped("spot-2", None, flat(0.0..0.0))];
        let next = suggest_next_pose(&two);
        assert!(!next.needed);
        assert_eq!(next.label, "No more photos needed");
        // A dark strip on a flat wall reads from nowhere: no walking for it.
        let dark = [mapped("spot-1", Some(0.0), flat(1200.0..1500.0))];
        let next = suggest_next_pose(&dark);
        assert!(!next.needed && next.azimuth_deg.is_none());
        assert!(next.reason.contains("another photo would not read it"));
    }

    #[test]
    fn where_a_spot_stood_is_measured_from_its_scan_or_not_known() {
        let mut wk = WalkaroundState::default();
        let mut photo = mapped("spot-1", None, flat(0.0..0.0));
        photo.coverage = 0.0;
        wk.record_spot(photo);
        assert!(
            wk.preview.frustums.is_empty(),
            "not drawn at a made-up place"
        );
        assert!(!wk.preview.fly_to_seat("spot-1", &wk.spots));
        // Its scan saw the wall square on.
        assert!(wk.give_map(
            "spot-1",
            flat(0.0..0.0),
            Gray::new(320, 180),
            Gray::new(320, 180)
        ));
        let angle = wk.spots[0].azimuth_deg.unwrap();
        assert!(angle.abs() < 1.0, "{angle}");
        assert_eq!(wk.preview.frustums.len(), 1);
    }

    #[test]
    fn fake_rig_three_pose_walkaround_scans_and_fuses_within_one_pixel() {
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
        state.record_spot(WalkaroundSpot {
            id: "spot-1".into(),
            label: "Front 0°".into(),
            azimuth_deg: Some(0.0),
            is_seat: false,
            lag_ms: 950,
            lift_levels: 40.0,
            corr: c1,
            white: white.clone(),
            black: black.clone(),
            coverage: 0.92,
        });

        state.record_spot(WalkaroundSpot {
            id: "spot-2".into(),
            label: "Left -35°".into(),
            azimuth_deg: Some(-35.0),
            is_seat: false,
            lag_ms: 1400,
            lift_levels: 35.0,
            corr: c2,
            white: white.clone(),
            black: black.clone(),
            coverage: 0.88,
        });

        state.record_spot(WalkaroundSpot {
            id: "spot-3".into(),
            label: "Right seat +35°".into(),
            azimuth_deg: Some(35.0),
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
