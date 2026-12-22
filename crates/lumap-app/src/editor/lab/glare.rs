//! `POST /lab/glare_check` & `"Check glare"` GUI action: photographs a dark reference frame
//! and the active/white projection, runs [`lumap_vision::glare::analyze`], stores results in
//! `LiveState::glare_reports`, and provides one-click Dim / Mask fixes.

use super::photo::Taker;
use super::progress::TaskProgress;
use crate::editor::scan::ScanData;
use crate::editor::{Editor, LumapApp};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::WarpKind;
use lumap_vision::glare::{self, GlareReport, GlareSettings};
use lumap_vision::Gray;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

/// Live glare-check state machine.
pub struct Run {
    projector: String,
    white_field: bool,
    scan: Arc<ScanData>,
    taker: Taker,
    dark: Option<Gray>,
}

impl Run {
    /// Validates prerequisites and starts a glare/stray-light check for `projector`.
    pub fn start(app: &LumapApp, projector: &str, white_field: bool) -> Result<Self, String> {
        if !app.editor.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to check glare.".into(),
            );
        }
        if app.scan_running() {
            return Err("A scan is running.".into());
        }
        if app.editor.project.output(projector).is_none() {
            return Err(format!("No projector {projector}."));
        }
        if !app.editor.open_outputs.iter().any(|o| o == projector) {
            return Err(format!("Projector {projector}'s window is not open."));
        }
        let scan = app
            .editor
            .scans
            .get(projector)
            .ok_or_else(|| format!("{projector} has no scan to check glare against."))?;
        Ok(Self {
            projector: projector.to_string(),
            white_field,
            scan,
            taker: Taker::default(),
            dark: None,
        })
    }

    /// True when capturing photo 2 against the live projected show rather than a white field.
    #[must_use]
    pub fn photographing_live_show(&self) -> bool {
        self.dark.is_some() && !self.white_field
    }

    /// Progress card status while running.
    #[must_use]
    pub fn progress(&self) -> TaskProgress {
        let step = if self.dark.is_none() {
            "photo 1 of 2 (dark baseline)"
        } else if self.white_field {
            "photo 2 of 2 (white field)"
        } else {
            "photo 2 of 2 (lit wall)"
        };
        TaskProgress {
            title: format!("Lab: checking glare on {}", self.projector),
            step_label: step.into(),
            eta_seconds: Some(if self.dark.is_none() { 2 } else { 1 }),
        }
    }

    /// Advances the check by one frame. Returns `Some(Ok(json))` or `Some(Err(why))` on finish.
    pub fn tick(&mut self, app: &mut LumapApp, now: Instant) -> Option<Result<Value, String>> {
        let Some(output) = app.editor.project.output(&self.projector) else {
            app.editor.scan_pattern = None;
            return Some(Err("The projector went away during glare check.".into()));
        };
        let (w, h) = (output.width, output.height);
        let taken_result = if self.dark.is_none() {
            self.taker
                .take(app, now, &self.projector, || Gray::from_fn(w, h, |_, _| 0))
        } else if self.white_field {
            self.taker.take(app, now, &self.projector, || {
                Gray::from_fn(w, h, |_, _| 255)
            })
        } else {
            self.taker.take_live(app, now)
        };
        let taken = match taken_result {
            Ok(Some(img)) => img,
            Ok(None) => return None,
            Err(why) => {
                app.editor.scan_pattern = None;
                return Some(Err(why));
            }
        };
        let photo = Gray::from_rgba(&taken);
        if self.dark.is_none() {
            self.dark = Some(photo);
            return None;
        }
        app.editor.scan_pattern = None;
        let dark = self.dark.take().unwrap_or_else(|| Gray::new(w, h));
        let surfaces: Vec<(String, [Vec2; 4])> = app
            .editor
            .project
            .surfaces_for_output(&self.projector)
            .into_iter()
            .map(|s| {
                let q = match &s.warp {
                    WarpKind::Quad(q) => q.corners,
                    WarpKind::Bezier(b) => b.outer_quad().corners,
                };
                (s.id.clone(), q)
            })
            .collect();
        let report = glare::analyze(
            &self.projector,
            &photo,
            &dark,
            &self.scan.corr,
            &surfaces,
            GlareSettings::default(),
        );
        let json = report_json(&report);
        app.live
            .glare_reports
            .insert(self.projector.clone(), report);
        Some(Ok(json))
    }
}

/// Serialises a [`GlareReport`] for `POST /lab/glare_check`.
#[must_use]
pub fn report_json(report: &GlareReport) -> Value {
    json!({
        "projector": report.projector,
        "max_window_luma": (report.max_window_luma * 1000.0).round() / 1000.0,
        "stray_fraction": (report.stray_fraction * 10000.0).round() / 10000.0,
        "spots": report.spots.iter().map(|s| json!({
            "kind": s.kind.name(),
            "camera_rect": s.camera_rect,
            "projector_rect": s.projector_rect,
            "projector_norm_rect": s.projector_norm_rect,
            "mean_luma": (s.mean_luma * 1000.0).round() / 1000.0,
            "peak_luma": (s.peak_luma * 1000.0).round() / 1000.0,
            "surface_id": s.surface_id,
        })).collect::<Vec<_>>(),
    })
}

/// Lowers `surface_id`'s brightness level by 25% (floor `0.10`) in response to a glare spot.
pub fn dim_glare_surface(editor: &mut Editor, surface_id: &str) -> bool {
    let mut changed = false;
    editor.edit(|p| {
        if let Some(s) = p.surface_mut(surface_id) {
            s.level = (s.level * 0.75).max(0.10);
            changed = true;
        }
    });
    if changed {
        editor.status = format!("{surface_id} is a quarter less bright. Undo brings it back.");
    }
    changed
}

/// Adds a subtracting cut-out [`Mask`] over normalised projector `norm_rect` (`[x0, y0, x1, y1]`)
/// on `surface_id` (or on every surface of `projector` if `surface_id` is `None`). A locked
/// surface keeps its own cut-outs.
pub fn mask_glare_spot(
    editor: &mut Editor,
    projector: &str,
    surface_id: Option<&str>,
    norm_rect: [f64; 4],
) -> bool {
    let target_ids: Vec<String> = match surface_id {
        Some(id) => vec![id.to_string()],
        None => editor
            .project
            .surfaces_for_output(projector)
            .into_iter()
            .map(|s| s.id.clone())
            .collect(),
    };
    let (locked, target_ids): (Vec<String>, Vec<String>) =
        target_ids.into_iter().partition(|id| editor.is_locked(id));
    if target_ids.is_empty() {
        if let Some(id) = locked.first() {
            editor.refuse_locked(id);
        }
        return false;
    }
    let mut added = false;
    editor.edit(|p| {
        for sid in &target_ids {
            if let Some(s) = p.surface_mut(sid) {
                let (x0, y0, x1, y1) = (norm_rect[0], norm_rect[1], norm_rect[2], norm_rect[3]);
                let raw = [
                    Vec2::new(x0, y0),
                    Vec2::new(x1, y0),
                    Vec2::new(x1, y1),
                    Vec2::new(x0, y1),
                ];
                let pts: Vec<Vec2> = raw
                    .into_iter()
                    .filter_map(|pt| s.warp.output_to_uv(pt))
                    .map(|uv| Vec2::new(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0)))
                    .collect();
                if pts.len() >= 3 {
                    s.masks.push(Mask {
                        points: pts,
                        feather: 0.03,
                        subtract: true,
                    });
                    added = true;
                }
            }
        }
    });
    if added {
        editor.status = "Cut the glare spot out. Undo brings it back.".into();
    }
    added
}

/// Starts a `POST /lab/glare_check` request or replies `409` on validation failure.
pub(super) fn start_wait(
    app: &LumapApp,
    pending: lumap_control::lab::Pending,
    projector: &str,
    white_field: bool,
) -> Option<super::Wait> {
    match Run::start(app, projector, white_field) {
        Ok(run) => Some(super::Wait::Glare {
            pending,
            run: Box::new(run),
        }),
        Err(why) => {
            pending.reply(lumap_control::lab::Reply::Error(409, why));
            None
        }
    }
}

/// Advances `Wait::Glare` one frame.
pub(super) fn advance_wait(
    app: &mut LumapApp,
    ctx: &egui::Context,
    pending: lumap_control::lab::Pending,
    mut run: Box<Run>,
    now: Instant,
) -> Option<super::Wait> {
    match run.tick(app, now) {
        None => {
            ctx.request_repaint();
            Some(super::Wait::Glare { pending, run })
        }
        Some(Ok(json)) => {
            pending.reply(lumap_control::lab::Reply::Json(json));
            None
        }
        Some(Err(e)) => {
            pending.reply(lumap_control::lab::Reply::Error(500, e));
            None
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn mask_glare_spot_unmaps_projector_rect_into_surface_uv() {
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let pid = e.project.outputs[0].id.clone();
        let sid = e.project.surfaces[0].id.clone();
        e.edit(|p| {
            let s = p.surface_mut(&sid).unwrap();
            s.output = pid.clone();
            s.masks.clear();
            s.warp = WarpKind::Quad(lumap_core::warp::Quad {
                corners: [
                    Vec2::new(0.2, 0.2),
                    Vec2::new(0.6, 0.2),
                    Vec2::new(0.6, 0.6),
                    Vec2::new(0.2, 0.6),
                ],
            });
        });
        assert!(mask_glare_spot(
            &mut e,
            &pid,
            Some(&sid),
            [0.3, 0.3, 0.5, 0.5]
        ));
        let mask = &e.project.surface(&sid).unwrap().masks[0];
        assert!((mask.points[0].x - 0.25).abs() < 1e-6);
        assert!((mask.points[0].y - 0.25).abs() < 1e-6);
        assert!((mask.points[2].x - 0.75).abs() < 1e-6);
        assert!((mask.points[2].y - 0.75).abs() < 1e-6);

        // Locked, it keeps the cut-outs it has, and there is no step to undo.
        e.set_locked(&sid, true);
        let (before, steps) = (e.project.clone(), e.history.undo_len());
        let spot = [0.3, 0.3, 0.5, 0.5];
        assert!(!mask_glare_spot(&mut e, &pid, Some(&sid), spot));
        assert_eq!(e.project, before);
        assert_eq!(e.history.undo_len(), steps);
        assert!(e.status.contains("is locked"), "{}", e.status);
    }

    fn synth_scan(pid: &str, name: &str, dir: &std::path::Path) -> ScanData {
        let corr = lumap_vision::correspondence::Correspondence {
            cam_w: 16,
            cam_h: 9,
            proj_w: 1920,
            proj_h: 1080,
            proj: vec![[0.0, 0.0]; 16 * 9],
            confidence: vec![200; 16 * 9],
            band: Vec::new(),
        };
        ScanData::build(
            pid,
            dir.join("scan"),
            name,
            corr,
            Gray {
                width: 16,
                height: 9,
                data: vec![200; 16 * 9],
            },
            Gray {
                width: 16,
                height: 9,
                data: vec![20; 16 * 9],
            },
            &lumap_vision::Rgba::new(16, 9),
            &lumap_vision::graycode::ScanStats {
                valid_fraction: 1.0,
                mean_contrast: 180.0,
                bits_x: 11,
                bits_y: 11,
            },
        )
    }

    #[test]
    fn live_glare_check_projects_black_then_live_show_while_white_field_projects_white() {
        use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
        use lumap_sources::Frame as CamFrame;
        use std::sync::Mutex;
        use std::time::Duration;

        let name = "glare-live-show-cam";
        let room = CamFrame::from_fn(64, 36, |x, y| {
            let v = (40 + (x * 9 + y * 5) % 150) as u8;
            [v, v, v, 255]
        });
        let shown = Arc::new(Mutex::new(room));
        let cam = Arc::new(FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(move |_| shown.lock().unwrap().clone()),
        ));
        let backend: Arc<dyn lumap_sources::live_input::camera::CameraBackend> = cam.clone();

        let dir = tempfile::tempdir().unwrap();
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let pid = e.project.outputs[0].id.clone();
        e.scans.put(synth_scan(&pid, name, dir.path()));
        e.open_outputs.push(pid.clone());
        e.project.camera.device = name.into();
        e.cameras = Arc::clone(&backend);

        let mut app = crate::editor::ui_tests::app(e);
        app.camera =
            crate::editor::camera::fakes::listed(crate::editor::camera::CameraHub::new(backend));
        let t0 = Instant::now();
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.camera.ensure(name, t0).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }

        let mut run = Run::start(&app, &pid, false).unwrap();
        assert!(!run.photographing_live_show());
        cam.advance();
        assert!(run.tick(&mut app, t0).is_none());
        let pat1 = app.editor.scan_pattern.as_ref().unwrap().1.clone();
        assert_eq!(pat1.rgba[0], 0);
        for step in 0..10 {
            cam.advance();
            let _ = run.tick(&mut app, t0 + Duration::from_millis(1300 + step * 50));
            if run.dark.is_some() {
                break;
            }
        }
        assert!(run.dark.is_some());
        assert!(run.photographing_live_show());
        cam.advance();
        assert!(run.tick(&mut app, t0 + Duration::from_secs(2)).is_none());
        assert!(
            app.editor.scan_pattern.is_none(),
            "white_field=false must leave live show unmasked"
        );

        let mut white_run = Run::start(&app, &pid, true).unwrap();
        cam.advance();
        assert!(white_run
            .tick(&mut app, t0 + Duration::from_secs(3))
            .is_none());
        for step in 0..10 {
            cam.advance();
            let _ = white_run.tick(&mut app, t0 + Duration::from_millis(4300 + step * 50));
            if white_run.dark.is_some() {
                break;
            }
        }
        assert!(white_run.dark.is_some());
        assert!(!white_run.photographing_live_show());
        cam.advance();
        assert!(white_run
            .tick(&mut app, t0 + Duration::from_secs(5))
            .is_none());
        let pat2 = app.editor.scan_pattern.as_ref().unwrap().1.clone();
        assert_eq!(pat2.rgba[0], 255);
    }
}
