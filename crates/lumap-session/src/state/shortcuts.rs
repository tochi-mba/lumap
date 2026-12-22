//! Session state, undoable CRUD, key revocation/regeneration, anti-bounce cooldown,
//! and spatial chime confirmation for scoped [`RoomShortcut`] NFC stickers and deep links.

use super::Editor;
use lumap_core::project::Project;
use lumap_core::shortcuts::{
    cooldown_elapsed, fresh_shortcut_id, fresh_shortcut_secret, read_room_shortcuts,
    verify_shortcut_secret, write_room_shortcuts, RoomShortcut, ShortcutTarget,
    DEFAULT_SHORTCUT_RATE_LIMIT_MS,
};
use lumap_core::spatial_grab::SpatialSoundEvent;
use lumap_core::undo::Command;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Rejection reason when triggering a [`RoomShortcut`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutReject {
    /// No shortcut with that id exists.
    NotFound,
    /// The shortcut has been revoked or disabled.
    Disabled,
    /// The supplied secret token did not match.
    InvalidSecret,
    /// Target execution failed (e.g. missing Atmosphere or Cue).
    TargetFailed,
}

impl ShortcutReject {
    /// Plain-English error message suitable for HTTP responses and toasts.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::NotFound => "Room shortcut not found.",
            Self::Disabled => "This shortcut has been revoked or disabled.",
            Self::InvalidSecret => "Invalid shortcut key.",
            Self::TargetFailed => "Shortcut target could not be run.",
        }
    }
}

/// Result of calling [`Editor::trigger_room_shortcut`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutTriggerOutcome {
    /// Shortcut id.
    pub id: String,
    /// Shortcut display label.
    pub label: String,
    /// True when the tap was suppressed by the anti-bounce cooldown window.
    pub debounced: bool,
    /// Plain-English confirmation or cooldown notice.
    pub message: String,
    /// Wall surface id where the spatial `LayoutRecall` chime played.
    pub target_surface: Option<String>,
}

fn cooldown_store() -> &'static Mutex<HashMap<(u64, String), u64>> {
    static STORE: OnceLock<Mutex<HashMap<(u64, String), u64>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone)]
struct SaveShortcutsCmd {
    before: Vec<RoomShortcut>,
    after: Vec<RoomShortcut>,
}

impl Command<Project> for SaveShortcutsCmd {
    fn apply(&self, p: &mut Project) {
        write_room_shortcuts(p, &self.after);
    }

    fn revert(&self, p: &mut Project) {
        write_room_shortcuts(p, &self.before);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// Returns all persisted scoped [`RoomShortcut`] entries.
    #[must_use]
    pub fn room_shortcuts(&self) -> Vec<RoomShortcut> {
        read_room_shortcuts(&self.project)
    }

    /// Creates a new scoped [`RoomShortcut`] with a fresh secret token (undoable).
    pub fn create_room_shortcut(
        &mut self,
        label: &str,
        target: &ShortcutTarget,
        rate_limit_ms: Option<u64>,
    ) -> Result<RoomShortcut, String> {
        let clean_target = target.sanitised();
        if !clean_target.is_valid() {
            return Err("Pick a valid shortcut target first.".into());
        }
        let before = self.room_shortcuts();
        let clean_label = if label.trim().is_empty() {
            clean_target.describe()
        } else {
            label.trim().to_string()
        };
        let entry = RoomShortcut {
            id: fresh_shortcut_id(&before, &clean_label),
            label: clean_label,
            secret_token: fresh_shortcut_secret(),
            target: clean_target,
            enabled: true,
            rate_limit_ms: rate_limit_ms.unwrap_or(DEFAULT_SHORTCUT_RATE_LIMIT_MS),
        }
        .sanitised();

        let mut after = before.clone();
        after.push(entry.clone());
        self.commit_room_shortcuts(
            format!("Create shortcut \"{}\"", entry.label),
            before,
            after,
        );
        Ok(entry)
    }

    /// Revokes/disables a shortcut so its existing NFC tag or URL stops working immediately (undoable).
    pub fn revoke_room_shortcut(&mut self, id: &str) -> bool {
        let before = self.room_shortcuts();
        let mut after = before.clone();
        let Some(sc) = after.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        sc.enabled = false;
        let lbl = sc.label.clone();
        self.commit_room_shortcuts(format!("Revoke shortcut \"{lbl}\""), before, after);
        true
    }

    /// Re-enables or disables a shortcut without rotating its secret token (undoable).
    pub fn set_room_shortcut_enabled(&mut self, id: &str, enabled: bool) -> bool {
        let before = self.room_shortcuts();
        let mut after = before.clone();
        let Some(sc) = after.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        if sc.enabled == enabled {
            return true;
        }
        sc.enabled = enabled;
        let verb = if enabled { "Enable" } else { "Disable" };
        let lbl = sc.label.clone();
        self.commit_room_shortcuts(format!("{verb} shortcut \"{lbl}\""), before, after);
        true
    }

    /// Regenerates a shortcut's secret token and re-enables it, invalidating old NFC tags (undoable).
    pub fn regenerate_room_shortcut_secret(&mut self, id: &str) -> Option<String> {
        let before = self.room_shortcuts();
        let mut after = before.clone();
        let sc = after.iter_mut().find(|s| s.id == id)?;
        let fresh = fresh_shortcut_secret();
        sc.secret_token.clone_from(&fresh);
        sc.enabled = true;
        let lbl = sc.label.clone();
        self.commit_room_shortcuts(format!("Regenerate key for \"{lbl}\""), before, after);
        Some(fresh)
    }

    /// Deletes a shortcut from the project (undoable).
    pub fn delete_room_shortcut(&mut self, id: &str) -> bool {
        let before = self.room_shortcuts();
        let mut after = before.clone();
        let prev = after.len();
        after.retain(|s| s.id != id);
        if after.len() == prev {
            return false;
        }
        self.commit_room_shortcuts("Delete room shortcut".into(), before, after);
        true
    }

    /// Validates `secret`, enforces the per-shortcut anti-bounce cooldown (`now_ms`), runs
    /// the single mapped [`ShortcutTarget`], and plays a subtle `LayoutRecall` chime.
    pub fn trigger_room_shortcut(
        &mut self,
        id: &str,
        secret: &str,
        now_ms: u64,
    ) -> Result<ShortcutTriggerOutcome, ShortcutReject> {
        let shortcuts = self.room_shortcuts();
        let Some(sc) = shortcuts.into_iter().find(|s| s.id == id) else {
            return Err(ShortcutReject::NotFound);
        };
        if !sc.enabled {
            return Err(ShortcutReject::Disabled);
        }
        if !verify_shortcut_secret(&sc, secret) {
            return Err(ShortcutReject::InvalidSecret);
        }

        let key = (self.session_id, sc.id.clone());
        let allowed = if let Ok(mut guard) = cooldown_store().lock() {
            let last = guard.get(&key).copied();
            if cooldown_elapsed(last, now_ms, sc.rate_limit_ms) {
                guard.insert(key, now_ms);
                true
            } else {
                false
            }
        } else {
            true
        };

        if !allowed {
            return Ok(ShortcutTriggerOutcome {
                id: sc.id,
                label: sc.label.clone(),
                debounced: true,
                message: format!("{} ignored during cooldown", sc.label),
                target_surface: None,
            });
        }

        let now_s = self.sources.time();
        let target_surface = self.resolve_shortcut_surface(&sc.target);
        if !self.execute_shortcut_target(&sc.target, now_s) {
            return Err(ShortcutReject::TargetFailed);
        }
        let _ = self.play_widget_event_sfx(
            target_surface.as_deref(),
            None,
            SpatialSoundEvent::LayoutRecall,
        );
        let msg = format!("Shortcut: {}", sc.label);
        self.status.clone_from(&msg);
        self.remote_dirty = true;
        Ok(ShortcutTriggerOutcome {
            id: sc.id,
            label: sc.label,
            debounced: false,
            message: msg,
            target_surface,
        })
    }

    fn resolve_shortcut_surface(&self, target: &ShortcutTarget) -> Option<String> {
        match target {
            ShortcutTarget::TriggerWallButton(btn_id) => self
                .wall_buttons_config()
                .buttons
                .into_iter()
                .find(|b| b.id == *btn_id)
                .map(|b| b.surface_id),
            ShortcutTarget::RecallAtmosphere(atmo_id) => self
                .custom_atmospheres()
                .into_iter()
                .find(|a| a.id == *atmo_id)
                .and_then(|a| a.pieces.first().map(|p| p.surface.clone()))
                .or_else(|| self.project.surfaces.first().map(|s| s.id.clone())),
            _ => self.project.surfaces.first().map(|s| s.id.clone()),
        }
    }

    fn execute_shortcut_target(&mut self, target: &ShortcutTarget, now_s: f64) -> bool {
        match target {
            ShortcutTarget::RecallAtmosphere(atmo_id) => {
                self.recall_custom_atmosphere(atmo_id, now_s).is_ok()
            }
            ShortcutTarget::CueGo(Some(cue_id)) => self.cue_go_id(cue_id, now_s),
            ShortcutTarget::CueGo(None) => self.cue_go_with_countdown(None, now_s),
            ShortcutTarget::ToggleFocus => {
                let _ = self.toggle_focus();
                true
            }
            ShortcutTarget::SetWindDown(on) => {
                let _ = self.set_night_mode(*on);
                true
            }
            ShortcutTarget::ToggleBlackout => self.toggle_blackout(now_s),
            ShortcutTarget::PathLight => {
                let next = !self.project.night_mode.orientation_sliver;
                let _ = self.edit_night_mode("Toggle path light", |cfg| {
                    cfg.orientation_sliver = next;
                });
                self.wake_from_sleep(now_s);
                true
            }
            // Not `trigger_wall_button`, which says only that the button is there: one that did
            // nothing (it may not start a recording) must not be answered as if it ran.
            ShortcutTarget::TriggerWallButton(btn_id) => {
                let buttons = self.wall_buttons_config().buttons;
                let Some(button) = buttons.into_iter().find(|b| b.id == *btn_id) else {
                    return false;
                };
                match self.execute_wall_rule_action(&button.action, now_s) {
                    Ok(()) => true,
                    Err(why) => {
                        self.status = why;
                        false
                    }
                }
            }
        }
    }

    fn commit_room_shortcuts(
        &mut self,
        label: String,
        before: Vec<RoomShortcut>,
        after: Vec<RoomShortcut>,
    ) {
        write_room_shortcuts(&mut self.project, &after);
        self.history
            .push_applied(Some(label), Box::new(SaveShortcutsCmd { before, after }));
        self.history.commit();
        self.dirty = true;
        self.remote_dirty = true;
        self.keep_room_ambient();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Piece};

    #[test]
    fn scoped_shortcuts_enforce_secret_revocation_regeneration_and_cooldown() {
        let mut editor = Editor::new(demo_project(), None);
        let sc = editor
            .create_room_shortcut("Focus / DND", &ShortcutTarget::ToggleFocus, None)
            .unwrap();
        assert_eq!(sc.rate_limit_ms, DEFAULT_SHORTCUT_RATE_LIMIT_MS);
        assert!(!editor.is_focus_active());

        // Wrong secret rejected without toggling Focus.
        assert_eq!(
            editor.trigger_room_shortcut(&sc.id, "wrong-secret", 10_000),
            Err(ShortcutReject::InvalidSecret)
        );
        assert!(!editor.is_focus_active());

        // Valid secret toggles Focus once.
        let ok = editor
            .trigger_room_shortcut(&sc.id, &sc.secret_token, 10_000)
            .unwrap();
        assert!(!ok.debounced);
        assert!(editor.is_focus_active());

        // Anti-bounce cooldown (< 1500 ms) ignores double-tap so Focus is not double-toggled.
        let bounced = editor
            .trigger_room_shortcut(&sc.id, &sc.secret_token, 10_500)
            .unwrap();
        assert!(bounced.debounced);
        assert!(editor.is_focus_active());

        // After cooldown elapses (>= 1500 ms), second tap toggles Focus back off.
        let second = editor
            .trigger_room_shortcut(&sc.id, &sc.secret_token, 11_600)
            .unwrap();
        assert!(!second.debounced);
        assert!(!editor.is_focus_active());

        // Regenerate invalidates old secret immediately.
        let next_secret = editor.regenerate_room_shortcut_secret(&sc.id).unwrap();
        assert_ne!(next_secret, sc.secret_token);
        assert_eq!(
            editor.trigger_room_shortcut(&sc.id, &sc.secret_token, 20_000),
            Err(ShortcutReject::InvalidSecret)
        );
        assert!(editor
            .trigger_room_shortcut(&sc.id, &next_secret, 20_000)
            .is_ok());

        // Revoking disables shortcut immediately; undo restores.
        assert!(editor.revoke_room_shortcut(&sc.id));
        assert_eq!(
            editor.trigger_room_shortcut(&sc.id, &next_secret, 25_000),
            Err(ShortcutReject::Disabled)
        );
        assert!(editor.undo());
        assert!(editor
            .trigger_room_shortcut(&sc.id, &next_secret, 25_000)
            .is_ok());
    }

    #[test]
    fn shortcuts_execute_atmosphere_wind_down_path_light_and_blackout() {
        let mut p = demo_project();
        p.ambient.put(Piece::new("clock", "wall-left", "grid"));
        let mut editor = Editor::new(p, None);
        let atmo = editor.save_room_as_atmosphere("Bedtime");
        editor.ambient_clear();

        let sc_atmo = editor
            .create_room_shortcut(
                "Bedtime",
                &ShortcutTarget::RecallAtmosphere(atmo.id.clone()),
                None,
            )
            .unwrap();
        let sc_wind = editor
            .create_room_shortcut("Wind Down", &ShortcutTarget::SetWindDown(true), None)
            .unwrap();
        let sc_path = editor
            .create_room_shortcut("Path Light", &ShortcutTarget::PathLight, None)
            .unwrap();
        let sc_blackout = editor
            .create_room_shortcut("Blackout", &ShortcutTarget::ToggleBlackout, None)
            .unwrap();

        editor
            .trigger_room_shortcut(&sc_atmo.id, &sc_atmo.secret_token, 1000)
            .unwrap();
        assert_eq!(editor.project.ambient.pieces.len(), 1);

        editor
            .trigger_room_shortcut(&sc_wind.id, &sc_wind.secret_token, 2000)
            .unwrap();
        assert!(editor.project.night_mode.enabled);

        editor
            .trigger_room_shortcut(&sc_path.id, &sc_path.secret_token, 3000)
            .unwrap();
        assert!(editor.project.night_mode.orientation_sliver);

        editor
            .trigger_room_shortcut(&sc_blackout.id, &sc_blackout.secret_token, 4000)
            .unwrap();
        assert!(editor.project.blackout);
    }
}
