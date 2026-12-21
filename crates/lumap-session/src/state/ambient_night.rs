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
const PATH_LIGHT_FADE_IN_SECS: f64 = 1.5;
const PATH_LIGHT_FADE_OUT_SECS: f64 = 8.0;
const PATH_LIGHT_MAX_LUM: f32 = 0.12;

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
    path_light_start: Option<f64>,
    path_light_end: Option<f64>,
    path_light_max_luma: f32,
    path_light_warmth: f32,
    path_light_surfaces: Vec<String>,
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

    /// Triggers or smoothly extends the 60-second calm floor / doorframe Path Light (`<= 0.12`
    /// luminance, 1.5 s ramp-up, 8 s smooth fade-out restoring `Asleep` darkness).
    pub fn trigger_path_light(
        &mut self,
        now: f64,
        duration_secs: f64,
        max_luminance: f32,
        warmth: f32,
        surfaces: Vec<String>,
    ) -> bool {
        let dur = if duration_secs.is_finite() {
            duration_secs.clamp(5.0, 600.0)
        } else {
            60.0
        };
        let cap = if max_luminance.is_finite() {
            max_luminance.clamp(0.01, PATH_LIGHT_MAX_LUM)
        } else {
            0.10
        };
        let warm = if warmth.is_finite() {
            warmth.clamp(0.0, 1.0)
        } else {
            0.92
        };
        with_night_mut(self.session_id, |rt| {
            let cur = compute_path_light_level(rt, now);
            rt.path_light_max_luma = cap;
            rt.path_light_warmth = warm;
            rt.path_light_surfaces = surfaces;
            if cur > 1e-4 {
                let frac = (cur / cap.max(1e-4)).clamp(0.0, 1.0);
                rt.path_light_start = Some(now - f64::from(frac) * PATH_LIGHT_FADE_IN_SECS);
            } else {
                rt.path_light_start = Some(now);
            }
            rt.path_light_end = Some(now + dur);
        });
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Begins a smooth 8-second fade-out of the active Path Light back to sleep darkness.
    pub fn cancel_path_light(&mut self, now: f64) {
        with_night_mut(self.session_id, |rt| {
            if path_light_running(rt, now) {
                // A light already fading out keeps its nearer end.
                let fade_end = now + PATH_LIGHT_FADE_OUT_SECS;
                rt.path_light_end = rt.path_light_end.map(|end| end.min(fade_end));
            }
        });
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
    }

    /// Triggers the 60-second Path Light only when the room is currently `Asleep` (prevents
    /// daytime false triggers on stand-up rules).
    pub fn trigger_standup_path_light_if_asleep(&mut self, now: f64) -> bool {
        if !self.night_status().asleep {
            return false;
        }
        self.trigger_path_light(now, 60.0, 0.10, 0.92, Vec::new())
    }

    /// Current Path Light brightness (`0.0..=0.12`) at frame-clock `now`.
    #[must_use]
    pub fn path_light_level(&self, now: f64) -> f32 {
        with_night(self.session_id, |rt| compute_path_light_level(rt, now))
    }

    /// Remaining Path Light seconds at `now`.
    #[must_use]
    pub fn path_light_remaining_secs(&self, now: f64) -> f64 {
        with_night(self.session_id, |rt| match rt.path_light_end {
            Some(end) if path_light_running(rt, now) => end - now,
            _ => 0.0,
        })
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
                let asleep_dt = dt.min(past);
                if asleep_dt > 0.0 {
                    rt.sleep_fade = (rt.sleep_fade + asleep_dt / SLEEP_SETTLE_SECS)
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
        let night = self.night_layer()?;
        let mut p = self.project.clone();
        night.lay_over(&mut p);
        Some(p)
    }

    /// Lays the night (Evening wind-down, sleep and the Path Light glow) over `p`, whatever
    /// it is: the show itself or the show with an ambient look mixed in. The one rule for what
    /// the night does to a picture, so the glow is the same over both. `false` (and `p`
    /// untouched) when the night does nothing now.
    pub fn lay_night_over(&self, p: &mut Project) -> bool {
        self.night_layer().map(|night| night.lay_over(p)).is_some()
    }

    /// What the night does to a picture now; `None` when it does nothing. In show mode it
    /// does nothing at all: the operator has the wall, and the show plays as it was made.
    fn night_layer(&self) -> Option<NightLayer> {
        if self.show_mode {
            return None;
        }
        let now = self.sources.time();
        let (path_lvl, path_warmth) = with_night(self.session_id, |rt| {
            (compute_path_light_level(rt, now), rt.path_light_warmth)
        });
        let st = self.night_status();
        (st.active || path_lvl > 1e-4).then_some(NightLayer {
            st,
            path_lvl,
            path_warmth,
        })
    }
}

/// The night as it is this moment, ready to be laid over a picture.
struct NightLayer {
    st: NightStatus,
    path_lvl: f32,
    path_warmth: f32,
}

impl NightLayer {
    fn lay_over(&self, p: &mut Project) {
        let (st, path_lvl) = (&self.st, self.path_lvl);
        let path_on = path_lvl > 1e-4;
        p.night_mode.enabled = st.mix > 1e-6 || path_on;
        p.night_mode.warmth = st.warmth.max(if path_on { self.path_warmth } else { 0.0 });
        p.night_mode.max_luminance = if path_on && st.sleep_fade >= 0.5 {
            path_lvl.clamp(0.05, PATH_LIGHT_MAX_LUM)
        } else {
            st.max_luminance
        };
        if st.sleep_fade > 1e-6 {
            let sleep_master = p.master * (1.0 - st.sleep_fade);
            if path_on {
                // The glow lifts the night's own dark, never a Blackout the picture already
                // had: the operator's Blackout stays black. The night filter multiplies
                // Master by its luminance cap afterwards (`apply_night_to_post`), so Master is
                // lifted to the glow over that cap: the wall shows the glow's level, not the
                // glow times the cap (0.1 x 0.1 = 0.01, a glow nobody sees).
                let cap = f64::from(p.night_mode.sanitised().max_luminance.clamp(0.05, 1.0));
                let lift = f64::from(path_lvl) / cap;
                p.master = sleep_master.max(lift).clamp(0.0, 1.0);
            } else {
                p.master = sleep_master.clamp(0.0, 1.0);
                if st.sleep_fade >= 0.999 && !st.orientation_sliver {
                    p.blackout = true;
                }
            }
        }
    }
}

/// True from the moment a Path Light is turned on until its end, its first instant included:
/// the light is then at level 0 only because it fades in, and it is on all the same (so it
/// has its whole time left, and a cancel fades it out rather than leaving it to run).
fn path_light_running(rt: &NightRuntime, now: f64) -> bool {
    match (rt.path_light_start, rt.path_light_end) {
        (Some(start), Some(end)) => now.is_finite() && start <= now && now < end,
        _ => false,
    }
}

fn compute_path_light_level(rt: &NightRuntime, now: f64) -> f32 {
    let (Some(start), Some(end)) = (rt.path_light_start, rt.path_light_end) else {
        return 0.0;
    };
    if !now.is_finite() || now < start || now >= end {
        return 0.0;
    }
    let cap = rt.path_light_max_luma.clamp(0.01, PATH_LIGHT_MAX_LUM);
    let fade_in = ((now - start) / PATH_LIGHT_FADE_IN_SECS).clamp(0.0, 1.0);
    let fade_out = ((end - now) / PATH_LIGHT_FADE_OUT_SECS).clamp(0.0, 1.0);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let env = s(fade_in).min(s(fade_out)) as f32;
    (cap * env).clamp(0.0, PATH_LIGHT_MAX_LUM)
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

    #[test]
    fn path_light_guards_daytime_ramps_under_cap_and_fades_back_to_asleep_blackout() {
        let mut e = Editor::new(demo_project(), None);
        // Guarded stand-up trigger refuses when awake.
        assert!(!e.trigger_standup_path_light_if_asleep(10.0));

        e.edit_night_mode("Configure sleep", |cfg| {
            cfg.enabled = true;
            cfg.sleep_after_minutes = 1;
            cfg.orientation_sliver = false;
        });
        e.enter_follower_zone("bed", 0.0);
        let _ = e.tick_night_mode(0.0, Some(23.5));
        let st = e.tick_night_mode(80.0, Some(23.5));
        assert!(st.asleep);

        assert!(e.trigger_standup_path_light_if_asleep(80.0));
        let mid_in = e.path_light_level(80.75);
        assert!(mid_in > 0.01 && mid_in <= 0.12);
        let hold = e.path_light_level(95.0);
        assert!(hold > 0.09 && hold <= 0.12);
        let mid_out = e.path_light_level(136.0);
        assert!(mid_out > 0.01 && mid_out < hold);
        assert_eq!(e.path_light_level(140.0), 0.0);
    }

    #[test]
    fn path_light_glows_over_an_ambient_look_as_over_the_show() {
        use lumap_core::project::{day_part, Piece};
        let mut p = demo_project();
        let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
        let output = p.surfaces[0].output.clone();
        let mut evening = Piece::new("evening", &surface, &source);
        evening.hours = Some(day_part("evening").unwrap().hours);
        p.ambient.pieces = vec![evening];
        p.ambient.enabled = true;
        p.ambient.fade_seconds = 1.0;
        let mut e = Editor::new(p, None);
        e.fixed_clock_secs = Some(21.0 * 3600.0);
        // The scene shown with the editor's Preview on the wall, not live: in show mode the
        // night does nothing at all (see `night_layer`).
        e.ambient_show(true);
        for now in [0.0, 1.0, 2.0, 5.0] {
            e.tick_show(now);
        }
        assert!(e.ambient_look().changes_the_show(), "an ambient look is up");

        e.edit_night_mode("Configure sleep", |cfg| {
            cfg.enabled = true;
            cfg.sleep_after_minutes = 1;
            cfg.orientation_sliver = false;
        });
        e.enter_follower_zone("bed", 10.0);
        let _ = e.tick_night_mode(10.0, Some(21.0));
        assert!(e.tick_night_mode(90.0, Some(21.0)).asleep);
        let asleep = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
        assert!(
            asleep.post.blackout || asleep.post.master == 0.0,
            "asleep, the wall is dark"
        );

        // Someone gets up: the glow comes up over the ambient look, not black.
        assert!(e.trigger_standup_path_light_if_asleep(90.0));
        e.sources.set_time(100.0);
        assert!(e.path_light_level(100.0) > 0.09);
        let glow = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
        assert!(!glow.post.blackout);
        assert!(
            glow.post.master > 0.09,
            "the Path Light shows over the ambient look: master {}",
            glow.post.master
        );
    }

    /// A room asleep with the Path Light glowing (someone got up), over an ambient look.
    fn asleep_with_the_path_light_on() -> (Editor, String) {
        use lumap_core::project::{day_part, Piece};
        let mut p = demo_project();
        let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
        let output = p.surfaces[0].output.clone();
        let mut evening = Piece::new("evening", &surface, &source);
        evening.hours = Some(day_part("evening").unwrap().hours);
        p.ambient.pieces = vec![evening];
        p.ambient.enabled = true;
        p.ambient.fade_seconds = 1.0;
        let mut e = Editor::new(p, None);
        e.fixed_clock_secs = Some(21.0 * 3600.0);
        // The scene shown with the editor's Preview on the wall, not live: in show mode the
        // night does nothing at all (see `night_layer`).
        e.ambient_show(true);
        for now in [0.0, 1.0, 2.0, 5.0] {
            e.tick_show(now);
        }
        e.edit_night_mode("Configure sleep", |cfg| {
            cfg.enabled = true;
            cfg.sleep_after_minutes = 1;
            cfg.orientation_sliver = false;
        });
        e.enter_follower_zone("bed", 10.0);
        let _ = e.tick_night_mode(10.0, Some(21.0));
        assert!(e.tick_night_mode(90.0, Some(21.0)).asleep);
        assert!(e.trigger_standup_path_light_if_asleep(90.0));
        e.sources.set_time(100.0);
        assert!(e.path_light_level(100.0) > 0.09);
        (e, output)
    }

    #[test]
    fn the_path_light_never_lights_a_wall_the_operator_blacked_out() {
        let (mut e, output) = asleep_with_the_path_light_on();
        assert!(e.toggle_blackout(100.0));
        assert!(e.project.blackout);
        let scene = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
        assert!(scene.post.blackout, "the operator's Blackout stays black");
        // Without an ambient look the same rule holds.
        let mut bare = e.project.clone();
        bare.ambient.enabled = false;
        assert!(e.lay_night_over(&mut bare));
        assert!(bare.blackout);
    }

    #[test]
    fn nothing_of_the_night_applies_in_show_mode() {
        let (mut e, output) = asleep_with_the_path_light_on();
        e.enter_show_mode();
        assert!(e.effective_project_for_night().is_none());
        let mut p = e.project.clone();
        assert!(!e.lay_night_over(&mut p), "the night leaves the show alone");
        assert_eq!(p, e.project);
        let scene = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
        assert!(!scene.post.blackout);
        assert!(
            scene.post.master > 0.5,
            "the show plays at its own master, not the night's glow: {}",
            scene.post.master
        );
    }
}
