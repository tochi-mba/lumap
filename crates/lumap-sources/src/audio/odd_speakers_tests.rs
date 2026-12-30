//! Tests for multi-output ambient routing, ambient hold-back, unknown-delay point sounds,
//! song front-only gating, per-output knock, 0.5 s vanish failover, and 1-hour drift tracking.

#![allow(clippy::unwrap_used)]

use super::*;
use std::sync::{Arc, Mutex};

struct SimClockSink {
    rate: f64,
    latency_secs: f64,
    written_secs: f64,
    played_secs: Arc<Mutex<f64>>,
    samples: Arc<Mutex<Vec<i16>>>,
    fail_after_writes: Option<usize>,
    writes: usize,
}

impl SimClockSink {
    fn new(rate: f64, latency_ms: f64) -> Self {
        Self {
            rate,
            latency_secs: latency_ms / 1000.0,
            written_secs: 0.0,
            played_secs: Arc::new(Mutex::new(0.0)),
            samples: Arc::new(Mutex::new(Vec::new())),
            fail_after_writes: None,
            writes: 0,
        }
    }
}

impl PcmSink for SimClockSink {
    fn write_s16(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.writes += 1;
        if let Some(limit) = self.fail_after_writes {
            if self.writes > limit {
                return Err("device unplugged".into());
            }
        }
        let frames = bytes.len() / (CHANNELS * 2);
        let dt = frames as f64 / f64::from(SAMPLE_RATE);
        self.written_secs += dt;
        // Simulate crystal rate mismatch relative to nominal wall clock, offset by latency.
        let heard = (self.written_secs * self.rate - self.latency_secs).max(0.0);
        *self.played_secs.lock().unwrap() = heard;
        let mut out = self.samples.lock().unwrap();
        for chunk in bytes.chunks_exact(2) {
            out.push(i16::from_le_bytes([chunk[0], chunk[1]]));
        }
        Ok(())
    }

    fn played(&self) -> Option<f64> {
        Some(*self.played_secs.lock().unwrap())
    }
}

#[test]
fn ambient_holds_fast_speakers_to_slowest_and_caps_at_300ms() {
    let routes = vec![
        OutputRoute {
            name: "TV".into(),
            zone: SpeakerZone::Front,
            delay_ms: Some(10.0),
            link: OutputLink::Wired,
            duplicate: false,
        },
        OutputRoute {
            name: "JBL Flip".into(),
            zone: SpeakerZone::Back,
            delay_ms: Some(190.0),
            link: OutputLink::Bluetooth,
            duplicate: false,
        },
    ];
    let amb = compute_hold_delays_ms(&routes, SoundClass::Ambient);
    assert!((amb[0] - 180.0).abs() < 1e-9);
    assert!((amb[1] - 0.0).abs() < 1e-9);

    let fast_only = compute_hold_delays_ms(&routes, SoundClass::Interactive);
    assert_eq!(fast_only, vec![0.0, 0.0]);
    assert_eq!(fast_outputs(&routes), vec![0]);

    // Hold-back caps strictly at 300 ms.
    let huge = vec![
        routes[0].clone(),
        OutputRoute {
            delay_ms: Some(450.0),
            ..routes[1].clone()
        },
    ];
    let capped = compute_hold_delays_ms(&huge, SoundClass::Ambient);
    assert!((capped[0] - 290.0).abs() < 1e-9);
    assert!((capped[1] - 0.0).abs() < 1e-9);
}

#[test]
fn unknown_delay_point_sound_uses_nearer_only_and_songs_stay_front() {
    let tv = OutputRoute {
        name: "TV".into(),
        zone: SpeakerZone::Front,
        delay_ms: Some(12.0),
        link: OutputLink::Wired,
        duplicate: false,
    };
    let bt_unknown = OutputRoute {
        name: "JBL Flip".into(),
        zone: SpeakerZone::Back,
        delay_ms: None,
        link: OutputLink::Bluetooth,
        duplicate: false,
    };
    assert_eq!(point_sound_gains(&tv, &bt_unknown, 0.4), (1.0, 0.0));
    assert_eq!(point_sound_gains(&tv, &bt_unknown, 0.6), (0.0, 1.0));
    assert!(!songs_can_play_all_round(&[tv.clone(), bt_unknown.clone()]));
    assert_eq!(
        song_output_indices(&[tv.clone(), bt_unknown.clone()]),
        vec![0]
    );

    let bt_known = OutputRoute {
        delay_ms: Some(180.0),
        ..bt_unknown
    };
    let (ga, gb) = point_sound_gains(&tv, &bt_known, 0.5);
    assert!(ga > 0.6 && gb > 0.6);
    assert!(songs_can_play_all_round(&[tv.clone(), bt_known.clone()]));
    assert_eq!(song_output_indices(&[tv, bt_known]), vec![0, 1]);
}

#[test]
fn duplicate_and_bluetooth_handsfree_status_lines_and_default_fallback() {
    let mut routes = vec![
        OutputRoute::wired("Headset", SpeakerZone::Front),
        OutputRoute {
            name: "Headset".into(),
            zone: SpeakerZone::Back,
            delay_ms: Some(180.0),
            link: OutputLink::BluetoothHandsFree,
            duplicate: false,
        },
    ];
    mark_duplicates(&mut routes);
    assert!(!routes[0].duplicate);
    assert!(routes[1].duplicate);

    let lines = routes[1].status_lines(OutputHealth::Playing);
    assert!(lines.contains(&"Playing the back of the room".to_string()));
    assert!(lines.contains(&DUPLICATE_DEVICE_TEXT.to_string()));
    assert!(lines.contains(&BT_TELEPHONE_TEXT.to_string()));
    assert!(lines
        .iter()
        .any(|l| l.contains("Late by 180 ms (Bluetooth)")));
    assert_eq!(routes[1].knock_label(), "Knock on Headset");

    let gone = routes[1].status_lines(OutputHealth::Gone(SpeakerZone::Front));
    assert_eq!(gone, vec!["Gone: its sounds moved to the front"]);

    // Never starts a second player for the default output.
    let single = resolve_active_routes(&[]);
    assert_eq!(single.len(), 1);
    assert!(single[0].name.is_empty());
    let named = resolve_active_routes(&routes);
    assert_eq!(named.len(), 2);
}

#[test]
fn knock_only_plays_exclusively_on_the_targeted_sink() {
    let s0 = SimClockSink::new(1.0, 0.0);
    let s1 = SimClockSink::new(1.0, 0.0);
    let cap0 = Arc::clone(&s0.samples);
    let cap1 = Arc::clone(&s1.samples);

    let mut dispatcher = MultiOutputDispatcher::new(
        vec![
            (OutputRoute::wired("TV", SpeakerZone::Front), Box::new(s0)),
            (OutputRoute::wired("Back", SpeakerZone::Back), Box::new(s1)),
        ],
        SoundClass::Ambient,
    );
    dispatcher.knock_only(1, 0.4).unwrap();
    assert!(cap0.lock().unwrap().iter().all(|&v| v == 0));
    assert!(cap1.lock().unwrap().iter().any(|&v| v.abs() > 100));
}

#[test]
fn vanished_output_moves_its_share_to_neighbour_without_muting() {
    let s0 = SimClockSink::new(1.0, 0.0);
    let mut s1 = SimClockSink::new(1.0, 0.0);
    s1.fail_after_writes = Some(1);
    let cap0 = Arc::clone(&s0.samples);

    let mut dispatcher = MultiOutputDispatcher::new(
        vec![
            (OutputRoute::wired("TV", SpeakerZone::Front), Box::new(s0)),
            (OutputRoute::wired("Back", SpeakerZone::Back), Box::new(s1)),
        ],
        SoundClass::Ambient,
    );
    let silent = vec![0.0_f32; 512 * CHANNELS];
    let tone = vec![0.5_f32; 512 * CHANNELS];
    // Write 1 succeeds; write 2 fails on slot 1 and triggers failover.
    dispatcher.write_block(&[silent.clone(), tone.clone()]);
    dispatcher.write_block(&[silent.clone(), tone.clone()]);
    assert_eq!(
        dispatcher.health(1),
        Some(OutputHealth::Gone(SpeakerZone::Front))
    );
    assert!(!dispatcher.take_notices().is_empty());

    // After 0.5 s of blocks, slot 0 carries slot 1's share.
    for _ in 0..60 {
        dispatcher.write_block(&[silent.clone(), tone.clone()]);
    }
    let samples = cap0.lock().unwrap();
    let tail_peak = samples[samples.len().saturating_sub(256)..]
        .iter()
        .map(|s| s.unsigned_abs())
        .max()
        .unwrap_or(0);
    assert!(
        tail_peak > 10_000,
        "neighbour must receive vanished share, peak={tail_peak}"
    );
}

#[test]
fn simulated_hour_drift_control_stays_within_10ms() {
    // One fast clock (+0.05 %), one slow clock (-0.05 %), and one 180 ms late Bluetooth speaker
    // whose hold-back aligns it in real time with the wired pair.
    let mut fast = DriftController::default();
    let mut slow = DriftController::default();
    let mut late = DriftController::default();

    let mut fast_played = 0.0_f64;
    let mut slow_played = 0.0_f64;
    let mut late_played = 0.0_f64;
    let dt = 0.1_f64;
    let steps = 36_000usize; // 1 simulated hour

    for _ in 0..steps {
        // Crystal rates: +0.05 %, -0.05 %, and -0.02 % (with initial 180 ms ambient hold already matched).
        fast_played += dt * 1.0005 * fast.ratio();
        slow_played += dt * 0.9995 * slow.ratio();
        late_played += dt * 0.9998 * late.ratio();
        let ref_t = (fast_played + slow_played + late_played) / 3.0;
        let _ = fast.update(ref_t - fast_played, dt);
        let _ = slow.update(ref_t - slow_played, dt);
        let _ = late.update(ref_t - late_played, dt);
    }
    assert!(
        fast.max_abs_err_ms() <= DRIFT_TOLERANCE_MS,
        "fast max err {:.3} ms",
        fast.max_abs_err_ms()
    );
    assert!(
        slow.max_abs_err_ms() <= DRIFT_TOLERANCE_MS,
        "slow max err {:.3} ms",
        slow.max_abs_err_ms()
    );
    assert!(
        late.max_abs_err_ms() <= DRIFT_TOLERANCE_MS,
        "late max err {:.3} ms",
        late.max_abs_err_ms()
    );
    assert!((fast.ratio() - 1.0).abs() <= MAX_DRIFT_RATIO_DELTA + 1e-12);
    assert!((slow.ratio() - 1.0).abs() <= MAX_DRIFT_RATIO_DELTA + 1e-12);
}
