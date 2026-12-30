//! Room-persistent ambient layer (`rooms/<id>/ambient-room.toml`) so each room's ambient scene
//! survives a new show, opening another show in the same room and restarting the app. Every
//! committed edit to the scene writes the room's file; the app reads it at start.
//!
//! A legacy single `ambient-room.toml` beside `settings.toml` is copied once into
//! `rooms/default/ambient-room.toml` and kept in place. A file that cannot be read is set aside,
//! never written over, and the room comes back from its `ambient-room.last.toml`; the person is
//! told (`room_health.rs`).

#[path = "room_health.rs"]
mod room_health;

use super::Editor;
use lumap_core::cast_rules::{read_cast_rules_config, write_cast_rules_config, CastRulesConfig};
use lumap_core::focus::{read_focus_config, write_focus_config, FocusConfig};
use lumap_core::follower::FollowerConfig;
use lumap_core::memory_pins::MemoryPinsConfig;
use lumap_core::night::NightModeConfig;
use lumap_core::project::{Ambient, Output, Project, Source, Surface, OWN_SOURCE};
use lumap_core::spatial_menu::{
    read_spatial_menu_config, read_wall_buttons_config, write_spatial_menu_config,
    write_wall_buttons_config, SpatialMenuConfig, WallButtonsConfig,
};
use lumap_core::widget_controls::{
    read_widget_control_prefs, write_widget_control_prefs, WidgetControlPrefs,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Key under `Project::extra` storing a show's room id (`room = "<id>"`, no schema bump).
pub const ROOM_EXTRA_KEY: &str = "room";

/// Room id used for shows that do not specify `room`, and for the one-time legacy migration.
pub const DEFAULT_ROOM_ID: &str = "default";

/// Identity of a room whose ambient scene is stored separately on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    /// Stable folder-safe identifier (`room = "<id>"` in show files).
    pub id: String,
    /// Human-readable room name (for example "Bedroom" or "Living room").
    pub name: String,
}

/// Normalises a room identifier into a single folder-safe ASCII segment.
#[must_use]
pub fn sanitize_room_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if out.len() >= 64 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let id = out.trim_matches(|c| c == '-' || c == '_');
    if id.is_empty() {
        return DEFAULT_ROOM_ID.to_string();
    }
    let reserved = matches!(id, "con" | "prn" | "aux" | "nul")
        || matches!(
            id.as_bytes(),
            [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
        );
    if reserved {
        format!("room-{id}")
    } else {
        id.to_string()
    }
}

/// Reads the show's explicit `room` id from `project.extra`, or `None` when absent/empty.
#[must_use]
pub fn read_room_id(project: &Project) -> Option<String> {
    let raw = project.extra.get(ROOM_EXTRA_KEY)?.as_str()?.trim();
    if raw.is_empty() {
        None
    } else {
        Some(sanitize_room_id(raw))
    }
}

/// Returns the show's room id, falling back to [`DEFAULT_ROOM_ID`] for older shows.
#[must_use]
pub fn room_id_for(project: &Project) -> String {
    read_room_id(project).unwrap_or_else(|| DEFAULT_ROOM_ID.to_string())
}

/// Writes the sanitised `room` id into `project.extra`.
pub fn write_room_id(project: &mut Project, id: &str) {
    project.extra.insert(
        ROOM_EXTRA_KEY.into(),
        toml::Value::String(sanitize_room_id(id)),
    );
}

fn is_default_followers(cfg: &FollowerConfig) -> bool {
    *cfg == FollowerConfig::default()
}

fn is_default_night(cfg: &NightModeConfig) -> bool {
    *cfg == NightModeConfig::default()
}

fn is_empty_pins(cfg: &MemoryPinsConfig) -> bool {
    cfg.pins.is_empty()
}

/// Ambient configuration and referenced surfaces/sources stored at room level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomAmbient {
    /// Ambient toggle, fade/idle timings, and active pieces.
    pub ambient: Ambient,
    /// Follower slots, zone overrides, and room grab-and-snap settings.
    #[serde(default, skip_serializing_if = "is_default_followers")]
    pub followers: FollowerConfig,
    /// Evening wind-down warmth, brightness ceiling, and auto-sleep settings.
    #[serde(default, skip_serializing_if = "is_default_night")]
    pub night_mode: NightModeConfig,
    /// Wall-anchored spatial memory pins placed via Companion or Phone Remote.
    #[serde(default, skip_serializing_if = "is_empty_pins")]
    pub memory_pins: MemoryPinsConfig,
    /// User-saved custom Room Atmospheres.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_atmospheres: Vec<lumap_core::ambient_snapshots::CustomAtmosphere>,
    /// Focus / Do Not Disturb preferences.
    #[serde(default, skip_serializing_if = "FocusConfig::is_empty")]
    pub focus: FocusConfig,
    /// Contextual spatial wall menu settings.
    #[serde(default, skip_serializing_if = "SpatialMenuConfig::is_empty")]
    pub spatial_menu: SpatialMenuConfig,
    /// Interactive wall action buttons and cooldown.
    #[serde(default, skip_serializing_if = "WallButtonsConfig::is_empty")]
    pub wall_buttons: WallButtonsConfig,
    /// Per-widget contextual control preferences.
    #[serde(default, skip_serializing_if = "WidgetControlPrefs::is_empty")]
    pub widget_control_prefs: WidgetControlPrefs,
    /// Phone Cast surface drop & conflict rules.
    #[serde(default, skip_serializing_if = "CastRulesConfig::is_empty")]
    pub cast_rules: CastRulesConfig,
    /// Mini-map Spatial Soundboard wall loops.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub soundboard_loops: Vec<super::soundboard::WallSoundLoop>,
    /// Scoped NFC & home-screen room shortcuts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub room_shortcuts: Vec<lumap_core::shortcuts::RoomShortcut>,
    /// Surfaces referenced by `ambient.pieces`, followers, or memory pins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<Surface>,
    /// Sources referenced by `ambient.pieces` or follower slots (plus `RoomView` sub-sources).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
    /// The projectors those surfaces are on, for a show that has none yet (a new one).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<Output>,
}

fn push_unique_surface(
    project: &Project,
    surface_id: &str,
    surfaces: &mut Vec<Surface>,
    sources: &mut Vec<Source>,
    outputs: &mut Vec<Output>,
) {
    if let Some(surf) = project.surface(surface_id) {
        if !surfaces.iter().any(|s| s.id == surf.id) {
            surfaces.push(surf.clone());
        }
        if let Some(out) = project.output(&surf.output) {
            if !outputs.iter().any(|o| o.id == out.id) {
                outputs.push(out.clone());
            }
        }
        if let Some(src) = project.source(&surf.source) {
            if !sources.iter().any(|s| s.id == src.id) {
                sources.push(src.clone());
            }
        }
    }
}

fn push_unique_source(project: &Project, source_id: &str, sources: &mut Vec<Source>) {
    if source_id.starts_with(OWN_SOURCE) {
        // Check OWN_SOURCE too when present in project.sources (e.g. ambient widgets).
    }
    if let Some(src) = project.source(source_id) {
        if !sources.iter().any(|s| s.id == src.id) {
            sources.push(src.clone());
        }
        for inner in project.sources.iter().filter(|s| src.kind.shows(&s.id)) {
            if !sources.iter().any(|s| s.id == inner.id) {
                sources.push(inner.clone());
            }
        }
    }
}

impl RoomAmbient {
    /// Captures the room ambient layer from `project` if ambient, followers, night mode, or
    /// spatial memory pins hold non-default room state.
    #[must_use]
    pub fn capture(project: &Project) -> Option<Self> {
        let has_ambient = !project.ambient.pieces.is_empty() || project.ambient.enabled;
        let has_followers = !is_default_followers(&project.followers);
        let has_night = !is_default_night(&project.night_mode);
        let has_pins = !is_empty_pins(&project.memory_pins);
        let custom_atmospheres = lumap_core::ambient_snapshots::read_custom_atmospheres(project);
        let focus = read_focus_config(project);
        let spatial_menu = read_spatial_menu_config(project);
        let wall_buttons = read_wall_buttons_config(project);
        let widget_control_prefs = read_widget_control_prefs(project);
        let cast_rules = read_cast_rules_config(project);
        let soundboard_loops = super::soundboard::read_soundboard_loops(project);
        let room_shortcuts = lumap_core::shortcuts::read_room_shortcuts(project);
        if !has_ambient
            && !has_followers
            && !has_night
            && !has_pins
            && custom_atmospheres.is_empty()
            && focus.is_empty()
            && spatial_menu.is_empty()
            && wall_buttons.is_empty()
            && widget_control_prefs.is_empty()
            && cast_rules.is_empty()
            && soundboard_loops.is_empty()
            && room_shortcuts.is_empty()
        {
            return None;
        }
        let mut surfaces = Vec::new();
        let mut sources = Vec::new();
        let mut outputs = Vec::new();
        for piece in &project.ambient.pieces {
            push_unique_surface(
                project,
                &piece.surface,
                &mut surfaces,
                &mut sources,
                &mut outputs,
            );
            push_unique_source(project, &piece.source, &mut sources);
        }
        for slot in &project.followers.slots {
            if let Some(surf_id) = &slot.pinned_surface {
                push_unique_surface(project, surf_id, &mut surfaces, &mut sources, &mut outputs);
            }
            if slot.source != lumap_core::companion::COMPANION_SOURCE_ID {
                push_unique_source(project, &slot.source, &mut sources);
            }
        }
        for ov in &project.followers.zone_overrides {
            for surf_id in ov.pin_followers.values() {
                push_unique_surface(project, surf_id, &mut surfaces, &mut sources, &mut outputs);
            }
            for surf_id in &ov.activate_surfaces {
                push_unique_surface(project, surf_id, &mut surfaces, &mut sources, &mut outputs);
            }
        }
        for pin in &project.memory_pins.pins {
            push_unique_surface(
                project,
                &pin.surface_id,
                &mut surfaces,
                &mut sources,
                &mut outputs,
            );
        }
        Some(Self {
            ambient: project.ambient.clone(),
            followers: project.followers.clone(),
            night_mode: project.night_mode.clone(),
            memory_pins: project.memory_pins.clone(),
            custom_atmospheres,
            focus,
            spatial_menu,
            wall_buttons,
            widget_control_prefs,
            cast_rules,
            soundboard_loops,
            room_shortcuts,
            surfaces,
            sources,
            outputs,
        })
    }

    /// Merges the room ambient layer onto `project` independently for each room-mode domain when
    /// `project` does not already define its own. Missing sources and surfaces are appended,
    /// remapping surfaces onto the first enabled output if needed. Returns `true` if `project` changed.
    pub fn apply_to(&self, project: &mut Project) -> bool {
        let mut applied = false;
        if project.ambient.pieces.is_empty()
            && (!self.ambient.pieces.is_empty() || self.ambient.enabled)
        {
            project.ambient = self.ambient.clone();
            applied = true;
        }
        if is_default_followers(&project.followers) && !is_default_followers(&self.followers) {
            project.followers = self.followers.clone();
            applied = true;
        }
        if is_default_night(&project.night_mode) && !is_default_night(&self.night_mode) {
            project.night_mode = self.night_mode.clone();
            applied = true;
        }
        if is_empty_pins(&project.memory_pins) && !is_empty_pins(&self.memory_pins) {
            project.memory_pins = self.memory_pins.clone();
            applied = true;
        }
        if lumap_core::ambient_snapshots::read_custom_atmospheres(project).is_empty()
            && !self.custom_atmospheres.is_empty()
        {
            lumap_core::ambient_snapshots::write_custom_atmospheres(
                project,
                &self.custom_atmospheres,
            );
            applied = true;
        }
        if read_focus_config(project).is_empty() && !self.focus.is_empty() {
            write_focus_config(project, &self.focus);
            applied = true;
        }
        if read_spatial_menu_config(project).is_empty() && !self.spatial_menu.is_empty() {
            write_spatial_menu_config(project, &self.spatial_menu);
            applied = true;
        }
        if read_wall_buttons_config(project).is_empty() && !self.wall_buttons.is_empty() {
            write_wall_buttons_config(project, &self.wall_buttons);
            applied = true;
        }
        if read_widget_control_prefs(project).is_empty() && !self.widget_control_prefs.is_empty() {
            write_widget_control_prefs(project, &self.widget_control_prefs);
            applied = true;
        }
        if read_cast_rules_config(project).is_empty() && !self.cast_rules.is_empty() {
            write_cast_rules_config(project, &self.cast_rules);
            applied = true;
        }
        if super::soundboard::read_soundboard_loops(project).is_empty()
            && !self.soundboard_loops.is_empty()
        {
            super::soundboard::write_soundboard_loops(project, &self.soundboard_loops);
            applied = true;
        }
        if lumap_core::shortcuts::read_room_shortcuts(project).is_empty()
            && !self.room_shortcuts.is_empty()
        {
            lumap_core::shortcuts::write_room_shortcuts(project, &self.room_shortcuts);
            applied = true;
        }
        if !applied {
            return false;
        }
        if project.outputs.is_empty() {
            project.outputs.clone_from(&self.outputs);
        }
        for src in &self.sources {
            if project.source(&src.id).is_none() {
                project.sources.push(src.clone());
            }
        }
        let fallback_output = project
            .outputs
            .iter()
            .find(|o| o.enabled)
            .or_else(|| project.outputs.first())
            .map(|o| o.id.clone());
        for surf in &self.surfaces {
            if project.surface(&surf.id).is_none() {
                let mut cloned = surf.clone();
                if project.output(&cloned.output).is_none() {
                    if let Some(out) = &fallback_output {
                        cloned.output.clone_from(out);
                    }
                }
                project.surfaces.push(cloned);
            }
        }
        true
    }

    /// Directory holding `settings.toml`, `ambient-room.toml`, and `rooms/<id>/`.
    #[must_use]
    pub fn settings_dir() -> PathBuf {
        crate::settings::settings_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_default()
    }

    /// Legacy single-file path beside `settings.toml`.
    #[must_use]
    pub fn default_path() -> PathBuf {
        let dir = Self::settings_dir();
        if dir.as_os_str().is_empty() {
            PathBuf::from("ambient-room.toml")
        } else {
            dir.join("ambient-room.toml")
        }
    }

    /// Per-room ambient path under `settings_dir/rooms/<id>/ambient-room.toml`.
    #[must_use]
    pub fn room_path_in(settings_dir: &Path, room_id: &str) -> PathBuf {
        settings_dir
            .join("rooms")
            .join(sanitize_room_id(room_id))
            .join("ambient-room.toml")
    }

    /// Per-room ambient path inside the default settings directory.
    #[must_use]
    pub fn room_path(room_id: &str) -> PathBuf {
        Self::room_path_in(&Self::settings_dir(), room_id)
    }

    /// Serialises this room ambient layer to TOML on disk.
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::settings::write_whole(path, &raw)
    }

    /// Parses a room ambient TOML string, repairing legacy widget source references.
    #[must_use]
    pub fn parse_toml(raw: &str) -> Option<Self> {
        toml::from_str(&lumap_core::project::widget::repair_widget_sources(raw)).ok()
    }

    /// Loads the saved room ambient layer from disk, returning `None` when absent or unreadable.
    #[must_use]
    pub fn load_from_path(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        Self::parse_toml(&raw)
    }
}

fn has_any_room_file(settings_dir: &Path) -> bool {
    std::fs::read_dir(settings_dir.join("rooms"))
        .ok()
        .is_some_and(|entries| {
            entries
                .flatten()
                .any(|e| e.path().is_dir() && e.path().join("ambient-room.toml").is_file())
        })
}

/// For `<settings>/rooms/<id>/ambient-room.toml`, returns `(<settings>, <id>)`.
pub fn room_location(path: &Path) -> Option<(PathBuf, String)> {
    if path.file_name()? != "ambient-room.toml" {
        return None;
    }
    let room_dir = path.parent()?;
    let id = room_dir.file_name()?.to_str()?.to_string();
    let rooms_dir = room_dir.parent()?;
    if rooms_dir.file_name()? != "rooms" {
        return None;
    }
    Some((rooms_dir.parent()?.to_path_buf(), id))
}

/// Migrates a legacy `<settings>/ambient-room.toml` once into
/// `<settings>/rooms/default/ambient-room.toml`. The original file is kept intact as a copy,
/// never deleted. Returns the newly written path when migration ran.
pub fn migrate_legacy_file(settings_dir: &Path) -> Result<Option<PathBuf>, String> {
    let legacy = settings_dir.join("ambient-room.toml");
    let target = RoomAmbient::room_path_in(settings_dir, DEFAULT_ROOM_ID);
    if target.exists() || has_any_room_file(settings_dir) {
        return Ok(None);
    }
    let raw = match std::fs::read_to_string(&legacy) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(format!(
                "Could not read legacy ambient-room.toml ({e}); original left untouched"
            ));
        }
    };
    if RoomAmbient::parse_toml(&raw).is_none() {
        return Err(format!(
            "Legacy ambient-room.toml at {} is damaged and was left untouched",
            legacy.display()
        ));
    }
    crate::settings::write_whole(&target, &raw)?;
    let verify = std::fs::read_to_string(&target)
        .map_err(|e| format!("Migrated room file could not be verified ({e})"))?;
    if verify != raw || RoomAmbient::parse_toml(&verify).is_none() {
        return Err("Migrated room file failed verification; legacy file kept intact".into());
    }
    let legacy_last = last_good(&legacy);
    if let Ok(last_raw) = std::fs::read_to_string(&legacy_last) {
        if RoomAmbient::parse_toml(&last_raw).is_some() && !last_good(&target).exists() {
            let _ = crate::settings::write_whole(&last_good(&target), &last_raw);
        }
    }
    Ok(Some(target))
}

/// What the room file holds.
enum Kept {
    /// There is none.
    Nothing,
    /// The room.
    Room(Box<RoomAmbient>),
    /// Something that is not a room.
    Broken,
    /// It is there and the system will not give it.
    Refused(std::io::Error),
}

impl Kept {
    fn read(path: &Path) -> Self {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::Nothing,
            Err(e) => return Self::Refused(e),
        };
        String::from_utf8(bytes)
            .ok()
            .and_then(|raw| RoomAmbient::parse_toml(&raw))
            .map_or(Self::Broken, |room| Self::Room(Box::new(room)))
    }
}

/// The room as it was at the last good start, beside the room file.
fn last_good(path: &Path) -> PathBuf {
    path.with_extension("last.toml")
}

/// Where a room file that cannot be read is put.
fn unreadable(path: &Path) -> PathBuf {
    path.with_extension("unreadable.toml")
}

impl Editor {
    /// The room kept in `path`. One that cannot be read is set aside and the last good one
    /// taken, with a word to the person; `true` when the file may be written from now on.
    fn read_room_file(&mut self, path: &Path) -> (Option<RoomAmbient>, bool) {
        let label = room_location(path).map_or_else(
            || "The room's".to_string(),
            |(_, id)| format!("Room '{id}'"),
        );
        let what = match Kept::read(path) {
            Kept::Nothing => return (None, true),
            Kept::Room(room) => {
                // Safety alert sources have a place of their own on this computer.
                let mut copy = room.clone();
                copy.focus.safety_sources.clear();
                if let Err(e) = copy.save_to_path(&last_good(path)) {
                    log::debug!("no copy of the room's scene: {e}");
                }
                return (Some(*room), true);
            }
            Kept::Broken => std::fs::rename(path, unreadable(path)).map(|()| {
                format!(
                    "{label} saved scene was damaged. The damaged file is kept as {}",
                    unreadable(path).display()
                )
            }),
            Kept::Refused(e) => Err(e),
        };
        let free = what.is_ok();
        let what = what.unwrap_or_else(|e| {
            format!(
                "{label} saved scene cannot be opened ({e}), so changes to the room are not \
                 kept. Close whatever holds {} and start lumap again",
                path.display()
            )
        });
        let last = RoomAmbient::load_from_path(&last_good(path));
        let then = if last.is_some() {
            "The room is as it was when lumap last started well."
        } else {
            "There is no earlier copy: choose an Atmosphere to begin again."
        };
        let says = format!("{what}. {then}");
        log::warn!("ambient room: {says}");
        self.status.clone_from(&says);
        self.rules.watch.room_note = Some(says);
        (last, free)
    }

    /// Carries the previous editor's room ambient scene onto a newly opened show when both
    /// belong to the same room (or the new show names no room). When the opened show explicitly
    /// names a different room, it switches to that room's file without carrying the previous
    /// room's scene.
    pub fn preserve_room_ambient_from(&mut self, previous: &Self) {
        let prev_id = read_room_id(&previous.project)
            .or_else(|| {
                previous
                    .room_file
                    .as_deref()
                    .and_then(room_location)
                    .map(|(_, id)| id)
            })
            .unwrap_or_else(|| DEFAULT_ROOM_ID.to_string());
        if let Some(next_id) = read_room_id(&self.project) {
            if next_id != prev_id {
                self.room_file = None;
                self.rules.watch.room_note = None;
                if let Some((dir, _)) = previous.room_file.as_deref().and_then(room_location) {
                    let _ = self.use_room_in(&dir, &next_id);
                }
                self.status = room_switch_notice(&next_id);
                self.sync_soundboard_audio();
                return;
            }
        }
        if self.room_file.is_none() {
            self.room_file.clone_from(&previous.room_file);
        }
        if self.rules.watch.room_note.is_none() {
            let note = &previous.rules.watch.room_note;
            self.rules.watch.room_note.clone_from(note);
        }
        if let Some(room) = RoomAmbient::capture(&previous.project) {
            if self.path.is_some() {
                // Never silently merge another show's ambient scene into a saved show on Open.
                self.status = room_merge_question(&prev_id);
            } else {
                self.take_room_ambient(&room);
            }
        }
        // The last show's loops ended with it: the ones this show has (its own, or the room's
        // it has just taken in) play now.
        self.sync_soundboard_audio();
    }

    /// Puts `room` into this show when it has no ambient pieces of its own: what a new show,
    /// an opened one and the app's start do. Returns whether the show changed.
    /// Synchronises in-memory Focus, contextual wall menu, and wall buttons from `self.project`.
    pub(super) fn hydrate_room_extras_from_project(&mut self) {
        if let Some(now_epoch) = self.local_epoch_secs() {
            let _ = self.hydrate_focus_at(now_epoch);
        } else {
            let focus_cfg = read_focus_config(&self.project);
            let enable_focus = focus_cfg.enabled && !self.is_focus_active();
            super::notify::with_focus_mut(self.session_id, |st| st.config = focus_cfg);
            if enable_focus {
                let _ = self.set_focus_enabled(true);
            }
        }
        super::spatial_menu::set_persisted_configs(
            self.session_id,
            read_spatial_menu_config(&self.project),
            read_wall_buttons_config(&self.project),
            read_widget_control_prefs(&self.project),
        );
    }

    /// Puts `room` into this show when it has no ambient pieces of its own: what a new show,
    /// an opened one and the app's start do. Returns whether the show changed.
    pub fn take_room_ambient(&mut self, room: &RoomAmbient) -> bool {
        if !room.apply_to(&mut self.project) {
            return false;
        }
        self.hydrate_room_extras_from_project();
        // Not an edit of the show: it is the room's, and a show is not unsaved for having it.
        self.reload_sources();
        self.invalidate_frame_scenes();
        true
    }

    /// Explicitly merges `room` into this show as **one undo step** after the user confirmed
    /// [`room_merge_question`]. Returns `false` with no undo step when nothing would change.
    pub fn apply_room_merge(&mut self, room: &RoomAmbient) -> bool {
        let mut staged = self.project.clone();
        if !room.apply_to(&mut staged) {
            return false;
        }
        let changed = self.edit_named("Bring ambient scene into this show", |p| {
            let _ = room.apply_to(p);
        });
        if changed {
            self.hydrate_room_extras_from_project();
            self.reload_sources();
            self.invalidate_frame_scenes();
        }
        changed
    }

    /// Keeps the room's ambient scene in `path` from now on, and takes the one kept there into
    /// this show when it has none of its own. The app calls it once at start.
    pub fn use_room_file(&mut self, path: PathBuf) -> bool {
        let (kept, free) = self.read_room_file(&path);
        self.room_file = free.then_some(path);
        if let Some(room) = &kept {
            if !room.focus.safety_sources.is_empty()
                && !self.offer_safety_sources(&room.focus.safety_sources)
            {
                self.presence
                    .room_safety_sources
                    .clone_from(&room.focus.safety_sources);
            } else {
                self.presence.room_safety_sources.clear();
            }
        } else {
            self.presence.room_safety_sources.clear();
        }
        kept.is_some_and(|room| self.take_room_ambient(&room))
    }

    /// Opens `room_id`'s ambient file under `settings_dir/rooms/<id>/ambient-room.toml`,
    /// migrating a legacy single `ambient-room.toml` into `default` once without deleting it.
    pub fn use_room_in(&mut self, settings_dir: &Path, room_id: &str) -> bool {
        if let Err(msg) = migrate_legacy_file(settings_dir) {
            log::warn!("ambient room migration: {msg}");
            self.status.clone_from(&msg);
            self.rules.watch.room_note = Some(msg);
        }
        self.use_room_file(RoomAmbient::room_path_in(settings_dir, room_id))
    }

    /// Writes this show's ambient scene to the room file, so the next show and the next start
    /// have it. A scene that is off and empty leaves an empty room. Nothing without a room file.
    pub fn keep_room_ambient(&mut self) {
        let Some(path) = self.room_file.clone() else {
            return;
        };
        // An older lumap's safety alert sources are kept on this computer before they leave it.
        if !self.presence.room_safety_sources.is_empty() {
            let listed = std::mem::take(&mut self.presence.room_safety_sources);
            if !self.offer_safety_sources(&listed) {
                self.presence.room_safety_sources = listed;
                return;
            }
        }
        let room = RoomAmbient::capture(&self.project).unwrap_or_default();
        self.disk_writer.enqueue(crate::disk_writer::WriteJob::Room(
            crate::disk_writer::RoomJob {
                path,
                room: Box::new(room),
            },
        ));
    }
}

/// Plain-English status line when switching to a show that belongs to another room.
#[must_use]
pub fn room_switch_notice(room_id: &str) -> String {
    format!("This show is in {room_id}. Its own ambient scene is back.")
}

/// Plain-English question when opening a saved show would otherwise merge another room's scene.
#[must_use]
pub fn room_merge_question(from_room: &str) -> String {
    format!("Bring {from_room}'s ambient scene into this show?")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "ambient_room_tests.rs"]
mod tests;
