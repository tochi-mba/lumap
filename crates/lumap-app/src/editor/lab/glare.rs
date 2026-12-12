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
        let output = match app.editor.project.output(&self.projector) {
            Some(o) => o,
            None => {
                app.editor.scan_pattern = None;
                return Some(Err("The projector went away during glare check.".into()));
            }
        };
        let (w, h) = (output.width, output.height);
        let level: u8 = if self.dark.is_none() {
            0
        } else if self.white_field {
            255
        } else {
            210
        };
        let taken = match self.taker.take(app, now, &self.projector, || {
            Gray::from_fn(w, h, |_, _| level)
        }) {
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
        editor.status = format!("glare: dimmed {surface_id}");
    }
    changed
}

/// Adds a subtracting cut-out [`Mask`] over normalised projector `norm_rect` (`[x0, y0, x1, y1]`)
/// on `surface_id` (or on every surface of `projector` if `surface_id` is `None`).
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
        editor.status = "glare: added dark mask over glare spot".into();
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
    ctx: &eframe::egui::Context,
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
            s.warp = lumap_core::warp::WarpKind::Quad(lumap_core::warp::Quad {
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
    }
}
