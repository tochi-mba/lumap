//! Tests of the paper door ([`super`]): the rule of its shadows, the cat's walk, and that it is
//! safe to stand in front of.

use super::super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::{AudioPulse, FrameSource};
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];
const KIND: GeneratorKind = GeneratorKind::PaperDoor;
/// A wide wall, a tall door, a square, and a tile smaller than any in the Library.
const SIZES: [(u32, u32); 4] = [(341, 192), (120, 266), (192, 192), (24, 24)];

/// The cat standing in front of the lamp, `depth` from the paper.
fn standing(depth: f64) -> Cat {
    Cat {
        along: 0.0,
        way: 1.0,
        depth,
        look: 0.0,
    }
}

/// The largest part of any pixel, whichever colour.
fn brightest(f: &Frame) -> u8 {
    f.rgba
        .chunks_exact(4)
        .map(|p| p[0].max(p[1]).max(p[2]))
        .max()
        .unwrap()
}

/// How much of a picture has a red for which `is` holds.
fn share(f: &Frame, is: impl Fn(u8) -> bool) -> f64 {
    let n = f.rgba.chunks_exact(4).filter(|p| is(p[0])).count();
    n as f64 / f64::from(f.width * f.height)
}

#[test]
fn the_paper_is_lit_well_under_white_in_a_black_lattice_at_any_shape() {
    for (w, h) in SIZES {
        for t in [0.0, 3.0, 7.9, 20.0, 41.0] {
            let f = render_sized(KIND, t, WHITE, w, h);
            assert_eq!((f.width, f.height), (w, h));
            let most = brightest(&f);
            assert!((90..=160).contains(&most), "{most} at {w}x{h}, {t} s");
            let lit = share(&f, |r| r > 60);
            assert!(lit > 0.3, "{lit} is lit at {w}x{h}, {t} s");
            let wood = share(&f, |r| r == 0);
            assert!(wood > 0.03, "{wood} is black at {w}x{h}, {t} s");
            // The frame's outermost pixels are wood all round.
            let (w, h) = (i64::from(w), i64::from(h));
            assert!((0..w).all(|x| f.pixel(x, 0)[0] == 0 && f.pixel(x, h - 1)[0] == 0));
            assert!((0..h).all(|y| f.pixel(0, y)[0] == 0 && f.pixel(w - 1, y)[0] == 0));
        }
    }
}

#[test]
fn the_same_moment_is_the_same_picture_whatever_was_drawn_between() {
    let first = render_sized(KIND, 5.0, WHITE, 90, 160);
    // More sizes than are kept, so the paper is worked out again.
    for side in 30..32 + KEPT_SIZES as u32 {
        let _ = render_sized(KIND, 1.0, WHITE, side, side);
    }
    assert_eq!(render_sized(KIND, 5.0, WHITE, 90, 160), first);
}

#[test]
fn a_cat_near_the_paper_is_small_and_sharp_and_one_near_the_lamp_large_and_soft() {
    let c = Canvas::new(256, 256);
    // Down the middle of the picture, through the cat's back: how many pixels the shadow takes
    // to go from nothing to full, and how much of the picture it covers.
    let look = |depth: f64| {
        let shadow = standing(depth).shadow(&c);
        let down: Vec<f64> = (0..256).map(|y| shadow[y * 256 + 128]).collect();
        let full = down.iter().position(|v| *v >= 0.95).unwrap();
        let edge = down[..full].iter().filter(|v| **v > 0.05).count();
        (edge, shadow.iter().sum::<f64>())
    };
    let (sharp, small) = look(NEAR);
    let (soft, large) = look(FAR);
    assert!(sharp <= 3, "{sharp} pixels of edge near the paper");
    assert!(soft >= 8, "{soft} pixels of edge near the lamp");
    assert!(large > 2.0 * small, "{large} against {small}");
}

#[test]
fn a_planted_paw_stays_where_it_is_until_it_lifts() {
    // Three visits, looked at sixty times a second, on a picture 256 pixels wide.
    let (step, wide) = (1.0 / 60.0, 256.0);
    let (mut lifts, mut under) = (0, 0.0);
    for i in 0..(3.0 * every(1.0) / step) as u32 {
        let t = f64::from(i) * step;
        let (Some(now), Some(next)) = (visit(t, 1.0), visit(t + step, 1.0)) else {
            continue;
        };
        let went = next.along - now.along;
        assert!(
            (0.0..=WALK * step + 1e-9).contains(&went),
            "{went} at {t} s"
        );
        let mut down = 0;
        for foot in FEET {
            let ((x0, up0), (x1, up1)) = (now.paw(foot), next.paw(foot));
            if up0 == 0.0 && up1 == 0.0 {
                let slid = (x1 - x0).abs() * now.grown() * wide;
                assert!(slid < 1.0, "{slid} pixels at {t} s");
                under += went;
                down += 1;
            } else if up0 == 0.0 {
                lifts += 1;
            }
            assert!(x1 >= x0 - 1e-9, "a paw never goes back at {t} s");
        }
        assert!(down >= 2, "{down} paws down at {t} s");
    }
    assert!(lifts >= 12, "it lifted a paw {lifts} times");
    assert!(under > 3.0, "it walked {under} over paws that were down");
}

#[test]
fn it_stops_with_every_paw_down_and_looks_at_you() {
    let cat = visit(9.5, 1.0).unwrap();
    assert!(cat.along.abs() < 1e-9, "in the middle: {}", cat.along);
    assert_eq!(cat.look, 1.0);
    assert!(FEET.iter().all(|f| cat.paw(*f).1 < 1e-6));
    assert_eq!(visit(2.0, 1.0).unwrap().look, 0.0, "not as it walks");
}

#[test]
fn it_comes_in_and_leaves_out_of_sight() {
    let step = 1.0 / 60.0;
    for (w, h) in [(96, 96), (192, 48), (48, 96)] {
        let c = Canvas::new(w, h);
        let mut edges = 0;
        for i in 0..(6.0 * every(c.ax) / step) as u32 {
            let t = f64::from(i) * step;
            let there = match (visit(t, c.ax), visit(t + step, c.ax)) {
                (Some(last), None) => last,
                (None, Some(first)) => first,
                _ => continue,
            };
            edges += 1;
            let shadow = there.shadow(&c);
            assert!(shadow.iter().all(|v| *v == 0.0), "{w}x{h} at {t} s");
        }
        // Six visits, the first of them begun at the first moment.
        assert_eq!(edges, 11, "{w}x{h}");
        for slot in 1..6 {
            let seam = f64::from(slot) * every(c.ax);
            assert_eq!(visit(seam - 1e-6, c.ax), None, "nobody at {seam} s");
        }
    }
}

#[test]
fn music_and_its_beat_change_nothing() {
    let pulse = |bass: f32, beat_hit: f32| AudioPulse {
        env: 0.6,
        bass,
        beat_phase: 0.0,
        beat_hit,
    };
    let at = |p: AudioPulse| render_live(KIND, 7.9, WHITE, 256, 256, p);
    let still = render_sized(KIND, 7.9, WHITE, 256, 256);
    for (bass, beat_hit) in [(0.02, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)] {
        assert_eq!(at(pulse(bass, beat_hit)), still, "{bass}, {beat_hit}");
    }
}

/// The most times in any one second a pixel gets brighter by `least` of full light, its light
/// given picture by picture.
fn rises(lit: &[f32], rate: usize, least: f32) -> usize {
    let (mut low, mut high, mut up) = (lit[0], lit[0], false);
    let mut starts = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        if up {
            high = high.max(v);
            if high - v >= least {
                (up, low) = (false, v);
            }
        } else {
            low = low.min(v);
            if v - low >= least {
                (up, high) = (true, v);
                starts.push(i);
            }
        }
    }
    let in_a_second = |i: &usize| starts.iter().filter(|s| (*i..i + rate).contains(s)).count();
    starts.iter().map(in_a_second).max().unwrap_or(0)
}

#[test]
fn nowhere_does_it_brighten_more_than_twice_a_second_at_any_speed() {
    // As fast as any speed may be set, forwards and backwards, counting a tenth of full light;
    // then near the speed it comes with, counting half of that. To loud notes with silence
    // between them.
    for (speed, side, rate, seconds, least) in [
        (10.0, 96_u32, 60_usize, 7, 0.1),
        (-10.0, 96, 60, 7, 0.1),
        (1.5, 64, 30, 40, 0.05),
    ] {
        assert_eq!(KIND.safe_speed(speed), speed, "it is not held back");
        let mut g = GeneratorSource::new(KIND, speed, WHITE).with_audio_reactive(true);
        g.size = (side, side);
        let mut lit = vec![Vec::new(); (side * side) as usize];
        for i in 0..seconds * rate {
            let beat = (i as f32 * 5.0 / rate as f32).fract();
            g.set_audio_pulse(if beat < 0.5 {
                AudioPulse {
                    env: 1.0,
                    bass: 1.0,
                    beat_phase: beat,
                    beat_hit: 1.0 - beat,
                }
            } else {
                AudioPulse::QUIET
            });
            let f = g.frame(i as f64 / rate as f64).unwrap();
            for (place, p) in lit.iter_mut().zip(f.rgba.chunks_exact(4)) {
                place.push((f32::from(p[0]) / 255.0).powf(2.2));
            }
        }
        let worst = lit.iter().map(|l| rises(l, rate, least)).max().unwrap();
        assert!((1..=2).contains(&worst), "{worst} a second at {speed}");
    }
}

#[test]
fn its_legs_are_seen_but_take_less_than_a_tenth_of_full_light() {
    // Two whole steps, near the paper, where its shadow is darkest.
    let c = Canvas::new(128, 128);
    let mut darkest = 0.0_f64;
    for i in 0..104 {
        let cat = Cat {
            along: 0.005 * f64::from(i) - 0.26,
            ..standing(NEAR)
        };
        // The rows under its belly: its legs and nothing else.
        let shadow = cat.shadow(&c);
        let low = shadow[109 * 128..].iter().copied().fold(0.0, f64::max);
        darkest = darkest.max(low * cat.dark());
    }
    let light = |v: f64| v.powf(2.2);
    let taken = light(PAPER) - light(PAPER * (1.0 - darkest));
    assert!((0.04..0.08).contains(&taken), "{taken} of full light");
}

#[test]
fn its_tail_only_ever_goes_forward_and_stays_under_the_gap_between_its_ears() {
    let tip = |along: f64| {
        let cat = Cat {
            along,
            ..standing(NEAR)
        };
        let end = cat.tail()[5];
        (along + end.b.0, end.b.1 + end.rb)
    };
    for i in 0..200 {
        let along = 0.01 * f64::from(i) - 1.0;
        let ((now, high), (next, _)) = (tip(along), tip(along + 0.01));
        assert!(next > now, "it went back at {along}");
        // The head is round, and the ears part above it.
        assert!(high < 0.285 + 0.048, "{high} at {along}");
    }
}
