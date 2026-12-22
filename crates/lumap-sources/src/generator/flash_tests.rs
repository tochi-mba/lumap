//! No generator passes three flashes a second, whatever speed it is set to: measured on the
//! pictures it draws, the way the rule for photosensitive epilepsy counts them. A flash is a
//! place's light going up and down again (or down and up) by a tenth of full light or more
//! while its darker side is under four fifths, and it counts when a quarter of the picture
//! does it.

use super::{native_size, render_sized, GeneratorSource};
use crate::{AudioPulse, Frame, FrameSource, SongPlace};
use lumap_core::project::{GeneratorKind, PHOTOSAFE_FLASHES_PER_SECOND};

const WHITE: [f32; 4] = [1.0; 4];
/// Pictures a second, and how many seconds are looked at.
const RATE: usize = 30;
const SECONDS: usize = 3;
/// Places across and down the picture, and points looked at across each.
const PLACES: usize = 8;
const POINTS: usize = 4;

/// How much light a pixel gives, 0 to 1 (WCAG's relative luminance).
fn light(p: [u8; 4]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
}

/// How much light each place of a picture gives, row by row.
fn places(f: &Frame) -> Vec<f64> {
    let across = PLACES * POINTS;
    let mut lit = vec![0.0; PLACES * PLACES];
    for y in 0..across {
        for x in 0..across {
            let at = |i: usize, size: u32| (i * size as usize / across) as i64;
            let p = f.pixel(at(x, f.width), at(y, f.height));
            lit[y / POINTS * PLACES + x / POINTS] += light(p) / (POINTS * POINTS) as f64;
        }
    }
    lit
}

/// The most flashes a place has in any one second, its light given picture by picture.
fn worst_second(lit: &[f64]) -> usize {
    let (mut low, mut high) = (lit[0], lit[0]);
    let mut rising = None;
    let mut turns = Vec::new();
    for (i, &v) in lit.iter().enumerate() {
        (low, high) = (low.min(v), high.max(v));
        if rising != Some(true) && v - low >= 0.1 && low < 0.8 {
            (rising, high) = (Some(true), v);
            turns.push(i);
        } else if rising != Some(false) && high - v >= 0.1 && v < 0.8 {
            (rising, low) = (Some(false), v);
            turns.push(i);
        }
        // What the next turn is measured from is the last peak or the last dip.
        match rising {
            Some(true) => low = v,
            Some(false) => high = v,
            None => {}
        }
    }
    let in_a_second = |i: &usize| turns.iter().filter(|t| (*i..i + RATE).contains(t)).count();
    turns.iter().map(in_a_second).max().unwrap_or(0) / 2
}

/// The most flashes a quarter of the picture has in any one second, over the pictures `draw`
/// gives for each time in seconds.
fn flashes(mut draw: impl FnMut(f64) -> Vec<f64>) -> usize {
    let mut lit = vec![Vec::new(); PLACES * PLACES];
    for i in 0..RATE * SECONDS {
        for (place, v) in lit.iter_mut().zip(draw(i as f64 / RATE as f64)) {
            place.push(v);
        }
    }
    let mut worst: Vec<usize> = lit.iter().map(|l| worst_second(l)).collect();
    worst.sort_unstable_by_key(|n| std::cmp::Reverse(*n));
    worst[worst.len() / 4]
}

/// A generator as the show runs it, drawn small: an eighth of its own size, so 32 by 32 for a
/// square one. A tall scene fills its picture that way. In a square one it would have soft
/// sides, and what flashes in it would take up less of the picture than it does on a door.
fn small(kind: GeneratorKind, speed: f32) -> GeneratorSource {
    let mut g = GeneratorSource::new(kind, speed, WHITE);
    let (w, h) = native_size(kind);
    g.size = (w / 8, h / 8);
    g
}

#[test]
fn no_generator_flashes_more_than_three_times_a_second_at_any_speed() {
    let limit = PHOTOSAFE_FLASHES_PER_SECOND as usize;
    let mut over = Vec::new();
    for kind in GeneratorKind::ALL {
        let mut g = small(kind, 10.0);
        let n = flashes(|t| places(&g.frame(t).unwrap()));
        if n > limit {
            over.push((kind, n));
        }
    }
    assert!(over.is_empty(), "flashes a second at speed 10: {over:?}");
}

#[test]
fn drawn_as_fast_as_they_are_set_these_would_flash_too_often() {
    // What the limit is for, and proof that the count above sees a flash.
    for kind in [
        GeneratorKind::Strobe,
        GeneratorKind::Disco,
        GeneratorKind::InfiniteTunnel,
        GeneratorKind::Waterfall,
        GeneratorKind::Fire,
        GeneratorKind::Scan,
        GeneratorKind::Wireframe,
    ] {
        let n = flashes(|t| places(&render_sized(kind, t * 8.0, WHITE, 32, 32)));
        assert!(n > 3, "{kind:?} flashes {n} times a second at speed 8");
        assert!(kind.flashes_per_second(8.0).unwrap() > 3.0, "{kind:?}");
    }
}

#[test]
fn a_speed_or_a_pattern_changed_while_it_runs_is_held_too() {
    let mut g = small(GeneratorKind::Disco, 1.0);
    g.configure(4.0, WHITE);
    g.frame(0.0).unwrap();
    // Two seconds at the fastest it may go: three seconds of the floor.
    let held = f64::from(GeneratorKind::Disco.fastest_safe_speed()) * 2.0;
    assert_eq!(
        *g.frame(2.0).unwrap(),
        render_sized(GeneratorKind::Disco, held, WHITE, 32, 32)
    );
    // Still set to 4, a pattern that does not flash runs at 4, and the floor is held again.
    let mut g = small(GeneratorKind::Stars, 4.0);
    assert_eq!(
        *g.frame(2.0).unwrap(),
        render_sized(GeneratorKind::Stars, 8.0, WHITE, 32, 32)
    );
    let mut floor = lumap_core::looks::defaults_for(GeneratorKind::Disco);
    if let lumap_core::project::SourceKind::Generator { speed, color, .. } = &mut floor {
        (*speed, *color) = (4.0, WHITE);
    }
    FrameSource::configure(&mut g, &floor);
    g.size = (32, 32);
    assert_eq!(
        *g.frame(4.0).unwrap(),
        render_sized(GeneratorKind::Disco, 8.0 + held, WHITE, 32, 32)
    );
}

#[test]
fn the_music_adds_no_flash_to_a_floor_that_flashes_by_itself() {
    let between = AudioPulse {
        env: 0.8,
        bass: 0.6,
        beat_phase: 0.5,
        beat_hit: 0.0,
    };
    let peak = |f: &Frame| f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap();
    for (kind, least) in [(GeneratorKind::Disco, 242), (GeneratorKind::Outline, 170)] {
        let mut g = small(kind, 1.0).with_audio_reactive(true);
        g.set_audio_pulse(between);
        let dipped = peak(&g.frame(0.0).unwrap());
        assert!(
            (least..=least + 12).contains(&dipped),
            "{kind:?}: {dipped} of 255 between beats"
        );
    }
}

#[test]
fn a_scanner_asked_for_a_sweep_a_beat_still_keeps_under_three_a_second() {
    let mut g = small(GeneratorKind::Scan, 1.0).with_beats_per_cycle(Some(1.0));
    let n = flashes(|t| {
        g.set_song_place(Some(SongPlace {
            beats: t * 170.0 / 60.0,
            bpm: 170.0,
        }));
        places(&g.frame(t).unwrap())
    });
    assert!(n <= 3, "{n} flashes a second");
}
