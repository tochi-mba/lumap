//! Lab HTTP routing, query parameter parsing, and dispatch table split cleanly by domain.

mod actions;
mod query;
mod scan;
mod vision;

#[cfg(test)]
pub(super) use actions::check;

use super::LabRequest;
use lumap_core::project::is_valid_id;

/// A refused request: the HTTP status and a message for the client.
pub(crate) type Refusal = (u16, String);

/// Turns a request into what the app should do, or the status and message to refuse it with.
///
/// Unknown paths are `404` and a known path with the wrong method `405`. A bad query, id, value
/// or JSON body is `400` (bad JSON carries serde's message, with line and column), and so is any
/// path containing `..`. `GET /lab/ping` is not routed here: the server answers it itself, so it
/// works while the app is busy.
pub fn route(method: &str, path_and_query: &str, body: &[u8]) -> Result<LabRequest, Refusal> {
    let (path, query_raw) = path_and_query
        .split_once('?')
        .unwrap_or((path_and_query, ""));
    if path.contains("..") {
        return Err((400, format!("paths may not contain `..`: {path}")));
    }
    let endpoint = Endpoint::parse(path)?;
    let want = endpoint.method();
    if method != want {
        return Err((405, format!("{path} answers {want}, not {method}")));
    }
    let parsed_query = pairs(query_raw)?;
    let takes_query = matches!(
        endpoint,
        Endpoint::Camera
            | Endpoint::Logs
            | Endpoint::Activity
            | Endpoint::CompanionView
            | Endpoint::CompanionEvents
            | Endpoint::AmbientLint
            | Endpoint::Lint
    );
    if let (Some((key, _)), false) = (parsed_query.first(), takes_query) {
        return Err((400, format!("{path} takes no query parameter `{key}`")));
    }
    endpoint.request(&parsed_query, body)
}

/// What the server does with an authorised request.
#[derive(Debug, PartialEq)]
pub(crate) enum Dispatch {
    /// `GET /lab/ping`: the server answers it without the app.
    Ping,
    /// Everything else goes to the app.
    App(LabRequest),
}

/// [`route`], plus `GET /lab/ping`.
pub(crate) fn dispatch(
    method: &str,
    path_and_query: &str,
    body: &[u8],
) -> Result<Dispatch, Refusal> {
    match (method, path_and_query.split('?').next().unwrap_or_default()) {
        ("GET", "/lab/ping") => Ok(Dispatch::Ping),
        (_, "/lab/ping") => Err((405, format!("/lab/ping answers GET, not {method}"))),
        _ => route(method, path_and_query, body).map(Dispatch::App),
    }
}

/// A known path, before its method, query and body are checked.
enum Endpoint {
    State,
    Act,
    Camera,
    CameraInfo,
    Cameras,
    Rig,
    CameraDrift,
    Projector(String),
    Ui,
    UiTree,
    UiInput,
    Record,
    Scan,
    Closeup,
    ProjectorCheck,
    OutlineCheck,
    ScanImage(String, super::ScanImage),
    ScanFeatures(String),
    Found(String),
    Pins(String),
    Realign,
    LocateController,
    Preview,
    Vision(String),
    VisionToProjector,
    VisionSnap,
    CompanionView,
    CompanionZones,
    CompanionEvents,
    Logs,
    Activity,
    AmbientLint,
    Lint,
    GlareCheck,
    PreviewSchedule,
    PreviewClip,
}

impl Endpoint {
    fn parse(path: &str) -> Result<Self, Refusal> {
        let segments: Vec<&str> = path.split('/').collect();
        Ok(match segments.as_slice() {
            ["", "lab", "state"] => Self::State,
            ["", "lab", "act"] => Self::Act,
            ["", "lab", "camera.png"] => Self::Camera,
            ["", "lab", "camera.json"] => Self::CameraInfo,
            ["", "lab", "cameras.json"] => Self::Cameras,
            ["", "lab", "rig"] => Self::Rig,
            ["", "lab", "camera", "drift"] => Self::CameraDrift,
            ["", "lab", "projector", file] => Self::Projector(id(png(file, path)?, "projector")?),
            ["", "lab", "ui.png"] => Self::Ui,
            ["", "lab", "ui", "tree"] => Self::UiTree,
            ["", "lab", "ui"] => Self::UiInput,
            ["", "lab", "record"] => Self::Record,
            ["", "lab", "scan"] => Self::Scan,
            ["", "lab", "closeup"] => Self::Closeup,
            ["", "lab", "projector_check"] => Self::ProjectorCheck,
            ["", "lab", "outline_check"] => Self::OutlineCheck,
            ["", "lab", "scan", projector, "features.json"] => {
                Self::ScanFeatures(id(projector, "projector")?)
            }
            ["", "lab", "scan", projector, file] => {
                let name = png(file, path)?;
                let which = super::ScanImage::ALL
                    .into_iter()
                    .find(|which| which.name() == name)
                    .ok_or_else(|| not_found(path))?;
                Self::ScanImage(id(projector, "projector")?, which)
            }
            ["", "lab", "found", projector] => Self::Found(id(projector, "projector")?),
            ["", "lab", "surface", surface, "pins"] => Self::Pins(id(surface, "surface")?),
            ["", "lab", "realign"] => Self::Realign,
            ["", "lab", "locate_controller"] => Self::LocateController,
            ["", "lab", "preview"] => Self::Preview,
            ["", "lab", "vision", "to_projector"] => Self::VisionToProjector,
            ["", "lab", "vision", "snap"] => Self::VisionSnap,
            ["", "lab", "vision", file] => Self::Vision(id(png(file, path)?, "vision image")?),
            ["", "lab", "companion", "view.png"] => Self::CompanionView,
            ["", "lab", "companion", "zones.json"] => Self::CompanionZones,
            ["", "lab", "companion", "events.json"] => Self::CompanionEvents,
            ["", "lab", "logs"] => Self::Logs,
            ["", "lab", "activity"] => Self::Activity,
            ["", "lab", "ambient", "lint"] => Self::AmbientLint,
            ["", "lab", "lint"] => Self::Lint,
            ["", "lab", "glare_check"] => Self::GlareCheck,
            ["", "lab", "preview", "schedule"] => Self::PreviewSchedule,
            ["", "lab", "preview_clip"] => Self::PreviewClip,
            _ => return Err(not_found(path)),
        })
    }

    fn method(&self) -> &'static str {
        match self {
            Self::Act
            | Self::UiInput
            | Self::Record
            | Self::Scan
            | Self::Closeup
            | Self::ProjectorCheck
            | Self::OutlineCheck
            | Self::Realign
            | Self::LocateController
            | Self::Preview
            | Self::VisionToProjector
            | Self::VisionSnap
            | Self::AmbientLint
            | Self::Lint
            | Self::GlareCheck
            | Self::PreviewSchedule
            | Self::PreviewClip => "POST",
            _ => "GET",
        }
    }

    fn request(self, q: &[(&str, &str)], body: &[u8]) -> Result<LabRequest, Refusal> {
        Ok(match self {
            Self::State => LabRequest::State,
            Self::Act => LabRequest::Act(actions::actions(body)?),
            Self::Camera => vision::camera(q)?,
            Self::CameraInfo => LabRequest::CameraInfo,
            Self::Cameras => LabRequest::Cameras,
            Self::Rig => LabRequest::Rig,
            Self::CameraDrift => LabRequest::CameraDrift,
            Self::Projector(id) => LabRequest::Projector { id },
            Self::Ui => LabRequest::Ui,
            Self::UiTree => LabRequest::UiTree,
            Self::UiInput => LabRequest::UiInput(
                serde_json::from_slice::<super::UiEvent>(body).map_err(|e| bad_json(&e))?,
            ),
            Self::Record => scan::record(body)?,
            Self::Scan => scan::scan(body)?,
            Self::Closeup => scan::closeup(body)?,
            Self::ProjectorCheck => scan::projector_check(body)?,
            Self::OutlineCheck => scan::outline_check(body)?,
            Self::ScanImage(projector, which) => LabRequest::ScanImage { projector, which },
            Self::ScanFeatures(projector) => LabRequest::ScanFeatures { projector },
            Self::Found(projector) => LabRequest::Found { projector },
            Self::Pins(surface) => LabRequest::Pins { surface },
            Self::Realign => LabRequest::Realign,
            Self::LocateController => empty_or_object(body, LabRequest::LocateController)?,
            Self::Preview => query::parse_preview(body)?,
            Self::Vision(name) => LabRequest::Vision { name },
            Self::VisionToProjector => vision::vision_to_projector(body)?,
            Self::VisionSnap => vision::vision_snap(body)?,
            Self::CompanionView => query::companion_view(q)?,
            Self::CompanionZones => LabRequest::CompanionZones,
            Self::CompanionEvents => query::companion_events(q)?,
            Self::Logs => query::logs(q)?,
            Self::Activity => query::activity(q)?,
            Self::AmbientLint => vision::parse_ambient_lint(q, body)?,
            Self::Lint => vision::parse_wall_lint(q, body)?,
            Self::GlareCheck => scan::parse_glare_check(body)?,
            Self::PreviewSchedule => query::parse_schedule_preview(body)?,
            Self::PreviewClip => query::parse_preview_clip(body)?,
        })
    }
}

fn not_found(path: &str) -> Refusal {
    (404, format!("no lab endpoint {path}"))
}

pub(super) fn bad_json(error: &serde_json::Error) -> Refusal {
    (400, format!("bad JSON: {error}"))
}

/// The name of a `<name>.png` path segment.
fn png<'a>(file: &'a str, path: &str) -> Result<&'a str, Refusal> {
    file.strip_suffix(".png").ok_or_else(|| not_found(path))
}

/// An id that is safe in parameter addresses and file names.
pub(super) fn id(text: &str, what: &str) -> Result<String, Refusal> {
    if is_valid_id(text) {
        Ok(text.to_owned())
    } else {
        Err((
            400,
            format!("bad {what} id {text:?}: use letters, digits, `-` and `_`"),
        ))
    }
}

/// `a=1&b=2` as pairs.
fn pairs(query: &str) -> Result<Vec<(&str, &str)>, Refusal> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            pair.split_once('=')
                .ok_or_else(|| (400, format!("query parameter `{pair}` has no value")))
        })
        .collect()
}

/// A query value with `+` and `%XX` decoded.
pub(super) fn unescape(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A whole number from `min` to `max`.
pub(super) fn number(key: &str, value: &str, min: u64, max: u64) -> Result<u64, Refusal> {
    value
        .parse::<u64>()
        .ok()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| {
            (
                400,
                format!("{key} must be a whole number from {min} to {max}, not {value:?}"),
            )
        })
}

fn empty_or_object(body: &[u8], ok: LabRequest) -> Result<LabRequest, Refusal> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}

    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(ok);
    }
    let _ = serde_json::from_slice::<Empty>(body).map_err(|e| bad_json(&e))?;
    Ok(ok)
}
