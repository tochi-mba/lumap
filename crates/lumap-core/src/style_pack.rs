//! Ambient style packs: cohesive visual language across every ambient widget,
//! harmonised in perceptual `OKLab` colour space to the room's scanned wall colour.

use serde::{Deserialize, Serialize};

/// One cohesive visual style applied across every ambient widget in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StylePack {
    /// Clean monochrome Swiss typography, hairline strokes, zero glow.
    #[default]
    Minimal,
    /// High-contrast electric cyan/magenta accents with soft neon halo.
    Neon,
    /// Crisp retro LCD amber/teal matrix feel with tabular strokes.
    RetroLcd,
    /// Warm sage/ochre organic curves with gentle breathing shimmer.
    Organic,
    /// Warm sepia ink over dark matte parchment floor for pale walls.
    InkOnPaper,
    /// Curated museum-grade cream ivory and bronze gallery typography.
    Gallery,
    /// A watchmaker's dial: champagne figures and burnished brass hands on obsidian.
    Horology,
    /// For a dark room with a film on: warm tungsten with no blue in it, low glare.
    Cinema,
    /// Ice-white figures with ultraviolet and magenta-amber bloom.
    Synthwave,
}

impl StylePack {
    /// All nine built-in style packs in UI order.
    pub const ALL: [Self; 9] = [
        Self::Minimal,
        Self::Neon,
        Self::RetroLcd,
        Self::Organic,
        Self::InkOnPaper,
        Self::Gallery,
        Self::Horology,
        Self::Cinema,
        Self::Synthwave,
    ];

    /// Stable machine/TOML/parameter identifier.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Neon => "neon",
            Self::RetroLcd => "retro_lcd",
            Self::Organic => "organic",
            Self::InkOnPaper => "ink_on_paper",
            Self::Gallery => "gallery",
            Self::Horology => "horology",
            Self::Cinema => "cinema",
            Self::Synthwave => "synthwave",
        }
    }

    /// Human label shown in the UI and phone remote.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::Neon => "Neon",
            Self::RetroLcd => "Retro LCD",
            Self::Organic => "Organic",
            Self::InkOnPaper => "Ink on paper",
            Self::Gallery => "Gallery",
            Self::Horology => "Horology",
            Self::Cinema => "Cinema",
            Self::Synthwave => "Synthwave",
        }
    }

    /// Parses a pack by machine name or human label (case-insensitive).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        Self::ALL.into_iter().find(|p| p.name() == norm)
    }
}

/// Average room wall colour extracted from the scan's white photo in perceptual `OKLab`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomColour {
    /// Perceptual lightness `L` in `[0, 1]`.
    pub l: f32,
    /// Green-red `OKLab` opponent coordinate `a`.
    pub a: f32,
    /// Blue-yellow `OKLab` opponent coordinate `b`.
    pub b: f32,
    /// Hue angle `atan2(b, a)` in radians.
    pub hue_rad: f32,
    /// Chroma `hypot(a, b)`.
    pub chroma: f32,
}

impl RoomColour {
    /// Converts a single linear/sRGB `[0..=1]` wall colour into [`RoomColour`].
    #[must_use]
    pub fn from_rgb(rgb: [f32; 3]) -> Self {
        let [l, a, b] = srgb_to_oklab(rgb);
        Self {
            l,
            a,
            b,
            hue_rad: b.atan2(a),
            chroma: a.hypot(b),
        }
    }

    /// Samples up to 512 evenly spaced opaque pixels from an RGBA8 image buffer.
    #[must_use]
    pub fn from_rgba_slice(rgba: &[u8]) -> Option<Self> {
        let pixels = rgba.len() / 4;
        if pixels == 0 {
            return None;
        }
        let step = (pixels / 512).max(1);
        let (mut sr, mut sg, mut sb, mut n) = (0.0_f64, 0.0_f64, 0.0_f64, 0usize);
        for chunk in rgba.chunks_exact(4).step_by(step) {
            if chunk[3] < 8 {
                continue;
            }
            sr += f64::from(chunk[0]) / 255.0;
            sg += f64::from(chunk[1]) / 255.0;
            sb += f64::from(chunk[2]) / 255.0;
            n += 1;
        }
        if n == 0 {
            return None;
        }
        Some(Self::from_rgb([
            (sr / n as f64) as f32,
            (sg / n as f64) as f32,
            (sb / n as f64) as f32,
        ]))
    }
}

/// Resolved styling parameters derived from a [`StylePack`] and optional room wall colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PackStyle {
    /// Active pack.
    pub pack: StylePack,
    /// Primary foreground/typography colour `[r, g, b, a]`.
    pub primary: [f32; 4],
    /// Secondary highlight colour `[r, g, b, a]`.
    pub accent: [f32; 4],
    /// Muted tick/subtitle colour `[r, g, b, a]`.
    pub muted: [f32; 4],
    /// Background floor/plate colour `[r, g, b, a]`.
    pub bg_floor: [f32; 4],
    /// Relative type size multiplier.
    pub type_scale: f32,
    /// Relative stroke width multiplier.
    pub stroke_scale: f32,
    /// Soft halo glow strength `[0, 1]`.
    pub glow: f32,
    /// Subtle idle breathing amplitude `[0, 1]`.
    pub shimmer_amp: f32,
    /// Motion entrance hint.
    pub entrance: &'static str,
    /// Alert emphasis colour `[r, g, b, a]`.
    pub alert_color: [f32; 4],
}

impl PackStyle {
    const fn base(pack: StylePack) -> Self {
        match pack {
            StylePack::Minimal => Self {
                pack,
                primary: [0.96, 0.96, 0.95, 1.0],
                accent: [0.78, 0.84, 0.92, 1.0],
                muted: [0.56, 0.58, 0.62, 1.0],
                bg_floor: [0.02, 0.02, 0.03, 0.0],
                type_scale: 1.0,
                stroke_scale: 0.9,
                glow: 0.0,
                shimmer_amp: 0.0,
                entrance: "fade",
                alert_color: [0.96, 0.36, 0.28, 1.0],
            },
            StylePack::Neon => Self {
                pack,
                primary: [0.18, 0.95, 0.92, 1.0],
                accent: [0.98, 0.24, 0.72, 1.0],
                muted: [0.35, 0.66, 0.72, 1.0],
                bg_floor: [0.01, 0.02, 0.04, 0.0],
                type_scale: 1.05,
                stroke_scale: 1.25,
                glow: 0.85,
                shimmer_amp: 0.10,
                entrance: "pulse",
                alert_color: [1.0, 0.22, 0.42, 1.0],
            },
            StylePack::RetroLcd => Self {
                pack,
                primary: [0.98, 0.76, 0.22, 1.0],
                accent: [0.24, 0.88, 0.58, 1.0],
                muted: [0.62, 0.46, 0.16, 1.0],
                bg_floor: [0.03, 0.025, 0.01, 0.18],
                type_scale: 1.0,
                stroke_scale: 1.35,
                glow: 0.25,
                shimmer_amp: 0.02,
                entrance: "step",
                alert_color: [1.0, 0.32, 0.14, 1.0],
            },
            StylePack::Organic => Self {
                pack,
                primary: [0.84, 0.94, 0.78, 1.0],
                accent: [0.95, 0.74, 0.48, 1.0],
                muted: [0.56, 0.68, 0.54, 1.0],
                bg_floor: [0.02, 0.03, 0.02, 0.0],
                type_scale: 1.02,
                stroke_scale: 1.15,
                glow: 0.30,
                shimmer_amp: 0.08,
                entrance: "bloom",
                alert_color: [0.96, 0.54, 0.30, 1.0],
            },
            StylePack::InkOnPaper => Self {
                pack,
                primary: [0.92, 0.84, 0.68, 1.0],
                accent: [0.82, 0.42, 0.26, 1.0],
                muted: [0.62, 0.56, 0.46, 1.0],
                bg_floor: [0.05, 0.04, 0.03, 0.35],
                type_scale: 0.96,
                stroke_scale: 0.85,
                glow: 0.05,
                shimmer_amp: 0.0,
                entrance: "wipe",
                alert_color: [0.86, 0.28, 0.22, 1.0],
            },
            StylePack::Gallery => Self {
                pack,
                primary: [0.97, 0.94, 0.86, 1.0],
                accent: [0.86, 0.70, 0.44, 1.0],
                muted: [0.64, 0.60, 0.54, 1.0],
                bg_floor: [0.02, 0.02, 0.02, 0.0],
                type_scale: 1.04,
                stroke_scale: 1.0,
                glow: 0.15,
                shimmer_amp: 0.03,
                entrance: "fade",
                alert_color: [0.92, 0.42, 0.26, 1.0],
            },
            StylePack::Horology | StylePack::Cinema | StylePack::Synthwave => Self::signature(pack),
        }
    }

    /// The three signature packs: horology, cinema and synthwave.
    const fn signature(pack: StylePack) -> Self {
        match pack {
            StylePack::Horology => Self {
                pack,
                primary: [0.95, 0.88, 0.72, 1.0],
                accent: [0.80, 0.62, 0.34, 1.0],
                muted: [0.58, 0.52, 0.42, 1.0],
                bg_floor: [0.015, 0.015, 0.02, 0.0],
                type_scale: 1.0,
                stroke_scale: 0.95,
                glow: 0.10,
                shimmer_amp: 0.0,
                entrance: "fade",
                alert_color: [0.90, 0.38, 0.24, 1.0],
            },
            // No blue at all: the eye adapted to a dark film room is not dazzled, and nothing
            // cold lands on the screen beside the picture.
            StylePack::Cinema => Self {
                pack,
                primary: [0.98, 0.74, 0.40, 1.0],
                accent: [0.90, 0.46, 0.14, 1.0],
                muted: [0.56, 0.40, 0.20, 1.0],
                bg_floor: [0.02, 0.012, 0.0, 0.0],
                type_scale: 1.0,
                stroke_scale: 1.0,
                glow: 0.0,
                shimmer_amp: 0.0,
                entrance: "fade",
                alert_color: [0.92, 0.30, 0.10, 1.0],
            },
            StylePack::Synthwave => Self {
                pack,
                primary: [0.86, 0.94, 1.0, 1.0],
                accent: [1.0, 0.32, 0.74, 1.0],
                muted: [0.56, 0.42, 0.92, 1.0],
                bg_floor: [0.03, 0.01, 0.06, 0.0],
                type_scale: 1.04,
                stroke_scale: 1.15,
                glow: 0.70,
                shimmer_amp: 0.06,
                entrance: "pulse",
                alert_color: [1.0, 0.62, 0.20, 1.0],
            },
            _ => Self::base(StylePack::Minimal),
        }
    }

    /// Resolves `pack`, harmonising hues against `room` in `OKLab` while guaranteeing lightness contrast.
    #[must_use]
    pub fn resolve(pack: StylePack, room: Option<RoomColour>) -> Self {
        let base = Self::base(pack);
        let Some(room) = room else {
            return base;
        };
        let harmonise =
            |rgba: [f32; 4], shift_rad: f32, pull: f32, min_l: f32, min_l_gap: f32| -> [f32; 4] {
                let [mut l, a, b] = srgb_to_oklab([rgba[0], rgba[1], rgba[2]]);
                let c = a.hypot(b);
                let h = b.atan2(a);
                let target_h = room.hue_rad + shift_rad;
                let dh = (target_h - h + std::f32::consts::PI)
                    .rem_euclid(2.0 * std::f32::consts::PI)
                    - std::f32::consts::PI;
                let mut new_h = h + dh * pull * room.chroma.clamp(0.0, 0.18) / 0.18;
                if room.l > 0.55 {
                    // Additive projectors cannot project black: never darken foreground on pale
                    // walls. Keep lightness bright and only nudge hue away from coloured-wall clash.
                    if l < min_l {
                        l = min_l.clamp(0.18, 0.98);
                    }
                    if room.chroma > 0.06 {
                        let clash = (new_h - room.hue_rad + std::f32::consts::PI)
                            .rem_euclid(2.0 * std::f32::consts::PI)
                            - std::f32::consts::PI;
                        if clash.abs() < 0.45 {
                            let sign = if clash >= 0.0 { 1.0 } else { -1.0 };
                            new_h = room.hue_rad + sign * 0.45;
                        }
                    }
                    let mut cur_c = c;
                    let mut out_rgb = oklab_to_srgb([l, cur_c * new_h.cos(), cur_c * new_h.sin()]);
                    for _ in 0..8 {
                        if srgb_to_oklab(out_rgb)[0] >= min_l - 0.01 {
                            break;
                        }
                        cur_c *= 0.72;
                        out_rgb = oklab_to_srgb([l, cur_c * new_h.cos(), cur_c * new_h.sin()]);
                    }
                    return [out_rgb[0], out_rgb[1], out_rgb[2], rgba[3]];
                }
                // Guarantee perceptual lightness separation from dark walls.
                if (l - room.l).abs() < min_l_gap {
                    l = (room.l + min_l_gap).clamp(0.18, 0.98);
                }
                // Soft gamut-fit in OKLab so sRGB clamping never pushes lightness back into the wall.
                let mut cur_c = c;
                let mut out_rgb = oklab_to_srgb([l, cur_c * new_h.cos(), cur_c * new_h.sin()]);
                for _ in 0..8 {
                    let actual_l = srgb_to_oklab(out_rgb)[0];
                    if (actual_l - room.l).abs() >= min_l_gap {
                        break;
                    }
                    cur_c *= 0.72;
                    out_rgb = oklab_to_srgb([l, cur_c * new_h.cos(), cur_c * new_h.sin()]);
                }
                [out_rgb[0], out_rgb[1], out_rgb[2], rgba[3]]
            };
        Self {
            primary: harmonise(base.primary, 0.0, 0.25, 0.80, 0.40),
            accent: harmonise(base.accent, 0.65, 0.45, 0.65, 0.28),
            muted: harmonise(base.muted, 0.25, 0.30, 0.50, 0.20),
            ..base
        }
    }
}

fn srgb_to_linear(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    if u <= 0.040_45 {
        u / 12.92
    } else {
        ((u + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    if u <= 0.003_130_8 {
        12.92 * u
    } else {
        1.055 * u.powf(1.0 / 2.4) - 0.055
    }
}

/// Converts gamma-encoded sRGB `[0..=1]` to perceptual `OKLab` `[L, a, b]`.
#[must_use]
pub fn srgb_to_oklab(rgb: [f32; 3]) -> [f32; 3] {
    let r = srgb_to_linear(rgb[0]);
    let g = srgb_to_linear(rgb[1]);
    let b = srgb_to_linear(rgb[2]);

    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;

    let l_ = l.max(0.0).cbrt();
    let m_ = m.max(0.0).cbrt();
    let s_ = s.max(0.0).cbrt();

    [
        0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    ]
}

/// Converts perceptual `OKLab` `[L, a, b]` back to clamped sRGB `[0..=1]`.
#[must_use]
pub fn oklab_to_srgb(lab: [f32; 3]) -> [f32; 3] {
    let [cap_l, a, b] = lab;
    let l_ = cap_l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = cap_l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = cap_l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let bl = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;

    [linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(bl)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_round_trip_is_accurate_for_display_colours() {
        for rgb in [
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
            [0.85, 0.25, 0.15],
            [0.12, 0.62, 0.78],
            [0.45, 0.72, 0.38],
        ] {
            let back = oklab_to_srgb(srgb_to_oklab(rgb));
            for i in 0..3 {
                assert!(
                    (back[i] - rgb[i]).abs() < 1e-4,
                    "channel {i} mismatch for {rgb:?}: {back:?}"
                );
            }
        }
    }

    #[test]
    fn room_harmonisation_maintains_contrast_and_distinct_packs() {
        let dark_room = RoomColour::from_rgb([0.12, 0.15, 0.22]);
        let pale_room = RoomColour::from_rgb([0.85, 0.80, 0.72]);
        let mut primaries = Vec::new();
        for pack in StylePack::ALL {
            let d = PackStyle::resolve(pack, Some(dark_room));
            let p = PackStyle::resolve(pack, Some(pale_room));
            let dl = srgb_to_oklab([d.primary[0], d.primary[1], d.primary[2]])[0];
            let pl = srgb_to_oklab([p.primary[0], p.primary[1], p.primary[2]])[0];
            let pa_l = srgb_to_oklab([p.accent[0], p.accent[1], p.accent[2]])[0];
            assert!(
                (dl - dark_room.l).abs() >= 0.38,
                "{pack:?} dark contrast too low: {dl} vs {}",
                dark_room.l
            );
            assert!(
                pl >= 0.79,
                "{pack:?} pale wall must keep primary bright, got {pl}"
            );
            assert!(
                pa_l >= 0.64,
                "{pack:?} pale wall must keep accent bright, got {pa_l}"
            );
            primaries.push((pack, d.primary, d.stroke_scale, d.glow));
        }
        // Every pack resolves to its own distinct signature.
        for i in 0..primaries.len() {
            for j in (i + 1)..primaries.len() {
                assert_ne!(
                    (primaries[i].1, primaries[i].2, primaries[i].3),
                    (primaries[j].1, primaries[j].2, primaries[j].3)
                );
            }
        }
    }

    #[test]
    fn parse_handles_names_and_labels() {
        for pack in StylePack::ALL {
            assert_eq!(StylePack::parse(pack.name()), Some(pack));
            assert_eq!(StylePack::parse(pack.label()), Some(pack));
        }
        assert_eq!(StylePack::parse("unknown-pack"), None);
    }

    #[test]
    fn cinema_has_no_blue_and_the_new_packs_have_their_own_light() {
        let cinema = PackStyle::resolve(StylePack::Cinema, None);
        for c in [
            cinema.primary,
            cinema.accent,
            cinema.muted,
            cinema.alert_color,
        ] {
            assert!(c[2] < c[0] * 0.5, "{c:?} keeps blue under half the red");
        }
        assert!(
            cinema.glow <= 0.0 && cinema.shimmer_amp <= 0.0,
            "no glare, no shimmer"
        );
        let synth = PackStyle::resolve(StylePack::Synthwave, None);
        assert!(synth.glow > 0.5, "synthwave blooms");
        assert!(synth.primary[2] >= synth.primary[0], "ice white leans cold");
        let horology = PackStyle::resolve(StylePack::Horology, None);
        assert!(
            horology.primary[0] > horology.primary[2],
            "champagne leans warm"
        );
        // A pale wall in a lit room: every new pack still stands off it in lightness.
        let pale = RoomColour::from_rgb([0.92, 0.90, 0.86]);
        for pack in [StylePack::Horology, StylePack::Cinema, StylePack::Synthwave] {
            let s = PackStyle::resolve(pack, Some(pale));
            for (c, gap) in [(s.primary, 0.38), (s.accent, 0.26), (s.muted, 0.18)] {
                let l = srgb_to_oklab([c[0], c[1], c[2]])[0];
                assert!(
                    (l - pale.l).abs() >= gap,
                    "{pack:?} {c:?}: {l} vs {}",
                    pale.l
                );
            }
        }
    }
}
