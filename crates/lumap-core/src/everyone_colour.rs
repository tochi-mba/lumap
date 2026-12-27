//! **A colour for everyone**: assigns steady, numbered colours to up to six people at once
//! (hands, controllers, or bodies) and up to four torch spots, without recognising anybody or
//! writing any guest data to disk.
//!
//! Always reads from [`crate::arcade::player_rgb`] (the one canonical list of player colours)
//! and never derives `Serialize` or `Deserialize`, guaranteeing nothing about a guest can ever
//! be saved in a show file or settings. A hand that leaves and returns within
//! [`RETURN_GRACE_SECS`] (3 s) near where it left keeps its colour; after that it receives a
//! new seat. When a seventh person arrives, the seat that left longest ago is reused calmly.

use crate::arcade::player_rgb;
use crate::borrow_colour::colour::{linear_to_oklab, name_colour, oklab_dist, to_linear};
use crate::geom::Vec2;

/// Maximum simultaneous people/hands with distinct colours.
pub const MAX_GUESTS: usize = 6;
/// Maximum simultaneous torch spots tracked by nearest place.
pub const MAX_TORCH_SPOTS: usize = 4;
/// Seconds a departed hand keeps its colour when returning near its last position.
pub const RETURN_GRACE_SECS: f64 = 3.0;
/// Default normalised distance (`0..=1` frame units) within which a returning hand matches.
pub const DEFAULT_REJOIN_RADIUS: f64 = 0.18;

/// Card line explaining how many people can paint together.
pub const SIX_COLOURS_NOTE: &str = "Up to six people at once, each with a colour.";
/// Card line shown when all six colour seats are currently occupied.
pub const ALL_SIX_IN_USE: &str = "Six colours are in use";
/// Privacy notice shown on the hand paint card and guide.
pub const PRIVACY_LINE: &str = "lumap tells people apart only while they are in the picture. It does not know who anybody is and keeps nothing when they leave.";

/// Simulated colour-vision model used to check wall colour separability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisionKind {
    /// Typical trichromatic vision.
    Normal,
    /// Green-weak / green-blind (deuteranopia approximation).
    Deuteranopia,
    /// Red-weak / red-blind (protanopia approximation).
    Protanopia,
}

/// Returns the first six canonical player colours from [`player_rgb`].
#[must_use]
pub fn six_guest_colours() -> [[u8; 3]; MAX_GUESTS] {
    std::array::from_fn(|i| player_rgb((i + 1) as u8))
}

/// Plain spoken label combining seat number and colour word (e.g. `"1 orange"`).
#[must_use]
pub fn seat_label(seat: u8, rgb: [u8; 3]) -> String {
    let f = [
        f32::from(rgb[0]) / 255.0,
        f32::from(rgb[1]) / 255.0,
        f32::from(rgb[2]) / 255.0,
    ];
    format!("{seat} {}", name_colour(f))
}

/// Projects an 8-bit sRGB colour into simulated linear `OKLab` under `vision`.
#[must_use]
pub fn simulated_oklab(rgb: [u8; 3], vision: VisionKind) -> [f32; 3] {
    let r = to_linear(f32::from(rgb[0]) / 255.0);
    let g = to_linear(f32::from(rgb[1]) / 255.0);
    let b = to_linear(f32::from(rgb[2]) / 255.0);
    let lin = match vision {
        VisionKind::Normal => [r, g, b],
        // Vienot 1999 linear-RGB approximations for dichromatic confusion axes.
        VisionKind::Deuteranopia => [
            (0.625 * r + 0.375 * g).clamp(0.0, 1.0),
            (0.700 * r + 0.300 * g).clamp(0.0, 1.0),
            b,
        ],
        VisionKind::Protanopia => [
            (0.567 * r + 0.433 * g).clamp(0.0, 1.0),
            (0.558 * r + 0.442 * g).clamp(0.0, 1.0),
            b,
        ],
    };
    linear_to_oklab(lin)
}

/// Minimum pairwise `OKLab` distance across `colours` under `vision`.
#[must_use]
pub fn min_pair_distance(colours: &[[u8; 3]], vision: VisionKind) -> f32 {
    if colours.len() < 2 {
        return f32::INFINITY;
    }
    let mut best = f32::INFINITY;
    for i in 0..colours.len() {
        let a = simulated_oklab(colours[i], vision);
        for &cb in &colours[(i + 1)..] {
            let d = oklab_dist(a, simulated_oklab(cb, vision));
            best = best.min(d);
        }
    }
    best
}

/// True when two colours look nearly identical in brightness and hue under deuteranopia.
#[must_use]
pub fn has_red_green_clash(a: [u8; 3], b: [u8; 3]) -> bool {
    let la = simulated_oklab(a, VisionKind::Deuteranopia);
    let lb = simulated_oklab(b, VisionKind::Deuteranopia);
    (la[0] - lb[0]).abs() < 0.08 && oklab_dist(la, lb) < 0.12
}

/// Live transient source id for one person or input in the current picture.
///
/// Intentionally does not implement `Serialize` or `Deserialize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuestKey {
    /// Followed hand track number.
    Hand(u32),
    /// Connected controller index.
    Controller(u32),
    /// Followed person track number.
    Person(u32),
}

/// Assigned colour seat returned for one visible guest.
#[derive(Debug, Clone, PartialEq)]
pub struct GuestSeat {
    /// Seat number `1..=6` (shown beside the dot in the editor camera view).
    pub seat: u8,
    /// Canonical colour from [`player_rgb`].
    pub rgb: [u8; 3],
    /// Live key currently occupying this seat.
    pub key: GuestKey,
    /// Last observed normalised position (`0..=1`).
    pub last_pos: Vec2,
    /// Spoken/printed editor label (e.g. `"1 orange"`).
    pub label: String,
}

#[derive(Debug, Clone, Copy)]
struct SeatSlot {
    seat: u8,
    rgb: [u8; 3],
    key: Option<GuestKey>,
    active: bool,
    last_pos: Vec2,
    last_seen: f64,
}

/// In-memory colour allocator for up to six simultaneous people.
///
/// Holds no persistent identity and intentionally does not derive `Serialize`/`Deserialize`.
#[derive(Debug, Clone)]
pub struct GuestPalette {
    rejoin_radius: f64,
    slots: [SeatSlot; MAX_GUESTS],
}

impl Default for GuestPalette {
    fn default() -> Self {
        Self::new(DEFAULT_REJOIN_RADIUS)
    }
}

impl GuestPalette {
    /// Creates an empty palette with the given normalised rejoin radius (`0..=1`).
    #[must_use]
    pub fn new(rejoin_radius: f64) -> Self {
        let radius = if rejoin_radius.is_finite() && rejoin_radius >= 0.0 {
            rejoin_radius
        } else {
            DEFAULT_REJOIN_RADIUS
        };
        let colours = six_guest_colours();
        let slots = std::array::from_fn(|i| SeatSlot {
            seat: (i + 1) as u8,
            rgb: colours[i],
            key: None,
            active: false,
            last_pos: Vec2::ZERO,
            last_seen: f64::NEG_INFINITY,
        });
        Self {
            rejoin_radius: radius,
            slots,
        }
    }

    /// Drops every active and departed guest immediately ("keeps nothing when they leave").
    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            slot.key = None;
            slot.active = false;
            slot.last_pos = Vec2::ZERO;
            slot.last_seen = f64::NEG_INFINITY;
        }
    }

    /// True when all six colour seats are currently active.
    #[must_use]
    pub fn all_six_in_use(&self) -> bool {
        self.slots.iter().all(|s| s.active)
    }

    /// Returns numbered plain-text lines for active guests (e.g. `["1 orange", "2 blue"]`).
    #[must_use]
    pub fn card_lines(&self) -> Vec<String> {
        self.slots
            .iter()
            .filter(|s| s.active)
            .map(|s| seat_label(s.seat, s.rgb))
            .collect()
    }

    /// Updates seats for all visible `(key, position)` observations at timestamp `now_secs`.
    pub fn assign(&mut self, observations: &[(GuestKey, Vec2)], now_secs: f64) -> Vec<GuestSeat> {
        if !now_secs.is_finite() {
            return Vec::new();
        }
        // Expire departed seats past the 3 s grace window and mark all seats inactive first.
        for slot in &mut self.slots {
            if !slot.active && now_secs - slot.last_seen > RETURN_GRACE_SECS {
                slot.key = None;
            }
            slot.active = false;
        }
        let mut out = Vec::with_capacity(observations.len());
        let mut pending = Vec::new();

        // Pass 1: preserve exact seats for keys still present.
        for &(key, pos) in observations {
            if !pos.is_finite() {
                continue;
            }
            if let Some(idx) = self
                .slots
                .iter()
                .position(|s| s.key == Some(key) && !s.active)
            {
                self.activate(idx, key, pos, now_secs, &mut out);
            } else {
                pending.push((key, pos));
            }
        }
        // Pass 2: match returning guests within 3 s and rejoin radius, then free seats, then LRU.
        for (key, pos) in pending {
            let idx = self
                .find_rejoin_slot(pos, now_secs)
                .or_else(|| self.find_free_slot(now_secs))
                .unwrap_or_else(|| self.find_oldest_slot());
            self.activate(idx, key, pos, now_secs, &mut out);
        }
        out
    }

    fn activate(
        &mut self,
        idx: usize,
        key: GuestKey,
        pos: Vec2,
        now_secs: f64,
        out: &mut Vec<GuestSeat>,
    ) {
        let slot = &mut self.slots[idx];
        slot.key = Some(key);
        slot.active = true;
        slot.last_pos = pos;
        slot.last_seen = now_secs;
        out.push(GuestSeat {
            seat: slot.seat,
            rgb: slot.rgb,
            key,
            last_pos: pos,
            label: seat_label(slot.seat, slot.rgb),
        });
    }

    fn find_rejoin_slot(&self, pos: Vec2, now_secs: f64) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                !s.active
                    && s.key.is_some()
                    && (now_secs - s.last_seen) <= RETURN_GRACE_SECS
                    && (s.last_pos - pos).length() <= self.rejoin_radius
            })
            .min_by(|(_, a), (_, b)| {
                (a.last_pos - pos)
                    .length()
                    .total_cmp(&(b.last_pos - pos).length())
            })
            .map(|(i, _)| i)
    }

    fn find_free_slot(&self, now_secs: f64) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                !s.active && (s.key.is_none() || now_secs - s.last_seen > RETURN_GRACE_SECS)
            })
            .min_by(|(_, a), (_, b)| a.last_seen.total_cmp(&b.last_seen))
            .map(|(i, _)| i)
    }

    fn find_oldest_slot(&self) -> usize {
        self.slots
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.last_seen.total_cmp(&b.last_seen))
            .map_or(0, |(i, _)| i)
    }
}

/// One matched torch spot (up to [`MAX_TORCH_SPOTS`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TorchSeat {
    /// Spot seat number `1..=4`.
    pub seat: u8,
    /// Matched spot position.
    pub pos: Vec2,
    /// Spot colour (observed torch tint if given, otherwise canonical player colour).
    pub rgb: [u8; 3],
}

#[derive(Debug, Clone, Copy)]
struct TorchSlot {
    seat: u8,
    pos: Vec2,
    rgb: Option<[u8; 3]>,
    active: bool,
    last_seen: f64,
}

/// Nearest-place, colour-aware matcher for up to four torch spots.
#[derive(Debug, Clone)]
pub struct TorchMatcher {
    slots: [TorchSlot; MAX_TORCH_SPOTS],
}

impl Default for TorchMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl TorchMatcher {
    /// Creates an empty torch matcher.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|i| TorchSlot {
                seat: (i + 1) as u8,
                pos: Vec2::ZERO,
                rgb: None,
                active: false,
                last_seen: f64::NEG_INFINITY,
            }),
        }
    }

    /// Clears all tracked torch state.
    pub fn clear(&mut self) {
        *self = Self::new();
    }

    /// Matches up to four `(position, optional_rgb)` spots by nearest distance and colour hint.
    pub fn match_spots(
        &mut self,
        spots: &[(Vec2, Option<[u8; 3]>)],
        now_secs: f64,
    ) -> Vec<TorchSeat> {
        if !now_secs.is_finite() {
            return Vec::new();
        }
        for slot in &mut self.slots {
            slot.active = false;
        }
        let mut out = Vec::with_capacity(spots.len().min(MAX_TORCH_SPOTS));
        for &(pos, colour) in spots.iter().take(MAX_TORCH_SPOTS) {
            if !pos.is_finite() {
                continue;
            }
            let idx = self
                .slots
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.active && (now_secs - s.last_seen) <= RETURN_GRACE_SECS)
                .min_by(|(_, a), (_, b)| {
                    torch_cost(a, pos, colour).total_cmp(&torch_cost(b, pos, colour))
                })
                .map(|(i, _)| i)
                .or_else(|| self.slots.iter().position(|s| !s.active))
                .unwrap_or(0);
            let slot = &mut self.slots[idx];
            slot.active = true;
            slot.pos = pos;
            slot.rgb = colour;
            slot.last_seen = now_secs;
            out.push(TorchSeat {
                seat: slot.seat,
                pos,
                rgb: colour.unwrap_or_else(|| player_rgb(slot.seat)),
            });
        }
        out
    }
}

fn torch_cost(slot: &TorchSlot, pos: Vec2, colour: Option<[u8; 3]>) -> f64 {
    let dist = (slot.pos - pos).length();
    let colour_pen = match (slot.rgb, colour) {
        (Some(a), Some(b)) => {
            f64::from(oklab_dist(
                simulated_oklab(a, VisionKind::Normal),
                simulated_oklab(b, VisionKind::Normal),
            )) * 0.4
        }
        _ => 0.0,
    };
    dist + colour_pen
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn reuses_canonical_player_colours_and_checks_primary_separation() {
        let six = six_guest_colours();
        for (i, &c) in six.iter().enumerate() {
            assert_eq!(c, player_rgb((i + 1) as u8));
        }
        // First four canonical player colours stay clearly distinct even under deuteranopia.
        assert!(min_pair_distance(&six[..4], VisionKind::Normal) >= 0.12);
        assert!(min_pair_distance(&six[..4], VisionKind::Deuteranopia) >= 0.08);
        assert!(!has_red_green_clash(six[0], six[2]));
    }

    #[test]
    fn two_hands_crossing_keep_distinct_steady_colours() {
        let mut pal = GuestPalette::default();
        let g1 = GuestKey::Hand(1);
        let g2 = GuestKey::Hand(2);
        let first = pal.assign(&[(g1, Vec2::new(0.2, 0.5)), (g2, Vec2::new(0.8, 0.5))], 0.0);
        assert_eq!(first[0].seat, 1);
        assert_eq!(first[1].seat, 2);
        assert_ne!(first[0].rgb, first[1].rgb);

        // Cross past each other and part: each keeps its own steady track colour.
        for step in 1..=20 {
            let t = f64::from(step) / 20.0;
            let frame = pal.assign(
                &[
                    (g1, Vec2::new(0.2 + 0.6 * t, 0.5)),
                    (g2, Vec2::new(0.8 - 0.6 * t, 0.5)),
                ],
                t,
            );
            assert_eq!(frame[0].seat, 1);
            assert_eq!(frame[1].seat, 2);
        }
    }

    #[test]
    fn returning_within_three_seconds_keeps_colour_and_after_gets_next() {
        let mut pal = GuestPalette::default();
        let a = pal.assign(&[(GuestKey::Hand(1), Vec2::new(0.3, 0.4))], 0.0);
        assert_eq!(a[0].seat, 1);
        // Leave for 2.0 s (< 3 s), return nearby with a new tracker id -> keeps seat 1.
        assert!(pal.assign(&[], 1.0).is_empty());
        let back = pal.assign(&[(GuestKey::Hand(9), Vec2::new(0.33, 0.41))], 2.0);
        assert_eq!(back[0].seat, 1);

        // Leave for 3.5 s (> 3 s), return -> treated as a new guest (gets seat 2).
        assert!(pal.assign(&[], 2.5).is_empty());
        let later = pal.assign(&[(GuestKey::Hand(10), Vec2::new(0.33, 0.41))], 6.1);
        assert_eq!(later[0].seat, 2);
    }

    #[test]
    fn seventh_guest_reuses_oldest_seat_and_clear_drops_everything() {
        let mut pal = GuestPalette::default();
        let six: Vec<(GuestKey, Vec2)> = (1..=6)
            .map(|i| (GuestKey::Hand(i), Vec2::new(f64::from(i) * 0.1, 0.5)))
            .collect();
        let assigned = pal.assign(&six, 1.0);
        assert_eq!(assigned.len(), 6);
        assert!(pal.all_six_in_use());
        assert_eq!(pal.card_lines().len(), 6);

        // Seventh person arrives; seat 1 (oldest) is reused calmly without panic.
        let mut seven = six;
        seven.push((GuestKey::Hand(7), Vec2::new(0.9, 0.5)));
        let res = pal.assign(&seven, 2.0);
        assert_eq!(res.len(), 7);
        assert!((1..=6).contains(&res[6].seat));

        pal.clear();
        assert!(!pal.all_six_in_use());
        assert!(pal.card_lines().is_empty());
    }

    #[test]
    fn torch_matcher_tracks_up_to_four_spots_by_place_and_colour() {
        let mut m = TorchMatcher::new();
        let red = Some([240, 40, 40]);
        let blue = Some([40, 120, 240]);
        let f1 = m.match_spots(
            &[(Vec2::new(0.2, 0.2), red), (Vec2::new(0.8, 0.8), blue)],
            0.0,
        );
        assert_eq!(f1[0].seat, 1);
        assert_eq!(f1[1].seat, 2);

        let f2 = m.match_spots(
            &[(Vec2::new(0.79, 0.81), blue), (Vec2::new(0.21, 0.22), red)],
            0.2,
        );
        assert_eq!(f2[0].seat, 2);
        assert_eq!(f2[1].seat, 1);
        assert_eq!(f2[0].rgb, [40, 120, 240]);
    }
}
