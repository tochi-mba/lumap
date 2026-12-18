//! Request parsers for scan, recording, closeup, outline check, and glare check endpoints.

use super::{bad_json, id, Refusal};
use crate::lab::{LabRequest, MAX_RECORD_SECONDS};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GlareCheckBody {
    projector: String,
    #[serde(default)]
    white_field: bool,
}

/// Parses `POST /lab/record`.
pub(super) fn record(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        seconds: f64,
    }

    let Body { seconds } = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    if seconds <= 0.0 || seconds > MAX_RECORD_SECONDS {
        return Err((
            400,
            format!("seconds must be more than 0 and at most {MAX_RECORD_SECONDS}, not {seconds}"),
        ));
    }
    Ok(LabRequest::Record { seconds })
}

/// Parses `POST /lab/closeup`.
pub(super) fn closeup(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        projector: String,
        #[serde(rename = "box")]
        area: [u32; 4],
        #[serde(default)]
        level: Option<u8>,
        #[serde(default)]
        low: Option<u8>,
        #[serde(default)]
        finest: Option<u32>,
        #[serde(default)]
        slow: bool,
    }

    let b: Body = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    let levels = match (b.level, b.low) {
        (Some(level), Some(low)) if low < level => Some((level, low)),
        (None, None) => None,
        _ => {
            return Err((
                400,
                "give both \"level\" and \"low\" (low under level), or neither".into(),
            ))
        }
    };
    if b.finest.is_some_and(|f| f > 6) {
        return Err((400, "\"finest\" is a bit from 0 to 6".into()));
    }
    Ok(LabRequest::Closeup {
        projector: id(&b.projector, "projector")?,
        area: b.area,
        levels,
        finest: b.finest,
        slow: b.slow,
    })
}

/// Parses `POST /lab/projector_check`.
pub(super) fn projector_check(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        projector: String,
    }

    let Body { projector } = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    Ok(LabRequest::ProjectorCheck {
        projector: id(&projector, "projector")?,
    })
}

/// Parses `POST /lab/outline_check`.
pub(super) fn outline_check(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        projector: String,
        #[serde(default)]
        points: Option<Vec<[f64; 2]>>,
        #[serde(default)]
        outlines: Option<Vec<Vec<[f64; 2]>>>,
        #[serde(default)]
        step: Option<String>,
        #[serde(default)]
        reach: Option<f64>,
    }

    let b: Body = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    let step = b.step.unwrap_or_else(|| "either".into());
    if !["either", "darker", "brighter"].contains(&step.as_str()) {
        return Err((400, "\"step\" is either, darker or brighter".into()));
    }
    let (outlines, many) = match (b.points, b.outlines) {
        (Some(p), None) => (vec![p], false),
        (None, Some(o)) if (1..=64).contains(&o.len()) => (o, true),
        _ => {
            return Err((
                400,
                "give \"points\" (one outline) or \"outlines\" (1 to 64 of them)".into(),
            ))
        }
    };
    if outlines.iter().any(|p| p.len() < 3 || p.len() > 4000) {
        return Err((400, "an outline is 3 to 4000 [x, y] pairs".into()));
    }
    if b.reach.is_some_and(|r| !(1.0..=12.0).contains(&r)) {
        return Err((400, "\"reach\" is 1 to 12 camera pixels".into()));
    }
    Ok(LabRequest::OutlineCheck {
        projector: id(&b.projector, "projector")?,
        outlines,
        many,
        step,
        reach: b.reach,
    })
}

/// Parses `POST /lab/scan`.
pub(super) fn scan(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        #[serde(default)]
        projector: Option<String>,
        #[serde(default)]
        careful: bool,
        #[serde(default = "yes")]
        closeups: bool,
    }
    fn yes() -> bool {
        true
    }

    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(LabRequest::Scan {
            projector: None,
            careful: false,
            closeups: true,
        });
    }
    let Body {
        projector,
        careful,
        closeups,
    } = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    Ok(LabRequest::Scan {
        projector: projector.map(|p| id(&p, "projector")).transpose()?,
        careful,
        closeups,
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

/// Parses `POST /lab/proof` (`{"cues": "all" | "current" | [...], "surfaces"?: [...]}`).
pub(super) fn parse_proof(body: &[u8]) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct ProofBody {
        #[serde(default)]
        cues: crate::lab::ProofCues,
        #[serde(default)]
        surfaces: Vec<String>,
    }

    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(LabRequest::Proof {
            cues: crate::lab::ProofCues::All,
            surfaces: Vec::new(),
        });
    }
    let parsed: ProofBody = serde_json::from_slice(body).map_err(|e| bad_json(&e))?;
    let surfaces = parsed
        .surfaces
        .into_iter()
        .map(|s| id(&s, "surface"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(LabRequest::Proof {
        cues: parsed.cues,
        surfaces,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::route;
    use crate::lab::{LabRequest, ProofCues};

    #[test]
    fn proof_route_parses_all_current_list_and_rejects_bad_inputs() {
        assert_eq!(
            route("POST", "/lab/proof", br#"{"cues":"all"}"#).unwrap(),
            LabRequest::Proof {
                cues: ProofCues::All,
                surfaces: Vec::new(),
            }
        );
        assert_eq!(
            route("POST", "/lab/proof", b"").unwrap(),
            LabRequest::Proof {
                cues: ProofCues::All,
                surfaces: Vec::new(),
            }
        );
        assert_eq!(
            route(
                "POST",
                "/lab/proof",
                br#"{"cues":"current","surfaces":["wall-left"]}"#
            )
            .unwrap(),
            LabRequest::Proof {
                cues: ProofCues::Current,
                surfaces: vec!["wall-left".into()],
            }
        );
        assert_eq!(
            route("POST", "/lab/proof", br#"{"cues":["cue-1","Dawn"]}"#).unwrap(),
            LabRequest::Proof {
                cues: ProofCues::List(vec!["cue-1".into(), "Dawn".into()]),
                surfaces: Vec::new(),
            }
        );
        assert_eq!(
            route("POST", "/lab/proof", br#"{"cues":"bogus"}"#)
                .unwrap_err()
                .0,
            400
        );
        assert_eq!(
            route("POST", "/lab/proof", br#"{"cues":[]}"#)
                .unwrap_err()
                .0,
            400
        );
        assert_eq!(route("GET", "/lab/proof", b"").unwrap_err().0, 405);
    }
}
