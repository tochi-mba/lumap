//! Non-blocking optical beacon scanner: turns the controller's lightbar off then full white
//! to locate its exact position in the webcam, scanned projector, surface, and Stage Kit.

use super::ScanData;
use crate::camera::CameraHub;
use crate::state::Editor;
use lumap_core::game::{stage_point_for_output, ControllerLocation, RumblePulse};
use lumap_core::geom::Vec2;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::spots::{locate_beacon, BeaconHit};
use lumap_vision::Rgba;
use std::time::{Duration, Instant};

const DARK_SETTLE: Duration = Duration::from_millis(320);
const LIT_SETTLE: Duration = Duration::from_millis(380);
const TIMEOUT: Duration = Duration::from_secs(5);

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

/// Advances `slot` one frame when a controller beacon scan is running. Returns `true` on the
/// frame the beacon finishes (either located or failed/cancelled) so callers can immediately keep
/// the lightbar off or start a deferred scan reveal.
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
        return true;
    }
    let Some(dev) = device else {
        editor.game.beacon_view = Some(BeaconView::Failed(
            "No camera configured for controller location scan.".to_string(),
        ));
        *slot = None;
        return true;
    };
    let Some(stream) = camera.ensure(dev, now) else {
        if let BeaconScan::DarkWait { started, .. } | BeaconScan::LitWait { started, .. } = state {
            if now.duration_since(*started) > TIMEOUT {
                editor.game.beacon_view = Some(BeaconView::Failed(
                    "Camera did not start in time to locate controller.".to_string(),
                ));
                *slot = None;
                return true;
            }
            editor.game.beacon_view = Some(BeaconView::Running(
                "1/3 Starting camera & turning controller LED off…",
            ));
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
                return true;
            }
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
                        // Gentle high-frequency tick so a pad resting on a table does not shift.
                        editor.trigger_rumble(RumblePulse::new(0.0, 0.35, 65));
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
                        return true;
                    }
                    return false;
                }
            }
            if now.duration_since(*started) > TIMEOUT {
                editor.game.beacon_view = Some(BeaconView::Failed(
                    "Timed out waiting for lit beacon photo.".to_string(),
                ));
                *slot = None;
                return true;
            }
        }
        BeaconScan::Done | BeaconScan::Failed => {
            *slot = None;
            return true;
        }
    }
    false
}

/// Re-maps an already recorded controller location against newly completed projector `scans`.
/// Returns `Some(updated)` if a projector mapping was added or changed.
#[must_use]
pub fn remap_location(
    project: &Project,
    scans: &[std::sync::Arc<ScanData>],
    loc: &ControllerLocation,
) -> Option<ControllerLocation> {
    if scans.is_empty() {
        return None;
    }
    let hit = BeaconHit {
        camera_pos: Vec2::new(loc.camera_pos[0], loc.camera_pos[1]),
        camera_px: [0, 0],
        confidence: loc.confidence,
    };
    let updated = map_hit_to_location(project, scans, hit);
    (updated.projector.is_some() && updated != *loc).then_some(updated)
}

/// Forgets where the controller was found once `after`, an edit of `before`, has lost what that
/// place is told by: its surface, its projector, or the scan the projector was found with.
pub fn forget_lost(before: &Project, after: &mut Project) {
    let Some(loc) = &after.game.controller_location else {
        return;
    };
    let scanned = |p: &Project, id: &str| p.output(id).is_some_and(|o| o.scan.is_some());
    let lost = loc
        .surface_id
        .as_deref()
        .is_some_and(|id| after.surface(id).is_none())
        || loc.projector.as_deref().is_some_and(|id| {
            after.output(id).is_none() || (scanned(before, id) && !scanned(after, id))
        });
    if lost {
        after.game.controller_location = None;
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
    ControllerLocation {
        camera_pos: [hit.camera_pos.x, hit.camera_pos.y],
        projector: None,
        projector_pos: None,
        stage_pos: [hit.camera_pos.x, hit.camera_pos.y],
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
    for max_r in [6i64, 18] {
        for dy in -max_r..=max_r {
            for dx in -max_r..=max_r {
                let d2 = dx * dx + dy * dy;
                if d2 > max_r * max_r {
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
        if best.is_some() {
            break;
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

    /// The rule: where a controller was found belongs to the show and the scan it was found
    /// in. It goes with its surface, its projector or its scan, and no other show has it.
    #[test]
    fn a_found_controller_is_forgotten_with_its_surface_its_scan_or_its_show() {
        let located = || {
            let mut e = Editor::new(demo_project(), None);
            e.edit(|p| p.outputs[0].scan = Some("left.lumap-scan".into()));
            let (projector, surface) = (e.project.outputs[0].id.clone(), "wall-left".to_string());
            e.edit(|p| {
                p.game.controller_location = Some(ControllerLocation {
                    camera_pos: [0.4, 0.6],
                    projector: Some(projector),
                    projector_pos: Some([0.5, 0.5]),
                    stage_pos: [0.25, 0.5],
                    surface_id: Some(surface),
                    confidence: 0.9,
                });
            });
            e
        };
        let found = |e: &Editor| e.project.game.controller_location.is_some();

        let mut e = located();
        e.edit(|p| p.master = 0.5);
        assert!(found(&e), "another edit leaves it");
        e.edit(|p| p.surfaces.retain(|s| s.id != "wall-left"));
        assert!(!found(&e), "its surface went");
        e.undo();
        assert!(found(&e), "and came back with it");
        e.edit(|p| p.outputs[0].scan = None);
        assert!(!found(&e), "its scan went");

        // Saved with its show, and opened again or with another name: it says nothing.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("second.lumap.toml");
        located().project.save(&path).unwrap();
        assert!(!found(&Editor::open(&path).unwrap()));
    }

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
}
