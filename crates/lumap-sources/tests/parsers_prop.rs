//! Property tests of the readers of text lumap is handed from outside: `.lrc` lyrics, `.ics`
//! and typed agendas, recording file names and the weather address. None may panic on any
//! text, and what each gives back keeps its promises.
#![allow(clippy::unwrap_used, clippy::case_sensitive_file_extension_comparisons)]

use lumap_sources::live_input::now_playing::clean_app_name;
use lumap_sources::recorder::files::clean_name;
use lumap_sources::recorder::multicam::angle_filename;
use lumap_sources::widget::agenda::{events_for_day, hhmm, ics_events, typed_events};
use lumap_sources::widget::lyrics::{matches_track, parse_lrc, PLAIN_SECONDS};
use lumap_sources::widget::weather::encode;
use proptest::prelude::*;
use std::fmt::Write as _;

/// Characters Windows refuses in a file name.
const REFUSED: &str = "<>:\"/\\|?*";

/// One line of something that looks like an iCalendar file. Dates stay real; durations,
/// intervals, counts and ordinals run up to the largest numbers a hostile file could hold.
fn ics_line() -> impl Strategy<Value = String> {
    let stamp = (
        1970u32..2100,
        1u32..13,
        1u32..29,
        0u32..24,
        0u32..60,
        any::<bool>(),
    );
    prop_oneof![
        prop::sample::select(vec![
            "BEGIN:VCALENDAR",
            "BEGIN:VEVENT",
            "END:VEVENT",
            "BEGIN:VTIMEZONE",
            "TZID:Zone",
            "BEGIN:STANDARD",
            "TZOFFSETTO:+0100",
            "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-9223372036854775808SU",
            "RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=9223372036854775807SU",
            "END:STANDARD",
            "END:VTIMEZONE",
            "DTSTART;TZID=Zone:20261214T090000",
        ])
        .prop_map(String::from),
        stamp.clone().prop_map(|(y, m, d, h, mi, z)| format!(
            "DTSTART:{y:04}{m:02}{d:02}T{h:02}{mi:02}00{}",
            if z { "Z" } else { "" }
        )),
        stamp.prop_map(|(y, m, d, h, mi, z)| format!(
            "DTEND:{y:04}{m:02}{d:02}T{h:02}{mi:02}00{}",
            if z { "Z" } else { "" }
        )),
        (1970u32..2100, 1u32..13, 1u32..29)
            .prop_map(|(y, m, d)| format!("DTSTART;VALUE=DATE:{y:04}{m:02}{d:02}")),
        (0u32..400, 0u32..48, 0u32..120).prop_map(|(d, h, m)| format!("DURATION:P{d}DT{h}H{m}M")),
        (
            prop_oneof![0u64..1000, any::<u64>()],
            prop::sample::select(vec!["W", "D", "H", "M"]),
        )
            .prop_map(|(n, unit)| {
                let t = if unit == "H" || unit == "M" { "T" } else { "" };
                format!("DURATION:P{t}{n}{unit}")
            }),
        (
            prop::sample::select(vec!["DAILY", "WEEKLY", "MONTHLY", "YEARLY", "HOURLY"]),
            prop_oneof![1u64..10, any::<u64>()],
            prop_oneof![0u64..30, any::<u64>()],
            prop::sample::select(vec![
                "MO",
                "TU,TH",
                "SA,SU",
                "",
                "XX",
                "9223372036854775807SU"
            ]),
        )
            .prop_map(|(f, i, c, b)| format!("RRULE:FREQ={f};INTERVAL={i};COUNT={c};BYDAY={b}")),
        "[a-zA-Z ,;\\\\]{0,20}".prop_map(|t| format!("SUMMARY:{t}")),
        "\\PC{0,30}",
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn lyrics_never_panic_and_come_back_in_order(text in "\\PC{0,400}", t in any::<f64>()) {
        let l = parse_lrc(&text);
        for (at, _) in &l.lines {
            prop_assert!(*at >= 0.0, "a line before the song: {at}");
        }
        for pair in l.lines.windows(2) {
            prop_assert!(pair[0].0 <= pair[1].0, "out of order: {:?}", l.lines);
        }
        if !l.timed {
            for (i, (at, _)) in l.lines.iter().enumerate() {
                let nth = f64::from(u32::try_from(i).unwrap());
                prop_assert!((*at - nth * PLAIN_SECONDS).abs() < 1e-9);
            }
        }
        let m = l.at(t);
        prop_assert!((0.0..=1.0).contains(&m.progress), "progress {}", m.progress);
        prop_assert!(m.index.is_none_or(|i| i < l.lines.len()));
    }

    #[test]
    fn stamped_lyrics_keep_every_line(stamps in prop::collection::vec((0u32..100, 0u32..60, 0u32..100), 1..12)) {
        let mut text = String::new();
        for (i, (m, s, c)) in stamps.iter().enumerate() {
            writeln!(text, "[{m:02}:{s:02}.{c:02}]line {i}").unwrap();
        }
        let l = parse_lrc(&text);
        prop_assert!(l.timed);
        prop_assert_eq!(l.lines.len(), stamps.len());
    }

    #[test]
    fn a_song_matches_a_track_either_way_round(a in "\\PC{0,40}", b in "\\PC{0,40}") {
        prop_assert_eq!(matches_track(&a, &b), matches_track(&b, &a));
    }

    #[test]
    fn agendas_never_panic_on_any_text(
        text in "\\PC{0,400}",
        day in 0i64..47_000,
        offset in -50_400i32..=50_400,
    ) {
        for e in events_for_day(&text, day, offset) {
            prop_assert!(e.start <= e.end && e.end <= 1440, "{e:?}");
        }
    }

    #[test]
    fn calendars_give_events_inside_the_day(
        lines in prop::collection::vec(ics_line(), 0..40),
        day in 0i64..47_000,
        offset in -50_400i32..=50_400,
    ) {
        let text = lines.join("\r\n");
        for e in ics_events(&text, day, offset) {
            prop_assert!(e.start <= e.end && e.end <= 1440, "{e:?} from\n{text}");
        }
    }

    #[test]
    fn typed_agendas_are_sorted_and_inside_the_day(text in "([0-9]{1,2}:[0-9]{2}(-[0-9]{1,2}:[0-9]{2})? [a-z ]{0,10}\n){0,12}") {
        let events = typed_events(&text);
        for e in &events {
            prop_assert!(e.start < e.end && e.end <= 1440, "{e:?}");
            prop_assert!(!e.all_day);
        }
        for pair in events.windows(2) {
            prop_assert!((pair[0].start, pair[0].end) <= (pair[1].start, pair[1].end));
        }
    }

    #[test]
    fn a_clock_reading_is_always_five_characters(minutes in any::<u32>()) {
        let s = hhmm(minutes);
        prop_assert_eq!(s.len(), 5);
        prop_assert_eq!(s.as_bytes()[2], b':');
    }

    #[test]
    fn a_show_name_always_makes_a_file_name_windows_takes(show in "\\PC{0,120}") {
        let name = clean_name(&show);
        prop_assert!(!name.is_empty());
        prop_assert!(name.chars().count() <= 65, "{name:?}");
        prop_assert!(!name.chars().any(|c| c.is_control() || REFUSED.contains(c)), "{name:?}");
        prop_assert!(!name.starts_with(' ') && !name.ends_with(' ') && !name.ends_with('.'), "{name:?}");
        let upper = name.to_uppercase();
        prop_assert!(!["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()), "{name:?}");
        let numbered_device = upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.ends_with(|c: char| c.is_ascii_digit());
        prop_assert!(!numbered_device, "{name:?}");
    }

    #[test]
    fn an_angles_file_name_is_an_mp4_without_refused_characters(
        show in "[\\PC\\x00-\\x1f\\x7f]{0,60}",
        take in 0u32..1000,
        camera in "[\\PC\\x00-\\x1f\\x7f]{0,30}",
    ) {
        let name = angle_filename(&show, take, &camera);
        prop_assert!(name.ends_with(".mp4"), "{name:?}");
        let take_part = format!(" - take {take:02} - ");
        prop_assert!(name.contains(&take_part), "{name:?}");
        prop_assert!(!name.chars().any(|c| c.is_control() || REFUSED.contains(c)), "{name:?}");
    }

    #[test]
    fn an_encoded_place_holds_only_safe_characters(place in "\\PC{0,60}") {
        let e = encode(&place);
        let safe = |c: char| c.is_ascii_alphanumeric() || "-._~+%".contains(c);
        prop_assert!(e.chars().all(safe), "{e:?}");
        prop_assert!(!e.contains(' '));
    }

    #[test]
    fn an_app_name_is_never_empty(raw in "\\PC{0,80}") {
        prop_assert!(!clean_app_name(&raw).is_empty());
    }
}
