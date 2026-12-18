//! Spatial memory pins: sticky notes, reminders, and timers anchored to mapped walls.

use crate::companion::SafeMap;
use serde::{Deserialize, Serialize};

/// Default normalised `[width, height]` footprint of a projected spatial memory pin.
pub const DEFAULT_PIN_SIZE: [f32; 2] = [0.16, 0.12];
/// Dimmed alpha/brightness multiplier when a pin is outside its wake zone.
pub const DIM_PIN_ALPHA: f32 = 0.28;
/// Full brightness multiplier when a pin is inside its wake zone (or has no zone gate).
pub const AWAKE_PIN_ALPHA: f32 = 1.0;

/// Saved collection of wall-anchored spatial memory pins.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryPinsConfig {
    /// Active or dimmed spatial pins anchored to surfaces.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<SpatialMemoryPin>,
    /// Hide spatial pins automatically when a Cue show is running.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub hide_during_show: bool,
}

fn default_true() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(v: &bool) -> bool {
    *v
}

/// One sticky note, reminder, or timer anchored to `[u, v]` on a mapped wall surface.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpatialMemoryPin {
    /// Unique pin identifier.
    pub id: String,
    /// Target surface id.
    pub surface_id: String,
    /// Normalised `[u, v]` position on the surface / projector map.
    pub anchor: [f32; 2],
    /// Optional zone id that wakes/brightens the pin when occupied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    /// Short note or reminder text.
    pub text: String,
    /// Optional timer deadline (Unix seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer_due_unix: Option<u64>,
    /// Optional recurrence label (e.g. `"daily"`, `"weekdays"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurrence: Option<String>,
    /// Creation timestamp (Unix seconds).
    #[serde(default)]
    pub created_unix: u64,
    /// Whether this pin has been dismissed/completed.
    #[serde(default)]
    pub dismissed: bool,
    /// Why `SafeMap` nudged this pin away from its originally requested spot, if it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nudged_reason: Option<String>,
    /// Original `[u, v]` before `SafeMap` nudged the pin, if nudged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nudged_from: Option<[f32; 2]>,
}

/// Named obstacle on a wall (e.g. light switch, doorknob) that pins keep clear of.
#[derive(Debug, Clone, PartialEq)]
pub struct PinObstacle {
    /// Human-readable obstacle name (`"light switch"`, `"doorknob"`).
    pub label: String,
    /// Normalised projector `[x, y]` center (`0..1`).
    pub position: [f32; 2],
    /// Keep-clear radius in normalised projector coordinates.
    pub radius: f32,
}

/// Result of snapping a spatial pin against [`SafeMap`] and wall obstacles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinSnapResult {
    /// Resulting safe `[x, y]` in normalised projector coordinates (`0..1`).
    pub position: [f32; 2],
    /// True when the requested point had to be nudged away from an obstacle/shadow/clutter.
    pub nudged: bool,
    /// Plain-English reason why the pin was nudged, when `nudged` is true.
    pub reason: Option<String>,
    /// Legibility score at `position` (`0..=1`).
    pub legibility: f32,
    /// Mapped surface id under `position`, if known.
    pub surface: Option<String>,
}

/// Snaps a requested pin projector coordinate `[x, y]` via [`SafeMap::resolve_pin`] away from
/// light switches, doorknobs, dark shadows, blur, clutter, and user dead zones.
#[must_use]
pub fn snap_pin_on_safe_map(
    map: &SafeMap,
    desired_proj: [f32; 2],
    pin_size: [f32; 2],
    target_surface: Option<&str>,
    obstacles: &[PinObstacle],
) -> PinSnapResult {
    let obs_refs: Vec<(&str, [f32; 2], f32)> = obstacles
        .iter()
        .map(|o| (o.label.as_str(), o.position, o.radius))
        .collect();
    let (position, nudged, reason) =
        map.resolve_pin(desired_proj, pin_size, target_surface, &obs_refs);
    let placed = map.resolve(position, pin_size);
    PinSnapResult {
        position,
        nudged,
        reason,
        legibility: placed.legibility,
        surface: placed.surface,
    }
}

impl MemoryPinsConfig {
    /// True when no pins are stored and default settings hold.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pins.is_empty() && self.hide_during_show
    }

    /// Generates an unused pin id derived from `hint`.
    #[must_use]
    pub fn fresh_id(&self, hint: &str) -> String {
        let mut slug = String::new();
        let mut prev_dash = true;
        for ch in hint.chars().take(48) {
            if ch.is_ascii_alphanumeric() {
                slug.push(ch.to_ascii_lowercase());
                prev_dash = false;
                if slug.len() >= 24 {
                    break;
                }
            } else if !prev_dash {
                slug.push('-');
                prev_dash = true;
            }
        }
        let base = slug.trim_matches('-');
        let base = if base.is_empty() { "pin" } else { base };
        if !self.pins.iter().any(|p| p.id == base) {
            return base.to_string();
        }
        for i in 2..=self.pins.len() + 3 {
            let candidate = format!("{base}-{i}");
            if !self.pins.iter().any(|p| p.id == candidate) {
                return candidate;
            }
        }
        format!("{base}-new")
    }

    /// Finds a pin by id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&SpatialMemoryPin> {
        self.pins.iter().find(|p| p.id == id)
    }

    /// Finds a mutable pin by id.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut SpatialMemoryPin> {
        self.pins.iter_mut().find(|p| p.id == id)
    }
}

impl SpatialMemoryPin {
    /// True when this pin's wake zone is currently active (or when it has no zone gate).
    #[must_use]
    pub fn is_zone_active(&self, active_zones: &[String]) -> bool {
        let Some(zone) = self
            .zone
            .as_deref()
            .map(str::trim)
            .filter(|z| !z.is_empty())
        else {
            return true;
        };
        active_zones
            .iter()
            .any(|az| az.trim().eq_ignore_ascii_case(zone))
    }

    /// Visual brightness multiplier (`0.0` hidden, `0.28` dimmed outside zone, `1.0` awake).
    #[must_use]
    pub fn brightness(
        &self,
        active_zones: &[String],
        hide_during_show: bool,
        show_running: bool,
    ) -> f32 {
        if self.dismissed || (hide_during_show && show_running) {
            return 0.0;
        }
        if self.is_zone_active(active_zones) {
            AWAKE_PIN_ALPHA
        } else {
            DIM_PIN_ALPHA
        }
    }

    /// Signed seconds remaining until `timer_due_unix`, if a timer is set.
    #[must_use]
    pub fn remaining_secs(&self, now_unix: u64) -> Option<i64> {
        let due = self.timer_due_unix?;
        let d = i64::try_from(due).unwrap_or(i64::MAX);
        let n = i64::try_from(now_unix).unwrap_or(i64::MAX);
        Some(d.saturating_sub(n))
    }

    /// Compact human-readable countdown badge text (e.g. `"5m 12s"`, `"Due now"`).
    #[must_use]
    pub fn format_countdown(&self, now_unix: u64) -> Option<String> {
        let rem = self.remaining_secs(now_unix)?;
        if rem <= 0 {
            return Some("Due now".into());
        }
        let secs = rem as u64;
        let hours = secs / 3600;
        let mins = (secs % 3600) / 60;
        let s = secs % 60;
        if hours > 0 {
            Some(format!("{hours}h {mins:02}m"))
        } else if mins > 0 {
            Some(format!("{mins}m {s:02}s"))
        } else {
            Some(format!("{s}s"))
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::companion::CompanionConfig;
    use crate::project::{demo_project, Project};

    #[test]
    fn lumap_toml_round_trips_memory_pins_with_serde_default() {
        let mut p = demo_project();
        p.memory_pins.pins.push(SpatialMemoryPin {
            id: "grab-keys".into(),
            surface_id: "wall-left".into(),
            anchor: [0.22, 0.48],
            zone: Some("entryway".into()),
            text: "Grab keys / umbrella".into(),
            timer_due_unix: Some(1_800_000_000),
            recurrence: Some("daily".into()),
            created_unix: 1_799_999_000,
            dismissed: false,
            nudged_reason: Some("light switch".into()),
            nudged_from: Some([0.20, 0.50]),
        });
        let toml_text = p.to_toml().unwrap();
        let back = Project::from_toml(&toml_text).unwrap();
        assert_eq!(back.memory_pins, p.memory_pins);

        // Older/minimal TOML with missing optional fields deserializes via #[serde(default)].
        let minimal = r#"
schema_version = 2
[[memory_pins.pins]]
id = "note-1"
surface_id = "wall-left"
anchor = [0.5, 0.5]
text = "Water plants"
"#;
        let parsed = Project::from_toml(minimal).unwrap();
        assert!(parsed.memory_pins.hide_during_show);
        assert_eq!(parsed.memory_pins.pins.len(), 1);
        assert!(!parsed.memory_pins.pins[0].dismissed);
        assert_eq!(parsed.memory_pins.pins[0].nudged_reason, None);
    }

    #[test]
    fn safemap_nudges_pin_away_from_obstacle_and_light_switch_onto_readable_spot() {
        let cfg = CompanionConfig {
            auto_avoid_shadows: true,
            min_light: 0.4,
            stay_on_mapped_surfaces: true,
            ..Default::default()
        };
        let surfaces = vec![("wall-left".into(), [0.0, 0.0, 1.0, 1.0])];
        // Left half shadowed, right half well-lit.
        let light = vec![0.1, 0.1, 1.0, 1.0, 0.1, 0.1, 1.0, 1.0];
        let map = SafeMap::build(&cfg, &surfaces, None, Some((4, 2, &light)));

        let snapped =
            snap_pin_on_safe_map(&map, [0.25, 0.50], DEFAULT_PIN_SIZE, Some("wall-left"), &[]);
        assert!(snapped.nudged);
        assert!(snapped.position[0] > 0.50, "{snapped:?}");
        assert!(snapped.reason.is_some());

        // Also nudges away from a named wall obstacle ("light switch").
        let clear_map = SafeMap::build(&cfg, &surfaces, None, None);
        let obs = [PinObstacle {
            label: "light switch".into(),
            position: [0.50, 0.50],
            radius: 0.08,
        }];
        let near_switch = snap_pin_on_safe_map(
            &clear_map,
            [0.50, 0.50],
            DEFAULT_PIN_SIZE,
            Some("wall-left"),
            &obs,
        );
        assert!(near_switch.nudged);
        assert_eq!(near_switch.reason.as_deref(), Some("light switch"));
        assert!((near_switch.position[0] - 0.50).hypot(near_switch.position[1] - 0.50) >= 0.08);
    }

    #[test]
    fn pin_stays_dim_outside_zone_and_brightens_on_zone_entry() {
        let pin = SpatialMemoryPin {
            id: "keys".into(),
            surface_id: "wall-left".into(),
            anchor: [0.3, 0.5],
            zone: Some("front-door".into()),
            text: "Grab keys".into(),
            ..Default::default()
        };
        assert!(!pin.is_zone_active(&[]));
        assert!((pin.brightness(&[], true, false) - DIM_PIN_ALPHA).abs() < 1e-6);

        let zones = vec!["front-door".to_string()];
        assert!(pin.is_zone_active(&zones));
        assert!((pin.brightness(&zones, true, false) - AWAKE_PIN_ALPHA).abs() < 1e-6);

        // Hidden during running show when hide_during_show is enabled.
        assert!(pin.brightness(&zones, true, true).abs() < 1e-6);
        assert!((pin.brightness(&zones, false, true) - AWAKE_PIN_ALPHA).abs() < 1e-6);
    }
}
