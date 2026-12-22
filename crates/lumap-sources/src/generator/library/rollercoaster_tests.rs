//! Tests of the rollercoaster ([`super`]), on where its train is and on the pictures it draws.

use super::super::super::{render_live, render_sized, size_for, GeneratorSource};
use super::*;
use crate::{FrameSource, SongPlace};
use lumap_core::looks::{defaults_for, for_kind};
use lumap_core::project::SourceKind;

const KIND: GeneratorKind = GeneratorKind::Rollercoaster;
const WHITE: [f32; 4] = [1.0; 4];
/// A square, a door, a wall, a shelf and a post, as a show draws them.
const SHAPES: [(u32, u32); 5] = [(256, 256), (181, 362), (341, 192), (512, 128), (128, 512)];
/// The music at its loudest, on a beat.
const LOUD: AudioPulse = AudioPulse {
    env: 1.0,
    bass: 1.0,
    beat_phase: 0.0,
    beat_hit: 1.0,
};

/// How fast the front of the train goes at time `t`, in short sides a second.
fn speed(track: &Track, t: f64) -> f64 {
    let far = (track.front(t + 0.02) - track.front(t - 0.02)).rem_euclid(track.rail.lap());
    far / 0.04
}

#[test]
fn the_train_hangs_at_the_top_corner_and_is_fastest_at_the_bottom_right() {
    for (w, h) in SHAPES {
        let track = Track::new(&Canvas::new(w, h));
        let rail = track.rail;
        let fastest = (5..1195)
            .map(|i| f64::from(i) / 100.0)
            .max_by(|a, b| speed(&track, *a).total_cmp(&speed(&track, *b)))
            .unwrap();
        // Its middle, that is: it is all down, and has only just come round the corner.
        let middle = track.front(fastest) - 0.5 * USUAL as f64 * PITCH;
        let ((x, y), _) = rail.at(middle, 0.0);
        assert!(
            x > 0.0 && y > 0.0,
            "{w}x{h}: fastest at {x}, {y}, {fastest} s"
        );
        // The front goes over the corner two thirds through the lap, slower than it crept along
        // the top, and falls many times as fast.
        let gone_over = track.front(DROP) - rail.drop();
        assert!(gone_over.abs() < 0.05, "{w}x{h}: {gone_over} past it");
        let creeping = speed(&track, track.time_at(0.5 * (rail.top() + rail.right())));
        let hanging = speed(&track, DROP - 0.05);
        assert!(hanging < 0.75 * creeping, "{w}x{h}: {hanging}, {creeping}");
        assert!(speed(&track, fastest) > 4.0 * hanging, "{w}x{h}");
    }
}

#[test]
fn the_train_never_goes_backwards_and_its_lap_closes() {
    for (w, h) in SHAPES {
        let track = Track::new(&Canvas::new(w, h));
        assert_eq!(track.when.len(), PIECES + 1);
        assert!(track.when.windows(2).all(|pair| pair[1] > pair[0]));
        assert!((track.when[PIECES] - LAP).abs() < 1e-6, "{w}x{h}");
        // Two laps and a bit, from before the start of the show.
        let mut gone = 0.0;
        for i in -60..1500 {
            let step = track.front(f64::from(i + 1) / 60.0) - track.front(f64::from(i) / 60.0);
            let step = step.rem_euclid(track.rail.lap());
            assert!(step > 0.0 && step < 0.06, "{w}x{h}: {step} at {i}");
            gone += step;
        }
        assert!(gone > 2.0 * track.rail.lap(), "{w}x{h}: {gone}");
        // It starts at the bottom of the climb.
        let ((x, y), way) = track.rail.at(track.front(0.0), 0.0);
        assert!(x < 0.0 && y > 0.0 && way == (-1.0, 0.0), "{x}, {y}");
    }
}

#[test]
fn a_place_on_the_track_is_found_again_from_its_point() {
    let rail = Rail::on(&Canvas::new(341, 192));
    for i in 0..400 {
        let along = f64::from(i) / 400.0 * rail.lap();
        for out in [-0.02, 0.0, 0.1] {
            let ((x, y), _) = rail.at(along, out);
            let (found, off) = rail.near(x, y).unwrap();
            let apart = (found - along + 0.5).rem_euclid(rail.lap()) - 0.5;
            assert!(apart.abs() < 1e-9, "{along}: {found}");
            assert!((off - out).abs() < 1e-9, "{along}: {off} out, not {out}");
        }
    }
    assert_eq!(rail.near(0.0, 0.0), None);
}

/// The pixel of `f` at a point from the picture's middle, in the square measure.
fn pixel_at(f: &Frame, (x, y): (f64, f64)) -> [u8; 4] {
    let c = Canvas::new(f.width, f.height);
    let across = (x / c.ax + 0.5) * f64::from(f.width);
    let down = (y / c.ay + 0.5) * f64::from(f.height);
    f.pixel(across.floor() as i64, down.floor() as i64)
}

/// `ink` in bytes.
fn bytes(ink: [f64; 3]) -> [u8; 3] {
    ink.map(|v| (v * 255.0).round() as u8)
}

#[test]
fn a_render_shows_it_hanging_at_the_top_corner_with_its_arms_up() {
    for (w, h) in SHAPES {
        let track = Track::new(&Canvas::new(w, h));
        let f = render_sized(KIND, DROP, WHITE, w, h);
        let front = track.front(DROP);
        for k in 0..USUAL {
            let middle = front - k as f64 * PITCH - 0.5 * CAR;
            let (at, _) = track.rail.at(middle, 0.5 * (FLOOR + ROOF));
            let drawn = pixel_at(&f, at);
            for (part, ink) in drawn.iter().zip(bytes(CARS[k % CARS.len()])) {
                assert!(part.abs_diff(ink) <= 1, "{w}x{h}, car {k}: {drawn:?}");
            }
        }
        // The first car is at the top right, and its rider's hands are up; at the bottom of
        // the climb nobody's are.
        let middle = front - 0.5 * CAR;
        let ((x, y), _) = track.rail.at(middle, 0.0);
        assert!(x > 0.0 && y < 0.0, "{x}, {y}");
        assert!(track.rail.arms(middle) > 0.8, "{w}x{h}");
        let lit = |f: &Frame, middle: f64| {
            (0..30).any(|i| {
                let along = middle + (f64::from(i) / 30.0 - 0.5) * CAR;
                pixel_at(f, track.rail.at(along, ARMS - 0.008).0)[0] > 40
            })
        };
        assert!(lit(&f, middle), "{w}x{h}: no hands");
        let start = render_sized(KIND, 0.0, WHITE, w, h);
        assert!(!lit(&start, track.front(0.0) - 2.0 * PITCH - 0.5 * CAR));
    }
}

#[test]
fn the_hat_comes_off_floats_down_and_is_caught() {
    for (w, h) in SHAPES {
        let track = Track::new(&Canvas::new(w, h));
        let (off, caught) = track.hat_flies();
        assert!(off > 5.0 && off < DROP && caught > LAP && caught < LAP + 4.0);
        // No jump where it leaves the head, where it is caught, or anywhere between.
        for i in 0..2160 {
            let t = f64::from(i) / 60.0;
            let ((x0, y0), _) = track.hat(t);
            let ((x1, y1), _) = track.hat(t + 1.0 / 60.0);
            let far = (x1 - x0).hypot(y1 - y0);
            assert!(far < 0.08, "{w}x{h}: {far} at {t} s");
        }
        // Half way it is in the open, below the track and on nobody's head.
        let half = 0.5 * (off + caught);
        let ((x, y), _) = track.hat(half);
        let (rail, down) = (track.rail, 0.03);
        assert!(x.abs() < rail.a + ROUND - down && y.abs() < rail.b + ROUND - down);
        let f = render_sized(KIND, half, WHITE, w, h);
        assert!(pixel_at(&f, (x, y))[2] > 100, "{w}x{h}");
        // A lap later it is on the head again, and the same place is black.
        let later = render_sized(KIND, half + LAP, WHITE, w, h);
        assert_eq!(pixel_at(&later, (x, y)), [0, 0, 0, 255], "{w}x{h}");
    }
}

#[test]
fn a_round_of_three_laps_comes_back_to_the_picture_it_started_with() {
    for t in [0.0, 3.3, 9.1, 11.99] {
        let a = render_sized(KIND, t, WHITE, 128, 128);
        let b = render_sized(KIND, t + HAT_LAPS * LAP, WHITE, 128, 128);
        let apart = a.rgba.iter().zip(&b.rgba).map(|(p, q)| p.abs_diff(*q));
        assert!(apart.max() <= Some(1), "{t} s and a round later");
    }
}

#[test]
fn it_draws_at_every_shape_mostly_black_and_never_white() {
    for (w, h) in SHAPES {
        for t in [0.0, 4.0, 8.0, 10.5] {
            for pulse in [AudioPulse::QUIET, LOUD] {
                let f = draw(t, Canvas::new(w, h), WHITE, pulse, Some(1.0));
                assert_eq!((f.width, f.height), (w, h));
                let share = |is: fn(&[u8]) -> bool| {
                    f.rgba.chunks_exact(4).filter(|p| is(p)).count() as f64 / f64::from(w * h)
                };
                let black = share(|p| p[..3] == [0, 0, 0]);
                assert!(black > 0.7, "{black} black on {w}x{h} at {t} s");
                assert!(share(|p| p[0] > 150) > 0.002, "{w}x{h} at {t} s");
                // Everything is a colour: no pixel is near white, whatever the music does.
                assert_eq!(share(|p| p[..3].iter().all(|v| *v > 100)), 0.0);
                assert_eq!(share(|p| p[..3].iter().any(|v| *v > 235)), 0.0);
            }
        }
    }
    // As small as a picture gets it still draws.
    assert_eq!(render_sized(KIND, 1.0, WHITE, 2, 2).width, 2);
    assert_eq!(size_for(KIND, Some(4.0)), (512, 128));
}

#[test]
fn the_same_moment_and_music_draw_the_same_picture() {
    for pulse in [AudioPulse::QUIET, LOUD] {
        let first = render_live(KIND, 8.4, WHITE, 96, 64, pulse);
        // Other sizes push this one's track out of what is kept.
        for side in 30..36 {
            render_live(KIND, 8.4, WHITE, side, side, pulse);
        }
        assert_eq!(first, render_live(KIND, 8.4, WHITE, 96, 64, pulse));
    }
}

#[test]
fn the_dial_couples_one_to_eight_cars_and_moves_none() {
    let dial = KIND.dial().unwrap();
    assert_eq!(dial.label, "Cars (1 to 8)");
    assert_eq!((dial.value(None), dial.value(Some(1.0))), (5.0, 8.0));
    let drawn = |cars: usize| {
        let at = Some(dial.at(cars as f64));
        draw(4.0, Canvas::new(256, 256), WHITE, AudioPulse::QUIET, at)
    };
    assert_eq!(drawn(USUAL), render_sized(KIND, 4.0, WHITE, 256, 256));
    let track = Track::new(&Canvas::new(256, 256));
    for cars in 1..=MOST {
        let f = drawn(cars);
        for k in 0..MOST {
            let middle = track.front(4.0) - k as f64 * PITCH - 0.5 * CAR;
            let (at, _) = track.rail.at(middle, 0.5 * (FLOOR + ROOF));
            let lit = pixel_at(&f, at)[..3] != [0, 0, 0];
            assert_eq!(lit, k < cars, "car {k} of {cars}");
        }
    }
}

/// How much light one part of a colour gives, 0 to 1, before it is weighed (WCAG).
fn linear(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

const WEIGHTS: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// The most light a place can gain going from `from` to `to`, whatever the tint leaves of each
/// part: what the parts that lose light take away is not counted.
fn gain(from: [f64; 3], to: [f64; 3]) -> f64 {
    (0..3)
        .map(|i| WEIGHTS[i] * (linear(to[i]) - linear(from[i])).max(0.0))
        .sum()
}

#[test]
fn no_colour_follows_another_with_a_tenth_of_full_light_more() {
    for car in CARS {
        assert!(car.iter().zip(GAP).all(|(c, g)| *c >= g), "{car:?}");
        let more = gain(GAP, car);
        assert!((0.05..0.08).contains(&more), "{car:?}: {more}");
        // Nor over black, so that coupling a car on or off is none either.
        let more = gain([0.0; 3], car);
        assert!((0.09..0.1).contains(&more), "{car:?} over black: {more}");
    }
    let brightest = std::array::from_fn(|i| RIDER[i].max(HAT[i]));
    let more = gain([0.0; 3], brightest);
    assert!(more < 0.1, "the riders and the hat: {more}");
    let more = gain(WARM, WARM.map(|v| v * (1.0 + SWELL)));
    assert!(more < 0.1, "the bulbs, music coming on at once: {more}");
}

/// Counts, for the pictures `draw` gives at 60 a second for `seconds`, how often a pixel gets
/// brighter by `by` of full light (a tenth counts towards a flash): how often in all, the most of any one pixel, and how many
/// are the fourth of their pixel within one second.
fn rises(seconds: i64, by: f64, mut draw: impl FnMut(f64) -> Frame) -> (usize, usize, usize) {
    const RATE: i64 = 60;
    let light: [f64; 256] = std::array::from_fn(|i| linear(i as f64 / 255.0));
    let given = |p: &[u8]| -> f64 { (0..3).map(|i| WEIGHTS[i] * light[usize::from(p[i])]).sum() };
    // For each pixel: what it is measured from, whether it is up, its last three rises and how
    // many it has had.
    let mut seen: Vec<(f64, bool, [i64; 3], usize)> = Vec::new();
    let (mut all, mut crowded) = (0, 0);
    for i in 0..seconds * RATE {
        let f = draw(i as f64 / RATE as f64);
        seen.resize(f.rgba.len() / 4, (1.0, true, [-RATE; 3], 0));
        for (p, (mark, up, last, own)) in f.rgba.chunks_exact(4).zip(&mut seen) {
            let v = given(p);
            if *up {
                *mark = mark.max(v);
                if *mark - v >= by {
                    (*mark, *up) = (v, false);
                }
            } else {
                *mark = mark.min(v);
                if v - *mark >= by {
                    (*mark, *up) = (v, true);
                    all += 1;
                    *own += 1;
                    crowded += usize::from(i - last[2] < RATE);
                    *last = [i, last[0], last[1]];
                }
            }
        }
    }
    let most = seen.iter().map(|s| s.3).max().unwrap_or(0);
    (all, most, crowded)
}

#[test]
fn a_whole_train_going_by_lights_a_place_up_once() {
    // One lap, a little short of coming round, with one car and with all eight. A car is under
    // a tenth of full light, so the count is of less than that: enough to see each go by, and
    // more than there is between a car and a gap.
    for dial in [0.0, 1.0] {
        let (all, most, _) = rises(11, 0.08, |t| {
            draw(t, Canvas::new(64, 64), WHITE, AudioPulse::QUIET, Some(dial))
        });
        assert!(all > 200, "the count sees the train go by: {all}");
        assert_eq!(most, 1, "with the dial at {dial}");
    }
}

#[test]
fn as_fast_as_it_goes_with_music_and_its_dial_dragged_it_never_flashes() {
    // Minutes into a show at speed 10: a car more or less twenty times a second, one to eight
    // and back over and over, with loud music coming and going twelve times a second.
    let start = 107.0;
    let told = |cars: usize| {
        let mut kind = defaults_for(KIND);
        let SourceKind::Generator {
            speed,
            audio_reactive,
            dial,
            ..
        } = &mut kind
        else {
            panic!("a generator");
        };
        let at = KIND.dial().unwrap().at(cars as f64);
        (*speed, *audio_reactive, *dial) = (10.0, true, Some(at));
        kind
    };
    let dragged = |by: f64| {
        let mut g = GeneratorSource::new(KIND, 10.0, WHITE);
        g.size = (96, 96);
        g.frame(start).unwrap();
        rises(4, by, |t| {
            let step = (t * 20.0) as usize % 14;
            FrameSource::configure(&mut g, &told(1 + step.min(14 - step)));
            let loud = ((t * 24.0) as u32).is_multiple_of(2);
            g.set_audio_pulse(if loud { LOUD } else { AudioPulse::QUIET });
            (*g.frame(start + t).unwrap()).clone()
        })
    };
    // Counting less than a tenth sees the cars come and go; counting a tenth, no place has
    // more than the one where the hat floats across a car.
    let (all, _, crowded) = dragged(0.08);
    assert!(all > 1000 && crowded > 0, "{all} seen, {crowded} crowded");
    let (all, most, _) = dragged(0.1);
    assert!(most <= 1 && all < 100, "{all}, {most} in one place");
}

#[test]
fn started_again_over_and_over_it_never_flashes() {
    // Pressed five times a second at speed 10, with all eight cars: a fifth of a second is
    // two of the climb, and each press puts the train back at the bottom.
    let press = |t: f64| (t % 0.2) * 10.0;
    let shown = |t| {
        draw(
            press(t),
            Canvas::new(96, 96),
            WHITE,
            AudioPulse::QUIET,
            Some(1.0),
        )
    };
    let (seen, _, _) = rises(2, 0.08, shown);
    assert!(seen > 1000, "the count sees it go back: {seen}");
    assert_eq!(rises(2, 0.1, shown).0, 0);
}

#[test]
fn the_bulbs_glow_with_the_bass_and_a_beat_alone_does_nothing() {
    // The middle of a bulb on the bottom, where no train is as it hangs at the top.
    let track = Track::new(&Canvas::new(256, 256));
    let bulb = track
        .spots
        .iter()
        .find(|s| s.lamp >= 1.0 && f64::from(s.along) > track.rail.bottom())
        .unwrap()
        .at as usize;
    let red = |pulse| render_live(KIND, DROP, WHITE, 256, 256, pulse).rgba[bulb * 4];
    let quiet = red(AudioPulse::QUIET);
    assert!(red(LOUD) > quiet + 10, "{} and {quiet}", red(LOUD));
    let beat = AudioPulse {
        beat_hit: 1.0,
        ..AudioPulse::QUIET
    };
    assert_eq!(red(beat), quiet);
}

#[test]
fn held_on_a_song_a_lap_is_whole_bars_and_the_drop_lands_on_a_first_beat() {
    let (seconds, beats) = KIND.cycle().unwrap();
    assert_eq!(seconds, LAP);
    assert_eq!(beats % 4.0, 0.0);
    let on = beats * DROP / LAP;
    assert_eq!(on % 4.0, 0.0, "the first beat of a bar");
    // A fast song: the lap is shorter, and the drop still falls there.
    let mut g = GeneratorSource::new(KIND, 1.0, WHITE).with_beats_per_cycle(Some(beats));
    g.set_song_place(Some(SongPlace {
        beats: on,
        bpm: 150.0,
    }));
    assert_eq!(
        *g.frame(3.0).unwrap(),
        render_sized(KIND, DROP, WHITE, 256, 256)
    );
}

#[test]
fn it_has_a_beginning_and_comes_still_without_music() {
    assert!(KIND.has_beginning());
    assert!(!KIND.dial_sets_its_length() && !KIND.knows_the_hour());
    assert!(!for_kind(KIND).unwrap().audio_reactive);
}
