//! What of the night outlives a restart: that the room is asleep and until when, and which
//! countdowns have rung.
//!
//! A room that runs all week is restarted in the night (Windows installs an update, the
//! watchdog starts lumap again). "Asleep" was in memory only, so the wall lit at 3 am. It is
//! now kept in `room-night.toml` in this computer's settings folder, never in the show: a show
//! copied to another room is not asleep there. A room that fell asleep in its night hours stays
//! asleep until the morning (the end of Evening wind-down's hours), through a restart and
//! through somebody turning over in bed. A person at the controls wakes it as before, and so does
//! the time somebody set to be woken at (*Wake me*), which nothing here may keep dark.

use super::{with_night, with_night_mut, WAKE_FADE_SECS};
use crate::state::Editor;
use lumap_core::last_light::LastLightConfig;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The file, inside the settings folder.
pub const FILE_NAME: &str = "room-night.toml";

/// Seconds the morning takes to come up over a room that slept through the night.
pub const MORNING_FADE_SECS: f64 = 60.0;

/// No night is longer: an "asleep until" further off (the clock was wrong when it was written)
/// is not believed.
const LONGEST_NIGHT_SECS: f64 = 24.0 * 3600.0;

/// Hours from the wake time somebody set in which the room does not fall asleep again.
const UP_HOURS: f64 = 1.0;

/// Seconds of dim Path Light that movement gets when *Movement wakes the room at night* is on.
const MOVEMENT_GLOW_SECS: f64 = 60.0;

/// Seconds after its time that a countdown still counts as coming due: later than that (the
/// computer was off, the room was asleep) it is overdue, and rings by day. Countdowns are looked
/// at once a minute, so one is up to a minute late in a room where all is well, and more when a
/// frame stalls: ten minutes, as a timed rule has (`STILL_RUNS` in `room_time.rs`).
const RINGS_ON_TIME_SECS: f64 = 600.0;

/// One show's night on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct ShowNight {
    /// Asleep until then, in seconds since 1970.
    #[serde(skip_serializing_if = "Option::is_none")]
    asleep_until: Option<u64>,
    /// The countdown pins that have rung, and the time each was due.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    rung: BTreeMap<String, u64>,
}

/// Every show's night, under the name its consents are kept under.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    shows: BTreeMap<String, ShowNight>,
}

fn read(dir: &Path) -> Book {
    std::fs::read_to_string(dir.join(FILE_NAME))
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

/// Changes the night of the show `key` in the file in `dir`. A file that cannot be written
/// costs a dark wall after the next restart, not the show: it is said in the log and no more.
fn change(dir: &Path, key: &str, f: impl FnOnce(&mut ShowNight)) {
    let mut book = read(dir);
    let mut night = book.shows.remove(key).unwrap_or_default();
    f(&mut night);
    if night != ShowNight::default() {
        book.shows.insert(key.to_string(), night);
    }
    let written = toml::to_string(&book)
        .map_err(|e| e.to_string())
        .and_then(|text| {
            lumap_control::platform::write_owner_only(&dir.join(FILE_NAME), &text)
                .map_err(|e| e.to_string())
        });
    if let Err(e) = written {
        log::warn!("the room's night was not kept for a restart: {e}");
    }
}

/// What a tick of the night decided that has to leave the night's own state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Decided {
    /// "Asleep until" changed: write it.
    pub kept_changed: bool,
    /// Somebody moved in a room that stays asleep and may have a dim light for it.
    pub glow: bool,
    /// A person was here: at one of lumap's windows, or on a phone ([`Editor::person_touched`],
    /// [`Editor::person_moved`]).
    pub here: bool,
    /// Seconds since the last tick.
    pub dt: f64,
}

/// What the night's hours say at this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Hours {
    /// Now, in seconds since 1970.
    pub utc: f64,
    /// When a room asleep now gets up, inside the night's hours: the morning, or the wake time
    /// somebody set when that is sooner. `None` by day.
    pub morning: Option<f64>,
    /// The wake time somebody set came less than [`UP_HOURS`] ago.
    pub up: bool,
    /// The hour is known and outside the night's hours.
    pub day: bool,
    /// *Movement wakes the room at night* is on.
    pub movement_wakes: bool,
}

/// Why a room is not, or no longer, asleep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Awake {
    /// A person at the controls (sleep switched off too), a show, or somebody moving by day.
    Somebody,
    /// The hours are over.
    Hours,
}

impl super::NightRuntime {
    /// True while a room that fell asleep in the night is kept asleep at `utc`.
    pub(super) fn held(&self, utc: f64) -> bool {
        self.asleep && self.asleep_until.is_some_and(|until| utc < until)
    }

    /// The morning has come for a room kept asleep, or the wake time for one asleep at any hour:
    /// it wakes, slowly. By day it wakes whatever time is kept: a clock or a time zone put right
    /// in the night must not hold the room dark until the next morning. A clock put forward past
    /// the kept time into another night does not light it: it sleeps on to that night's morning.
    pub(super) fn morning_came(&mut self, hours: Hours, out: &mut Decided) {
        let passed = self.asleep_until.is_some_and(|until| hours.utc >= until);
        let by_day = hours.day && self.asleep_until.is_some();
        if hours.up || by_day || (passed && hours.morning.is_none()) {
            self.wake(Awake::Hours, out);
        } else if passed {
            self.hold_until_morning(hours, out);
        }
    }

    /// The room is awake (it may not have slept): its stillness is counted again.
    pub(super) fn wake(&mut self, why: Awake, out: &mut Decided) {
        if self.asleep {
            self.wake_secs = match why {
                Awake::Somebody => WAKE_FADE_SECS,
                Awake::Hours => MORNING_FADE_SECS,
            };
        }
        self.still_since = None;
        self.asleep = false;
        out.kept_changed |= self.asleep_until.take().is_some();
    }

    /// A room asleep in its night hours is asleep until the morning, which moves when somebody
    /// sets another wake time or other hours (by more than a minute: the clock's own jitter is
    /// not written down).
    pub(super) fn hold_until_morning(&mut self, hours: Hours, out: &mut Decided) {
        let Some(morning) = hours.morning.filter(|_| self.asleep) else {
            return;
        };
        if self
            .asleep_until
            .is_none_or(|until| (until - morning).abs() > 60.0)
        {
            self.asleep_until = Some(morning);
            out.kept_changed = true;
        }
    }

    /// Seconds the room takes to come back from asleep.
    pub(super) fn wake_fade_secs(&self) -> f64 {
        if self.wake_secs > 0.0 {
            self.wake_secs
        } else {
            WAKE_FADE_SECS
        }
    }
}

impl Editor {
    /// Where this show's night is kept: `None` for a show never saved, which has none.
    fn night_file(&self) -> Option<(PathBuf, String)> {
        let dir = self.consents.dir.clone()?;
        let key = crate::consents::show_key(self.path.as_deref()?);
        Some((dir, key))
    }

    /// The night's hours now, for [`Editor::tick_night_mode`].
    pub(super) fn night_hours(&self, cfg: &lumap_core::night::NightModeConfig) -> Hours {
        let utc = self.unix_now();
        let hour = self.known_hour();
        let wake = LastLightConfig::from_project_extra(&self.project)
            .wake_me
            .map(lumap_core::last_light::ClockTime::decimal_hour);
        let morning = hour
            .and_then(|hour| cfg.hours_to_waking(hour, wake))
            .map(|hours| utc + hours * 3600.0);
        let up = hour
            .zip(wake)
            .is_some_and(|(hour, wake)| (hour - wake).rem_euclid(24.0) < UP_HOURS);
        Hours {
            utc,
            morning,
            up,
            day: hour.is_some_and(|hour| !cfg.in_night_hours(hour)),
            movement_wakes: cfg.movement_wakes,
        }
    }

    /// Acts on what a tick of the night decided.
    pub(super) fn night_decided(&mut self, decided: Decided, now: f64) {
        if decided.kept_changed {
            self.keep_asleep_until();
            self.remote_dirty = true;
        }
        if decided.glow && self.path_light_remaining_secs(now) < MOVEMENT_GLOW_SECS / 2.0 {
            self.trigger_path_light(now, MOVEMENT_GLOW_SECS, 0.10, 0.92, Vec::new());
        }
    }

    /// Moves [`Editor::presence_lift`]. The wake time somebody set lights the room over a minute
    /// though presence holds it dark (whoever lies still in bed is not seen), for an hour. A
    /// room that started dark comes up at once for a person at lumap's windows or on a phone, also
    /// when its camera sees too little to say who is there, and is from then on a room like any
    /// other. A message from a program does not light it.
    /// Without a camera it comes up in the morning too.
    pub(super) fn tick_presence_lift(&mut self, hours: Hours, out: Decided) {
        let hour = self.scene_hour();
        let night = hour.is_none_or(|h| self.project.night_mode.in_night_hours(h));
        let unsure = with_night(self.session_id, |rt| rt.hour_unsure);
        if unsure && hour.is_some() {
            with_night_mut(self.session_id, |rt| rt.hour_unsure = false);
            if !night {
                self.start_presence_by_day();
            }
        }
        let no_picture = self.presence_waits_for_camera();
        let started_dark = self.room_started_dark();
        let before = self.presence_lift();
        // A stalled frame moves it half a second at most: never a jump to full light.
        let dt = out.dt.min(0.5);
        let lift = with_night_mut(self.session_id, |rt| {
            if started_dark && out.here {
                rt.lift_secs = WAKE_FADE_SECS;
            } else if !started_dark && !hours.up {
                rt.lift_secs = 0.0;
            } else if (hours.up || (no_picture && !night)) && rt.lift_secs <= 0.0 {
                rt.lift_secs = MORNING_FADE_SECS;
            }
            rt.lift = if rt.lift_secs > 0.0 {
                (rt.lift + dt / rt.lift_secs).min(1.0)
            } else {
                (rt.lift - dt / MORNING_FADE_SECS).max(0.0)
            };
            rt.lift
        });
        if started_dark && lift >= 1.0 {
            self.start_presence_by_day();
        }
        if (lift - before).abs() > 0.0 {
            self.invalidate_frame_scenes();
        }
    }

    /// How far the room is lit whatever presence holds, 0 to 1.
    pub(in crate::state) fn presence_lift(&self) -> f64 {
        with_night(self.session_id, |rt| rt.lift)
    }

    /// True while a room that was asleep when lumap started is not up yet: it is dark whatever
    /// lumap opened, a live show or a game included.
    pub(crate) fn kept_dark_from_start(&self) -> bool {
        with_night(self.session_id, |rt| rt.from_start)
    }

    /// Writes "asleep until" as it is now where a restart finds it.
    pub(super) fn keep_asleep_until(&self) {
        let Some((dir, key)) = self.night_file() else {
            return;
        };
        let until = self.asleep_until().map(|until| until.max(0.0) as u64);
        change(&dir, &key, |night| night.asleep_until = until);
    }

    /// Until when the room is kept asleep, in seconds since 1970; `None` when it is not.
    #[must_use]
    pub fn asleep_until(&self) -> Option<f64> {
        let utc = self.unix_now();
        with_night(self.session_id, |rt| {
            rt.asleep_until.filter(|_| rt.held(utc))
        })
    }

    /// "Asleep until 7:00", for the night card; `None` when the room is not kept
    /// asleep.
    #[must_use]
    pub fn asleep_until_line(&self) -> Option<String> {
        let until = self.asleep_until()?;
        let hour = self.hour_at(until)?;
        let minutes = (hour * 60.0).round() as u32 % 1440;
        Some(format!("Asleep until {}:{:02}", minutes / 60, minutes % 60))
    }

    /// Switches *Movement wakes the room at night* (undoable). On, somebody moving in a room
    /// asleep in the night gets a dim Path Light; off, the room stays dark.
    pub fn set_movement_wakes(&mut self, on: bool) -> bool {
        self.edit_night_mode("Movement wakes the room at night", |cfg| {
            cfg.movement_wakes = on;
        })
    }

    /// lumap has opened its show, `by_itself` (the computer started, or lumap started itself
    /// again) or because a person opened it: what the night left dark stays dark, and the
    /// status line says so.
    pub fn opened_in_the_night(&mut self, by_itself: bool) {
        if by_itself {
            self.come_back_dark();
        }
        if self.stay_asleep_after_restart() {
            let until = self.asleep_until_line().unwrap_or_else(|| "Asleep".into());
            let said = self.status.trim_end_matches('.');
            let stop = if said.is_empty() { "" } else { ". " };
            self.status = format!("{said}{stop}{until}: the wall stays dark.");
        }
    }

    /// lumap came back by itself: in the night's hours room presence starts dark
    /// ([`Editor::start_presence_dark`]).
    pub(crate) fn come_back_dark(&mut self) {
        if self.start_presence_dark() {
            let hour_unsure = self.known_hour().is_none();
            with_night_mut(self.session_id, |rt| rt.hour_unsure = hour_unsure);
            self.invalidate_frame_scenes();
        }
    }

    /// A room that was asleep when lumap stopped is asleep now, however lumap started and
    /// whatever it opened, until its time or until a person does something. True when the wall
    /// stays dark.
    pub fn stay_asleep_after_restart(&mut self) -> bool {
        let Some((dir, key)) = self.night_file() else {
            return false;
        };
        let Some(until) = read(&dir).shows.get(&key).and_then(|n| n.asleep_until) else {
            return false;
        };
        let (utc, until) = (self.unix_now(), until as f64);
        let night = &self.project.night_mode;
        let day = self.known_hour().is_some_and(|h| !night.in_night_hours(h));
        if day || until <= utc || until - utc > LONGEST_NIGHT_SECS {
            change(&dir, &key, |night| night.asleep_until = None);
            return false;
        }
        let now = self.sources.time();
        with_night_mut(self.session_id, |rt| {
            rt.asleep = true;
            rt.from_start = true;
            rt.asleep_until = Some(until);
            rt.sleep_fade = 1.0;
            // Long still: it is asleep, not falling asleep.
            rt.still_since = Some(now - LONGEST_NIGHT_SECS);
            rt.person_touched = false;
            rt.person_here = false;
        });
        self.invalidate_frame_scenes();
        true
    }

    /// True when the countdown pin `id`, due at `due`, may ring at `utc`: once on this
    /// computer, however often lumap starts, and not into a room asleep in the night. One that
    /// is overdue in the night's hours waits for the morning, whether or not the room sleeps.
    pub(in crate::state) fn pin_may_ring(&self, id: &str, due: u64, utc: f64) -> bool {
        let overdue = utc - due as f64 > RINGS_ON_TIME_SECS;
        let night = || {
            let hour = self.hour_at(utc);
            hour.is_some_and(|h| self.project.night_mode.in_night_hours(h))
        };
        if with_night(self.session_id, |rt| rt.held(utc)) || (overdue && night()) {
            return false;
        }
        let file = self.night_file();
        let show = file.as_ref().map_or("", |(_, key)| key.as_str());
        let first = with_night_mut(self.session_id, |rt| {
            // Another show was opened: its pins are other pins.
            rt.rung.take_if(|kept| kept.0 != show);
            let (_, rung) = rt.rung.get_or_insert_with(|| {
                let kept = file
                    .as_ref()
                    .and_then(|(dir, key)| read(dir).shows.remove(key))
                    .map(|night| night.rung);
                (show.to_string(), kept.unwrap_or_default())
            });
            rung.insert(id.to_string(), due) != Some(due)
        });
        if let Some((dir, key)) = file.filter(|_| first) {
            let pins = &self.project.memory_pins.pins;
            let there: BTreeSet<&str> = pins.iter().map(|p| p.id.as_str()).collect();
            change(&dir, &key, |night| {
                night.rung.insert(id.to_string(), due);
                night.rung.retain(|pin, _| there.contains(pin.as_str()));
            });
        }
        first
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "night_kept_tests.rs"]
mod tests;
