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
}
