//! Eyes in the dark: every eye is whole and round on any shape, a pair comes and goes gently
//! and never to the same spot, and nothing in it flashes or is white.

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::FrameSource;
use lumap_core::project::GeneratorKind;

const KIND: GeneratorKind = GeneratorKind::EyesInTheDark;
const WHITE: [f32; 4] = [1.0; 4];
/// A door (1:2), a square panel and a long shelf (4:1), as the show draws them.
const SHAPES: [(u32, u32); 3] = [(181, 362), (256, 256), (512, 128)];
/// Music at its loudest, between beats.
const LOUD: AudioPulse = AudioPulse {
    env: 1.0,
    bass: 1.0,
    beat_phase: 0.5,
    beat_hit: 0.0,
};
/// Pictures a second in the counts of rises.
const RATE: usize = 60;

/// How much light a pixel gives, 0 to 1 (WCAG's relative luminance).
fn light(p: &[u8]) -> f64 {
    let part = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
}

/// Counts, for every pixel, its rises of a tenth of full light or more, picture by picture.
struct Rises {
    low: Vec<f64>,
    high: Vec<f64>,
    rising: Vec<bool>,
    when: Vec<Vec<usize>>,
}

impl Rises {
    fn new(pixels: usize) -> Self {
        Self {
            low: vec![1.0; pixels],
            high: vec![0.0; pixels],
            rising: vec![false; pixels],
            when: vec![Vec::new(); pixels],
        }
    }

    fn see(&mut self, picture: usize, f: &Frame) {
        for (i, p) in f.rgba.chunks_exact(4).enumerate() {
            let v = light(p);
            if self.rising[i] {
                self.high[i] = self.high[i].max(v);
                if self.high[i] - v >= 0.1 {
                    (self.rising[i], self.low[i]) = (false, v);
                }
            } else {
                self.low[i] = self.low[i].min(v);
                if v - self.low[i] >= 0.1 {
                    (self.rising[i], self.high[i]) = (true, v);
                    self.when[i].push(picture);
                }
            }
        }
    }

    /// The most rises any one pixel has in any one second.
    fn worst(&self) -> usize {
        let in_a_second = |when: &Vec<usize>| {
            when.iter()
                .map(|from| {
                    when.iter()
                        .filter(|t| (*from..from + RATE).contains(t))
                        .count()
                })
                .max()
                .unwrap_or(0)
        };
        self.when.iter().map(in_a_second).max().unwrap_or(0)
    }
}

#[test]
fn every_eye_is_whole_and_clear_of_its_neighbours_on_any_shape() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let mut most = 0;
        for i in 0..200 {
            let there = pairs(f64::from(i) * 1.7, &c);
            most = most.max(there.len());
            assert!(there.len() >= 2, "somebody is always there: {w}x{h}");
            for (n, p) in there.iter().enumerate() {
                let (half, tall) = ((SET_APART + 1.0) * p.r, p.r);
                assert!(
                    p.at.0.abs() + half <= 0.5 * c.ax - 0.06 + 1e-9
                        && p.at.1.abs() + tall <= 0.5 * c.ay - 0.06 + 1e-9,
                    "cut by the edge of {w}x{h}"
                );
                for q in &there[n + 1..] {
                    let apart = (p.at.0 - q.at.0).abs() >= half + (SET_APART + 1.0) * q.r
                        || (p.at.1 - q.at.1).abs() >= tall + q.r;
                    assert!(apart, "two pairs lie over each other on {w}x{h}");
                }
            }
        }
        // A door and a shelf get more eyes, not longer ones.
        let room = places(c.ax) * places(c.ay);
        assert!(most <= room && 2 * most >= room, "{most} of {room}");
    }
}

#[test]
fn an_owls_eye_is_as_wide_as_it_is_tall_on_a_door_a_square_and_a_shelf() {
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        let owl = Pair {
            sort: &SORTS[1],
            at: (0.0, 0.0),
            r: 0.12,
            open: 1.0,
            aside: 0.0,
        };
        let mut dots = c.dots();
        eye(&mut dots, &c, &owl, 1.0);
        let (mut left, mut right, mut top, mut bottom) = (w, 0, h, 0);
        for y in 0..h {
            for x in 0..w {
                if dots[(y * w + x) as usize][0] > 0.25 {
                    (left, right) = (left.min(x), right.max(x));
                    (top, bottom) = (top.min(y), bottom.max(y));
                }
            }
        }
        let shape = f64::from(right - left + 1) / f64::from(bottom - top + 1);
        assert!((0.95..=1.15).contains(&shape), "{shape:.2} on {w}x{h}");
        let across = f64::from(right - left + 1) * c.px;
        assert!((across - 0.24).abs() < 0.03, "{across:.3} on {w}x{h}");
    }
}

#[test]
fn a_pair_comes_and_goes_gently_blinks_once_and_looks_both_ways() {
    let every = 1.0 / 60.0;
    let steps = (ROUND / every) as usize;
    let mut shut = 0;
    let mut was = lids(0.0);
    assert!(was < 1e-9, "it comes with its eyes closed");
    for i in 1..=steps {
        let s = i as f64 * every;
        let open = lids(s);
        if !(16.9..18.0).contains(&s) {
            assert!((open - was).abs() < 0.03, "a lid snaps at {s:.2} s");
        }
        if s > 2.0 && s < 34.0 && open < 0.5 && was >= 0.5 {
            shut += 1;
        }
        if s >= STAYS {
            assert!(open < 1e-9, "gone, so the next may come elsewhere");
        }
        was = open;
    }
    assert_eq!(shut, 1, "one blink");
    assert!(gaze(5.0) > 0.99 && gaze(25.0) < -0.99);
    for ahead in [0.0, 3.0, 14.0, 17.4, 20.0, 33.0] {
        assert!(gaze(ahead).abs() < 1e-9, "it looks ahead at {ahead} s");
    }
    // Seen in the picture: the white of nothing, the dark of a pupil in the middle of an open
    // eye, and the colour back in the middle when it looks aside.
    let c = Canvas::new(256, 256);
    let middle = |aside: f64| {
        let cat = Pair {
            sort: &SORTS[0],
            at: (0.0, 0.0),
            r: 0.1,
            open: 1.0,
            aside,
        };
        let mut dots = c.dots();
        eye(&mut dots, &c, &cat, 1.0);
        let x = ((0.5 + SET_APART * 0.1) * 256.0) as usize;
        dots[128 * 256 + x][1]
    };
    assert!(middle(0.0) < 0.1 && middle(SORTS[0].glance) > 0.7);
}

#[test]
fn nobody_opens_their_eyes_in_the_same_spot_twice_running() {
    let c = Canvas::new(256, 256);
    // Two seconds after a pair came to the first place, three times running.
    let first = |round: f64| pairs(round * ROUND + 2.0, &c)[0].at;
    let (a, b, d) = (first(0.0), first(1.0), first(2.0));
    let far = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).hypot(p.1 - q.1);
    assert!(far(a, b) > 0.005 && far(b, d) > 0.005, "{a:?} {b:?} {d:?}");
}

#[test]
fn no_point_of_it_brightens_more_than_twice_a_second_at_any_speed_or_to_any_music() {
    for (w, h) in [(64, 64), (48, 96), (160, 40)] {
        for speed in [10.0, -10.0, 4.0] {
            let mut g = GeneratorSource::new(KIND, speed, WHITE).with_audio_reactive(true);
            g.size = (w, h);
            let mut rises = Rises::new((w * h) as usize);
            // Eight seconds: more than a whole round at the fastest.
            for i in 0..RATE * 8 {
                // Music that is there on one picture and gone on the next.
                g.set_audio_pulse(if i % 2 == 0 { LOUD } else { AudioPulse::QUIET });
                rises.see(i, &g.frame(i as f64 / RATE as f64).unwrap());
            }
            let n = rises.worst();
            assert!(n >= 1, "the count sees an eye open");
            assert!(n <= 2, "{n} rises a second at {speed} on {w}x{h}");
        }
    }
}

#[test]
fn dragging_the_speed_from_end_to_end_is_no_flash() {
    let mut g = GeneratorSource::new(KIND, -10.0, WHITE);
    g.size = (64, 64);
    let mut rises = Rises::new(64 * 64);
    // A still second, twenty steps from one end to the other in the next, and a still one.
    for i in 0..RATE * 3 {
        if (RATE..2 * RATE).contains(&i) && i % 3 == 0 {
            let step = ((i - RATE) / 3) as f32;
            g.configure(-10.0 + 20.0 * step / 19.0, WHITE);
        }
        rises.see(i, &g.frame(60.0 + i as f64 / RATE as f64).unwrap());
    }
    let n = rises.worst();
    assert!((1..=3).contains(&n), "{n} rises in a second");
}

#[test]
fn it_is_eyes_on_black_and_nothing_in_it_is_white() {
    for (w, h) in SHAPES {
        for t in [0.0, 5.2, 30.0, 71.3] {
            let f = render_sized(KIND, t, WHITE, w, h);
            let of = |part: fn(&[u8]) -> bool| {
                let n = f.rgba.chunks_exact(4).filter(|p| part(p)).count();
                n as f64 / f64::from(w * h)
            };
            assert!(of(|p| p[..3] == [0, 0, 0]) > 0.5, "{w}x{h} at {t} s");
            assert!(of(|p| p[0].max(p[1]) > 100) > 0.002, "{w}x{h} at {t} s");
            let blazing = of(|p| p[0].min(p[1]).min(p[2]) > 235);
            assert!(blazing <= 0.0, "{w}x{h} at {t} s");
            let pale = of(|p| p[0].min(p[1]).min(p[2]) > 150);
            assert!(pale < 0.005, "only the glints are pale: {pale} at {t} s");
        }
    }
}

#[test]
fn music_only_ever_dims_it_and_a_beat_is_its_own_light() {
    let still = render_sized(KIND, 5.2, WHITE, 128, 128);
    let beat = AudioPulse {
        beat_phase: 0.0,
        beat_hit: 1.0,
        ..LOUD
    };
    assert_eq!(render_live(KIND, 5.2, WHITE, 128, 128, beat), still);
    let between = render_live(KIND, 5.2, WHITE, 128, 128, LOUD);
    assert_ne!(between, still);
    for (a, b) in still.rgba.chunks_exact(4).zip(between.rgba.chunks_exact(4)) {
        assert!((0..3).all(|i| b[i] <= a[i]), "{a:?} {b:?}");
        assert!(light(a) - light(b) < 0.095, "{a:?} {b:?}");
    }
}
