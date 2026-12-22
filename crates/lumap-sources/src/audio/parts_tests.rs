//! Tests of finding the parts of a song: songs made here, whose parts are known, heard from
//! their samples the way a real one is, and a long mix made of bars.

use super::super::listen::{listen_detail, HeardDetail};
use super::*;
use std::f64::consts::{PI, TAU};

const RATE: u32 = 11_025;
const R: f64 = 11_025.0;

/// A table of noise: the same on every machine.
fn noise() -> Vec<f64> {
    let mut seed = 12_345u32;
    (0..1 << 16)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(seed >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0
        })
        .collect()
}

/// What plays in one part of a made song, and how loud each thing is.
#[derive(Clone, Copy, Default)]
struct Plays {
    bars: usize,
    kick: f64,
    snare: f64,
    hat: f64,
    bass: f64,
    pad: f64,
    lead: f64,
    /// Drum hits that double and double again.
    roll: f64,
    /// Noise that swells from the first to the second.
    sweep: (f64, f64),
}

fn quiet(bars: usize) -> Plays {
    Plays {
        bars,
        pad: 0.12,
        ..Plays::default()
    }
}

fn rising(bars: usize) -> Plays {
    Plays {
        bars,
        pad: 0.14,
        roll: 0.25,
        sweep: (0.02, 0.3),
        ..Plays::default()
    }
}

fn big(bars: usize) -> Plays {
    Plays {
        bars,
        kick: 0.8,
        snare: 0.3,
        hat: 0.12,
        bass: 0.3,
        pad: 0.2,
        lead: 0.12,
        ..Plays::default()
    }
}

/// The song being made.
struct Made {
    samples: Vec<f64>,
    noise: Vec<f64>,
    hits: usize,
}

impl Made {
    fn add(&mut self, at: f64, len: f64, wave: impl Fn(usize, f64) -> f64) {
        let first = (at * R) as usize;
        for i in 0..(len * R) as usize {
            if let Some(s) = self.samples.get_mut(first + i) {
                *s += wave(i, i as f64 / R);
            }
        }
    }

    fn strike(&mut self, at: f64, loud: f64, len: f64, dies: f64) {
        let from = (self.hits * 977) % 60_000;
        self.hits += 1;
        let noise = std::mem::take(&mut self.noise);
        self.add(at, len, |i, t| {
            loud * noise[(from + i) & 0xffff] * (-t * dies).exp()
        });
        self.noise = noise;
    }

    /// One beat (`len` seconds long, number `k` of `count` of its part) of everything that
    /// plays, but the chord.
    fn beat(&mut self, p: &Plays, at: f64, len: f64, (k, count): (usize, usize), root: [f64; 3]) {
        if p.kick > 0.0 {
            self.add(at, 2000.5 / R, |_, t| {
                p.kick * (t * 62.0 * TAU).sin() * (-t * 18.0).exp()
            });
        }
        if p.snare > 0.0 && k % 2 == 1 {
            self.strike(at, p.snare, 0.2, 28.0);
        }
        if p.hat > 0.0 {
            self.strike(at + len / 2.0, p.hat, 0.04, 90.0);
        }
        if p.bass > 0.0 {
            for half in [0.0, 0.5] {
                self.add(at + half * len, len * 0.45, |_, t| {
                    p.bass * (t * root[0] / 2.0 * TAU).sin() * (-t * 4.0).exp()
                });
            }
        }
        if p.lead > 0.0 {
            for q in 0..4 {
                let f = root[q % 3] * 4.0;
                self.add(at + q as f64 * len / 4.0, len * 0.24, |_, t| {
                    let wave = (t * f * TAU).sin() + 0.5 * (t * 2.0 * f * TAU).sin();
                    p.lead * wave * (-t * 9.0).exp()
                });
            }
        }
        let through = k as f64 / (count - 1).max(1) as f64;
        if p.roll > 0.0 {
            let split: usize = if through < 0.5 {
                1
            } else if through < 0.75 {
                2
            } else {
                4
            };
            for q in 0..split {
                let at = at + q as f64 * len / split as f64;
                self.strike(at, p.roll * (0.4 + 0.6 * through), 0.1, 35.0);
            }
        }
        if p.sweep.1 > 0.0 {
            let from = (self.hits * 977) % 60_000;
            self.hits += 1;
            let noise = std::mem::take(&mut self.noise);
            let samples = (len * R).floor();
            self.add(at, len, |i, _| {
                let before = if i == 0 {
                    0.0
                } else {
                    noise[(from + i - 1) & 0xffff]
                };
                let along = (k as f64 + i as f64 / samples) / count as f64;
                let loud = p.sweep.0 + (p.sweep.1 - p.sweep.0) * along;
                loud * (noise[(from + i) & 0xffff] - before) * 0.5
            });
            self.noise = noise;
        }
    }
}

/// A song in four at `bpm`, and when each of its parts begins.
fn song(parts: &[Plays], bpm: f64) -> (Vec<f32>, Vec<f64>) {
    let chords = [
        [220.0, 261.6, 329.6],
        [174.6, 220.0, 261.6],
        [261.6, 329.6, 392.0],
        [196.0, 246.9, 293.7],
    ];
    let len = 60.0 / bpm;
    let beats: usize = parts.iter().map(|p| p.bars * 4).sum();
    let time = |k: usize| 0.25 + k as f64 * len;
    let mut made = Made {
        samples: vec![0.0; ((time(beats) + 0.8) * R) as usize],
        noise: noise(),
        hits: 0,
    };
    let (mut starts, mut first) = (Vec::new(), 0);
    for p in parts {
        starts.push(time(first));
        let count = p.bars * 4;
        for k in 0..count {
            let chord = chords[(k / 4) % 4];
            if k % 4 == 0 && p.pad > 0.0 {
                let n = (4.0 * len * R).floor();
                made.add(time(first + k), 4.0 * len, |i, t| {
                    let i = i as f64;
                    let edge = (i / 220.0).min(1.0) * ((n - i) / 220.0).min(1.0);
                    let tones: f64 = chord.iter().map(|f| (t * f * TAU).sin()).sum();
                    p.pad * edge * tones / 3.0
                });
            }
            made.beat(p, time(first + k), len, (k, count), chord);
        }
        first += count;
    }
    (made.samples.iter().map(|&s| s as f32).collect(), starts)
}

/// Somebody talking for `seconds`: bursts of voice and hiss at uneven times, and no music.
fn talk(seconds: f64) -> Vec<f32> {
    let noise = noise();
    let mut out = vec![0.0; (seconds * R) as usize];
    let (mut at, mut i) = (0.4, 0usize);
    let pick =
        |i: usize, lo: f64, hi: f64| lo + (hi - lo) * (noise[(i * 31 + 7) & 0xffff] + 1.0) / 2.0;
    while at < seconds - 1.0 {
        let (len, pitch) = (pick(i + 1, 0.08, 0.3), pick(i + 2, 95.0, 170.0));
        let loud = pick(i + 3, 0.12, 0.3);
        let (first, n) = ((at * R) as usize, (len * R) as usize);
        for k in 0..n {
            let t = k as f64 / R;
            let voice: f64 = (1..9)
                .map(|h| (t * pitch * f64::from(h) * TAU).sin() / f64::from(h))
                .sum();
            out[first + k] += voice * loud * (PI * k as f64 / n as f64).sin();
        }
        if pick(i + 4, 0.0, 1.0) > 0.6 {
            for (s, hiss) in out[first + n..].iter_mut().zip(&noise).take(661) {
                *s += 0.1 * hiss;
            }
        }
        let mut gap = pick(i + 5, 0.02, 0.12);
        i += 6;
        if pick(i, 0.0, 1.0) > 0.88 {
            gap += pick(i, 0.3, 0.9);
        }
        at += len + gap;
    }
    out.iter().map(|&s| s as f32).collect()
}

fn kinds_of(d: &HeardDetail) -> Vec<PartKind> {
    d.parts.iter().map(|p| p.kind).collect()
}

fn groups_of(d: &HeardDetail) -> Vec<u16> {
    d.parts.iter().map(|p| p.group).collect()
}

/// The parts follow one another from the start of the song to its end.
fn assert_whole(d: &HeardDetail, seconds: f64) {
    let first = d.parts.first().unwrap();
    let last = d.parts.last().unwrap();
    assert_eq!(first.from, 0.0);
    assert!((last.to - seconds).abs() < 1e-6, "{last:?}");
    assert!(d.parts.windows(2).all(|w| w[0].to == w[1].from));
    assert!(d.parts.iter().all(|p| (0.0..=1.0).contains(&p.sure)));
}

fn assert_cuts(d: &HeardDetail, truth: &[f64], within: f64) {
    assert_eq!(d.parts.len(), truth.len(), "{:#?}", d.parts);
    for (part, truth) in d.parts.iter().zip(truth).skip(1) {
        let off = (part.from - truth).abs();
        assert!(off <= within, "{part:?} is {off:.2} s from {truth:.2}");
    }
}

#[test]
fn a_song_with_known_parts_comes_back_with_its_cuts_and_both_big_parts_in_one_group() {
    use PartKind::{Big, Break, End, Rising, Start};
    let parts = [
        quiet(8),
        rising(8),
        big(16),
        quiet(8),
        rising(8),
        big(16),
        quiet(4),
    ];
    let (samples, starts) = song(&parts, 120.0);
    let heard = listen_detail(&samples, RATE);
    assert!((heard.heard.bpm - 120.0).abs() < 1.0);
    // A bar is two seconds.
    assert_cuts(&heard, &starts, 2.0);
    assert_whole(&heard, samples.len() as f64 / R);
    assert_eq!(groups_of(&heard), vec![0, 1, 2, 0, 1, 2, 0]);
    assert_eq!(
        kinds_of(&heard),
        vec![Start, Rising, Big, Break, Rising, Big, End]
    );
    assert!(heard.parts.iter().all(|p| p.sure > 0.5));
    let loudness = heard.loudness.unwrap();
    assert!((-30.0..0.0).contains(&loudness), "{loudness}");
    // The same song always has the same parts.
    assert_eq!(listen_detail(&samples, RATE), heard);
}

#[test]
fn an_even_song_is_one_steady_part() {
    let (samples, _) = song(&[big(48)], 124.0);
    let heard = listen_detail(&samples, RATE);
    assert_eq!(
        kinds_of(&heard),
        vec![PartKind::Steady],
        "{:?}",
        heard.parts
    );
    assert_whole(&heard, samples.len() as f64 / R);
}

#[test]
fn a_clip_of_twenty_seconds_has_its_two_parts() {
    let (samples, starts) = song(&[quiet(4), big(6)], 120.0);
    let heard = listen_detail(&samples, RATE);
    assert_cuts(&heard, &starts, 2.0);
    assert_eq!(kinds_of(&heard), vec![PartKind::Start, PartKind::Big]);
}

#[test]
fn a_song_with_no_beat_has_parts_by_the_second() {
    // Two chords, one soft and one full, that swell into each other over four seconds.
    let tones: [&[f64]; 2] = [&[220.0, 330.0], &[261.6, 392.0, 784.0]];
    let samples: Vec<f32> = (0..160 * RATE as usize)
        .map(|i| {
            let t = i as f64 / R;
            let mut sum = 0.0;
            for (q, loud) in [0.08, 0.5, 0.08, 0.5].into_iter().enumerate() {
                let from = q as f64 * 40.0;
                let edge = ((t - from + 2.0) / 4.0).clamp(0.0, 1.0)
                    * ((from + 42.0 - t) / 4.0).clamp(0.0, 1.0);
                if edge > 0.0 {
                    let chord: f64 = tones[q % 2].iter().map(|f| (t * f * TAU).sin()).sum();
                    sum += loud * edge * chord / 3.0;
                }
            }
            sum as f32
        })
        .collect();
    let heard = listen_detail(&samples, RATE);
    assert_eq!(heard.heard.bpm, 0.0, "no beat is made up");
    // One loudness window is two and a half seconds.
    assert_cuts(&heard, &[0.0, 40.0, 80.0, 120.0], 3.0);
    assert_eq!(groups_of(&heard), vec![0, 1, 0, 1]);
    let kinds = kinds_of(&heard);
    assert_eq!((kinds[1], kinds[3]), (PartKind::Big, PartKind::Big));
    assert_whole(&heard, 160.0);
}

#[test]
fn a_talk_has_no_big_part_and_is_not_cut_at_every_sentence() {
    let heard = listen_detail(&talk(150.0), RATE);
    assert!(heard.parts.len() <= 4, "{:#?}", heard.parts);
    assert!(kinds_of(&heard).iter().all(|k| *k == PartKind::Steady));
}

#[test]
fn silence_and_a_blip_have_no_parts() {
    for samples in [vec![0.0; 20 * RATE as usize], vec![0.4; 4000], Vec::new()] {
        let heard = listen_detail(&samples, RATE);
        assert!(heard.parts.is_empty() && heard.loudness.is_none());
    }
    assert!(find(&[], &[], 0.0, 0.0, true).is_empty());
    assert!(
        find(&[Bar::default()], &[], 1.0, 1.0, true).is_empty(),
        "a bar with no time is not a part"
    );
    let one = find(&[Bar::default()], &[0.5], 3.0, 3.0, true);
    assert_eq!(one.len(), 1);
    assert_eq!((one[0].from, one[0].to), (0.0, 3.0));
}

/// Bars of one part of a mix: how loud in the lower and the upper bands (in decibels), how
/// much is struck, the chord's lowest note, and how far the upper bands climb.
fn bars(
    out: &mut Vec<Bar>,
    count: usize,
    (low, high): (f64, f64),
    kick: f64,
    note: usize,
    climbs: f64,
) {
    let noise = noise();
    for k in 0..count {
        let mut bar = Bar::default();
        let along = (k as f64 + 0.5) / count as f64;
        for (b, p) in bar.power.iter_mut().enumerate() {
            // No two bars are quite alike: up to a decibel and a half either way.
            let wobble = 1.5 * noise[out.len() * 16 + b];
            let level = if b < BANDS / 2 {
                low
            } else {
                high + climbs * along
            };
            *p = 10f64.powf((level + wobble) / 10.0);
        }
        for step in [0, 4, 7] {
            bar.notes[(note + step + [0, 5, 7, 2][k % 4]) % 12] = 1.0;
        }
        bar.struck = [kick, 0.1 + 0.1 * kick, 0.1, 0.05 + climbs * along * 0.01];
        out.push(bar);
    }
}

#[test]
fn a_mix_of_twelve_minutes_brings_its_big_part_back_every_time() {
    let mut all = Vec::new();
    let mut truth = Vec::new();
    for song in 0..3 {
        for (count, level, kick, climbs) in [
            (16, (-14.0, -40.0), 0.3, 0.0),
            (32, (-6.0, -18.0), 0.35, 0.0),
            (16, (-16.0, -34.0), 0.0, 0.0),
            (8, (-18.0, -40.0), 0.05, 20.0),
            (32, (-6.0, -18.0), 0.35, 0.0),
            (16, (-14.0, -40.0), 0.3, 0.0),
        ] {
            truth.push(all.len());
            bars(&mut all, count, level, kick, song * 5, climbs);
        }
    }
    let starts: Vec<f64> = (0..all.len()).map(|k| k as f64 * 2.0).collect();
    let end = all.len() as f64 * 2.0;
    assert_eq!(end, 720.0);
    let parts = find(&all, &starts, end, end, true);
    // Every cut is where one is; where one song runs into the next nothing changes but the
    // key, and that is no other part.
    for part in &parts[1..] {
        let bar = (part.from / 2.0) as usize;
        assert!(truth.contains(&bar), "{part:?}");
    }
    let bigs: Vec<&SongPart> = parts.iter().filter(|p| p.kind == PartKind::Big).collect();
    assert_eq!(bigs.len(), 6, "{parts:#?}");
    assert!(bigs.iter().all(|p| p.group == bigs[0].group));
    assert!(bigs.iter().all(|p| (p.to - p.from - 64.0).abs() < 1e-9));
    let rises = parts.iter().filter(|p| p.kind == PartKind::Rising).count();
    assert_eq!(rises, 3, "{parts:#?}");
}

#[test]
fn a_cut_costs_least_on_fours_and_eights() {
    assert_eq!([8, 16, 32].map(uneven), [0.0; 3]);
    assert!(uneven(4) < uneven(6) && uneven(6) < uneven(7));
    // Four bars are the least; a fast song's four go by too quickly to be a part.
    let mut all = Vec::new();
    bars(&mut all, 4, (-20.0, -45.0), 0.0, 0, 0.0);
    bars(&mut all, 12, (-6.0, -18.0), 0.35, 0, 0.0);
    let at = |bar: f64| -> Vec<f64> { (0..16).map(|k| f64::from(k) * bar).collect() };
    let slow = find(&all, &at(2.0), 32.0, 32.0, true);
    assert_eq!(slow.len(), 2);
    assert_eq!(slow[1].from, 8.0);
    let fast = find(&all, &at(1.3), 20.8, 20.8, true);
    assert!(
        fast.iter().all(|p| p.to - p.from >= 8.0 * 1.3 - 1e-9),
        "{fast:?}"
    );
}

/// Not a test of right or wrong: how long the parts of a long song take, apart from hearing
/// it. `cargo test -p lumap-sources --release -- --ignored parts_take --nocapture`.
#[test]
#[ignore = "a timing, not a check"]
#[allow(clippy::print_stderr)]
fn how_long_finding_the_parts_takes() {
    for (minutes, count) in [(4, 120), (12, 360), (120, 3600)] {
        let mut all = Vec::new();
        while all.len() < count {
            bars(&mut all, 16, (-14.0, -40.0), 0.3, 0, 0.0);
            bars(&mut all, 32, (-6.0, -18.0), 0.35, 0, 0.0);
        }
        all.truncate(count);
        let starts: Vec<f64> = (0..count).map(|k| k as f64 * 2.0).collect();
        let end = count as f64 * 2.0;
        let began = std::time::Instant::now();
        let parts = find(&all, &starts, end, end, true);
        eprintln!(
            "{minutes} min: {} parts in {:?}",
            parts.len(),
            began.elapsed()
        );
    }
}
