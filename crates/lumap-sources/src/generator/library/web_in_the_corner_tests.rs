//! Tests of *Web in the corner* ([`super`]).

use super::*;
use crate::generator::{render_live, render_sized, GeneratorSource, GENERATOR_SIZE};
use crate::FrameSource;
use lumap_core::project::GeneratorKind;

const WHITE: [f32; 4] = [1.0; 4];
const KIND: GeneratorKind = GeneratorKind::WebInTheCorner;
/// A beat of loud music.
const BEAT: AudioPulse = AudioPulse {
    env: 1.0,
    bass: 1.0,
    beat_phase: 0.0,
    beat_hit: 1.0,
};

fn at(t: f64) -> Frame {
    render_sized(KIND, t, WHITE, 256, 256)
}

/// The look with its dial and an hour, square.
fn told(t: f64, dial: Option<f32>, hour: Option<ShowHour>) -> Frame {
    let c = Canvas::new(256, 256);
    draw(t, c, WHITE, AudioPulse::QUIET, dial, hour)
}

fn sum(f: &Frame) -> u64 {
    f.rgba.chunks_exact(4).map(|p| u64::from(p[0])).sum()
}

fn brightest(f: &Frame) -> u8 {
    f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap()
}

fn black_share(f: &Frame) -> f64 {
    let black = f.rgba.chunks_exact(4).filter(|p| p[0] == 0).count();
    black as f64 / f64::from(f.width * f.height)
}

/// How much light a grey pixel gives, 0 to 1 (as `flash_tests` counts it).
fn light(p: u8) -> f64 {
    let c = f64::from(p) / 255.0;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// How long the spinning takes, until the spider is back in its corner.
fn spinning() -> f64 {
    steps().iter().map(|s| s.takes).sum()
}

#[test]
fn it_draws_on_any_shape_mostly_black_and_never_near_white() {
    let dawn = ShowHour::UNTOLD.with_seconds(5.5 * 3600.0);
    for (w, h) in [(256, 256), (341, 192), (160, 400)] {
        // Ten seconds, a minute, done, and done with dew on it.
        for (t, hour) in [
            (10.0, None),
            (60.0, None),
            (150.0, None),
            (150.0, Some(dawn)),
        ] {
            let c = Canvas::new(w, h);
            let f = draw(t, c, WHITE, BEAT, None, hour);
            assert_eq!((f.width, f.height), (w, h));
            assert!(f.is_consistent());
            assert!(black_share(&f) > 0.8, "{} at {t} s", black_share(&f));
            assert!(brightest(&f) > 130, "threads at {t} s on {w}x{h}");
            assert!(brightest(&f) <= 205, "{} at {t} s", brightest(&f));
        }
    }
    for (w, h) in [(2, 2), (3, 40), (40, 3)] {
        assert!(render_sized(KIND, 150.0, WHITE, w, h).is_consistent());
    }
}

#[test]
fn the_same_time_draws_the_same_picture_and_the_web_grows() {
    assert_eq!(at(60.0), at(60.0));
    let grown: Vec<u64> = [10.0, 60.0, 130.0].map(at).iter().map(sum).collect();
    assert!(grown[0] < grown[1] && grown[1] < grown[2], "{grown:?}");
    assert!((110.0..130.0).contains(&spinning()), "about two minutes");
    assert_eq!(web_at(130.0).threads.len(), 2 + SPOKES + TURNS);
}

#[test]
fn threads_go_from_edge_to_edge_and_never_ahead_of_the_spider() {
    // The anchors and every turn start on one edge and end on the other.
    let done = web_at(spinning() + 1.0);
    for (n, thread) in done.threads.iter().enumerate() {
        if (2..2 + SPOKES).contains(&n) {
            continue;
        }
        let (from, to) = (thread[0], thread[thread.len() - 1]);
        let on_first = |p: Point| p.1.abs() < 1e-9 && p.0 > 0.05;
        let on_second = |p: Point| p.0.abs() < 1e-9 && p.1 > 0.05;
        assert!(
            (on_first(from) && on_second(to)) || (on_second(from) && on_first(to)),
            "thread {n} from {from:?} to {to:?}"
        );
    }
    // Whenever there is more thread than a moment ago, it ends where the spider is, or no
    // further behind than the spider has walked since.
    let spun = |web: &Web| -> f64 { web.threads.iter().map(|t| length(t)).sum() };
    let mut before = web_at(0.0);
    let mut grew = 0;
    for i in 1..=(spinning() * 10.0) as u32 {
        let now = web_at(f64::from(i) / 10.0);
        assert!(spun(&now) >= spun(&before) - 1e-9, "no thread is lost");
        if spun(&now) > spun(&before) + 1e-9 {
            grew += 1;
            let end = *now.threads.last().unwrap().last().unwrap();
            let walked = now.walked - before.walked;
            assert!(apart(end, now.spider) <= walked + 1e-9, "at step {i}");
        }
        before = now;
    }
    assert!(grew > 900, "{grew}");
}

#[test]
fn a_place_ahead_of_the_spider_is_black_until_it_has_been_there() {
    // Half way along the first anchor thread; the fourth spoke's place on it comes later.
    let ahead = rung(3, ANCHORS[0]);
    let pixel = |p: f64| (p * SIZE * 256.0) as i64;
    let place = |t: f64| at(t).pixel(pixel(ahead.0), pixel(ahead.1))[0];
    assert_eq!(place(4.0), 0);
    assert!(place(12.0) > 60, "{}", place(12.0));
}

#[test]
fn it_fades_after_ten_minutes_and_the_next_corner_gets_one() {
    let left: Vec<u8> = [599.0, 602.0, 604.0, 608.0]
        .map(at)
        .iter()
        .map(brightest)
        .collect();
    assert!(left[0] > left[1] && left[1] > left[2], "{left:?}");
    assert_eq!(left[3], 0, "gone before the next begins");
    for (corner, (right, bottom)) in [
        (0.0, (false, false)),
        (1.0, (true, false)),
        (2.0, (true, true)),
        (3.0, (false, true)),
        (4.0, (false, false)),
    ] {
        let f = at(corner * CYCLE + 60.0);
        let mut lit = 0;
        for y in 0..256_i64 {
            for x in 0..256_i64 {
                if f.pixel(x, y)[0] > 0 {
                    lit += 1;
                    let (x, y) = (
                        if right { 255 - x } else { x },
                        if bottom { 255 - y } else { y },
                    );
                    assert!(x < 140 && y < 140, "corner {corner}: {x},{y}");
                }
            }
        }
        assert!(lit > 300, "corner {corner}: {lit}");
    }
}

#[test]
fn finished_it_sways_and_the_spider_comes_out_to_look() {
    assert_ne!(at(150.0), at(153.0));
    let done = spinning();
    assert!(apart(web_at(done + 10.0).spider, REST) < 1e-9);
    assert!(apart(web_at(done + 28.0).spider, MIDDLE) < 1e-9);
    assert!(apart(web_at(done + 38.0).spider, REST) < 1e-9);
}

#[test]
fn the_dial_swaps_the_spider_for_a_bead_of_light() {
    // Half way along a turn, clear of the corner.
    const AT: f64 = 102.0;
    let spider = told(AT, None, None);
    assert_eq!(spider, at(AT), "the spider is the default");
    assert_eq!(told(AT, Some(0.0), None), spider);
    let bead = told(AT, Some(1.0), None);
    assert_ne!(bead, spider);
    // The way a show sets it.
    let mut shown = GeneratorSource::new(KIND, 1.0, WHITE).with_dial(Some(1.0), 0);
    assert_eq!(*shown.frame(AT).unwrap(), bead);
    assert!(brightest(&bead) > brightest(&spider), "a light, not a body");
    // The legs are what reaches furthest from the body: with the bead that ring is empty.
    let web = web_at(AT);
    let ring = |f: &Frame| {
        let c = Canvas::new(256, 256);
        let mut lit = 0;
        let middle = (web.spider.0 * SIZE, web.spider.1 * SIZE);
        c.around(middle, (LEG, LEG), |i, dx, dy| {
            let off = dx.hypot(dy);
            // Nor a thread: those are twice as bright.
            let p = f.rgba[4 * i];
            if (0.026..LEG).contains(&off) && (70..90).contains(&p) {
                lit += 1;
            }
        });
        lit
    };
    assert!(ring(&spider) > ring(&bead) + 5);
}

#[test]
fn dew_gathers_before_sunrise_and_only_then() {
    // UNTOLD's sun rises at six.
    let hour = |h: f64| Some(ShowHour::UNTOLD.with_seconds(h * 3600.0));
    let plain = told(150.0, None, None);
    assert!(sum(&told(150.0, None, hour(5.5))) > sum(&plain));
    for h in [0.0, 12.0, 20.0] {
        assert_eq!(told(150.0, None, hour(h)), plain, "at {h} o'clock");
    }
    assert!(dew_at(hour(4.5)) > 0.0 && dew_at(hour(4.5)) < dew_at(hour(5.5)));
    // The way a show tells it, with the dial left alone and set.
    for dial in [None, Some(1.0)] {
        let mut shown = GeneratorSource::new(KIND, 1.0, WHITE).with_dial(dial, 0);
        shown.set_hour(hour(5.5));
        assert_eq!(*shown.frame(150.0).unwrap(), told(150.0, dial, hour(5.5)));
    }
}

#[test]
fn the_music_changes_nothing_since_a_beat_would_be_a_step() {
    for t in [60.0, 150.0] {
        assert_eq!(render_live(KIND, t, WHITE, 256, 256, BEAT), at(t));
    }
}

#[test]
fn no_pixel_brightens_more_than_three_times_a_second_at_the_fastest_speed() {
    /// The fastest a look runs, and pictures a second, as `flash_tests` looks at them.
    const SPEED: f64 = 10.0;
    const RATE: usize = 30;
    // As big as a show draws it: the smaller the picture, the fewer pixels the breeze moves a
    // thread by.
    const SIDE: u32 = GENERATOR_SIZE;
    assert_eq!(f64::from(KIND.safe_speed(1000.0)), SPEED);
    let lights: Vec<f64> = (0..=u8::MAX).map(light).collect();
    let dawn = ShowHour::UNTOLD.with_seconds(5.5 * 3600.0);
    // The anchors and spokes, the longest turns and the way home, and the finished web swaying
    // while the spider comes out and goes back: dry, and with dew on it.
    for (from, until, hour) in [
        (0.0, 58.0, None),
        (98.0, 124.0, None),
        (138.0, 162.0, None),
        (138.0, 162.0, Some(dawn)),
    ] {
        let n = (SIDE * SIDE) as usize;
        let (mut low, mut high) = (vec![1.0_f64; n], vec![0.0_f64; n]);
        let mut up = vec![true; n];
        let mut rises: Vec<Vec<usize>> = vec![Vec::new(); n];
        let pictures = ((until - from) / SPEED * RATE as f64) as usize;
        for picture in 0..pictures {
            let t = from + picture as f64 * SPEED / RATE as f64;
            let f = told(t, None, hour);
            assert_eq!((f.width, f.height), (SIDE, SIDE));
            for (i, p) in f.rgba.chunks_exact(4).enumerate() {
                let v = lights[usize::from(p[0])];
                if picture == 0 {
                    (low[i], high[i], up[i]) = (v, v, false);
                } else if up[i] {
                    high[i] = high[i].max(v);
                    if high[i] - v >= 0.1 {
                        (up[i], low[i]) = (false, v);
                    }
                } else {
                    low[i] = low[i].min(v);
                    if v - low[i] >= 0.1 {
                        (up[i], high[i]) = (true, v);
                        rises[i].push(picture);
                    }
                }
            }
        }
        assert!(rises.iter().any(|r| !r.is_empty()), "something moved");
        for (i, r) in rises.iter().enumerate() {
            for (k, start) in r.iter().enumerate() {
                let in_a_second = r[k..].iter().filter(|p| **p < start + RATE).count();
                assert!(
                    in_a_second <= 3,
                    "pixel {i} rises {in_a_second} times in a second from picture {start}, {from} s on"
                );
            }
        }
    }
}
