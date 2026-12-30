//! Session runtime, undoable recall, and 400 ms crossfade for saved custom Atmospheres.

use super::Editor;
use lumap_core::ambient_snapshots::{
    apply_custom_atmosphere, capture_custom_atmosphere, read_custom_atmospheres,
    write_custom_atmospheres, CrossfadeStep, CustomAtmosphere, SnapshotCrossfade,
    DEFAULT_SNAPSHOT_CROSSFADE_MS,
};
use lumap_core::follower::FollowerConfig;
use lumap_core::project::{Ambient, Piece, Project, Source, OWN_SOURCE};
use lumap_core::undo::Command;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Default)]
struct SnapshotRuntime {
    crossfade: Option<SnapshotCrossfade>,
}

fn snapshot_store() -> &'static Mutex<HashMap<u64, SnapshotRuntime>> {
    static STORE: OnceLock<Mutex<HashMap<u64, SnapshotRuntime>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = snapshot_store().lock() {
        guard.remove(&session_id);
    }
}

fn with_snapshot_rt<R>(session_id: u64, f: impl FnOnce(&SnapshotRuntime) -> R) -> R {
    let Ok(guard) = snapshot_store().lock() else {
        return f(&SnapshotRuntime::default());
    };
    match guard.get(&session_id) {
        Some(rt) => f(rt),
        None => f(&SnapshotRuntime::default()),
    }
}

fn with_snapshot_rt_mut<R>(session_id: u64, f: impl FnOnce(&mut SnapshotRuntime) -> R) -> R {
    let Ok(mut guard) = snapshot_store().lock() else {
        let mut fallback = SnapshotRuntime::default();
        return f(&mut fallback);
    };
    let rt = guard.entry(session_id).or_default();
    f(rt)
}

#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
struct RecallAtmosphereCmd {
    before_ambient: Ambient,
    after_ambient: Ambient,
    before_own: Vec<Source>,
    after_own: Vec<Source>,
    before_followers: FollowerConfig,
    after_followers: FollowerConfig,
    before_night_enabled: bool,
    after_night_enabled: bool,
    before_hide_pins: bool,
    after_hide_pins: bool,
}

fn own_sources(project: &Project) -> Vec<Source> {
    project
        .sources
        .iter()
        .filter(|s| s.id.starts_with(OWN_SOURCE))
        .cloned()
        .collect()
}

fn replace_own_sources(sources: &mut Vec<Source>, own: &[Source]) {
    sources.retain(|s| !s.id.starts_with(OWN_SOURCE));
    for s in own {
        if !sources.iter().any(|cur| cur.id == s.id) {
            sources.push(s.clone());
        }
    }
}

impl Command<Project> for RecallAtmosphereCmd {
    fn apply(&self, p: &mut Project) {
        p.ambient = self.after_ambient.clone();
        replace_own_sources(&mut p.sources, &self.after_own);
        p.followers = self.after_followers.clone();
        p.night_mode.enabled = self.after_night_enabled;
        p.memory_pins.hide_during_show = self.after_hide_pins;
    }

    fn revert(&self, p: &mut Project) {
        p.ambient = self.before_ambient.clone();
        replace_own_sources(&mut p.sources, &self.before_own);
        p.followers = self.before_followers.clone();
        p.night_mode.enabled = self.before_night_enabled;
        p.memory_pins.hide_during_show = self.before_hide_pins;
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[derive(Debug, Clone)]
struct SaveAtmosphereListCmd {
    before: Vec<CustomAtmosphere>,
    after: Vec<CustomAtmosphere>,
}

impl Command<Project> for SaveAtmosphereListCmd {
    fn apply(&self, p: &mut Project) {
        write_custom_atmospheres(p, &self.after);
    }

    fn revert(&self, p: &mut Project) {
        write_custom_atmospheres(p, &self.before);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Returns all saved custom Atmospheres stored in the project.
    #[must_use]
    pub fn custom_atmospheres(&self) -> Vec<CustomAtmosphere> {
        read_custom_atmospheres(&self.project)
    }

    /// Captures the live room layout (including Companion-placed pieces, follower pins,
    /// wind-down toggle, and sound mute) as a named custom Atmosphere (undoable).
    pub fn save_room_as_atmosphere(&mut self, name: &str) -> CustomAtmosphere {
        let before = self.custom_atmospheres();
        let snap = capture_custom_atmosphere(&self.project, name, &before);
        let mut after = before.clone();
        after.push(snap.clone());
        write_custom_atmospheres(&mut self.project, &after);
        self.history.push_applied(
            Some(format!("Save room as Atmosphere \"{}\"", snap.name)),
            Box::new(SaveAtmosphereListCmd { before, after }),
        );
        self.history.commit();
        self.dirty = true;
        self.remote_dirty = true;
        self.keep_room_ambient();
        self.status = format!("Saved Atmosphere \"{}\"", snap.name);
        snap
    }

    /// Deletes a saved custom Atmosphere by `id` (undoable). Returns `true` if removed.
    pub fn delete_custom_atmosphere(&mut self, id: &str) -> bool {
        let before = self.custom_atmospheres();
        let mut after = before.clone();
        let prev_len = after.len();
        after.retain(|a| a.id != id);
        if after.len() == prev_len {
            return false;
        }
        write_custom_atmospheres(&mut self.project, &after);
        self.history.push_applied(
            Some("Delete saved Atmosphere".into()),
            Box::new(SaveAtmosphereListCmd { before, after }),
        );
        self.history.commit();
        self.dirty = true;
        self.remote_dirty = true;
        self.keep_room_ambient();
        true
    }

    /// Recalls a saved custom Atmosphere by `id` as one undoable edit with a 400 ms crossfade.
    pub fn recall_custom_atmosphere(&mut self, id: &str, now_secs: f64) -> Result<(), String> {
        self.recall_custom_atmosphere_with_duration(id, now_secs, DEFAULT_SNAPSHOT_CROSSFADE_MS)
    }

    /// Recalls a saved custom Atmosphere by `id` over `duration_ms` (`300..=500` ms) as an
    /// undoable edit.
    pub fn recall_custom_atmosphere_with_duration(
        &mut self,
        id: &str,
        now_secs: f64,
        duration_ms: u32,
    ) -> Result<(), String> {
        let list = self.custom_atmospheres();
        let snap = list
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or_else(|| format!("Saved Atmosphere {id:?} was not found."))?;
        let from_pieces = self.project.ambient.pieces.clone();

        let before_ambient = self.project.ambient.clone();
        let before_own = own_sources(&self.project);
        let before_followers = self.project.followers.clone();
        let before_night_enabled = self.project.night_mode.enabled;
        let before_hide_pins = self.project.memory_pins.hide_during_show;

        apply_custom_atmosphere(&mut self.project, &snap);

        let after_ambient = self.project.ambient.clone();
        let after_own = own_sources(&self.project);
        let after_followers = self.project.followers.clone();
        let after_night_enabled = self.project.night_mode.enabled;
        let after_hide_pins = self.project.memory_pins.hide_during_show;

        self.history.push_applied(
            Some(format!("Recall Atmosphere \"{}\"", snap.name)),
            Box::new(RecallAtmosphereCmd {
                before_ambient,
                after_ambient,
                before_own,
                after_own,
                before_followers,
                after_followers,
                before_night_enabled,
                after_night_enabled,
                before_hide_pins,
                after_hide_pins,
            }),
        );
        self.history.commit();

        let to_pieces = self.project.ambient.pieces.clone();
        with_snapshot_rt_mut(self.session_id, |rt| {
            let mut xf = SnapshotCrossfade::new(&snap.id, from_pieces, to_pieces, duration_ms);
            let _ = xf.step_snapshot_crossfade(now_secs);
            rt.crossfade = Some(xf);
        });

        self.dirty = true;
        self.remote_dirty = true;
        self.open_new_sources();
        self.sync_live_sources();
        self.invalidate_frame_scenes();
        if self.wall_can_be_borrowed() {
            self.ambient_show(true);
        }
        if self.show_mode {
            self.autosave_now();
        }
        self.keep_room_ambient();
        let _ = self.play_widget_event_sfx(
            None,
            None,
            lumap_core::spatial_grab::SpatialSoundEvent::LayoutRecall,
        );
        self.status = format!("Atmosphere \"{}\" recalled", snap.name);
        Ok(())
    }

    /// Advances any active Atmosphere recall crossfade using monotonic `now_secs`.
    pub fn step_snapshot_crossfade(&mut self, now_secs: f64) -> Option<CrossfadeStep> {
        let step = with_snapshot_rt_mut(self.session_id, |rt| {
            let xf = rt.crossfade.as_mut()?;
            let step = xf.step_snapshot_crossfade(now_secs);
            if step.completed || !xf.is_active() {
                rt.crossfade = None;
            }
            Some(step)
        });
        if step.is_some_and(|s| s.moving || s.completed) {
            self.invalidate_frame_scenes();
        }
        step
    }

    /// Advances any active Atmosphere recall crossfade by fixed `dt_secs` (`crossfade_ticks`).
    pub fn crossfade_ticks(&mut self, dt_secs: f64) -> Option<CrossfadeStep> {
        let step = with_snapshot_rt_mut(self.session_id, |rt| {
            let xf = rt.crossfade.as_mut()?;
            let step = xf.crossfade_ticks(dt_secs);
            if step.completed || !xf.is_active() {
                rt.crossfade = None;
            }
            Some(step)
        });
        if step.is_some_and(|s| s.moving || s.completed) {
            self.invalidate_frame_scenes();
        }
        step
    }

    /// Returns the active crossfade state if an Atmosphere recall is currently transitioning.
    #[must_use]
    pub fn active_snapshot_crossfade(&self) -> Option<SnapshotCrossfade> {
        with_snapshot_rt(self.session_id, |rt| rt.crossfade.clone())
    }

    /// Returns blended wall pieces during an active 400 ms recall crossfade, or `None` when settled.
    #[must_use]
    pub fn snapshot_crossfaded_pieces(&self) -> Option<Vec<Piece>> {
        with_snapshot_rt(self.session_id, |rt| {
            rt.crossfade
                .as_ref()
                .filter(|xf| xf.is_active())
                .map(SnapshotCrossfade::interpolated_pieces)
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::follower::FollowerSlot;
    use lumap_core::project::{demo_project, ClockFace, SourceKind};

    #[test]
    fn save_recall_delete_and_undo_400ms_crossfade_round_trip() {
        let mut p = demo_project();
        p.followers.slots.push(FollowerSlot {
            id: "primary".into(),
            name: "Main".into(),
            source: "grid".into(),
            surfaces: Vec::new(),
            pinned_surface: Some("wall-left".into()),
        });
        let mut ed = Editor::new(p, None);
        let _ = ed.ambient_put(crate::state::ambient::Put {
            id: "clock".into(),
            surface: "wall-left".into(),
            content: crate::state::ambient::Content::Kind(SourceKind::Clock {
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
        });
        ed.set_night_mode(true);

        let snap = ed.save_room_as_atmosphere("Work mode");
        assert_eq!(ed.custom_atmospheres().len(), 1);
        assert_eq!(snap.name, "Work mode");

        // Change room state before recalling.
        ed.ambient_clear();
        ed.set_night_mode(false);
        ed.unpin_follower_slot("primary");
        assert!(ed.project.ambient.pieces.is_empty());

        // Recall with 400 ms crossfade.
        ed.recall_custom_atmosphere(&snap.id, 10.0).unwrap();
        assert_eq!(ed.project.ambient.pieces.len(), 1);
        assert!(ed.project.night_mode.enabled);
        assert_eq!(
            ed.project
                .followers
                .slot("primary")
                .unwrap()
                .pinned_surface
                .as_deref(),
            Some("wall-left")
        );
        assert!(ed.active_snapshot_crossfade().is_some());

        let mid = ed.crossfade_ticks(0.2).unwrap();
        assert!(mid.moving && !mid.completed);
        let end = ed.crossfade_ticks(0.2).unwrap();
        assert!(end.completed);
        assert!(ed.active_snapshot_crossfade().is_none());

        // Undo reverts recall cleanly.
        assert!(ed.undo());
        assert!(ed.project.ambient.pieces.is_empty());
        assert!(!ed.project.night_mode.enabled);

        // Delete removes saved snapshot cleanly.
        assert!(ed.delete_custom_atmosphere(&snap.id));
        assert!(ed.custom_atmospheres().is_empty());
    }
}
