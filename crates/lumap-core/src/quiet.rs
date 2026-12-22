//! Quiet hours, and the one place that decides what may light or sound in the room now.
//!
//! [`room_allows`] is asked by everything that could wake somebody: a rule's flash, a notice, a
//! toast, the companion's card and voice, a cast, a lamp's flash, a sound, and the check that
//! lights the wall white. It is pure: the caller says what the room is like at that moment.

use crate::last_light::ClockTime;
use crate::presence::PresenceState;
use serde::{Deserialize, Serialize};

/// The least light a held thing may keep, as a share of full light: what the Path Light may
/// give at most, so a doorbell that is held is still a glow somebody awake can see.
pub const QUIET_FLOOR: f32 = 0.12;

/// Longest name of the one thing that is let through, in letters.
const MAX_NAME: usize = 80;

/// When the room is kept quiet, and the one thing that may still come as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuietHours {
    /// Whether the hours are kept at all.
    pub on: bool,
    /// When the quiet starts.
    pub from: ClockTime,
    /// When it ends: before `from` when it goes over midnight. The same time twice is no time
    /// at all.
    pub to: ClockTime,
    /// The notification topic or outside call that comes as it is, such as `doorbell`. Empty:
    /// nothing does but the safety alerts, which are never held.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub let_through: String,
}

impl Default for QuietHours {
    fn default() -> Self {
        Self {
            on: true,
            from: ClockTime::new(23, 0),
            to: ClockTime::new(7, 0),
            let_through: String::new(),
        }
    }
}

impl QuietHours {
    /// True at the first settings, so a show file need not say them.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// A copy with both times on the clock and a name of a sensible length.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            on: self.on,
            from: self.from.sanitised(),
            to: self.to.sanitised(),
            let_through: self.let_through.trim().chars().take(MAX_NAME).collect(),
        }
    }

    /// Whether the hours are kept at local `hour` (`0.0..24.0`). An hour nobody knows is not.
    #[must_use]
    pub fn holds(&self, hour: Option<f64>) -> bool {
        self.hours_left(hour).is_some()
    }

    /// Hours on the clock until the quiet ends, while it is kept at `hour`.
    #[must_use]
    pub fn hours_left(&self, hour: Option<f64>) -> Option<f64> {
        let hour = hour.filter(|h| self.on && h.is_finite())?;
        let from = self.from.decimal_hour();
        let long = (self.to.decimal_hour() - from).rem_euclid(24.0);
        let gone = (hour - from).rem_euclid(24.0);
        (gone < long).then_some(long - gone)
    }

    /// Whether `name` is the one thing that is let through.
    #[must_use]
    pub fn lets_through(&self, name: &str) -> bool {
        let one = self.let_through.trim();
        !one.is_empty() && one.eq_ignore_ascii_case(name.trim())
    }

    /// When the quiet ends, as it is read on a clock: `7:00`.
    #[must_use]
    pub fn end_label(&self) -> String {
        let t = self.to.sanitised();
        format!("{}:{:02}", t.hour, t.minute)
    }
}

/// Something that lights or sounds by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomKind {
    /// The check that lights the whole wall white to see whether a projector moved.
    WhiteCheck,
    /// A surface lit for a moment by a rule, or by a chime.
    Flash,
    /// Words over the picture.
    Toast,
    /// A notice drawn in the scene: a banner, or a glow round it.
    Notice,
    /// The companion's bubble or card.
    Card,
    /// The companion's voice.
    Voice,
    /// Something sent to the wall from a phone.
    Cast,
    /// The light of a controller or a lamp.
    LampFlash,
    /// A sound that comes once, and a controller's buzz.
    Sound,
}

impl RoomKind {
    /// Every kind there is.
    pub const ALL: [Self; 9] = [
        Self::WhiteCheck,
        Self::Flash,
        Self::Toast,
        Self::Notice,
        Self::Card,
        Self::Voice,
        Self::Cast,
        Self::LampFlash,
        Self::Sound,
    ];
}

/// How far into the night the room is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoomRest {
    /// Awake, or somebody lifted the quiet.
    #[default]
    Awake,
    /// In its quiet hours.
    QuietHours,
    /// Asleep, at whatever hour.
    Asleep,
}

/// What the room is like now, for [`room_allows`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomMoment {
    /// Somebody made the wall black.
    pub blackout: bool,
    /// Whether anybody is about.
    pub presence: PresenceState,
    /// Quiet hours, or asleep.
    pub rest: RoomRest,
    /// How bright the wall is now, `0.0..=1.0`.
    pub wall: f32,
    /// A show, a game, or a scene somebody turned on now has the room.
    pub show: bool,
    /// The thing that comes is a safety alert, or the one the person let through.
    pub let_through: bool,
}

impl Default for RoomMoment {
    fn default() -> Self {
        Self {
            blackout: false,
            presence: PresenceState::Active,
            rest: RoomRest::Awake,
            wall: 1.0,
            show: false,
            let_through: false,
        }
    }
}

/// How much of `kind` may come at `moment`: `1.0` is all of it, `0.0` none.
///
/// A black wall somebody asked for stays black. The white check never comes where somebody may
/// sleep, whatever else is going on. A safety alert, a show and the one thing let through come
/// as they are. In the quiet, light comes about as bright as the wall already is, and sound not
/// at all.
#[must_use]
pub fn room_allows(kind: RoomKind, moment: &RoomMoment) -> f32 {
    if moment.blackout {
        return 0.0;
    }
    let quiet = moment.rest != RoomRest::Awake;
    if kind == RoomKind::WhiteCheck {
        let rests = matches!(
            moment.presence,
            PresenceState::Resting | PresenceState::Dark
        );
        return if quiet || rests { 0.0 } else { 1.0 };
    }
    if !quiet || moment.show || moment.let_through {
        return 1.0;
    }
    match kind {
        RoomKind::Voice | RoomKind::Sound => 0.0,
        _ if moment.wall.is_finite() => moment.wall.clamp(QUIET_FLOOR, 1.0),
        _ => QUIET_FLOOR,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::project::{demo_project, Project};

    fn quiet() -> RoomMoment {
        RoomMoment {
            rest: RoomRest::QuietHours,
            wall: 0.3,
            ..RoomMoment::default()
        }
    }

    /// Checks every kind at each moment, in the order of [`RoomKind::ALL`].
    fn check(rows: &[(&str, RoomMoment, [f32; 9])]) {
        for (when, moment, want) in rows {
            for (kind, want) in RoomKind::ALL.into_iter().zip(want) {
                assert_eq!(room_allows(kind, moment), *want, "{kind:?} {when}");
            }
        }
    }

    #[test]
    fn the_table_of_kinds_by_moments_that_hold_nothing_or_everything() {
        let day = RoomMoment::default();
        let but_the_check = [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
        check(&[
            ("by day", day, [1.0; 9]),
            (
                "resting by day",
                RoomMoment {
                    presence: PresenceState::Resting,
                    ..day
                },
                but_the_check,
            ),
            (
                "an empty room",
                RoomMoment {
                    presence: PresenceState::Dark,
                    ..day
                },
                but_the_check,
            ),
            (
                "blackout",
                RoomMoment {
                    blackout: true,
                    let_through: true,
                    show: true,
                    ..day
                },
                [0.0; 9],
            ),
            (
                "a show at one in the morning",
                RoomMoment {
                    show: true,
                    ..quiet()
                },
                but_the_check,
            ),
            (
                "a smoke alarm at three",
                RoomMoment {
                    let_through: true,
                    ..quiet()
                },
                but_the_check,
            ),
            (
                "a smoke alarm over a sleeping room",
                RoomMoment {
                    let_through: true,
                    rest: RoomRest::Asleep,
                    wall: 0.0,
                    ..day
                },
                but_the_check,
            ),
        ]);
    }

    #[test]
    fn the_table_of_kinds_by_moments_in_the_quiet() {
        let f = QUIET_FLOOR;
        check(&[
            (
                "quiet, a dim wall",
                quiet(),
                [0.0, 0.3, 0.3, 0.3, 0.3, 0.0, 0.3, 0.3, 0.0],
            ),
            (
                "quiet, a black wall",
                RoomMoment {
                    wall: 0.0,
                    ..quiet()
                },
                [0.0, f, f, f, f, 0.0, f, f, 0.0],
            ),
            (
                "quiet, a wall nobody could measure",
                RoomMoment {
                    wall: f32::NAN,
                    ..quiet()
                },
                [0.0, f, f, f, f, 0.0, f, f, 0.0],
            ),
            (
                "asleep at noon",
                RoomMoment {
                    rest: RoomRest::Asleep,
                    wall: 0.0,
                    ..RoomMoment::default()
                },
                [0.0, f, f, f, f, 0.0, f, f, 0.0],
            ),
            (
                "quiet, a wall at full light",
                RoomMoment {
                    wall: 4.0,
                    ..quiet()
                },
                [0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 0.0],
            ),
        ]);
    }

    #[test]
    fn the_hours_go_over_midnight_and_end_on_the_minute() {
        let q = QuietHours::default();
        for (hour, held) in [
            (22.99, false),
            (23.0, true),
            (0.0, true),
            (3.0, true),
            (6.99, true),
            (7.0, false),
            (12.0, false),
        ] {
            assert_eq!(q.holds(Some(hour)), held, "{hour}");
        }
        assert_eq!(q.hours_left(Some(23.5)), Some(7.5));
        assert_eq!(q.hours_left(Some(1.0)), Some(6.0));
        assert_eq!(q.hours_left(Some(8.0)), None);
        assert!(!q.holds(None) && !q.holds(Some(f64::NAN)));

        // Somebody who works nights sleeps in the day.
        let day = QuietHours {
            from: ClockTime::new(9, 30),
            to: ClockTime::new(16, 15),
            ..q.clone()
        };
        assert!(day.holds(Some(9.5)) && day.holds(Some(16.0)));
        assert!(!day.holds(Some(16.25)) && !day.holds(Some(3.0)));
        assert_eq!(day.end_label(), "16:15");

        let none = QuietHours {
            to: q.from,
            ..q.clone()
        };
        assert!(!none.holds(Some(23.0)) && !none.holds(Some(3.0)));
        let off = QuietHours { on: false, ..q };
        assert!(!off.holds(Some(3.0)));
    }

    /// The hours are read off the wall clock, so the hour that comes twice in autumn is quiet
    /// twice, and the one that is missing in spring is not waited for.
    #[test]
    fn a_clock_change_moves_neither_edge() {
        let q = QuietHours::default();
        for hour in [1.5, 2.9, 2.0, 2.9, 3.0] {
            assert!(q.holds(Some(hour)), "autumn, {hour}");
        }
        for hour in [1.99, 3.0, 6.9] {
            assert!(q.holds(Some(hour)), "spring, {hour}");
        }
        assert!(!q.holds(Some(7.0)));
    }

    #[test]
    fn one_name_is_let_through() {
        let mut q = QuietHours::default();
        assert!(!q.lets_through("") && !q.lets_through("doorbell"));
        q.let_through = " Doorbell ".into();
        assert!(q.lets_through("doorbell"));
        assert!(!q.lets_through("doorbells") && !q.lets_through(""));
        assert_eq!(q.sanitised().let_through, "Doorbell");
        q.let_through = "x".repeat(500);
        assert_eq!(q.sanitised().let_through.len(), MAX_NAME);
    }

    #[test]
    fn a_show_from_before_has_quiet_hours_and_new_ones_are_kept() {
        let old: Project = {
            let mut text = toml::to_string_pretty(&demo_project()).unwrap();
            assert!(
                !text.contains("night_mode"),
                "the first settings are not said"
            );
            text.push_str("\n[night_mode]\nenabled = true\n");
            toml::from_str(&text).unwrap()
        };
        assert!(old.night_mode.quiet.is_default() && old.night_mode.quiet.on);

        let mut p = demo_project();
        p.night_mode.quiet = QuietHours {
            on: true,
            from: ClockTime::new(22, 30),
            to: ClockTime::new(6, 45),
            let_through: "doorbell".into(),
        };
        let text = toml::to_string_pretty(&p).unwrap();
        let back: Project = toml::from_str(&text).unwrap();
        assert_eq!(back.night_mode, p.night_mode);

        // A time left out of a hand-written file, and one that is on no clock.
        let odd: QuietHours = toml::from_str("to = { hour = 99, minute = 75 }").unwrap();
        assert_eq!(odd.sanitised().to, ClockTime::new(23, 59));
        assert_eq!(odd.from, ClockTime::new(23, 0));
    }
}
