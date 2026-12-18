#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;

const RATE: u32 = 48_000;

/// Synthesizes a recorded-shape song: swept kick on every beat, ducking bass line,
/// mid-range voice/chord with vibrato, and off-beat hi-hats.
fn synth_music(bpm: f64, duration_s: f64, start_phase_beats: f64) -> (Vec<f32>, Vec<f64>) {
    let total = (duration_s * f64::from(RATE)).round() as usize;
    let beat_period = 60.0 / bpm;
    let mut pcm = Vec::with_capacity(total);
    let mut true_beats = Vec::new();
    let first_beat_t = ((1.0 - start_phase_beats.rem_euclid(1.0)).rem_euclid(1.0)) * beat_period;
    let mut bt = first_beat_t;
    while bt < duration_s {
        true_beats.push(bt);
        bt += beat_period;
    }
    let mut noise_state: u64 = 0x1234_5678_9ABC_DEF0;
    let mut next_noise = || -> f64 {
        noise_state = noise_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        f64::from((noise_state >> 32) as i32) / f64::from(i32::MAX)
    };
    let mut prev_hat = 0.0_f64;
    for i in 0..total {
        let t = i as f64 / f64::from(RATE);
        let beat_pos = (t / beat_period + start_phase_beats).rem_euclid(1.0);
        let since_beat = beat_pos * beat_period;
        // Kick: swept sine 135 Hz -> 48 Hz over 120 ms
        let kick_env = (-since_beat * 22.0).exp();
        let kick_hz = 48.0 + 87.0 * (-since_beat * 35.0).exp();
        let kick = 0.55 * kick_env * (TAU * kick_hz * since_beat).sin();
        // Bass: 98 Hz with slight sidechain ducking on the kick
        let duck = 1.0 - 0.6 * (-since_beat * 14.0).exp();
        let bass = 0.20 * duck * (TAU * 98.0 * t).sin();
        // Voice / mid pad: vibrato 440 + 660 Hz
        let vib = 1.0 + 0.008 * (TAU * 5.2 * t).sin();
        let voice =
            0.14 * (0.6 * (TAU * 440.0 * vib * t).sin() + 0.4 * (TAU * 660.0 * vib * t).sin());
        // Hi-hat on off-beats (beat_pos ~ 0.5)
        let since_hat = (beat_pos - 0.5).rem_euclid(1.0) * beat_period;
        let hat_env = (-since_hat * 55.0).exp();
        let raw_n = next_noise();
        let hp = raw_n - prev_hat;
        prev_hat = raw_n;
        let hat = 0.16 * hat_env * hp;
        pcm.push((kick + bass + voice + hat).clamp(-1.0, 1.0) as f32);
    }
    (pcm, true_beats)
}

fn nearest_beat_error_ms(detected: f64, truths: &[f64]) -> f64 {
    truths
        .iter()
        .map(|&tb| (detected - tb).abs() * 1000.0)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn tracks_beats_within_35ms_across_90_128_174_bpm_and_stop_start() {
    for bpm in [90.0, 128.0, 174.0] {
        let mut ear = LiveEar::new(RATE);
        let (pcm, truths) = synth_music(bpm, 14.0, 0.2);
        for chunk in pcm.chunks(480) {
            ear.push(chunk);
        }
        let beats = ear.take_predicted_beats();
        let late_beats: Vec<_> = beats.iter().filter(|b| b.time_s >= 5.0).collect();
        assert!(
            late_beats.len() >= 8,
            "bpm={bpm}: expected >= 8 beats after 5s, got {}",
            late_beats.len()
        );
        for b in &late_beats {
            let err = nearest_beat_error_ms(b.time_s, &truths);
            if err > 35.0 {
                let onsets = normalize_zero_mean_unit(ear.onset_ring.iter().map(|&(_, v)| v));
                let kicks = normalize_zero_mean_unit(ear.kick_ring.iter().map(|&(_, v)| v));
                let l_h = ear.fps * 60.0 / 87.0;
                let l_f = ear.fps * 60.0 / 174.0;
                panic!(
                    "bpm={bpm}: beat at {:.3}s (detected bpm={:.2}, plp={:?}) off by {err:.1} ms; k87={:.3} k174={:.3} a87={:.3} a174={:.3}",
                    b.time_s,
                    b.bpm,
                    ear.last_plp,
                    acf_lag(&kicks, l_h),
                    acf_lag(&kicks, l_f),
                    acf_lag(&onsets, l_h),
                    acf_lag(&onsets, l_f),
                );
            }
        }
        assert!(
            ear.snapshot().known,
            "bpm={bpm}: known should be true after 8 agreeing beats"
        );
        assert!(ear.song_place().is_some());
    }

    // Stop and start test: 120 BPM -> 1.5s silence -> 132 BPM with shifted phase.
    let mut ear = LiveEar::new(RATE);
    let (part1, _) = synth_music(120.0, 8.0, 0.0);
    for chunk in part1.chunks(480) {
        ear.push(chunk);
    }
    assert!(ear.snapshot().known);
    let _ = ear.take_predicted_beats();

    // 1.5 s silence resets lock and clears `known`.
    let silence = vec![0.0_f32; (1.5 * f64::from(RATE)) as usize];
    for chunk in silence.chunks(480) {
        ear.push(chunk);
    }
    assert!(!ear.snapshot().known, "silence must clear known");
    assert!(ear.song_place().is_none());
    let _ = ear.take_predicted_beats();

    // Start again at 132 BPM, shifted start phase.
    let restart_t = ear.snapshot().time_s;
    let (part2, rel_truths) = synth_music(132.0, 12.0, 0.43);
    let truths2: Vec<f64> = rel_truths.into_iter().map(|t| t + restart_t).collect();
    for chunk in part2.chunks(480) {
        ear.push(chunk);
    }
    let beats2 = ear.take_predicted_beats();
    let after_5s: Vec<_> = beats2
        .iter()
        .filter(|b| b.time_s >= restart_t + 5.0)
        .collect();
    assert!(after_5s.len() >= 8, "restarted beats: {}", after_5s.len());
    for b in &after_5s {
        let err = nearest_beat_error_ms(b.time_s, &truths2);
        assert!(
            err <= 35.0,
            "restart beat at {:.3}s off by {err:.1} ms",
            b.time_s
        );
    }
    assert!(ear.snapshot().known);
}

#[test]
fn separates_kick_and_hi_hat_into_distinct_bands() {
    let mut ear_kick = LiveEar::new(RATE);
    let kick: Vec<f32> = (0..WIN * 4)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            (0.7 * (TAU * 65.0 * t).sin()) as f32
        })
        .collect();
    ear_kick.push(&kick);
    let snap_kick = ear_kick.snapshot();
    let low_max = snap_kick.bands[0..4]
        .iter()
        .copied()
        .fold(0.0_f32, f32::max);
    let high_max = snap_kick.bands[11..16]
        .iter()
        .copied()
        .fold(0.0_f32, f32::max);
    assert!(
        low_max > 0.7 && high_max < 0.05,
        "kick should light low bands only: bands={:?}",
        snap_kick.bands
    );
    assert!(
        snap_kick.four_bands[0] > 0.5 && snap_kick.four_bands[3] < 0.05,
        "four_bands kick vs high: {:?}",
        snap_kick.four_bands
    );

    let mut ear_hat = LiveEar::new(RATE);
    let hat: Vec<f32> = (0..WIN * 4)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            (0.6 * (TAU * 7_500.0 * t).sin()) as f32
        })
        .collect();
    ear_hat.push(&hat);
    let snap_hat = ear_hat.snapshot();
    let low_max_h = snap_hat.bands[0..5].iter().copied().fold(0.0_f32, f32::max);
    let high_max_h = snap_hat.bands[11..16]
        .iter()
        .copied()
        .fold(0.0_f32, f32::max);
    assert!(
        high_max_h > 0.7 && low_max_h < 0.05,
        "hi-hat should light high bands only: bands={:?}",
        snap_hat.bands
    );
    assert!(
        snap_hat.four_bands[3] > 0.5 && snap_hat.four_bands[0] < 0.05,
        "four_bands high vs kick: {:?}",
        snap_hat.four_bands
    );
}

#[test]
fn known_stays_false_until_eight_agreeing_beats() {
    let mut ear = LiveEar::new(RATE);
    // 3 seconds at 120 BPM is only 6 beats: known must still be false.
    let (short_pcm, _) = synth_music(120.0, 3.0, 0.0);
    for chunk in short_pcm.chunks(480) {
        ear.push(chunk);
    }
    assert!(!ear.snapshot().known);
    assert!(ear.song_place().is_none());
}
