//! Evening wind-down schedule interpolation, stillness auto-sleep blackout, and night controls.

use super::Editor;
use crate::state::stage::WallOwner;
use lumap_control::web::dock::DockAction;
use lumap_control::web::RemoteCommand;
use lumap_core::ambient::Phase;
use lumap_core::camera_gap_night::{StillnessHoldTimer, StillnessInput};
use lumap_core::command::{Actor, Command as BusCommand, CommandEnvelope};
use lumap_core::night::{ManualNightEnd, NightAppearance, NightModeConfig};
use lumap_core::params::{ParamAddress, ParamValue};
use lumap_core::project::Project;
use lumap_core::undo::Command;
use lumap_core::wake_dimmed::ControlOrigin;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const SLEEP_SETTLE_SECS: f64 = 15.0;
const WAKE_FADE_SECS: f64 = 2.0;
const MORNING_FADE_SECS: f64 = 60.0;
const PATH_LIGHT_FADE_IN_SECS: f64 = 1.5;
const PATH_LIGHT_FADE_OUT_SECS: f64 = 8.0;
const PATH_LIGHT_MAX_LUM: f32 = 0.12;
/// Seconds the night takes to come back over the wall once a show rehearsed while editing is
/// over. (Live, the ambient scene comes in with the night already on it.)
const NIGHT_RETURN_SECS: f64 = 5.0;
/// Seconds after its last input (keys, a pad, the phone, a hand the camera follows) that a built-in
/// game still counts as being played: one left on with nobody playing lets the room sleep.
const GAME_PLAYED_SECS: f64 = 120.0;

/// Current phase of Evening Wind-Down for UI badges and phone remote status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightPhase {
    /// Wind-down is off and outside any active schedule.
    Off,
    /// Automatically active (or ramping) via the evening schedule.
    Scheduled,
    /// Manually enabled right now.
    Manual,
    /// On (by hand or by the schedule), and off the wall until the live show ends.
    WaitingForShow,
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
            Self::WaitingForShow => "Wind-down: On, waiting for the show to end",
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
    /// Scheduled local hour (`0..=23`) when sleep ends, if known.
    pub asleep_until_hour: Option<u8>,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default)]
struct NightRuntime {
    stillness: StillnessHoldTimer,
    restored_sleep: bool,
    asleep: bool,
    until_hour: Option<u8>,
    morning_waking: bool,
    persist_path: Option<PathBuf>,
    sleep_fade: f64,
    last_tick: Option<f64>,
    last_appearance: NightAppearance,
    path_light_start: Option<f64>,
    path_light_end: Option<f64>,
    path_light_max_luma: f32,
    path_light_warmth: f32,
    path_light_surfaces: Vec<String>,
    /// How far a show still holds the night off the wall: `1.0` while a show has the wall,
    /// falling to `0.0` over [`NIGHT_RETURN_SECS`] once the room has it back.
    show_hold: f64,
    /// The show that last had the wall played over the ambient scene, which carried a night of
    /// its own ([`Editor::crossing_scene_night`]) and not the wall's.
    scene_carried: bool,
    /// Somebody was at the controls since the last tick ([`Editor::person_touched`]).
    person_touched: bool,
    /// The night on the ambient scene itself, which it keeps while it crosses to or from a
    /// show ([`Editor::crossing_scene_night`]).
    scene_night: SceneNight,
    /// How far the scene had come in at the last tick ([`lumap_core::ambient::Look::mix`]).
    scene_mix: f64,
    /// How many times a person has done something on the phone ([`Editor::phone_touches`]).
    phone_touches: u64,
    /// Tracks a hand-set wind-down so it ends at `end_hour` and fades back over `ramp_minutes`.
    manual_end: ManualNightEnd,
}

/// What the night does to the ambient scene alone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct SceneNight {
    /// How much of its light is taken, 0 to 1.
    dark: f64,
    /// How warm it is, 0 to 1.
    warmth: f32,
}

impl SceneNight {
    /// `share` of the way (`0.0..=1.0`) from this night to `to`.
    fn towards(self, to: Self, share: f64) -> Self {
        Self {
            dark: self.dark + (to.dark - self.dark) * share,
            warmth: self.warmth + (to.warmth - self.warmth) * share as f32,
        }
    }
}

impl NightRuntime {
    /// The scene crosses to or from a show with its look now `mix` of the way in: one that
    /// leaves keeps the night it had, one that comes in is at `awake` (the night of a room
    /// awake) from its first frame, and one called back half way out gets there as it comes.
    fn carry_scene_night(&mut self, awake: SceneNight, mix: f64, arriving: bool, dt: f64) {
        let gone = mix <= 0.0 || self.scene_mix <= 0.0;
        if gone {
            self.scene_night = awake;
        } else if self.scene_mix >= 1.0 && arriving {
            // Fully up and staying: one that slept wakes as smoothly as the room does.
            let share = (dt / WAKE_FADE_SECS).clamp(0.0, 1.0);
            self.scene_night = self.scene_night.towards(awake, share);
        } else if arriving {
            let share = (mix - self.scene_mix) / (1.0 - self.scene_mix);
            self.scene_night = self.scene_night.towards(awake, share.clamp(0.0, 1.0));
        }
    }
}

impl NightRuntime {
    /// True while editing when a rehearsal has just ended with the ambient scene part of the
    /// way in or out, under the night it carries.
    fn scene_still_crossing(&self, phase: Phase, live: bool) -> bool {
        let part_way = matches!(phase, Phase::FadingIn | Phase::FadingOut);
        !live && part_way && self.scene_carried && self.show_hold >= 1.0
    }
}

fn night_store() -> &'static Mutex<HashMap<u64, NightRuntime>> {
    static STORE: OnceLock<Mutex<HashMap<u64, NightRuntime>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = night_store().lock() {
        guard.remove(&session_id);
    }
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
    a_show_plays: bool,
) -> NightStatus {
    let phase = if a_show_plays && (cfg.enabled || appearance.is_active()) {
        NightPhase::WaitingForShow
    } else if rt.asleep {
        NightPhase::Asleep
    } else if cfg.enabled || (rt.manual_end.is_fading() && appearance.is_active()) {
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
        asleep_until_hour: rt.asleep.then_some(rt.until_hour).flatten(),
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedNightState {
    asleep: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until_hour: Option<u8>,
}

fn persist_if_configured(rt: &NightRuntime) {
    let target = rt
        .persist_path
        .clone()
        .or_else(|| (!cfg!(test)).then(Editor::night_state_path).flatten());
    if let Some(path) = target {
        let state = PersistedNightState {
            asleep: rt.asleep,
            until_hour: rt.asleep.then_some(rt.until_hour).flatten(),
        };
        if let Ok(text) = toml::to_string_pretty(&state) {
            let _ = crate::settings::write_whole(&path, &text);
        }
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

    pub(in crate::state) fn edit_night_mode_as(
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
            with_night_mut(self.session_id, |rt| rt.manual_end.reset());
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
            let changed = std::mem::replace(&mut rt.asleep, false);
            rt.stillness.reset();
            rt.restored_sleep = false;
            (rt.until_hour, rt.morning_waking, rt.last_tick) = (None, false, Some(now));
            if changed {
                persist_if_configured(rt);
            }
        });
        self.invalidate_frame_scenes();
    }

    /// Persisted night sleep file beside `settings.toml`.
    #[must_use]
    pub fn night_state_path() -> Option<PathBuf> {
        Some(
            crate::settings::settings_path()?
                .parent()?
                .join("night-state.toml"),
        )
    }

    /// Overrides the persisted night sleep path (for isolated tests).
    pub fn set_night_persist_path(&mut self, path: PathBuf) {
        with_night_mut(self.session_id, |rt| rt.persist_path = Some(path));
    }

    /// Restores persisted sleep state from `path` if local `hour` is still in the sleep window.
    pub fn restore_night_sleep_from(&mut self, path: &Path, now: f64, hour: Option<f64>) -> bool {
        let text = std::fs::read_to_string(path).ok();
        let Some(state) = text
            .and_then(|t| toml::from_str::<PersistedNightState>(&t).ok())
            .filter(|s| s.asleep)
        else {
            return false;
        };
        let cfg = self.project.night_mode.sanitised();
        let in_win = |end| {
            hour.is_some_and(|h| {
                NightModeConfig {
                    end_hour: end,
                    ..cfg.clone()
                }
                .hour_in_sleep_window(h)
            })
        };
        let keep_asleep = state.until_hour.is_some_and(in_win)
            || (cfg.schedule_enabled && cfg.appearance(hour).is_active())
            || (!cfg.schedule_enabled && cfg.enabled);
        if !keep_asleep {
            let _ = crate::settings::write_whole(path, "asleep = false\n");
            return false;
        }
        let end_hour = state
            .until_hour
            .or_else(|| cfg.schedule_enabled.then_some(cfg.end_hour));
        with_night_mut(self.session_id, |rt| {
            rt.stillness.reset();
            rt.restored_sleep = true;
            (
                rt.asleep,
                rt.sleep_fade,
                rt.until_hour,
                rt.morning_waking,
                rt.last_tick,
            ) = (true, 1.0, end_hour, false, Some(now));
            rt.last_appearance = cfg.appearance(hour);
        });
        self.invalidate_frame_scenes();
        true
    }

    /// Restores persisted sleep state from the default settings folder using the current clock.
    pub fn restore_night_sleep(&mut self, now: f64) -> bool {
        Self::night_state_path()
            .is_some_and(|p| self.restore_night_sleep_from(&p, now, self.scene_hour()))
    }

    /// Plain-English line for the night card while asleep (`"Asleep until 7:00. Wake it now"`).
    #[must_use]
    pub fn asleep_status_line(&self) -> Option<String> {
        let st = self.night_status();
        let end = st
            .asleep_until_hour
            .unwrap_or(self.project.night_mode.sanitised().end_hour);
        st.asleep
            .then(|| format!("Asleep until {end}:00. Wake it now"))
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
        with_night_mut(self.session_id, |rt| fade_out_path_light(rt, now));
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
    #[allow(clippy::too_many_lines)]
    pub fn tick_night_mode(&mut self, now: f64, hour: Option<f64>) -> NightStatus {
        let cfg = self.project.night_mode.sanitised();
        let schedule_appearance = cfg.appearance(hour);
        let real_hour = self.known_hour();
        let active_zone = self.follower_active_zone();
        let in_bed_zone = active_zone.as_deref().is_some_and(|z| {
            if cfg.bed_zones.is_empty() {
                // Legacy compatibility when no bed_zones kinds are configured yet.
                let zl = z.to_ascii_lowercase();
                zl.contains("bed") || zl.contains("sleep")
            } else {
                cfg.is_bed_zone(z)
            }
        });
        let in_non_bed_zone = active_zone
            .as_deref()
            .is_some_and(|z| !z.trim().is_empty() && !in_bed_zone);
        let someone_moving = self.presence.seeing_someone || !self.hand_cursor.is_empty();
        // A camera gap or reconnect settle window pauses stillness counting so an outage never
        // puts an occupied room to sleep.
        let camera_gap_or_settling = self.presence_gap_unknown() || self.zone_gap_held();
        // A show on the wall is a room awake: it never falls asleep under one, and its
        // stillness is counted again from the show's end.
        let show_has_wall = self.a_show_has_the_wall();
        let a_show_plays = self.a_show_plays();
        let live = self.show_mode;
        let blackout = self.project.blackout;
        let scene_mix = self.ambient.look().mix;
        let phase = self.ambient.phase();
        let arriving = matches!(phase, Phase::FadingIn | Phase::On);
        let scene_up = phase == Phase::On;
        let allow_sleep_base = cfg.sleep_after_minutes > 0 && !in_non_bed_zone;

        let (status, moved, trigger_path, ended_manual) = with_night_mut(self.session_id, |rt| {
            let dt = rt.last_tick.map_or(0.0, |prev| (now - prev).max(0.0));
            rt.last_tick = Some(now);
            let prev_fade = rt.sleep_fade;
            let prev_app = rt.last_appearance;
            let prev_asleep = rt.asleep;
            let (appearance, ended_manual) =
                rt.manual_end
                    .step(&cfg, schedule_appearance, real_hour, hour, dt);
            rt.last_appearance = appearance;
            let allow_sleep = allow_sleep_base && (appearance.is_active() || in_bed_zone);

            let touched = std::mem::take(&mut rt.person_touched);
            let prev_hold = rt.show_hold;
            let still_crossing = !show_has_wall && rt.scene_still_crossing(phase, live);
            if show_has_wall {
                rt.show_hold = 1.0;
                rt.scene_carried = a_show_plays;
                fade_out_path_light(rt, now);
            } else if still_crossing {
                // Rehearsal ending: keep the scene's own night until it finishes crossing.
            } else if live || (scene_up && rt.scene_carried) {
                if rt.show_hold > 0.0 {
                    rt.sleep_fade = 0.0;
                }
                rt.show_hold = 0.0;
            } else {
                rt.show_hold = (rt.show_hold - dt.min(0.5) / NIGHT_RETURN_SECS).max(0.0);
            }

            let mut trigger_path = false;
            let sleep_secs = f64::from(cfg.sleep_after_minutes) * 60.0;
            let stay_asleep = rt.asleep
                && (allow_sleep
                    || (rt.restored_sleep && appearance.is_active() && !in_non_bed_zone));
            let out = rt.stillness.tick(StillnessInput {
                now_secs: now,
                sleep_after_secs: sleep_secs,
                allow_sleep,
                someone_moving,
                camera_gap_or_settling,
                person_touched: touched,
                show_has_wall,
            });
            if touched || show_has_wall {
                rt.asleep = false;
                rt.restored_sleep = false;
                rt.until_hour = None;
                rt.morning_waking = false;
            } else if rt.asleep {
                if !stay_asleep {
                    rt.stillness.reset();
                    rt.asleep = false;
                    rt.restored_sleep = false;
                    rt.until_hour = None;
                    rt.morning_waking = !appearance.is_active() && !in_non_bed_zone;
                } else if someone_moving
                    && !in_bed_zone
                    && cfg.movement_wakes_at_night
                    && !blackout
                    && !path_light_running(rt, now)
                {
                    // Wake only to a dim path light, never the full-brightness Greeting.
                    trigger_path = true;
                }
            } else if out.fell_asleep_now {
                rt.asleep = true;
                rt.restored_sleep = false;
                rt.morning_waking = false;
                rt.until_hour = cfg.schedule_enabled.then_some(cfg.end_hour);
            }
            if rt.asleep != prev_asleep {
                persist_if_configured(rt);
            }

            if rt.asleep {
                let past = (out.still_secs - sleep_secs).max(0.0);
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
                let fade_secs = if rt.morning_waking {
                    MORNING_FADE_SECS
                } else {
                    WAKE_FADE_SECS
                };
                let step = if dt > 0.0 { dt / fade_secs } else { 0.0 };
                rt.sleep_fade = (rt.sleep_fade - step).max(0.0);
                if rt.sleep_fade <= 1e-6 {
                    rt.morning_waking = false;
                }
            }

            let changed = (rt.sleep_fade - prev_fade).abs() > 1e-6
                || rt.last_appearance != prev_app
                || (rt.show_hold - prev_hold).abs() > 1e-9;
            let status = if ended_manual && cfg.ramp_minutes == 0 {
                let off = NightModeConfig {
                    enabled: false,
                    ..cfg.clone()
                };
                build_night_status(&off, appearance, rt, a_show_plays)
            } else {
                build_night_status(&cfg, appearance, rt, a_show_plays)
            };
            if show_has_wall || still_crossing {
                let awake = NightStatus {
                    sleep_fade: 0.0,
                    ..status
                };
                rt.carry_scene_night(
                    NightLayer::of(awake, 1.0, 0.0, 0.0).on_scene(),
                    scene_mix,
                    arriving,
                    dt,
                );
            } else {
                let share = 1.0 - rt.show_hold;
                let glow = compute_path_light_level(rt, now);
                rt.scene_night =
                    NightLayer::of(status, share, glow, rt.path_light_warmth).on_scene();
            }
            rt.scene_mix = scene_mix;
            (status, changed, trigger_path, ended_manual)
        });
        if ended_manual {
            // Do not route through `edit_night_mode`: morning ending adds no undo step and must
            // not recurse into `tick_night_mode`.
            self.project.night_mode.enabled = false;
            self.remote_dirty = true;
            self.keep_room_ambient();
            self.invalidate_frame_scenes();
        }
        if trigger_path {
            self.trigger_path_light(now, 60.0, 0.10, 0.92, Vec::new());
        }
        if moved {
            self.invalidate_frame_scenes();
        }
        self.tick_quiet(now);
        self.tick_notice_manners();
        let _ = self.reconcile_focus();
        status
    }

    /// Current Evening Wind-Down status snapshot.
    #[must_use]
    pub fn night_status(&self) -> NightStatus {
        let cfg = self.project.night_mode.sanitised();
        let a_show_plays = self.a_show_plays();
        with_night(self.session_id, |rt| {
            let appearance = if rt.last_tick.is_some() {
                rt.last_appearance
            } else {
                cfg.appearance(self.scene_hour())
            };
            build_night_status(&cfg, appearance, rt, a_show_plays)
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

    /// True while a show, not the room, has the wall: a show plays, or a game is played or an
    /// effect tried while editing. The night then does nothing: it plays as it was made.
    fn a_show_has_the_wall(&self) -> bool {
        self.a_show_plays() || self.trying().is_some() || self.game_is_being_played()
    }

    /// True while a show plays on the wall: the wind-down waits for its end and no Path Light
    /// shows. Live, that is whenever the ambient scene does not have the wall
    /// ([`Self::ambient_scene_has_the_wall`]: a held last cue, a one-cue show and one performed
    /// by hand are shows too), a list is part way through or a game is played. While editing it
    /// is a rehearsal: the list running or fading, or a song of the show playing.
    pub(crate) fn a_show_plays(&self) -> bool {
        if self.show_mode {
            !self.ambient_scene_has_the_wall()
                || self.show_has_the_room()
                || self.game_is_being_played()
        } else {
            self.show_running() || self.cues.is_fading()
        }
    }

    /// The ambient scene is all there is on the wall: it is fully up, or it comes up out of
    /// black (a room that has just started) with nothing of a show under it. However it was
    /// shown: *Auto*, *On Now* or the start of a room.
    fn ambient_scene_has_the_wall(&self) -> bool {
        match self.ambient.phase() {
            Phase::On => true,
            Phase::FadingIn => self.ambient.look().show <= 0.0,
            _ => false,
        }
    }

    /// The night the ambient scene keeps while it crosses to or from a show that plays as it
    /// was made: how bright its pieces are drawn, 0 to 1, and how warm. `None` when it has none
    /// of its own. A GO so never flashes a dimmed or sleeping scene up, or white, as it leaves,
    /// and a scene that comes back after a show comes in as dim as the evening has it.
    pub(crate) fn crossing_scene_night(&self) -> Option<(f64, f32)> {
        let phase = self.ambient.phase();
        let (night, still_crossing) = with_night(self.session_id, |rt| {
            (
                rt.scene_night,
                rt.scene_still_crossing(phase, self.show_mode),
            )
        });
        if !(self.a_show_plays() || still_crossing) || !self.ambient.showing() {
            return None;
        }
        (night != SceneNight::default()).then_some((1.0 - night.dark, night.warmth))
    }

    /// Somebody is at the controls (the computer, the phone, a fader): the room is not asleep,
    /// and its stillness is counted again from now.
    pub fn person_touched(&mut self) {
        with_night_mut(self.session_id, |rt| rt.person_touched = true);
        self.remote_dirty = true;
    }

    /// The show's own value at the address `env` sets, for a command that sets one.
    pub(crate) fn value_sent(&self, env: &CommandEnvelope) -> Option<ParamValue> {
        let BusCommand::SetParam { address, .. } = &env.command else {
            return None;
        };
        self.project.get_param(&ParamAddress::parse(address).ok()?)
    }

    /// Counts `env`, just run, as somebody at the controls when a person plainly sent it. A
    /// notice, OSC, MIDI, the companion and rules are not (a program is not a person); what may
    /// be either is taken as not, so nothing automatic wakes a sleeping room. Asking for the
    /// Path Light is for a room that sleeps on.
    pub(crate) fn note_person(&mut self, env: &CommandEnvelope, _was: Option<&ParamValue>) {
        let origin = match env.actor {
            Actor::Person | Actor::Palette | Actor::Shortcut => ControlOrigin::EditorKey,
            Actor::PhoneRemote => ControlOrigin::JoinedPhone,
            Actor::Osc => ControlOrigin::Osc,
            Actor::Midi => ControlOrigin::Midi,
            Actor::Rule => ControlOrigin::Rule,
            _ => ControlOrigin::Program,
        };
        let person = match &env.command {
            BusCommand::DispatchNotification { .. } => false,
            BusCommand::SetParam { address, .. } => {
                origin.is_person()
                    && address != "/ambient/path_light"
                    && !address.starts_with("/notify")
            }
            _ => origin.is_person(),
        };
        if person {
            if matches!(origin, ControlOrigin::JoinedPhone) {
                self.count_phone_touch();
            }
            self.person_touched();
        }
    }

    /// Counts phone actions outside the command bus (never Path Light, dimmer, or sensors).
    pub(crate) fn note_phone(&mut self, command: &RemoteCommand) {
        use RemoteCommand as R;
        let by_hand = match command {
            R::Dock(a) => !matches!(
                a,
                DockAction::PathLight { .. } | DockAction::Dimmer(_) | DockAction::TapGuard(_)
            ),
            R::PutBack
            | R::CompanionHush
            | R::SetFocus(_)
            | R::RecallAtmosphere(_)
            | R::SaveAtmosphere { .. }
            | R::AmbientStylePack(_)
            | R::RoomEdge { .. }
            | R::RoomPalette(_)
            | R::Sketch(_)
            | R::Soundboard(_)
            | R::MemoryPinAdd { .. }
            | R::MemoryPinDismiss { .. }
            | R::PhonePointer(_)
            | R::WallItemAction(_)
            | R::Cast(_)
            | R::GameJoin { .. }
            | R::SetKeepPersonalOnPhone(_)
            | R::ClearPrivateInbox
            | R::TrackpadKeyboard(_)
            | R::RoomWalk(_)
            | R::AssistantAsk(_)
            | R::AssistantApprove { .. }
            | R::AssistantStop
            | R::AssistantUndo => true,
            _ => false,
        };
        if by_hand {
            self.count_phone_touch();
            self.person_touched();
        }
    }

    fn count_phone_touch(&self) {
        with_night_mut(self.session_id, |rt| rt.phone_touches += 1);
    }

    /// How many times a person has done something on the phone: a sign of somebody in the room.
    pub(crate) fn phone_touches(&self) -> u64 {
        with_night(self.session_id, |rt| rt.phone_touches)
    }

    /// A built-in game nobody has paused with input in the last [`GAME_PLAYED_SECS`], or,
    /// live, a Spout game on the wall (lumap cannot see who plays one). A game left on with
    /// nobody playing is not a show.
    pub(in crate::state) fn game_is_being_played(&self) -> bool {
        let played = self.builtin_game_active()
            && !self.game.paused
            && self
                .game
                .last_manual_input
                .max(self.game.camera_pointed)
                .is_some_and(|at| at.elapsed().as_secs_f64() < GAME_PLAYED_SECS);
        played || (self.show_mode && self.stage_state().owner == WallOwner::SpoutGame)
    }

    /// What the night does to a picture now; `None` when it does nothing. It belongs to the
    /// room: while a show has the wall its share is nothing at all (Master and Blackout exactly
    /// as the show has them). Live, the ambient scene then brings it back with it
    /// ([`Self::crossing_scene_night`]); while editing it comes back over
    /// [`NIGHT_RETURN_SECS`], never at a jump. A wind-down switched on by hand is in the
    /// project itself, where the renderer reads it, so a share of nothing is then still a
    /// layer: the one that takes it off the picture.
    fn night_layer(&self) -> Option<NightLayer> {
        let now = self.sources.time();
        let scene_up = self.ambient.phase() == Phase::On;
        let (path_lvl, path_warmth, hold) = with_night(self.session_id, |rt| {
            // What the scene carried goes over to the whole wall in the same frame.
            let handed_over = scene_up && rt.scene_carried;
            (
                compute_path_light_level(rt, now),
                rt.path_light_warmth,
                if handed_over { 0.0 } else { rt.show_hold },
            )
        });
        let share = if self.a_show_has_the_wall() {
            0.0
        } else if self.show_mode {
            1.0
        } else {
            (1.0 - hold).clamp(0.0, 1.0)
        };
        let st = self.night_status();
        let shows = share > 1e-6 && (st.active || path_lvl > 1e-4);
        (shows || self.project.night_mode.enabled)
            .then(|| NightLayer::of(st, share, path_lvl, path_warmth))
    }
}

#[path = "ambient_night_layer.rs"]
mod layer;
use layer::{compute_path_light_level, fade_out_path_light, path_light_running, NightLayer};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "ambient_night_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "ambient_night_live_tests.rs"]
mod live_tests;
