#![allow(clippy::unwrap_used, clippy::cast_precision_loss, clippy::float_cmp)]

use super::*;

/// A `w` by `h` picture drawn pixel by pixel.
fn picture(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = f(x, y);
            out.extend_from_slice(&[r, g, b, 255]);
        }
    }
    out
}

/// A red apple on a white table.
fn apple() -> Vec<u8> {
    picture(64, 64, |x, y| {
        let (dx, dy) = (x as f32 - 32.0, y as f32 - 32.0);
        if dx.hypot(dy) < 18.0 {
            [200, 20, 25]
        } else {
            [245, 245, 245]
        }
    })
}

/// A grey photo: a soft gradient with no colour in it.
fn grey() -> Vec<u8> {
    #[allow(clippy::cast_possible_truncation)]
    picture(64, 48, |x, y| {
        let v = (40 + x * 2 + y) as u8;
        [v, v, v]
    })
}

/// A rainbow: six bands of saturated colour.
fn rainbow() -> Vec<u8> {
    const BANDS: [[u8; 3]; 6] = [
        [230, 30, 30],
        [240, 140, 20],
        [235, 220, 30],
        [30, 190, 60],
        [30, 90, 230],
        [140, 40, 200],
    ];
    picture(96, 32, |x, _| BANDS[(x / 16) as usize])
}

fn hue_of(rgb: [u8; 3]) -> f32 {
    lch(from_rgb8(rgb)).2
}

#[test]
fn the_palette_is_the_same_every_time() {
    let a = palette(&rainbow(), 96, 32);
    let b = palette(&rainbow(), 96, 32);
    assert_eq!(a, b);
    let points: Vec<(Lab, f32)> = (0..200)
        .map(|i| {
            let t = i as f32 / 200.0;
            ([t, (t * 7.0).sin() * 0.1, (t * 3.0).cos() * 0.1], 1.0 + t)
        })
        .collect();
    assert_eq!(kmeans(&points, K), kmeans(&points, K));
    let shares: f32 = kmeans(&points, K).iter().map(|s| s.share).sum();
    assert!((shares - 1.0).abs() < 1e-4, "shares cover the picture");
    assert!(kmeans(&[], K).is_empty());
}

#[test]
fn a_red_apple_on_white_has_a_red_accent() {
    let c = palette(&apple(), 64, 64);
    let accent = c.accent();
    let (_, chroma, h) = lch(accent.lab);
    assert!(chroma > 0.15, "{accent:?}");
    assert!(hue_distance(h, hue_of([200, 20, 25])) < 10.0, "{h}");
    assert!(accent.share > 0.15 && accent.share < 0.4, "{accent:?}");
    assert!(c.edge[0] > 0.9, "the white table is the edge: {:?}", c.edge);
    // One hue on white: the answer is its complement.
    assert_eq!(c.auto_rule(), FrameHarmony::Complementary);
}

#[test]
fn a_grey_photo_has_no_hue_and_takes_the_fallback() {
    let c = palette(&grey(), 64, 48);
    assert!(lch(c.accent().lab).1 < ACHROMATIC);
    assert_eq!(c.hues, 0);
    assert_eq!(c.auto_rule(), FrameHarmony::Complementary);
    let colours = frame_colours(&c, FrameHarmony::Auto, 1.0, 70.0);
    let (_, fc, fh) = lch(colours.frame);
    assert!(fc > 0.03, "still a colour: {fc}");
    assert!(hue_distance(fh, 250.0) < 3.0, "opposite the fallback: {fh}");
}

#[test]
fn a_rainbow_is_busy_and_framed_analogous() {
    let c = palette(&rainbow(), 96, 32);
    assert!(c.hues >= 3, "{c:?}");
    assert!(c.mean_chroma > 0.1);
    assert_eq!(c.auto_rule(), FrameHarmony::Analogous);
    assert!(lch(c.accent().lab).1 > 0.12);
}

#[test]
fn each_rule_turns_the_hue_its_own_way() {
    let close = |a: f32, b: f32| hue_distance(a, b) < 1e-3;
    let [a, b] = harmony_hues(FrameHarmony::Complementary, 20.0);
    assert!(close(a, 200.0) && close(b, 200.0));
    let [a, b] = harmony_hues(FrameHarmony::Analogous, 20.0);
    assert!(close(a, 50.0) && close(b, 350.0));
    let [a, b] = harmony_hues(FrameHarmony::Split, 20.0);
    assert!(close(a, 170.0) && close(b, 230.0));
    // And the frame really is at that hue (its chroma brought into gamut keeps it).
    let c = palette(&apple(), 64, 64);
    let h = lch(c.accent().lab).2;
    for (rule, turns) in [
        (FrameHarmony::Complementary, [180.0, 180.0]),
        (FrameHarmony::Analogous, [30.0, -30.0]),
        (FrameHarmony::Split, [150.0, -150.0]),
    ] {
        let colours = frame_colours(&c, rule, 1.0, 0.0);
        assert_eq!(colours.rule, rule);
        let fh = lch(colours.frame).2;
        assert!(
            turns.iter().any(|t| hue_distance(fh, h + t) < 1.0),
            "{rule:?}: accent {h}, frame {fh}"
        );
    }
}

#[test]
fn the_gamut_clamp_keeps_lightness_and_hue() {
    for l in [0.1, 0.3, 0.5, 0.7, 0.9, 0.98] {
        for step in 0..12 {
            let h = step as f32 * 30.0;
            let lab = from_lch(l, 0.4, h);
            assert!(!in_gamut(lab), "0.4 chroma is out of sRGB");
            let fitted = gamut_clamp(lab);
            assert!(in_gamut(fitted), "{l} {h}");
            let (fl, fc, fh) = lch(fitted);
            assert!((fl - l).abs() < 1e-6);
            if fc > 1e-3 {
                assert!(hue_distance(fh, h) < 0.01, "{l} {h}: {fh}");
            }
            // As much chroma as fits: a little more is out.
            assert!(!in_gamut(from_lch(l, fc + 0.01, h)), "{l} {h}");
        }
    }
    let inside = from_lch(0.6, 0.05, 120.0);
    assert_eq!(gamut_clamp(inside), inside);
}

#[test]
fn the_frame_stands_apart_from_the_edge_and_the_wall() {
    let mut c = palette(&apple(), 64, 64);
    for edge_l in 0..=20 {
        for h in [0.0, 90.0, 180.0, 270.0] {
            c.edge = from_lch(edge_l as f32 / 20.0, 0.08, h);
            for rule in FrameHarmony::ALL {
                for cap in [1.0, cap_scale(0.6)] {
                    let f = frame_colours(&c, rule, cap, 70.0);
                    let edge = c.edge.map(|v| v * cap);
                    assert!(
                        delta_e(f.frame, edge) >= MIN_DELTA_E,
                        "{rule:?} edge {edge:?}: {:?}",
                        f.frame
                    );
                    assert!(contrast(luminance(f.frame), 0.0) >= CONTRAST);
                    assert!(in_gamut(f.frame) && in_gamut(f.mat) && in_gamut(f.words));
                }
            }
        }
    }
}

#[test]
fn the_mat_is_a_tinted_neutral_and_the_words_share_the_frames_hue() {
    let c = palette(&apple(), 64, 64);
    let f = frame_colours(&c, FrameHarmony::Complementary, 1.0, 0.0);
    let (ml, mc, mh) = lch(f.mat);
    assert!(mc > 0.005 && mc <= 0.021, "low chroma: {mc}");
    assert!(
        hue_distance(mh, lch(c.accent().lab).2) < 1.0,
        "toward the accent"
    );
    assert!(ml < 0.3);
    let (wl, _, wh) = lch(f.words);
    let (fl, _, fh) = lch(f.frame);
    assert!(hue_distance(wh, fh) < 1.0, "the frame's hue: {wh} {fh}");
    assert!(wl > fl && wl >= 0.86, "lifted for legibility");
}

#[test]
fn the_brightness_cap_keeps_hue_and_saturation() {
    let table = cap_table(0.6);
    assert_eq!(table[255], 153, "white goes to the cap");
    assert_eq!(table[0], 0);
    let s = cap_scale(0.6);
    for rgb in [
        [200u8, 60, 40],
        [40, 160, 220],
        [90, 200, 70],
        [250, 210, 30],
    ] {
        let capped = rgb.map(|v| table[v as usize]);
        let (l0, c0, h0) = lch(from_rgb8(rgb));
        let (l1, c1, h1) = lch(from_rgb8(capped));
        assert!(hue_distance(h0, h1) < 1.5, "{rgb:?}: {h0} {h1}");
        assert!((l1 / l0 - s).abs() < 0.01, "lightness scaled: {l0} {l1}");
        assert!(((c1 / l1) - (c0 / l0)).abs() < 0.02, "saturation kept");
    }
}

#[test]
fn the_lift_spreads_lightness_and_keeps_hue() {
    let mut px = vec![200, 60, 40, 255, 60, 60, 60, 255, 30, 30, 30, 0];
    let before = px.clone();
    let mean = mean_lightness(&px);
    lift(&mut px, mean);
    let l = |p: &[u8]| from_rgb8([p[0], p[1], p[2]])[0];
    assert!(l(&px[0..4]) > l(&before[0..4]), "light gets lighter");
    assert!(l(&px[4..8]) < l(&before[4..8]), "dark gets darker");
    assert!(hue_distance(hue_of([px[0], px[1], px[2]]), hue_of([200, 60, 40])) < 2.0);
    assert_eq!(&px[8..12], &before[8..12], "clear pixels are left");
}
