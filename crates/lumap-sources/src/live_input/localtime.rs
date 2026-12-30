//! The local time zone: how far local time is from UTC, and when that next changes.
//!
//! The standard library knows the time but not the time zone, and a clock on the wall has to
//! show the time of the room it is in. Each system has a small program that says it. lumap asks
//! (no unsafe code, no extra crate) and keeps the answer. Windows says the next change of the
//! clocks with it, so the hour is right the moment the clocks change; it is asked again once a
//! day, and after the computer has slept. The others say only the offset and are asked every
//! hour.
//!
//! Until the first answer the zone is not known ([`zone`] is `None`): whoever would act on the
//! hour waits. When the system cannot say it at all, the last offset kept from before stands in
//! ([`remember`], [`unknown`]).

use super::awake::System;
use lumap_core::room_clock::{Change, Zone};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long an answer is trusted when it says when the clocks next change.
const ASK_AGAIN_DAILY: Duration = Duration::from_hours(24);
/// How long one is trusted that does not.
const ASK_AGAIN: Duration = Duration::from_hours(1);
/// How long lumap waits before it asks a system that did not answer again.
const ASK_AFTER_FAILURE: Duration = Duration::from_mins(1);
/// The system has not answered for this long since lumap started: it will not.
const GIVE_UP: Duration = Duration::from_secs(30);
/// Nobody has asked for this many seconds, though a clock is read every frame: the computer has
/// slept, perhaps on a flight.
const SLEPT_SECS: i64 = 300;

/// No offset is ever further from UTC than this (the real extremes are -12 h and +14 h).
const FURTHEST: i32 = 16 * 3600;

/// What Windows runs: the offset now and, when the clocks change within the next 400 days, the
/// second they do (found by halving the day it falls in) and the offset from then on.
const WINDOWS_SCRIPT: &str = "$z=[TimeZoneInfo]::Local;\
$e=[DateTime]::new(1970,1,1,0,0,0,[DateTimeKind]::Utc);\
function o($s){[int]$z.GetUtcOffset($e.AddSeconds($s)).TotalSeconds};\
$u=[long][Math]::Floor(([DateTime]::UtcNow-$e).TotalSeconds);\
$n=o $u;$l=$u;$h=0;\
for($d=1;$d -le 400;$d++){$t=$u+86400*$d;if((o $t) -ne $n){$h=$t;break};$l=$t};\
if($h){while($h-$l -gt 1){$m=[long][Math]::Floor(($l+$h)/2);if((o $m) -ne $n){$h=$m}else{$l=$m}};\
'{0} {1} {2}' -f $n,$h,(o $h)}else{'{0}' -f $n}";

impl System {
    /// The program that prints the local offset from UTC, and its arguments. Windows prints
    /// whole seconds and the next change (`0 1806195600 3600`); the others print `+0100`.
    fn zone_helper(self) -> (&'static str, Vec<String>) {
        match self {
            Self::Windows => {
                let args = ["-NoProfile", "-NonInteractive", "-Command", WINDOWS_SCRIPT];
                ("powershell", args.map(String::from).to_vec())
            }
            Self::MacOs | Self::Other => ("date", vec!["+%z".to_string()]),
        }
    }

    /// The helper's answer.
    fn parse_zone(self, text: &str) -> Option<Zone> {
        let text = text.trim();
        let sane = |s: &i32| s.abs() <= FURTHEST;
        match self {
            Self::Windows => {
                let mut words = text.split_whitespace();
                let offset = words.next()?.parse::<i32>().ok().filter(sane)?;
                let next = match (words.next(), words.next()) {
                    (None, _) => None,
                    (Some(at), Some(then)) => Some(Change {
                        at: at.parse().ok()?,
                        offset: then.parse::<i32>().ok().filter(sane)?,
                    }),
                    (Some(_), None) => return None,
                };
                Some(Zone {
                    next,
                    ..Zone::fixed(offset)
                })
            }
            Self::MacOs | Self::Other => {
                let (sign, digits) = match text.split_at_checked(1)? {
                    ("+", d) => (1, d),
                    ("-", d) => (-1, d),
                    _ => return None,
                };
                if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let hours: i32 = digits[..2].parse().ok()?;
                let minutes: i32 = digits[2..].parse().ok()?;
                if minutes > 59 {
                    return None;
                }
                let seconds = sign * (hours * 3600 + minutes * 60);
                Some(seconds).filter(sane).map(Zone::fixed)
            }
        }
    }
}

/// Asks the system for the time zone. `None` when the helper is missing or says something else.
/// Takes as long as the helper does (a second on Windows): call it from a thread.
#[must_use]
pub fn ask_zone() -> Option<Zone> {
    let system = System::current();
    let (program, args) = system.zone_helper();
    let mut cmd = super::background(program);
    cmd.args(args).stdin(Stdio::null());
    let out = super::run_with_timeout(&mut cmd, Duration::from_secs(10)).ok()?;
    system.parse_zone(&String::from_utf8_lossy(&out.stdout))
}

/// What has been heard, and when it was asked.
#[derive(Debug, Default)]
struct Known {
    /// The system's last answer.
    zone: Option<Zone>,
    /// The offset it said the last time lumap ran.
    kept: Option<i32>,
    first_asked: Option<Instant>,
    asked: Option<Instant>,
    /// The last question has come back without an answer.
    failed: bool,
    /// A question is out.
    asking: bool,
    /// When the zone was last read, in seconds since 1970.
    read: Option<i64>,
}

impl Known {
    /// Whether to ask the system at `now` (`unix` by the computer's own clock, which runs on
    /// while it sleeps). Counts as asked when it says yes.
    fn should_ask(&mut self, now: Instant, unix: i64) -> bool {
        let slept = self
            .read
            .replace(unix)
            .is_some_and(|before| (unix - before).abs() > SLEPT_SECS);
        let trusted = match self.zone {
            _ if self.failed => ASK_AFTER_FAILURE,
            Some(zone) if zone.next.is_some() => ASK_AGAIN_DAILY,
            _ => ASK_AGAIN,
        };
        let due = self
            .asked
            .is_none_or(|at| now.saturating_duration_since(at) >= trusted);
        if self.asking || !(due || slept) {
            return false;
        }
        self.asking = true;
        self.asked = Some(now);
        self.first_asked.get_or_insert(now);
        true
    }

    /// Takes the answer to the last question. A failed one leaves an earlier answer standing.
    fn hear(&mut self, answer: Option<Zone>) {
        self.asking = false;
        self.failed = answer.is_none();
        self.zone = answer.or(self.zone);
    }

    /// The system has been asked and does not say.
    fn unknown(&self, now: Instant) -> bool {
        let long = self
            .first_asked
            .is_some_and(|at| now.saturating_duration_since(at) >= GIVE_UP);
        self.zone.is_none() && (self.failed || long)
    }

    /// The zone to go by at `now`: the system's, or, once it will not say, the one kept.
    fn zone(&self, now: Instant) -> Option<Zone> {
        self.zone.or_else(|| {
            self.kept.filter(|_| self.unknown(now)).map(|offset| Zone {
                guessed: true,
                ..Zone::fixed(offset)
            })
        })
    }
}

fn known() -> &'static Mutex<Known> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

/// Seconds since 1970 by the computer's clock.
fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The time zone as last heard from the system, `None` until it has answered (or, when it does
/// not, the offset kept from before). Never blocks: when it is time to ask, the question is put
/// on a thread of its own.
#[must_use]
pub fn zone() -> Option<Zone> {
    let mut k = known().lock().ok()?;
    let now = Instant::now();
    if k.should_ask(now, unix_now()) {
        std::thread::spawn(|| {
            let answer = ask_zone();
            if answer.is_none() {
                log::warn!("the system did not say its time zone");
            }
            if let Ok(mut k) = known().lock() {
                k.hear(answer);
            }
        });
    }
    k.zone(now)
}

/// True when the system was asked and does not say the time zone: what is shown is the offset
/// kept from before, or UTC.
#[must_use]
pub fn unknown() -> bool {
    known().lock().is_ok_and(|k| k.unknown(Instant::now()))
}

/// Wait for the initial answer or the existing timeout and fallback.
#[must_use]
pub fn ready() -> bool {
    zone().is_some() || unknown()
}

/// Waits up to `limit` for the local time zone (or the unknown-zone fallback) to settle.
pub fn wait_ready(limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if ready() {
            return true;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        std::thread::sleep(
            deadline
                .saturating_duration_since(now)
                .min(Duration::from_millis(10)),
        );
    }
}

/// Gives the offset the system said the last time lumap ran, to go by if it does not answer.
pub fn remember(offset: i32) {
    if let Ok(mut k) = known().lock() {
        k.kept = Some(offset).filter(|s| s.abs() <= FURTHEST);
    }
}

/// Seconds local time is east of UTC now; zero while the zone is not known. For pictures of the
/// time only: what acts on the hour asks [`zone`] and waits.
#[must_use]
pub fn utc_offset() -> i32 {
    zone().map_or(0, |z| z.offset_at(unix_now()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_a_helper_and_its_answer_is_read() {
        let (program, args) = System::Windows.zone_helper();
        assert_eq!(program, "powershell");
        let script = args.last().unwrap();
        assert!(script.contains("GetUtcOffset") && !script.contains('\n'));
        assert!(!script.contains('"'), "nothing to escape on the way");
        let said = |text| System::Windows.parse_zone(text);
        assert_eq!(said("3600\r\n"), Some(Zone::fixed(3600)));
        assert_eq!(said("-18000"), Some(Zone::fixed(-18000)));
        assert_eq!(
            said("0 1806195600 3600\r\n"),
            Some(Zone {
                offset: 0,
                next: Some(Change {
                    at: 1_806_195_600,
                    offset: 3600,
                }),
                guessed: false,
            })
        );
        for bad in [
            "",
            "an error",
            "999999",
            "0 soon 3600",
            "0 1806195600",
            "0 1 999999",
        ] {
            assert_eq!(said(bad), None, "{bad:?}");
        }

        for system in [System::MacOs, System::Other] {
            assert_eq!(system.zone_helper(), ("date", vec!["+%z".to_string()]));
            let said = |text| system.parse_zone(text).map(|z| z.offset);
            assert_eq!(said("+0100\n"), Some(3600));
            assert_eq!(said("-0530"), Some(-(5 * 3600 + 30 * 60)));
            assert_eq!(said("+0000"), Some(0));
            assert_eq!(said("+1400"), Some(14 * 3600));
            for bad in [
                "", "+", "0100", "+01", "+01:00", "+0a00", "+0175", "+9900", "UTC",
            ] {
                assert_eq!(said(bad), None, "{bad:?}");
            }
        }
    }

    #[test]
    fn it_is_asked_once_a_day_after_a_sleep_and_soon_after_no_answer() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let told = Zone {
            next: Some(Change {
                at: 1_806_195_600,
                offset: 3600,
            }),
            ..Zone::fixed(0)
        };
        let mut k = Known::default();
        assert!(k.should_ask(at(0), 1000));
        assert!(!k.should_ask(at(1), 1001), "one question at a time");
        assert_eq!(k.zone(at(1)), None, "not known yet");
        k.hear(Some(told));
        assert_eq!(k.zone(at(2)), Some(told));
        // It is read every frame; a day is sampled here.
        for minute in 1..1440 {
            let secs = minute * 60;
            assert!(!k.should_ask(at(secs), 1000 + i64::try_from(secs).unwrap()));
        }
        assert!(k.should_ask(at(86_400), 1000 + 86_400), "a day later");
        k.hear(Some(told));
        // The computer slept for an hour: the zone may be another one.
        assert!(k.should_ask(at(86_410), 1000 + 90_000));
        // No answer: the last one stands, and it is asked again in a minute.
        k.hear(None);
        assert_eq!(k.zone(at(86_411)), Some(told));
        assert!(!k.unknown(at(86_411)));
        assert!(!k.should_ask(at(86_420), 1000 + 90_010));
        assert!(k.should_ask(at(86_470), 1000 + 90_060));
        // A system that says only the offset is asked every hour.
        let mut k = Known::default();
        assert!(k.should_ask(at(0), 0));
        k.hear(Some(Zone::fixed(3600)));
        assert!(!k.should_ask(at(200), 200));
        assert!(k.should_ask(at(3600), 400));
    }

    #[test]
    fn the_offset_kept_from_before_stands_in_only_when_the_system_does_not_say() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let kept = Some(Zone {
            guessed: true,
            ..Zone::fixed(-18000)
        });
        let mut k = Known {
            kept: Some(-18000),
            ..Known::default()
        };
        assert_eq!(k.zone(at(0)), None, "it has not been asked");
        assert!(k.should_ask(at(0), 0));
        assert_eq!(k.zone(at(5)), None, "it may still say");
        assert!(!k.unknown(at(5)));
        assert!(k.unknown(at(30)), "it hangs");
        assert_eq!(k.zone(at(30)), kept);
        k.hear(None);
        assert_eq!(k.zone(at(6)), kept, "it says nothing");
        k.hear(Some(Zone::fixed(3600)));
        assert_eq!(k.zone(at(40)), Some(Zone::fixed(3600)), "it says after all");
        assert!(!k.unknown(at(40)));
        // Nothing kept, nothing said: not known.
        let mut k = Known::default();
        assert!(k.should_ask(at(0), 0));
        k.hear(None);
        assert!(k.unknown(at(1)) && k.zone(at(1)).is_none());
    }

    #[test]
    fn this_system_says_its_offset() {
        // Every system the tests run on has its helper; the answer is a whole number of
        // quarter hours wherever people keep clocks.
        let zone = ask_zone().unwrap();
        assert_eq!(zone.offset % 900, 0, "{zone:?}");
        if let Some(next) = zone.next {
            assert!(
                next.at > unix_now() && next.offset != zone.offset,
                "{zone:?}"
            );
        }
    }

    #[test]
    fn the_kept_zone_never_waits_and_settles_on_the_systems_answer() {
        let first = utc_offset();
        let asked = ask_zone().unwrap().offset;
        let until = Instant::now() + Duration::from_secs(20);
        while zone().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(utc_offset(), asked);
        assert!(first == 0 || first == asked);
        assert!(ready());
    }

    #[test]
    fn ready_waits_for_zone_or_unknown() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let is_ready = |k: &Known, t: Instant| k.zone(t).is_some() || k.unknown(t);

        let mut k = Known::default();
        assert!(!is_ready(&k, at(0)));
        assert!(k.should_ask(at(0), 0));
        assert!(!is_ready(&k, at(1)), "still waiting for the helper");
        k.hear(Some(Zone::fixed(-18000)));
        assert!(is_ready(&k, at(2)));
        assert!(!k.unknown(at(2)));

        // When the helper hangs past GIVE_UP, unknown() makes it ready.
        let mut hung = Known::default();
        assert!(hung.should_ask(at(0), 0));
        assert!(!is_ready(&hung, at(29)));
        assert!(is_ready(&hung, at(30)));
        assert!(hung.unknown(at(30)));
    }
}
