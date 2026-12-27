//! **Remix any tile** (Make your own, step 1): change a built-in look, room effect, mask, game
//! or Wall app with up to six plain-word sliders, preview it live, jump to a tasteful random
//! variation, reset back to the original, and keep it as your own.
//!
//! Every kept remix stores the original tile's identifier and version alongside the user's
//! clamped slider values, so improving the original later never breaks or discards a saved
//! remix. Each slider maps to a typed [`ParamAddress`] under `/source/<id>/remix/<slider>` so
//! OSC, MIDI, cues, undo, and hover readouts all share one vocabulary.

use crate::made::{MadeKind, MAX_NAME};
use crate::params::{ParamAddress, ParamError};
use crate::project::is_valid_id;
use serde::{Deserialize, Serialize};

/// Format version written by this lumap.
pub const REMIX_VERSION: u32 = 1;

/// Minimum number of sliders every built-in tile must offer.
pub const MIN_SLIDERS_PER_TILE: usize = 3;

/// One plain-word slider offered by "Change this".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemixSlider {
    /// Hue shift around the colour wheel (`0.0..=1.0`).
    Colour,
    /// Playback or simulation speed multiplier (`0.25..=2.5`).
    Speed,
    /// Overall intensity or strength (`0.0..=1.0`).
    HowMuch,
    /// Feature or pattern scale multiplier (`0.4..=2.0`).
    HowBig,
    /// How strongly sound and beats drive the tile (`0.0..=1.0`).
    ReactsToMusic,
    /// How strongly people in camera view drive the tile (`0.0..=1.0`).
    ReactsToPeople,
}

impl RemixSlider {
    /// Every slider in display order (at most six).
    pub const ALL: [Self; 6] = [
        Self::Colour,
        Self::Speed,
        Self::HowMuch,
        Self::HowBig,
        Self::ReactsToMusic,
        Self::ReactsToPeople,
    ];

    /// Plain-word label shown beside the slider.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Colour => "Colour",
            Self::Speed => "Speed",
            Self::HowMuch => "How much",
            Self::HowBig => "How big",
            Self::ReactsToMusic => "Reacts to music",
            Self::ReactsToPeople => "Reacts to people",
        }
    }

    /// Stable address segment for this slider.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Colour => "colour",
            Self::Speed => "speed",
            Self::HowMuch => "how_much",
            Self::HowBig => "how_big",
            Self::ReactsToMusic => "reacts_to_music",
            Self::ReactsToPeople => "reacts_to_people",
        }
    }

    /// Allowed inclusive `(min, max)` range.
    #[must_use]
    pub const fn range(self) -> (f64, f64) {
        match self {
            Self::Speed => (0.25, 2.5),
            Self::HowBig => (0.4, 2.0),
            Self::Colour | Self::HowMuch | Self::ReactsToMusic | Self::ReactsToPeople => (0.0, 1.0),
        }
    }

    /// Neutral default value representing an unchanged tile.
    #[must_use]
    pub const fn default_value(self) -> f64 {
        match self {
            Self::Colour => 0.0,
            Self::Speed | Self::HowBig => 1.0,
            Self::HowMuch => 0.75,
            Self::ReactsToMusic | Self::ReactsToPeople => 0.5,
        }
    }

    /// Clamps a finite value into this slider's valid range.
    #[must_use]
    pub fn clamp(self, value: f64) -> Option<f64> {
        if !value.is_finite() {
            return None;
        }
        let (lo, hi) = self.range();
        Some(value.clamp(lo, hi))
    }

    /// Builds the live parameter address `/source/<source_id>/remix/<key>`.
    pub fn address(self, source_id: &str) -> Result<ParamAddress, ParamError> {
        ParamAddress::parse(&format!("/source/{source_id}/remix/{}", self.key()))
    }
}

/// Returns the default set of plain-word sliders supported by `kind`.
///
/// Every kind offers at least [`MIN_SLIDERS_PER_TILE`] sliders.
#[must_use]
pub const fn default_sliders_for(kind: MadeKind) -> &'static [RemixSlider] {
    match kind {
        MadeKind::Look | MadeKind::RoomEffect => &RemixSlider::ALL,
        MadeKind::Mask => &[
            RemixSlider::Colour,
            RemixSlider::HowMuch,
            RemixSlider::HowBig,
            RemixSlider::ReactsToMusic,
        ],
        MadeKind::Game => &[
            RemixSlider::Colour,
            RemixSlider::Speed,
            RemixSlider::HowMuch,
            RemixSlider::ReactsToMusic,
        ],
        MadeKind::WallApp => &[
            RemixSlider::Colour,
            RemixSlider::Speed,
            RemixSlider::HowMuch,
            RemixSlider::ReactsToMusic,
            RemixSlider::ReactsToPeople,
        ],
    }
}

/// The six slider values for a tile remix.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RemixValues {
    /// Hue shift around the colour wheel (`0.0..=1.0`).
    pub colour: f64,
    /// Playback or simulation speed multiplier (`0.25..=2.5`).
    pub speed: f64,
    /// Overall strength or intensity (`0.0..=1.0`).
    pub how_much: f64,
    /// Feature scale multiplier (`0.4..=2.0`).
    pub how_big: f64,
    /// Music reactivity (`0.0..=1.0`).
    pub reacts_to_music: f64,
    /// People reactivity (`0.0..=1.0`).
    pub reacts_to_people: f64,
}

impl Default for RemixValues {
    fn default() -> Self {
        Self {
            colour: RemixSlider::Colour.default_value(),
            speed: RemixSlider::Speed.default_value(),
            how_much: RemixSlider::HowMuch.default_value(),
            how_big: RemixSlider::HowBig.default_value(),
            reacts_to_music: RemixSlider::ReactsToMusic.default_value(),
            reacts_to_people: RemixSlider::ReactsToPeople.default_value(),
        }
    }
}

impl RemixValues {
    /// Reads one slider value.
    #[must_use]
    pub const fn get(self, slider: RemixSlider) -> f64 {
        match slider {
            RemixSlider::Colour => self.colour,
            RemixSlider::Speed => self.speed,
            RemixSlider::HowMuch => self.how_much,
            RemixSlider::HowBig => self.how_big,
            RemixSlider::ReactsToMusic => self.reacts_to_music,
            RemixSlider::ReactsToPeople => self.reacts_to_people,
        }
    }

    /// Writes one slider value, clamping finite numbers into range.
    pub fn set(&mut self, slider: RemixSlider, value: f64) -> Result<f64, RemixError> {
        let clamped = slider.clamp(value).ok_or(RemixError::NotANumber(slider))?;
        match slider {
            RemixSlider::Colour => self.colour = clamped,
            RemixSlider::Speed => self.speed = clamped,
            RemixSlider::HowMuch => self.how_much = clamped,
            RemixSlider::HowBig => self.how_big = clamped,
            RemixSlider::ReactsToMusic => self.reacts_to_music = clamped,
            RemixSlider::ReactsToPeople => self.reacts_to_people = clamped,
        }
        Ok(clamped)
    }

    /// Clamps every field into its valid range, replacing non-finite numbers with defaults.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        for slider in RemixSlider::ALL {
            let v = self.get(slider);
            let safe = slider.clamp(v).unwrap_or_else(|| slider.default_value());
            let _ = self.set(slider, safe);
        }
        self
    }
}

/// Errors returned when validating or reading a [`TileRemix`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RemixError {
    /// The remix id is empty or has invalid characters.
    #[error("Choose a simple id with letters, numbers, dashes or underscores.")]
    InvalidId,
    /// The user-facing name is empty or exceeds [`MAX_NAME`] characters.
    #[error("Give it a name between 1 and {MAX_NAME} characters.")]
    InvalidName,
    /// The referenced base tile id is empty.
    #[error("Missing original tile identifier.")]
    EmptyBaseId,
    /// Unknown `MadeKind` name in saved JSON.
    #[error("Unknown tile kind: {0}.")]
    UnknownKind(String),
    /// A tile exposes fewer than [`MIN_SLIDERS_PER_TILE`] sliders.
    #[error("A remixable tile needs at least {MIN_SLIDERS_PER_TILE} sliders.")]
    TooFewSliders,
    /// A slider received `NaN` or infinity.
    #[error("Slider {0:?} must be a real number.")]
    NotANumber(RemixSlider),
    /// The saved remix was created by a newer lumap version.
    #[error("This remix was made with a newer lumap. Update lumap to open it.")]
    TooNew,
    /// JSON parsing or writing failed.
    #[error("Could not read remix file: {0}.")]
    Json(String),
}

/// A saved user remix of a built-in tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileRemix {
    /// Remix format version (always [`REMIX_VERSION`] when saved).
    #[serde(default = "default_version")]
    pub version: u32,
    /// Unique identifier for this kept remix.
    pub id: String,
    /// Plain name chosen by the user.
    pub name: String,
    /// Kind name matching [`MadeKind::name`].
    pub kind: String,
    /// Stable identifier of the original built-in tile.
    pub base_id: String,
    /// Version of the original tile when this remix was created.
    #[serde(default = "default_version")]
    pub base_version: u32,
    /// Sliders enabled when this remix was created.
    #[serde(default = "all_sliders")]
    pub sliders: Vec<RemixSlider>,
    /// Original tile defaults, kept so "Back to how it was" always works.
    #[serde(default)]
    pub base_values: RemixValues,
    /// Current user-edited slider values.
    #[serde(default)]
    pub values: RemixValues,
}

const fn default_version() -> u32 {
    REMIX_VERSION
}

fn all_sliders() -> Vec<RemixSlider> {
    RemixSlider::ALL.to_vec()
}

impl TileRemix {
    /// Creates and validates a new remix starting from `base_values`.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: MadeKind,
        base_id: impl Into<String>,
        base_version: u32,
        base_values: RemixValues,
    ) -> Result<Self, RemixError> {
        let id = id.into();
        let name = name.into().trim().to_string();
        let base_id = base_id.into().trim().to_string();
        if !is_valid_id(&id) {
            return Err(RemixError::InvalidId);
        }
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err(RemixError::InvalidName);
        }
        if base_id.is_empty() {
            return Err(RemixError::EmptyBaseId);
        }
        let sliders = default_sliders_for(kind).to_vec();
        if sliders.len() < MIN_SLIDERS_PER_TILE {
            return Err(RemixError::TooFewSliders);
        }
        let clean = base_values.sanitized();
        Ok(Self {
            version: REMIX_VERSION,
            id,
            name,
            kind: kind.name().to_string(),
            base_id,
            base_version,
            sliders,
            base_values: clean,
            values: clean,
        })
    }

    /// Parses the stored `kind` back into [`MadeKind`].
    #[must_use]
    pub fn made_kind(&self) -> Option<MadeKind> {
        MadeKind::parse(&self.kind)
    }

    /// Returns `true` if the original tile has moved past `self.base_version`.
    #[must_use]
    pub const fn upgraded_from_older_base(&self, current_base_version: u32) -> bool {
        current_base_version > self.base_version
    }

    /// Returns `true` if any slider differs from `base_values`.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        self.sliders
            .iter()
            .any(|&s| (self.values.get(s) - self.base_values.get(s)).abs() > 1e-6)
    }

    /// Reads one slider value.
    #[must_use]
    pub const fn get_slider(&self, slider: RemixSlider) -> f64 {
        self.values.get(slider)
    }

    /// Sets one slider value, clamping finite numbers into range.
    pub fn set_slider(&mut self, slider: RemixSlider, value: f64) -> Result<f64, RemixError> {
        self.values.set(slider, value)
    }

    /// Restores every slider to `base_values` ("Back to how it was").
    pub fn reset_to_original(&mut self) {
        self.values = self.base_values;
    }

    /// Picks a deterministic, tasteful variation across every enabled slider ("Surprise me").
    ///
    /// Keeps `HowMuch` above `0.40` so the wall never goes dark by accident and keeps `Speed`
    /// inside a calm range (`0.50..=1.75`).
    pub fn surprise_me(&mut self, seed: u64) {
        let mut rng = seed ^ 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) >> 40) as f64 / 16_777_216.0
        };
        let enabled = self.sliders.clone();
        for slider in enabled {
            let v = match slider {
                RemixSlider::Colour => next(),
                RemixSlider::Speed => 0.50 + next() * 1.25,
                RemixSlider::HowMuch => 0.45 + next() * 0.50,
                RemixSlider::HowBig => 0.65 + next() * 0.95,
                RemixSlider::ReactsToMusic | RemixSlider::ReactsToPeople => 0.15 + next() * 0.75,
            };
            let _ = self.values.set(slider, v);
        }
    }

    /// Computes a soft RGB tint used on the original tile's picture in the user's shelf.
    #[must_use]
    pub fn shelf_tint(&self) -> [u8; 3] {
        tint_for_colour(self.values.colour)
    }

    /// Serialises this remix to pretty JSON.
    pub fn to_json(&self) -> Result<String, RemixError> {
        serde_json::to_string_pretty(self).map_err(|e| RemixError::Json(e.to_string()))
    }

    /// Parses and sanitises a saved remix, keeping user values even if the base tile changed.
    pub fn from_json(text: &str) -> Result<Self, RemixError> {
        let mut remix: Self =
            serde_json::from_str(text).map_err(|e| RemixError::Json(e.to_string()))?;
        if remix.version > REMIX_VERSION {
            return Err(RemixError::TooNew);
        }
        if !is_valid_id(&remix.id) {
            return Err(RemixError::InvalidId);
        }
        remix.name = remix.name.trim().to_string();
        if remix.name.is_empty() || remix.name.chars().count() > MAX_NAME {
            return Err(RemixError::InvalidName);
        }
        if remix.base_id.trim().is_empty() {
            return Err(RemixError::EmptyBaseId);
        }
        if MadeKind::parse(&remix.kind).is_none() {
            return Err(RemixError::UnknownKind(remix.kind));
        }
        if remix.sliders.len() < MIN_SLIDERS_PER_TILE {
            return Err(RemixError::TooFewSliders);
        }
        remix.base_values = remix.base_values.sanitized();
        remix.values = remix.values.sanitized();
        Ok(remix)
    }
}

/// Converts a hue shift in `0.0..=1.0` into a soft RGB tile tint.
#[must_use]
pub fn tint_for_colour(hue_shift: f64) -> [u8; 3] {
    let h = if hue_shift.is_finite() {
        hue_shift.rem_euclid(1.0) * 6.0
    } else {
        0.0
    };
    let s = 0.55;
    let v = 0.92;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h.floor() as u32 % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_at_least_three_sliders_and_valid_addresses() {
        for kind in MadeKind::ALL {
            let sliders = default_sliders_for(kind);
            assert!(
                sliders.len() >= MIN_SLIDERS_PER_TILE,
                "{kind:?} has only {} sliders",
                sliders.len()
            );
            assert!(sliders.len() <= 6, "{kind:?} exceeds 6 sliders");
            for &slider in sliders {
                let addr = slider.address("wall_lagoon");
                assert!(addr.is_ok(), "bad address for {slider:?}");
                assert!(!slider.label().is_empty());
            }
        }
    }

    #[test]
    fn new_validates_name_id_and_clamps_slider_ranges() {
        assert_eq!(
            TileRemix::new(
                "bad id!",
                "Warm",
                MadeKind::Look,
                "look:aurora",
                1,
                RemixValues::default()
            ),
            Err(RemixError::InvalidId)
        );
        assert_eq!(
            TileRemix::new(
                "my_lagoon",
                "   ",
                MadeKind::RoomEffect,
                "roomfx:lagoon",
                1,
                RemixValues::default()
            ),
            Err(RemixError::InvalidName)
        );
        let mut r = TileRemix::new(
            "my_lagoon",
            "Warm Lagoon",
            MadeKind::RoomEffect,
            "roomfx:glass_lagoon",
            1,
            RemixValues::default(),
        )
        .unwrap_or_else(|e| panic!("unexpected error: {e}"));
        assert_eq!(r.set_slider(RemixSlider::Speed, 99.0), Ok(2.5));
        assert_eq!(r.set_slider(RemixSlider::HowMuch, -1.0), Ok(0.0));
        assert_eq!(r.get_slider(RemixSlider::Speed), 2.5);
        assert!(r.is_modified());
    }

    #[test]
    fn surprise_me_is_deterministic_and_tasteful() {
        let make = |seed: u64| {
            let mut r = TileRemix::new(
                "my_tide",
                "Night Tide",
                MadeKind::RoomEffect,
                "roomfx:tide",
                1,
                RemixValues::default(),
            )
            .unwrap_or_else(|e| panic!("unexpected error: {e}"));
            r.surprise_me(seed);
            r
        };
        let a = make(101);
        let b = make(101);
        let c = make(202);
        assert_eq!(a.values, b.values);
        assert_ne!(a.values, c.values);
        assert!(a.get_slider(RemixSlider::HowMuch) >= 0.45);
        assert!(a.get_slider(RemixSlider::Speed) <= 1.75);
        assert!(a.get_slider(RemixSlider::Speed) >= 0.50);
    }

    #[test]
    fn reset_restores_base_defaults_after_edits() {
        let base = RemixValues {
            colour: 0.2,
            speed: 0.8,
            how_much: 0.6,
            how_big: 1.1,
            reacts_to_music: 0.3,
            reacts_to_people: 0.7,
        };
        let mut r = TileRemix::new("my_mask", "Soft Mask", MadeKind::Mask, "mask:soft", 1, base)
            .unwrap_or_else(|e| panic!("unexpected error: {e}"));
        let _ = r.set_slider(RemixSlider::Colour, 0.9);
        let _ = r.set_slider(RemixSlider::HowMuch, 0.1);
        assert!(r.is_modified());
        r.reset_to_original();
        assert!(!r.is_modified());
        assert_eq!(r.values, base);
    }

    #[test]
    fn json_round_trip_survives_base_tile_upgrade_and_missing_fields() {
        let mut r = TileRemix::new(
            "my_aurora",
            "Slow Aurora",
            MadeKind::Look,
            "look:aurora",
            1,
            RemixValues::default(),
        )
        .unwrap_or_else(|e| panic!("unexpected error: {e}"));
        let _ = r.set_slider(RemixSlider::Speed, 0.45);
        let json = r
            .to_json()
            .unwrap_or_else(|e| panic!("json write failed: {e}"));
        let loaded =
            TileRemix::from_json(&json).unwrap_or_else(|e| panic!("json read failed: {e}"));
        assert_eq!(loaded, r);
        assert!(loaded.upgraded_from_older_base(2));

        // Simulate an older saved remix missing newer fields inside `values`.
        let minimal = r#"{
            "id": "old_remix",
            "name": "Old Remix",
            "kind": "look",
            "base_id": "look:stars",
            "values": { "speed": 0.6 }
        }"#;
        let old = TileRemix::from_json(minimal)
            .unwrap_or_else(|e| panic!("minimal json read failed: {e}"));
        assert_eq!(old.get_slider(RemixSlider::Speed), 0.6);
        assert_eq!(
            old.get_slider(RemixSlider::HowMuch),
            RemixSlider::HowMuch.default_value()
        );
    }

    #[test]
    fn rejects_newer_remix_version_and_non_finite_values() {
        let future = r#"{
            "version": 99,
            "id": "future_one",
            "name": "Future",
            "kind": "look",
            "base_id": "look:future"
        }"#;
        assert_eq!(TileRemix::from_json(future), Err(RemixError::TooNew));

        let mut r = TileRemix::new(
            "calm_one",
            "Calm",
            MadeKind::Look,
            "look:calm",
            1,
            RemixValues::default(),
        )
        .unwrap_or_else(|e| panic!("unexpected error: {e}"));
        assert_eq!(
            r.set_slider(RemixSlider::Colour, f64::NAN),
            Err(RemixError::NotANumber(RemixSlider::Colour))
        );
        assert_eq!(
            r.set_slider(RemixSlider::Speed, f64::INFINITY),
            Err(RemixError::NotANumber(RemixSlider::Speed))
        );
    }

    #[test]
    fn tint_colour_is_bounded_and_changes_with_hue() {
        let a = tint_for_colour(0.0);
        let b = tint_for_colour(0.33);
        let c = tint_for_colour(f64::NAN);
        assert_ne!(a, b);
        assert_eq!(a, c);
        assert!(a[0] > a[1] && a[0] > a[2]);
        assert!(b[1] > b[0] && b[1] > b[2]);
    }
}
