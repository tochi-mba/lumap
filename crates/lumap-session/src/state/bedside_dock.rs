//! Session-level Bedside Nightstand Dock actions, undoable Path Light trigger, and 1-click
//! "Night stand-up path light" rule preset installer.

use super::Editor;
use lumap_core::bedside_dock::{
    night_standup_path_light_preset, NightstandDockConfig, PathLightConfig,
    DEFAULT_PATH_LIGHT_DURATION_SECS, MAX_PATH_LIGHT_LUMINANCE, NIGHT_STANDUP_HONEST_NOTE,
};
use lumap_core::last_light::{ClockTime, LastLightConfig};
use lumap_core::project::Project;
use lumap_core::undo::Command;

#[derive(Debug, Clone)]
struct SetDockExtra {
    before: Option<toml::Value>,
    after: Option<toml::Value>,
}

impl Command<Project> for SetDockExtra {
    fn apply(&self, p: &mut Project) {
        match &self.after {
            Some(v) => {
                p.extra.insert(
                    lumap_core::bedside_dock::BEDSIDE_DOCK_EXTRA_KEY.into(),
                    v.clone(),
                );
            }
            None => {
                p.extra
                    .remove(lumap_core::bedside_dock::BEDSIDE_DOCK_EXTRA_KEY);
            }
        }
    }
    fn revert(&self, p: &mut Project) {
        match &self.before {
            Some(v) => {
                p.extra.insert(
                    lumap_core::bedside_dock::BEDSIDE_DOCK_EXTRA_KEY.into(),
                    v.clone(),
                );
            }
            None => {
                p.extra
                    .remove(lumap_core::bedside_dock::BEDSIDE_DOCK_EXTRA_KEY);
            }
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Live snapshot published to `/api/dock` and Phone Remote Nightstand Dock.
#[allow(clippy::struct_excessive_bools)] // Flat snapshot mirroring DockState wire DTO
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DockSnapshot {
    /// Current OLED dimmer level (`0.05..=1.0`).
    pub oled_dimmer: f32,
    /// Accidental-tap guard on Blackout (`true` = requires hold or double-tap).
    pub accidental_tap_guard: bool,
    /// True when Evening Wind-Down is active.
    pub wind_down: bool,
    /// True when it is on and waits for a show to end.
    pub wind_down_waiting: bool,
    /// True while a show plays (live, or rehearsed while editing), where no Path Light shows.
    pub live_show: bool,
    /// True when room audio + companion voice are muted.
    pub muted: bool,
    /// True when 60-second Path Light is active.
    pub path_light_active: bool,
    /// Remaining seconds for Path Light (`0.0` when off).
    pub path_light_remaining_secs: f64,
    /// True when projector blackout is engaged.
    pub blackout: bool,
    /// True when Last Light morning Sunrise Wake is enabled.
    pub sunrise_wake_enabled: bool,
    /// Formatted Sunrise Wake time (`HH:MM`).
    pub sunrise_wake_time: String,
    /// Sunrise Wake decimal hour (`0.0..24.0`).
    pub sunrise_wake_hour: f64,
    /// True when a visible Last Light piece is on a wall and can run morning Sunrise Wake.
    #[serde(default)]
    pub sunrise_wake_available: bool,
}

impl Editor {
    /// Reads the current [`NightstandDockConfig`] from `project.extra`.
    #[must_use]
    pub fn dock_config(&self) -> NightstandDockConfig {
        NightstandDockConfig::from_project_extra(&self.project)
    }

    /// Saves [`NightstandDockConfig`] as one undoable step.
    pub fn edit_dock_config(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut NightstandDockConfig),
    ) -> bool {
        let mut next = self.dock_config();
        f(&mut next);
        let clean = next.sanitised();
        let before = self
            .project
            .extra
            .get(lumap_core::bedside_dock::BEDSIDE_DOCK_EXTRA_KEY)
            .cloned();
        let mut staged = self.project.clone();
        clean.save_to_project_extra(&mut staged);
        let after = staged
            .extra
            .get(lumap_core::bedside_dock::BEDSIDE_DOCK_EXTRA_KEY)
            .cloned();
        if before == after {
            return false;
        }
        self.project.extra = staged.extra;
        self.history
            .push_applied(Some(label.into()), Box::new(SetDockExtra { before, after }));
        self.history.commit();
        self.dirty = true;
        self.remote_dirty = true;
        true
    }

    /// Undoable Path Light action (`duration_secs = 60`, `max_luminance <= 0.12`, smooth 1.5s
    /// fade-in and 8s fade-out back to sleep darkness).
    pub fn trigger_path_light_action(&mut self, cfg: &PathLightConfig, now: f64) -> bool {
        let clean = cfg.sanitised();
        let _ = self.edit_dock_config("Trigger floor path light", |dock| {
            dock.path_light = clean.clone();
        });
        let dur = if clean.duration_secs.is_finite() {
            clean.duration_secs
        } else {
            DEFAULT_PATH_LIGHT_DURATION_SECS
        };
        let luma = clean.max_luminance.min(MAX_PATH_LIGHT_LUMINANCE);
        self.trigger_path_light(now, dur, luma, clean.warmth, clean.surfaces)
    }

    /// Triggers Path Light from a [`lumap_core::rules::RuleAction::PathLight`].
    pub(super) fn trigger_path_light_from_rule(
        &mut self,
        action: &lumap_core::rules::RuleAction,
        now: f64,
    ) {
        if let lumap_core::rules::RuleAction::PathLight {
            duration_secs,
            max_luminance,
            warmth,
            surfaces,
        } = action
        {
            let mut cfg = self.dock_config().path_light;
            cfg.duration_secs = f64::from(*duration_secs);
            cfg.max_luminance = *max_luminance;
            cfg.warmth = *warmth;
            cfg.surfaces.clone_from(surfaces);
            self.trigger_path_light_action(&cfg, now);
        }
    }

    /// Toggles Mute Room cleanly (silences ambient audio + companion voice).
    pub fn toggle_dock_mute_room(&mut self) -> bool {
        let next_muted = self.project.ambient.sound;
        self.edit_named(
            if next_muted {
                "Mute room"
            } else {
                "Unmute room"
            },
            |p| {
                p.ambient.sound = !next_muted;
            },
        );
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        next_muted
    }

    /// Wires quick Sunrise Wake slider / time picker directly to `last_light`.
    pub fn set_dock_sunrise_wake(&mut self, enabled: bool, hour: u8, minute: u8) -> bool {
        let mut cfg = LastLightConfig::from_project_extra(&self.project);
        let target = ClockTime::new(hour, minute);
        cfg.wake_me = enabled.then_some(target);
        let changed = self.edit_named("Set Sunrise Wake time", |p| {
            cfg.save_to_project_extra(p);
        });
        if changed {
            self.remote_dirty = true;
            self.invalidate_frame_scenes();
        }
        changed
    }

    /// Sets the OLED dock dimmer (`0.05..=1.0`).
    pub fn set_dock_dimmer(&mut self, dimmer: f32) -> bool {
        self.edit_dock_config("Adjust nightstand dimmer", |dock| {
            dock.oled_dimmer = dimmer;
        })
    }

    /// Sets the Blackout accidental-tap guard (`true` = require hold or double-tap).
    pub fn set_dock_tap_guard(&mut self, guard: bool) -> bool {
        self.edit_dock_config("Toggle blackout tap guard", |dock| {
            dock.accidental_tap_guard = guard;
        })
    }

    /// Installs the 1-click **"Night stand-up path light"** IFTTT rule preset and returns
    /// `(rule_id, honest_note)`.
    pub fn add_night_standup_path_light_preset(
        &mut self,
        camera_zone: Option<&str>,
    ) -> (String, &'static str) {
        let preset = night_standup_path_light_preset(camera_zone);
        let id = self.add_rule(preset.rule);
        self.status = format!("Added \"Night stand-up path light\". {NIGHT_STANDUP_HONEST_NOTE}");
        (id, preset.note)
    }

    /// Current Nightstand Dock snapshot at frame-clock `now`.
    #[must_use]
    pub fn dock_snapshot(&self, now: f64) -> DockSnapshot {
        let dock = self.dock_config();
        let ll = LastLightConfig::from_project_extra(&self.project);
        let (wake_enabled, wake_time, wake_hour) = match ll.wake_me {
            Some(t) => (true, t.format_hhmm(), t.decimal_hour()),
            None => (false, "07:00".to_string(), 7.0),
        };
        let night = self.night_status();
        DockSnapshot {
            oled_dimmer: dock.oled_dimmer,
            accidental_tap_guard: dock.accidental_tap_guard,
            wind_down: night.active || self.project.night_mode.enabled,
            live_show: self.a_show_plays(),
            wind_down_waiting: night.phase == super::ambient::NightPhase::WaitingForShow,
            muted: !self.project.ambient.sound,
            path_light_active: self.path_light_level(now) > 1e-4,
            path_light_remaining_secs: self.path_light_remaining_secs(now),
            blackout: self.project.blackout,
            sunrise_wake_enabled: wake_enabled,
            sunrise_wake_time: wake_time,
            sunrise_wake_hour: wake_hour,
            sunrise_wake_available: self.last_light_on_the_wall(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn dock_path_light_is_undoable_and_sunrise_wake_wires_to_last_light() {
        let mut e = Editor::new(demo_project(), None);
        let before_undo = e.history.undo_len();
        assert!(e.trigger_path_light_action(
            &PathLightConfig {
                surfaces: vec!["floor".into()],
                max_luminance: 0.99,
                ..Default::default()
            },
            10.0,
        ));
        assert!(e.history.undo_len() > before_undo);
        assert!(e.path_light_level(15.0) <= MAX_PATH_LIGHT_LUMINANCE + 1e-6);

        assert!(e.set_dock_sunrise_wake(true, 6, 45));
        let snap = e.dock_snapshot(15.0);
        assert!(snap.sunrise_wake_enabled);
        assert_eq!(snap.sunrise_wake_time, "06:45");

        let (rule_id, note) = e.add_night_standup_path_light_preset(Some("bedside"));
        assert!(!rule_id.is_empty());
        assert_eq!(note, NIGHT_STANDUP_HONEST_NOTE);
        assert!(note.contains("infrared camera"));
    }

    #[test]
    fn dock_snapshot_reports_last_light_availability_without_adding_it() {
        let mut e = Editor::new(demo_project(), None);
        let sources_before = e.project.sources.len();
        assert!(!e.dock_snapshot(10.0).sunrise_wake_available);

        // Setting a wake time without Last Light never adds the piece by itself.
        assert!(e.set_dock_sunrise_wake(true, 6, 45));
        assert_eq!(e.project.sources.len(), sources_before);
        let missing = e.dock_snapshot(10.0);
        assert!(missing.sunrise_wake_enabled);
        assert!(!missing.sunrise_wake_available);

        // Marking a visible surface's source as Last Light makes Sunrise Wake available.
        let src_id = e.project.sources[0].id.clone();
        lumap_sources::last_light_src::mark_last_light_source(&mut e.project, &src_id);
        assert!(e.dock_snapshot(10.0).sunrise_wake_available);

        // Hiding its surface(s) makes it unavailable again.
        e.edit(|p| {
            for s in p.surfaces.iter_mut().filter(|s| s.source == src_id) {
                s.visible = false;
            }
        });
        assert!(!e.dock_snapshot(10.0).sunrise_wake_available);
    }
}
