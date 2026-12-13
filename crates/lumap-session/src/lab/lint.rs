//! Pre-wall ambient frame linter for `POST /lab/ambient/lint` and automatic checks on
//! `ambient_put`, storing per-piece warnings/errors on [`Editor::ambient_lint`].

use crate::state::Editor;
use lumap_core::project::SourceKind;
use lumap_core::warp::WarpKind;
use lumap_vision::ambient_lint::{self, LintFinding, LintInput};
use lumap_vision::Rgba;
use serde_json::{json, Value};

/// Returns `true` for text, clock, notification, and status sources that need legibility checks.
pub fn source_is_text_or_clock(kind: &SourceKind) -> bool {
    matches!(
        kind,
        SourceKind::Clock { .. }
            | SourceKind::Notifications { .. }
            | SourceKind::NoticeGlow { .. }
            | SourceKind::DeviceStatus(_)
            | SourceKind::NowPlaying(_)
    )
}

/// Decodes raw PNG bytes into a [`Rgba`] image buffer for ambient frame linting.
pub fn decode_png_rgba(bytes: &[u8]) -> Result<Rgba, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("bad PNG for ambient/lint: {e}"))?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Ok(Rgba {
        width,
        height,
        data: img.into_raw(),
    })
}

/// Runs [`ambient_lint::check`] for a surface + source (or caller-supplied RGBA buffer).
pub fn lint_surface(
    editor: &Editor,
    surface_id: &str,
    source_id: Option<&str>,
    override_frame: Option<Rgba>,
) -> Result<Vec<LintFinding>, String> {
    let surf = editor
        .project
        .surface(surface_id)
        .ok_or_else(|| format!("No surface {surface_id}."))?;
    let out = editor
        .project
        .output(&surf.output)
        .ok_or_else(|| format!("No projector {}.", surf.output))?;
    let src_id = source_id.unwrap_or(&surf.source);
    let src = editor
        .project
        .source(src_id)
        .ok_or_else(|| format!("No source {src_id}."))?;
    let frame = if let Some(f) = override_frame {
        f
    } else {
        let f = editor
            .sources
            .frame(src_id)
            .ok_or_else(|| format!("No rendered frame yet for source {src_id}."))?;
        Rgba {
            width: f.width,
            height: f.height,
            data: f.rgba.clone(),
        }
    };
    let quad = match &surf.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => b.outer_quad().corners,
    };
    let scan = editor.scans.get(&surf.output);
    let features = scan.as_ref().map_or(&[][..], |s| s.features.as_slice());
    let white = scan.as_ref().map(|s| &s.white);
    Ok(ambient_lint::check(&LintInput {
        frame: &frame,
        surface_quad: quad,
        proj_size: (out.width, out.height),
        features,
        white,
        is_text_or_clock: source_is_text_or_clock(&src.kind),
    }))
}

/// Refreshes lint results for every ambient piece on the editor (silently skips surfaces whose
/// source frame has not rendered yet).
pub fn refresh_all_ambient(editor: &mut Editor) {
    let items: Vec<(String, String, String)> = editor
        .project
        .ambient
        .pieces
        .iter()
        .map(|p| (p.id.clone(), p.surface.clone(), p.source.clone()))
        .collect();
    editor.ambient_lint.clear();
    for (pid, sid, src) in items {
        if let Ok(findings) = lint_surface(editor, &sid, Some(&src), None) {
            if !findings.is_empty() {
                editor.ambient_lint.insert(pid, findings);
            }
        }
    }
}

/// Converts a slice of [`LintFinding`] into JSON objects for lab responses.
pub fn findings_json(findings: &[LintFinding]) -> Value {
    json!(findings
        .iter()
        .map(|f| json!({
            "code": f.code,
            "severity": f.severity.name(),
            "message": f.message,
            "rect_norm": f.rect_norm,
        }))
        .collect::<Vec<_>>())
}
