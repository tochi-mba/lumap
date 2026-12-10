//! Non-blocking optical beacon scanner: turns the controller's lightbar off then full white
//! to locate its exact position in the webcam, scanned projector, surface, and Stage Kit.

use super::ScanData;
use crate::editor::camera::CameraHub;
use crate::editor::Editor;
use lumap_core::game::{stage_point_for_output, ControllerLocation, RumblePulse};
use lumap_core::geom::Vec2;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;
use lumap_sources::Frame;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::spots::{locate_beacon, BeaconHit};
use lumap_vision::Rgba;
use std::time::{Duration, Instant};

const DARK_SETTLE: Duration = Duration::from_millis(320);
const LIT_SETTLE: Duration = Duration::from_millis(380);
const TIMEOUT: Duration = Duration::from_secs(5);
/// Maximum distance (camera pixels) from a calibrated projector pixel to count as inside its beam.
pub const IN_BEAM_MAX_DIST_PX: f64 = 24.0;

/// UI-friendly snapshot of a running or failed controller beacon localisation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeaconView {
    /// Beacon scan in progress (step caption).
    Running(&'static str),
    /// Beacon scan ended with an explanation.
    Failed(String),
}

/// Frame-stepped state machine driving the DS4 lightbar dark -> white to locate it on camera.
#[derive(Debug)]
pub enum BeaconScan {
    /// Holding the controller LED off (`[0, 0, 0]`) to capture a clean baseline photo.
    DarkWait {
        /// When the dark settle began.
        started: Instant,
        /// Last camera frame counter seen before entering this phase.
        seen_at_start: Option<u64>,
    },
    /// Holding the controller LED bright white (`[255, 255, 255]`) to diff against baseline.
    LitWait {
        /// When white light turned on.
        started: Instant,
        /// Baseline camera frame captured with the LED off.
        dark: Rgba,
        /// Camera frame counter when lit phase started.
        dark_seen: u64,
    },
    /// Beacon succeeded.
    Done,
    /// Beacon failed with an actionable user message.
    Failed,
}

impl BeaconScan {
    /// Starts a new controller optical beacon scan.
    #[must_use]
    pub fn start(now: Instant) -> Self {
        Self::DarkWait {
            started: now,
            seen_at_start: None,
        }
    }

    /// LED colour override `(rgb, flash_on, flash_off)` while the beacon scan owns the controller.
    #[must_use]
    pub const fn lightbar_override(&self) -> Option<([u8; 3], u8, u8)> {
        match self {
            Self::DarkWait { .. } => Some(([0, 0, 0], 0, 0)),
            Self::LitWait { .. } => Some(([255, 255, 255], 0, 0)),
            Self::Done | Self::Failed => None,
        }
    }

    /// True once done or failed.
    #[must_use]
    pub const fn finished(&self) -> bool {
        matches!(self, Self::Done | Self::Failed)
    }
}

/// Advances `slot` one frame when a controller beacon scan is running.
/// Returns `true` on the single frame where a beacon hit completes and pins `controller_location`.
pub fn tick(
    slot: &mut Option<BeaconScan>,
    editor: &mut Editor,
    camera: &mut CameraHub,
    device: Option<&str>,
    now: Instant,
) -> bool {
    let Some(state) = slot else {
        return false;
    };
    if state.finished() {
        *slot = None;
        return false;
    }
    let Some(dev) = device else {
        editor.game.beacon_view = Some(BeaconView::Failed(
            "No camera configured for controller location scan.".to_string(),
        ));
        *slot = None;
        return false;
    };
    let Some(stream) = camera.ensure(dev, now) else {
        if let BeaconScan::DarkWait { started, .. } | BeaconScan::LitWait { started, .. } = state {
            if now.duration_since(*started) > TIMEOUT {
                editor.game.beacon_view = Some(BeaconView::Failed(
                    "Camera did not start in time to locate controller.".to_string(),
                ));
                *slot = None;
            } else {
                editor.game.beacon_view = Some(BeaconView::Running(
                    "1/3 Starting camera & turning controller LED off…",
                ));
            }
        }
        return false;
    };

    let frames = stream.frames_seen();
    match state {
        BeaconScan::DarkWait {
            started,
            seen_at_start,
        } => {
            editor.game.beacon_view = Some(BeaconView::Running(
                "1/3 Turning controller light off for baseline…",
            ));
            let base = *seen_at_start.get_or_insert(frames);
            if now.duration_since(*started) >= DARK_SETTLE && frames > base {
                if let Some(f) = stream.latest() {
                    *state = BeaconScan::LitWait {
                        started: now,
                        dark: frame_to_rgba(&f),
                        dark_seen: frames,
                    };
                    return false;
                }
            }
            if now.duration_since(*started) > TIMEOUT {
                editor.game.beacon_view = Some(BeaconView::Failed(
                    "No camera frame arrived for baseline. Check camera connection.".to_string(),
                ));
                *slot = None;
            }
            false
        }
        BeaconScan::LitWait {
            started,
            dark,
            dark_seen,
        } => {
            editor.game.beacon_view = Some(BeaconView::Running(
                "2/3 Flashing bright beacon — point controller lightbar at camera…",
            ));
            if now.duration_since(*started) >= LIT_SETTLE && frames > *dark_seen {
                if let Some(f) = stream.latest() {
                    let lit = frame_to_rgba(&f);
                    if let Some(hit) = locate_beacon(dark, &lit) {
                        let scans = editor.scans.ready();
                        let loc = map_hit_to_location(&editor.project, &scans, hit);
                        let msg = describe_location(&loc);
                        editor.edit(|p| p.game.controller_location = Some(loc));
                        editor.trigger_rumble(RumblePulse::TAP);
                        editor.game.beacon_view = None;
                        editor.status = msg;
                        *slot = None;
                        return true;
                    }
                    if now.duration_since(*started) > Duration::from_secs(2) {
                        editor.game.beacon_view = Some(BeaconView::Failed(
                            "Could not spot controller lightbar. Aim the LED toward the webcam \
                             (and set DS4Windows Lightbar Mode to Passthru if locked blue)."
                                .to_string(),
                        ));
                        *slot = None;
                    }
                    return false;
                }
            }
            if now.duration_since(*started) > TIMEOUT {
                editor.game.beacon_view = Some(BeaconView::Failed(
                    "Timed out waiting for lit beacon photo.".to_string(),
                ));
                *slot = None;
            }
            false
        }
        BeaconScan::Done | BeaconScan::Failed => {
            *slot = None;
            false
        }
    }
}

/// Human summary for toast / status bar.
#[must_use]
pub fn describe_location(loc: &ControllerLocation) -> String {
    match (&loc.projector, &loc.surface_id) {
        (Some(proj), Some(surf)) => format!(
            "Controller located on {surf} ({proj}: {:.0}%, {:.0}%)",
            loc.stage_pos[0] * 100.0,
            loc.stage_pos[1] * 100.0
        ),
        (Some(proj), None) => format!(
            "Controller located in {proj} ({:.0}%, {:.0}%)",
            loc.stage_pos[0] * 100.0,
            loc.stage_pos[1] * 100.0
        ),
        (None, _) => format!(
            "Controller located in camera view ({:.0}%, {:.0}%)",
            loc.camera_pos[0] * 100.0,
            loc.camera_pos[1] * 100.0
        ),
    }
}

/// Projects a normalised camera point onto `scan`, returning `(normalised_proj_xy, dist_px)`.
///
/// Uses `scan.corr` first (`dist_px = 0.0`), then falls back to `scan.map` to bridge dark-object
/// holes inside the beam or project off-beam coordinates onto the nearest beam portal edge.
#[must_use]
pub fn project_camera_to_scan(scan: &ScanData, cam_norm: [f64; 2]) -> Option<([f64; 2], f64)> {
    let cam_vec = Vec2::new(cam_norm[0].clamp(0.0, 1.0), cam_norm[1].clamp(0.0, 1.0));
    if let Some(proj_px) = lookup_corr(&scan.corr, cam_vec) {
        let pw = f64::from(scan.corr.proj_w.max(1));
        let ph = f64::from(scan.corr.proj_h.max(1));
        let pn = [
            (proj_px.x / pw).clamp(0.0, 1.0),
            (proj_px.y / ph).clamp(0.0, 1.0),
        ];
        return Some((pn, 0.0));
    }
    nearest_in_projector_map(&scan.map, scan.corr.cam_w, scan.corr.cam_h, cam_norm)
}

fn nearest_in_projector_map(
    map: &ProjectorMap,
    cam_w: u32,
    cam_h: u32,
    cam_norm: [f64; 2],
) -> Option<([f64; 2], f64)> {
    fn consider(
        map: &ProjectorMap,
        tx: f64,
        ty: f64,
        px: u32,
        py: u32,
        best: &mut Option<(u32, u32, f64)>,
    ) {
        if let Some(c) = map.get(px, py) {
            let d2 = (c.x - tx).powi(2) + (c.y - ty).powi(2);
            if best.is_none_or(|b| d2 < b.2) {
                *best = Some((px, py, d2));
            }
        }
    }

    if cam_w == 0 || cam_h == 0 || map.proj_w == 0 || map.proj_h == 0 {
        return None;
    }
    let tx = cam_norm[0].clamp(0.0, 1.0) * f64::from(cam_w);
    let ty = cam_norm[1].clamp(0.0, 1.0) * f64::from(cam_h);
    let mut best: Option<(u32, u32, f64)> = None;

    // Pass 1: coarse 16 px grid (plus bottom/right edges).
    for py in (0..map.proj_h)
        .step_by(16)
        .chain(std::iter::once(map.proj_h - 1))
    {
        for px in (0..map.proj_w)
            .step_by(16)
            .chain(std::iter::once(map.proj_w - 1))
        {
            consider(map, tx, ty, px, py, &mut best);
        }
    }
    let (cx, cy, _) = best?;

    // Pass 2: medium +/-16 px window at step 4.
    let y0 = cy.saturating_sub(16);
    let y1 = (cy + 16).min(map.proj_h - 1);
    let x0 = cx.saturating_sub(16);
    let x1 = (cx + 16).min(map.proj_w - 1);
    for py in (y0..=y1).step_by(4) {
        for px in (x0..=x1).step_by(4) {
            consider(map, tx, ty, px, py, &mut best);
        }
    }
    let (mx, my, _) = best?;

    // Pass 3: fine +/-4 px window at step 1.
    for py in my.saturating_sub(4)..=(my + 4).min(map.proj_h - 1) {
        for px in mx.saturating_sub(4)..=(mx + 4).min(map.proj_w - 1) {
            consider(map, tx, ty, px, py, &mut best);
        }
    }
    let (bx, by, d2) = best?;
    let pn = [
        (f64::from(bx) / f64::from(map.proj_w)).clamp(0.0, 1.0),
        (f64::from(by) / f64::from(map.proj_h)).clamp(0.0, 1.0),
    ];
    Some((pn, d2.sqrt()))
}

/// Maps a camera-space [`BeaconHit`] through ready projector scans and onto the Stage Kit.
#[must_use]
pub fn map_hit_to_location(
    project: &Project,
    scans: &[std::sync::Arc<ScanData>],
    hit: BeaconHit,
) -> ControllerLocation {
    for scan in scans {
        if let Some(proj_px) = lookup_corr(&scan.corr, hit.camera_pos) {
            let pw = f64::from(scan.corr.proj_w.max(1));
            let ph = f64::from(scan.corr.proj_h.max(1));
            let pn = [
                (proj_px.x / pw).clamp(0.0, 1.0),
                (proj_px.y / ph).clamp(0.0, 1.0),
            ];
            let stage_pos = stage_point_for_output(project, &scan.projector, pn);
            let surface_id = surface_containing(project, &scan.projector, Vec2::new(pn[0], pn[1]));
            return ControllerLocation {
                camera_pos: [hit.camera_pos.x, hit.camera_pos.y],
                projector: Some(scan.projector.clone()),
                projector_pos: Some(pn),
                stage_pos,
                surface_id,
                confidence: hit.confidence,
            };
        }
    }
    let cam_norm = [hit.camera_pos.x, hit.camera_pos.y];
    let mut best_scan: Option<(&ScanData, [f64; 2], f64)> = None;
    for scan in scans {
        if let Some((pn, dist_px)) = project_camera_to_scan(scan, cam_norm) {
            if best_scan.is_none_or(|b| dist_px < b.2) {
                best_scan = Some((scan.as_ref(), pn, dist_px));
            }
        }
    }
    if let Some((scan, pn, dist_px)) = best_scan {
        let stage_pos = stage_point_for_output(project, &scan.projector, pn);
        let surface_id = if dist_px <= IN_BEAM_MAX_DIST_PX {
            surface_containing(project, &scan.projector, Vec2::new(pn[0], pn[1]))
        } else {
            None
        };
        return ControllerLocation {
            camera_pos: cam_norm,
            projector: Some(scan.projector.clone()),
            projector_pos: Some(pn),
            stage_pos,
            surface_id,
            confidence: hit.confidence,
        };
    }
    ControllerLocation {
        camera_pos: cam_norm,
        projector: None,
        projector_pos: None,
        stage_pos: cam_norm,
        surface_id: None,
        confidence: hit.confidence,
    }
}

fn frame_to_rgba(f: &Frame) -> Rgba {
    Rgba {
        width: f.width,
        height: f.height,
        data: f.rgba.clone(),
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn lookup_corr(corr: &Correspondence, cam_pos: Vec2) -> Option<Vec2> {
    if corr.cam_w == 0 || corr.cam_h == 0 {
        return None;
    }
    let cx = (cam_pos.x * f64::from(corr.cam_w))
        .round()
        .clamp(0.0, f64::from(corr.cam_w - 1)) as i64;
    let cy = (cam_pos.y * f64::from(corr.cam_h))
        .round()
        .clamp(0.0, f64::from(corr.cam_h - 1)) as i64;
    let mut best: Option<(i64, Vec2)> = None;
    for dy in -6i64..=6 {
        for dx in -6i64..=6 {
            let d2 = dx * dx + dy * dy;
            if d2 > 36 {
                continue;
            }
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= i64::from(corr.cam_w) || ny >= i64::from(corr.cam_h) {
                continue;
            }
            if let Some(p) = corr.get(nx as u32, ny as u32) {
                if best.is_none_or(|b| d2 < b.0) {
                    best = Some((d2, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn surface_containing(project: &Project, output: &str, pt: Vec2) -> Option<String> {
    project
        .surfaces_for_output(output)
        .into_iter()
        .rev()
        .find(|s| s.visible && point_in_surface(s, pt))
        .map(|s| s.id.clone())
}

fn point_in_surface(surface: &Surface, pt: Vec2) -> bool {
    let q = match &surface.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => [
            b.evaluate(0.0, 0.0),
            b.evaluate(1.0, 0.0),
            b.evaluate(1.0, 1.0),
            b.evaluate(0.0, 1.0),
        ],
    };
    let mut inside = false;
    let mut j = 3;
    for i in 0..4 {
        let a = q[i];
        let b = q[j];
        let crosses = (a.y > pt.y) != (b.y > pt.y);
        if crosses {
            let x_int = a.x + (pt.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if pt.x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn point_in_surface_and_describe_location_behave_cleanly() {
        let proj = demo_project();
        let left = proj.surfaces.iter().find(|s| s.id == "wall-left").unwrap();
        assert!(point_in_surface(left, Vec2::new(0.5, 0.5)));

        let loc = ControllerLocation {
            camera_pos: [0.4, 0.6],
            projector: Some("left".into()),
            projector_pos: Some([0.5, 0.5]),
            stage_pos: [0.25, 0.5],
            surface_id: Some("wall-left".into()),
            confidence: 0.9,
        };
        assert_eq!(
            describe_location(&loc),
            "Controller located on wall-left (left: 25%, 50%)"
        );
    }

    #[test]
    fn nearest_in_projector_map_fills_holes_and_projects_edge_portals() {
        let proj_w = 64u32;
        let proj_h = 36u32;
        let cam_w = 100u32;
        let cam_h = 36u32;
        let mut cam = Vec::with_capacity((proj_w * proj_h) as usize);
        for py in 0..proj_h {
            for px in 0..proj_w {
                let cx = f64::from(px) / f64::from(proj_w) * 60.0;
                let cy = f64::from(py);
                cam.push([cx as f32, cy as f32]);
            }
        }
        let map = ProjectorMap {
            proj_w,
            proj_h,
            cam,
        };

        let (in_pn, in_dist) = nearest_in_projector_map(&map, cam_w, cam_h, [0.30, 0.50]).unwrap();
        assert!((in_pn[0] - 0.50).abs() < 0.05, "got {:?}", in_pn);
        assert!((in_pn[1] - 0.50).abs() < 0.05, "got {:?}", in_pn);
        assert!(in_dist < 2.0, "expected in-beam dist < 2px, got {in_dist}");

        let (edge_pn, edge_dist) =
            nearest_in_projector_map(&map, cam_w, cam_h, [0.70, 0.25]).unwrap();
        assert!(
            edge_pn[0] >= 0.95,
            "expected right edge snap >= 0.95, got {:?}",
            edge_pn
        );
        assert!(
            (edge_pn[1] - 0.25).abs() < 0.06,
            "expected preserved y ~0.25, got {:?}",
            edge_pn
        );
        assert!(
            edge_dist > 5.0,
            "expected off-beam dist > 5px, got {edge_dist}"
        );
    }
}
