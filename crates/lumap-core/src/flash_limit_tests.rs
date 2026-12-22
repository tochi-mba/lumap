//! The limit measured from outside: pictures go in, what would be shown comes out, and a counter
//! of its own (not the limiter's) counts the flashes in every second of it.
use super::*;

/// Runs `picture` (a grey level for each point at a time in seconds) through a limiter at
/// `rate` pictures a second. Gives the light each place shows, picture by picture, and each gain.
fn shown(
    rate: usize,
    seconds: usize,
    white_cap: bool,
    picture: impl Fn(f64, u32, u32) -> u8,
) -> (Vec<Vec<f64>>, Vec<f64>) {
    let mut limiter = FlashLimiter::default();
    let mut places = vec![Vec::new(); 64];
    let mut gains = Vec::new();
    for i in 0..rate * seconds {
        let t = i as f64 / rate as f64;
        let gain = limiter.hold(t, &Look::new(|x, y| [picture(t, x, y); 3]), white_cap);
        gains.push(gain);
        for (n, place) in places.iter_mut().enumerate() {
            let (px, py) = (n as u32 % 8 * 4, n as u32 / 8 * 4);
            // Every test picture is even across a place, so one point is the place.
            let v = f64::from(picture(t, px, py)) / 255.0 * gain;
            place.push(if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            });
        }
    }
    (places, gains)
}

/// The most whole flashes (up and down again, by a tenth) in any window of `rate` pictures.
/// Each window is counted afresh, from its own first picture.
fn flashes(light: &[f64], rate: usize) -> usize {
    let count = |window: &[f64]| {
        let (mut low, mut high, mut up, mut n) = (window[0], window[0], false, 0);
        for &v in window {
            if up {
                high = high.max(v);
                if high - v >= 0.1 {
                    (up, low, n) = (false, v, n + 1);
                }
            } else {
                low = low.min(v);
                if v - low >= 0.1 {
                    (up, high) = (true, v);
                }
            }
        }
        n
    };
    light.windows(rate).map(count).max().unwrap()
}

fn worst(places: &[Vec<f64>], rate: usize) -> usize {
    places.iter().map(|p| flashes(p, rate)).max().unwrap()
}

/// On for half of every cycle.
fn on(t: f64, per_second: f64) -> bool {
    (t * per_second + 1e-6).fract() < 0.5
}

#[test]
fn a_strobe_of_any_speed_shows_at_most_three_flashes_a_second() {
    for rate in [30, 60, 120] {
        for per_second in [3.5, 4.0, 7.0, 10.0, 15.0] {
            let strobe = |t: f64, _, _| if on(t, per_second) { 255 } else { 0 };
            let (places, gains) = shown(rate, 6, true, strobe);
            let n = worst(&places, rate);
            assert!((1..=3).contains(&n), "{per_second} at {rate}: {n}");
            // It would have been more, so the counter can see it fail. (3.5 a second just fits
            // three whole flashes in every second; it is held all the same.)
            let raw: Vec<f64> = (0..rate * 3)
                .map(|i| f64::from(u8::from(on(i as f64 / rate as f64, per_second))))
                .collect();
            assert!(
                per_second < 4.0 || flashes(&raw, rate) > 3,
                "{per_second} at {rate}"
            );
            // Held steady, not let out in bursts: nothing flashes in the last three seconds.
            for place in &places {
                assert_eq!(
                    flashes(&place[rate * 3..], rate),
                    0,
                    "{per_second} at {rate}"
                );
            }
            assert!(gains.iter().all(|g| (0.0..=1.0).contains(g)));
        }
    }
}

#[test]
fn two_pictures_that_are_each_slow_enough_are_held_when_they_flash_too_often_together() {
    // Each half flashes 2.5 times a second and is fine; both on one place are five.
    let one = |t: f64, _, _| if on(t, 2.5) { 200 } else { 0 };
    let (_, gains) = shown(60, 4, false, one);
    assert!(
        gains.iter().all(|g| *g >= 1.0),
        "one alone is left as it is"
    );
    let both = |t: f64, _, _| {
        let short = |t: f64| (t * 2.5 + 1e-6).fract() < 0.25;
        if short(t) || short(t + 0.2) {
            200
        } else {
            0
        }
    };
    let (places, gains) = shown(60, 4, false, both);
    assert!(gains.iter().any(|g| *g < 0.5));
    assert!(worst(&places, 60) <= 3);
}

#[test]
fn three_a_second_slow_fades_and_a_cut_are_left_alone() {
    let three = |t: f64, _, _| if on(t, 3.0) { 200 } else { 0 };
    let breathing = |t: f64, _, _| (100.0 + 90.0 * (t * 6.0).sin()) as u8;
    let cut = |t: f64, _, _| if t < 1.0 { 20 } else { 190 };
    for rate in [30, 50, 60, 120] {
        assert!(
            shown(rate, 5, true, three).1.iter().all(|g| *g >= 1.0),
            "{rate}"
        );
        assert!(shown(rate, 5, true, breathing).1.iter().all(|g| *g >= 1.0));
        assert!(shown(rate, 5, true, cut).1.iter().all(|g| *g >= 1.0));
    }
}

#[test]
fn a_small_light_may_blink_and_a_block_of_the_smallest_counted_size_may_not() {
    let blink = |places: u32| {
        move |t: f64, x: u32, y: u32| match y / 4 * 8 + x / 4 {
            n if n < places => 255 * u8::from(on(t, 10.0)),
            _ => 120,
        }
    };
    // Steady light all round it: a quarter of the picture has to flash.
    assert!(shown(60, 3, false, blink(15)).1.iter().all(|g| *g >= 1.0));
    let (places, gains) = shown(60, 3, false, blink(16));
    assert!(gains.iter().any(|g| *g < 0.5) && worst(&places, 60) <= 3);
    // On a dark wall the flashing block is all there is to see.
    let alone = |many: u32| {
        move |t: f64, x: u32, y: u32| 255 * u8::from(y / 4 * 8 + x / 4 < many && on(t, 10.0))
    };
    assert!(shown(60, 3, false, alone(6)).1.iter().all(|g| *g >= 1.0));
    let (places, gains) = shown(60, 3, false, alone(7));
    assert!(gains.iter().any(|g| *g < 0.5) && worst(&places, 60) <= 3);
}

#[test]
fn brightness_comes_back_as_a_fade_once_the_picture_is_calm() {
    let strobe_then_still = |t: f64, _, _| if t > 2.0 || on(t, 12.0) { 200 } else { 0 };
    let (places, gains) = shown(60, 6, false, strobe_then_still);
    assert!(gains[110] < 0.5, "held while it strobes: {}", gains[110]);
    assert!(gains[359] >= 1.0, "back in full: {}", gains[359]);
    for pair in gains[121..].windows(2) {
        assert!(pair[1] >= pair[0] && pair[1] - pair[0] < 0.01, "{pair:?}");
    }
    assert!(worst(&places, 60) <= 3);
}

#[test]
fn uneven_and_missing_pictures_never_let_a_fourth_flash_through() {
    // A fixed run of uneven gaps, and light that turns on every other picture.
    let (mut seed, mut t, mut limiter) = (7u64, 0.0, FlashLimiter::default());
    let mut rises: Vec<f64> = Vec::new();
    let mut was = 0.0;
    for i in 0..4000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        t += 0.004 + (seed >> 40) as f64 / (1u64 << 24) as f64 * 0.12;
        let level = 255 * (i % 2) as u8;
        let gain = limiter.hold(t, &Look::new(|_, _| [level; 3]), false);
        let v = f64::from(level) / 255.0 * gain;
        // 0.35 is a tenth of full light.
        if v > 0.36 && was < 0.05 {
            rises.push(t);
        }
        was = v;
    }
    assert!(rises.len() >= 3);
    for four in rises.windows(4) {
        assert!(four[3] - four[0] >= SECOND, "{four:?}");
    }
}

#[test]
fn a_white_wall_is_held_and_the_cap_can_be_lifted() {
    let white = |_, _, _| 255;
    let (places, gains) = shown(60, 1, true, white);
    assert!((0.75..0.85).contains(&gains[30]), "{}", gains[30]);
    assert!(places[0][30] <= WHITE_CAP);
    assert!(shown(60, 1, false, white).1.iter().all(|g| *g >= 1.0));
    // White over a third of the picture is not a large area.
    let third = |_, x: u32, _| if x < 12 { 255 } else { 0 };
    assert!(shown(60, 1, true, third).1.iter().all(|g| *g >= 1.0));
}

#[test]
fn lifting_the_white_cap_lifts_nothing_of_the_flashes() {
    let strobe = |t: f64, _, _| if on(t, 15.0) { 255 } else { 0 };
    let (places, _) = shown(60, 4, false, strobe);
    assert!((1..=3).contains(&worst(&places, 60)));
}

/// Counts the flashes one place really shows, as a stopwatch would: from the rise that starts
/// the first of four to the fall that ends the last.
#[derive(Clone, Copy)]
struct Watch {
    end: f64,
    up: bool,
    /// When the last four rises were, the oldest first.
    rises: [f64; 4],
    over: f64,
}

impl Watch {
    fn see(&mut self, now: f64, v: f64) {
        if self.up && self.end - v >= 0.1 {
            (self.up, self.end) = (false, v);
            if now - self.rises[0] < 1.0 - 1e-6 {
                self.over = now;
            }
        } else if !self.up && v - self.end >= 0.1 {
            (self.up, self.end) = (true, v);
            self.rises.rotate_left(1);
            self.rises[3] = now;
        }
        self.end = if self.up {
            self.end.max(v)
        } else {
            self.end.min(v)
        };
    }
}

/// Half an hour of `picture` (the grey of each place, by the number of the picture and its time)
/// at 30 and at 60 pictures a second: what comes out never has a quarter of its places over
/// three flashes in a second, nor more light than the white cap. What goes in does.
fn half_an_hour(picture: impl Fn(u32, f64, usize) -> u8) {
    for rate in [30u32, 60] {
        let mut limiter = FlashLimiter::default();
        let new = Watch {
            end: 0.0,
            up: false,
            rises: [f64::NEG_INFINITY; 4],
            over: f64::NEG_INFINITY,
        };
        let (mut asked, mut shown) = ([new; ALL], [new; ALL]);
        let mut too_fast = false;
        for i in 0..rate * 60 * 30 {
            let t = f64::from(i) / f64::from(rate);
            let look = Look {
                points: (0..ALL)
                    .map(|n| [f64::from(picture(i, t, n)) / 255.0; 3])
                    .collect(),
                side: 1,
            };
            let gain = limiter.hold(t, &look, true);
            let count = |watches: &mut [Watch; ALL], light: [f64; ALL]| {
                for (w, v) in watches.iter_mut().zip(light) {
                    w.see(t, v);
                }
                watches.iter().filter(|w| t - w.over < 1.0).count()
            };
            too_fast |= count(&mut asked, look.light(1.0)) >= ALL / SHARE;
            let light = look.light(gain);
            assert!(light.iter().sum::<f64>() / ALL as f64 <= WHITE_CAP + 1e-9);
            let over = count(&mut shown, light);
            assert!(
                over < ALL / SHARE,
                "{over} places at {t} s, {rate} a second"
            );
        }
        assert!(too_fast, "what went in was within the limit all along");
    }
}

/// A number from 0 to 1 that looks like chance and is the same every run.
fn chance(i: u32) -> f64 {
    let mixed = u64::from(i)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((mixed ^ (mixed >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 40) as f64 / f64::from(1 << 24)
}

#[test]
fn half_an_hour_of_a_hostile_pulse_on_every_picture() {
    // A bright look that loses up to 30 % on any picture, some of it white.
    half_an_hour(|i, _, n| ((225.0 + 30.0 * (n % 2) as f64) * (1.0 - 0.3 * chance(i))) as u8);
}

#[test]
fn half_an_hour_of_lanes_drifting_into_step() {
    // Three lights pass each place at nearly the same speed: together at first, and apart later.
    half_an_hour(|_, t, n| {
        let passes = |lane: f64| (t * (1.4 + 0.0021 * lane) + lane * n as f64 / 192.0).fract();
        230 * u8::from((0..3).any(|lane| passes(f64::from(lane)) < 0.12))
    });
}

#[test]
fn half_an_hour_of_a_beat_that_slides_by_half_a_round() {
    // 174 beats a minute, and every seven seconds half a round within one beat.
    half_an_hour(|_, t, n| {
        let beat = 60.0 / 174.0;
        let slid = (t / 7.0).floor() + ((t % 7.0) / beat).min(1.0);
        let round = t / beat + slid * 0.5 + if n < 32 { 0.0 } else { 0.03 };
        // Short flashes: four of them fit in a second only when the slide brings the last nearer.
        220 * u8::from(round.fract() < 0.2)
    });
}

#[test]
fn half_an_hour_of_somebody_flipping_and_dragging_ten_times_a_second() {
    half_an_hour(|_, t, _| {
        let step = (t * 10.0 + 1e-6) as u32;
        // A minute of flipping a switch, a minute of dragging a slider about.
        if ((t / 60.0) as u32).is_multiple_of(2) {
            255 * (step % 2) as u8
        } else {
            (chance(step) * 255.0) as u8
        }
    });
}
