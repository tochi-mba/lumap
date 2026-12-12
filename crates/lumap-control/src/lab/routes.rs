//! Routing: method, path, query and body to a [`LabRequest`], with every check that needs no
//! app state. Pure, so the whole table is unit-tested without a server.

use super::{Action, LabRequest, LogLevel, Pattern, ScanImage, UiEvent, MAX_RECORD_SECONDS};
use lumap_core::params::ParamAddress;
use lumap_core::project::is_valid_id;
use serde::Deserialize;

/// A refused request: the HTTP status and a message for the client.
pub(crate) type Refusal = (u16, String);

/// Longest settle time a camera photo may ask for.
const MAX_SETTLE_MS: u64 = 10_000;
/// Most frames a camera photo may take the median of.
const MAX_FRAMES: u64 = 60;
/// What the `wait` actions of one request may add up to, well inside the 30 s reply timeout.
const MAX_WAIT_MS: u64 = 20_000;

/// Turns a request into what the app should do, or the status and message to refuse it with.
///
/// Unknown paths are `404` and a known path with the wrong method `405`. A bad query, id, value
/// or JSON body is `400` (bad JSON carries serde's message, with line and column), and so is any
/// path containing `..`. `GET /lab/ping` is not routed here: the server answers it itself, so it
/// works while the app is busy.
pub fn route(method: &str, path_and_query: &str, body: &[u8]) -> Result<LabRequest, Refusal> {
    let (path, query) = path_and_query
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
    let query = pairs(query)?;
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
    if let (Some((key, _)), false) = (query.first(), takes_query) {
        return Err((400, format!("{path} takes no query parameter `{key}`")));
    }
    endpoint.request(&query, body)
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
    ScanImage(String, ScanImage),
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
                let which = ScanImage::ALL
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

    fn request(self, query: &[(&str, &str)], body: &[u8]) -> Result<LabRequest, Refusal> {
        Ok(match self {
            Self::State => LabRequest::State,
            Self::Act => LabRequest::Act(actions(body)?),
            Self::Camera => camera(query)?,
            Self::CameraInfo => LabRequest::CameraInfo,
            Self::Cameras => LabRequest::Cameras,
            Self::Rig => LabRequest::Rig,
            Self::CameraDrift => LabRequest::CameraDrift,
            Self::Projector(id) => LabRequest::Projector { id },
            Self::Ui => LabRequest::Ui,
            Self::UiTree => LabRequest::UiTree,
            Self::UiInput => LabRequest::UiInput(
                serde_json::from_slice::<UiEvent>(body).map_err(|e| bad_json(&e))?,
            ),
            Self::Record => record(body)?,
            Self::Scan => scan(body)?,
            Self::Closeup => closeup(body)?,
            Self::ProjectorCheck => projector_check(body)?,
            Self::OutlineCheck => outline_check(body)?,
            Self::ScanImage(projector, which) => LabRequest::ScanImage { projector, which },
            Self::ScanFeatures(projector) => LabRequest::ScanFeatures { projector },
            Self::Found(projector) => LabRequest::Found { projector },
            Self::Pins(surface) => LabRequest::Pins { surface },
            Self::Realign => LabRequest::Realign,
            Self::LocateController => empty_or_object(body, LabRequest::LocateController)?,
            Self::Preview => super::preview_route::parse_preview(body)?,
            Self::Vision(name) => LabRequest::Vision { name },
            Self::VisionToProjector => vision_to_projector(body)?,
            Self::VisionSnap => vision_snap(body)?,
            Self::CompanionView => companion_view(query)?,
            Self::CompanionZones => LabRequest::CompanionZones,
            Self::CompanionEvents => companion_events(query)?,
            Self::Logs => logs(query)?,
            Self::Activity => activity(query)?,
            Self::AmbientLint => super::batch4_routes::parse_ambient_lint(query, body)?,
            Self::Lint => super::batch4_routes::parse_wall_lint(query, body)?,
            Self::GlareCheck => super::batch4_routes::parse_glare_check(body)?,
            Self::PreviewSchedule => super::batch4_routes::parse_schedule_preview(body)?,
            Self::PreviewClip => super::batch4_routes::parse_preview_clip(body)?,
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

fn camera(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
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

fn companion_view(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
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

fn companion_events(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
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

fn activity(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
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

/// Most log lines one request returns.
pub const MAX_LOG_LINES: u64 = 5000;
/// Log lines returned when the request does not say.
pub const DEFAULT_LOG_LINES: u64 = 300;

fn logs(query: &[(&str, &str)]) -> Result<LabRequest, Refusal> {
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

/// A query value with `+` and `%XX` decoded.
fn unescape(value: &str) -> String {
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
fn number(key: &str, value: &str, min: u64, max: u64) -> Result<u64, Refusal> {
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

/// A JSON array of actions, or `{"actions": [...]}`.
fn actions(body: &[u8]) -> Result<Vec<Action>, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wrapped {
        actions: Vec<Action>,
    }

    let wrapped = body.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{');
    let actions = if wrapped {
        serde_json::from_slice::<Wrapped>(body)
            .map_err(|e| bad_json(&e))?
            .actions
    } else {
        serde_json::from_slice::<Vec<Action>>(body).map_err(|e| bad_json(&e))?
    };
    check(&actions)?;
    Ok(actions)
}

/// Checks the values serde cannot: ranges, parameter addresses and the total wait.
pub(super) fn check(actions: &[Action]) -> Result<(), Refusal> {
    if actions.is_empty() {
        return Err((400, "no actions to run".into()));
    }
    let mut waited: u64 = 0;
    for (i, action) in actions.iter().enumerate() {
        if let Action::Wait { ms } = action {
            waited = waited.saturating_add(*ms);
            continue;
        }
        if let Some(problem) = check_one(action) {
            return Err((400, format!("actions[{i}]: {problem}")));
        }
    }
    if waited > MAX_WAIT_MS {
        return Err((
            400,
            format!("the waits add up to {waited} ms; keep one request to {MAX_WAIT_MS} ms and send the rest in another"),
        ));
    }
    Ok(())
}

fn check_add_surface(name: Option<&str>, corners: Option<[[f64; 2]; 4]>) -> Option<String> {
    if name.is_some_and(|n| !is_valid_id(n.trim())) {
        Some("a surface name is letters, digits, - and _ only".into())
    } else if corners.is_some_and(|c| c.iter().flatten().any(|v| !v.is_finite())) {
        Some("corners must be finite numbers".into())
    } else {
        None
    }
}

fn check_one(action: &Action) -> Option<String> {
    match action {
        Action::AddSurface { name, corners, .. } => {
            check_add_surface(name.as_deref(), *corners)
        }
        Action::RenameSurface { name, .. } if !is_valid_id(name.trim()) => {
            Some("a surface name is letters, digits, - and _ only".into())
        }
        Action::Step { step } if !(1..=4).contains(step) => {
            Some(format!("step must be 1 to 4, not {step}"))
        }
        Action::Param { address, .. } => ParamAddress::parse(address).err().map(|e| e.to_string()),
        Action::Notice { title, .. } if title.trim().is_empty() => {
            Some("a notice needs a title".into())
        }
        Action::StoreCue { fade, .. } if *fade < 0.0 => {
            Some(format!("fade must not be negative, not {fade}"))
        }
        Action::ShowPattern {
            pattern: Pattern::Checker { size: 0 },
            ..
        } => Some("checker squares must be at least 1 pixel".into()),
        Action::Ambient {
            after,
            fade,
            level,
            hour,
            sound_level,
            ..
        } => check_ambient(*after, *fade, *level, hour.flatten(), *sound_level),
        Action::AmbientPut {
            source,
            look,
            content,
            opacity,
            when,
            from,
            until,
            ..
        } => check_ambient_put(
            source.is_some(),
            look.is_some(),
            content.is_some(),
            *opacity,
            when.as_deref(),
            *from,
            *until,
        ),
        Action::Game { rumble, .. } => rumble
            .as_deref()
            .is_some_and(|s| lumap_core::haptics::RumblePulse::parse_spec(s).is_none())
            .then(|| {
                "rumble must be a preset (tap/brick/portal/door/heavy/heartbeat/max/stop) or l,r,ms[,hz]".into()
            }),
        Action::Lamp {
            mode,
            effect,
            ambient,
            brightness,
            ..
        } => check_lamp(
            mode.as_deref(),
            effect.as_deref(),
            ambient.as_deref(),
            *brightness,
        ),
        Action::Rule {
            preset: Some(p), ..
        } if lumap_core::rules::Rule::preset(p).is_none() => {
            Some(format!("unknown rule preset {p:?}"))
        }
        Action::Companion {
            mood,
            follow_camera,
            x,
            y,
            size,
            add_dead_zone,
            max_blur_px,
            vision,
            ..
        } => check_companion(&CompanionCheck {
            mood: mood.as_deref(),
            follow: follow_camera.as_deref(),
            x: *x,
            y: *y,
            size: *size,
            zone: add_dead_zone.as_ref(),
            max_blur_px: *max_blur_px,
            vision: vision.as_deref(),
        }),
        Action::SnapEdges { reach, .. } => reach
            .is_some_and(|r| !r.is_finite() || !(1.0..=24.0).contains(&r))
            .then(|| "reach is in camera pixels, 1 to 24".into()),
        other => super::batch4_routes::check_editor_ops(other),
    }
}

fn check_ambient(
    after: Option<f64>,
    fade: Option<f64>,
    level: Option<f64>,
    hour: Option<f64>,
    sound_level: Option<f64>,
) -> Option<String> {
    [
        ("after", after),
        ("fade", fade),
        ("level", level),
        ("sound_level", sound_level),
    ]
    .into_iter()
    .find(|(_, v)| v.is_some_and(|v| !v.is_finite() || v < 0.0))
    .map(|(name, _)| format!("{name} must be a number, not negative"))
    .or_else(|| {
        hour.is_some_and(|h| !(0.0..=24.0).contains(&h))
            .then(|| "hour must be 0 to 24, or null for the clock's".to_string())
    })
}

fn check_ambient_put(
    has_source: bool,
    has_look: bool,
    has_content: bool,
    opacity: Option<f64>,
    named: Option<&str>,
    from: Option<f64>,
    until: Option<f64>,
) -> Option<String> {
    let hour = |v: Option<f64>| v.is_none_or(|h| (0.0..=24.0).contains(&h));
    let given = usize::from(has_source) + usize::from(has_look) + usize::from(has_content);
    if given != 1 {
        Some("give exactly one of source, look and content".into())
    } else if opacity.is_some_and(|o| !(0.0..=1.0).contains(&o)) {
        Some("opacity must be 0 to 1".into())
    } else if named.is_some_and(|w| w != "always" && lumap_core::project::day_part(w).is_none()) {
        let names: Vec<&str> = lumap_core::project::DAY_PARTS
            .iter()
            .map(|p| p.name)
            .collect();
        Some(format!(
            "when must be always or one of {}",
            names.join(", ")
        ))
    } else if from.is_some() != until.is_some() || !hour(from) || !hour(until) {
        Some("from and until go together, each an hour 0 to 24".into())
    } else if named.is_some() && from.is_some() {
        Some("give when, or from and until, not both".into())
    } else {
        None
    }
}

fn check_lamp(
    mode: Option<&str>,
    effect: Option<&str>,
    ambient: Option<&str>,
    brightness: Option<u8>,
) -> Option<String> {
    use lumap_core::game::{AmbientLampMode, LampEffect, LampMode};
    if mode.is_some_and(|m| LampMode::parse(m).is_none()) {
        Some("lamp mode must be show, ambient, manual, or off".into())
    } else if effect.is_some_and(|e| LampEffect::parse(e).is_none()) {
        Some("lamp effect must be solid, breathe, candle, or pulse".into())
    } else if ambient.is_some_and(|a| AmbientLampMode::parse(a).is_none()) {
        Some("lamp ambient must be off, fixed, day_cycle, or light_bridge".into())
    } else if brightness.is_some_and(|b| b > 100) {
        Some("lamp brightness must be 0 to 100".into())
    } else {
        None
    }
}

struct CompanionCheck<'a> {
    mood: Option<&'a str>,
    follow: Option<&'a str>,
    x: Option<f32>,
    y: Option<f32>,
    size: Option<[f32; 2]>,
    zone: Option<&'a crate::lab::DeadZoneInput>,
    max_blur_px: Option<f32>,
    vision: Option<&'a lumap_core::companion::CompanionVisionPatch>,
}

fn check_companion(c: &CompanionCheck<'_>) -> Option<String> {
    let &CompanionCheck {
        mood,
        follow,
        x,
        y,
        size,
        zone,
        max_blur_px,
        vision,
    } = c;
    if mood.is_some_and(|m| lumap_core::companion::CompanionMood::parse(m).is_none()) {
        return Some(
            "mood must be neutral, happy, thinking, listening, speaking, alert, or sleepy".into(),
        );
    }
    if follow.is_some_and(|f| lumap_core::companion::FollowCameraMode::parse(f).is_none()) {
        return Some("follow_camera must be off, beside_user, or toward_user".into());
    }
    if x.is_some_and(|v| !v.is_finite()) || y.is_some_and(|v| !v.is_finite()) {
        return Some("companion coordinates must be finite".into());
    }
    if size.is_some_and(|s| !s[0].is_finite() || !s[1].is_finite() || s[0] <= 0.0 || s[1] <= 0.0) {
        return Some("companion size must be positive finite numbers".into());
    }
    if let Some(z) = zone {
        if z.rect.iter().any(|v| !v.is_finite()) || z.rect[2] <= 0.0 || z.rect[3] <= 0.0 {
            return Some("dead zone rect [x, y, w, h] must be finite with positive size".into());
        }
        if z.reason
            .as_deref()
            .is_some_and(|r| lumap_core::companion::DeadZoneReason::parse(r).is_none())
        {
            return Some("unknown dead zone reason".into());
        }
    }
    if max_blur_px.is_some_and(|b| !b.is_finite() || !(1.0..=64.0).contains(&b)) {
        return Some("max_blur_px must be 1 to 64".into());
    }
    if let Some(v) = vision {
        if v.width.is_some_and(|w| !(160..=1920).contains(&w))
            || v.height.is_some_and(|h| !(90..=1080).contains(&h))
        {
            return Some("companion view dimensions must be 160..=1920 by 90..=1080".into());
        }
    }
    None
}

fn record(body: &[u8]) -> Result<LabRequest, Refusal> {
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

/// `{"projector": "<id>", "box": [x, y, w, h]}`, with `"level"` and `"low"` (both or neither)
/// and `"finest"` when the caller knows better than the grey photo.
fn closeup(body: &[u8]) -> Result<LabRequest, Refusal> {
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

/// `{"projector": "<id>"}`.
fn projector_check(body: &[u8]) -> Result<LabRequest, Refusal> {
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

/// `{"projector": "<id>", "points": [[x, y], ...]}` in projector pixels, with `"step"`
/// (`either`, `darker`, `brighter`) and `"reach"` (camera pixels) when wanted.
fn outline_check(body: &[u8]) -> Result<LabRequest, Refusal> {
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

/// An empty body scans every projector; `{"projector": "<id>"}` scans one,
/// `{"careful": true}` scans carefully (slower, for daylight) whatever the room, and
/// `{"closeups": false}` leaves out the close-up checks of unsure places afterwards.
fn scan(body: &[u8]) -> Result<LabRequest, Refusal> {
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

fn empty_or_object(body: &[u8], ok: LabRequest) -> Result<LabRequest, Refusal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}

    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(ok);
    }
    let _ = serde_json::from_slice::<Empty>(body).map_err(|e| bad_json(&e))?;
    Ok(ok)
}

fn vision_to_projector(body: &[u8]) -> Result<LabRequest, Refusal> {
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

fn vision_snap(body: &[u8]) -> Result<LabRequest, Refusal> {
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
