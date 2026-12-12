//! Request parsers for Batch 4 lab routes:
//! - `POST /lab/ambient/lint`: lint a candidate frame or existing surface ambient piece.
//! - `POST /lab/glare_check`: inspect a projector for `80x80` glare, pale overdrive, and stray light.

use super::routes::{bad_json, id, Refusal};
use super::LabRequest;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AmbientLintBody {
    surface: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GlareCheckBody {
    projector: String,
    #[serde(default)]
    white_field: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchedulePreviewBody {
    projector: String,
    #[serde(default = "default_dark_hour")]
    hour: u8,
    #[serde(default = "default_true_flag")]
    lock_exposure: bool,
    #[serde(default = "default_preview_secs")]
    seconds: f64,
}

fn default_dark_hour() -> u8 {
    21
}

fn default_true_flag() -> bool {
    true
}

fn default_preview_secs() -> f64 {
    1.2
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewClipBody {
    projector: String,
    source: String,
    #[serde(default = "default_clip_secs")]
    seconds: f64,
    #[serde(default = "default_clip_frames")]
    frames: u8,
}

fn default_clip_secs() -> f64 {
    3.0
}

fn default_clip_frames() -> u8 {
    4
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WallLintBody {
    projector: String,
    png_base64: String,
}

const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Parses `POST /lab/ambient/lint`: either `?surface=<id>` + raw PNG bytes, or JSON `{"surface": "..."}`.
pub(super) fn parse_ambient_lint(
    query: &[(&str, &str)],
    body: &[u8],
) -> Result<LabRequest, Refusal> {
    if let Some((_, surf)) = query.iter().find(|(k, _)| *k == "surface") {
        if query.len() > 1 {
            return Err((
                400,
                "ambient/lint only takes query parameter `surface`".into(),
            ));
        }
        let surface = id(surf, "surface")?;
        let png = (!body.is_empty()).then(|| body.to_vec());
        return Ok(LabRequest::AmbientLint { surface, png });
    }
    if !query.is_empty() {
        return Err((
            400,
            "ambient/lint only takes query parameter `surface`".into(),
        ));
    }
    let parsed: AmbientLintBody = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    Ok(LabRequest::AmbientLint {
        surface: id(&parsed.surface, "surface")?,
        png: None,
    })
}

/// Parses `POST /lab/glare_check` (`{"projector": "...", "white_field": bool}`).
pub(super) fn parse_glare_check(body: &[u8]) -> Result<LabRequest, Refusal> {
    let parsed: GlareCheckBody = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    Ok(LabRequest::GlareCheck {
        projector: id(&parsed.projector, "projector")?,
        white_field: parsed.white_field,
    })
}

/// Parses `POST /lab/preview/schedule` (`{"projector": "...", "hour": 21, "lock_exposure": true, "seconds": 1.2}`).
pub(super) fn parse_schedule_preview(body: &[u8]) -> Result<LabRequest, Refusal> {
    let parsed: SchedulePreviewBody = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    if parsed.hour > 23 {
        return Err((400, format!("hour must be 0..=23, not {}", parsed.hour)));
    }
    if !parsed.seconds.is_finite() || !(0.1..=10.0).contains(&parsed.seconds) {
        return Err((
            400,
            format!("seconds must be 0.1..=10.0, not {}", parsed.seconds),
        ));
    }
    Ok(LabRequest::SchedulePreview {
        projector: id(&parsed.projector, "projector")?,
        hour: parsed.hour,
        lock_exposure: parsed.lock_exposure,
        seconds: parsed.seconds,
    })
}

/// Validates editor-only [`super::Action`] parameters (`Align`, `Mask`, `ScanControl`, `IllusionViewpoint`).
pub(super) fn check_editor_ops(action: &super::Action) -> Option<String> {
    use super::Action;
    match action {
        Action::Align { op, .. }
            if !matches!(
                op.as_str(),
                "flip_h"
                    | "flip_horizontal"
                    | "flip_v"
                    | "flip_vertical"
                    | "rotate"
                    | "rotate_quarter"
                    | "quarter"
                    | "fit"
                    | "fill"
                    | "fit_output"
                    | "center"
                    | "centre"
                    | "center_h"
                    | "center_v"
                    | "match_aspect"
                    | "aspect"
            ) =>
        {
            Some(format!(
                "unknown align op {op:?}: use flip_h, flip_v, rotate, fit, center, or match_aspect"
            ))
        }
        Action::Mask {
            action: mask_op,
            points,
            ..
        } => {
            if !matches!(mask_op.as_str(), "add" | "clear" | "invert") {
                return Some(format!(
                    "unknown mask action {mask_op:?}: use add, clear, or invert"
                ));
            }
            if mask_op == "add" && points.as_ref().is_some_and(|pts| pts.len() < 3) {
                return Some("mask polygon needs at least 3 points".into());
            }
            None
        }
        Action::ScanControl { verb }
            if !matches!(
                verb.as_str(),
                "start" | "cancel" | "close" | "retry" | "check_again" | "accept" | "scan_anyway"
            ) =>
        {
            Some(format!(
                "unknown scan_control verb {verb:?}: use start, cancel, close, retry, or accept"
            ))
        }
        Action::IllusionViewpoint { id, pairs, .. } => {
            if !lumap_core::project::is_valid_id(id) {
                return Some(format!(
                    "bad viewpoint id {id:?}: use letters, digits, - and _ only"
                ));
            }
            if pairs.len() < 4 {
                return Some("illusion viewpoint needs at least 4 correspondence pairs".into());
            }
            None
        }
        _ => None,
    }
}

/// Parses `POST /lab/lint`: either `?projector=<id>` + raw PNG body, or JSON `{"projector", "png_base64"}`.
pub(super) fn parse_wall_lint(query: &[(&str, &str)], body: &[u8]) -> Result<LabRequest, Refusal> {
    if let Some((_, proj)) = query.iter().find(|(k, _)| *k == "projector") {
        if query.len() > 1 {
            return Err((400, "lint only takes query parameter `projector`".into()));
        }
        let projector = id(proj, "projector")?;
        if !body.starts_with(PNG_MAGIC) {
            return Err((400, "lint body must be a raw PNG image".into()));
        }
        return Ok(LabRequest::LintFrame {
            projector,
            png: body.to_vec(),
        });
    }
    if !query.is_empty() {
        return Err((400, "lint only takes query parameter `projector`".into()));
    }
    let parsed: WallLintBody = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    let png = super::preview_route::decode_base64(&parsed.png_base64)
        .map_err(|why| (400, format!("bad base64 png_base64: {why}")))?;
    if !png.starts_with(PNG_MAGIC) {
        return Err((
            400,
            "\"png_base64\" does not start with a PNG header".into(),
        ));
    }
    Ok(LabRequest::LintFrame {
        projector: id(&parsed.projector, "projector")?,
        png,
    })
}

/// Parses `POST /lab/preview_clip` (`{"projector", "source", "seconds", "frames"}`).
pub(super) fn parse_preview_clip(body: &[u8]) -> Result<LabRequest, Refusal> {
    let parsed: PreviewClipBody = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    if !parsed.seconds.is_finite() || !(0.5..=15.0).contains(&parsed.seconds) {
        return Err((400, "seconds must be between 0.5 and 15.0".into()));
    }
    if !(3..=5).contains(&parsed.frames) {
        return Err((400, "frames must be 3, 4, or 5".into()));
    }
    Ok(LabRequest::PreviewClip {
        projector: id(&parsed.projector, "projector")?,
        source: id(&parsed.source, "source")?,
        seconds: parsed.seconds,
        frames: parsed.frames,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::route;
    use super::*;

    #[test]
    fn ambient_lint_and_glare_check_routes_parse() {
        let req = route("POST", "/lab/ambient/lint", br#"{"surface":"wall-left"}"#).unwrap();
        assert_eq!(
            req,
            LabRequest::AmbientLint {
                surface: "wall-left".into(),
                png: None,
            }
        );
        let req_png = route("POST", "/lab/ambient/lint?surface=door", b"\x89PNG").unwrap();
        assert_eq!(
            req_png,
            LabRequest::AmbientLint {
                surface: "door".into(),
                png: Some(b"\x89PNG".to_vec()),
            }
        );
        let glare = route(
            "POST",
            "/lab/glare_check",
            br#"{"projector":"left","white_field":true}"#,
        )
        .unwrap();
        assert_eq!(
            glare,
            LabRequest::GlareCheck {
                projector: "left".into(),
                white_field: true,
            }
        );

        let png = b"\x89PNG\r\n\x1a\nfake";
        let raw_lint = route("POST", "/lab/lint?projector=left", png).unwrap();
        assert_eq!(
            raw_lint,
            LabRequest::LintFrame {
                projector: "left".into(),
                png: png.to_vec(),
            }
        );
        // "iVBORw0KGgoAAAANSUhEUg==" starts with PNG_MAGIC.
        let b64_lint = route(
            "POST",
            "/lab/lint",
            br#"{"projector":"right","png_base64":"iVBORw0KGgo="}"#,
        )
        .unwrap();
        assert!(
            matches!(b64_lint, LabRequest::LintFrame { projector, .. } if projector == "right")
        );
    }

    #[test]
    fn schedule_preview_route_parses_and_validates() {
        let req = route(
            "POST",
            "/lab/preview/schedule",
            br#"{"projector":"left","hour":22,"lock_exposure":true,"seconds":1.5}"#,
        )
        .unwrap();
        assert_eq!(
            req,
            LabRequest::SchedulePreview {
                projector: "left".into(),
                hour: 22,
                lock_exposure: true,
                seconds: 1.5,
            }
        );
        let err = route(
            "POST",
            "/lab/preview/schedule",
            br#"{"projector":"left","hour":25}"#,
        )
        .unwrap_err();
        assert_eq!(err.0, 400);
    }

    #[test]
    fn preview_clip_route_parses_and_validates() {
        let req = route(
            "POST",
            "/lab/preview_clip",
            br#"{"projector":"left","source":"campfire","seconds":2.5,"frames":4}"#,
        )
        .unwrap();
        assert_eq!(
            req,
            LabRequest::PreviewClip {
                projector: "left".into(),
                source: "campfire".into(),
                seconds: 2.5,
                frames: 4,
            }
        );
        assert_eq!(
            route(
                "POST",
                "/lab/preview_clip",
                br#"{"projector":"left","source":"campfire","frames":2}"#
            )
            .unwrap_err()
            .0,
            400
        );
    }
}
