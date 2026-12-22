//! "Surprise me": a whole pet from one number, that always looks good together.
//!
//! Colours are chosen as a set, not one by one: a bright main colour, a second one that sits
//! beside it or is a pale tint of it, and a light from the far side of the colour circle.
//! Parts come from what fits the kind, and it wears at most two things.

use super::look::{PetHat, PetKind, PetLook, PetMade, PetNeck, PetPattern};
use super::{PetConfig, PetPose};

/// Names a surprise can come with.
const NAMES: [&str; 40] = [
    "Pip", "Juno", "Biscuit", "Nova", "Pickle", "Ziggy", "Olive", "Waffle", "Comet", "Mango",
    "Pebble", "Suki", "Toast", "Luna", "Bean", "Dumpling", "Echo", "Fig", "Gizmo", "Honey", "Iggy",
    "Kiwi", "Lolly", "Mochi", "Noodle", "Otto", "Pudding", "Radish", "Sprout", "Tofu", "Umi",
    "Velvet", "Wren", "Yuzu", "Zuzu", "Button", "Clover", "Doodle", "Ember", "Pixel",
];

/// A small seeded generator (`SplitMix64`): the same seed gives the same run everywhere.
#[derive(Debug, Clone)]
pub(super) struct Dice(u64);

impl Dice {
    pub(super) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `lo..hi`.
    pub(super) fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * ((self.next() >> 11) as f64 / (1_u64 << 53) as f64)
    }

    /// True `share` of the time.
    pub(super) fn chance(&mut self, share: f64) -> bool {
        self.between(0.0, 1.0) < share
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> Option<T> {
        let i = self.between(0.0, from.len() as f64) as usize;
        from.get(i.min(from.len().saturating_sub(1))).copied()
    }
}

/// A colour by its place on the colour circle (degrees), how strong and how bright it is.
fn hsv(hue: f64, strength: f64, bright: f64) -> [f32; 3] {
    let h = hue.rem_euclid(360.0) / 60.0;
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h).rem_euclid(6.0);
        let away = k.min(4.0 - k).clamp(0.0, 1.0);
        (bright * (1.0 - strength * away)) as f32
    })
}

/// How strong a colour may be before a projector shows it too dark to read: blues and violets
/// carry the least light, so they are kept paler.
fn strength(hue: f64, wanted: f64) -> f64 {
    let from_blue = ((hue - 250.0 + 180.0).rem_euclid(360.0) - 180.0).abs();
    wanted.min(0.5 + 0.4 * (from_blue / 60.0).min(1.0))
}

/// Main, second and glow colour that belong together.
fn harmony(dice: &mut Dice) -> [[f32; 3]; 3] {
    let hue = dice.between(0.0, 360.0);
    let side = if dice.chance(0.5) { 1.0 } else { -1.0 };
    let wanted = dice.between(0.5, 0.8);
    let main = hsv(hue, strength(hue, wanted), 1.0);
    let second = if dice.chance(0.6) {
        // A pale tint a little to one side: a belly that always goes with the back.
        hsv(hue + side * 18.0, 0.2, 1.0)
    } else {
        let beside = hue + side * dice.between(35.0, 60.0);
        hsv(beside, strength(beside, 0.6), 1.0)
    };
    let across = hue + 180.0 + side * dice.between(0.0, 30.0);
    [main, second, hsv(across, strength(across, 0.7), 1.0)]
}

impl PetConfig {
    /// Makes this a whole new pet out of `seed`: kind, parts, colours, clothes and a name. Its
    /// place, path, size, speed, pose and mood stay as they are; the first Mote starts to live
    /// by itself, as a new pet does.
    pub fn surprise(&mut self, seed: u64) {
        let mut dice = Dice::new(seed);
        if self.look.is_none() {
            let fresh = Self::of_kind(PetKind::Mote);
            (self.pose, self.scale) = (PetPose::Roam, fresh.scale);
        }
        let kind = dice.pick(PetKind::ALL).unwrap_or(PetKind::Mote);
        let [main, second, glow] = harmony(&mut dice);
        self.color[..3].copy_from_slice(&main);
        let mut look = PetLook::of(kind);
        look.second = Some(second);
        look.glow = Some(glow);
        look.name = dice.pick(&NAMES).unwrap_or("Pip").to_string();
        // Mostly the kind's own shape, so it is still that animal.
        if dice.chance(0.3) {
            look.ears = dice.pick(kind.ears());
        }
        if dice.chance(0.4) {
            look.tail = dice.pick(kind.tails());
        }
        look.pattern = Some(if dice.chance(0.65) {
            dice.pick(PetPattern::ALL).unwrap_or(PetPattern::Plain)
        } else {
            PetPattern::Plain
        });
        look.body = dice.between(0.15, 0.85);
        look.made_of = match dice.between(0.0, 1.0) {
            u if u < 0.8 => PetMade::Fur,
            u if u < 0.9 => PetMade::Light,
            _ => PetMade::Neon,
        };
        match dice.between(0.0, 1.0) {
            u if u < 0.25 => look.hat = dice.pick(PetHat::ALL).unwrap_or(PetHat::None),
            u if u < 0.5 => look.neck = dice.pick(kind.necks()).unwrap_or(PetNeck::None),
            u if u < 0.6 => look.glasses = true,
            u if u < 0.7 => {
                look.hat = dice.pick(PetHat::ALL).unwrap_or(PetHat::None);
                look.neck = dice.pick(kind.necks()).unwrap_or(PetNeck::None);
            }
            _ => {}
        }
        self.look = Some(look);
    }
}
