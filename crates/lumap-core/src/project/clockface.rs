//! How a clock source is drawn, and its live parameter addresses.

use super::SourceKind;
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// The face of a clock source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockFace {
    /// Hands on a dial: reads at a glance on a round object.
    #[default]
    Analog,
    /// Seven-stroke digits.
    Digital,
    /// A modern dial: dots for the hours, two hands, and the minute counting down round the
    /// rim as a ring of dots that a bright one eats, one a second.
    Orbit,
    /// Hours and minutes in seven-stroke digits with a colon that ticks and tocks, and the
    /// minute counting down underneath as a row of dots going out.
    Pulse,
    /// A word clock: eleven letters by ten, the words of the time lit (`IT IS TEN PAST NINE`)
    /// to the five minutes, and one corner dot for each minute past.
    Word,
    /// A split-flap board: the hours and minutes on big dim tiles with a hinge across the
    /// middle, each tile flipping over when its number changes.
    SplitFlip,
    /// The day as a horizon: today's arc of daylight from sunrise to sunset, worked out for
    /// the show's place, with the sun (or the moon) on it where it is now and the time under.
    SolarHorizon,
    /// A Swiss poster: an oversized hour, a hairline cross, a quarter-circle wedge that turns
    /// with the hour, a bar for the minute and a thin sweep for the seconds.
    Bauhaus,
}

impl ClockFace {
    /// Every face, in menu order.
    pub const ALL: [Self; 8] = [
        Self::Analog,
        Self::Digital,
        Self::Orbit,
        Self::Pulse,
        Self::Word,
        Self::SplitFlip,
        Self::SolarHorizon,
        Self::Bauhaus,
    ];

    /// The name shown in menus.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Analog => "Hands",
            Self::Digital => "Digits",
            Self::Orbit => "Orbit",
            Self::Pulse => "Pulse",
            Self::Word => "Words",
            Self::SplitFlip => "Split flap",
            Self::SolarHorizon => "Sun horizon",
            Self::Bauhaus => "Bauhaus",
        }
    }

    /// The name in the project file and in `/source/<id>/face`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Analog => "analog",
            Self::Digital => "digital",
            Self::Orbit => "orbit",
            Self::Pulse => "pulse",
            Self::Word => "word",
            Self::SplitFlip => "split_flip",
            Self::SolarHorizon => "solar_horizon",
            Self::Bauhaus => "bauhaus",
        }
    }

    /// A face by its file name or its menu label, any case, spaces or dashes for underscores.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        Self::ALL
            .into_iter()
            .find(|f| f.name() == norm || f.label().to_ascii_lowercase().replace(' ', "_") == norm)
    }

    /// Whether the face can be drawn three times as wide as tall to fill a shelf.
    #[must_use]
    pub fn can_go_wide(self) -> bool {
        matches!(
            self,
            Self::Digital | Self::Pulse | Self::SplitFlip | Self::Bauhaus
        )
    }

    /// Whether the face writes the hour as a number, so 12 or 24 hours means something.
    #[must_use]
    pub fn writes_the_hour(self) -> bool {
        matches!(
            self,
            Self::Digital | Self::Pulse | Self::SplitFlip | Self::SolarHorizon | Self::Bauhaus
        )
    }

    /// Whether the face has anything to show for seconds (a word clock reads in words, to the
    /// minute).
    #[must_use]
    pub fn shows_seconds(self) -> bool {
        self != Self::Word
    }

    /// Maps legacy `Digits` ([`Self::Digital`]) onto [`Self::Pulse`] with
    /// [`crate::clock_hour_moment::PulseStyle::DigitsOnly`], leaving every other face untouched.
    #[must_use]
    pub fn canonical_with_style(self) -> (Self, crate::clock_hour_moment::PulseStyle) {
        crate::clock_hour_moment::resolve_face_and_style(self.name())
            .unwrap_or((self, crate::clock_hour_moment::PulseStyle::Full))
    }

    /// Parses a saved face name or menu label and maps legacy `"digital"` / `"Digits"` into
    /// [`Self::Pulse`] with [`crate::clock_hour_moment::PulseStyle::DigitsOnly`].
    #[must_use]
    pub fn resolve_legacy(raw: &str) -> Option<(Self, crate::clock_hour_moment::PulseStyle)> {
        crate::clock_hour_moment::resolve_face_and_style(raw)
    }

    /// Returns `true` if `query` matches this face in Library search or Ctrl+K, keeping
    /// `"Digits"` discoverable inside [`Self::Pulse`].
    #[must_use]
    pub fn matches_search(self, query: &str) -> bool {
        crate::clock_hour_moment::matches_clock_search(query, self)
    }
}

/// For serde: a glow of nothing is left out of the file.
#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
pub(super) fn no_glow(v: &f32) -> bool {
    *v <= 0.0
}

/// For serde: a switch that is off is left out of the file.
#[allow(clippy::trivially_copy_pass_by_ref)] // as above
pub(super) fn not(v: &bool) -> bool {
    !*v
}

/// Which part of an RGBA colour a `color/<part>` address names.
fn rgba_part(part: &str) -> Option<usize> {
    ["r", "g", "b", "a"].iter().position(|p| *p == part)
}

/// Reads a clock's live value: `face` (its name), `seconds`, `hours24`, `wide`, `glow` and
/// `color/<r|g|b|a>`. `None` for another kind or another address.
pub(super) fn clock_param(kind: &SourceKind, rest: &[&str]) -> Option<ParamValue> {
    let SourceKind::Clock {
        face,
        seconds,
        hours24,
        color,
        glow,
        wide,
    } = kind
    else {
        return None;
    };
    match rest {
        ["face"] => Some(ParamValue::Text(face.name().to_string())),
        ["seconds"] => Some(ParamValue::Bool(*seconds)),
        ["hours24"] => Some(ParamValue::Bool(*hours24)),
        ["wide"] => Some(ParamValue::Bool(*wide)),
        ["glow"] => Some(ParamValue::Number(f64::from(*glow))),
        ["color", part] => rgba_part(part).map(|i| ParamValue::Number(f64::from(color[i]))),
        _ => None,
    }
}

/// Sets a clock's live value (see [`clock_param`]): `Some(true)` when set, `Some(false)` for a
/// value that does not fit (a face nobody knows, a number that is not finite), `None` for
/// another kind or another address. A face is a name or label, or its place in the menu.
pub(super) fn apply_clock(
    kind: &mut SourceKind,
    rest: &[&str],
    value: &ParamValue,
) -> Option<bool> {
    let SourceKind::Clock {
        face,
        seconds,
        hours24,
        color,
        glow,
        wide,
    } = kind
    else {
        return None;
    };
    let num = || value.as_f64().filter(|v| v.is_finite());
    let ok = match rest {
        ["face"] => {
            let chosen = match value {
                ParamValue::Text(t) => {
                    ClockFace::parse(t).or_else(|| t.trim().parse::<f64>().ok().and_then(face_at))
                }
                v => v.as_f64().and_then(face_at),
            };
            chosen.map(|f| *face = f).is_some()
        }
        ["seconds"] => value.as_bool().map(|v| *seconds = v).is_some(),
        ["hours24"] => value.as_bool().map(|v| *hours24 = v).is_some(),
        ["wide"] => value.as_bool().map(|v| *wide = v).is_some(),
        #[allow(clippy::cast_possible_truncation)]
        ["glow"] => num().map(|v| *glow = v.clamp(0.0, 1.0) as f32).is_some(),
        ["color", part] => {
            let i = rgba_part(part)?;
            #[allow(clippy::cast_possible_truncation)]
            num().map(|v| color[i] = v.clamp(0.0, 1.0) as f32).is_some()
        }
        _ => return None,
    };
    Some(ok)
}

/// The face at `index` in the menu, rounded; `None` past either end.
fn face_at(index: f64) -> Option<ClockFace> {
    if !index.is_finite() || index < -0.5 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    ClockFace::ALL.get(index.round() as usize).copied()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn faces_have_distinct_names() {
        assert_eq!(ClockFace::default(), ClockFace::Analog);
        let names: std::collections::HashSet<_> =
            ClockFace::ALL.iter().map(|f| f.label()).collect();
        assert_eq!(names.len(), ClockFace::ALL.len());
        let files: std::collections::HashSet<_> = ClockFace::ALL.iter().map(|f| f.name()).collect();
        assert_eq!(files.len(), ClockFace::ALL.len());
    }

    #[test]
    fn names_match_the_file_and_parse_back() {
        for f in ClockFace::ALL {
            // The name is what serde writes.
            let json = serde_json::to_string(&f).unwrap();
            assert_eq!(json, format!("\"{}\"", f.name()));
            assert_eq!(ClockFace::parse(f.name()), Some(f));
            assert_eq!(ClockFace::parse(f.label()), Some(f));
            assert_eq!(ClockFace::parse(&f.label().to_uppercase()), Some(f));
        }
        assert_eq!(ClockFace::parse("split-flip"), Some(ClockFace::SplitFlip));
        assert_eq!(ClockFace::parse("sundial"), None);
    }

    #[test]
    fn what_each_face_can_do() {
        assert!(ClockFace::SplitFlip.can_go_wide());
        assert!(ClockFace::Bauhaus.can_go_wide());
        assert!(!ClockFace::Word.can_go_wide());
        assert!(!ClockFace::SolarHorizon.can_go_wide());
        assert!(!ClockFace::Analog.can_go_wide());
        assert!(ClockFace::SolarHorizon.writes_the_hour());
        assert!(!ClockFace::Word.writes_the_hour());
        assert!(!ClockFace::Orbit.writes_the_hour());
        assert!(!ClockFace::Word.shows_seconds());
        assert!(ClockFace::Bauhaus.shows_seconds());
    }

    fn clock() -> SourceKind {
        SourceKind::Clock {
            face: ClockFace::Analog,
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        }
    }

    fn text(s: &str) -> ParamValue {
        ParamValue::Text(s.into())
    }

    #[test]
    fn clock_values_read_and_write() {
        let mut k = clock();
        assert_eq!(clock_param(&k, &["face"]), Some(text("analog")));
        assert_eq!(
            apply_clock(&mut k, &["face"], &text("Split flap")),
            Some(true)
        );
        assert_eq!(clock_param(&k, &["face"]), Some(text("split_flip")));
        // By its place in the menu, as a fader or a number in text sends it.
        assert_eq!(
            apply_clock(&mut k, &["face"], &ParamValue::Number(7.2)),
            Some(true)
        );
        assert_eq!(clock_param(&k, &["face"]), Some(text("bauhaus")));
        assert_eq!(apply_clock(&mut k, &["face"], &text("4")), Some(true));
        assert_eq!(clock_param(&k, &["face"]), Some(text("word")));
        assert_eq!(
            apply_clock(&mut k, &["face"], &ParamValue::Number(8.0)),
            Some(false)
        );
        assert_eq!(
            apply_clock(&mut k, &["face"], &ParamValue::Number(-3.0)),
            Some(false)
        );
        assert_eq!(
            apply_clock(&mut k, &["face"], &text("sundial")),
            Some(false)
        );
        for (name, off) in [("seconds", false), ("hours24", false), ("wide", true)] {
            assert_eq!(
                apply_clock(&mut k, &[name], &ParamValue::Bool(off)),
                Some(true)
            );
            assert_eq!(clock_param(&k, &[name]), Some(ParamValue::Bool(off)));
        }
        assert_eq!(
            apply_clock(&mut k, &["seconds"], &text("maybe")),
            Some(false)
        );
        assert_eq!(
            apply_clock(&mut k, &["glow"], &ParamValue::Number(3.0)),
            Some(true)
        );
        assert_eq!(clock_param(&k, &["glow"]), Some(ParamValue::Number(1.0)));
        assert_eq!(
            apply_clock(&mut k, &["glow"], &ParamValue::Number(f64::NAN)),
            Some(false)
        );
        assert_eq!(
            apply_clock(&mut k, &["color", "g"], &ParamValue::Number(0.25)),
            Some(true)
        );
        assert_eq!(
            clock_param(&k, &["color", "g"]),
            Some(ParamValue::Number(0.25))
        );
        assert_eq!(
            apply_clock(&mut k, &["color", "x"], &ParamValue::Number(0.5)),
            None
        );
        assert_eq!(
            apply_clock(&mut k, &["hands"], &ParamValue::Number(0.5)),
            None
        );
        assert_eq!(clock_param(&k, &["hands"]), None);
        let mut other = SourceKind::Solid { color: [1.0; 4] };
        assert_eq!(
            apply_clock(&mut other, &["face"], &ParamValue::Number(1.0)),
            None
        );
        assert_eq!(clock_param(&other, &["face"]), None);
    }

    #[test]
    fn clock_addresses_work_through_the_project() {
        use crate::params::{ParamAddress, ParamPatch};
        let mut p = super::super::Project::default();
        p.sources.push(super::super::Source {
            id: "c".into(),
            kind: clock(),
        });
        let at = |s: &str| ParamAddress::parse(s).unwrap();
        let patch = |s: &str, value: ParamValue| ParamPatch {
            address: at(s),
            value,
        };
        p.apply_patch(&patch("/source/c/face", text("solar_horizon")))
            .unwrap();
        assert_eq!(
            p.get_param(&at("/source/c/face")),
            Some(text("solar_horizon"))
        );
        p.apply_patch(&patch("/source/c/hours24", ParamValue::Bool(false)))
            .unwrap();
        assert_eq!(
            p.get_param(&at("/source/c/hours24")),
            Some(ParamValue::Bool(false))
        );
        assert!(p
            .apply_patch(&patch("/source/c/face", text("sundial")))
            .is_err());
        assert!(p
            .apply_patch(&patch("/source/c/hands", ParamValue::Number(1.0)))
            .is_err());
        assert_eq!(p.get_param(&at("/source/c/hands")), None);
    }

    #[test]
    fn literal_old_digital_file_loads_and_maps_into_pulse() {
        use crate::clock_hour_moment::PulseStyle;
        let old_toml = r#"
schema_version = 2

[[sources]]
id = "hall_clock"
kind = "clock"
face = "digital"
seconds = true
hours24 = false
color = [1.0, 0.8, 0.6, 1.0]
wide = true
"#;
        let project = super::super::Project::from_toml(old_toml).unwrap();
        let src = project
            .sources
            .iter()
            .find(|s| s.id == "hall_clock")
            .unwrap();
        let SourceKind::Clock {
            face,
            seconds,
            hours24,
            wide,
            ..
        } = &src.kind
        else {
            panic!("expected clock source");
        };
        assert_eq!(*face, ClockFace::Digital);
        assert!(*seconds);
        assert!(!*hours24);
        assert!(*wide);
        assert_eq!(
            face.canonical_with_style(),
            (ClockFace::Pulse, PulseStyle::DigitsOnly)
        );
        assert_eq!(
            ClockFace::resolve_legacy("digital"),
            Some((ClockFace::Pulse, PulseStyle::DigitsOnly))
        );
        assert_eq!(
            ClockFace::resolve_legacy("Digits"),
            Some((ClockFace::Pulse, PulseStyle::DigitsOnly))
        );
        assert!(ClockFace::Pulse.matches_search("digits"));
        assert!(ClockFace::Pulse.matches_search("Digits"));
        assert!(!ClockFace::Analog.matches_search("digits"));
    }
}
