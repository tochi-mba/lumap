//! Tests of the sleeping door ([`super`]).

use super::super::super::{render_live, render_sized};
use super::*;

const WHITE: [f32; 4] = [1.0; 4];
const KIND: GeneratorKind = GeneratorKind::SleepingDoor;
/// A door, a shelf, a square and a Library tile.
const SHAPES: [(u32, u32); 4] = [(120, 264), (264, 120), (160, 160), (88, 46)];

/// Music whose last bar was `bass` loud, `phase` of the way through a beat.
fn music(bass: f32, phase: f32) -> AudioPulse {
    AudioPulse {
        env: bass,
        bass,
        beat_phase: phase,
        beat_hit: 1.0,
    }
}

/// How much light each pixel gives, 0 to 1 (WCAG's relative luminance), as `flash_tests.rs`
/// measures it.
fn lights(f: &Frame) -> Vec<f64> {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    f.rgba
        .chunks_exact(4)
        .map(|p| 0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2]))
        .collect()
}

/// How many pixels show an iris: the only thing on the door that is greener than it is red.
fn iris(f: &Frame) -> usize {
    f.rgba.chunks_exact(4).filter(|p| p[1] > p[0]).count()
}

/// The start of the look into the room it takes in its sleep in turn `slot`.
fn peek_at(slot: i64) -> f64 {
    slot as f64 * PEEK_EVERY + PEEK_FROM + hash(slot, 31, 7) * (PEEK_TO - PEEK_FROM)
}

#[test]
fn the_lids_are_shut_in_silence_and_open_at_full_bass() {
    for (w, h) in SHAPES {
        let asleep = render_sized(KIND, 1.0, WHITE, w, h);
        let awake = render_live(KIND, 1.0, WHITE, w, h, music(1.0, 0.0));
        assert_eq!(iris(&asleep), 0, "{w}x{h}");
        let share = iris(&awake) as f64 / f64::from(w * h);
        assert!(share > 0.005, "{share} at {w}x{h}");
    }
    for light in [0.0, 0.5, 1.0] {
        assert_eq!(mood(1.0, AudioPulse::QUIET, light).open, [0.0, 0.0]);
        assert_eq!(mood(1.0, music(1.0, 0.0), light).open, [1.0, 1.0]);
    }
    // Nor does the beat move the face once it is awake: a fast song would make it twitch.
    for phase in [0.25, 0.5, 0.99] {
        let off = AudioPulse {
            beat_hit: 0.0,
            ..music(1.0, phase)
        };
        assert_eq!(mood(1.0, off, 0.5), mood(1.0, music(1.0, 0.0), 0.5));
    }
    // A drum or the beat's hit alone wakes nobody: both jump within one frame.
    let drum = AudioPulse {
        env: 1.0,
        ..music(0.0, 0.0)
    };
    assert_eq!(mood(1.0, drum, 1.0), mood(1.0, AudioPulse::QUIET, 1.0));
}

#[test]
fn one_eye_opens_before_the_other_and_a_light_sleeper_wakes_to_less() {
    let open = |bass: f32, light: f64| mood(1.0, music(bass, 0.0), light).open;
    let [first, second] = open(0.4, 0.5);
    assert!(first > 0.5 && second < 0.1, "{first}, {second}");
    // The louder it has been, the further they are open, and back down the same way.
    let mut last = [0.0, 0.0];
    for i in 0..=100 {
        let now = open(i as f32 / 100.0, 0.5);
        assert!(now[0] >= last[0] && now[1] >= last[1] && now[0] >= now[1]);
        last = now;
    }
    assert_eq!(open(0.3, 0.0), [0.0, 0.0], "a deep sleeper hears nothing");
    assert!(open(0.5, 1.0)[1] > 0.5, "a light one is up");
}

#[test]
fn nothing_on_the_face_steps_from_one_frame_to_the_next() {
    // Sixty frames a second through two peeks in silence, then a song that swells and dies
    // away over a second and a half each way at 120 beats a minute.
    let near = |a: Mood, b: Mood| {
        let far = |a: f64, b: f64| (a - b).abs();
        far(a.open[0], b.open[0]) < 0.09
            && far(a.open[1], b.open[1]) < 0.09
            && far(a.wake, b.wake) < 0.08
            && far(a.nod, b.nod) < 0.08
            && far(a.breath, b.breath) < 0.02
    };
    let mut last = mood(0.0, AudioPulse::QUIET, 1.0);
    for i in 1..(360 * 60) {
        let now = mood(f64::from(i) / 60.0, AudioPulse::QUIET, 1.0);
        assert!(near(last, now), "frame {i}: {last:?} {now:?}");
        last = now;
    }
    let song = |i: u32| {
        let t = f64::from(i) / 60.0;
        let bass = smoothstep(0.0, 1.5, t) * smoothstep(20.0, 18.5, t);
        mood(t, music(bass as f32, (2.0 * t).fract() as f32), 0.5)
    };
    for i in 1..(20 * 60) {
        assert!(near(song(i - 1), song(i)), "frame {i}");
    }
}

#[test]
fn it_half_opens_one_eye_every_few_minutes_and_never_when_it_sleeps_deeply() {
    let mut picked = [false; 2];
    for slot in 0..12 {
        let start = peek_at(slot);
        assert!((PEEK_FROM..=PEEK_TO).contains(&(start - slot as f64 * PEEK_EVERY)));
        // One of these is clear of a blink, which would hide it.
        let most = |light: f64| {
            [3.0, 4.2, 5.0].map(|into| mood(start + into, AudioPulse::QUIET, light).open)
        };
        let widest =
            |eye: usize, light: f64| most(light).iter().map(|open| open[eye]).fold(0.0, f64::max);
        let which = usize::from(widest(1, 0.5) > 0.0);
        picked[which] = true;
        assert_eq!(widest(which, 0.5), 0.5, "turn {slot}: half way");
        assert_eq!(widest(1 - which, 0.5), 0.0, "turn {slot}: one eye");
        assert_eq!(widest(0, 0.0) + widest(1, 0.0), 0.0, "turn {slot}: deep");
        for t in [start - 0.1, start + PEEK_TAKES + 0.1] {
            assert_eq!(mood(t, AudioPulse::QUIET, 1.0).open, [0.0, 0.0]);
        }
    }
    assert_eq!(picked, [true; 2], "either eye, by turns");
    // On the wall, and on a square door with only one eye to open.
    for (w, h) in SHAPES {
        let shown = [3.0, 4.2].map(|into| {
            let t = peek_at(0) + into;
            iris(&render_sized(KIND, t, WHITE, w, h))
        });
        assert!(shown.iter().any(|n| *n > 0), "{w}x{h}");
    }
}

#[test]
fn the_shape_picks_the_face_and_the_face_fits_it() {
    let face = |w, h| Face::on(&Canvas::new(w, h));
    let (door, shelf, square) = (face(120, 264), face(264, 120), face(160, 160));
    assert_eq!((door.eyes.len(), door.snores), (2, false));
    assert_eq!((shelf.eyes.len(), shelf.snores), (2, true));
    assert_eq!((square.eyes.len(), square.snores), (1, false));
    assert!(shelf.mouth > 2.0 * door.mouth && shelf.eyes[1] > 2.0 * door.eyes[1]);
    assert!(square.r > shelf.r && shelf.r > door.r);
    // Eyes at head height: a quarter of the way down.
    assert!((0.2..0.3).contains(&(0.5 + door.eye_y / Canvas::new(120, 264).ay)));
    for (w, h) in [
        (100, 130),
        (100, 400),
        (150, 100),
        (600, 100),
        (149, 100),
        (100, 129),
    ] {
        let (c, f) = (Canvas::new(w, h), face(w, h));
        let brow = f.eye_y - 1.5 * f.r;
        assert!(brow > -0.5 * c.ay, "{w}x{h}: the brow is on it");
        assert!(f.mouth_y + 0.12 < 0.5 * c.ay, "{w}x{h}: so is the mouth");
        for x in &f.eyes {
            assert!(x.abs() + f.r < 0.5 * c.ax, "{w}x{h}: so are the eyes");
        }
    }
}

#[test]
fn it_breathes_every_five_seconds_and_a_wide_one_snores() {
    let at = |t: f64, w, h| render_sized(KIND, t, WHITE, w, h);
    for (w, h) in SHAPES {
        assert_eq!(at(0.0, w, h), at(5.0, w, h), "a breath comes round");
        let (out, full) = (lights(&at(0.0, w, h)), lights(&at(2.5, w, h)));
        let moved = out
            .iter()
            .zip(&full)
            .filter(|(a, b)| (*a - *b).abs() > 0.004);
        let share = moved.count() as f64 / f64::from(w * h);
        assert!(share > 0.1, "{share} at {w}x{h}");
    }
    let shelf = Face::on(&Canvas::new(264, 120));
    let asleep = |t| mouth(0.0, 0.05, &shelf, mood(t, AudioPulse::QUIET, 0.5));
    assert!(
        asleep(2.5) > 0.0 && asleep(0.0) < 0.0,
        "open on a full breath"
    );
    let awake = mouth(0.0, 0.05, &shelf, mood(2.5, music(1.0, 0.0), 0.5));
    assert!(awake < 0.0, "awake it only smiles");
    // At the fastest speed the breath swells twice a second, no more.
    let speed = f64::from(KIND.fastest_safe_speed());
    let breath = |i: u32| mood(f64::from(i) / 240.0 * speed, AudioPulse::QUIET, 0.5).breath;
    let rises = (1..240)
        .filter(|&i| breath(i) > breath(i - 1) && breath(i + 1) <= breath(i))
        .count();
    assert_eq!(rises, 2);
}

#[test]
fn no_pixel_can_flash_whatever_the_music_the_dial_and_the_clock_do() {
    // Every pixel's darkest and brightest over all of these are under a tenth of full light
    // apart, so no two frames, next to each other or not, make a flash.
    let pulses = [
        AudioPulse::QUIET,
        music(0.3, 0.2),
        music(0.45, 0.5),
        music(1.0, 0.0),
        music(1.0, 0.5),
    ];
    let peek = peek_at(0);
    let times = [0.0, 1.3, 2.5, 10.2, 10.4, peek + 1.2, peek + 4.0];
    for (w, h) in SHAPES {
        let c = Canvas::new(w, h);
        for color in [WHITE, [0.3, 1.0, 1.0, 1.0], [1.0, 0.4, 0.2, 1.0]] {
            let n = (w * h) as usize;
            let (mut least, mut most) = (vec![1.0_f64; n], vec![0.0_f64; n]);
            for pulse in pulses {
                for t in times {
                    for dial in [0.0, 0.5, 1.0] {
                        let f = draw(t, c, color, pulse, Some(dial));
                        for (i, v) in lights(&f).into_iter().enumerate() {
                            least[i] = least[i].min(v);
                            most[i] = most[i].max(v);
                        }
                    }
                }
            }
            let widest = least.iter().zip(&most).map(|(a, b)| b - a);
            let widest = widest.fold(0.0, f64::max);
            assert!(widest < 0.097, "{widest} at {w}x{h}, {color:?}");
        }
    }
}

#[test]
fn no_mix_of_its_colours_can_flash_under_any_tint() {
    // Everything drawn is a mix of these six. The light a colour gives curves upwards with its
    // parts, so no mix gives more than the brightest of them; and no part of any is under
    // `DARK`'s, so none gives less than that. Hence for every tint, whatever is drawn where.
    let shaded = WOOD.map(|part| part * (1.0 - DEEPEST));
    let palette = [WOOD, shaded, CREAM, IRIS, BROW];
    for colour in palette {
        assert!(colour.iter().zip(&DARK).all(|(a, b)| a >= b), "{colour:?}");
    }
    // One pixel of a colour, tinted and turned into bytes: every part a byte up when `up`, as
    // far as rounding and the dither can move two pictures of one pixel apart.
    let light = |colour: [f64; 3], tint: [f64; 3], up: u8| {
        let part = |i: usize| (colour[i] * tint[i] * 255.0).floor() as u8 + up;
        lights(&Frame::solid(1, 1, [part(0), part(1), part(2), 255]))[0]
    };
    for i in 0..11 * 11 * 11 {
        let tint = [i % 11, i / 11 % 11, i / 121].map(|n| f64::from(n) / 10.0);
        let least = light(DARK, tint, 0);
        for colour in palette {
            let apart = light(colour, tint, 1) - least;
            assert!(apart < 0.097, "{apart}: {colour:?} under {tint:?}");
        }
    }
}

#[test]
fn it_is_warm_lit_to_its_edges_and_never_near_white() {
    for (w, h) in SHAPES {
        for pulse in [AudioPulse::QUIET, music(1.0, 0.5)] {
            for t in [0.0, 2.5, 76.0] {
                let f = render_live(KIND, t, WHITE, w, h, pulse);
                assert_eq!((f.width, f.height), (w, h));
                assert_eq!(
                    f,
                    render_live(KIND, t, WHITE, w, h, pulse),
                    "the same twice"
                );
                let brightest = f.rgba.chunks_exact(4).flat_map(|p| &p[..3]).max();
                assert!(*brightest.unwrap() < 150, "well under white");
                // Lit evenly to its edges: no black anywhere, and the corners are wood.
                assert!(f.rgba.chunks_exact(4).all(|p| p[0] > 60 && p[0] < 150));
                let (right, foot) = (i64::from(w) - 1, i64::from(h) - 1);
                for (x, y) in [(0, 0), (right, 0), (0, foot), (right, foot)] {
                    let p = f.pixel(x, y);
                    assert!(p[0] > 110 && p[0] > p[1] && p[1] > p[2], "{p:?}");
                }
            }
        }
    }
    // The smallest there is does not trouble it.
    assert_eq!(render_sized(KIND, 1.0, WHITE, 2, 2).rgba.len(), 16);
}

#[test]
fn the_dial_starts_where_the_look_does() {
    let c = Canvas::new(120, 264);
    let song = music(0.35, 0.0);
    let set = |dial| draw(1.0, c, WHITE, song, dial);
    assert_eq!(set(None), set(Some(0.5)));
    assert_ne!(set(None), set(Some(0.0)));
    assert_ne!(set(None), set(Some(1.0)));
    assert_eq!(set(None), render_live(KIND, 1.0, WHITE, 120, 264, song));
}
