//! What the looks for the big days promise: they fill any shape and end in black, move without
//! a jump, answer their dial, the music and the call for their big moment, and are drawn the
//! same whatever was drawn before.

use super::super::canvas::Canvas;
use super::super::GeneratorSource;
use super::{draws, render, size_for, Told};
use crate::{AudioPulse, Frame, FrameSource};
use lumap_core::project::{GeneratorKind, LookTuning, SourceKind};

const WHITE: [f32; 4] = [1.0; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
/// A tall door, a wide wall, a shelf and a mug, small enough to draw quickly.
const SHAPES: [(u32, u32); 4] = [(96, 216), (192, 108), (288, 72), (128, 128)];

fn looks() -> Vec<GeneratorKind> {
    GeneratorKind::ALL
        .into_iter()
        .filter(|k| draws(*k))
        .collect()
}

fn at(kind: GeneratorKind, t: f64, (w, h): (u32, u32), told: Told) -> Frame {
    heard(kind, t, (w, h), told, AudioPulse::QUIET)
}

fn heard(kind: GeneratorKind, t: f64, (w, h): (u32, u32), told: Told, pulse: AudioPulse) -> Frame {
    render(kind, t, Canvas::new(w, h), WHITE, pulse, told).unwrap()
}

/// How far apart two pictures are: the mean change of a part of a pixel, in 8-bit steps.
fn apart(a: &Frame, b: &Frame) -> f64 {
    let sum: u64 = a
        .rgba
        .iter()
        .zip(&b.rgba)
        .map(|(p, q)| u64::from(p.abs_diff(*q)))
        .sum();
    sum as f64 / (a.rgba.len() as f64 * 0.75)
}

fn dial(at: f32) -> Told {
    Told {
        dial: Some(at),
        ..Told::default()
    }
}

fn moment(at: f64) -> Told {
    Told {
        moment: Some(at),
        ..Told::default()
    }
}

#[test]
fn every_look_fills_every_shape_and_ends_in_black_so_the_light_has_no_box() {
    assert_eq!(looks().len(), 3);
    for kind in looks() {
        for (w, h) in SHAPES {
            for told in [Told::default(), dial(0.0), dial(1.0), moment(3.0)] {
                let f = at(kind, 3.0, (w, h), told);
                assert_eq!((f.width, f.height), (w, h));
                let (r, b) = (i64::from(w) - 1, i64::from(h) - 1);
                let rim = (0..=r)
                    .flat_map(|x| [(x, 0), (x, b)])
                    .chain((0..=b).flat_map(|y| [(0, y), (r, y)]));
                for (x, y) in rim {
                    assert_eq!(f.pixel(x, y), BLACK, "{kind:?} {w}x{h} at {x},{y}");
                }
                // Something to see in each third of it, along its longer side.
                let long = w.max(h) as usize;
                let mut lit = [0_usize; 3];
                for (i, p) in f.rgba.chunks_exact(4).enumerate() {
                    let (x, y) = (i % w as usize, i / w as usize);
                    let along = if w >= h { x } else { y };
                    lit[along * 3 / long] += usize::from(p[..3].iter().any(|c| *c > 60));
                }
                for (third, n) in lit.into_iter().enumerate() {
                    assert!(
                        n * 100 > (w * h) as usize / 3,
                        "{kind:?} {w}x{h} {told:?}: {n} lit pixels in third {third}"
                    );
                }
            }
        }
    }
    for tiny in [(2, 2), (3, 40), (40, 3)] {
        for kind in looks() {
            assert_eq!(at(kind, 1.0, tiny, moment(2.0)).width, tiny.0, "{kind:?}");
        }
    }
}

#[test]
fn nothing_jumps_when_a_pattern_or_a_moment_begins_or_ends() {
    let shape = (128, 128);
    let last = GeneratorKind::MOMENT_SECONDS;
    for kind in looks() {
        let still = |a: &Frame, b: &Frame| apart(a, b);
        // What each does by itself: the lights change their pattern, the sleigh comes, the
        // logs settle. And after a whole evening it moves as it did in the first minute.
        for seam in [
            16.0, 64.0, 123.0, 130.0, 143.0, 150.0, 162.5, 170.0, 20_000.0,
        ] {
            let step = 0.02;
            let around =
                [-1.5, -0.5, 0.5, 1.5].map(|n| at(kind, seam + n * step, shape, Told::default()));
            let across = still(&around[1], &around[2]);
            let beside = still(&around[0], &around[1]).max(still(&around[2], &around[3]));
            assert!(
                across <= 2.5 * beside + 0.6,
                "{kind:?} at {seam} s: {across:.2} across it, {beside:.2} beside it"
            );
        }
        // One asked for starts from the picture there was, and ends in the one there would be.
        let plain = at(kind, 30.0, shape, Told::default());
        for edge in [0.0, last - 0.01] {
            let asked = at(kind, 30.0, shape, moment(edge));
            let d = apart(&plain, &asked);
            assert!(d < 0.8, "{kind:?} {edge} s into its moment: {d:.2}");
        }
        let most = (1..15)
            .map(|i| apart(&plain, &at(kind, 30.0, shape, moment(f64::from(i) * 0.5))))
            .fold(0.0, f64::max);
        assert!(most > 1.0, "{kind:?}: its moment is seen ({most:.2})");
    }
}

#[test]
fn the_dial_and_the_music_change_the_picture_and_silence_leaves_it_alive() {
    let loud = AudioPulse {
        env: 0.8,
        bass: 0.7,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    for kind in looks() {
        let shape = (128, 128);
        let (low, high) = (
            at(kind, 3.0, shape, dial(0.0)),
            at(kind, 3.0, shape, dial(1.0)),
        );
        assert!(apart(&low, &high) > 1.0, "{kind:?}'s dial");
        let quiet = at(kind, 3.0, shape, Told::default());
        let beat = heard(kind, 3.0, shape, Told::default(), loud);
        assert!(apart(&quiet, &beat) > 0.5, "{kind:?} on a beat");
        let later = at(kind, 3.4, shape, Told::default());
        assert!(apart(&quiet, &later) > 0.05, "{kind:?} in silence");
    }
    // Warm lights are warm: none of them is blue.
    let warm = at(GeneratorKind::ChristmasTree, 3.0, (128, 128), dial(0.0));
    let blue = |f: &Frame| {
        let is = |p: &&[u8]| p[2] > 90 && p[2] > p[0].saturating_add(40);
        f.rgba.chunks_exact(4).filter(is).count()
    };
    assert_eq!(blue(&warm), 0);
    let coloured = at(GeneratorKind::ChristmasTree, 3.0, (128, 128), dial(1.0));
    assert!(blue(&coloured) > 5);
}

#[test]
fn the_same_moment_is_the_same_picture_whatever_was_drawn_before() {
    for kind in looks() {
        let first = at(kind, 7.3, (96, 60), dial(0.4));
        for shape in [(60, 96), (96, 60), (80, 80)] {
            at(kind, 1.0, shape, dial(0.9));
        }
        assert_eq!(at(kind, 7.3, (96, 60), dial(0.4)), first, "{kind:?}");
    }
}

#[test]
fn they_are_drawn_sharp_and_a_surface_being_dragged_is_not_worked_out_on_every_frame() {
    let (w, h) = size_for(16.0 / 9.0);
    assert!(
        (940..=990).contains(&w) && (520..=550).contains(&h),
        "{w}x{h}"
    );
    assert_eq!(size_for(1.0), (720, 720));
    assert_eq!(size_for(f64::NAN), (720, 720));
    assert_eq!(size_for(1.0), size_for(1.03), "a small pull keeps the size");
    let mut sizes: Vec<_> = (50..200).map(|i| size_for(f64::from(i) / 100.0)).collect();
    sizes.dedup();
    assert!(
        sizes.len() <= 16,
        "{} sizes from half to twice",
        sizes.len()
    );
    for i in 25..400 {
        let aspect = f64::from(i) / 100.0;
        let (w, h) = size_for(aspect);
        let off = f64::from(w) / f64::from(h) / aspect;
        assert!((0.94..1.06).contains(&off), "{aspect}: {w}x{h}");
    }
}

fn asked(kind: GeneratorKind, moment_token: u32) -> SourceKind {
    let mut look = lumap_core::looks::defaults_for(kind);
    if let SourceKind::Generator { own, .. } = &mut look {
        *own = LookTuning { moment_token };
    }
    look
}

#[test]
fn a_look_asked_for_its_big_moment_does_it_once_from_now() {
    let kind = GeneratorKind::ChristmasTree;
    let shape = (64, 64);
    let mut g = GeneratorSource::new(kind, 1.0, WHITE).with_moment(4);
    g.size = shape;
    // Opened again after four calls it does not do the last one again.
    FrameSource::configure(&mut g, &asked(kind, 4));
    assert_eq!(
        *g.frame(10.0).unwrap(),
        at(kind, 10.0, shape, Told::default())
    );
    FrameSource::configure(&mut g, &asked(kind, 5));
    g.frame(11.0).unwrap();
    assert_eq!(*g.frame(13.0).unwrap(), at(kind, 13.0, shape, moment(2.0)));
    // Asked again while it runs, it goes on with the first.
    FrameSource::configure(&mut g, &asked(kind, 6));
    assert_eq!(*g.frame(14.0).unwrap(), at(kind, 14.0, shape, moment(3.0)));
    assert_eq!(
        *g.frame(19.0).unwrap(),
        at(kind, 19.0, shape, Told::default())
    );
    // Undo brings an older count back: nobody asked.
    FrameSource::configure(&mut g, &asked(kind, 2));
    assert_eq!(
        *g.frame(20.0).unwrap(),
        at(kind, 20.0, shape, Told::default())
    );
    // And after that the next call is heard again.
    FrameSource::configure(&mut g, &asked(kind, 3));
    g.frame(21.0).unwrap();
    assert_eq!(*g.frame(22.0).unwrap(), at(kind, 22.0, shape, moment(1.0)));
}
