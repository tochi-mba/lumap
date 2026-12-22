//! Known gains in, the same gains out.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::graycode::{GrayCode, PatternFrame};

fn make_scan_photos(
    w: u32,
    h: u32,
    ambient_fn: impl Fn(u32, u32) -> f64,
    lit_fn: impl Fn(u32, u32) -> Option<f64>,
    true_gains: &[f64],
) -> (GrayCode, Vec<Option<Gray>>) {
    let code = GrayCode::new(w, h);
    let frames = code.frames();
    let photos = frames
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let g = true_gains.get(k).copied().unwrap_or(1.0);
            let img = match *f {
                PatternFrame::White => Gray::from_fn(w, h, |x, y| {
                    let base = ambient_fn(x, y) + lit_fn(x, y).unwrap_or(0.0);
                    (base * g).round().clamp(0.0, 255.0) as u8
                }),
                PatternFrame::Black => Gray::from_fn(w, h, |x, y| {
                    (ambient_fn(x, y) * g).round().clamp(0.0, 255.0) as u8
                }),
                PatternFrame::Bit { .. } => {
                    let pat = code.render(f);
                    Gray::from_fn(w, h, |x, y| {
                        let on = pat.get(x, y) > 0;
                        let base =
                            ambient_fn(x, y) + if on { lit_fn(x, y).unwrap_or(0.0) } else { 0.0 };
                        (base * g).round().clamp(0.0, 255.0) as u8
                    })
                }
            };
            Some(img)
        })
        .collect();
    (code, photos)
}

#[test]
fn anchor_and_sum_rule_recover_varying_gains_including_unbalanced_pairs() {
    let (w, h) = (64, 48);
    let gains: Vec<f64> = (0..30)
        .map(|k| 0.5 + 1.1 * f64::from((k * 7 + 3) % 13) / 12.0)
        .collect();
    let (_, photos) = make_scan_photos(
        w,
        h,
        |_, _| 40.0,
        |x, y| ((12..52).contains(&x) && (8..40).contains(&y)).then(|| 70.0 + f64::from(x) * 0.5),
        &gains,
    );
    let balanced = vec![true; photos.len()];
    let exp = solve(&photos, &balanced);
    assert!(!exp.fallback);
    assert!(exp.anchor_fraction > 0.3, "{}", exp.anchor_fraction);
    assert!(exp.spread < 0.03, "spread={}", exp.spread);
    let g_black = gains[1];
    for (k, (&got, &want)) in exp.gains.iter().zip(&gains).enumerate() {
        let rel_want = want / g_black;
        assert!(
            (got - rel_want).abs() / rel_want < 0.04,
            "photo {k}: got {got:.3}, want {rel_want:.3}"
        );
    }
}

#[test]
fn no_anchor_projection_filling_view_still_recovers_gains_via_sum_rule() {
    let (w, h) = (64, 32);
    let gains: Vec<f64> = (0..26)
        .map(|k| 0.55 + 0.9 * f64::from((k * 5 + 1) % 11) / 10.0)
        .collect();
    let (_, photos) = make_scan_photos(
        w,
        h,
        |x, _| 25.0 + 0.3 * f64::from(x),
        |x, y| Some(65.0 + 0.6 * f64::from(x) + 0.4 * f64::from(y)),
        &gains,
    );
    let balanced = vec![true; photos.len()];
    let exp = solve(&photos, &balanced);
    assert!(!exp.fallback);
    assert!(exp.anchor_fraction < 0.01, "{}", exp.anchor_fraction);
    assert!(exp.spread < 0.03, "spread={}", exp.spread);
    let g_black = gains[1];
    for (k, (&got, &want)) in exp.gains.iter().zip(&gains).enumerate() {
        let rel_want = want / g_black;
        assert!(
            (got - rel_want).abs() / rel_want < 0.05,
            "photo {k}: got {got:.3}, want {rel_want:.3}"
        );
    }
}

#[test]
fn a_wall_the_camera_turned_down_for_keeps_its_differences() {
    // The camera turns its exposure down to 0.4 for white. The wall is 200 to 560 levels
    // bright at the black photo's exposure, so white reads 80 to 224 as photographed.
    let (w, h) = (64, 48);
    let mut gains = vec![0.45; 26];
    (gains[0], gains[1]) = (0.4, 1.0);
    let inside = |x: u32, y: u32| (12..52).contains(&x) && (8..40).contains(&y);
    let (code, photos) = make_scan_photos(
        w,
        h,
        |_, _| 40.0,
        |x, y| inside(x, y).then(|| 160.0 + f64::from(x - 12) * 8.0),
        &gains,
    );
    assert_eq!(code.frames().len(), photos.len());
    let mut decoder = crate::graycode::Decoder::new(&code, w, h);
    for (i, photo) in photos.iter().enumerate() {
        if let Some(photo) = photo {
            decoder.add(i, photo);
        }
    }
    let scan = decoder.finish(&crate::graycode::DecodeSettings::default());
    // Every place reads as it was photographed. Cut at 255, all from x = 20 on were alike.
    assert_eq!(scan.white.data, scan.raw_white.data);
    assert_eq!(scan.white.get(20, 20), 106);
    assert_eq!(scan.white.get(50, 20), 202);
    // Where the projector does not reach, white and black still agree.
    let (white, black) = (scan.white.get(4, 4), scan.black.get(4, 4));
    assert!(white.abs_diff(black) <= 2, "{white} and {black}");
    // Nothing passes 255: the pictures are the photos divided by their gains, as before.
    let dim = Gray::from_fn(4, 4, |x, _| 40 + x as u8 * 10);
    let (white, black) = at_one_exposure(&dim, &dim, 0.5, 1.0);
    assert_eq!(white.data[..4], [80, 100, 120, 140]);
    assert_eq!(black.data, dim.data);
}

#[test]
fn spatially_varying_gain_with_no_anchor_triggers_fallback() {
    let (w, h) = (64, 32);
    let code = GrayCode::new(w, h);
    let photos: Vec<Option<Gray>> = code
        .frames()
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let pat = code.render(f);
            Some(Gray::from_fn(w, h, |x, y| {
                let base = 20.0 + 100.0 * f64::from(pat.get(x, y)) / 255.0;
                // Continuous spatial gain shifts direction per frame -> violates sum rule.
                let (fx, fy) = (f64::from(x) / f64::from(w), f64::from(y) / f64::from(h));
                let gain = match k {
                    0 => 1.0,
                    _ if k % 4 == 1 => 0.45 + 1.45 * fx,
                    _ if k % 4 == 2 => 1.90 - 1.45 * fx,
                    _ if k % 4 == 3 => 0.45 + 1.45 * fy,
                    _ => 1.90 - 1.45 * fy,
                };
                (base * gain).round().clamp(0.0, 255.0) as u8
            }))
        })
        .collect();
    let exp = solve(&photos, &vec![true; photos.len()]);
    assert!(exp.anchor_fraction < 0.01);
    assert!(exp.spread > MAX_NO_ANCHOR_SPREAD, "spread={}", exp.spread);
    assert!(exp.fallback);
}

/// A drawn room as a camera sees it: painted in places, lit unevenly by itself, with the
/// projector's light on all or part of it, light that bounces, and noise in every photo.
struct Drawn {
    /// Levels the projector adds on white paint, at a gain of 1.
    lit: f64,
    /// Levels the room's own light gives white paint.
    room: f64,
    /// Whether the projection fills the picture.
    full: bool,
    /// Whether a tenth of the wall comes out pure white.
    burnt: bool,
}

const CAMERA: (u32, u32) = (320, 180);

/// The gain each photo is drawn with: 0.4 to 1.6.
fn swung(photo: usize) -> f64 {
    0.4 + 0.1 * ((photo * 7 + 3) % 13) as f64
}

impl Drawn {
    /// The photos of a whole scan, photo `k` taken at `gain(k)`.
    fn photos(&self, gain: fn(usize) -> f64) -> Vec<Option<Gray>> {
        let code = GrayCode::new(640, 360);
        let shown = |frame: &PatternFrame| {
            let sent = code.render(frame);
            let sum: f64 = sent.data.iter().map(|&v| f64::from(v) / 255.0).sum();
            (sum / sent.data.len() as f64, sent)
        };
        let frames = code.frames().iter().enumerate();
        frames
            .map(|(k, frame)| {
                let (share, sent) = shown(frame);
                let seed = std::cell::Cell::new(77 + k as u64);
                Some(Gray::from_fn(CAMERA.0, CAMERA.1, |x, y| {
                    let mut state = seed.get();
                    let light = self.light(&sent, share, x, y) * gain(k) + noise(&mut state);
                    seed.set(state);
                    light.round().clamp(0.0, 255.0) as u8
                }))
            })
            .collect()
    }

    fn light(&self, sent: &Gray, share: f64, x: u32, y: u32) -> f64 {
        let (fx, fy) = (f64::from(x), f64::from(y));
        let patch = if (x / 40 + y / 30).is_multiple_of(3) {
            0.6
        } else {
            1.0
        };
        let paint = patch * (0.6 + 0.3 * (fx / 23.0).sin() * (fy / 17.0).cos());
        let room = self.room * paint * (1.0 + 0.4 * (fx / 90.0 + 1.0).sin());
        let size = if self.full { 1.0 } else { 0.7 };
        // Four places inside the camera's pixel, each with its own projector pixel.
        let mut direct = 0.0;
        let mut glossy = false;
        for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            let across = ((fx + dx) / f64::from(CAMERA.0) - 0.5) / size + 0.5;
            let down = ((fy + dy) / f64::from(CAMERA.1) - 0.5) / size + 0.5;
            if (0.0..1.0).contains(&across) && (0.0..1.0).contains(&down) {
                let (px, py) = ((across * 640.0) as u32, (down * 360.0) as u32);
                direct += f64::from(sent.get(px, py)) / 255.0 / 4.0;
                let burns = 0.1..0.42;
                glossy |= self.burnt && burns.contains(&across) && burns.contains(&down);
            }
        }
        let (ox, oy) = (fx / 320.0 - 0.4, fy / 180.0 - 0.5);
        let falloff = 1.0 - 0.3 * (ox * ox + oy * oy);
        let paint = if glossy { 6.0 } else { paint };
        room + paint * self.lit * (direct * falloff + 0.05 * share)
    }
}

/// About one and a half levels of noise, near enough bell-shaped.
fn noise(seed: &mut u64) -> f64 {
    let mut sum = 0.0;
    for _ in 0..4 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        sum += (*seed >> 40) as f64 / f64::from(1u32 << 24) - 0.5;
    }
    sum * 1.5 * 3.0f64.sqrt()
}

/// The most any photo's gain is off, as a share of it, and what was solved.
fn worst(room: &Drawn, gain: fn(usize) -> f64) -> (f64, Exposure) {
    let photos = room.photos(gain);
    let exposure = solve(&photos, &vec![true; photos.len()]);
    let off = exposure.gains.iter().enumerate().map(|(k, got)| {
        let want = gain(k) / gain(1);
        (got / want - 1.0).abs()
    });
    (off.fold(0.0, f64::max), exposure)
}

#[test]
fn a_phone_that_swings_its_exposure_is_undone_within_two_percent() {
    // From a projector that adds some 15 levels to one that adds 200, on a part of the picture
    // or all of it, and with a tenth of the wall burnt.
    for (lit, room, full, burnt) in [
        (50.0, 66.0, true, false),
        (30.0, 66.0, false, false),
        (100.0, 66.0, false, true),
        (330.0, 60.0, false, false),
    ] {
        let drawn = Drawn {
            lit,
            room,
            full,
            burnt,
        };
        let (off, exposure) = worst(&drawn, swung);
        assert!(!exposure.fallback, "{lit} {full}: {exposure:?}");
        assert!(off < 0.02, "{lit} {full}: off by {off:.3}, {exposure:?}");
        assert!(exposure.spread < 0.05, "{lit} {full}: {}", exposure.spread);
    }
}

#[test]
fn a_dark_room_keeps_a_steady_cameras_gains_and_says_how_sure_it_is() {
    // Black is three to eight levels bright. The gains came out near 0.4 here.
    let dark = |lit, full| Drawn {
        lit,
        room: 8.0,
        full,
        burnt: false,
    };
    let (off, exposure) = worst(&dark(50.0, false), |_| 1.0);
    assert!(off < 0.05, "off by {off:.3}, {exposure:?}");
    // With the light everywhere and the exposure swinging, black can hardly be tied to the rest.
    // Then the result is no further off than it says.
    let (off, exposure) = worst(&dark(50.0, true), swung);
    assert!(off < exposure.spread * 2.0, "off by {off:.3}, {exposure:?}");
    // The stripe photos among themselves are right all the same.
    let scale = exposure.gains[2] / swung(2);
    for (k, got) in exposure.gains.iter().enumerate().skip(2) {
        let off = (got / scale / swung(k) - 1.0).abs();
        assert!(off < 0.03, "photo {k} is off by {off:.3}");
    }
}

/// White and black photos of a wall lit in the middle, at a white gain of 0.574, with `odd`
/// saying where a phone made white darker still.
fn turned_down(odd: impl Fn(u32, u32) -> bool) -> (Gray, Gray) {
    let paint = |x: u32, y: u32| 90.0 + f64::from((x * 3 + y * 5) % 40);
    let white = Gray::from_fn(320, 180, |x, y| {
        let lit = (80..240).contains(&x) && (40..140).contains(&y);
        let light = paint(x, y) + if lit { 110.0 } else { 0.0 };
        let gain = if odd(x, y) { 0.383 } else { 0.574 };
        (light * gain).round() as u8
    });
    let black = Gray::from_fn(320, 180, |x, y| paint(x, y).round() as u8);
    (white, black)
}

#[test]
fn a_small_dark_part_does_not_give_the_exposure_of_the_picture() {
    let (white, black) = turned_down(|_, _| false);
    let plain = anchor_white_gain(&white, &black).unwrap();
    assert!((plain / 0.574 - 1.0).abs() < 0.02, "{plain}");
    // Three percent of the picture is a shadow the phone gave another tone. It has the lowest
    // ratio of all, and was taken for the whole picture's.
    let (white, black) = turned_down(|x, y| x < 40 && y < 44);
    let gain = anchor_white_gain(&white, &black).unwrap();
    assert!((gain / 0.574 - 1.0).abs() < 0.02, "{gain}");
}

#[test]
fn two_photos_give_no_gain_when_the_light_reaches_the_border() {
    // The projection fills the picture: nothing in it says what the exposure did. The most
    // common ratio, lit wall to dark wall, was given as the camera's.
    let drawn = Drawn {
        lit: 100.0,
        room: 66.0,
        full: true,
        burnt: false,
    };
    let photos = drawn.photos(|_| 1.0);
    let [Some(white), Some(black), ..] = photos.as_slice() else {
        panic!("a scan starts with white and black");
    };
    assert_eq!(anchor_white_gain(white, black), None);
    // Nothing lit at all is no answer either.
    assert_eq!(anchor_white_gain(black, black), None);
    assert_eq!(anchor_white_gain(black, &Gray::new(4, 4)), None);
}
