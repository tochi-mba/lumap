use super::*;
use crate::room_clock::{Passed, RoomClock, Zone};

const DAY_BASE: f64 = 20_805.0 * 86_400.0; // 2026-12-18 00:00:00 UTC

fn reading_at(_day: i64, hour: u32, minute: u32, fresh: bool, passed: Vec<Passed>) -> Reading {
    Reading {
        hour: f64::from(hour) + f64::from(minute) / 60.0,
        fresh,
        passed,
    }
}

#[test]
fn presets_and_serde_default_round_trip() {
    let silent = PieceAudioConfig::default();
    assert!(!silent.enabled);
    assert!(silent.is_empty());
    assert_eq!(silent.volume, DEFAULT_PIECE_AUDIO_VOLUME);
    assert!(silent.mute_in_focus);

    // Legacy empty TOML deserialises cleanly with all defaults intact.
    let from_empty: PieceAudioConfig = toml::from_str("").unwrap();
    assert_eq!(from_empty, silent);

    for preset in PieceAudioPreset::ALL {
        let cfg = PieceAudioConfig::from_preset(preset);
        let raw = toml::to_string(&cfg).unwrap();
        let back: PieceAudioConfig = toml::from_str(&raw).unwrap();
        assert_eq!(back, cfg, "preset {preset:?}");
    }

    let custom = PieceAudioConfig {
        enabled: true,
        preset: PieceAudioPreset::Custom,
        volume: 1.5,
        tick_style: ClockTickStyle::CustomFile,
        minute_cue: MinuteCueStyle::BrassDetent,
        chime_interval: ChimeInterval::ScheduledTimes(vec!["09:30".into(), "17:45".into()]),
        bell_style: ChimeBellStyle::Westminster,
        hour_strike_mode: HourStrikeMode::CountHourTolls,
        quiet_window: QuietWindow {
            enabled: true,
            start_hour: 22,
            end_hour: 7,
        },
        custom_tick_path: Some("  sounds/tick.wav  ".into()),
        custom_tock_path: Some("   ".into()),
        ..Default::default()
    }
    .sanitised();
    assert_eq!(custom.volume, 1.0);
    assert_eq!(custom.custom_tick_path.as_deref(), Some("sounds/tick.wav"));
    assert_eq!(custom.custom_tock_path, None);
    let raw = toml::to_string(&custom).unwrap();
    let back: PieceAudioConfig = toml::from_str(&raw).unwrap();
    assert_eq!(back, custom);
}

#[test]
fn tick_tock_alternation_and_minute_transitions() {
    let cfg = PieceAudioConfig::from_preset(PieceAudioPreset::SoftQuartz);
    let gate = AudioGateState::default();
    let mut clock = RoomClock::default();
    let zone = Zone::fixed(0);
    let mut sched = PieceAudioScheduler::new();

    // First tick at 10:00:58 -> fresh reading emits nothing.
    let t0 = DAY_BASE + 10.0 * 3600.0 + 58.0;
    let r0 = clock.tick(t0, Some(zone)).unwrap();
    assert!(sched.step_clock(t0, &r0, &cfg, &gate).is_empty());

    // 10:00:59 -> odd second => SecondTick { tock: true }
    let t1 = t0 + 1.0;
    let r1 = clock.tick(t1, Some(zone)).unwrap();
    let ev1 = sched.step_clock(t1, &r1, &cfg, &gate);
    assert_eq!(ev1, vec![PieceSoundEvent::SecondTick { tock: true }]);

    // 10:01:00 -> even second + MinuteDetent (no hourly chime at :01)
    let t2 = t0 + 2.0;
    let r2 = clock.tick(t2, Some(zone)).unwrap();
    let ev2 = sched.step_clock(t2, &r2, &cfg, &gate);
    assert_eq!(
        ev2,
        vec![
            PieceSoundEvent::SecondTick { tock: false },
            PieceSoundEvent::MinuteDetent
        ]
    );
}

#[test]
fn chime_intervals_cover_hourly_30_15_custom_and_scheduled() {
    assert!(ChimeInterval::EveryHour.matches_minute(0));
    assert!(!ChimeInterval::EveryHour.matches_minute(30));

    assert!(ChimeInterval::Every30Min.matches_minute(30));
    assert!(!ChimeInterval::Every30Min.matches_minute(15));

    assert!(ChimeInterval::Every15Min.matches_minute(15));
    assert!(ChimeInterval::Every15Min.matches_minute(45));
    assert!(!ChimeInterval::Every15Min.matches_minute(10));

    let every_10 = ChimeInterval::CustomMinutes(10);
    assert!(every_10.matches_minute(0));
    assert!(every_10.matches_minute(20));
    assert!(!every_10.matches_minute(25));

    let sched = ChimeInterval::ScheduledTimes(vec!["08:15".into(), "18:45".into()]);
    assert!(sched.matches_minute(8 * 60 + 15));
    assert!(sched.matches_minute(18 * 60 + 45));
    assert!(!sched.matches_minute(9 * 60));
}

#[test]
fn count_hour_tolls_queues_one_to_twelve_spaced_strikes() {
    let mut cfg = PieceAudioConfig::from_preset(PieceAudioPreset::ChurchBells);
    cfg.tick_style = ClockTickStyle::Off;
    cfg.minute_cue = MinuteCueStyle::Off;
    let gate = AudioGateState::default();
    let mut sched = PieceAudioScheduler::new();

    // Prime at 14:59:59 (2:59 PM).
    let t0 = DAY_BASE + 14.0 * 3600.0 + 59.0 * 60.0 + 59.0;
    let r0 = reading_at(20_805, 14, 59, true, vec![]);
    assert!(sched.step_clock(t0, &r0, &cfg, &gate).is_empty());

    // Transition to 15:00:00 (3:00 PM) -> 3 tolls!
    let t1 = t0 + 1.0;
    let r1 = reading_at(
        20_805,
        15,
        0,
        false,
        vec![Passed {
            day: 20_805,
            minute: 15 * 60,
            late: 0,
        }],
    );
    let ev1 = sched.step_clock(t1, &r1, &cfg, &gate);
    assert_eq!(
        ev1,
        vec![PieceSoundEvent::ChimeStrike {
            bell: ChimeBellStyle::ChurchBell,
            toll_index: 1,
            total_tolls: 3,
            trigger_visual_pulse: true,
        }]
    );
    assert_eq!(sched.pending_toll_count(), 2);

    // At +0.5s: too early for second toll.
    let ev_mid = sched.step_clock(
        t1 + 0.5,
        &reading_at(20_805, 15, 0, false, vec![]),
        &cfg,
        &gate,
    );
    assert!(ev_mid.is_empty());

    // At +1.15s: second toll fires.
    let ev2 = sched.step_clock(
        t1 + 1.15,
        &reading_at(20_805, 15, 0, false, vec![]),
        &cfg,
        &gate,
    );
    assert_eq!(
        ev2,
        vec![PieceSoundEvent::ChimeStrike {
            bell: ChimeBellStyle::ChurchBell,
            toll_index: 2,
            total_tolls: 3,
            trigger_visual_pulse: true,
        }]
    );

    // At +2.25s: third toll fires.
    let ev3 = sched.step_clock(
        t1 + 2.25,
        &reading_at(20_805, 15, 0, false, vec![]),
        &cfg,
        &gate,
    );
    assert_eq!(
        ev3,
        vec![PieceSoundEvent::ChimeStrike {
            bell: ChimeBellStyle::ChurchBell,
            toll_index: 3,
            total_tolls: 3,
            trigger_visual_pulse: true,
        }]
    );
    assert_eq!(sched.pending_toll_count(), 0);
}

#[test]
fn sleep_wake_never_produces_burst_storm() {
    let cfg = PieceAudioConfig::from_preset(PieceAudioPreset::Grandfather);
    let gate = AudioGateState::default();
    let mut clock = RoomClock::default();
    let zone = Zone::fixed(0);
    let mut sched = PieceAudioScheduler::new();

    let start = DAY_BASE + 10.0 * 3600.0;
    let r0 = clock.tick(start, Some(zone)).unwrap();
    assert!(sched.step_clock(start, &r0, &cfg, &gate).is_empty());

    // Computer sleeps for 5 hours -> RoomClock produces 300 passed minutes.
    let wake = start + 5.0 * 3600.0;
    let r_wake = clock.tick(wake, Some(zone)).unwrap();
    assert_eq!(r_wake.passed.len(), 300);

    // Scheduler emits ZERO events on the sleep-wake jump (no tick/bell storm!).
    let ev_wake = sched.step_clock(wake, &r_wake, &cfg, &gate);
    assert!(ev_wake.is_empty());
    assert_eq!(sched.pending_toll_count(), 0);
}

#[test]
fn quiet_window_focus_wind_down_asleep_and_show_gating() {
    let mut cfg = PieceAudioConfig::from_preset(PieceAudioPreset::SoftQuartz);
    cfg.volume = 0.8;
    cfg.quiet_window = QuietWindow {
        enabled: true,
        start_hour: 8,
        end_hour: 22,
    };

    let normal = AudioGateState::default();
    assert!((cfg.effective_gain(12.0, &normal) - 0.8).abs() < 1e-6);
    assert_eq!(cfg.effective_gain(23.0, &normal), 0.0);
    assert_eq!(cfg.effective_gain(6.5, &normal), 0.0);

    let wind_down = AudioGateState {
        wind_down_active: true,
        ..Default::default()
    };
    assert!((cfg.effective_gain(12.0, &wind_down) - 0.8 * WIND_DOWN_AUDIO_SCALE).abs() < 1e-6);

    let focus = AudioGateState {
        focus_active: true,
        ..Default::default()
    };
    assert_eq!(cfg.effective_gain(12.0, &focus), 0.0);
    cfg.mute_in_focus = false;
    assert!((cfg.effective_gain(12.0, &focus) - 0.8).abs() < 1e-6);

    let asleep = AudioGateState {
        room_asleep: true,
        ..Default::default()
    };
    assert_eq!(cfg.effective_gain(12.0, &asleep), 0.0);

    let show = AudioGateState {
        show_running: true,
        ..Default::default()
    };
    assert_eq!(cfg.effective_gain(12.0, &show), 0.0);

    // Spatial helper uses ambient_sound::hearing (left wall pans left).
    let left_h = piece_hearing(0.0, 0.0, false, &cfg, 12.0, &normal);
    let right_h = piece_hearing(1.0, 0.0, false, &cfg, 12.0, &normal);
    assert!(left_h.pan < 0.0 && right_h.pan > 0.0);
    assert!((left_h.gain - 0.8).abs() < 1e-6);
}

#[test]
fn timer_and_memory_pin_countdown_cues_fire_cleanly() {
    let cfg = PieceAudioConfig::from_preset(PieceAudioPreset::SoftQuartz);
    let gate = AudioGateState::default();
    let mut sched = PieceAudioScheduler::new();

    // Prime at 12s remaining.
    assert!(sched
        .step_timer(12, true, false, 60, &cfg, 12.0, &gate)
        .is_empty());
    assert_eq!(
        sched.step_timer(10, true, false, 60, &cfg, 12.0, &gate),
        vec![PieceSoundEvent::TimerTick { remaining_secs: 10 }]
    );
    assert_eq!(
        sched.step_timer(1, true, true, 60, &cfg, 12.0, &gate).len(),
        1
    );
    assert_eq!(
        sched.step_timer(0, true, true, 60, &cfg, 12.0, &gate),
        vec![PieceSoundEvent::TimerComplete { is_break: true }]
    );

    // Memory-pin countdown completion.
    assert!(sched
        .step_memory_pin_countdown(1, true, &cfg, 12.0, &gate)
        .is_empty());
    assert_eq!(
        sched.step_memory_pin_countdown(0, true, &cfg, 12.0, &gate),
        vec![PieceSoundEvent::TimerComplete { is_break: false }]
    );
}
