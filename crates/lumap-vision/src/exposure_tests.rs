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
    let (code, photos) = make_scan_photos(
        w,
        h,
        |_, _| 40.0,
        |x, y| ((12..52).contains(&x) && (8..40).contains(&y)).then(|| 70.0 + f64::from(x) * 0.5),
        &gains,
    );
    let balanced = vec![true; photos.len()];
    let exp = solve(&photos, &balanced, &code.axes());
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
    let (code, photos) = make_scan_photos(
        w,
        h,
        |x, _| 25.0 + 0.3 * f64::from(x),
        |x, y| Some(65.0 + 0.6 * f64::from(x) + 0.4 * f64::from(y)),
        &gains,
    );
    let balanced = vec![true; photos.len()];
    let exp = solve(&photos, &balanced, &code.axes());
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
    let exp = solve(&photos, &vec![true; photos.len()], &code.axes());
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
    let axes = GrayCode::new(640, 360).axes();
    let exposure = solve(&photos, &vec![true; photos.len()], &axes);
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

/// A plain wall that fills the picture, of which the camera sees a part: the projector's left
/// top corner, so its widest stripe across and its widest down are dark all over in one photo
/// and lit all over in the other. Photo `k` is taken at `gain(k)`, with a level of noise.
fn corner_of_a_plain_wall(gain: impl Fn(usize) -> f64) -> (GrayCode, Vec<Option<Gray>>) {
    let code = GrayCode::new(256, 128);
    let frames = code.frames().iter().enumerate();
    let photos = frames
        .map(|(k, frame)| {
            let sent = code.render(frame);
            let seed = std::cell::Cell::new(31 + k as u64);
            Some(Gray::from_fn(96, 48, |x, y| {
                let mut state = seed.get();
                let lit = f64::from(sent.get(x + 10, y + 6)) / 255.0;
                let light = (20.0 + 100.0 * lit) * gain(k) + noise(&mut state) / 1.5;
                seed.set(state);
                light.round().clamp(0.0, 255.0) as u8
            }))
        })
        .collect();
    (code, photos)
}

#[test]
fn a_stripe_wider_than_the_picture_is_not_taken_for_fine_ones() {
    // Nothing on a plain wall tells the gains of an all-dark photo and an all-lit one apart,
    // and they were made equally bright, as fine stripes are: 0.33 and 1.67 here, which left
    // the widest stripe down unread and the whole scan without a reading.
    let gain = |k: usize| 0.85 + 0.05 * ((k * 7 + 3) % 7) as f64;
    let (code, photos) = corner_of_a_plain_wall(gain);
    let exposure = solve(&photos, &vec![true; photos.len()], &code.axes());
    assert!(!exposure.fallback, "{exposure:?}");
    for (k, got) in exposure.gains.iter().enumerate() {
        let want = gain(k) / gain(1);
        assert!((got / want - 1.0).abs() < 0.02, "photo {k}: {got}, {want}");
    }
    // The scan reads the wall, every pixel of it where it is.
    let mut decoder = crate::graycode::Decoder::new(&code, 96, 48);
    for (k, photo) in photos.iter().flatten().enumerate() {
        decoder.add(k, photo);
    }
    let scan = decoder.finish(&crate::graycode::DecodeSettings::default());
    let read = scan
        .correspondence
        .proj
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            let (x, y) = ((i % 96) as f32 + 10.0, (i / 96) as f32 + 6.0);
            (p[0] - x).abs() <= 1.0 && (p[1] - y).abs() <= 1.0
        });
    assert!(read.count() >= 96 * 48 * 99 / 100, "{:?}", scan.stats);
}

#[test]
fn a_blurred_one_sided_stripe_pair_gets_its_true_gains_within_two_percent() {
    // Camera sees rows 6.2..38.1 of a 128-row projector (only one side of the widest stripe down,
    // photos 18 and 19) with blurred stripes. Averaging all pairs within 0.8 of the widest
    // contrast mixed softened fine stripes into the dark side and pulled photo 18 down by over
    // 5 %. Taking sides from the widest fitted pairs within the noise band recovers both gains.
    let (cw, ch) = (128u32, 32u32);
    let (x0, y0, sx, sy, blur) = (10.3_f64, 6.2_f64, 1.03_f64, 1.03_f64, 0.8_f64);
    let (black, amp) = (15.0_f64, 60.0_f64);
    let gain = |k: usize| 1.0 + 0.01 * (k as f64 * 1.7).sin();
    let code = GrayCode::new(256, 128);
    let photos: Vec<Option<Gray>> = code
        .frames()
        .iter()
        .enumerate()
        .map(|(k, frame)| {
            let seed = std::cell::Cell::new(97 + k as u64);
            Some(Gray::from_fn(cw, ch, |x, y| {
                let (px, py) = (x0 + sx * f64::from(x), y0 + sy * f64::from(y));
                let base = match *frame {
                    PatternFrame::White => black + 2.0 * amp,
                    PatternFrame::Black => black,
                    PatternFrame::Bit {
                        axis,
                        bit,
                        inverted,
                    } => {
                        let (p, across) = if axis == crate::graycode::Axis::X {
                            (px, sx)
                        } else {
                            (py, sy)
                        };
                        let m = crate::graycode::softread::periodic_wave(p, bit, blur, across);
                        black + amp * (1.0 + if inverted { -m } else { m })
                    }
                };
                let mut state = seed.get();
                let v = base * gain(k) + noise(&mut state) / 3.0;
                seed.set(state);
                v.round().clamp(0.0, 255.0) as u8
            }))
        })
        .collect();
    let axes = code.axes();
    let exposure = solve(&photos, &vec![true; photos.len()], &axes);
    assert!(!exposure.fallback, "{exposure:?}");
    let widest_down = axes[1];
    for k in [widest_down, widest_down + 1] {
        let want = gain(k) / gain(1);
        let got = exposure.gains[k];
        assert!(
            (got / want - 1.0).abs() < 0.02,
            "photo {k}: got {got:.4}, want {want:.4}"
        );
    }
}

/// A painted wall that fills the picture, on which the projector's light falls off to two
/// thirds, under a room light of `room` levels on white paint (the projector adds 100). The
/// camera sees x 90 to 330 and y 40 to 175 of a 640 x 360 projector: the widest stripe across
/// and the widest down each cover the picture whole, all the others show an edge. Photo `k`
/// shows `frames[k].0`, taken at the gain `frames[k].1`. A place is the mean of 4 x 4 camera
/// pixels of one and a half levels of noise, so it carries a quarter of that, and is rounded.
fn part_of_an_uneven_wall(room: f64, frames: &[(PatternFrame, f64)]) -> Vec<Option<Gray>> {
    let code = GrayCode::new(640, 360);
    let photo = |(k, &(frame, gain)): (usize, &(PatternFrame, f64))| {
        let sent = code.render(&frame);
        let seed = std::cell::Cell::new(131 + k as u64);
        Some(Gray::from_fn(80, 45, |x, y| {
            let (fx, fy) = (f64::from(x) / 80.0, f64::from(y) / 45.0);
            let paint = 0.8 + 0.2 * (fx * 9.0).sin() * (fy * 7.0).cos();
            let falloff = 1.0 - 0.6 * ((fx - 0.1).powi(2) + (fy - 0.2).powi(2));
            let lit = f64::from(sent.get(90 + 3 * x, 40 + 3 * y)) / 255.0;
            let mut state = seed.get();
            let light = paint * (room + 100.0 * lit * falloff) * gain + noise(&mut state) / 4.0;
            seed.set(state);
            light.round().clamp(0.0, 255.0) as u8
        }))
    };
    frames.iter().enumerate().map(photo).collect()
}

/// How far a pair's two gains may come out from the ones it was drawn with, as a share. The
/// least squares fit of `P / p + Q / q = S` on the 3600 places of [`part_of_an_uneven_wall`]
/// (0.47 levels of noise and rounding a place, half as much again in variance for `S`) knows
/// `p / q` to 0.6 % at worst, one standard error, over the rooms and gains below. This is five.
const FIVE_ERRORS: f64 = 0.03;

#[test]
fn a_careful_scan_reads_a_stripe_wider_than_an_unevenly_lit_picture() {
    // What the careful scan's `pair_gains` (lumap-session, `scan/verify_math.rs`) hands over
    // when no part of the picture is unlit: thumbnails of white, black, the last four clean
    // pairs (the finest stripes across) and the pair to judge (the widest down), and no axes.
    // Nothing changed between the photos, so every gain is 1.
    let code = GrayCode::new(640, 360);
    let widest_down = code.axes()[1];
    for room in [20.0, 60.0] {
        for history in [2, widest_down - 8] {
            let kept = [0, 1].into_iter();
            let kept = kept.chain(history..history + 8);
            let kept = kept.chain([widest_down, widest_down + 1]);
            let frames: Vec<_> = kept.map(|k| (code.frames()[k], 1.0)).collect();
            let photos = part_of_an_uneven_wall(room, &frames);
            let gains = solve(&photos, &vec![true; photos.len()], &[]).gains;
            let ratio = gains[10] / gains[11];
            assert!(
                (ratio - 1.0).abs() < FIVE_ERRORS,
                "room {room}, history from photo {history}: {ratio:.3}, not 1.00; {gains:.3?}"
            );
        }
    }
}

#[test]
fn a_bright_uneven_room_keeps_a_swinging_cameras_gains() {
    // The camera swings by more than two from photo to photo. In a room this bright the dark
    // photo of the widest stripe could then be a lit one taken darker, so its level does not
    // say which it is. How the light falls off does.
    let code = GrayCode::new(640, 360);
    let axes = code.axes();
    let swing = [1.0, 0.6, 1.3, 0.8, 1.1, 0.9, 1.0, 1.2];
    for (room, ratio) in [(120.0, 1.6), (200.0, 1.0), (200.0, 1.6)] {
        let gain = |k: usize| {
            // Half the light, so that the brightest photo does not burn.
            0.5 * match k {
                0 | 1 => 1.0,
                k if axes.contains(&k) => ratio,
                k if axes.contains(&(k - 1)) => 1.0,
                k => swing[k % 8],
            }
        };
        let frames = code.frames().iter().enumerate();
        let frames: Vec<_> = frames.map(|(k, &frame)| (frame, gain(k))).collect();
        let photos = part_of_an_uneven_wall(room, &frames);
        let exposure = solve(&photos, &vec![true; photos.len()], &axes);
        assert!(!exposure.fallback, "room {room}: {exposure:?}");
        for at in axes {
            let got = exposure.gains[at] / exposure.gains[at + 1];
            assert!(
                (got / ratio - 1.0).abs() < FIVE_ERRORS,
                "room {room}, photo {at}: {got:.3}, not {ratio:.2}; {:.3?}",
                exposure.gains
            );
        }
    }
}

#[test]
fn stripes_a_little_fainter_in_one_photo_are_not_another_exposure() {
    // The room is twelve times as bright as what the projector adds, and the inverse shows its
    // stripes at 85 % of the pattern's, as a photo taken a moment late does. The gains that add
    // up best then make the inverse the brighter photo all over, and are 15 % off: both were
    // taken at one exposure. Equally bright is right to within what the projector adds.
    let (room, at) = (1200.0, 6);
    let code = GrayCode::new(640, 360);
    let frames: Vec<_> = code.frames().iter().map(|&frame| (frame, 0.12)).collect();
    let mut photos = part_of_an_uneven_wall(room, &frames);
    let black = photos[1].clone().unwrap();
    let inverse = photos[at + 1].as_mut().unwrap();
    for (level, dark) in inverse.data.iter_mut().zip(black.data) {
        let (seen, dark) = (f64::from(*level), f64::from(dark));
        *level = (dark + 0.85 * (seen - dark)).round() as u8;
    }
    let gains = solve(&photos, &vec![true; photos.len()], &code.axes()).gains;
    let ratio = gains[at] / gains[at + 1];
    assert!(
        (ratio - 1.0).abs() < 100.0 / room,
        "{ratio:.3}, not 1.00; {gains:.3?}"
    );
}

#[test]
fn a_plain_wall_in_daylight_keeps_one_exposure() {
    // A careful scan of pale paint at 180 levels in daylight, to which the projector adds 8,
    // each photo the median of seven frames of a camera noisy by a level or two. In every
    // inverse one of the seven is late and shows the pattern. One exposure throughout. A fit
    // that was refused in one round left the pair at the wrong gains of the round before, 3 %
    // apart: five levels, against stripes of eight, and nothing was read.
    let code = crate::careful::code(128, 32);
    let photo = |i: usize| {
        let sent = code.render(&code.frames()[i]);
        Gray::from_fn(128, 32, |x, y| {
            let mut frames: Vec<u8> = (0..7u32)
                .map(|f| {
                    let late = i >= 2 && i % 2 == 1 && f == 3;
                    let lit = if (sent.get(x, y) > 0) ^ late { 8 } else { 0 };
                    (178 + lit + (x * 3 + y * 5 + f * 7) % 5) as u8
                })
                .collect();
            frames.sort_unstable();
            frames[3]
        })
    };
    let mut decoder = crate::graycode::Decoder::new(&code, 128, 32);
    for i in 0..code.frames().len() {
        decoder.add(i, &photo(i));
    }
    let scan = decoder.finish(&crate::careful::settings());
    assert!(scan.stats.valid_fraction > 0.9, "{:?}", scan.stats);
}
