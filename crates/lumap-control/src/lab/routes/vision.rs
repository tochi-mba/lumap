//! Request parsers for camera and vision projection/lint endpoints.

use super::query::decode_base64;
use super::{bad_json, id, number, Refusal};
use crate::lab::LabRequest;
use serde::Deserialize;

/// Longest settle time a camera photo may ask for.
const MAX_SETTLE_MS: u64 = 10_000;
/// Most frames a camera photo may take the median of.
const MAX_FRAMES: u64 = 60;
/// PNG magic signature (`\x89PNG\r\n\x1a\n`).
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AmbientLintBody {
    surface: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WallLintBody {
    projector: String,
    png_base64: String,
}

/// Parses `GET /lab/camera.png`.
pub(super) fn camera(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
    let (mut settle_ms, mut frames, mut target) = (None, None, None);
    for &(key, value) in query {
        match key {
            "settle_ms" => settle_ms = Some(number(key, value, 0, MAX_SETTLE_MS)?),
            "frames" => frames = Some(number(key, value, 1, MAX_FRAMES)? as u32),
            "camera" => target = Some(id(value, "camera")?),
            _ => {
                return Err((
                    400,
                    format!(
                        "unknown query parameter `{key}`; camera.png takes settle_ms, frames, and camera"
                    ),
                ))
            }
        }
    }
    Ok(LabRequest::Camera {
        settle_ms,
        frames,
        camera: target,
    })
}

/// Parses `POST /lab/vision/to_projector`.
pub(super) fn vision_to_projector(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        projector: String,
        points: Vec<[f64; 2]>,
        #[serde(default)]
        normalized: bool,
    }

    let b: Body = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    if b.points.is_empty() || b.points.len() > 4000 {
        return Err((400, "points must have 1 to 4000 [x, y] pairs".into()));
    }
    if b.points.iter().flatten().any(|v| !v.is_finite()) {
        return Err((400, "points must contain finite coordinates".into()));
    }
    Ok(LabRequest::VisionToProjector {
        projector: id(&b.projector, "projector")?,
        points: b.points,
        normalized: b.normalized,
    })
}

/// Parses `POST /lab/vision/snap`.
pub(super) fn vision_snap(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        projector: String,
        points: Vec<[f64; 2]>,
        #[serde(default)]
        reach: Option<f64>,
        #[serde(default)]
        step: Option<String>,
    }

    let b: Body = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    if b.points.len() < 3 || b.points.len() > 4000 {
        return Err((400, "points must have 3 to 4000 [x, y] pairs".into()));
    }
    if b.points.iter().flatten().any(|v| !v.is_finite()) {
        return Err((400, "points must contain finite coordinates".into()));
    }
    let step = b.step.unwrap_or_else(|| "either".into());
    if !["either", "darker", "brighter"].contains(&step.as_str()) {
        return Err((400, "\"step\" is either, darker or brighter".into()));
    }
    if b.reach
        .is_some_and(|r| !r.is_finite() || !(1.0..=64.0).contains(&r))
    {
        return Err((400, "\"reach\" is 1 to 64 pixels".into()));
    }
    Ok(LabRequest::VisionSnap {
        projector: id(&b.projector, "projector")?,
        points: b.points,
        reach: b.reach,
        step,
    })
}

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
    let png = decode_base64(&parsed.png_base64)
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
