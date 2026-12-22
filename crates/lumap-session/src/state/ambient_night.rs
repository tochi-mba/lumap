//! Evening wind-down schedule interpolation, stillness auto-sleep blackout, and night controls.

use super::Editor;
use crate::state::stage::WallOwner;
use lumap_control::web::dock::DockAction;
use lumap_control::web::RemoteCommand;
use lumap_core::ambient::Phase;
use lumap_core::command::{Actor, Command as BusCommand, CommandEnvelope};
use lumap_core::night::{NightAppearance, NightModeConfig};
use lumap_core::params::{ParamAddress, ParamValue};
use lumap_core::project::Project;
use lumap_core::undo::Command;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const SLEEP_SETTLE_SECS: f64 = 15.0;
const WAKE_FADE_SECS: f64 = 2.0;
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
}

#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)]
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
    /// How far a show still holds the night off the wall: `1.0` while a show has the wall,
    /// falling to `0.0` over [`NIGHT_RETURN_SECS`] once the room has it back.
    show_hold: f64,
    /// The show that last had the wall played over the ambient scene, which carried a night of
    /// its own ([`Editor::crossing_scene_night`]) and not the wall's.
    scene_carried: bool,
    /// A control was used since the last tick ([`Editor::controls_touched`]).
    person_touched: bool,
    /// A person was here since the last tick, by the narrow count: a pointer or a key in lumap's
    /// own windows, or a phone. All that wakes a room that started dark or asleep.
    person_here: bool,
    /// The night on the ambient scene itself, which it keeps while it crosses to or from a
    /// show ([`Editor::crossing_scene_night`]).
    scene_night: SceneNight,
    /// How far the scene had come in at the last tick ([`lumap_core::ambient::Look::mix`]).
    scene_mix: f64,
    /// How many times a person has done something on the phone ([`Editor::phone_touches`]).
    phone_touches: u64,
    /// Asleep in the night, and kept asleep until then (seconds since 1970): see `night_kept.rs`.
    asleep_until: Option<f64>,
    /// Seconds the room takes to come back from the sleep it last woke from.
    wake_secs: f64,
    /// The countdown pins that have rung, read from this computer's file when first asked, and
    /// the show they are of.
    rung: Option<(String, std::collections::BTreeMap<String, u64>)>,
    /// lumap started with the room asleep: until it is up again no show takes the wall from the
    /// night, however lumap started and whatever it opened.
    from_start: bool,
    /// Presence started dark before the hour was known.
    hour_unsure: bool,
    /// How far the room is lit whatever presence holds, 0 to 1, and the seconds that takes (`0.0`:
    /// it is on its way back to presence).
    lift: f64,
    lift_secs: f64,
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
        // Anybody's program can switch it. A room that started asleep wakes for a person alone,
        // whose click or phone says so itself.
        if !enabled && !self.kept_dark_from_start() {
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

    /// Wakes the room smoothly from stillness sleep blackout: a person asked.
    pub fn wake_from_sleep(&mut self, now: f64) {
        let mut out = kept::Decided::default();
        with_night_mut(self.session_id, |rt| {
            rt.wake(kept::Awake::Somebody, &mut out);
            rt.wake_secs = WAKE_FADE_SECS;
            rt.last_tick = Some(now);
        });
        self.night_decided(out, now);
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
        let appearance = cfg.appearance(hour);
        let active_zone = self.follower_active_zone();
        // The bed is the zone that says it is one; an old show's is the one named so.
        let camera = &self.project.camera;
        let in_bed_zone = active_zone
            .as_deref()
            .is_some_and(|z| camera.zone_is_bed(z));
        let in_non_bed_zone = active_zone
            .as_deref()
            .is_some_and(|z| !z.is_empty() && !camera.zone_is_bed(z));
        let hours = self.night_hours(&cfg);
        let someone_moving = self.presence.seeing_someone || !self.hand_cursor.is_empty();
        // A show on the wall is a room awake: it never falls asleep under one, and its
        // stillness is counted again from the show's end.
        let show_has_wall = self.a_show_has_the_wall();
        let a_show_plays = self.a_show_plays();
        let live = self.show_mode;
        let scene_mix = self.ambient.look().mix;
        let phase = self.ambient.phase();
        let arriving = matches!(phase, Phase::FadingIn | Phase::On);
        let scene_up = phase == Phase::On;
        let allow_sleep = cfg.sleep_after_minutes > 0
            && !hours.up
            && !in_non_bed_zone
            && (appearance.is_active() || in_bed_zone);

        let mut out = kept::Decided::default();
        let (status, moved) = with_night_mut(self.session_id, |rt| {
            let dt = rt.last_tick.map_or(0.0, |prev| (now - prev).max(0.0));
            rt.last_tick = Some(now);
            let prev_fade = rt.sleep_fade;
            let prev_app = rt.last_appearance;
            rt.last_appearance = appearance;

            let here = std::mem::take(&mut rt.person_here);
            let touched = std::mem::take(&mut rt.person_touched);
            // A room that lumap started asleep is woken by a person and never by a program.
            let touched = if rt.from_start { here } else { touched };
            (out.dt, out.here) = (dt, here);
            let prev_hold = rt.show_hold;
            let still_crossing = !show_has_wall && rt.scene_still_crossing(phase, live);
            if show_has_wall {
                rt.show_hold = 1.0;
                rt.scene_carried = a_show_plays;
                // Somebody who got up is watching the show now: their Path Light fades out,
                // as when it is cancelled.
                fade_out_path_light(rt, now);
            } else if still_crossing {
                // A rehearsal is over and the scene is still on its way: it keeps its own
                // night until it is up or gone, or it would flash up at full light.
            } else if live || (scene_up && rt.scene_carried) {
                // The scene came in with the night on it already, out of black or over the
                // show, and as in a room awake: there is nothing left to bring back.
                if rt.show_hold > 0.0 {
                    rt.sleep_fade = 0.0;
                }
                rt.show_hold = 0.0;
            } else {
                // A stalled frame moves it half a second at most: never a jump.
                rt.show_hold = (rt.show_hold - dt.min(0.5) / NIGHT_RETURN_SECS).max(0.0);
            }

            rt.morning_came(hours, &mut out);
            // A room asleep in the night stays asleep: through a restart, and through somebody
            // turning over in bed or crossing the room. A person at the controls wakes it.
            let held = rt.held(hours.utc) && cfg.sleep_after_minutes > 0;
            let stirring = someone_moving || in_non_bed_zone;
            if touched {
                // Also while the morning comes up: somebody at the controls does not wait for it.
                rt.wake_secs = WAKE_FADE_SECS;
            }
            if touched || show_has_wall || (stirring && !held) {
                rt.wake(kept::Awake::Somebody, &mut out);
            } else if held {
                out.glow = stirring && hours.movement_wakes;
            } else if !allow_sleep {
                // Sleep switched off is somebody's doing; the hours ending is the morning.
                let why = if cfg.sleep_after_minutes == 0 {
                    kept::Awake::Somebody
                } else {
                    kept::Awake::Hours
                };
                rt.wake(why, &mut out);
            } else {
                let since = *rt.still_since.get_or_insert(now);
                let target_secs = f64::from(cfg.sleep_after_minutes) * 60.0;
                if (now - since).max(0.0) >= target_secs {
                    rt.asleep = true;
                }
            }

            rt.hold_until_morning(hours, &mut out);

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
                let step = if dt > 0.0 {
                    dt / rt.wake_fade_secs()
                } else {
                    0.0
                };
                rt.sleep_fade = (rt.sleep_fade - step).max(0.0);
            }
            // Up again, all the way: from here on a show has the wall as always.
            rt.from_start &= rt.asleep || rt.sleep_fade > 0.0;

            let changed = (rt.sleep_fade - prev_fade).abs() > 1e-6
                || rt.last_appearance != prev_app
                || (rt.show_hold - prev_hold).abs() > 1e-9;
            let status = build_night_status(&cfg, appearance, rt, a_show_plays);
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
            (status, changed)
        });
        if moved {
            self.invalidate_frame_scenes();
        }
        self.night_decided(out, now);
        self.tick_presence_lift(hours, out);
        self.tick_quiet(now);
        self.tick_notice_manners();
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
        !self.kept_dark_from_start()
            && (self.a_show_plays() || self.trying().is_some() || self.game_is_being_played())
    }

    /// True while a show plays on the wall: the wind-down waits for its end and no Path Light
    /// shows. Live, that is whenever the ambient scene does not have the wall
    /// ([`Self::ambient_scene_has_the_wall`]: a held last cue, a one-cue show and one performed
    /// by hand are shows too), a list is part way through or a game is played. While editing it
    /// is a rehearsal: the list running or fading, or a song of the show playing.
    /// A room that lumap started asleep is no show until it is up.
    pub(crate) fn a_show_plays(&self) -> bool {
        if self.kept_dark_from_start() {
            false
        } else if self.show_mode {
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

    /// A person is at the controls, plainly: a click, a key or the wheel in one of lumap's
    /// windows, or a phone. The room is not asleep, however it started, and its stillness is
    /// counted again from now.
    pub fn person_touched(&mut self) {
        self.person_moved();
        self.controls_touched();
    }

    /// The pointer moved in one of lumap's windows: enough to light a room that started dark or
    /// asleep, and no more (a mouse that is knocked wakes no other sleeping room).
    pub fn person_moved(&mut self) {
        with_night_mut(self.session_id, |rt| rt.person_here = true);
    }

    /// A control was used, by a hand or by a program (an OSC message, a MIDI control, the lab):
    /// the room is not asleep, unless lumap started it dark or asleep, which waits for
    /// [`Self::person_touched`].
    pub fn controls_touched(&mut self) {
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
    /// notice, a program's answer over OSC, the companion and rules are not; what may be either
    /// is taken as not, so nothing automatic wakes a sleeping room. Nor is a value repeated by
    /// a controller that sends its faders over and over: `was` is what it was before
    /// ([`Self::value_sent`]). Asking for the Path Light is for a room that sleeps on.
    pub(crate) fn note_person(&mut self, env: &CommandEnvelope, was: Option<&ParamValue>) {
        let moved = || was.is_none() || was != self.value_sent(env).as_ref();
        let person = match (env.actor, &env.command) {
            (_, BusCommand::DispatchNotification { .. }) => false,
            (Actor::PhoneRemote | Actor::Midi, BusCommand::SetParam { address, .. }) => {
                address != "/ambient/path_light"
                    && !address.starts_with("/notify")
                    && (env.actor == Actor::PhoneRemote || moved())
            }
            (Actor::Person | Actor::Palette | Actor::Shortcut | Actor::PhoneRemote, _) => true,
            (Actor::Osc, BusCommand::SetParam { address, .. }) => {
                ["/show/", "/surface/", "/output/", "/source/", "/cue/"]
                    .iter()
                    .any(|of_a_show| address.starts_with(of_a_show))
                    && moved()
            }
            _ => false,
        };
        if person {
            if env.actor == Actor::PhoneRemote {
                self.count_phone_touch();
                self.person_touched();
            } else {
                self.controls_touched();
            }
        }
    }

    /// Counts what a person does on the phone that never goes through the command bus: the
    /// Nightstand Dock, Focus, a sketch, a style pack and the rest of its panels. Not the Path
    /// Light, not the phone's own screen (somebody in bed dims it), and nothing a phone or a
    /// program may send by itself: the light it measures, a game's
    /// heartbeat, a webhook, a shortcut's link, a message to the companion.
    pub(crate) fn note_phone(&mut self, command: &RemoteCommand) {
        let by_hand = match command {
            RemoteCommand::Dock(act) => !matches!(
                act,
                DockAction::PathLight { .. } | DockAction::Dimmer(_) | DockAction::TapGuard(_)
            ),
            RemoteCommand::PutBack
            | RemoteCommand::CompanionHush
            | RemoteCommand::SetFocus(_)
            | RemoteCommand::RecallAtmosphere(_)
            | RemoteCommand::SaveAtmosphere { .. }
            | RemoteCommand::AmbientStylePack(_)
            | RemoteCommand::RoomEdge { .. }
            | RemoteCommand::RoomPalette(_)
            | RemoteCommand::Sketch(_)
            | RemoteCommand::Soundboard(_)
            | RemoteCommand::MemoryPinAdd { .. }
            | RemoteCommand::MemoryPinDismiss { .. }
            | RemoteCommand::PhonePointer(_)
            | RemoteCommand::WallItemAction(_)
            | RemoteCommand::Cast(_)
            | RemoteCommand::GameJoin { .. }
            | RemoteCommand::SetKeepPersonalOnPhone(_)
            | RemoteCommand::ClearPrivateInbox
            | RemoteCommand::TrackpadKeyboard(_)
            | RemoteCommand::RoomWalk(_)
            | RemoteCommand::AssistantAsk(_)
            | RemoteCommand::AssistantApprove { .. }
            | RemoteCommand::AssistantStop
            | RemoteCommand::AssistantUndo => true,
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

/// `st` brought `share` of the way (`0.0..=1.0`) from nothing to the night it is: how the
/// night comes back over a wall a show has just given back.
fn share_of(st: NightStatus, share: f64) -> NightStatus {
    let s = share as f32;
    NightStatus {
        mix: st.mix * s,
        warmth: st.warmth * s,
        max_luminance: 1.0 - (1.0 - st.max_luminance) * s,
        sleep_fade: st.sleep_fade * share,
        ..st
    }
}

/// The night as it is this moment, ready to be laid over a picture.
struct NightLayer {
    st: NightStatus,
    path_lvl: f32,
    path_warmth: f32,
}

impl NightLayer {
    /// `share` (`0.0..=1.0`) of the night `st` with a Path Light at `path_lvl`.
    fn of(st: NightStatus, share: f64, path_lvl: f32, path_warmth: f32) -> Self {
        Self {
            st: share_of(st, share),
            path_lvl: path_lvl * share as f32,
            path_warmth,
        }
    }

    fn path_on(&self) -> bool {
        self.path_lvl > 1e-4
    }

    fn warmth(&self) -> f32 {
        self.st.warmth.max(if self.path_on() {
            self.path_warmth
        } else {
            0.0
        })
    }

    fn cap(&self) -> f32 {
        if self.path_on() && self.st.sleep_fade >= 0.5 {
            self.path_lvl.clamp(0.05, PATH_LIGHT_MAX_LUM)
        } else {
            self.st.max_luminance
        }
    }

    /// `master` as the sleep and the glow leave it, before the night filter's cap.
    fn master(&self, master: f64) -> f64 {
        if self.st.sleep_fade <= 1e-6 {
            return master;
        }
        let sleep_master = master * (1.0 - self.st.sleep_fade);
        if !self.path_on() {
            return sleep_master.clamp(0.0, 1.0);
        }
        // The glow lifts the night's own dark, never a Blackout the picture already had: the
        // operator's Blackout stays black. The night filter multiplies Master by its luminance
        // cap afterwards (`apply_night_to_post`), so Master is lifted to the glow over that
        // cap: the wall shows the glow's level, not the glow times the cap (0.1 x 0.1 = 0.01,
        // a glow nobody sees).
        let lift = f64::from(self.path_lvl) / f64::from(self.cap().clamp(0.05, 1.0));
        sleep_master.max(lift).clamp(0.0, 1.0)
    }

    /// What this night does to the ambient scene, which is drawn at a Master of 1.
    fn on_scene(&self) -> SceneNight {
        let light = self.master(1.0) * f64::from(self.cap().clamp(0.05, 1.0));
        SceneNight {
            dark: (1.0 - light).clamp(0.0, 1.0),
            warmth: self.warmth(),
        }
    }

    fn lay_over(&self, p: &mut Project) {
        p.night_mode.enabled = self.st.mix > 1e-6 || self.path_on();
        p.night_mode.warmth = self.warmth();
        p.night_mode.max_luminance = self.cap();
        p.master = self.master(p.master);
        if self.st.sleep_fade >= 0.999 && !self.path_on() && !self.st.orientation_sliver {
            p.blackout = true;
        }
    }
}

/// Begins the 8-second fade-out of a running Path Light; one already fading out keeps its
/// nearer end. The one way a Path Light ends early: cancelled, or a show taking the wall.
fn fade_out_path_light(rt: &mut NightRuntime, now: f64) {
    if path_light_running(rt, now) {
        let fade_end = now + PATH_LIGHT_FADE_OUT_SECS;
        rt.path_light_end = rt.path_light_end.map(|end| end.min(fade_end));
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

#[path = "night_kept.rs"]
pub mod kept;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "ambient_night_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "ambient_night_live_tests.rs"]
mod live_tests;
