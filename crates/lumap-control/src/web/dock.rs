//! Pure `#000000` OLED Bedside Nightstand Dock routes, HTML shell, and state types.

use super::RemoteState;
use serde::{Deserialize, Serialize};

/// Embedded Nightstand Dock extension script, served at `/remote-dock.js`.
pub const PAGE_DOCK_JS: &str = include_str!("../../assets/remote-dock.js");

/// Minimal HTML shell served at `/dock` (zero inline JS/CSS; loads external assets only).
pub const PAGE_DOCK_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="referrer" content="same-origin">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="theme-color" content="#000000">
<meta name="mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black">
<title>lumap bedside screen</title>
<link rel="stylesheet" href="/remote.css">
</head>
<body class="oled-dock-body" data-mode="nightstand-dock">
<main id="nightstand-dock-root" aria-label="Bedside screen"></main>
<script src="/remote.js"></script>
<script src="/remote-dock.js"></script>
</body>
</html>
"##;

/// Live Nightstand Dock snapshot published at `GET /api/dock` and in `RemoteState`.
#[allow(clippy::struct_excessive_bools)] // Flat JSON wire DTO matching remote-dock.js
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockState {
    /// OLED dimmer (`0.05..=1.0`).
    pub oled_dimmer: f32,
    /// Require hold or double-tap on Blackout to prevent accidental half-asleep taps.
    pub accidental_tap_guard: bool,
    /// True when Evening Wind-Down is active.
    pub wind_down: bool,
    /// True when it is on and waits for a show to end.
    #[serde(default)]
    pub wind_down_waiting: bool,
    /// True while a show plays (live, or rehearsed while editing), where no Path Light shows.
    #[serde(default)]
    pub live_show: bool,
    /// True when room audio and companion voice are muted.
    pub muted: bool,
    /// True when the 60-second Path Light is currently lit.
    pub path_light_active: bool,
    /// Remaining Path Light seconds (`0.0` when off).
    pub path_light_remaining_secs: f64,
    /// True when global projector blackout is active.
    pub blackout: bool,
    /// True when Last Light morning Sunrise Wake is enabled.
    pub sunrise_wake_enabled: bool,
    /// Sunrise Wake formatted time (`HH:MM`).
    pub sunrise_wake_time: String,
    /// Sunrise Wake decimal hour (`0.0..24.0`).
    pub sunrise_wake_hour: f64,
    /// True when a visible Last Light piece is on a wall and can run morning Sunrise Wake.
    #[serde(default)]
    pub sunrise_wake_available: bool,
}

impl Default for DockState {
    fn default() -> Self {
        Self {
            oled_dimmer: 0.35,
            accidental_tap_guard: true,
            wind_down: false,
            wind_down_waiting: false,
            live_show: false,
            muted: false,
            path_light_active: false,
            path_light_remaining_secs: 0.0,
            blackout: false,
            sunrise_wake_enabled: false,
            sunrise_wake_time: "07:00".to_string(),
            sunrise_wake_hour: 7.0,
            sunrise_wake_available: false,
        }
    }
}

/// Validated Nightstand Dock commands produced by `/api/dock/*` routes.
#[derive(Debug, Clone, PartialEq)]
pub enum DockAction {
    /// Toggle Evening Wind-Down.
    WindDown(bool),
    /// Toggle Mute Room (ambient audio + chimes + companion voice).
    MuteRoom(bool),
    /// Trigger 60-second low-luminance Path Light (`<= 0.12` luminance, warm amber).
    PathLight {
        /// Duration in seconds (default `60`).
        duration_secs: f64,
        /// Target floor/doorframe surfaces (empty = room default).
        surfaces: Vec<String>,
    },
    /// Toggle global projector Blackout.
    Blackout(bool),
    /// Update OLED dimmer level (`0.05..=1.0`).
    Dimmer(f32),
    /// Update Blackout accidental-tap guard setting.
    TapGuard(bool),
    /// Update Last Light Sunrise Wake time (`enabled`, `hour`, `minute`).
    SunriseWake {
        /// Whether morning Sunrise Wake is enabled.
        enabled: bool,
        /// Hour (`0..=23`).
        hour: u8,
        /// Minute (`0..=59`).
        minute: u8,
    },
}

#[derive(Debug, Deserialize)]
struct EnabledBody {
    #[serde(default)]
    enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct PathLightBody {
    #[serde(default)]
    duration_secs: Option<f64>,
    #[serde(default)]
    surfaces: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct DimmerBody {
    oled_dimmer: f32,
}

#[derive(Debug, Deserialize)]
struct SunriseBody {
    enabled: bool,
    #[serde(default = "default_seven")]
    hour: u8,
    #[serde(default)]
    minute: u8,
}

fn default_seven() -> u8 {
    7
}

/// Builds a [`DockState`] fallback directly from [`RemoteState`] when no dedicated snapshot is set.
#[must_use]
pub fn dock_state_from_remote(state: &RemoteState) -> DockState {
    if let Some(d) = &state.dock {
        return d.clone();
    }
    let blackout = state
        .params
        .get("/show/blackout")
        .and_then(lumap_core::params::ParamValue::as_bool)
        .unwrap_or(false);
    let (wind_down, muted) = state
        .ambient
        .as_ref()
        .map_or((false, false), |a| (a.night_active, !a.sound));
    DockState {
        wind_down,
        muted,
        blackout,
        ..DockState::default()
    }
}

/// Routes Nightstand Dock GET/POST requests. Returns `None` for non-dock paths.
#[must_use]
pub fn parse_dock_route(
    method: &str,
    path: &str,
    body: &str,
    state: &RemoteState,
) -> Option<(u16, &'static str, String, Vec<DockAction>)> {
    let dock = dock_state_from_remote(state);
    match (method, path) {
        ("GET", "/dock") => Some((
            200,
            "text/html; charset=utf-8",
            PAGE_DOCK_HTML.to_string(),
            Vec::new(),
        )),
        ("GET", "/remote-dock.js") => Some((
            200,
            "text/javascript; charset=utf-8",
            PAGE_DOCK_JS.to_string(),
            Vec::new(),
        )),
        ("GET", "/api/dock") => {
            let json = serde_json::to_string(&dock).unwrap_or_else(|_| "{}".to_string());
            Some((200, "application/json", json, Vec::new()))
        }
        ("POST", "/api/dock/wind_down") => {
            let parsed = parse_json_or_empty::<EnabledBody>(body);
            Some(match parsed {
                Ok(b) => ok_action(DockAction::WindDown(b.enabled.unwrap_or(!dock.wind_down))),
                Err(e) => bad_json(&e),
            })
        }
        ("POST", "/api/dock/mute_room") => {
            let parsed = parse_json_or_empty::<EnabledBody>(body);
            Some(match parsed {
                Ok(b) => ok_action(DockAction::MuteRoom(b.enabled.unwrap_or(!dock.muted))),
                Err(e) => bad_json(&e),
            })
        }
        ("POST", "/api/dock/path_light") => {
            let parsed = parse_json_or_empty::<PathLightBody>(body);
            Some(match parsed {
                Ok(b) => {
                    let dur = b
                        .duration_secs
                        .filter(|d| d.is_finite())
                        .unwrap_or(60.0)
                        .clamp(5.0, 600.0);
                    ok_action(DockAction::PathLight {
                        duration_secs: dur,
                        surfaces: b.surfaces,
                    })
                }
                Err(e) => bad_json(&e),
            })
        }
        ("POST", "/api/dock/blackout") => {
            let parsed = parse_json_or_empty::<EnabledBody>(body);
            Some(match parsed {
                Ok(b) => ok_action(DockAction::Blackout(b.enabled.unwrap_or(!dock.blackout))),
                Err(e) => bad_json(&e),
            })
        }
        ("POST", "/api/dock/dimmer") => Some(match serde_json::from_str::<DimmerBody>(body) {
            Ok(b) if b.oled_dimmer.is_finite() => {
                ok_action(DockAction::Dimmer(b.oled_dimmer.clamp(0.05, 1.0)))
            }
            Ok(_) => bad_json("oled_dimmer must be finite"),
            Err(e) => bad_json(&e.to_string()),
        }),
        ("POST", "/api/dock/tap_guard") => Some(match serde_json::from_str::<EnabledBody>(body) {
            Ok(b) => ok_action(DockAction::TapGuard(
                b.enabled.unwrap_or(!dock.accidental_tap_guard),
            )),
            Err(e) => bad_json(&e.to_string()),
        }),
        ("POST", "/api/dock/sunrise") => Some(match serde_json::from_str::<SunriseBody>(body) {
            Ok(b) => ok_action(DockAction::SunriseWake {
                enabled: b.enabled,
                hour: b.hour.min(23),
                minute: b.minute.min(59),
            }),
            Err(e) => bad_json(&e.to_string()),
        }),
        _ => None,
    }
}

fn parse_json_or_empty<T: serde::de::DeserializeOwned>(body: &str) -> Result<T, String> {
    let raw = if body.trim().is_empty() { "{}" } else { body };
    serde_json::from_str(raw).map_err(|e| e.to_string())
}

fn ok_action(action: DockAction) -> (u16, &'static str, String, Vec<DockAction>) {
    (
        200,
        "application/json",
        "{\"ok\":true}".into(),
        vec![action],
    )
}

fn bad_json(err: &str) -> (u16, &'static str, String, Vec<DockAction>) {
    (
        400,
        "application/json",
        format!("{{\"error\":{err:?}}}"),
        Vec::new(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn dock_html_has_no_inline_script_or_style_and_routes_actions() {
        assert!(!PAGE_DOCK_HTML.contains("<style"));
        assert!(!PAGE_DOCK_HTML.contains("onclick="));
        assert!(PAGE_DOCK_HTML.contains("/remote-dock.js"));

        let st = RemoteState::default();
        let (status, mime, html, _) = parse_dock_route("GET", "/dock", "", &st).unwrap();
        assert_eq!(status, 200);
        assert!(mime.contains("text/html"));
        assert!(html.contains("#000000"));

        let (status, _, _, acts) =
            parse_dock_route("POST", "/api/dock/path_light", "", &st).unwrap();
        assert_eq!(status, 200);
        assert_eq!(
            acts,
            vec![DockAction::PathLight {
                duration_secs: 60.0,
                surfaces: Vec::new()
            }]
        );

        let (status, _, _, acts) = parse_dock_route(
            "POST",
            "/api/dock/sunrise",
            r#"{"enabled":true,"hour":6,"minute":45}"#,
            &st,
        )
        .unwrap();
        assert_eq!(status, 200);
        assert_eq!(
            acts,
            vec![DockAction::SunriseWake {
                enabled: true,
                hour: 6,
                minute: 45
            }]
        );

        let (bad_status, _, _, bad_acts) =
            parse_dock_route("POST", "/api/dock/dimmer", "{bad", &st).unwrap();
        assert_eq!(bad_status, 400);
        assert!(bad_acts.is_empty());
    }
}
