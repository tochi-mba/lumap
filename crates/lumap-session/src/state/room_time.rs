//! What time it is in the room, for the scene, the automations, the lamp and the sun: one
//! clock, which nothing on the screen can stop. An hour that is only being looked at is kept
//! apart: [`Editor::preview_hour`] changes the editor's own picture, and an hour held for a
//! photograph ([`Editor::hold_hour`]) changes what is drawn on the wall and lets go by itself.
//! Neither is ever read by a rule or the lamp.

use super::Editor;
use lumap_core::room_clock::{Reading, Zone};
use lumap_core::rules::watch::{clock_tick, SunWatch};
use lumap_sources::live_input::localtime;

/// A timed rule this many minutes late (the computer was asleep, or busy) still runs; one that
/// is later than that is left for its next time.
const STILL_RUNS: u32 = 10;

/// How many seconds an hour held on the wall stays before the clock takes over again.
const HOLD_SECS: f64 = 600.0;

/// The time of day a clock held still reads (`LUMAP_CLOCK_TIME`), in seconds since midnight.
pub(super) fn fixed_clock() -> Option<f64> {
    use lumap_sources::timepiece::{parse_time, FIXED_TIME_VAR};
    parse_time(&std::env::var(FIXED_TIME_VAR).ok()?)
}

/// An hour of the day held on the wall in place of the clock's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldHour {
    /// The hour, 0 to 24.
    pub hour: f64,
    /// When it lets go, on the app's clock.
    pub until: f64,
}

impl Editor {
    /// UTC in seconds since 1970, and the room's time zone (`None` until the system has said
    /// it). A clock held still (`LUMAP_CLOCK_TIME`) reads its time on one day, in no zone.
    fn clock_reading(&self) -> (f64, Option<Zone>) {
        if let Some(secs) = self.fixed_clock_secs {
            let midnight = lumap_sources::timepiece::FIXED_DATE_UNIX.div_euclid(86_400) * 86_400;
            return (midnight as f64 + secs, Some(Zone::fixed(0)));
        }
        let utc = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        (utc, localtime::zone())
    }

    /// Now, in seconds since 1970, by the clock the room reads (one held still included).
    pub(in crate::state) fn unix_now(&self) -> f64 {
        self.clock_reading().0
    }

    /// The local hour of the day (0 to 24) at `utc` seconds since 1970; `None` while the time
    /// zone is not known.
    pub(in crate::state) fn hour_at(&self, utc: f64) -> Option<f64> {
        self.clock_reading().1.map(|z| z.hour_at(utc))
    }

    /// The local hour of the day (0 to 24); `None` while the time zone is not known. What acts
    /// on the hour waits for this one.
    #[must_use]
    pub fn known_hour(&self) -> Option<f64> {
        let (utc, zone) = self.clock_reading();
        zone.map(|z| z.hour_at(utc))
    }

    /// The local hour of the day (0 to 24), UTC's while the time zone is not known: for a
    /// picture or a lamp, where a second of the wrong colour does nothing.
    #[must_use]
    pub fn local_hour(&self) -> f64 {
        let (utc, zone) = self.clock_reading();
        zone.unwrap_or_default().hour_at(utc)
    }

    /// The hour of the show, for the looks that draw for it: the room clock's time, date and
    /// today's sunrise and sunset at the show's place (guessed from the time zone until one is
    /// set), or an hour held on the wall for a photograph. Read once a frame from the clock
    /// already read here, so a clock held still holds it too, on the March equinox.
    #[must_use]
    pub fn show_hour(&self) -> lumap_sources::ShowHour {
        let (utc, zone) = self.clock_reading();
        let offset = zone.unwrap_or_default().offset_at(utc.floor() as i64);
        let place = self
            .project
            .ambient
            .location
            .unwrap_or_else(|| lumap_core::sun::SunLocation::from_utc_offset(offset));
        let hour = lumap_sources::ShowHour::at(utc, offset, place);
        match self.held_hour.filter(|h| self.sources.time() < h.until) {
            Some(held) => hour.with_seconds(held.hour * 3600.0),
            None => hour,
        }
    }

    /// The hour the scene is drawn for: the room's, or UTC's once the system has been asked and
    /// does not say. `None` in the first moments after a start, when it is still being asked:
    /// the wall stays dark rather than show another hour's pieces.
    pub(super) fn scene_hour(&self) -> Option<f64> {
        self.known_hour()
            .or_else(|| localtime::unknown().then(|| self.local_hour()))
    }

    /// What to say when the system does not tell lumap the time zone; `None` when all is well.
    #[must_use]
    pub fn clock_trouble(&self) -> Option<&'static str> {
        (self.fixed_clock_secs.is_none() && localtime::unknown()).then_some(
            "lumap does not know the local time: this computer did not say its time zone. Parts \
             of the day and timed automations may be wrong.",
        )
    }

    /// Holds `hour` on the wall in place of the clock's, to look at the pieces of that part of
    /// the day; `None` lets go. It lets go by itself after ten minutes, so a room is never left
    /// in it. Rules and the lamp keep the real time.
    pub fn hold_hour(&mut self, hour: Option<f64>) {
        let until = self.sources.time() + HOLD_SECS;
        self.held_hour = hour.filter(|h| h.is_finite()).map(|h| HeldHour {
            hour: h.rem_euclid(24.0),
            until,
        });
    }

    /// The hour held on the wall at `now`, let go when its time is up.
    pub(super) fn hour_held_at(&mut self, now: f64) -> Option<f64> {
        self.held_hour = self.held_hour.filter(|h| now < h.until);
        self.held_hour.map(|h| h.hour)
    }

    /// The clock monitors: every minute that has passed (`Schedule`), a new part of the day
    /// (`Time of day`, following the real sun when the room does), and sunrise or sunset (`Sun
    /// event`). While the time zone is not known they wait.
    pub(super) fn tick_rule_clock(&mut self, now_s: f64) {
        let (utc, zone) = self.clock_reading();
        self.tick_rule_clock_at(utc, zone, now_s);
    }

    /// The clock monitors at `utc` seconds since 1970 in `zone`: what the app runs every frame
    /// with the time the computer says.
    pub fn tick_rule_clock_at(&mut self, utc: f64, zone: Option<Zone>, now_s: f64) {
        let Some(reading) = self.rules.watch.clock.tick(utc, zone) else {
            return;
        };
        let _ = self.tick_piece_and_widget_audio(utc, &reading);
        let Reading {
            hour,
            fresh,
            passed,
        } = reading;
        if fresh {
            // The time turned out to be another one: the sun did not rise, it was already up.
            self.rules.watch.day_part = None;
            self.rules.watch.sun = SunWatch::default();
        }
        let due = passed.iter().position(|p| p.late <= STILL_RUNS);
        let due = due.map_or(&passed[..0], |first| &passed[first..]);
        if due.len() < passed.len() {
            log::info!(
                "the clock moved on by {} minutes: timed rules in the first {} of them wait for \
                 their next time",
                passed.len(),
                passed.len() - due.len()
            );
        }
        for at in due {
            self.dispatch_rule_event(clock_tick(*at), now_s);
        }
        self.tick_rule_day(hour, now_s);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::ambient::Phase;
    use lumap_core::project::{day_part, demo_project, Piece};
    use lumap_core::room_clock::Change;
    use lumap_core::rules::{Rule, RuleAction, RuleTrigger};

    /// Midnight UTC, 2026-12-18.
    const FRIDAY: i64 = 20_805 * 86_400;

    fn rule(id: &str, trigger: RuleTrigger) -> Rule {
        Rule {
            id: id.into(),
            name: id.into(),
            enabled: true,
            trigger,
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::WallToast {
                text: id.into(),
                duration_ms: 1000,
            }],
            cooldown_seconds: 0.0,
        }
    }

    fn at_time(id: &str, hour: u8, minute: u8) -> Rule {
        rule(
            id,
            RuleTrigger::Schedule {
                weekday: None,
                hour,
                minute,
            },
        )
    }

    fn sun(event: &str) -> Rule {
        rule(
            event,
            RuleTrigger::SunEvent {
                event: event.into(),
            },
        )
    }

    fn ran(e: &Editor, id: &str) -> bool {
        e.rules.engine.last_fired(id).is_some()
    }

    fn nothing_ran(e: &Editor) -> bool {
        e.project.rules.iter().all(|r| !ran(e, &r.id))
    }

    /// Runs the rules' clock from `from` to `to` UTC, ten seconds a step, and counts the runs
    /// of `id`.
    fn count(e: &mut Editor, id: &str, zone: Zone, from: i64, to: i64) -> usize {
        let mut runs = 0;
        let mut t = from;
        while t <= to {
            let before = e.rules.engine.last_fired(id);
            e.tick_rule_clock_at(t as f64, Some(zone), (t - from) as f64);
            runs += usize::from(e.rules.engine.last_fired(id) != before);
            t += 10;
        }
        runs
    }

    /// A room with a piece for the evening only, started with the computer at `hour`.
    fn started_at(hour: f64) -> Editor {
        let mut p = demo_project();
        let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
        let mut evening = Piece::new("evening", &surface, &source);
        evening.hours = Some(day_part("evening").unwrap().hours);
        p.ambient.pieces = vec![evening];
        p.ambient.enabled = true;
        p.ambient.fade_seconds = 1.0;
        p.rules = vec![sun("sunset"), at_time("nine", 21, 0)];
        let mut e = Editor::new(p, None);
        e.fixed_clock_secs = Some(hour * 3600.0);
        e.start_up();
        e
    }

    fn step(e: &mut Editor, now: f64) {
        e.tick_show(now);
        e.tick_rule_watches(now);
    }

    #[test]
    fn a_room_started_at_two_reaches_its_evening() {
        let mut e = started_at(14.0);
        step(&mut e, 0.0);
        step(&mut e, 1.0);
        assert_eq!(e.ambient_time, Some(14.0));
        assert!(e.current_ambient_pieces().is_empty());
        assert_eq!(e.ambient_look().light, 0.0, "dark, not the last show");
        assert!(nothing_ran(&e));
        for (i, hour) in [17.0, 18.0, 20.5, 21.0].into_iter().enumerate() {
            e.fixed_clock_secs = Some(hour * 3600.0);
            step(&mut e, 2.0 + i as f64);
        }
        step(&mut e, 10.0);
        assert_eq!(e.current_ambient_pieces().len(), 1, "the Evening piece");
        assert_eq!(e.ambient.phase(), Phase::On);
        assert_eq!(e.ambient_look().light, 1.0);
        assert!(ran(&e, "sunset") && ran(&e, "nine"));
    }

    #[test]
    fn looking_at_another_hour_sets_nothing_off() {
        let mut e = started_at(12.0);
        step(&mut e, 0.0);
        let lamp = e.lamp_hour();
        for (i, hour) in [12.0, 17.9, 18.1, 21.0, 23.9, 3.0, 7.5]
            .into_iter()
            .enumerate()
        {
            e.preview_hour = Some(hour);
            step(&mut e, 1.0 + i as f64);
            assert_eq!(e.ambient_time, Some(12.0), "the wall keeps the time");
            assert_eq!((e.local_hour(), e.lamp_hour()), (12.0, lamp));
        }
        assert!(nothing_ran(&e), "no rule ran");
        // The editor's own picture is the evening's, whatever the hour on the wall.
        let output = e.project.surfaces[0].output.clone();
        let draws = |e: &mut Editor| {
            crate::helpers::screen_scene_for(e, &output)
                .unwrap()
                .draws
                .len()
        };
        e.preview_hour = Some(21.0);
        let evening = draws(&mut e);
        e.preview_hour = Some(3.0);
        assert!(draws(&mut e) < evening);
        // Going live ends it.
        e.exit_show_mode();
        e.preview_hour = Some(21.0);
        e.enter_show_mode();
        assert_eq!(e.preview_hour, None);
    }

    #[test]
    fn an_hour_held_for_a_photograph_lets_go_by_itself() {
        let mut e = started_at(12.0);
        step(&mut e, 0.0);
        e.hold_hour(Some(45.0));
        step(&mut e, 1.0);
        assert_eq!(e.ambient_time, Some(21.0));
        assert_eq!(e.local_hour(), 12.0, "only what is drawn");
        assert!(nothing_ran(&e));
        step(&mut e, 599.0);
        assert_eq!(e.ambient_time, Some(21.0));
        step(&mut e, 600.0);
        assert_eq!((e.ambient_time, e.held_hour), (Some(12.0), None));
        e.hold_hour(Some(21.0));
        e.hold_hour(None);
        step(&mut e, 601.0);
        assert_eq!(e.ambient_time, Some(12.0));
        e.hold_hour(Some(f64::NAN));
        assert_eq!(e.held_hour, None);
    }

    #[test]
    fn a_rule_at_half_past_two_runs_once_on_both_nights_the_clocks_change() {
        let berlin = |offset, at, then| Zone {
            offset,
            next: Some(Change { at, offset: then }),
            guessed: false,
        };
        let change = FRIDAY + 3600;
        // Spring: 01:59 is followed by 03:00, and 02:30 is never on the clock.
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(at_time("half-two", 2, 30));
        let spring = berlin(3600, change, 7200);
        let hours = 3 * 3600;
        assert_eq!(
            count(&mut e, "half-two", spring, change - hours, change + hours),
            1
        );
        // Autumn: 02:59 is followed by 02:00, and 02:30 is there twice.
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(at_time("half-two", 2, 30));
        let autumn = berlin(7200, change, 3600);
        assert_eq!(
            count(&mut e, "half-two", autumn, change - hours, change + hours),
            1
        );
    }

    #[test]
    fn a_time_zone_that_arrives_late_sets_nothing_off() {
        // Five hours behind UTC at 14:00: without the zone it would be 19:00, after sunset,
        // and the right answer would look like the sun coming up.
        let mut e = Editor::new(demo_project(), None);
        for r in [sun("sunrise"), sun("sunset"), at_time("two", 14, 0)] {
            e.add_rule(r);
        }
        let start = (FRIDAY + 19 * 3600) as f64;
        for i in 0..20 {
            e.tick_rule_clock_at(start + f64::from(i), None, f64::from(i));
        }
        e.tick_rule_clock_at(start + 20.0, Some(Zone::fixed(-5 * 3600)), 20.0);
        e.tick_rule_clock_at(start + 21.0, Some(Zone::fixed(-5 * 3600)), 21.0);
        assert!(nothing_ran(&e));
        // The same when the last known offset stood in for it and was wrong.
        let guess = Zone {
            guessed: true,
            ..Zone::fixed(0)
        };
        e.tick_rule_clock_at(start + 30.0, Some(guess), 30.0);
        e.tick_rule_clock_at(start + 31.0, Some(Zone::fixed(-5 * 3600)), 31.0);
        assert!(nothing_ran(&e));
    }

    #[test]
    fn the_looks_are_told_the_hour_of_the_room_and_one_held_for_a_photograph() {
        let mut e = Editor::new(demo_project(), None);
        e.fixed_clock_secs = Some(14.5 * 3600.0);
        let hour = e.show_hour();
        assert_eq!(hour.seconds, 14.5 * 3600.0);
        assert_eq!(
            hour.date,
            (2026, 3, 20),
            "a clock held still holds its date"
        );
        assert!(hour.daylight().is_some(), "the afternoon of the equinox");
        e.hold_hour(Some(21.0));
        let held = e.show_hour();
        assert_eq!(held.seconds, 21.0 * 3600.0);
        assert_eq!((held.date, held.sun), (hour.date, hour.sun));
        assert_eq!(held.daylight(), None);
        e.hold_hour(None);
        assert_eq!(e.show_hour(), hour);
    }

    #[test]
    fn after_a_sleep_only_what_was_just_missed_runs() {
        let mut e = Editor::new(demo_project(), None);
        for r in [at_time("nine", 21, 0), at_time("eight", 20, 0)] {
            e.add_rule(r);
        }
        let zone = Some(Zone::fixed(0));
        e.tick_rule_clock_at((FRIDAY + 19 * 3600) as f64, zone, 0.0);
        e.tick_rule_clock_at((FRIDAY + 21 * 3600 + 300) as f64, zone, 1.0);
        assert!(ran(&e, "nine"), "five minutes late");
        assert!(!ran(&e, "eight"), "an hour late waits for tomorrow");
    }
}
