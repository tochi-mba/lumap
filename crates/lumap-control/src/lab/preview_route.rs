//! Request parsing and base64 PNG decoding for `POST /lab/preview`.

use super::routes::Refusal;
use super::LabRequest;
use lumap_core::project::is_valid_id;
use serde::Deserialize;

/// PNG magic signature (`\x89PNG\r\n\x1a\n`).
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
/// Default settle duration (in seconds) before photographing the preview.
const DEFAULT_SECONDS: f64 = 1.2;
/// Maximum settle duration allowed by `/lab/preview`.
const MAX_SECONDS: f64 = 10.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewBody {
    projector: String,
    png: String,
    #[serde(default)]
    seconds: Option<f64>,
}

/// Parses `POST /lab/preview` body `{"projector", "png", "seconds?"}`.
pub(crate) fn parse_preview(body: &[u8]) -> Result<LabRequest, Refusal> {
    let parsed: PreviewBody =
        serde_json::from_slice(body).map_err(|e| (400, format!("bad JSON: {e}")))?;
    if !is_valid_id(&parsed.projector) {
        return Err((
            400,
            format!(
                "bad projector id {:?}: use letters, digits, `-` and `_`",
                parsed.projector
            ),
        ));
    }
    let seconds = parsed.seconds.unwrap_or(DEFAULT_SECONDS);
    if !seconds.is_finite() || !(0.0..=MAX_SECONDS).contains(&seconds) {
        return Err((
            400,
            format!("\"seconds\" must be between 0 and {MAX_SECONDS}, not {seconds}"),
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
pub(crate) fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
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
