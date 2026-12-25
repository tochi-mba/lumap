//! Tests of listening: tempo, beats, bars, metre and loudness of made songs.

use super::*;
use std::f64::consts::PI;

const RATE: u32 = 11_025;

fn add_noise(out: &mut [f32], seed: &mut u32, at: f64, amp: f64, dur_s: f64, dec: f64) {
    let (r, s0) = (f64::from(RATE), (at * f64::from(RATE)) as usize);
    for i in 0..(dur_s * r) as usize {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let n = f64::from(*seed >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0;
        if let Some(s) = out.get_mut(s0 + i) {
            *s += (amp * n * (-(i as f64 / r) * dec).exp()) as f32;
        }
    }
}

fn synth(
    beats: &[f64],
    per_bar: usize,
    kicks: &[f64],
    snare: Option<(usize, usize, f64)>,
    chords: &[[f64; 3]],
    hat: f64,
) -> (Vec<f32>, Vec<f64>) {
    let r = f64::from(RATE);
    let dur = beats.last().copied().unwrap_or(0.0) + 1.5;
    let (mut out, mut seed, mut db) = (vec![0.0f32; (dur * r) as usize], 12_345u32, Vec::new());
    for (k, &at) in beats.iter().enumerate() {
        let in_bar = k % per_bar;
        if in_bar == 0 {
            db.push(at);
            if !chords.is_empty() {
                let a = (at * r) as usize;
                let b = ((beats.get(k + per_bar).copied().unwrap_or(at + 1.5) * r) as usize)
                    .min(out.len());
                let ch = chords[(k / per_bar) % chords.len()];
                for (idx, s) in out[a..b].iter_mut().enumerate() {
                    let env =
                        (idx as f64 / 220.0).min(1.0) * ((b - a - idx) as f64 / 220.0).min(1.0);
                    let tone: f64 = ch.iter().map(|&f| (idx as f64 / r * f * TAU).sin()).sum();
                    *s += (0.25 * env * tone / 3.0) as f32;
                }
            }
        }
        let (s0, ka) = ((at * r) as usize, kicks[k.min(kicks.len() - 1)]);
        for i in 0..2000 {
            let t = i as f64 / r;
            if let Some(s) = out.get_mut(s0 + i) {
                *s += (ka * (t * 62.0 * TAU).sin() * (-t * 18.0).exp()) as f32;
            }
        }
        if let Some((_, _, sa)) =
            snare.filter(|&(m, rem, _)| (m == 0 && in_bar > 0) || (m > 0 && in_bar % m == rem))
        {
            add_noise(&mut out, &mut seed, at, sa, 0.2, 28.0);
        }
        if hat > 0.0 {
            let mid = (at + beats.get(k + 1).copied().unwrap_or(at + 0.5)) * 0.5;
            add_noise(&mut out, &mut seed, mid, hat, 0.04, 90.0);
        }
    }
    (out, db)
}

fn eb(bpm: f64, count: usize, lead: f64) -> Vec<f64> {
    (0..count).map(|k| lead + k as f64 * 60.0 / bpm).collect()
}

fn close(found: &[f64], truth: &[f64], within: f64) -> usize {
    truth
        .iter()
        .filter(|t| found.iter().any(|f| (f - **t).abs() <= within))
        .count()
}

#[test]
fn tempo_beats_bars_and_loudness_of_a_drum_pattern() {
    for bpm in [96.0, 104.0, 128.0] {
        let truth = eb(bpm, 96, 0.37);
        let mut kicks = vec![0.15; 32];
        kicks.extend((32..96).map(|k| if k % 4 == 0 { 0.9 } else { 0.6 }));
        let (samples, db) = synth(&truth, 4, &kicks, Some((2, 1, 0.35)), &[], 0.12);
        let d = listen_detail(&samples, RATE);
        assert!(d.per_bar == 4 && d.sure > 0.4 && (d.heard.bpm - bpm).abs() < bpm * 0.015);
        assert!(close(&d.heard.beats, &truth, 0.04) >= 90);
        assert!(close(&d.heard.bars, &db, 0.05) >= 20);
        assert_eq!(d.heard.bars.len(), d.heard.energy.len());
        let (mut q, mut l) = (Vec::new(), Vec::new());
        for (&t, &e) in d.heard.bars.iter().zip(&d.heard.energy) {
            if (1.0..db[6]).contains(&t) {
                q.push(e);
            } else if (db[10]..db[22]).contains(&t) {
                l.push(e);
            }
        }
        assert!(mean(&q) < 0.5 && mean(&l) > 0.8);
    }
}

#[test]
fn chord_downbeats_waltz_halftime_and_drifting_tempos() {
    let ch = [
        [261.6, 329.6, 392.0],
        [220.0, 261.6, 329.6],
        [174.6, 220.0, 261.6],
        [196.0, 246.9, 293.7],
    ];
    let chk = |d: &HeardDetail, db: &[f64], pb: u8, bpm: f64, tol: f64, min_b: usize| {
        assert!(d.per_bar == pb && d.sure > 0.35 && (d.heard.bpm - bpm).abs() < tol);
        assert!(close(&d.heard.bars, db, 0.06) >= min_b);
    };
    let (s4, db4) = synth(&eb(120.0, 64, 0.25), 4, &[0.7], None, &ch, 0.0);
    chk(&listen_detail(&s4, RATE), &db4, 4, 120.0, 2.0, 14);

    let k3 = [0.85, 0.0, 0.0].repeat(20);
    let (s3, db3) = synth(
        &eb(112.0, 60, 0.3),
        3,
        &k3,
        Some((0, 0, 0.35)),
        &ch[..3],
        0.0,
    );
    chk(&listen_detail(&s3, RATE), &db3, 3, 112.0, 2.5, 16);

    let kf = [0.9, 0.6, 0.6, 0.6].repeat(24);
    let (fast, dbf) = synth(&eb(174.0, 96, 0.2), 4, &kf, Some((4, 2, 0.40)), &[], 0.0);
    chk(&listen_detail(&fast, RATE), &dbf, 4, 174.0, 3.5, 18);

    let (mut bt, mut t) = (Vec::new(), 0.25);
    for k in 0..96u32 {
        bt.push(t);
        t += 60.0 / (100.0 + 8.0 * (f64::from(k) / 95.0));
    }
    let (drift, dbd) = synth(&bt, 4, &kf, None, &[], 0.0);
    let dd = listen_detail(&drift, RATE);
    assert!((99.0..=109.0).contains(&dd.heard.bpm) && dd.sure > 0.35);
    assert!(close(&dd.heard.beats, &bt, 0.05) >= 88 && close(&dd.heard.bars, &dbd, 0.06) >= 20);
}

#[test]
fn drumless_swells_silence_and_edges() {
    let secs = 24.0;
    let swell: Vec<f32> = (0..(secs * f64::from(RATE)) as usize)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            let env = 0.08 + 0.55 * (PI * t / secs).sin().powi(2);
            (env * ((t * 220.0 * TAU).sin() + 0.6 * (t * 330.0 * TAU).sin()) * 0.4) as f32
        })
        .collect();
    let ds = listen_detail(&swell, RATE);
    assert!(ds.heard.bpm == 0.0 && ds.heard.beats.is_empty() && ds.sure < CLEAR_BEAT_MIN);
    assert!(ds.heard.bars.len() >= 8 && ds.heard.bars.len() == ds.heard.energy.len());
    assert!(ds.heard.energy[ds.heard.energy.len() / 2] > ds.heard.energy[0] + 0.4);
    let short = synth(&eb(120.0, 4, 0.0), 4, &[0.8; 4], None, &[], 0.0).0;
    let z = vec![0.0; RATE as usize * 20];
    let empty = Heard::default();
    for bad in [&[][..], &z, &short, &[f32::NAN; 4000]] {
        assert_eq!(listen(bad, RATE), empty);
    }
    assert_eq!(listen(&[0.5; 64], 0).bpm, 0.0);
    assert_eq!(mean(&[]), 0.0);
    assert_eq!(quantile(&[], 0.5), 0.0);
    assert_eq!(quantile(&[3.0, 1.0, 2.0], 0.5), 2.0);
    assert!(track_path(&[], &[]).is_empty() && extract_features(&[0.0; 100], RATE).is_none());
}
