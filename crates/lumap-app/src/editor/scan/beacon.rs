//! Non-blocking 3-frame optical beacon scanner: cycles each connected `DualShock` 4 dark -> white
//! -> dark sequentially so ambient flicker / screens are rejected and every in-view controller is
//! pinned in the webcam, scanned projector, surface, and Stage Kit.

use super::ScanData;
use crate::editor::camera::CameraHub;
use crate::editor::Editor;
use lumap_core::game::{stage_point_for_output, ControllerLocation, LampTarget, RumblePulse};
use lumap_core::geom::Vec2;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;
use lumap_sources::Frame;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::spots::{locate_beacon_verified, BeaconHit};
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
    Running(String),
    /// Beacon scan ended with an explanation.
    Failed(String),
}

/// Summary of the most recent multi-controller optical beacon sweep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BeaconSummary {
    /// Number of connected HID slots probed (`1..=4`).
    pub total_probed: u8,
    /// HID slots spotted inside the camera frame.
    pub found_hids: Vec<u8>,
    /// HID slots not seen inside the camera frame.
    pub out_of_view_hids: Vec<u8>,
}

/// Per-pad 3-frame phase machine driving dark1 -> lit -> dark2.
#[derive(Debug)]
enum BeaconPhase {
    DarkWait1 {
        started: Instant,
        seen_at_start: Option<u64>,
    },
    LitWait {
        started: Instant,
        dark1: Rgba,
        dark1_seen: u64,
    },
    DarkWait2 {
        started: Instant,
        dark1: Rgba,
        lit: Rgba,
        lit_seen: u64,
    },
    Done,
    Failed,
}

/// Frame-stepped state machine probing 1..=4 connected `DualShock` 4 lightbars one by one.
#[derive(Debug)]
pub struct BeaconScan {
    total: u8,
    end: u8,
    current: u8,
    found: Vec<ControllerLocation>,
    out_of_view: Vec<u8>,
    phase: BeaconPhase,
}

impl BeaconScan {
    /// Starts a sequential optical beacon scan across connected `DualShock` 4 lightbars.
    ///
    /// Pass `only_slot: Some(idx)` to probe only a dedicated prop pad without touching others.
    #[must_use]
    pub fn start(now: Instant, hid_count: u8, only_slot: Option<u8>) -> Self {
        let (start, end, total) = match only_slot {
            Some(idx) => {
                let s = idx.min(3);
                (s, s + 1, 1)
            }
            None => {
                let count = hid_count.clamp(1, 4);
                (0, count, count)
            }
        };
        Self {
            total,
            end,
            current: start,
            found: Vec::new(),
            out_of_view: Vec::new(),
            phase: BeaconPhase::DarkWait1 {
                started: now,
                seen_at_start: None,
            },
        }
    }

    /// Targeted LED override `(slot, solo, rgb, flash_on, flash_off)` while owning the probed lightbar.
    /// Leaves non-probed gameplay pads undisturbed (`solo: false`).
    #[must_use]
    pub const fn lightbar_override(&self) -> Option<(Option<u8>, bool, [u8; 3], u8, u8)> {
        match &self.phase {
            BeaconPhase::DarkWait1 { .. } | BeaconPhase::DarkWait2 { .. } => {
                Some((Some(self.current), false, [0, 0, 0], 0, 0))
            }
            BeaconPhase::LitWait { .. } => Some((Some(self.current), false, [255, 255, 255], 0, 0)),
            BeaconPhase::Done | BeaconPhase::Failed => None,
        }
    }

    /// True once done or failed.
    #[must_use]
    pub const fn finished(&self) -> bool {
        matches!(self.phase, BeaconPhase::Done | BeaconPhase::Failed)
    }

    fn pad_caption(&self, step: u8, msg: &str) -> String {
        if self.total > 1 || self.current > 0 {
            let ordinal = if self.total > 1 {
                format!("{}/{}", self.current + 1, self.end)
            } else {
                format!("{}", self.current + 1)
            };
            format!("Pad {ordinal} ({step}/3) {msg}")
        } else {
            format!("{step}/3 {msg}")
        }
    }
}

/// Advances `slot` one frame when a controller beacon scan is running.
/// Returns `true` on the single frame where at least one beacon completes and pins location(s).
#[allow(clippy::too_many_lines)]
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
        let started = match &state.phase {
            BeaconPhase::DarkWait1 { started, .. }
            | BeaconPhase::LitWait { started, .. }
            | BeaconPhase::DarkWait2 { started, .. } => Some(*started),
            BeaconPhase::Done | BeaconPhase::Failed => None,
        };
        if let Some(started) = started {
            if now.duration_since(started) > TIMEOUT {
                editor.game.beacon_view = Some(BeaconView::Failed(
                    "Camera did not start in time to locate controller.".to_string(),
                ));
                *slot = None;
            } else {
                editor.game.beacon_view = Some(BeaconView::Running(
                    state.pad_caption(1, "Starting camera & turning controller LEDs off…"),
                ));
            }
        }
        return false;
    };

    let frames = stream.frames_seen();
    let cur = state.current;
    let total = state.total;
    let end = state.end;
    let pad_cap = |step: u8, msg: &str| {
        if total > 1 || cur > 0 {
            let ordinal = if total > 1 {
                format!("{}/{end}", cur + 1)
            } else {
                format!("{}", cur + 1)
            };
            format!("Pad {ordinal} ({step}/3) {msg}")
        } else {
            format!("{step}/3 {msg}")
        }
    };

    match &mut state.phase {
        BeaconPhase::DarkWait1 {
            started,
            seen_at_start,
        } => {
            let cap = pad_cap(1, "Turning controller light off for baseline…");
            editor.game.beacon_view = Some(BeaconView::Running(cap));
            let base = *seen_at_start.get_or_insert(frames);
            if now.duration_since(*started) >= DARK_SETTLE && frames > base {
                if let Some(f) = stream.latest() {
                    state.phase = BeaconPhase::LitWait {
                        started: now,
                        dark1: frame_to_rgba(&f),
                        dark1_seen: frames,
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
        BeaconPhase::LitWait {
            started,
            dark1_seen,
            ..
        } => {
            let cap = if total > 1 {
                format!(
                    "Pad {}/{} (2/3) Flashing solo white beacon…",
                    cur + 1,
                    total
                )
            } else {
                "2/3 Flashing bright beacon — point controller lightbar at camera…".to_string()
            };
            editor.game.beacon_view = Some(BeaconView::Running(cap));
            if now.duration_since(*started) >= LIT_SETTLE && frames > *dark1_seen {
                if let Some(f) = stream.latest() {
                    let lit = frame_to_rgba(&f);
                    let prev = std::mem::replace(&mut state.phase, BeaconPhase::Done);
                    if let BeaconPhase::LitWait { dark1, .. } = prev {
                        state.phase = BeaconPhase::DarkWait2 {
                            started: now,
                            dark1,
                            lit,
                            lit_seen: frames,
                        };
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
        BeaconPhase::DarkWait2 {
            started,
            dark1,
            lit,
            lit_seen,
        } => {
            let cap = pad_cap(3, "Verifying dark cooldown frame…");
            editor.game.beacon_view = Some(BeaconView::Running(cap));
            if now.duration_since(*started) >= DARK_SETTLE && frames > *lit_seen {
                if let Some(f) = stream.latest() {
                    let dark2 = frame_to_rgba(&f);
                    if let Some(hit) = locate_beacon_verified(dark1, lit, &dark2) {
                        let scans = editor.scans.ready();
                        let mut loc = map_hit_to_location(&editor.project, &scans, hit);
                        loc.hid_index = Some(cur);
                        loc.label = if state.total > 1 || cur > 0 {
                            format!("Pad {}", cur + 1)
                        } else {
                            "DS4".to_string()
                        };
                        state.found.push(loc);
                        editor.trigger_rumble(RumblePulse::TAP);
                    } else {
                        state.out_of_view.push(cur);
                    }

                    state.current += 1;
                    if state.current < state.end {
                        state.phase = BeaconPhase::DarkWait1 {
                            started: now,
                            seen_at_start: None,
                        };
                        return false;
                    }

                    let summary = BeaconSummary {
                        total_probed: state.total,
                        found_hids: state.found.iter().filter_map(|l| l.hid_index).collect(),
                        out_of_view_hids: state.out_of_view.clone(),
                    };
                    editor.game.beacon_summary = Some(summary);

                    if state.found.is_empty() {
                        let err = if state.total > 1 {
                            format!(
                                "Checked {} connected controllers — none spotted in camera view. \
                                 Aim one lightbar at the webcam (and set DS4Windows Lightbar Mode \
                                 to Passthru if locked blue).",
                                state.total
                            )
                        } else {
                            "Could not spot controller lightbar. Aim the LED toward the webcam \
                             (and set DS4Windows Lightbar Mode to Passthru if locked blue)."
                                .to_string()
                        };
                        editor.game.beacon_view = Some(BeaconView::Failed(err));
                        *slot = None;
                        return false;
                    }

                    let msg = if state.total == 1 {
                        describe_location(&state.found[0])
                    } else if state.out_of_view.is_empty() {
                        format!(
                            "{} of {} controllers located in camera view",
                            state.found.len(),
                            state.total
                        )
                    } else {
                        let in_view: Vec<String> =
                            state.found.iter().map(describe_location).collect();
                        let oov: Vec<String> = state
                            .out_of_view
                            .iter()
                            .map(|i| format!("Pad {}", i + 1))
                            .collect();
                        format!(
                            "{} of {} controllers in camera view: {} · {} out of view",
                            state.found.len(),
                            state.total,
                            in_view.join(", "),
                            oov.join(", ")
                        )
                    };
                    let found_len = state.found.len();
                    let found = std::mem::take(&mut state.found);
                    editor.edit(|p| {
                        p.game.controller_locations = found.clone();
                        p.game.controller_location = found.first().cloned();
                        if total > 1 && found_len == 1 {
                            p.game.lightbar.target = LampTarget::Auto;
                        }
                    });
                    editor.game.beacon_view = None;
                    editor.status = msg;
                    *slot = None;
                    return true;
                }
            }
            if now.duration_since(*started) > TIMEOUT {
                editor.game.beacon_view = Some(BeaconView::Failed(
                    "Timed out waiting for verification frame.".to_string(),
                ));
                *slot = None;
            }
            false
        }
        BeaconPhase::Done | BeaconPhase::Failed => {
            *slot = None;
            false
        }
    }
}

/// Human summary for toast / status bar.
#[must_use]
pub fn describe_location(loc: &ControllerLocation) -> String {
    let who = if loc.label.is_empty() || loc.label == "DS4" {
        "Controller"
    } else {
        loc.label.as_str()
    };
    match (&loc.projector, &loc.surface_id) {
        (Some(proj), Some(surf)) => format!(
            "{who} located on {surf} ({proj}: {:.0}%, {:.0}%)",
            loc.stage_pos[0] * 100.0,
            loc.stage_pos[1] * 100.0
        ),
        (Some(proj), None) => format!(
            "{who} located in {proj} ({:.0}%, {:.0}%)",
            loc.stage_pos[0] * 100.0,
            loc.stage_pos[1] * 100.0
        ),
        (None, _) => format!(
            "{who} located in camera view ({:.0}%, {:.0}%)",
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
                hid_index: None,
                label: String::new(),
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
            hid_index: None,
            label: String::new(),
        };
    }
    ControllerLocation {
        camera_pos: cam_norm,
        projector: None,
        projector_pos: None,
        stage_pos: cam_norm,
        surface_id: None,
        confidence: hit.confidence,
        hid_index: None,
        label: String::new(),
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
            hid_index: None,
            label: String::new(),
        };
        assert_eq!(
            describe_location(&loc),
            "Controller located on wall-left (left: 25%, 50%)"
        );

        let pad2 = ControllerLocation {
            hid_index: Some(1),
            label: "Pad 2".into(),
            ..loc
        };
        assert_eq!(
            describe_location(&pad2),
            "Pad 2 located on wall-left (left: 25%, 50%)"
        );
    }

    #[test]
    fn multi_pad_and_single_slot_beacon_target_without_blanking_other_pads() {
        let now = Instant::now();
        let scan_all = BeaconScan::start(now, 2, None);
        assert_eq!(
            scan_all.lightbar_override(),
            Some((Some(0), false, [0, 0, 0], 0, 0))
        );

        let scan_pad2 = BeaconScan::start(now, 2, Some(1));
        assert_eq!(
            scan_pad2.lightbar_override(),
            Some((Some(1), false, [0, 0, 0], 0, 0))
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
