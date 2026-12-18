//! Evening wind-down schedule interpolation, stillness auto-sleep blackout, and night controls.

use super::Editor;
use lumap_core::night::{NightAppearance, NightModeConfig};
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::undo::Command;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const SLEEP_SETTLE_SECS: f64 = 15.0;
const WAKE_FADE_SECS: f64 = 2.0;

/// Current phase of Evening Wind-Down for UI badges and phone remote status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightPhase {
    /// Wind-down is off and outside any active schedule.
    Off,
    /// Automatically active (or ramping) via the evening schedule.
    Scheduled,
    /// Manually enabled right now.
    Manual,
    /// Room settled into sleep blackout after sustained stillness.
    Asleep,
}

impl NightPhase {
    /// Plain-English label for status pills.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Wind-down: Off",
            Self::Scheduled => "Wind-down: Scheduled",
            Self::Manual => "Wind-down: Active",
            Self::Asleep => "Wind-down: Asleep",
        }
    }
}

/// Live Evening Wind-Down snapshot for the editor, rules, and phone remote.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightStatus {
    /// Current phase.
    pub phase: NightPhase,
    /// True when wind-down is visibly warming or dimming the room.
    pub active: bool,
    /// True when stillness auto-sleep has dimmed the room.
    pub asleep: bool,
    /// True when a low-glare orientation sliver stays lit during sleep.
    pub orientation_sliver: bool,
    /// Interpolated wind-down mix (`0.0..=1.0`).
    pub mix: f32,
    /// Effective warm-amber strength (`0.0..=1.0`).
    pub warmth: f32,
    /// Effective peak luminance ceiling (`0.05..=1.0`).
    pub max_luminance: f32,
    /// Sleep settle fade (`0.0` = awake, `1.0` = full sleep blackout).
    pub sleep_fade: f64,
    /// Slowdown multiplier applied to crossfades when night mode is active.
    pub transition_slowdown: f32,
}

#[derive(Debug, Clone, Default)]
struct NightRuntime {
    still_since: Option<f64>,
    asleep: bool,
    sleep_fade: f64,
    last_tick: Option<f64>,
    last_appearance: NightAppearance,
}

fn night_store() -> &'static Mutex<HashMap<u64, NightRuntime>> {
    static STORE: OnceLock<Mutex<HashMap<u64, NightRuntime>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_night<R>(session_id: u64, f: impl FnOnce(&NightRuntime) -> R) -> R {
    let Ok(guard) = night_store().lock() else {
        return f(&NightRuntime::default());
    };
    match guard.get(&session_id) {
        Some(rt) => f(rt),
        None => f(&NightRuntime::default()),
    }
}

fn with_night_mut<R>(session_id: u64, f: impl FnOnce(&mut NightRuntime) -> R) -> R {
    let Ok(mut guard) = night_store().lock() else {
        let mut fallback = NightRuntime::default();
        return f(&mut fallback);
    };
    let rt = guard.entry(session_id).or_default();
    f(rt)
}

#[derive(Debug, Clone)]
struct SetNightMode {
    before: NightModeConfig,
    after: NightModeConfig,
}

impl Command<Project> for SetNightMode {
    fn apply(&self, p: &mut Project) {
        p.night_mode = self.after.clone();
    }
    fn revert(&self, p: &mut Project) {
        p.night_mode = self.before.clone();
    }
    fn coalesce_key(&self) -> Option<String> {
        Some("night-mode".into())
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) => {
                self.after = l.after.clone();
                true
            }
            None => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn build_night_status(
    cfg: &NightModeConfig,
    appearance: NightAppearance,
    rt: &NightRuntime,
) -> NightStatus {
    let phase = if rt.asleep {
        NightPhase::Asleep
    } else if cfg.enabled {
        NightPhase::Manual
    } else if appearance.is_active() {
        NightPhase::Scheduled
    } else {
        NightPhase::Off
    };
    NightStatus {
        phase,
        active: appearance.is_active() || rt.sleep_fade > 1e-4,
        asleep: rt.asleep,
        orientation_sliver: cfg.orientation_sliver,
        mix: appearance.mix,
        warmth: appearance.warmth,
        max_luminance: appearance.max_luminance,
        sleep_fade: rt.sleep_fade,
        transition_slowdown: appearance.transition_slowdown,
    }
}

impl Editor {
    /// Edits Evening Wind-Down settings as one undo step.
    pub fn edit_night_mode(&mut self, label: &str, f: impl FnOnce(&mut NightModeConfig)) -> bool {
        self.edit_night_mode_as(true, label, f)
    }

    /// Edits Evening Wind-Down settings, optionally coalescing continuous drags until `commit`.
    pub fn edit_night_mode_live(
        &mut self,
        commit: bool,
        f: impl FnOnce(&mut NightModeConfig),
    ) -> bool {
        self.edit_night_mode_as(commit, "Edit evening wind-down", f)
    }

    fn edit_night_mode_as(
        &mut self,
        commit: bool,
        label: &str,
        f: impl FnOnce(&mut NightModeConfig),
    ) -> bool {
        let mut staged = self.project.night_mode.clone();
        f(&mut staged);
        let after = staged.sanitised();
        let before = self.project.night_mode.clone();
        if after == before {
            if commit {
                self.history.commit();
            }
            return false;
        }
        self.project.night_mode = after.clone();
        self.history
            .push_applied(Some(label.into()), Box::new(SetNightMode { before, after }));
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        let now = self.sources.time();
        let hour = self.scene_hour();
        let _ = self.tick_night_mode(now, hour);
        if commit {
            self.keep_room_ambient();
        }
        true
    }

    /// Turns Evening Wind-Down manually on or off (undoable).
    pub fn set_night_mode(&mut self, enabled: bool) -> bool {
        let changed = self.edit_night_mode(
            if enabled {
                "Enable evening wind-down"
            } else {
                "Disable evening wind-down"
            },
            |cfg| cfg.enabled = enabled,
        );
        if !enabled {
            let now = self.sources.time();
            self.wake_from_sleep(now);
        }
        changed
    }

    /// Toggles Evening Wind-Down manually on or off.
    pub fn toggle_night_mode(&mut self) -> bool {
        let next = !self.project.night_mode.enabled;
        self.set_night_mode(next);
        next
    }

    /// Wakes the room smoothly from stillness sleep blackout.
    pub fn wake_from_sleep(&mut self, now: f64) {
        with_night_mut(self.session_id, |rt| {
            rt.still_since = None;
            rt.asleep = false;
            rt.last_tick = Some(now);
        });
        self.invalidate_frame_scenes();
    }

    /// Advances the wind-down schedule and stillness auto-sleep state to `now` at `hour`.
    pub fn tick_night_mode(&mut self, now: f64, hour: Option<f64>) -> NightStatus {
        let cfg = self.project.night_mode.sanitised();
        let appearance = cfg.appearance(hour);
        let active_zone = self.follower_active_zone();
        let in_bed_zone = active_zone.as_deref().is_some_and(|z| {
            let zl = z.to_ascii_lowercase();
            zl.contains("bed") || zl.contains("sleep")
        });
        let in_non_bed_zone = active_zone.as_deref().is_some_and(|z| {
            let zl = z.to_ascii_lowercase();
            !zl.is_empty() && !zl.contains("bed") && !zl.contains("sleep")
        });
        let someone_moving = self.presence.seeing_someone || !self.hand_cursor.is_empty();
        let allow_sleep = cfg.sleep_after_minutes > 0
            && !in_non_bed_zone
            && (appearance.is_active() || in_bed_zone);

        let (status, moved) = with_night_mut(self.session_id, |rt| {
            let dt = rt.last_tick.map_or(0.0, |prev| (now - prev).max(0.0));
            rt.last_tick = Some(now);
            let prev_fade = rt.sleep_fade;
            let prev_app = rt.last_appearance;
            rt.last_appearance = appearance;

            if !allow_sleep || someone_moving {
                rt.still_since = None;
                rt.asleep = false;
            } else {
                let since = *rt.still_since.get_or_insert(now);
                let still_secs = (now - since).max(0.0);
                let target_secs = f64::from(cfg.sleep_after_minutes) * 60.0;
                if still_secs >= target_secs {
                    rt.asleep = true;
                }
            }

            if rt.asleep {
                let since = rt.still_since.unwrap_or(now);
                let target_secs = f64::from(cfg.sleep_after_minutes) * 60.0;
                let past = (now - since - target_secs).max(0.0);
                let target_fade = (past / SLEEP_SETTLE_SECS).clamp(0.0, 1.0);
                if dt > 0.0 {
                    rt.sleep_fade = (rt.sleep_fade + dt / SLEEP_SETTLE_SECS)
                        .max(target_fade)
                        .min(1.0);
                } else {
                    rt.sleep_fade = rt.sleep_fade.max(target_fade);
                }
            } else if rt.sleep_fade > 0.0 {
                let step = if dt > 0.0 { dt / WAKE_FADE_SECS } else { 0.0 };
                rt.sleep_fade = (rt.sleep_fade - step).max(0.0);
            }

            let changed =
                (rt.sleep_fade - prev_fade).abs() > 1e-6 || rt.last_appearance != prev_app;
            (build_night_status(&cfg, appearance, rt), changed)
        });
        if moved {
            self.invalidate_frame_scenes();
        }
        status
    }

    /// Current Evening Wind-Down status snapshot.
    #[must_use]
    pub fn night_status(&self) -> NightStatus {
        let cfg = self.project.night_mode.sanitised();
        with_night(self.session_id, |rt| {
            let appearance = if rt.last_tick.is_some() {
                rt.last_appearance
            } else {
                cfg.appearance(self.scene_hour())
            };
            build_night_status(&cfg, appearance, rt)
        })
    }

    /// Effective interpolated [`NightAppearance`] for rendering.
    #[must_use]
    pub fn night_appearance(&self) -> NightAppearance {
        let st = self.night_status();
        NightAppearance {
            mix: st.mix,
            warmth: st.warmth,
            max_luminance: st.max_luminance,
            transition_slowdown: st.transition_slowdown,
        }
    }

    /// Transition slowdown factor (`1.0` normally, `> 1.0` when Evening Wind-Down is active).
    #[must_use]
    pub fn night_transition_slowdown(&self) -> f32 {
        self.night_status().transition_slowdown.max(1.0)
    }

    /// Handles `/ambient/night` OSC or remote commands (`Bool`, `Number >= 0.5`, or bare toggle).
    pub fn night_osc_control(&mut self, value: &ParamValue, now: f64) -> bool {
        match value.as_bool() {
            Some(on) => {
                let _ = self.set_night_mode(on);
            }
            None => {
                let _ = self.toggle_night_mode();
            }
        }
        let hour = self.scene_hour();
        let _ = self.tick_night_mode(now, hour);
        true
    }

    /// Returns a project copy with effective night settings applied (`None` when inactive and awake).
    #[must_use]
    pub fn effective_project_for_night(&self) -> Option<Project> {
        let st = self.night_status();
        if !st.active {
            return None;
        }
        let mut p = self.project.clone();
        p.night_mode.enabled = st.mix > 1e-6;
        p.night_mode.warmth = st.warmth;
        p.night_mode.max_luminance = st.max_luminance;
        if st.sleep_fade > 1e-6 {
            p.master = (p.master * (1.0 - st.sleep_fade)).clamp(0.0, 1.0);
            if st.sleep_fade >= 0.999 && !st.orientation_sliver {
                p.blackout = true;
            }
        }
        Some(p)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn manual_toggle_and_osc_control_update_night_status_cleanly() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.night_status().phase, NightPhase::Off);
        assert!(!e.night_status().active);

        assert!(e.night_osc_control(&ParamValue::Bool(true), 1.0));
        let st = e.night_status();
        assert_eq!(st.phase, NightPhase::Manual);
        assert!(st.active);
        assert!(st.transition_slowdown > 1.5);
        assert!(e.effective_project_for_night().is_some());

        assert!(e.night_osc_control(&ParamValue::Bool(false), 2.0));
        assert_eq!(e.night_status().phase, NightPhase::Off);
        assert!(e.effective_project_for_night().is_none());
    }

    #[test]
    fn stillness_in_bed_zone_auto_sleeps_and_dims_smoothly_to_blackout() {
        let mut e = Editor::new(demo_project(), None);
        e.edit_night_mode("Configure sleep", |cfg| {
            cfg.enabled = true;
            cfg.sleep_after_minutes = 1;
            cfg.orientation_sliver = false;
        });
        e.enter_follower_zone("bed", 0.0);

        // At 0s and 30s still awake.
        let s0 = e.tick_night_mode(0.0, Some(22.5));
        assert!(!s0.asleep);
        let s30 = e.tick_night_mode(30.0, Some(22.5));
        assert!(!s30.asleep);
        assert_eq!(s30.sleep_fade, 0.0);

        // At 67.5s (7.5s past 60s stillness threshold): asleep and ~50% faded into blackout.
        let s_mid = e.tick_night_mode(67.5, Some(22.5));
        assert!(s_mid.asleep);
        assert_eq!(s_mid.phase, NightPhase::Asleep);
        assert!(
            s_mid.sleep_fade > 0.3 && s_mid.sleep_fade < 0.7,
            "mid fade={}",
            s_mid.sleep_fade
        );

        // At 80s (20s past threshold): settled at full blackout.
        let s_full = e.tick_night_mode(80.0, Some(22.5));
        assert!(s_full.asleep);
        assert_eq!(s_full.sleep_fade, 1.0);
        let eff = e.effective_project_for_night().unwrap();
        assert!(eff.blackout);
        assert_eq!(eff.master, 0.0);

        // With orientation_sliver = true, blackout stays false so sliver can render.
        e.edit_night_mode("Enable sliver", |cfg| cfg.orientation_sliver = true);
        let eff_sliver = e.effective_project_for_night().unwrap();
        assert!(!eff_sliver.blackout);
    }
}
