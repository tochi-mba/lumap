//! The local time zone's offset from UTC.
//!
//! The standard library knows the time but not the time zone, and a clock on the wall has to
//! show the time of the room it is in. Each system has a small program that says how far local
//! time is from UTC right now. lumap asks it (no unsafe code, no extra crate), keeps the answer
//! and asks again every hour, so a change to summer time or a laptop carried to another zone
//! is followed without a restart. Until the first answer arrives the offset is zero: UTC.

use super::awake::System;
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long an answer is trusted before lumap asks again.
const ASK_AGAIN: Duration = Duration::from_hours(1);

/// No offset is ever further from UTC than this (the real extremes are -12 h and +14 h).
const FURTHEST: i32 = 16 * 3600;

impl System {
    /// The program that prints the local offset from UTC, and its arguments. Windows prints
    /// whole seconds (`3600`); the others print `+0100`.
    fn offset_helper(self) -> (&'static str, Vec<String>) {
        match self {
            Self::Windows => {
                let script =
                    "[int][TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalSeconds";
                let args = ["-NoProfile", "-NonInteractive", "-Command", script];
                ("powershell", args.map(String::from).to_vec())
            }
            Self::MacOs | Self::Other => ("date", vec!["+%z".to_string()]),
        }
    }

    /// The helper's answer as seconds east of UTC.
    fn parse_offset(self, text: &str) -> Option<i32> {
        let text = text.trim();
        let seconds = match self {
            Self::Windows => text.parse::<i32>().ok()?,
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
                sign * (hours * 3600 + minutes * 60)
            }
        };
        (seconds.abs() <= FURTHEST).then_some(seconds)
    }
}

/// Asks the system how many seconds local time is east of UTC. `None` when the helper is
/// missing or says something else. Takes as long as the helper does (a second on Windows):
/// call it from a thread.
#[must_use]
pub fn ask_utc_offset() -> Option<i32> {
    let system = System::current();
    let (program, args) = system.offset_helper();
    let out = super::background(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    system.parse_offset(&String::from_utf8_lossy(&out.stdout))
}

#[derive(Default)]
struct Known {
    offset: Option<i32>,
    asked: Option<Instant>,
    said: bool,
}

fn known() -> &'static Mutex<Known> {
    static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

/// Seconds local time is east of UTC, as last heard from the system; zero until it has
/// answered. Never blocks: the first call, and one call an hour after that, starts the
/// question on a thread of its own.
#[must_use]
pub fn utc_offset() -> i32 {
    let Ok(mut k) = known().lock() else {
        return 0;
    };
    let now = Instant::now();
    if k.asked.is_none_or(|at| now.duration_since(at) >= ASK_AGAIN) {
        k.asked = Some(now);
        std::thread::spawn(|| {
            let answer = ask_utc_offset();
            if let Ok(mut k) = known().lock() {
                match answer {
                    Some(offset) => k.offset = Some(offset),
                    None if !k.said && k.offset.is_none() => {
                        k.said = true;
                        log::warn!(
                            "the system did not say its time zone: clocks show UTC until it does"
                        );
                    }
                    None => {}
                }
            }
        });
    }
    k.offset.unwrap_or(0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_a_helper_and_its_answer_is_read() {
        let (program, args) = System::Windows.offset_helper();
        assert_eq!(program, "powershell");
        assert!(args.last().unwrap().contains("GetUtcOffset"));
        assert_eq!(System::Windows.parse_offset("3600\r\n"), Some(3600));
        assert_eq!(System::Windows.parse_offset("-18000"), Some(-18000));
        assert_eq!(System::Windows.parse_offset("0"), Some(0));
        assert_eq!(System::Windows.parse_offset("an error"), None);
        assert_eq!(System::Windows.parse_offset("999999"), None);

        for system in [System::MacOs, System::Other] {
            assert_eq!(system.offset_helper(), ("date", vec!["+%z".to_string()]));
            assert_eq!(system.parse_offset("+0100\n"), Some(3600));
            assert_eq!(system.parse_offset("-0530"), Some(-(5 * 3600 + 30 * 60)));
            assert_eq!(system.parse_offset("+0000"), Some(0));
            assert_eq!(system.parse_offset("+1400"), Some(14 * 3600));
            for bad in [
                "", "+", "0100", "+01", "+01:00", "+0a00", "+0175", "+9900", "UTC",
            ] {
                assert_eq!(system.parse_offset(bad), None, "{bad:?}");
            }
        }
    }

    #[test]
    fn this_system_says_its_offset() {
        // Every system the tests run on has its helper; the answer is a whole number of
        // quarter hours wherever people keep clocks.
        let offset = ask_utc_offset().unwrap();
        assert_eq!(offset % 900, 0, "{offset}");
    }

    #[test]
    fn the_kept_offset_never_waits_and_settles_on_the_systems_answer() {
        let first = utc_offset();
        let asked = ask_utc_offset().unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        while utc_offset() != asked && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(utc_offset(), asked);
        assert!(first == 0 || first == asked);
    }
}
