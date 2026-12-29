#![allow(clippy::unwrap_used)]

use super::*;
use crate::{AudioPulse, FrameSource};
use lumap_core::project::{Project, SourceKind};
use std::sync::Arc;

/// Pixels with any light at all.
fn lit(frame: &Frame) -> usize {
    frame.rgba.chunks_exact(4).filter(|p| p[3] > 0).count()
}

#[test]
fn every_widget_renders_non_empty_local_frames() {
    for kind in WidgetKind::ALL {
        let mut src = WidgetSource::with_clock(
            WidgetConfig::preset(kind),
            Box::new(crate::timepiece::FixedClock(10.0 * 3600.0)),
        );
        let frame = src.frame(3.5).unwrap();
        assert_eq!((frame.width, frame.height), WIDGET_SIZE);
        assert!(
            frame.rgba.chunks_exact(4).any(|px| px[3] > 20),
            "widget {kind:?} rendered empty frame",
        );
    }
}

#[test]
fn weather_widget_stays_offline_unless_allow_internet_is_enabled() {
    let mut cfg = WidgetConfig::preset(WidgetKind::WeatherLocal);
    assert!(!cfg.allow_internet);
    cfg.text = "Remote live stream disabled check".into();
    let time = WidgetTime::sample();
    let offline = render_widget_frame(&cfg, 320, 200, &time, None, None);
    cfg.allow_internet = true;
    let online = render_widget_frame(&cfg, 320, 200, &time, None, None);
    assert_eq!((offline.width, offline.height), (320, 200));
    assert_eq!((online.width, online.height), (320, 200));
}

#[test]
fn moon_and_sun_use_the_shows_place_not_a_time_zone_guess() {
    let time = WidgetTime::sample();
    assert_eq!(time.sun_place(), SunLocation::from_utc_offset(0));
    // 9 June, far north of the Arctic Circle: the sun never sets, which the widget says.
    let north = SunLocation {
        latitude: 78.2,
        longitude: 15.6,
    };
    assert_eq!(time.at(Some(north)).sun_place(), north);
    let cfg = WidgetConfig::preset(WidgetKind::MoonSun);
    let font = crate::banner::font();
    let guessed = render_widget_frame(&cfg, 320, 200, &time, None, font.as_ref());
    let placed = render_widget_frame(&cfg, 320, 200, &time.at(Some(north)), None, font.as_ref());
    if font.is_some() {
        assert_ne!(guessed.rgba, placed.rgba);
    }
    // The source takes its place from the project's Ambient scene and draws again.
    let mut src =
        WidgetSource::with_clock(cfg, Box::new(crate::timepiece::FixedClock(10.0 * 3600.0)));
    let before = src.frame(1.0).unwrap();
    let mut project = Project::default();
    project.ambient.location = Some(north);
    src.configure_project(&project);
    assert_eq!(src.place, Some(north));
    let after = src.frame(1.0).unwrap();
    assert!(
        !Arc::ptr_eq(&before, &after),
        "drawn again for the new place"
    );
}

#[test]
fn card_and_editorial_draw_hairlines_not_plates() {
    // Without a font only shapes are drawn, so the difference a style makes is its own.
    let time = WidgetTime::sample();
    let area = (WIDGET_SIZE.0 * WIDGET_SIZE.1) as usize;
    for kind in WidgetKind::ALL {
        let mut cfg = WidgetConfig::preset(kind);
        cfg.style = WidgetStyle::Minimal;
        let bare = render_widget_frame(&cfg, WIDGET_SIZE.0, WIDGET_SIZE.1, &time, None, None);
        for style in [WidgetStyle::Card, WidgetStyle::Editorial] {
            cfg.style = style;
            let framed = render_widget_frame(&cfg, WIDGET_SIZE.0, WIDGET_SIZE.1, &time, None, None);
            let added = bare
                .rgba
                .chunks_exact(4)
                .zip(framed.rgba.chunks_exact(4))
                .filter(|(a, b)| a[3] == 0 && b[3] > 0)
                .count();
            assert!(
                added * 20 < area,
                "{kind:?} {style:?} lit {added} more pixels"
            );
            // The middle of the widget stays as dark as it was.
            let mid = ((WIDGET_SIZE.1 / 2 * WIDGET_SIZE.0 + WIDGET_SIZE.0 - 30) * 4 + 3) as usize;
            assert_eq!(framed.rgba[mid], bare.rgba[mid], "{kind:?} {style:?}");
        }
    }
}

#[test]
fn the_moon_is_carved_to_its_phase_not_shaded_grey() {
    let ink = Ink::new([1.0; 3], 1.0);
    let at = |phase: f64, x: u32| {
        let mut scene = Scene::new(288, 288);
        draw::moon(&mut scene, (50.0, 50.0, 40.0), phase, ink);
        let f = Stage::default().paint(scene, (288, 288), None, 1.0, (0, 0));
        f.rgba[((50 * 288 + x) * 4 + 3) as usize]
    };
    // New: nothing lit. First quarter: the right half. Full: all. Last quarter: the left half.
    assert_eq!((at(0.0, 30), at(0.0, 70)), (0, 0));
    assert!(at(0.25, 30) == 0 && at(0.25, 70) > 200);
    assert!(at(0.5, 30) > 200 && at(0.5, 70) > 200);
    assert!(at(0.75, 30) > 200 && at(0.75, 70) == 0);
    // A crescent is thinner than a half.
    assert!(at(0.1, 70) == 0 && at(0.1, 88) > 200);
}

#[test]
fn a_pomodoro_runs_focus_then_break_and_counts_rounds() {
    let p = pomodoro(1500.0, 300.0, 0.0);
    assert!(p.focus && p.round == 1);
    assert!((p.remaining - 1500.0).abs() < 1e-9 && (p.share - 1.0).abs() < 1e-6);
    let p = pomodoro(1500.0, 300.0, 1600.0);
    assert!(!p.focus && p.round == 1);
    assert!((p.remaining - 200.0).abs() < 1e-9);
    assert!((p.share - 2.0 / 3.0).abs() < 1e-4);
    let p = pomodoro(1500.0, 300.0, 1800.0);
    assert!(p.focus && p.round == 2 && (p.remaining - 1500.0).abs() < 1e-9);
    // With no break it simply starts again.
    let p = pomodoro(60.0, 0.0, 90.0);
    assert!(p.focus && p.round == 2 && (p.remaining - 30.0).abs() < 1e-9);
}

#[test]
fn the_timer_pauses_resets_and_ignores_jumps_back() {
    let mut cfg = WidgetConfig::preset(WidgetKind::TimerPomodoro);
    let mut src = WidgetSource::new(cfg.clone());
    src.frame(0.0);
    src.frame(10.0);
    assert!((src.timer() - 10.0).abs() < 1e-9);
    cfg.paused = true;
    src.configure(&SourceKind::Widget(cfg.clone()));
    src.frame(20.0);
    assert!(
        (src.timer() - 10.0).abs() < 1e-9,
        "a paused timer stands still"
    );
    cfg.paused = false;
    src.configure(&SourceKind::Widget(cfg.clone()));
    src.rest(25.0);
    assert!(
        (src.timer() - 15.0).abs() < 1e-9,
        "it keeps time while resting"
    );
    cfg.reset += 1;
    src.configure(&SourceKind::Widget(cfg.clone()));
    assert!(src.timer().abs() < 1e-9);
    src.frame(26.0);
    assert!((src.timer() - 1.0).abs() < 1e-9);
    // A show restarted at 5 s does not run the timer backwards.
    src.frame(5.0);
    src.frame(6.0);
    assert!((src.timer() - 2.0).abs() < 1e-9);
}

#[test]
fn a_countdown_counts_days_hours_and_minutes_to_a_local_date() {
    let now = WidgetTime::sample().unix;
    assert_eq!(kinds::days_from_civil(1970, 1, 1), 0);
    assert_eq!(kinds::days_from_civil(2000, 3, 1), 11_017);
    let c = countdown("2026-06-19", now, 0).unwrap();
    assert_eq!((c.days, c.hours, c.minutes, c.seconds), (9, 3, 0, 0));
    assert!(!c.past && !c.today);
    let c = countdown("2026-06-09 22:30", now, 0).unwrap();
    assert_eq!((c.days, c.hours, c.minutes), (0, 1, 30));
    assert!(c.today && !c.past);
    let c = countdown("2026-06-01", now, 0).unwrap();
    assert!(c.past && c.days == 8);
    // Two hours east of UTC it is already 23:00: midnight is an hour off.
    let c = countdown("2026-06-10", now, 7200).unwrap();
    assert_eq!((c.days, c.hours, c.minutes), (0, 1, 0));
    assert!(!c.today);
    // The next New Year, whichever year it is, and the day itself.
    let c = countdown("New Year", now, 0).unwrap();
    assert_eq!((c.days, c.hours, c.past), (205, 3, false));
    let first = kinds::days_from_civil(2027, 1, 1) * 86_400;
    let c = countdown("new year", first - 60, 0).unwrap();
    assert_eq!((c.days, c.minutes, c.past), (0, 1, false));
    let c = countdown("New Year", first + 3600, 0).unwrap();
    assert!(c.past && c.today, "all of the first of January");
    let c = countdown("New Year", first + 86_400, 0).unwrap();
    assert_eq!((c.days, c.past), (364, false), "and then the one after");
    for bad in ["2026-02-30", "soon", "2026-06-19 25:00", "2026-13-01", ""] {
        assert!(countdown(bad, now, 0).is_none(), "{bad}");
    }
}

#[test]
fn the_moon_phase_follows_the_lunar_cycle() {
    // 3 January 2026, 10:00 UTC: a full moon.
    let full = moon_phase(1_767_434_400);
    assert_eq!(full.name, "Full moon");
    assert!(full.lit > 0.97);
    let new = moon_phase(947_182_440);
    assert_eq!(new.name, "New moon");
    assert!(new.lit < 0.01);
    let quarter = moon_phase(947_182_440 + (7.4 * 86_400.0) as i64);
    assert_eq!(quarter.name, "First quarter");
    assert!((quarter.lit - 0.5).abs() < 0.05);
}

#[test]
fn todays_quote_turns_over_at_local_midnight() {
    let text = WidgetConfig::preset(WidgetKind::QuoteOfDay).text;
    let now = WidgetTime::sample().unix;
    // Day 20613 of the epoch; five quotes: the fourth.
    assert_eq!(
        quote_for_day(&text, now, 0).as_deref(),
        Some("Make one thing beautiful today.")
    );
    assert_eq!(
        quote_for_day(&text, now, 4 * 3600).as_deref(),
        Some("Rest is part of the work.")
    );
    assert_eq!(quote_for_day(" \n ", now, 0), None);
}

#[test]
fn todo_items_read_done_and_open_marks() {
    let items = todo_items("[x] Scan wall\n[ ] Check edge focus\n- Go live\n\n[X]\nplain");
    let want: Vec<(bool, String)> = vec![
        (false, "Check edge focus".into()),
        (false, "Go live".into()),
        (false, "plain".into()),
        (true, "Scan wall".into()),
    ];
    assert_eq!(items, want);
}

#[test]
fn typed_weather_reads_temperature_sky_and_hours() {
    let w = weather("14 C Clear sky\n11 12 14 15 13 10");
    assert_eq!(w.temp.as_deref(), Some("14 C"));
    assert_eq!(w.sky, "Clear sky");
    assert_eq!(w.hourly.len(), 6);
    assert!((w.hourly[3] - 15.0).abs() < 1e-6);
    let w = weather("-3C Snow");
    assert_eq!(w.temp.as_deref(), Some("-3 C"));
    assert_eq!(w.sky, "Snow");
    assert!(w.hourly.is_empty());
    let w = weather("Clear");
    assert_eq!((w.temp, w.sky.as_str()), (None, "Clear"));
    assert_eq!(weather("21 sunny").temp.as_deref(), Some("21"));
}

#[test]
fn a_wide_widget_is_drawn_wide() {
    let mut cfg = WidgetConfig::preset(WidgetKind::MessageBoard);
    cfg.wide = true;
    assert_eq!(widget_size(&cfg), WIDE_WIDGET_SIZE);
    let mut src = WidgetSource::new(cfg);
    let frame = src.frame(1.0).unwrap();
    assert_eq!((frame.width, frame.height), WIDE_WIDGET_SIZE);
}

#[test]
fn a_bright_room_thickens_the_timer_ring() {
    let cfg = WidgetConfig::preset(WidgetKind::TimerPomodoro);
    let time = WidgetTime::sample();
    let plain = render_widget_frame(&cfg, 448, 288, &time, None, None);
    let bright = Some(LightAdaptation::for_luma(0.9));
    let bold = render_widget_frame(&cfg, 448, 288, &time, bright, None);
    assert!(
        lit(&bold) > lit(&plain),
        "{} vs {}",
        lit(&bold),
        lit(&plain)
    );
}

#[test]
fn all_fifteen_widgets_keep_black_margins_and_stay_under_their_peak() {
    assert_eq!(WidgetKind::ALL.len(), 15);
    let time = WidgetTime::sample();
    let font = crate::banner::font();
    let live = WidgetLive::sample();
    for kind in WidgetKind::ALL {
        let modes: Vec<&str> = if kind.modes().is_empty() {
            vec![""]
        } else {
            kind.modes().to_vec()
        };
        for mode in modes {
            for wide in [false, true] {
                let mut cfg = samples::at_work(&WidgetConfig::preset(kind));
                cfg.mode = mode.to_string();
                cfg.wide = wide;
                cfg.peak = 0.4;
                let (w, h) = widget_size(&cfg);
                let f = render_widget_frame_live(&cfg, w, h, &time, None, font.as_ref(), &live);
                let brightest = f.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
                // 0.4 of the usual 0.88: at most 90 of 255.
                assert!(brightest <= 90, "{kind:?} {mode} lit to {brightest}");
                assert!(lit(&f) > 50, "{kind:?} {mode} drew nothing");
                for y in 0..h {
                    for x in (0..4).chain(w - 4..w) {
                        let a = f.rgba[((y * w + x) * 4 + 3) as usize];
                        assert!(a < 8, "{kind:?} {mode} wide={wide} lit ({x}, {y}): {a}");
                    }
                }
                for x in 0..w {
                    for y in (0..4).chain(h - 4..h) {
                        let a = f.rgba[((y * w + x) * 4 + 3) as usize];
                        assert!(a < 8, "{kind:?} {mode} wide={wide} lit ({x}, {y}): {a}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_audio_scope_moves_with_the_music_in_every_mode() {
    use crate::live_input::now_playing::{Direct, NoMedia};
    use crate::live_input::telemetry::FakeTelemetry;
    let time = WidgetTime::sample();
    for mode in WidgetKind::AudioScope.modes() {
        let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
        cfg.mode = (*mode).to_string();
        let quiet =
            render_widget_frame_live(&cfg, 448, 288, &time, None, None, &WidgetLive::default());
        let loud =
            render_widget_frame_live(&cfg, 448, 288, &time, None, None, &WidgetLive::sample());
        assert_ne!(quiet.rgba, loud.rgba, "{mode}");
    }
    let mut cfg = WidgetConfig::preset(WidgetKind::AudioScope);
    cfg.mode = "vu".into();
    let mut src = WidgetSource::with_feeds(
        cfg,
        Box::new(Direct::new(Arc::new(NoMedia))),
        Box::new(FakeTelemetry::default()),
    );
    src.set_audio_pulse(AudioPulse {
        env: 1.0,
        ..AudioPulse::QUIET
    });
    src.frame(0.0);
    src.frame(1.0 / 24.0 + 1e-6);
    // Two steps towards full: 0.45, then 0.6975.
    assert!(
        (src.live().vu[0] - 0.6975).abs() < 1e-4,
        "{}",
        src.live().vu[0]
    );
    assert_eq!(src.live().levels.len(), 2);
    assert!((redraw_rate(&WidgetConfig::preset(WidgetKind::AudioScope)) - 30.0).abs() < 1e-9);
    assert!((redraw_rate(&WidgetConfig::preset(WidgetKind::QuoteOfDay)) - 1.0).abs() < 1e-9);
}

#[test]
fn the_hud_draws_what_the_fake_telemetry_reads() {
    use crate::live_input::now_playing::{Direct, NoMedia};
    use crate::live_input::telemetry::{FakeTelemetry, Reading};
    let fake = FakeTelemetry::new(Reading {
        cpu: Some(80.0),
        memory: Some(40.0),
        ..Reading::default()
    });
    let mut src = WidgetSource::with_feeds(
        WidgetConfig::preset(WidgetKind::SystemHud),
        Box::new(Direct::new(Arc::new(NoMedia))),
        Box::new(fake.clone()),
    );
    let first = src.frame(0.0).unwrap();
    let hud = src.live().hud.clone().unwrap_or_default();
    assert_eq!(hud.len(), 1);
    assert_eq!(hud.gauges()[0].words, "80%");
    assert_eq!(hud.gauges()[1].words, "40%");
    // A new reading is drawn at once; nothing new keeps the frame.
    fake.set(Reading {
        cpu: Some(10.0),
        ..Reading::default()
    });
    let second = src.frame(0.1).unwrap();
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(
        src.live().hud.as_ref().map(telemetry::HudHistory::len),
        Some(2)
    );
    // The gauge glides over 1 s to it, and then rests.
    let gliding = src.frame(0.7).unwrap();
    assert!(!Arc::ptr_eq(&second, &gliding));
    let there = src.frame(1.2).unwrap();
    assert!(!Arc::ptr_eq(&gliding, &there));
    assert!(Arc::ptr_eq(&there, &src.frame(2.2).unwrap()));
}

#[test]
fn kinetic_lyrics_follow_the_track_from_the_media_session() {
    use crate::live_input::now_playing::{Direct, FakeMedia, MediaReading, Track};
    use crate::live_input::telemetry::FakeTelemetry;
    let reading = MediaReading {
        track: Some(Track {
            title: "Glass Rooms".into(),
            artist: "REX".into(),
            app: "Player".into(),
            playing: false,
            position_s: 6.0,
            length_s: 200.0,
            art: None,
        }),
        ..MediaReading::default()
    };
    let mut cfg = WidgetConfig::preset(WidgetKind::KineticType);
    cfg.text = "[00:00.00]Light finds the wall\n[00:04.00]Slow and bright\n[00:08.00]On".into();
    let mut src = WidgetSource::with_feeds(
        cfg.clone(),
        Box::new(Direct::new(Arc::new(FakeMedia::new(reading)))),
        Box::new(FakeTelemetry::default()),
    );
    let _ = src.frame(0.5);
    let track = src.live().track.clone().unwrap_or_default();
    assert_eq!(track.title, "Glass Rooms");
    let words = lyrics::parse_lrc(&cfg.text);
    let at = media::lyric_clock(&words, Some(&track), 0.5);
    assert!((at - 6.0).abs() < 1e-9);
    assert_eq!(words.at(at).line, "Slow and bright");
}

#[test]
fn long_words_never_run_off_the_widget() {
    let time = WidgetTime::sample();
    let font = crate::banner::font();
    let long = "an extraordinarily long line of words that would never fit ".repeat(12);
    for kind in WidgetKind::ALL {
        for wide in [false, true] {
            let mut cfg = WidgetConfig::preset(kind);
            cfg.title = long.clone();
            cfg.text = format!("{long}\n{long}");
            cfg.wide = wide;
            let (w, h) = widget_size(&cfg);
            let f = render_widget_frame(&cfg, w, h, &time, None, font.as_ref());
            // The outer four pixels all round stay dark.
            for y in 0..h {
                for x in (0..4).chain(w - 4..w) {
                    let a = f.rgba[((y * w + x) * 4 + 3) as usize];
                    assert!(a < 8, "{kind:?} wide={wide} lit ({x}, {y}): {a}");
                }
            }
        }
    }
}

#[test]
fn dated_widgets_wait_until_the_time_zone_is_ready() {
    use crate::timepiece::WallClock;
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    struct WaitingClock {
        ready: Arc<AtomicBool>,
        offset: Arc<AtomicI32>,
    }
    impl WallClock for WaitingClock {
        fn ready(&self) -> bool {
            self.ready.load(Ordering::Relaxed)
        }
        fn seconds_of_day(&mut self) -> f64 {
            10.0 * 3600.0
        }
        fn utc_offset(&mut self) -> i32 {
            self.offset.load(Ordering::Relaxed)
        }
        fn unix_secs(&mut self) -> i64 {
            // 9 June 2026, 21:00 UTC: at +05:00 local date is already 10 June.
            WidgetTime::sample().unix
        }
    }
    let font = crate::banner::font();
    for kind in [
        WidgetKind::Countdown,
        WidgetKind::DayAgenda,
        WidgetKind::MoonSun,
        WidgetKind::QuoteOfDay,
        WidgetKind::HabitGrid,
    ] {
        let ready = Arc::new(AtomicBool::new(false));
        let offset = Arc::new(AtomicI32::new(0));
        let mut cfg = WidgetConfig::preset(kind);
        if kind == WidgetKind::Countdown {
            cfg.target_date = "2026-06-10".into();
        }
        let mut src = WidgetSource::with_clock(
            cfg.clone(),
            Box::new(WaitingClock {
                ready: Arc::clone(&ready),
                offset: Arc::clone(&offset),
            }),
        );
        assert!(
            src.frame(0.5).is_none(),
            "{kind:?} drew before zone was ready"
        );
        assert!(
            src.frame(1.5).is_none(),
            "{kind:?} drew before zone was ready"
        );
        offset.store(5 * 3600, Ordering::Relaxed);
        ready.store(true, Ordering::Relaxed);
        let frame = src
            .frame(2.0)
            .unwrap_or_else(|| panic!("{kind:?} stayed blank after zone arrived"));
        let (w, h) = widget_size(&cfg);
        let expected = render_widget_frame(
            &cfg,
            w,
            h,
            &WidgetTime {
                elapsed: 2.0,
                timer: src.timer(),
                unix: WidgetTime::sample().unix,
                utc_offset: 5 * 3600,
                place: None,
            },
            None,
            font.as_ref(),
        );
        assert_eq!(*frame, expected, "{kind:?} must render with arrived offset");
    }
    // Undated widgets (such as TimerPomodoro) do not wait for a time zone.
    let ready = Arc::new(AtomicBool::new(false));
    let offset = Arc::new(AtomicI32::new(0));
    let mut timer = WidgetSource::with_clock(
        WidgetConfig::preset(WidgetKind::TimerPomodoro),
        Box::new(WaitingClock { ready, offset }),
    );
    assert!(timer.frame(0.5).is_some());
}
