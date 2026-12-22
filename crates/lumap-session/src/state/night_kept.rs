//! What of the night outlives a restart: that the room is asleep and until when, and which
//! countdowns have rung.
//!
//! A room that runs all week is restarted in the night (Windows installs an update, the
//! watchdog starts lumap again). "Asleep" was in memory only, so the wall lit at 3 am. It is
//! now kept in `room-night.toml` in this computer's settings folder, never in the show: a show
//! copied to another room is not asleep there. A room that fell asleep in its night hours stays
//! asleep until the morning (the end of Evening wind-down's hours), through a restart and
//! through somebody turning over in bed. A person at the controls wakes it as before.

use super::{with_night, with_night_mut, WAKE_FADE_SECS};
use crate::state::Editor;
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
}

/// What the night's hours say at this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Hours {
    /// Now, in seconds since 1970.
    pub utc: f64,
    /// When this night's morning comes, inside the night's hours; `None` by day.
    pub morning: Option<f64>,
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

    /// The morning has come for a room kept asleep: it wakes, slowly.
    pub(super) fn morning_came(&mut self, utc: f64, out: &mut Decided) {
        if self.asleep_until.is_some_and(|until| utc >= until) {
            self.wake(Awake::Hours, out);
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

    /// A room asleep in its night hours is asleep until the morning.
    pub(super) fn hold_until_morning(&mut self, hours: Hours, out: &mut Decided) {
        if self.asleep && self.asleep_until.is_none() {
            if let Some(morning) = hours.morning {
                self.asleep_until = Some(morning);
                out.kept_changed = true;
            }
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
        let morning = self
            .known_hour()
            .and_then(|hour| cfg.hours_to_morning(hour))
            .map(|hours| utc + hours * 3600.0);
        Hours {
            utc,
            morning,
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

    /// A room that was asleep when lumap stopped is asleep now: called when lumap goes live by
    /// itself, or comes back as it was in the editor (the computer started, or lumap started
    /// itself again), never when a person opens it. True when the wall stays dark.
    pub fn stay_asleep_after_restart(&mut self) -> bool {
        let Some((dir, key)) = self.night_file() else {
            return false;
        };
        let Some(until) = read(&dir).shows.get(&key).and_then(|n| n.asleep_until) else {
            return false;
        };
        let (utc, until) = (self.unix_now(), until as f64);
        if until <= utc || until - utc > LONGEST_NIGHT_SECS {
            change(&dir, &key, |night| night.asleep_until = None);
            return false;
        }
        let now = self.sources.time();
        with_night_mut(self.session_id, |rt| {
            rt.asleep = true;
            rt.asleep_until = Some(until);
            rt.sleep_fade = 1.0;
            // Long still: it is asleep, not falling asleep.
            rt.still_since = Some(now - LONGEST_NIGHT_SECS);
            rt.person_touched = false;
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
