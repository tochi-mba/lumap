//! Action parsing and validation for `POST /lab/act`.

use super::{bad_json, Refusal};
use crate::lab::{Action, BuiltinGame, DeadZoneInput, Pattern};
use lumap_core::arcade::GameKind;
use lumap_core::params::ParamAddress;
use lumap_core::project::is_valid_id;
use serde::Deserialize;

/// What the `wait` actions of one request may add up to, well inside the 30 s reply timeout.
const MAX_WAIT_MS: u64 = 20_000;

/// A JSON array of actions, or `{"actions": [...]}`.
pub(super) fn actions(body: &[u8]) -> Result<Vec<Action>, Refusal> {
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
pub(in crate::lab) fn check(actions: &[Action]) -> Result<(), Refusal> {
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
        Action::AddSurface { name, corners, .. } => check_add_surface(name.as_deref(), *corners),
        Action::RenameSurface { name, .. } if !is_valid_id(name.trim()) => {
            Some("a surface name is letters, digits, - and _ only".into())
        }
        Action::Step { step } if !(1..=5).contains(step) => {
            Some(format!("step must be 1 to 5, not {step}"))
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
        Action::Game {
            builtin, rumble, ..
        } => check_game(builtin.as_ref(), rumble.as_deref()),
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
        other => check_editor_ops(other),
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

fn check_game(builtin: Option<&BuiltinGame>, rumble: Option<&str>) -> Option<String> {
    if let Some(BuiltinGame::Named(game)) = builtin {
        if GameKind::parse(game).is_none() {
            let names: Vec<&str> = GameKind::ALL.into_iter().map(GameKind::title).collect();
            return Some(format!("unknown game {game:?}: use {}", names.join(", ")));
        }
    }
    rumble
        .is_some_and(|s| lumap_core::haptics::RumblePulse::parse_spec(s).is_none())
        .then(|| {
            "rumble must be a preset (tap/brick/portal/door/heavy/heartbeat/max/stop) or l,r,ms[,hz]".into()
        })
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
    zone: Option<&'a DeadZoneInput>,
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

fn check_editor_ops(action: &Action) -> Option<String> {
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
            if !is_valid_id(id) {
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
