//! The colour sums of Borrow a Colour: linear light, `OKLab` for what an eye calls close and for
//! a blend that goes through hue, a colour made fit to be light on a wall, and the plain word
//! for a colour.

/// The most any channel of a lit colour is raised to by a full Boost.
const FULL: f32 = 1.0;
/// Below this chroma a colour has no hue worth keeping: a blend takes the other colour's.
/// In `OKLab` a grey card under a warm lamp reads about 0.02.
const NO_HUE: f32 = 0.03;

/// `v` between `lo` and `hi`, or `fallback` when it is not a number.
pub(super) fn clamp_finite(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

/// A colour with every channel in `0..=1`.
pub(super) fn clamp_rgb(rgb: [f32; 3]) -> [f32; 3] {
    rgb.map(|c| clamp_finite(c, 0.0, 1.0, 0.0))
}

/// One sRGB channel as linear light.
#[must_use]
pub fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// One channel of linear light as sRGB.
#[must_use]
pub fn to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Linear light in `OKLab`.
#[must_use]
pub fn linear_to_oklab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// `OKLab` as linear light, which may fall outside `0..=1` when no such light can be made.
#[must_use]
pub fn oklab_to_linear([l, a, b]: [f32; 3]) -> [f32; 3] {
    let lc = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let mc = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let sc = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * lc - 3.307_711_6 * mc + 0.230_969_94 * sc,
        -1.268_438 * lc + 2.609_757_4 * mc - 0.341_319_38 * sc,
        -0.004_196_086_3 * lc - 0.703_418_6 * mc + 1.707_614_7 * sc,
    ]
}

/// How far apart two `OKLab` colours are.
#[must_use]
pub fn oklab_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The way from `a` to `b` (both linear light) at `t`, round the hue circle by its shorter
/// side: yellow to blue goes through green, never through the grey a straight blend makes.
/// A colour with no hue of its own takes the other one's, so white to red never passes green.
#[must_use]
pub fn through_hue(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = clamp_finite(t, 0.0, 1.0, 0.0);
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    let (la, lb) = (linear_to_oklab(a), linear_to_oklab(b));
    let (ca, cb) = (la[1].hypot(la[2]), lb[1].hypot(lb[2]));
    let (mut ha, mut hb) = (la[2].atan2(la[1]), lb[2].atan2(lb[1]));
    if ca < NO_HUE {
        ha = hb;
    } else if cb < NO_HUE {
        hb = ha;
    }
    let turn =
        (hb - ha + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let hue = ha + turn * t;
    in_gamut(la[0] + (lb[0] - la[0]) * t, ca + (cb - ca) * t, hue)
}

/// The colour of lightness `l`, chroma `c` and hue `h`, its chroma brought in until light can
/// make it: the hue and the lightness stay.
fn in_gamut(l: f32, c: f32, h: f32) -> [f32; 3] {
    let at = |c: f32| oklab_to_linear([l, c * h.cos(), c * h.sin()]);
    let fits = |rgb: [f32; 3]| rgb.iter().all(|v| (-1e-4..=1.000_1).contains(v));
    let full = at(c);
    if fits(full) {
        return clamp_rgb(full);
    }
    let (mut lo, mut hi) = (0.0, c);
    for _ in 0..12 {
        let mid = 0.5 * (lo + hi);
        if fits(at(mid)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    clamp_rgb(at(lo))
}

/// A thing's colour (sRGB, `0..=1`) as linear light for a wall. A thing is never as bright as a
/// lamp, so a plum put on a wall as it is would be a dim smudge: `boost_pct` raises the whole
/// colour towards full light (at 100 its strongest channel is full), and takes out some of the
/// white mixed into it. Hue is kept, and at 0 the light is just the thing.
#[must_use]
pub fn as_light(rgb: [f32; 3], boost_pct: f32) -> [f32; 3] {
    let boost = clamp_finite(boost_pct, 0.0, 100.0, 50.0) / 100.0;
    let lin = clamp_rgb(rgb).map(to_linear);
    let top = lin[0].max(lin[1]).max(lin[2]);
    if top <= 1e-5 {
        return [0.0; 3];
    }
    let low = lin[0].min(lin[1]).min(lin[2]);
    // A grey has nothing but white in it: only what has a colour gives its white up.
    let vivid = 1.0 - low / top;
    let purer = lin.map(|v| v - low * 0.6 * boost * vivid);
    let peak = purer[0].max(purer[1]).max(purer[2]).max(1e-5);
    let aim = top + (FULL - top) * boost.sqrt();
    clamp_rgb(purer.map(|v| v / peak * aim))
}

/// Hue in degrees, saturation and value of an sRGB colour.
pub(super) fn rgb_to_hsv([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    (h.rem_euclid(360.0), s, max)
}

/// The plain word for a colour, as somebody in the room would say it.
#[must_use]
pub fn name_colour(rgb: [f32; 3]) -> &'static str {
    let (h, s, v) = rgb_to_hsv(clamp_rgb(rgb));
    if v < 0.10 {
        return "black";
    }
    if s < 0.14 {
        return if v > 0.78 { "white" } else { "grey" };
    }
    if !(15.0..335.0).contains(&h) {
        return if s < 0.5 && v > 0.7 {
            "pink"
        } else if v < 0.68 {
            "crimson"
        } else {
            "red"
        };
    }
    match h {
        h if h < 41.0 && v < 0.55 => "brown",
        h if h < 41.0 => "orange",
        h if h < 72.0 => "yellow",
        h if h < 165.0 => "green",
        h if h < 195.0 => "turquoise",
        h if h < 255.0 => "blue",
        h if h < 300.0 => "purple",
        _ => "pink",
    }
}

/// `0..=1` sRGB as lowercase `#rrggbb`.
#[must_use]
pub fn rgb_to_hex(rgb: [f32; 3]) -> String {
    let [r, g, b] = clamp_rgb(rgb).map(|v| (v * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}
