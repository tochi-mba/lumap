//! How *Christmas room* is dressed: the colour of its lights, how much snow falls, whether
//! there is a tree and whether visitors pass by.
//!
//! These sit in a room source's tuning and are left out of a show file while they are at
//! their defaults, so every other effect's settings read and write as they always did. Each is
//! a parameter of the source (`/source/<id>/christmas_mood` and the rest).

use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// How much snow falls when a show does not say.
pub const CHRISTMAS_SNOW: f32 = 0.6;

/// The colour of the lights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChristmasMood {
    /// Amber and gold, with dark red.
    #[default]
    Golden,
    /// Red, green, blue and amber bulbs.
    Coloured,
    /// White and pale blue, with one warm star.
    Icy,
}

impl ChristmasMood {
    /// Every mood, in menu order.
    pub const ALL: [Self; 3] = [Self::Golden, Self::Coloured, Self::Icy];

    /// What the interface calls it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Golden => "Warm and golden",
            Self::Coloured => "Coloured lights",
            Self::Icy => "White and icy",
        }
    }

    /// Its name in a show file and as a parameter.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Golden => "golden",
            Self::Coloured => "coloured",
            Self::Icy => "icy",
        }
    }

    /// The mood called `text`, or with that place in the menu (0 to 2).
    fn read(v: &ParamValue) -> Option<Self> {
        if let ParamValue::Text(text) = v {
            let text = text.trim();
            let named = Self::ALL
                .into_iter()
                .find(|m| m.name().eq_ignore_ascii_case(text));
            if named.is_some() {
                return named;
            }
        }
        let n = v.as_f64().filter(|n| n.is_finite())?;
        Some(Self::ALL[n.round().clamp(0.0, 2.0) as usize])
    }
}

/// How *Christmas room* is dressed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChristmasLook {
    /// The colour of the lights.
    #[serde(rename = "christmas_mood", skip_serializing_if = "is_golden")]
    pub mood: ChristmasMood,
    /// How much snow falls and lies, 0 (none) to 1.
    #[serde(rename = "christmas_snow", skip_serializing_if = "is_usual_snow")]
    pub snow: f32,
    /// Whether a tree of light stands on the barest part of the wall.
    #[serde(rename = "christmas_tree", skip_serializing_if = "is_true")]
    pub tree: bool,
    /// Whether a sleigh, a robin or a jumping present comes by now and then.
    #[serde(rename = "christmas_visitors", skip_serializing_if = "is_true")]
    pub visitors: bool,
}

impl Default for ChristmasLook {
    fn default() -> Self {
        Self {
            mood: ChristmasMood::Golden,
            snow: CHRISTMAS_SNOW,
            tree: true,
            visitors: true,
        }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_golden(v: &ChristmasMood) -> bool {
    *v == ChristmasMood::Golden
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_usual_snow(v: &f32) -> bool {
    (*v - CHRISTMAS_SNOW).abs() < f32::EPSILON
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_true(v: &bool) -> bool {
    *v
}

impl ChristmasLook {
    /// The parameter names, in the order an inspector shows them.
    pub const PARAMS: [&'static str; 4] = [
        "christmas_mood",
        "christmas_snow",
        "christmas_tree",
        "christmas_visitors",
    ];

    /// The value of the setting called `name`, as a parameter.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<ParamValue> {
        Some(match name {
            "christmas_mood" => ParamValue::Text(self.mood.name().into()),
            "christmas_snow" => ParamValue::Number(f64::from(self.snow)),
            "christmas_tree" => ParamValue::Bool(self.tree),
            "christmas_visitors" => ParamValue::Bool(self.visitors),
            _ => return None,
        })
    }

    /// Sets `name` to `v`: `None` when `name` is not one of these settings, `Some(false)` when
    /// `v` is not a value it takes. The mood takes its name or its place in the menu (0 to 2).
    pub fn apply(&mut self, name: &str, v: &ParamValue) -> Option<bool> {
        let number = || v.as_f64().filter(|n| n.is_finite());
        let ok = match name {
            "christmas_mood" => ChristmasMood::read(v).map(|m| self.mood = m),
            "christmas_snow" => number().map(|n| self.snow = n.clamp(0.0, 1.0) as f32),
            "christmas_tree" => v.as_bool().map(|b| self.tree = b),
            "christmas_visitors" => v.as_bool().map(|b| self.visitors = b),
            _ => return None,
        };
        Some(ok.is_some())
    }

    /// These settings as the effect may draw with them, whatever a hand-written file said.
    #[must_use]
    pub fn sane(self) -> Self {
        let snow = if self.snow.is_nan() {
            CHRISTMAS_SNOW
        } else {
            self.snow.clamp(0.0, 1.0)
        };
        Self { snow, ..self }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::project::{RoomTuning, Source, SourceKind};

    fn source(lines: &str) -> Source {
        let head = "id = \"x\"\nkind = \"room\"\nprojector = \"left\"\neffect = \"christmas_room\"";
        toml::from_str(&format!("{head}\n{lines}")).unwrap()
    }

    fn tuning(source: &Source) -> RoomTuning {
        match &source.kind {
            SourceKind::Room { tuning, .. } => *tuning,
            other => panic!("not a room source: {other:?}"),
        }
    }

    #[test]
    fn a_show_that_says_nothing_of_christmas_reads_and_writes_as_it_did() {
        let plain = source("");
        assert_eq!(tuning(&plain).christmas, ChristmasLook::default());
        let written = toml::to_string(&plain).unwrap();
        for name in ChristmasLook::PARAMS {
            assert!(!written.contains(name), "{name} in {written}");
        }
        let dressed = source(
            "christmas_mood = \"icy\"\nchristmas_snow = 0.25\nchristmas_tree = false\n\
             christmas_visitors = false\nintensity = 0.5",
        );
        let t = tuning(&dressed);
        assert_eq!(t.christmas.mood, ChristmasMood::Icy);
        assert_eq!((t.christmas.snow, t.intensity), (0.25, 0.5));
        assert!(!t.christmas.tree && !t.christmas.visitors);
        let back: Source = toml::from_str(&toml::to_string(&dressed).unwrap()).unwrap();
        assert_eq!(back, dressed);
    }

    #[test]
    fn every_choice_is_a_parameter_and_nonsense_is_refused() {
        let mut t = RoomTuning::default();
        let text = |s: &str| ParamValue::Text(s.into());
        assert_eq!(t.apply("christmas_mood", &text("Coloured")), Some(true));
        assert_eq!(t.param("christmas_mood"), Some(text("coloured")));
        assert_eq!(
            t.apply("christmas_mood", &ParamValue::Number(2.0)),
            Some(true)
        );
        assert_eq!(t.christmas.mood, ChristmasMood::Icy);
        assert_eq!(t.apply("christmas_mood", &text("tartan")), Some(false));
        assert_eq!(t.christmas.mood, ChristmasMood::Icy);
        assert_eq!(
            t.apply("christmas_snow", &ParamValue::Number(7.0)),
            Some(true)
        );
        assert_eq!(t.param("christmas_snow"), Some(ParamValue::Number(1.0)));
        assert_eq!(
            t.apply("christmas_snow", &ParamValue::Number(f64::NAN)),
            Some(false)
        );
        assert_eq!(
            t.apply("christmas_tree", &ParamValue::Bool(false)),
            Some(true)
        );
        assert_eq!(
            t.apply("christmas_visitors", &ParamValue::Number(0.0)),
            Some(true)
        );
        assert!(!t.christmas.tree && !t.christmas.visitors);
        assert_eq!(t.apply("christmas_goose", &ParamValue::Bool(true)), None);
        for name in ChristmasLook::PARAMS {
            assert!(t.param(name).is_some(), "{name}");
        }
        t.christmas.snow = f32::NAN;
        assert_eq!(t.sane().christmas.snow, CHRISTMAS_SNOW);
        assert!(ChristmasMood::ALL.iter().all(|m| !m.label().is_empty()));
    }
}
