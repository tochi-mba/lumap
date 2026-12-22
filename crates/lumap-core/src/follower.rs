//! Named logical follower slots and per-zone surface layout overrides.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Minimum recommended crossfade duration when a follower switches surfaces (ms).
pub const MIN_TRANSITION_MS: u32 = 300;
/// Default smooth crossfade duration when a follower switches surfaces (ms).
pub const DEFAULT_TRANSITION_MS: u32 = 400;
/// Maximum recommended crossfade duration when a follower switches surfaces (ms).
pub const MAX_TRANSITION_MS: u32 = 500;
/// The wait a show file holds when it names none (ms). Nothing waits by it: see
/// [`FollowerConfig::dwell_ms`].
pub const DEFAULT_DWELL_MS: u32 = 500;
/// Default distance hysteresis margin before a follower switches walls (`0.0..=0.5`).
pub const DEFAULT_HYSTERESIS: f32 = 0.15;

/// Built-in room zone presets for quick follower overrides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZonePreset {
    /// Multi-screen workstation layout at the desk.
    Desk,
    /// Single bright wall view while cooking or eating.
    Kitchen,
    /// Pinned foot-of-bed wall while resting.
    Bed,
}

impl ZonePreset {
    /// All built-in presets in display order.
    pub const ALL: [Self; 3] = [Self::Desk, Self::Kitchen, Self::Bed];

    /// Default camera zone id for this preset.
    #[must_use]
    pub const fn zone_id(self) -> &'static str {
        match self {
            Self::Desk => "desk",
            Self::Kitchen => "kitchen",
            Self::Bed => "bed",
        }
    }

    /// Plain-English label for UI buttons.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Desk => "Desk",
            Self::Kitchen => "Kitchen",
            Self::Bed => "Bed",
        }
    }

    /// Tooltip explaining what entering this zone preset does.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Desk => "Snaps the main screen to your desk wall and wakes extra desk screens.",
            Self::Kitchen => "Moves your active screen to the kitchen wall while you are there.",
            Self::Bed => "Pins your screen to the bed wall so rolling over never moves it.",
        }
    }
}

/// Global follower configuration and named follower slots saved in `.lumap.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FollowerConfig {
    /// Named follower slots (e.g. `primary`, `companion`, user slots).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<FollowerSlot>,
    /// Per-zone explicit follower surface pins and extra zone-only surfaces.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zone_overrides: Vec<ZoneOverride>,
    /// Smooth crossfade duration across surfaces (`300..=500` ms range).
    #[serde(
        default = "default_transition_ms",
        skip_serializing_if = "is_default_transition"
    )]
    pub transition_ms: u32,
    /// A wait in milliseconds before switching, which older shows may hold. Nothing reads it and no
    /// control sets it; it is kept so that those shows open, and save, without a word about it.
    #[serde(default = "default_dwell_ms", skip_serializing_if = "is_default_dwell")]
    pub dwell_ms: u32,
    /// Hysteresis margin (`0.0..=0.5`) keeping a follower on its current wall until another is clearly closer.
    #[serde(
        default = "default_hysteresis",
        skip_serializing_if = "is_default_hysteresis"
    )]
    pub hysteresis: f32,
    /// Opt-in room grab-and-snap settings for moving followers and widgets between walls.
    #[serde(
        default,
        skip_serializing_if = "crate::spatial_grab::GrabConfig::is_empty"
    )]
    pub grab: crate::spatial_grab::GrabConfig,
}

impl Default for FollowerConfig {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            zone_overrides: Vec::new(),
            transition_ms: default_transition_ms(),
            dwell_ms: default_dwell_ms(),
            hysteresis: default_hysteresis(),
            grab: crate::spatial_grab::GrabConfig::default(),
        }
    }
}

fn default_transition_ms() -> u32 {
    DEFAULT_TRANSITION_MS
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_transition(v: &u32) -> bool {
    *v == DEFAULT_TRANSITION_MS
}

fn default_dwell_ms() -> u32 {
    DEFAULT_DWELL_MS
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_dwell(v: &u32) -> bool {
    *v == DEFAULT_DWELL_MS
}

fn default_hysteresis() -> f32 {
    DEFAULT_HYSTERESIS
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_hysteresis(v: &f32) -> bool {
    (*v - DEFAULT_HYSTERESIS).abs() < 1e-6
}

/// One persistent logical follower slot backed by a live source or companion.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FollowerSlot {
    /// Unique slot id (e.g. `"primary"`, `"companion"`).
    pub id: String,
    /// Human-friendly display name.
    #[serde(default)]
    pub name: String,
    /// Live source id or companion sentinel (`__companion__`).
    #[serde(default)]
    pub source: String,
    /// Candidate surface ids this follower may route onto (`[]` = any mapped surface).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<String>,
    /// When `Some(surface_id)`, locked onto that surface across zone transitions (**Pin here**).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_surface: Option<String>,
}

/// Per-zone layout overrides snapping followers and waking zone-only surfaces.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ZoneOverride {
    /// Camera zone id matching `CameraSetup.zones`.
    pub zone_id: String,
    /// Explicit follower slot -> surface id pins while inside this zone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pin_followers: BTreeMap<String, String>,
    /// Additional zone-only surface ids woken while inside this zone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activate_surfaces: Vec<String>,
}

impl FollowerConfig {
    /// True when no follower slots or zone overrides are configured and tuning is at default.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
            && self.zone_overrides.is_empty()
            && self.transition_ms == DEFAULT_TRANSITION_MS
            && self.dwell_ms == DEFAULT_DWELL_MS
            && is_default_hysteresis(&self.hysteresis)
            && self.grab.is_empty()
    }

    /// Finds a follower slot by id.
    #[must_use]
    pub fn slot(&self, id: &str) -> Option<&FollowerSlot> {
        self.slots.iter().find(|s| s.id == id)
    }

    /// Finds a mutable follower slot by id.
    pub fn slot_mut(&mut self, id: &str) -> Option<&mut FollowerSlot> {
        self.slots.iter_mut().find(|s| s.id == id)
    }

    /// Finds a zone override by zone id.
    #[must_use]
    pub fn zone_override(&self, zone_id: &str) -> Option<&ZoneOverride> {
        self.zone_overrides.iter().find(|z| z.zone_id == zone_id)
    }

    /// Finds a mutable zone override by zone id.
    pub fn zone_override_mut(&mut self, zone_id: &str) -> Option<&mut ZoneOverride> {
        self.zone_overrides
            .iter_mut()
            .find(|z| z.zone_id == zone_id)
    }

    /// Returns an unused valid slot id derived from `preferred`.
    #[must_use]
    pub fn fresh_slot_id(&self, preferred: &str) -> String {
        let stem: String = preferred
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let stem = stem.trim_matches('-');
        let base = if stem.is_empty() { "follower" } else { stem };
        if self.slot(base).is_none() {
            return base.to_string();
        }
        let mut n = 2usize;
        loop {
            let candidate = format!("{base}-{n}");
            if self.slot(&candidate).is_none() {
                return candidate;
            }
            n += 1;
        }
    }

    /// Crossfade duration clamped to the smooth `300..=500` ms design range.
    #[must_use]
    pub fn effective_transition_ms(&self) -> u32 {
        self.transition_ms
            .clamp(MIN_TRANSITION_MS, MAX_TRANSITION_MS)
    }

    /// Returns a copy with timing and hysteresis fields clamped to valid bounds.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        let hyst = if self.hysteresis.is_finite() {
            self.hysteresis.clamp(0.0, 0.5)
        } else {
            DEFAULT_HYSTERESIS
        };
        Self {
            slots: self.slots.clone(),
            zone_overrides: self.zone_overrides.clone(),
            transition_ms: self.effective_transition_ms(),
            dwell_ms: self.dwell_ms.min(10_000),
            hysteresis: hyst,
            grab: self.grab.sanitised(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::companion::COMPANION_SOURCE_ID;
    use crate::project::{demo_project, Project};

    #[test]
    fn round_trips_followers_in_project_toml_and_leaves_existing_projects_unaffected() {
        let legacy = demo_project();
        let legacy_toml = toml::to_string_pretty(&legacy).unwrap();
        assert!(
            !legacy_toml.contains("[followers]"),
            "default empty FollowerConfig must not bloat existing project TOML"
        );
        let reparsed: Project = toml::from_str(&legacy_toml).unwrap();
        assert_eq!(reparsed.followers, FollowerConfig::default());
        assert!(reparsed.followers.is_empty());

        let mut with_followers = demo_project();
        with_followers.followers = FollowerConfig {
            slots: vec![
                FollowerSlot {
                    id: "primary".into(),
                    name: "Main screen".into(),
                    source: "grid".into(),
                    surfaces: vec!["wall-left".into(), "wall-right".into()],
                    pinned_surface: None,
                },
                FollowerSlot {
                    id: "companion".into(),
                    name: "Companion".into(),
                    source: COMPANION_SOURCE_ID.into(),
                    surfaces: Vec::new(),
                    pinned_surface: Some("wall-right".into()),
                },
            ],
            zone_overrides: vec![ZoneOverride {
                zone_id: "desk".into(),
                pin_followers: BTreeMap::from([("primary".into(), "wall-left".into())]),
                activate_surfaces: vec!["logo".into()],
            }],
            transition_ms: 450,
            dwell_ms: 650,
            hysteresis: 0.2,
            grab: crate::spatial_grab::GrabConfig {
                enabled: true,
                pinch_dwell_ms: 220,
                snap_hysteresis: 0.16,
                ..Default::default()
            },
        };
        let saved = toml::to_string_pretty(&with_followers).unwrap();
        let loaded: Project = toml::from_str(&saved).unwrap();
        assert_eq!(loaded.followers, with_followers.followers);
        assert_eq!(loaded.schema_version, legacy.schema_version);
    }

    #[test]
    fn fresh_slot_id_and_sanitise_bounds() {
        let mut cfg = FollowerConfig::default();
        assert_eq!(cfg.fresh_slot_id("Primary"), "primary");
        cfg.slots.push(FollowerSlot {
            id: "primary".into(),
            ..Default::default()
        });
        assert_eq!(cfg.fresh_slot_id("Primary"), "primary-2");

        cfg.transition_ms = 50;
        cfg.hysteresis = f32::NAN;
        let clean = cfg.sanitised();
        assert_eq!(clean.transition_ms, MIN_TRANSITION_MS);
        assert!((clean.hysteresis - DEFAULT_HYSTERESIS).abs() < 1e-6);
    }
}
