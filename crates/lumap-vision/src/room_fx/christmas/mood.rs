//! The colours of each mood: a few that belong together, on black.

use super::canvas::Rgb;
use super::thicket::CHANNELS;
use lumap_core::project::ChristmasMood;

/// The colours the room is dressed in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Palette {
    /// The bulbs, a colour for each group of them.
    pub(super) lights: [Rgb; CHANNELS],
    /// The needles by the light of the bulbs, and by themselves.
    pub(super) needle: Rgb,
    pub(super) own: Rgb,
    pub(super) star: Rgb,
    pub(super) snow: Rgb,
    pub(super) ice: Rgb,
    pub(super) baubles: [Rgb; 4],
    pub(super) berry: Rgb,
    /// The bow on the wreath.
    pub(super) bow: Rgb,
    /// How much snow lies on the needles.
    pub(super) frost: f32,
    /// The paper and the ribbon of each present.
    pub(super) presents: [(Rgb, Rgb); 3],
}

const GOLDEN: Palette = Palette {
    lights: [
        [1.0, 0.60, 0.20],
        [1.0, 0.68, 0.28],
        [1.0, 0.50, 0.13],
        [1.0, 0.74, 0.36],
        [1.0, 0.58, 0.18],
        [1.0, 0.64, 0.24],
    ],
    needle: [0.085, 0.245, 0.075],
    own: [0.004, 0.034, 0.017],
    star: [1.0, 0.80, 0.42],
    snow: [0.62, 0.74, 1.0],
    ice: [0.60, 0.80, 1.0],
    baubles: [
        [0.80, 0.05, 0.04],
        [1.0, 0.60, 0.16],
        [0.55, 0.02, 0.05],
        [0.95, 0.70, 0.30],
    ],
    berry: [0.95, 0.07, 0.05],
    bow: [0.85, 0.05, 0.05],
    frost: 0.35,
    presents: [
        ([0.70, 0.04, 0.05], [1.0, 0.74, 0.34]),
        ([0.05, 0.34, 0.17], [1.0, 0.80, 0.50]),
        ([0.95, 0.62, 0.22], [0.75, 0.05, 0.06]),
    ],
};

const COLOURED: Palette = Palette {
    lights: [
        [1.0, 0.10, 0.06],
        [0.10, 0.85, 0.20],
        [1.0, 0.55, 0.08],
        [0.12, 0.34, 1.0],
        [1.0, 0.70, 0.30],
        [1.0, 0.16, 0.42],
    ],
    needle: [0.14, 0.34, 0.13],
    own: [0.005, 0.042, 0.022],
    baubles: [
        [0.80, 0.05, 0.04],
        [1.0, 0.60, 0.16],
        [0.08, 0.22, 0.75],
        [0.06, 0.45, 0.18],
    ],
    ..GOLDEN
};

const ICY: Palette = Palette {
    lights: [
        [0.72, 0.86, 1.0],
        [0.86, 0.93, 1.0],
        [0.56, 0.76, 1.0],
        [1.0, 0.80, 0.52],
        [0.64, 0.82, 1.0],
        [0.78, 0.88, 1.0],
    ],
    needle: [0.10, 0.20, 0.22],
    own: [0.006, 0.022, 0.036],
    star: [1.0, 0.84, 0.55],
    snow: [0.74, 0.86, 1.0],
    ice: [0.58, 0.82, 1.0],
    baubles: [
        [0.55, 0.70, 0.85],
        [0.85, 0.90, 0.98],
        [0.30, 0.48, 0.80],
        [0.95, 0.78, 0.48],
    ],
    berry: [0.75, 0.86, 1.0],
    bow: [0.86, 0.90, 1.0],
    frost: 1.0,
    presents: [
        ([0.12, 0.20, 0.62], [0.95, 0.82, 0.52]),
        ([0.60, 0.72, 0.84], [0.95, 0.80, 0.48]),
        ([0.28, 0.50, 0.82], [0.86, 0.92, 1.0]),
    ],
};

/// The colour the effect has when a show does not say: at it, a mood is as painted.
const USUAL: Rgb = [1.0, 0.94, 0.86];

impl Palette {
    /// The colours of `mood`, the lights and the star drawn a little toward the show's `tint`.
    pub(super) fn of(mood: ChristmasMood, tint: Rgb) -> Self {
        let mut out = match mood {
            ChristmasMood::Golden => GOLDEN,
            ChristmasMood::Coloured => COLOURED,
            ChristmasMood::Icy => ICY,
        };
        let pull: Rgb = std::array::from_fn(|i| 0.3 + 0.7 * (tint[i] / USUAL[i]).min(1.2));
        for c in out.lights.iter_mut().chain([&mut out.star]) {
            for (v, p) in c.iter_mut().zip(pull) {
                *v = (*v * p).min(1.0);
            }
        }
        out
    }
}
