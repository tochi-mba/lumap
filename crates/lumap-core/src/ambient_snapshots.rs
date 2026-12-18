//! Saved custom Ambient Atmospheres (room snapshots) and 400 ms crossfade recall.
//!
//! Captures what is currently on the walls (including pieces placed by the AI Companion),
//! follower slot pins, evening wind-down toggle, memory-pin visibility, and room sound mute
//! as a named [`CustomAtmosphere`], preserving built-in day/sun schedules and avoiding any
//! duplicate `Source` entries on recall.

use crate::project::{Piece, Project, Source, OWN_SOURCE};
use crate::style_pack::StylePack;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Minimum crossfade duration when recalling a saved Atmosphere (ms).
pub const MIN_SNAPSHOT_CROSSFADE_MS: u32 = 300;
/// Default smooth crossfade duration when recalling a saved Atmosphere (ms).
pub const DEFAULT_SNAPSHOT_CROSSFADE_MS: u32 = 400;
/// Maximum crossfade duration when recalling a saved Atmosphere (ms).
pub const MAX_SNAPSHOT_CROSSFADE_MS: u32 = 500;
/// Key used when persisting custom Atmospheres inside `Project::extra` without bumping `SCHEMA_VERSION`.
pub const CUSTOM_ATMOSPHERES_KEY: &str = "custom_atmospheres";

fn default_true() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_true(v: &bool) -> bool {
    *v
}

/// User-saved room snapshot stored as a named custom Atmosphere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct CustomAtmosphere {
    /// Stable slug identifier (`"work-mode"`, `"movie-night"`).
    pub id: String,
    /// Plain-English display name shown on Atmosphere pills and phone remote.
    pub name: String,
    /// All ambient pieces currently on the walls (including Companion-placed pieces).
    #[serde(default)]
    pub pieces: Vec<Piece>,
    /// Captured follower slot pins (`slot_id -> surface_id`). Slots absent here are unpinned on recall.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub follower_pins: BTreeMap<String, String>,
    /// Whether Evening Wind-Down was manually enabled when this Atmosphere was saved.
    #[serde(default)]
    pub night_enabled: bool,
    /// Whether spatial memory pins stay visible during shows (`!hide_during_show`).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub memory_pins_visible: bool,
    /// Whether ambient room sounds are enabled.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub sound_enabled: bool,
    /// Captured ambient brightness level (`0.0..=1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient_level: Option<f64>,
    /// Captured ambient scene style pack override, if set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_pack: Option<StylePack>,
    /// Deduplicated `ambient-*` owned sources referenced by `pieces` or their layers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owned_sources: Vec<Source>,
}

impl Default for CustomAtmosphere {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            pieces: Vec::new(),
            follower_pins: BTreeMap::new(),
            night_enabled: false,
            memory_pins_visible: true,
            sound_enabled: true,
            ambient_level: None,
            style_pack: None,
            owned_sources: Vec::new(),
        }
    }
}

/// Generates a unique slug id derived from `name` that does not collide with `existing`.
#[must_use]
pub fn fresh_atmosphere_id(existing: &[CustomAtmosphere], name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = true;
    for ch in name.trim().chars().take(48) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    let base = slug.trim_matches('-');
    let base = if base.is_empty() { "atmosphere" } else { base };
    if !existing.iter().any(|a| a.id == base) {
        return base.to_string();
    }
    let mut idx = 2usize;
    loop {
        let cand = format!("{base}-{idx}");
        if !existing.iter().any(|a| a.id == cand) {
            return cand;
        }
        idx += 1;
    }
}

/// Captures `project`'s current wall layout, Companion pieces, follower pins, wind-down state,
/// memory-pin visibility, and room sound mute into a [`CustomAtmosphere`].
#[must_use]
pub fn capture_custom_atmosphere(
    project: &Project,
    name: &str,
    existing: &[CustomAtmosphere],
) -> CustomAtmosphere {
    let trimmed = name.trim();
    let display_name = if trimmed.is_empty() {
        format!("Room {}", existing.len() + 1)
    } else {
        trimmed.to_string()
    };
    let id = fresh_atmosphere_id(existing, &display_name);

    let mut follower_pins = BTreeMap::new();
    for slot in &project.followers.slots {
        if let Some(surface_id) = &slot.pinned_surface {
            follower_pins.insert(slot.id.clone(), surface_id.clone());
        }
    }

    let mut seen_src = HashSet::new();
    let mut owned_sources = Vec::new();
    for piece in &project.ambient.pieces {
        let refs = std::iter::once(piece.source.as_str())
            .chain(piece.layers.iter().map(|l| l.source.as_str()));
        for src_id in refs {
            if src_id.starts_with(OWN_SOURCE) && seen_src.insert(src_id.to_string()) {
                if let Some(src) = project.source(src_id) {
                    owned_sources.push(src.clone());
                }
            }
        }
    }

    CustomAtmosphere {
        id,
        name: display_name,
        pieces: project.ambient.pieces.clone(),
        follower_pins,
        night_enabled: project.night_mode.enabled,
        memory_pins_visible: !project.memory_pins.hide_during_show,
        sound_enabled: project.ambient.sound,
        ambient_level: Some(project.ambient.level.clamp(0.0, 1.0)),
        style_pack: project.ambient.style_pack,
        owned_sources,
    }
}

/// Applies `snapshot` onto `project` without creating duplicate `Source` entries and while
/// preserving existing solar/daylight schedule configuration.
pub fn apply_custom_atmosphere(project: &mut Project, snapshot: &CustomAtmosphere) {
    // Upsert owned sources cleanly with zero duplicates.
    for owned in &snapshot.owned_sources {
        if let Some(existing) = project.sources.iter_mut().find(|s| s.id == owned.id) {
            existing.kind.clone_from(&owned.kind);
        } else {
            project.sources.push(owned.clone());
        }
    }
    // Deduplicate project.sources defensively while preserving first occurrence order.
    let mut seen = HashSet::new();
    project.sources.retain(|s| seen.insert(s.id.clone()));

    project.ambient.pieces.clone_from(&snapshot.pieces);
    project.ambient.sound = snapshot.sound_enabled;
    if let Some(lvl) = snapshot.ambient_level {
        if lvl.is_finite() {
            project.ambient.level = lvl.clamp(0.0, 1.0);
        }
    }
    if snapshot.style_pack.is_some() {
        project.ambient.style_pack = snapshot.style_pack;
    }
    if !snapshot.pieces.is_empty() {
        project.ambient.enabled = true;
    }

    for slot in &mut project.followers.slots {
        slot.pinned_surface = snapshot.follower_pins.get(&slot.id).cloned();
    }
    project.night_mode.enabled = snapshot.night_enabled;
    project.memory_pins.hide_during_show = !snapshot.memory_pins_visible;
}

/// Reads saved custom Atmospheres from a TOML extra table.
#[must_use]
pub fn read_custom_atmospheres_from_table(table: &toml::Table) -> Vec<CustomAtmosphere> {
    let Some(val) = table.get(CUSTOM_ATMOSPHERES_KEY) else {
        return Vec::new();
    };
    val.clone().try_into().unwrap_or_default()
}

/// Writes saved custom Atmospheres into a TOML extra table (removing the key when empty).
pub fn write_custom_atmospheres_to_table(table: &mut toml::Table, list: &[CustomAtmosphere]) {
    if list.is_empty() {
        table.remove(CUSTOM_ATMOSPHERES_KEY);
    } else if let Ok(val) = toml::Value::try_from(list) {
        table.insert(CUSTOM_ATMOSPHERES_KEY.to_string(), val);
    }
}

/// Reads saved custom Atmospheres from `project.extra`.
#[must_use]
pub fn read_custom_atmospheres(project: &Project) -> Vec<CustomAtmosphere> {
    read_custom_atmospheres_from_table(&project.extra)
}

/// Writes saved custom Atmospheres into `project.extra` (omitted when empty).
pub fn write_custom_atmospheres(project: &mut Project, list: &[CustomAtmosphere]) {
    write_custom_atmospheres_to_table(&mut project.extra, list);
}

/// Output of one [`SnapshotCrossfade`] step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeStep {
    /// Smoothstep-eased crossfade progress (`0.0..=1.0`).
    pub mix: f64,
    /// True while the transition is still moving.
    pub moving: bool,
    /// True on the step when the transition finishes (`mix >= 1.0`).
    pub completed: bool,
}

/// Smooth 300-500 ms (default 400 ms) visual crossfade state between two room piece layouts.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotCrossfade {
    /// Id of the recalled custom Atmosphere.
    pub target_id: String,
    /// Outgoing room pieces before recall.
    pub from_pieces: Vec<Piece>,
    /// Incoming target pieces from the recalled Atmosphere.
    pub to_pieces: Vec<Piece>,
    /// Crossfade duration in milliseconds (`300..=500`, default `400`).
    pub duration_ms: u32,
    /// Elapsed milliseconds since crossfade start.
    pub elapsed_ms: f64,
    last_time_s: Option<f64>,
    active: bool,
}

impl SnapshotCrossfade {
    /// Starts a smooth crossfade from `from_pieces` to `to_pieces` over `duration_ms` (`300..=500`).
    #[must_use]
    pub fn new(
        target_id: impl Into<String>,
        from_pieces: Vec<Piece>,
        to_pieces: Vec<Piece>,
        duration_ms: u32,
    ) -> Self {
        Self {
            target_id: target_id.into(),
            from_pieces,
            to_pieces,
            duration_ms: duration_ms.clamp(MIN_SNAPSHOT_CROSSFADE_MS, MAX_SNAPSHOT_CROSSFADE_MS),
            elapsed_ms: 0.0,
            last_time_s: None,
            active: true,
        }
    }

    /// True while the crossfade has not yet completed.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Current smoothstep-eased blend weight (`0.0` = `from_pieces`, `1.0` = `to_pieces`).
    #[must_use]
    pub fn mix(&self) -> f64 {
        if !self.active {
            return 1.0;
        }
        let t = (self.elapsed_ms / f64::from(self.duration_ms.max(1))).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Advances the crossfade by `dt_secs` seconds (`crossfade_ticks`).
    pub fn crossfade_ticks(&mut self, dt_secs: f64) -> CrossfadeStep {
        if !self.active {
            return CrossfadeStep {
                mix: 1.0,
                moving: false,
                completed: false,
            };
        }
        let dt_ms = if dt_secs.is_finite() {
            (dt_secs.max(0.0) * 1000.0).min(1000.0)
        } else {
            0.0
        };
        self.elapsed_ms = (self.elapsed_ms + dt_ms).min(f64::from(self.duration_ms));
        let mix = self.mix();
        let completed = self.elapsed_ms >= f64::from(self.duration_ms);
        if completed {
            self.active = false;
        }
        CrossfadeStep {
            mix,
            moving: !completed,
            completed,
        }
    }

    /// Advances the crossfade using monotonic frame timestamp `now_secs` (`step_snapshot_crossfade`).
    pub fn step_snapshot_crossfade(&mut self, now_secs: f64) -> CrossfadeStep {
        let dt = match self.last_time_s {
            Some(prev) if now_secs.is_finite() => (now_secs - prev).max(0.0),
            _ => 0.0,
        };
        if now_secs.is_finite() {
            self.last_time_s = Some(now_secs);
        }
        self.crossfade_ticks(dt)
    }

    /// Returns blended wall pieces for the current crossfade progress.
    #[must_use]
    pub fn interpolated_pieces(&self) -> Vec<Piece> {
        let m = self.mix();
        if m >= 1.0 - 1e-6 {
            return self.to_pieces.clone();
        }
        let mut out = Vec::with_capacity(self.from_pieces.len() + self.to_pieces.len());
        let to_ids: HashSet<&str> = self.to_pieces.iter().map(|p| p.id.as_str()).collect();
        for from in &self.from_pieces {
            if !to_ids.contains(from.id.as_str()) {
                let mut fading = from.clone();
                fading.opacity = (from.opacity * (1.0 - m)).clamp(0.0, 1.0);
                if fading.opacity > 1e-4 {
                    out.push(fading);
                }
            }
        }
        for to in &self.to_pieces {
            let start_op = self
                .from_pieces
                .iter()
                .find(|p| p.id == to.id && p.surface == to.surface && p.source == to.source)
                .map_or(0.0, |p| p.opacity);
            let mut next = to.clone();
            next.opacity = (start_op + (to.opacity - start_op) * m).clamp(0.0, 1.0);
            out.push(next);
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::follower::FollowerSlot;
    use crate::project::{demo_project, ClockFace, SourceKind};
    use crate::sun::SunSchedule;

    #[test]
    fn capture_and_apply_preserve_companion_pieces_follower_pins_and_deduplicate_sources() {
        let mut p = demo_project();
        p.ambient.sun_schedule = SunSchedule::Solar;
        p.ambient.sound = false;
        p.night_mode.enabled = true;
        p.memory_pins.hide_during_show = false;
        p.followers.slots.push(FollowerSlot {
            id: "primary".into(),
            name: "Main".into(),
            source: "grid".into(),
            surfaces: Vec::new(),
            pinned_surface: Some("wall-left".into()),
        });
        p.sources.push(Source {
            id: "ambient-clock-1".into(),
            kind: SourceKind::Clock {
                face: ClockFace::Digital,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            },
        });
        p.ambient
            .put(Piece::new("clock-1", "wall-left", "ambient-clock-1"));

        let snap = capture_custom_atmosphere(&p, "Work mode", &[]);
        assert_eq!(snap.id, "work-mode");
        assert_eq!(snap.name, "Work mode");
        assert_eq!(snap.pieces.len(), 1);
        assert_eq!(
            snap.follower_pins.get("primary").map(String::as_str),
            Some("wall-left")
        );
        assert!(snap.night_enabled);
        assert!(snap.memory_pins_visible);
        assert!(!snap.sound_enabled);

        // Persist in Project::extra -> TOML round-trip keeps SCHEMA_VERSION intact.
        write_custom_atmospheres(&mut p, std::slice::from_ref(&snap));
        let saved = p.to_toml().unwrap();
        let loaded = Project::from_toml(&saved).unwrap();
        assert_eq!(loaded.schema_version, p.schema_version);
        assert_eq!(read_custom_atmospheres(&loaded), vec![snap.clone()]);

        // Modify room state, then recall snapshot -> restores without duplicating sources.
        let mut modified = loaded;
        modified.ambient.pieces.clear();
        modified.night_mode.enabled = false;
        modified.followers.slots[0].pinned_surface = None;
        let count_before = modified
            .sources
            .iter()
            .filter(|s| s.id == "ambient-clock-1")
            .count();
        assert_eq!(count_before, 1);

        apply_custom_atmosphere(&mut modified, &snap);
        assert_eq!(modified.ambient.pieces.len(), 1);
        assert!(modified.night_mode.enabled);
        assert_eq!(
            modified.followers.slots[0].pinned_surface.as_deref(),
            Some("wall-left")
        );
        assert_eq!(modified.ambient.sun_schedule, SunSchedule::Solar);
        assert_eq!(
            modified
                .sources
                .iter()
                .filter(|s| s.id == "ambient-clock-1")
                .count(),
            1
        );
    }

    #[test]
    fn crossfade_ticks_smoothly_over_400_ms() {
        let a = Piece::new("a", "wall-left", "grid");
        let b = Piece::new("b", "wall-right", "bars");
        let mut xf = SnapshotCrossfade::new("work-mode", vec![a], vec![b], 400);
        assert!(xf.is_active());
        assert_eq!(xf.mix(), 0.0);

        let mid = xf.crossfade_ticks(0.2);
        assert!(mid.moving && !mid.completed);
        assert!((mid.mix - 0.5).abs() < 1e-6);
        let interp = xf.interpolated_pieces();
        assert_eq!(interp.len(), 2);

        let end = xf.crossfade_ticks(0.2);
        assert!(!end.moving && end.completed);
        assert_eq!(end.mix, 1.0);
        assert!(!xf.is_active());
        assert_eq!(xf.interpolated_pieces().len(), 1);
        assert_eq!(xf.interpolated_pieces()[0].id, "b");
    }
}
