//! Room-persistent ambient layer (`ambient-room.toml`) so the room's ambient scene survives
//! a new show, opening another show of the same room (unless it defines its own ambient pieces)
//! and restarting the app. Every committed edit to the scene writes the file; the app reads it
//! at start. Each room has a file of its own (`rooms.rs`), and a show that takes the scene in
//! while it has a file of its own is marked unsaved and says so.
//!
//! A file that cannot be read is set aside, never written over, and the room comes back as it was
//! at the last good start (`ambient-room.last.toml`); the person is told (`room_health.rs`).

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

    /// Serialises this room ambient layer to TOML on disk.
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let raw = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::settings::write_whole(path, &raw)
    }

    /// Loads the saved room ambient layer from disk, returning `None` when absent or unreadable.
    #[must_use]
    pub fn load_from_path(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        toml::from_str(&lumap_core::project::widget::repair_widget_sources(&raw)).ok()
    }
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
            .and_then(|raw| {
                let raw = lumap_core::project::widget::repair_widget_sources(&raw);
                toml::from_str(&raw).ok()
            })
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
    pub(super) fn read_room_file(&mut self, path: &Path) -> (Option<RoomAmbient>, bool) {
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
                    "The room's saved scene was damaged. The damaged file is kept as {}",
                    unreadable(path).display()
                )
            }),
            Kept::Refused(e) => Err(e),
        };
        let free = what.is_ok();
        let what = what.unwrap_or_else(|e| {
            format!(
                "The room's saved scene cannot be opened ({e}), so changes to the room are not \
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

    /// Carries the previous editor's room ambient scene onto a newly opened show of the same
    /// room if the opened show defines no ambient pieces of its own. The room file goes with it.
    /// A show that names another room gets that room's scene from that room's file instead, and
    /// nothing of the show that was open.
    pub fn preserve_room_ambient_from(&mut self, previous: &Self) {
        if self.room_file.is_none() && !self.rooms.waits {
            self.room_file.clone_from(&previous.room_file);
        }
        self.join_rooms_of(previous);
        // What was open and named no room may have been another room's: its scene is not taken
        // for this one's.
        if self.from_elsewhere() {
            // No room is chosen: nothing of the one that was open belongs in it.
        } else if self.in_another_room_than(previous) || previous.rooms.waits {
            self.come_into_room();
        } else {
            if self.rules.watch.room_note.is_none() {
                let note = &previous.rules.watch.room_note;
                self.rules.watch.room_note.clone_from(note);
            }
            if let Some(room) = RoomAmbient::capture(&previous.project) {
                self.take_room_ambient(&room);
            }
        }
        self.say_it_waits();
        // The last show's loops ended with it: the ones this show has (its own, or the room's
        // it has just taken in) play now.
        self.sync_soundboard_audio();
    }

    /// The show just opened is in another room than the one before it: its room's file is
    /// read, and the status line says which room this is.
    fn come_into_room(&mut self) {
        let Some(file) = self.room_file.clone().or_else(|| self.scene_here()) else {
            return;
        };
        let waits = self.rooms.waits;
        let name = self.room().map(|r| r.name.clone()).unwrap_or_default();
        let before = std::mem::take(&mut self.status);
        let merged = self.use_room_file(file);
        let said = std::mem::replace(&mut self.status, before);
        if waits {
            self.room_file = None;
        }
        let says = if waits {
            // Which room it is in is not known yet, and is said so after this.
            said
        } else if merged || !said.is_empty() {
            // The scene went into the show, or the room's file is in trouble: both are said.
            format!("This show is in {name}. {said}")
        } else if RoomAmbient::capture(&self.project).is_some() {
            format!("This show is in {name}. Its own ambient scene is back.")
        } else {
            format!("This show is in {name}.")
        };
        if !says.is_empty() {
            self.say_as_well(says.trim_end());
        }
    }

    /// Synchronises in-memory Focus, contextual wall menu, and wall buttons from `self.project`.
    pub(super) fn hydrate_room_extras_from_project(&mut self) {
        let focus_cfg = read_focus_config(&self.project);
        let enable_focus = focus_cfg.enabled && !self.is_focus_active();
        super::notify::with_focus_mut(self.session_id, |st| st.config = focus_cfg);
        if enable_focus {
            let _ = self.set_focus_enabled(true);
        }
        super::spatial_menu::set_persisted_configs(
            self.session_id,
            read_spatial_menu_config(&self.project),
            read_wall_buttons_config(&self.project),
            read_widget_control_prefs(&self.project),
        );
    }

    /// Puts `room` into this show when it has no ambient pieces of its own: what a new show,
    /// an opened one of the same room and the app's start do. Returns whether the show changed;
    /// a show that has a file is then marked unsaved, and the status line says why.
    pub fn take_room_ambient(&mut self, room: &RoomAmbient) -> bool {
        if !room.apply_to(&mut self.project) {
            return false;
        }
        self.hydrate_room_extras_from_project();
        self.reload_sources();
        self.invalidate_frame_scenes();
        // A show with a file now holds what its file does not: that is said, never hidden. A
        // show with no file yet has nothing to differ from, and the room keeps the scene.
        if self.path.is_some() {
            self.dirty = true;
            let whose = match self.room() {
                Some(room) => format!("{}'s", room.name),
                None => "The room's".into(),
            };
            let says = format!(
                "{whose} ambient scene was added to this show, which now has unsaved changes."
            );
            self.say_as_well(&says);
        }
        true
    }

    /// Keeps the room's ambient scene in `path` from now on, and takes the one kept there into
    /// this show when it has none of its own. The app calls it once at start.
    pub fn use_room_file(&mut self, path: PathBuf) -> bool {
        let (kept, free) = self.read_room_file(&path);
        self.room_file = free.then_some(path);
        if let Some(room) = &kept {
            self.offer_safety_sources(&room.focus.safety_sources);
        }
        kept.is_some_and(|room| self.take_room_ambient(&room))
    }

    /// Writes this show's ambient scene to the room file, so the next show and the next start
    /// have it. A scene that is off and empty leaves an empty room. Nothing without a room file.
    pub fn keep_room_ambient(&mut self) {
        let Some(path) = self.room_file.clone() else {
            return;
        };
        // An older lumap's safety alert sources are kept on this computer before they leave it.
        // A file that is no room is never written over, however this show came to the room.
        let listed = match Kept::read(&path) {
            Kept::Nothing => Vec::new(),
            Kept::Room(room) => room.focus.safety_sources,
            Kept::Broken => {
                let aside = unreadable(&path);
                if let Err(e) = std::fs::rename(&path, &aside) {
                    self.status = format!("The room's ambient scene could not be kept: {e}");
                    return;
                }
                let says = format!(
                    "The room's saved scene was damaged. The damaged file is kept as {}.",
                    aside.display()
                );
                log::warn!("ambient room: {says}");
                self.status.clone_from(&says);
                self.rules.watch.room_note = Some(says);
                Vec::new()
            }
            Kept::Refused(e) => {
                log::warn!("ambient room: {e}");
                self.status = format!("The room's ambient scene could not be kept: {e}");
                return;
            }
        };
        if !self.offer_safety_sources(&listed) {
            return;
        }
        let room = RoomAmbient::capture(&self.project).unwrap_or_default();
        if let Err(e) = room.save_to_path(&path) {
            log::warn!("ambient room: {e}");
            self.status = format!("The room's ambient scene could not be kept: {e}");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::ambient::{Content, Put};
    use lumap_core::project::{demo_project, ClockFace, SourceKind};

    fn put_clock(surface: &str, id: &str) -> Put {
        Put {
            id: id.into(),
            surface: surface.into(),
            content: Content::Kind(SourceKind::Clock {
                face: ClockFace::Analog,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: Some(0.9),
            blend: None,
            hours: None,
            sound: None,
        }
    }

    #[test]
    fn ambient_scene_survives_opening_another_show() {
        let mut prev_proj = demo_project();
        let mut door_surf = prev_proj.surfaces[0].clone();
        door_surf.id = "door-frame".into();
        prev_proj.surfaces.push(door_surf);

        let mut prev = Editor::new(prev_proj, None);
        prev.edit(|p| p.ambient.enabled = true);
        prev.ambient_put(put_clock("door-frame", "hall-piece"))
            .unwrap();

        let mut next_proj = Project::default();
        let mut out = demo_project().outputs[0].clone();
        out.id = "main-proj".into();
        out.enabled = true;
        next_proj.outputs.push(out);

        let mut next = Editor::new(next_proj, None);
        next.preserve_room_ambient_from(&prev);

        assert!(next.project.ambient.enabled);
        assert_eq!(next.project.ambient.pieces.len(), 1);
        assert_eq!(next.project.ambient.pieces[0].id, "hall-piece");
        let src_id = &next.project.ambient.pieces[0].source;
        assert!(next.project.source(src_id).is_some());
        let carried_surf = next.project.surface("door-frame").unwrap();
        assert_eq!(carried_surf.output, "main-proj");
    }

    #[test]
    fn room_ambient_round_trips_through_toml_file() {
        let p = demo_project();
        let mut e = Editor::new(p, None);
        e.edit(|proj| proj.ambient.enabled = true);
        let target = e.project.surfaces[0].id.clone();
        e.ambient_put(put_clock(&target, "p1")).unwrap();
        let captured = RoomAmbient::capture(&e.project).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("ambient-room.toml");
        captured.save_to_path(&file).unwrap();
        let reloaded = RoomAmbient::load_from_path(&file).unwrap();
        assert_eq!(reloaded, captured);
    }

    #[test]
    fn every_ambient_edit_keeps_the_room_file_and_a_restart_takes_it_back() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("ambient-room.toml");
        let mut e = Editor::new(demo_project(), None);
        assert!(!e.use_room_file(file.clone()), "nothing kept yet");
        let target = e.project.surfaces[0].id.clone();
        e.ambient_put(put_clock(&target, "lamp-clock")).unwrap();
        e.ambient_settings(|a| a.enabled = true);
        let kept = RoomAmbient::load_from_path(&file).unwrap();
        assert!(kept.ambient.enabled);
        assert_eq!(kept.ambient.pieces[0].id, "lamp-clock");
        assert_eq!(kept.outputs.len(), 1, "the clock's projector goes with it");

        // The app starts again with the same show, saved before the clock went on.
        let mut restarted = Editor::new(demo_project(), None);
        assert!(restarted.use_room_file(file.clone()));
        assert_eq!(restarted.project.ambient.pieces.len(), 1);
        assert!(restarted.project.ambient.enabled);
        assert!(!restarted.dirty, "the room's scene is not an unsaved edit");

        // Taking every piece out and switching it off leaves an empty room for next time.
        restarted.ambient_clear();
        let cleared = RoomAmbient::load_from_path(&file).unwrap();
        assert!(cleared.ambient.pieces.is_empty());
        // Undo and redo keep the room too.
        assert!(restarted.undo());
        let back = RoomAmbient::load_from_path(&file).unwrap();
        assert_eq!(back.ambient.pieces.len(), 1);
        assert!(restarted.redo());
        restarted.ambient_settings(|a| a.enabled = false);
        let empty = RoomAmbient::load_from_path(&file).unwrap();
        assert!(empty.ambient.pieces.is_empty() && !empty.ambient.enabled);
        let mut again = Editor::new(demo_project(), None);
        assert!(!again.use_room_file(file));
    }

    #[test]
    fn a_damaged_room_file_is_set_aside_and_the_last_good_room_comes_back() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("ambient-room.toml");
        let mut e = Editor::new(demo_project(), None);
        e.use_room_file(file.clone());
        let target = e.project.surfaces[0].id.clone();
        e.ambient_put(put_clock(&target, "hall-clock")).unwrap();
        // A good start keeps a copy.
        assert!(Editor::new(demo_project(), None).use_room_file(file.clone()));

        // Bytes that are not text, as a disk that lost power leaves them.
        std::fs::write(&file, [0_u8, 0xff, 0xfe, 0]).unwrap();
        let mut hurt = Editor::new(demo_project(), None);
        assert!(hurt.use_room_file(file.clone()));
        assert_eq!(hurt.project.ambient.pieces[0].id, "hall-clock");
        assert!(hurt.status.contains("damaged"), "{}", hurt.status);
        assert!(hurt.room_health().iter().any(|l| l.contains("damaged")));
        let aside = tmp.path().join("ambient-room.unreadable.toml");
        assert_eq!(std::fs::read(&aside).unwrap(), [0_u8, 0xff, 0xfe, 0]);
        // The next change is kept as ever, and the next start says nothing.
        hurt.ambient_settings(|a| a.enabled = true);
        let mut well = Editor::new(demo_project(), None);
        assert!(well.use_room_file(file));
        assert!(!well.room_health().iter().any(|l| l.contains("damaged")));
        assert!(aside.exists());
    }

    #[test]
    fn a_room_file_the_system_refuses_is_never_written_over() {
        // A folder of its name is the refusal every system gives alike.
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("ambient-room.toml");
        std::fs::create_dir(&file).unwrap();
        let mut e = Editor::new(demo_project(), None);
        assert!(!e.use_room_file(file.clone()));
        assert_eq!(e.room_file, None);
        let said = e.room_health().join(" ");
        assert!(
            said.contains("not") && said.contains("start lumap again"),
            "{said}"
        );
        e.ambient_settings(|a| a.enabled = true);
        assert!(file.is_dir());
    }

    #[test]
    fn a_new_show_in_the_same_room_keeps_the_room_and_its_projector() {
        let tmp = tempfile::tempdir().unwrap();
        let rooms = tmp.path().join("rooms");
        let mut prev = Editor::new(demo_project(), None);
        prev.use_rooms(rooms.clone());
        let file = super::super::rooms::scene_file(&rooms, &prev.room().unwrap().id);
        let target = prev.project.surfaces[0].id.clone();
        prev.ambient_put(put_clock(&target, "hall-clock")).unwrap();

        // What File > New makes: an empty show, given the old one's room.
        let mut fresh = Editor::new(Project::default(), None);
        fresh.preserve_room_ambient_from(&prev);
        assert_eq!(fresh.room_file.as_deref(), Some(file.as_path()));
        assert_eq!(fresh.room(), prev.room());
        assert_eq!(fresh.project.ambient.pieces[0].id, "hall-clock");
        let surface = fresh.project.surface(&target).unwrap();
        assert!(fresh.project.output(&surface.output).is_some());
        assert!(
            fresh.project.validate().iter().all(|i| !i.error),
            "{:?}",
            fresh.project.validate()
        );
        // A show with its own pieces keeps them.
        let mut own = Editor::new(demo_project(), None);
        own.ambient_put(put_clock(&target, "own-clock")).unwrap();
        own.preserve_room_ambient_from(&prev);
        assert_eq!(own.project.ambient.pieces.len(), 1);
        assert_eq!(own.project.ambient.pieces[0].id, "own-clock");
        // A show of a room this computer does not know gets neither the scene nor the
        // projector, and writes no room's file (`rooms_tests.rs` goes to known ones and back).
        let mut elsewhere = Editor::new(Project::default(), None);
        elsewhere.project.room = Some("garage-7f3k2a".into());
        elsewhere.preserve_room_ambient_from(&prev);
        assert!(elsewhere.project.ambient.pieces.is_empty());
        assert!(elsewhere.project.outputs.is_empty());
        assert_eq!(elsewhere.room_file, None);
    }

    #[test]
    fn companion_placements_pins_followers_and_night_mode_persist_at_room_level() {
        use lumap_core::companion::ambient::AmbientOp;
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("ambient-room.toml");
        let mut e = Editor::new(demo_project(), None);
        assert!(!e.use_room_file(file.clone()));
        e.edit(|p| {
            p.companion.enabled = true;
            p.companion.allow_ambient_edits = true;
        });
        let surf_id = e.project.surfaces[0].id.clone();

        // Companion puts a clock on the wall, pins a reminder, pins a follower, and enables wind-down.
        let choice = crate::state::ambient_ask::ambient_choices()
            .into_iter()
            .find(|c| c.name == "clock")
            .unwrap();
        assert!(e.apply_companion_ambient(&AmbientOp::Put {
            choice,
            surface: surf_id.clone(),
            zone: None,
        }));
        let pin = e
            .add_memory_pin(&surf_id, [0.5, 0.5], "Lock back door", None, None, None)
            .unwrap();
        let slot_id = e.add_follower_slot("Companion screen", "__companion__");
        e.pin_follower_slot(&slot_id, Some(&surf_id));
        e.set_night_mode(true);

        // Opening a brand-new show keeps all four room-mode domains automatically.
        let mut restarted = Editor::new(demo_project(), None);
        assert!(restarted.use_room_file(file));
        assert_eq!(restarted.project.ambient.pieces.len(), 1);
        assert_eq!(restarted.project.ambient.pieces[0].surface, surf_id);
        assert_eq!(restarted.project.memory_pins.pins.len(), 1);
        assert_eq!(restarted.project.memory_pins.pins[0].id, pin.pin.id);
        assert_eq!(restarted.project.followers.slots.len(), 1);
        assert_eq!(
            restarted.project.followers.slots[0]
                .pinned_surface
                .as_deref(),
            Some(surf_id.as_str())
        );
        assert!(restarted.project.night_mode.enabled);
    }
}
