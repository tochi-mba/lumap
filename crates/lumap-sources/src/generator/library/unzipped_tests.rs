//! The zip: joined below the pull and parted above it, stuck once on its way, never white, and
//! no place brightening more than twice a second.

use super::super::super::helpers::{render_tuned, Tuning};
use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::{FrameSource, SongPlace};

const KIND: GeneratorKind = GeneratorKind::Unzipped;
const WHITE: [f32; 4] = [1.0; 4];
/// A door, a wall, a square, a shelf, a preview tile and an odd width.
const SHAPES: [(u32, u32); 6] = [
    (181, 362),
    (341, 192),
    (256, 256),
    (400, 40),
    (96, 54),
    (55, 101),
];
/// Moments of a round, in seconds: shut, on its way, stuck, open.
const CLOSED: f64 = 0.5;
const GOING: f64 = (OPENS + 3.0) * BEAT;
const STUCK: f64 = (OPENS + 6.0) * BEAT;
const WIDE_OPEN: f64 = (OPEN + 2.0) * BEAT;

/// A beat, just hit.
const BEAT_HIT: AudioPulse = AudioPulse {
    env: 0.8,
    bass: 0.8,
    beat_phase: 0.0,
    beat_hit: 1.0,
};

/// The zip with its dial at `inside`: 0 sky, 0.5 gold, 1 clear.
fn dialled(t: f64, inside: f32, (w, h): (u32, u32), pulse: AudioPulse) -> Frame {
    let tuning = Tuning {
        dial: Some(inside),
        hour: None,
    };
    render_tuned(KIND, t, WHITE, w, h, pulse, tuning)
}

/// Whether a pixel is the sky inside: bluer than the cloth, the metal or the dark.
fn is_sky(p: [u8; 4]) -> bool {
    p[2] > 200 && p[0] < 130
}

#[test]
fn the_teeth_are_joined_below_the_pull_and_parted_above_it() {
    let c = Canvas::new(180, 360);
    for t in [GOING, STUCK, (CLOSES + 5.5) * BEAT] {
        let zip = Zip::at(t, &c, WHITE);
        let (mut left, mut right, mut parted) = (0, 0, 0);
        for y in 0..c.h {
            let below = (f64::from(y) + 0.5) * c.px - zip.pull;
            let open = |x: u32| zip.pixel(x, y).1;
            if below > BODY {
                // Shut right across, and teeth of both sides reach past the middle.
                assert!((0..c.w).all(|x| open(x) == 0.0), "row {y} at {t} s");
                let a = (f64::from(y) + 0.5) * c.px;
                let tooth = |b: f64| zip.teeth(a, b, 0.0) > 0.9;
                // A tooth of the left side is on the right of the middle, but not far.
                left += u32::from(tooth(0.01) && !tooth(0.03));
                right += u32::from(tooth(-0.01) && !tooth(-0.03));
            } else if below < -0.1 {
                // Open in the middle, no tooth across it, cloth still at both sides.
                assert_eq!(open(c.w / 2), 1.0, "row {y} at {t} s");
                assert_eq!((open(0), open(c.w - 1)), (0.0, 0.0), "row {y} at {t} s");
                parted += 1;
            }
        }
        assert!(left > 15 && right > 15, "{left} and {right} at {t} s");
        assert!(parted > 30, "{parted} rows at {t} s");
    }
}

#[test]
fn it_opens_sticks_half_way_backs_up_goes_and_shuts_itself() {
    let slip = SLIP_MOST / 1.8;
    let at = |notch: f64| way(notch * BEAT, slip);
    assert_eq!((at(0.0), at(1.9)), (0.0, 0.0));
    assert!(at(OPENS + 3.0) > at(OPENS + 2.0));
    // Two notches it goes nowhere, and wags; then back a little, then on.
    let stuck = at(OPENS + 5.0);
    assert!((stuck - 0.5).abs() < 1e-9);
    assert!((at(OPENS + 6.4) - stuck).abs() < 1e-9 && (at(OPENS + 6.9) - stuck).abs() < 1e-9);
    assert!(wag((OPENS + 5.75) * BEAT) > 0.1 && wag((OPENS + 7.25) * BEAT) < -0.1);
    assert_eq!((wag(CLOSED), wag(WIDE_OPEN)), (0.0, 0.0));
    let slipped = at(OPENS + 8.0);
    assert!(
        slipped < stuck - 0.02 && slipped > stuck - 0.1,
        "{slipped} from {stuck}"
    );
    assert!(at(OPENS + 9.0) > stuck);
    assert_eq!((at(OPEN + 0.1), at(CLOSES - 0.1)), (1.0, 1.0));
    assert!(at(CLOSES + 6.0) < 0.51 && at(CLOSES + 6.0) > 0.49);
    assert_eq!((at(SHUT + 0.1), at(BEATS + 0.1)), (0.0, 0.0));
    // It takes eight seconds to open and eight to shut, and never leaps.
    assert!(((OPEN - OPENS) * BEAT - 8.0).abs() < 1e-9);
    assert!(((SHUT - CLOSES) * BEAT - 8.0).abs() < 1e-9);
    for i in 0..4400 {
        let t = f64::from(i) * 0.005;
        let step = (way(t + 0.005, slip) - way(t, slip)).abs();
        assert!(step < 0.003, "{step} at {t} s");
        // Only the pull backs up: the sides never close again before it is open.
        let parted = way(t + 0.005, 0.0) - way(t, 0.0);
        assert!(parted > -1e-9 || t % ROUND > (CLOSES - 0.1) * BEAT, "{t} s");
        let swing = (wag(t + 0.005) - wag(t)).abs();
        assert!(swing < 0.01, "{swing} at {t} s");
    }
}

#[test]
fn a_round_is_what_the_look_says_and_comes_back_to_the_same_picture() {
    let (seconds, beats) = KIND.cycle().unwrap();
    assert!((seconds - ROUND).abs() < 1e-9);
    assert_eq!(beats, BEATS);
    let end = render_sized(KIND, ROUND - 0.01, WHITE, 96, 96);
    assert_eq!(end, render_sized(KIND, ROUND + 0.01, WHITE, 96, 96));
    assert_eq!(end, render_sized(KIND, 0.0, WHITE, 96, 96));
}

#[test]
fn four_moments_show_a_shut_zip_one_going_one_stuck_and_one_open() {
    let sky = |t: f64| {
        let f = render_sized(KIND, t, WHITE, 181, 362);
        f.rgba
            .chunks_exact(4)
            .filter(|p| is_sky([p[0], p[1], p[2], p[3]]))
            .count()
    };
    let [shut, going, stuck, open] = [CLOSED, GOING, STUCK, WIDE_OPEN].map(sky);
    assert_eq!(shut, 0);
    assert!(
        going > 2000 && stuck > going && open > stuck + 5000,
        "{going}, {stuck}, {open}"
    );
    // Open, it is still a zip in cloth: under two thirds of the picture is sky.
    assert!(open < 181 * 362 * 2 / 3, "{open}");
}

#[test]
fn it_fills_any_shape_and_runs_along_the_long_side() {
    for (w, h) in SHAPES {
        for t in [CLOSED, GOING, STUCK, WIDE_OPEN] {
            let f = render_sized(KIND, t, WHITE, w, h);
            assert_eq!((f.width, f.height), (w, h));
            assert!(f.rgba.chunks_exact(4).all(|p| p[3] == 255), "{w}x{h}");
            assert!(f.rgba.chunks_exact(4).any(|p| p[0] > 100), "{w}x{h}");
        }
        let f = render_sized(KIND, STUCK, WHITE, w, h);
        let (w, h) = (i64::from(w), i64::from(h));
        let (behind, ahead) = if w > h {
            (f.pixel(1, h / 2), f.pixel(w - 2, h / 2))
        } else {
            (f.pixel(w / 2, 1), f.pixel(w / 2, h - 2))
        };
        assert!(is_sky(behind), "{w}x{h}: {behind:?}");
        assert!(!is_sky(ahead), "{w}x{h}: {ahead:?}");
    }
}

#[test]
fn it_is_never_white_and_most_of_it_is_far_from_bright() {
    for (w, h) in SHAPES {
        for inside in [0.0, 0.25, 0.5] {
            for t in [CLOSED, STUCK, WIDE_OPEN] {
                let f = dialled(t, inside, (w, h), BEAT_HIT);
                let most = f
                    .rgba
                    .chunks_exact(4)
                    .map(|p| p[0].max(p[1]).max(p[2]))
                    .max();
                assert!(most.unwrap() < 240, "{w}x{h} at {t} s: {most:?}");
                // Never the three together either, which would be white if dimmer.
                let palest = f
                    .rgba
                    .chunks_exact(4)
                    .map(|p| p[0].min(p[1]).min(p[2]))
                    .max();
                assert!(palest.unwrap() < 170, "{w}x{h} at {t} s: {palest:?}");
            }
        }
    }
}

#[test]
fn the_dial_goes_from_sky_through_gold_to_clear() {
    let size = (181, 362);
    let middle = |inside: f32| dialled(WIDE_OPEN, inside, size, AudioPulse::QUIET).pixel(90, 60);
    let (sky, gold, clear) = (middle(0.0), middle(0.5), middle(1.0));
    assert!(is_sky(sky) && sky[3] == 255, "{sky:?}");
    assert!(
        gold[0] > gold[1] && gold[1] > gold[2] + 60 && gold[3] == 255,
        "{gold:?}"
    );
    assert_eq!(clear, [0; 4]);
    let thinning = middle(0.75)[3];
    assert!((120..=136).contains(&thinning), "{thinning}");
    // The cloth stays: clear only what the zip opens, and nothing while it is shut.
    let open = dialled(WIDE_OPEN, 1.0, size, AudioPulse::QUIET);
    let sky = dialled(WIDE_OPEN, 0.0, size, AudioPulse::QUIET);
    assert_eq!(open.pixel(3, 60), sky.pixel(3, 60));
    assert_eq!(open.pixel(3, 60)[3], 255);
    assert_eq!(
        dialled(CLOSED, 1.0, size, AudioPulse::QUIET),
        dialled(CLOSED, 0.0, size, AudioPulse::QUIET)
    );
}

#[test]
fn the_tint_is_the_cloths_and_the_sky_stays_blue() {
    let denim = lumap_core::looks::for_kind(KIND).unwrap().color;
    let f = render_sized(KIND, WIDE_OPEN, denim, 181, 362);
    let (cloth, sky) = (f.pixel(16, 200), f.pixel(90, 60));
    assert!(cloth[2] > cloth[0] + 40, "denim: {cloth:?}");
    assert_eq!(
        sky,
        render_sized(KIND, WIDE_OPEN, WHITE, 181, 362).pixel(90, 60)
    );
}

#[test]
fn the_same_moment_is_the_same_picture_and_a_beat_only_swells_it() {
    let still = render_sized(KIND, STUCK, WHITE, 96, 96);
    assert_eq!(still, render_sized(KIND, STUCK, WHITE, 96, 96));
    let lifted = render_live(KIND, STUCK, WHITE, 96, 96, BEAT_HIT);
    assert_eq!(lifted, render_live(KIND, STUCK, WHITE, 96, 96, BEAT_HIT));
    assert_ne!(still, lifted);
    for (a, b) in still.rgba.iter().zip(&lifted.rgba) {
        assert!(b >= a && b - a < 16, "{a} to {b}");
    }
}

/// How much light each pixel of a picture gives over a wall lit `beneath` (0 black, 1 white), 0 to
/// 1 (WCAG's relative luminance).
fn light(f: &Frame, beneath: f64) -> Vec<f64> {
    let part = |v: u8, alpha: f64| {
        let v = f64::from(v) / 255.0 * alpha + beneath * (1.0 - alpha);
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    f.rgba
        .chunks_exact(4)
        .map(|p| {
            let alpha = f64::from(p[3]) / 255.0;
            0.2126 * part(p[0], alpha) + 0.7152 * part(p[1], alpha) + 0.0722 * part(p[2], alpha)
        })
        .collect()
}

/// Pictures a second the brightenings are counted at.
const RATE: usize = 60;

/// The most times any one pixel brightens by a tenth of full light or more within a second.
fn most_rises(frames: &[Vec<f64>]) -> usize {
    let mut worst = 0;
    for i in 0..frames[0].len() {
        let (mut low, mut high, mut up) = (frames[0][i], frames[0][i], false);
        let mut at: Vec<usize> = Vec::new();
        for (n, frame) in frames.iter().enumerate() {
            let v = frame[i];
            if up {
                high = high.max(v);
                if high - v >= 0.1 {
                    (up, low) = (false, v);
                }
            } else {
                low = low.min(v);
                if v - low >= 0.1 {
                    (up, high) = (true, v);
                    at.push(n);
                }
            }
        }
        for from in &at {
            let within = at.iter().filter(|n| (*from..from + RATE).contains(n));
            worst = worst.max(within.count());
        }
    }
    worst
}

/// The pulse of a song with a beat every third of a second, `real` seconds in.
fn beating(real: f64) -> AudioPulse {
    AudioPulse {
        beat_hit: (-(real % (1.0 / 3.0)) / 0.15).exp() as f32,
        ..BEAT_HIT
    }
}

#[test]
fn no_place_brightens_more_than_twice_a_second_at_any_speed() {
    // It can count: up and down four times in eight pictures.
    let blink: Vec<Vec<f64>> = (0..8).map(|i| vec![f64::from(i % 2)]).collect();
    assert_eq!(most_rises(&blink), 4);
    // Nothing holds this look: it runs as fast as it is set, and 10 is the fastest there is.
    assert_eq!(KIND.safe_speed(50.0), 10.0);
    for size in [(48, 48), (36, 72), (120, 20)] {
        for (speed, inside, beneath) in [(5.0, 0.0, 0.0), (10.0, 0.5, 0.0), (-10.0, 1.0, 1.0)] {
            let pictures = (1.5 * ROUND / f64::abs(speed) * RATE as f64) as usize;
            let lit: Vec<Vec<f64>> = (0..pictures)
                .map(|i| {
                    let real = i as f64 / RATE as f64;
                    let f = dialled(real * speed, inside, size, beating(real));
                    light(&f, beneath)
                })
                .collect();
            let n = most_rises(&lit);
            assert!((1..=2).contains(&n), "{n} on {size:?} at speed {speed}");
        }
    }
}

#[test]
fn a_song_asked_to_run_it_far_too_fast_does_not() {
    // A quarter of a beat a round, over OSC, on a fast song.
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE)
        .with_audio_reactive(true)
        .with_beats_per_cycle(Some(0.25));
    g.size = (48, 48);
    let lit: Vec<Vec<f64>> = (0..RATE * 4)
        .map(|i| {
            let real = i as f64 / RATE as f64;
            g.set_song_place(Some(SongPlace {
                beats: real * 3.0,
                bpm: 180.0,
            }));
            g.set_audio_pulse(beating(real));
            light(&g.frame(real).unwrap(), 0.0)
        })
        .collect();
    let n = most_rises(&lit);
    assert!((1..=2).contains(&n), "{n}");
}

#[test]
fn dragging_the_dial_from_end_to_end_is_no_flash() {
    // Minutes into the show, over a black wall, from sky to clear in twenty steps in a second
    // and back in the next, wherever in its round the zip is.
    for start in 0..8 {
        let from = 10.0 * ROUND + f64::from(start) * ROUND / 8.0;
        let lit: Vec<Vec<f64>> = (0..RATE * 2)
            .map(|i| {
                let real = i as f64 / RATE as f64;
                let dial = if real < 1.0 { real } else { 2.0 - real };
                let dial = ((dial * 20.0).floor() / 20.0) as f32;
                let f = dialled(from + real, dial, (40, 64), AudioPulse::QUIET);
                light(&f, 0.0)
            })
            .collect();
        let n = most_rises(&lit);
        assert!(n <= 2, "{n} from {from} s");
        // No step of the drag cuts the picture as a whole.
        for pair in lit.windows(2) {
            let mean = |f: &[f64]| f.iter().sum::<f64>() / f.len() as f64;
            let step = (mean(&pair[1]) - mean(&pair[0])).abs();
            assert!(step < 0.05, "{step} from {from} s");
        }
    }
}
