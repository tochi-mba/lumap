//! Query parameter parsers (companion, logs, activity) and preview/base64 helpers.

use super::{bad_json, id, number, unescape, Refusal};
use crate::lab::{LabRequest, LogLevel};
use lumap_core::project::is_valid_id;
use serde::Deserialize;

/// Most log lines one request returns.
pub const MAX_LOG_LINES: u64 = 5000;
/// Log lines returned when the request does not say.
pub const DEFAULT_LOG_LINES: u64 = 300;
/// PNG magic signature (`\x89PNG\r\n\x1a\n`).
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const DEFAULT_PREVIEW_SECONDS: f64 = 1.2;
const MAX_PREVIEW_SECONDS: f64 = 10.0;

fn companion_bool(key: &str, value: &str) -> Result<bool, Refusal> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err((
            400,
            format!("{key} must be true/false or 1/0, not {value:?}"),
        )),
    }
}

/// Parses `GET /lab/companion/view.png`.
pub(super) fn companion_view(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
    use lumap_core::companion::{CompanionViewMode, CompanionVisionPatch, ZoneMaskStyle};
    let mut patch = CompanionVisionPatch::default();
    for &(key, value) in query {
        match key {
            "mode" => {
                patch.mode = Some(
                    CompanionViewMode::parse(value)
                        .ok_or_else(|| (400, format!("unknown companion view mode {value:?}")))?,
                );
            }
            "blur" => patch.simulate_blur = Some(companion_bool(key, value)?),
            "shadows" => patch.simulate_shadows = Some(companion_bool(key, value)?),
            "washout" => patch.simulate_washout = Some(companion_bool(key, value)?),
            "mask_blur" => patch.mask_blurry_zones = Some(companion_bool(key, value)?),
            "mask_shadow" => patch.mask_shadow_zones = Some(companion_bool(key, value)?),
            "mask_dead" => patch.mask_user_dead_zones = Some(companion_bool(key, value)?),
            "mask_unmapped" => patch.mask_unmapped_areas = Some(companion_bool(key, value)?),
            "mask_fill" => {
                patch.mask_fill = Some(
                    ZoneMaskStyle::parse(value)
                        .ok_or_else(|| (400, format!("unknown mask_fill {value:?}")))?,
                );
            }
            "self" => patch.include_self = Some(companion_bool(key, value)?),
            "surfaces" => patch.annotate_surfaces = Some(companion_bool(key, value)?),
            "dead" => patch.annotate_dead_zones = Some(companion_bool(key, value)?),
            "spots" => patch.annotate_safe_spots = Some(companion_bool(key, value)?),
            "w" => patch.width = Some(number(key, value, 160, 1920)? as u32),
            "h" => patch.height = Some(number(key, value, 90, 1080)? as u32),
            _ => {
                return Err((
                    400,
                    format!("unknown query parameter `{key}` on /lab/companion/view.png"),
                ))
            }
        }
    }
    Ok(LabRequest::CompanionView {
        patch: Box::new(patch),
    })
}

/// Parses `GET /lab/companion/events.json`.
pub(super) fn companion_events(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
    let mut since = 0_u64;
    for &(key, value) in query {
        match key {
            "since" => {
                since = value.parse::<u64>().map_err(|_| {
                    (
                        400,
                        format!("since must be an unsigned integer, not {value:?}"),
                    )
                })?;
            }
            _ => {
                return Err((
                    400,
                    format!("unknown query parameter `{key}` on /lab/companion/events.json"),
                ));
            }
        }
    }
    Ok(LabRequest::CompanionEvents { since })
}

/// Parses `GET /lab/activity`.
pub(super) fn activity(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
    let mut since = None;
    for &(key, value) in query {
        match key {
            "since" => {
                since = Some(value.parse::<u64>().map_err(|_| {
                    (
                        400,
                        format!("since must be an unsigned integer, not {value:?}"),
                    )
                })?);
            }
            _ => {
                return Err((
                    400,
                    format!("unknown query parameter `{key}` on /lab/activity"),
                ));
            }
        }
    }
    Ok(LabRequest::Activity { since })
}

/// Parses `GET /lab/why`.
pub(super) fn why(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
    let mut run = None;
    for &(key, value) in query {
        match key {
            "run" if !value.is_empty() => run = Some(unescape(value)),
            "run" => {
                return Err((
                    400,
                    "run must name a run, such as 20261220-032100-4711".into(),
                ))
            }
            _ => {
                return Err((
                    400,
                    format!("unknown query parameter `{key}`; why takes run"),
                ))
            }
        }
    }
    Ok(LabRequest::Why { run })
}

/// Parses `GET /lab/logs`.
pub(super) fn logs(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
    let (mut lines, mut level, mut grep) = (DEFAULT_LOG_LINES, LogLevel::Debug, None);
    for &(key, value) in query {
        match key {
            "lines" => lines = number(key, value, 1, MAX_LOG_LINES)?,
            "level" => {
                level = match value.to_ascii_lowercase().as_str() {
                    "error" => LogLevel::Error,
                    "warn" => LogLevel::Warn,
                    "info" => LogLevel::Info,
                    "debug" => LogLevel::Debug,
                    "trace" => LogLevel::Trace,
                    _ => {
                        return Err((
                            400,
                            format!(
                                "level must be error, warn, info, debug or trace, not {value:?}"
                            ),
                        ))
                    }
                }
            }
            "grep" => grep = Some(unescape(value)),
            _ => {
                return Err((
                    400,
                    format!("unknown query parameter `{key}`; logs takes lines, level and grep"),
                ))
            }
        }
    }
    Ok(LabRequest::Logs {
        lines: lines as u32,
        level,
        grep,
    })
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct LocateBody {
    #[serde(default)]
    pad: Option<String>,
}

/// Parses `POST /lab/locate_controller`'s body: nothing, or `{"pad"}`.
pub(super) fn parse_locate(body: &[u8]) -> Result<LabRequest, Refusal> {
    let parsed = if body.iter().all(u8::is_ascii_whitespace) {
        LocateBody::default()
    } else {
        serde_json::from_slice(body).map_err(|e| bad_json(&e))?
    };
    Ok(LabRequest::LocateController { pad: parsed.pad })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewBody {
    projector: String,
    png: String,
    #[serde(default)]
    seconds: Option<f64>,
}

/// Parses `POST /lab/preview` body `{"projector", "png", "seconds?"}`.
pub(super) fn parse_preview(body: &[u8]) -> Result<LabRequest, Refusal> {
    let parsed: PreviewBody = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    if !is_valid_id(&parsed.projector) {
        return Err((
            400,
            format!(
                "bad projector id {:?}: use letters, digits, `-` and `_`",
                parsed.projector
            ),
        ));
    }
    let seconds = parsed.seconds.unwrap_or(DEFAULT_PREVIEW_SECONDS);
    if !seconds.is_finite() || !(0.0..=MAX_PREVIEW_SECONDS).contains(&seconds) {
        return Err((
            400,
            format!("\"seconds\" must be between 0 and {MAX_PREVIEW_SECONDS}, not {seconds}"),
        ));
    }
    let png = decode_base64(&parsed.png).map_err(|why| (400, format!("bad base64 png: {why}")))?;
    if !png.starts_with(PNG_MAGIC) {
        return Err((400, "\"png\" does not start with a PNG header".into()));
    }
    Ok(LabRequest::Preview {
        projector: parsed.projector,
        png,
        seconds,
    })
}

/// Decodes standard RFC 4648 base64 (with optional `data:image/png;base64,` prefix and whitespace).
pub(super) fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let raw = input
        .trim()
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(input);
    let cleaned: Vec<u8> = raw.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.is_empty() {
        return Err("empty input".into());
    }
    if !cleaned.len().is_multiple_of(4) {
        return Err("base64 length must be a multiple of 4".into());
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for (idx, chunk) in cleaned.chunks_exact(4).enumerate() {
        let is_last = (idx + 1) * 4 == cleaned.len();
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c_pad = chunk[2] == b'=';
        let d_pad = chunk[3] == b'=';
        if (c_pad || d_pad) && !is_last {
            return Err("padding `=` is only allowed at the end".into());
        }
        if c_pad && !d_pad {
            return Err("invalid base64 padding".into());
        }
        let c = if c_pad { 0 } else { val(chunk[2])? };
        let d = if d_pad { 0 } else { val(chunk[3])? };
        out.push((a << 2) | (b >> 4));
        if !c_pad {
            out.push((b << 4) | (c >> 2));
        }
        if !d_pad {
            out.push((c << 6) | d);
        }
    }
    Ok(out)
}

fn val(b: u8) -> Result<u8, String> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(format!("unexpected byte `{}`", b as char)),
    }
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

/// Parses `POST /lab/preview/schedule`.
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

/// Parses `POST /lab/preview_clip`.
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
