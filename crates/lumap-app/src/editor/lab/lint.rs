//! Pre-wall ambient frame linter for `POST /lab/ambient/lint` and automatic checks on
//! `ambient_put`, storing per-piece warnings/errors on `Editor::ambient_lint`.

use super::super::LumapApp;
use lumap_control::lab::Reply;
pub use lumap_session::lab::lint::{
    decode_png_rgba, findings_json, lint_surface, refresh_all_ambient, source_is_text_or_clock,
};
use serde_json::json;

/// Handles `POST /lab/ambient/lint` synchronously on a rendered source frame or uploaded PNG.
pub(super) fn handle_request(app: &mut LumapApp, surface: &str, png: Option<&[u8]>) -> Reply {
    let custom = match png {
        Some(bytes) => match decode_png_rgba(bytes) {
            Ok(f) => Some(f),
            Err(why) => return Reply::Error(400, why),
        },
        None => None,
    };
    let active_piece_source = app
        .editor
        .project
        .ambient
        .pieces
        .iter()
        .find(|p| p.surface == surface)
        .map(|p| (p.id.clone(), p.source.clone()));
    let src_id = active_piece_source.as_ref().map(|(_, s)| s.as_str());
    match lint_surface(&app.editor, surface, src_id, custom) {
        Ok(findings) => {
            if let Some((pid, _)) = active_piece_source {
                if findings.is_empty() {
                    app.editor.ambient_lint.remove(&pid);
                } else {
                    app.editor.ambient_lint.insert(pid, findings.clone());
                }
            }
            Reply::Json(json!({
                "ok": findings.is_empty(),
                "surface": surface,
                "count": findings.len(),
                "findings": findings_json(&findings),
            }))
        }
        Err(why) => Reply::Error(409, why),
    }
}

/// Handles `POST /lab/lint` synchronously by linting a candidate projector PNG frame against
/// the projector's edge blend, depth steps, scanned edges, pale areas, and focus map.
pub(super) fn handle_frame_lint(app: &mut LumapApp, projector: &str, png: &[u8]) -> Reply {
    let Some(output) = app.editor.project.output(projector) else {
        return Reply::Error(404, format!("No projector {projector}."));
    };
    let frame = match decode_png_rgba(png) {
        Ok(f) => f,
        Err(why) => return Reply::Error(400, why),
    };
    let scan = app.editor.scans.get(projector);
    let findings =
        lumap_vision::wall_lint::check_wall_frame(&lumap_vision::wall_lint::WallLintInput {
            frame: &frame,
            blend: output.blend,
            map: scan.as_ref().map(|s| &s.map),
            steps: scan.as_ref().map(|s| &s.steps),
            edges: scan.as_ref().map(|s| &s.edges),
            white: scan.as_ref().map(|s| &s.white),
            sharp: scan.as_ref().map(|s| &s.sharp),
        });
    Reply::Json(json!({
        "ok": findings.is_empty(),
        "projector": projector,
        "count": findings.len(),
        "findings": findings_json(&findings),
    }))
}
