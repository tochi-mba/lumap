#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::graycode::{Axis, DecodeSettings, Decoder, GrayCode, PatternFrame, Scan};
use crate::Gray;

#[test]
fn four_bytes_keep_an_error_to_a_step() {
    let e = ReadingError {
        sigma: [0.137, 3.4],
        wrong: 0.004,
        reason: KIND_FIT | FLAG_RIVAL,
    };
    let back = ReadingError::decode(e.encode()).unwrap();
    for a in 0..2 {
        // One code is 2^(1/12) = 5.9 %; rounding keeps within half of it.
        let ratio = back.sigma[a] / e.sigma[a];
        assert!((0.97..=1.03).contains(&ratio), "axis {a}: {ratio}");
    }
    // A sharp, bright scan's fit is good to a few thousandths of a pixel, and its error is
    // kept as that, not raised to a floor (it was 0.02 px, three times the bench's sharpest
    // rooms' true error).
    for s in [0.003, 0.006, 0.012] {
        let sharp = ReadingError {
            sigma: [s, s],
            wrong: 0.0,
            reason: KIND_FIT,
        };
        let back = ReadingError::decode(sharp.encode()).unwrap().sigma[0];
        assert!((back / s - 1.0).abs() <= 0.03, "{s} px came back as {back}");
    }
    // One code is 10^(1/32) = 7.5 %.
    assert!((back.wrong / e.wrong - 1.0).abs() < 0.04, "{}", back.wrong);
    assert_eq!(
        (back.kind(), back.reason & FLAG_RIVAL),
        (KIND_FIT, FLAG_RIVAL)
    );
    // Certain and near-impossible ends, and the band's huge sigmas, stay in range.
    let sure = ReadingError {
        sigma: [0.001, 5000.0],
        wrong: 0.0,
        reason: KIND_BAND,
    }
    .encode();
    assert_eq!((sure[0], sure[1], sure[2]), (1, 255, 255));
    assert_eq!(ReadingError::decode(sure).unwrap().wrong, 0.0);
    let lost = ReadingError {
        sigma: [1.0, 1.0],
        wrong: 1.0,
        reason: 0,
    }
    .encode();
    assert_eq!((lost[2], lost[3]), (0, KIND_OLD), "a reason is never 0");
    assert_eq!(ReadingError::decode([9, 9, 9, 0]), None, "no reading");
}

#[test]
fn a_scan_without_errors_falls_back_to_today_s_band() {
    let mut corr = Correspondence {
        cam_w: 4,
        cam_h: 1,
        proj_w: 64,
        proj_h: 64,
        proj: vec![[1.5, 2.5], [3.5, 4.5], [f32::NAN; 2], [7.5, 8.5]],
        confidence: vec![200; 4],
        band: Vec::new(),
    };
    corr.set_band(1, 4);
    let empty = Rgba::default();
    let at = |layer: &Rgba, i| error_at(layer, &corr, i);
    assert_eq!(at(&empty, 0), Some(ReadingError::from_band(0)));
    let wide = at(&empty, 1).unwrap();
    assert_eq!(wide.sigma, [Correspondence::band_sigma(4); 2]);
    assert_eq!((wide.kind(), wide.wrong), (KIND_OLD, 0.0));
    assert_eq!(at(&empty, 2), None, "no reading, no error");
    // A kept layer wins where it holds a reading; a pixel it forgot falls back.
    let mut layer = Rgba::new(4, 1);
    let kept = ReadingError {
        sigma: [0.1, 0.2],
        wrong: 0.02,
        reason: KIND_FIT | FLAG_WEAK_BIT,
    };
    for x in 0..4 {
        layer.set(x, 0, kept.encode());
    }
    assert_eq!(at(&layer, 0).unwrap().kind(), KIND_FIT);
    let mut moved = corr.proj.clone();
    moved[3] = [7.0, 8.5];
    let forgot = forget_moved(&layer, &corr.proj, &moved);
    assert_eq!(at(&forgot, 0).unwrap().kind(), KIND_FIT);
    assert_eq!(at(&forgot, 3), Some(ReadingError::from_band(0)));
    // A layer of another size is not read against this map.
    assert_eq!(at(&Rgba::new(3, 1), 0), Some(ReadingError::from_band(0)));
    // Weights fall with sigma and with the chance of being wrong.
    let w = kept.weight(0);
    assert!((w - 0.98 / 0.01).abs() < 1e-9, "{w}");
    assert!(kept.is_wrong([2.5, 0.0]) && !kept.is_wrong([1.9, 0.5]));
}

/// One drawn room for the bench: what the decoder read and what is true.
pub(super) struct Room {
    pub(super) scan: Scan,
    cw: u32,
    /// The true projector coordinate at each camera pixel.
    pub(super) truth: Vec<[f64; 2]>,
    /// Camera pixels in the room's dark patch.
    dark: Vec<bool>,
}

/// How room `k` is lit and seen.
struct Look {
    /// Projector pixels per camera pixel across and down.
    sx: f64,
    sy: f64,
    /// The projector's blur on the wall, projector pixels.
    blur: f64,
    /// Camera noise, levels a photo.
    noise: f64,
    /// Half the swing from black to white, levels.
    amp: f64,
    /// A middle patch a quarter as bright.
    dark_patch: bool,
    /// A middle patch farther from the projector's focus, blurred this much instead.
    far_patch: Option<f64>,
}

/// The twelve rooms, then one the projector cannot focus on everywhere: room 12 has an alcove
/// (its middle fifth) set back so far that its stripes blur by 7 px. The finest stripes cannot
/// be read there, so it holds the band and edge readings the twelve rooms hardly make (19 in
/// all), without which "nearly all lie within their spread" tests nothing. (A whole wall
/// blurred by 5 px left no bands, and by 8 px too few fitted readings to judge.)
pub(super) const ROOMS: usize = 13;

fn look(k: usize) -> Look {
    if k == 12 {
        Look {
            sx: 1.7,
            sy: 1.7,
            blur: 1.6,
            noise: 1.0,
            amp: 30.0,
            dark_patch: false,
            far_patch: Some(7.0),
        }
    } else {
        let sx = [1.03, 1.7, 2.4][(k / 4) % 3];
        Look {
            sx,
            sy: sx * [1.0, 0.8][k % 2],
            blur: [0.8, 1.2, 1.6, 2.0, 2.5, 3.0][k % 6],
            noise: [0.5, 1.0, 2.0][k % 3],
            amp: [60.0, 30.0, 15.0][(k / 2) % 3],
            dark_patch: k % 2 == 1,
            far_patch: None,
        }
    }
}

/// Room `k` ([`look`]): a 256 x 128 projector on a flat wall. Rooms 0 to 11 are seen at one of
/// three slopes (1.03, 1.7 and 2.4 projector px per camera px across, 0.8 to 1 times that down),
/// blurred by one of six blurs (0.8 to 3 px, most between the decoder's levels), with one of
/// three noises (0.5, 1 and 2 levels a photo) and swings (60, 30 and 15 levels), exposure 1 %
/// off from photo to photo, and in odd rooms a patch a quarter as bright. Fixed seeds.
pub(super) fn room(k: usize) -> Room {
    let (pw, ph) = (256u32, 128u32);
    let Look {
        sx,
        sy,
        blur,
        noise,
        amp,
        dark_patch,
        far_patch,
    } = look(k);
    let (x0, y0) = (10.3, 6.2);
    let cw = ((236.0 / sx) as u32).min(128);
    let ch = ((116.0 / sy) as u32).min(32);
    let middle = |cx: u32| cx >= cw * 2 / 5 && cx < cw * 3 / 5;
    let dark = |cx: u32| dark_patch && middle(cx);
    let blur_at = |cx: u32| far_patch.filter(|_| middle(cx)).unwrap_or(blur);
    let code = GrayCode::new(pw, ph);
    let mut dec = Decoder::new(&code, cw, ch);
    let mut rng = 0x9e37_79b9_7f4a_7c15u64 ^ (k as u64).wrapping_mul(0x2545_f491_4f6c_dd1d);
    let mut next_u01 = || -> f64 {
        rng = rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((rng >> 11) as f64) / ((1u64 << 53) as f64)
    };
    let mut gauss = || -> f64 {
        let u1 = next_u01().max(1e-12);
        let u2 = next_u01();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    };
    let black = 15.0;
    for (f, frame) in code.frames().iter().enumerate() {
        let gain = 1.0 + 0.01 * (f as f64 * 1.7).sin();
        let mut photo = Gray::new(cw, ch);
        for y in 0..ch {
            for x in 0..cw {
                let (px, py) = (x0 + sx * f64::from(x), y0 + sy * f64::from(y));
                let a = if dark(x) { amp / 4.0 } else { amp };
                let base = match *frame {
                    PatternFrame::White => black + 2.0 * a,
                    PatternFrame::Black => black,
                    PatternFrame::Bit {
                        axis,
                        bit,
                        inverted,
                    } => {
                        let (p, across) = if axis == Axis::X { (px, sx) } else { (py, sy) };
                        let m =
                            crate::graycode::softread::periodic_wave(p, bit, blur_at(x), across);
                        black + a * (1.0 + if inverted { -m } else { m })
                    }
                };
                let v = base * gain + noise * gauss();
                photo.set(x, y, v.round().clamp(0.0, 255.0) as u8);
            }
        }
        dec.add(f, &photo);
    }
    let scan = dec.finish(&DecodeSettings::default());
    let n = cw as usize * ch as usize;
    let truth = (0..n)
        .map(|i| {
            let (x, y) = ((i % cw as usize) as f64, (i / cw as usize) as f64);
            [x0 + sx * x, y0 + sy * y]
        })
        .collect();
    let dark = (0..n).map(|i| dark((i % cw as usize) as u32)).collect();
    Room {
        scan,
        cw,
        truth,
        dark,
    }
}

/// The `q` quantile of `v`.
fn quantile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// Whether a reading of `kind` off by `d` lies within its spread: a band or edge reading is
/// spread evenly (not a Gaussian), so the honest statement is its half-width `sqrt(3)` sigmas,
/// not 68 % within one sigma (an even spread puts 58 % within one and all within two). Sigma
/// is kept to 3 % (half a code), so the half-width read back may be that much short.
fn within_spread(d: f64, sigma: f64) -> bool {
    d.abs() <= 3f64.sqrt() * sigma * 1.03
}

/// One room's fitted axis readings: each one's error over its sigma, the claimed sigmas and
/// true errors, and how many sit on the lowest sigma the four bytes can keep (what to look at
/// when a room is off).
#[derive(Default)]
struct Fits {
    ratios: Vec<f64>,
    claimed: Vec<f64>,
    true_err: Vec<f64>,
    lowest: usize,
}

impl Fits {
    fn push(&mut self, err: f64, sigma: f64) {
        let lowest = ReadingError::decode([1, 1, 255, KIND_FIT]).unwrap().sigma[0];
        self.ratios.push(err.abs() / sigma);
        self.claimed.push(sigma);
        self.true_err.push(err.abs());
        self.lowest += usize::from(sigma <= lowest);
    }

    /// The room's report line, and whether 68 % and 95 % lie within 1 and 2 sigma, each to
    /// 5 points.
    fn line(&mut self, k: usize) -> (String, bool) {
        let n = self.ratios.len();
        let share =
            |v: &[f64], q: f64| v.iter().filter(|&&r| r <= q).count() as f64 / n.max(1) as f64;
        let (one, two) = (share(&self.ratios, 1.0), share(&self.ratios, 2.0));
        let k68 = quantile(&mut self.ratios, 0.68);
        let k95 = quantile(&mut self.ratios, 0.95);
        // For a Gaussian, the median |error| is 0.674 sigma.
        let med_sigma = quantile(&mut self.claimed, 0.5);
        let spread = quantile(&mut self.true_err, 0.5) / 0.674;
        let ok = n >= 600 && (one - 0.68).abs() <= 0.05 && (two - 0.95).abs() <= 0.05;
        let line = format!(
            "room {k}: {n} fitted axis readings, {:.1}% within 1 sigma, {:.1}% within 2 \
             (68% at {k68:.2} sigma, 95% at {k95:.2}); median sigma {med_sigma:.4} px, \
             true spread {spread:.4} px (median error / 0.674), {:.1}% at the lowest kept \
             sigma{}",
            one * 100.0,
            two * 100.0,
            self.lowest as f64 * 100.0 / n.max(1) as f64,
            if ok { "" } else { "  <- off" }
        );
        (line, ok)
    }
}

#[test]
fn every_reading_s_error_is_honest_on_twelve_drawn_rooms() {
    let mut report = Vec::new();
    let mut failed = false;
    let (mut sure, mut sure_wrong) = (0usize, 0usize);
    let (mut dark_sigma, mut bright_sigma) = (Vec::new(), Vec::new());
    // Axis readings spread evenly (bands, edges): how many, and how many within their spread.
    let (mut even, mut even_in) = ([0usize; 2], [0usize; 2]);
    for k in 0..ROOMS {
        let r = room(k);
        let corr = &r.scan.correspondence;
        // Only readings the greys placed have a near-Gaussian error: the coverage of one and
        // two sigmas is asked of them alone. (The bench once pooled every kind of reading,
        // which asked an even spread for a Gaussian's coverage.)
        let mut fits = Fits::default();
        for (i, truth) in r.truth.iter().enumerate() {
            let Some(e) = error_at(&r.scan.error, corr, i) else {
                continue;
            };
            let p = corr.proj[i];
            let err = [f64::from(p[0]) - truth[0], f64::from(p[1]) - truth[1]];
            // The kind is the larger-sigma axis's; with FLAG_MIXED the other axis is of
            // another kind, not known here, so it is left out (and so is a tie, where the
            // larger axis is not known).
            let mixed = e.reason & FLAG_MIXED != 0;
            if mixed && e.sigma[0] == e.sigma[1] {
                continue;
            }
            let big = usize::from(e.sigma[1] > e.sigma[0]);
            let axes = if mixed { vec![big] } else { vec![0, 1] };
            for a in axes {
                match e.kind() {
                    KIND_FIT => fits.push(err[a], e.sigma[a]),
                    KIND_BAND | KIND_EDGE => {
                        let slot = usize::from(e.kind() == KIND_EDGE);
                        even[slot] += 1;
                        even_in[slot] += usize::from(within_spread(err[a], e.sigma[a]));
                    }
                    other => panic!("a fresh scan has no reading of kind {other}"),
                }
            }
            if e.wrong < 0.01 {
                sure += 1;
                sure_wrong += usize::from(e.is_wrong(err));
            }
            let mean_sigma = 0.5 * (e.sigma[0] + e.sigma[1]);
            if r.dark[i] {
                dark_sigma.push(mean_sigma);
            } else if (i as u32 % r.cw) < r.cw / 3 {
                bright_sigma.push(mean_sigma);
            }
        }
        let (line, ok) = fits.line(k);
        failed |= !ok;
        report.push(line);
    }
    report.push(format!(
        "band readings: {} of {} within sqrt(3) sigma; edge readings: {} of {}",
        even_in[0], even[0], even_in[1], even[1]
    ));
    assert!(
        !failed,
        "coverage off by over 5 points:\n{}",
        report.join("\n")
    );
    // Readings spread evenly lie within their half-width, nearly all of them (a misread bit
    // is the rest). Dark patches and blurred rooms leave bands; a bench with none tests
    // nothing.
    let (n_even, n_in) = (even[0] + even[1], even_in[0] + even_in[1]);
    assert!(
        n_even >= 100,
        "only {n_even} band or edge readings\n{}",
        report.join("\n")
    );
    assert!(
        n_in as f64 >= 0.99 * n_even as f64,
        "band and edge readings outside their spread:\n{}",
        report.join("\n")
    );
    // Readings called under 1 % wrong are wrong in under 1 %.
    assert!(
        sure >= 10_000,
        "only {sure} sure readings\n{}",
        report.join("\n")
    );
    let share = sure_wrong as f64 / sure as f64;
    assert!(
        share < 0.01,
        "{sure_wrong} of {sure} sure readings are wrong ({:.2}%)",
        share * 100.0
    );
    // A patch a quarter as bright reads less surely than the bright wall beside it.
    let (d, b) = (
        quantile(&mut dark_sigma, 0.5),
        quantile(&mut bright_sigma, 0.5),
    );
    assert!(d > b, "dark median sigma {d:.3} px, bright {b:.3} px");
}

#[test]
fn a_three_times_noisier_patch_keeps_honest_coverage_inside_and_outside() {
    let (pw, ph, cw, ch) = (256u32, 128u32, 128u32, 32u32);
    let (x0, y0, sx, sy) = (10.3_f64, 6.2_f64, 1.8_f64, 3.6_f64);
    let (amp, black, base_noise, patch_noise) = (70.0_f64, 15.0_f64, 1.5_f64, 4.5_f64);
    let in_patch = |x: u32| (cw * 2 / 5..cw * 3 / 5).contains(&x);
    let code = GrayCode::new(pw, ph);
    let mut dec = Decoder::new(&code, cw, ch);
    let mut rng = 0x51a7_c0de_f00d_1234u64;
    let mut next_u01 = || -> f64 {
        rng = rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((rng >> 11) as f64) / ((1u64 << 53) as f64)
    };
    let mut gauss = || -> f64 {
        let u1 = next_u01().max(1e-12);
        let u2 = next_u01();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    };
    let noise_map = Gray::from_fn(cw, ch, |x, _| {
        let sigma = if in_patch(x) { patch_noise } else { base_noise };
        crate::graycode::encode_frame_noise(sigma as f32)
    });
    for (f, frame) in code.frames().iter().enumerate() {
        let mut photo = Gray::new(cw, ch);
        for y in 0..ch {
            for x in 0..cw {
                let (px, py) = (x0 + sx * f64::from(x), y0 + sy * f64::from(y));
                let base = match *frame {
                    PatternFrame::White => black + 2.0 * amp,
                    PatternFrame::Black => black,
                    PatternFrame::Bit {
                        axis,
                        bit,
                        inverted,
                    } => {
                        let (p, across) = if axis == Axis::X { (px, sx) } else { (py, sy) };
                        let m = crate::graycode::softread::periodic_wave(p, bit, 1.0, across);
                        black + amp * (1.0 + if inverted { -m } else { m })
                    }
                };
                let n = if in_patch(x) { patch_noise } else { base_noise };
                photo.set(x, y, (base + n * gauss()).round().clamp(0.0, 255.0) as u8);
            }
        }
        dec.add_with_noise(f, &photo, &noise_map);
    }
    let scan = dec.finish(&DecodeSettings::default());
    let corr = &scan.correspondence;
    let (mut inside, mut outside) = (Fits::default(), Fits::default());
    for y in 0..ch {
        for x in 0..cw {
            let i = (y * cw + x) as usize;
            let Some(e) = error_at(&scan.error, corr, i) else {
                continue;
            };
            if e.kind() != KIND_FIT {
                continue;
            }
            let truth = [x0 + sx * f64::from(x), y0 + sy * f64::from(y)];
            let p = corr.proj[i];
            let target = if in_patch(x) {
                &mut inside
            } else {
                &mut outside
            };
            target.push(f64::from(p[0]) - truth[0], e.sigma[0]);
            target.push(f64::from(p[1]) - truth[1], e.sigma[1]);
        }
    }
    let (in_med, out_med) = (
        quantile(&mut inside.claimed, 0.5),
        quantile(&mut outside.claimed, 0.5),
    );
    assert!(
        in_med > out_med * 1.8,
        "noisy patch sigma {in_med:.4} should clearly exceed quiet sigma {out_med:.4}"
    );
    let (in_line, in_ok) = inside.line(0);
    let (out_line, out_ok) = outside.line(1);
    assert!(in_ok, "inside patch coverage off:\n{in_line}");
    assert!(out_ok, "outside patch coverage off:\n{out_line}");
}
