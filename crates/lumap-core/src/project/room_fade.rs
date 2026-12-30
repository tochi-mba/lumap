//! What a person can set of the room effect **Fade the Room**, beside the settings every room
//! effect has ([`super::RoomTuning`]): how far the room fades (`colour`, `black_and_white`, or
//! `blank`), how long a fade takes, the peak light level, and whether people standing in the
//! light keep their own colour.
//!
//! Each setting is left out of a project file while at its default, and each is a parameter of
//! the source (`/source/<id>/fade_stage`, `/source/<id>/fade_seconds`,
//! `/source/<id>/fade_light_level`, `/source/<id>/people_keep_colour`), so OSC, MIDI, cues and
//! undo reach it like any other.

use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// Safe fade-duration bounds in seconds (every fade takes at least 5 seconds so nothing flashes).
pub const FADE_SECONDS_RANGE: (f32, f32) = (5.0, 120.0);
/// Default fade duration in seconds.
pub const DEFAULT_FADE_SECONDS: f32 = 40.0;
/// Safe linear light-level bounds (20 % to 80 %, never full white).
pub const FADE_LIGHT_RANGE: (f32, f32) = (0.20, 0.80);
/// Default linear light level (45 %).
pub const DEFAULT_FADE_LIGHT: f32 = 0.45;

/// How far **Fade the Room** drains colour and brightness from the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeStage {
    /// Leaves the room in its own colours under even soft light.
    Colour,
    /// Cancels colour so the room reads like a black-and-white film (default).
    #[default]
    BlackAndWhite,
    /// Cancels both colour and brightness variation toward an even grey mist.
    Blank,
}

impl FadeStage {
    /// Every stage in UI order.
    pub const ALL: [Self; 3] = [Self::Colour, Self::BlackAndWhite, Self::Blank];

    /// Plain-English name shown in the settings control.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Colour => "Colour",
            Self::BlackAndWhite => "Black and white",
            Self::Blank => "Blank",
        }
    }

    /// Stable parameter slug used by OSC, MIDI, cues, and project files.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Colour => "colour",
            Self::BlackAndWhite => "black_and_white",
            Self::Blank => "blank",
        }
    }

    /// Parses a stage from text (slug or label, case-insensitive) or integer index `0..=2`.
    #[must_use]
    pub fn from_value(v: &ParamValue) -> Option<Self> {
        match v {
            ParamValue::Text(s) => match s.trim().to_ascii_lowercase().as_str() {
                "colour" | "color" => Some(Self::Colour),
                "black_and_white" | "black and white" | "bw" | "grey" | "gray" => {
                    Some(Self::BlackAndWhite)
                }
                "blank" | "mist" => Some(Self::Blank),
                _ => None,
            },
            ParamValue::Number(n) if n.is_finite() => match n.round() as i64 {
                0 => Some(Self::Colour),
                1 => Some(Self::BlackAndWhite),
                2 => Some(Self::Blank),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Persisted settings for **Fade the Room**.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FadeTuning {
    /// Target fade stage (`Colour`, `BlackAndWhite`, or `Blank`).
    #[serde(skip_serializing_if = "is_default_stage")]
    pub stage: FadeStage,
    /// Duration of one fade transition in seconds (`5.0..=120.0`).
    #[serde(skip_serializing_if = "is_default_seconds")]
    pub fade_seconds: f32,
    /// Peak linear projector light level (`0.20..=0.80`).
    #[serde(skip_serializing_if = "is_default_light")]
    pub light_level: f32,
    /// When `true`, people seen by the camera receive plain soft light so they keep their colour.
    #[serde(skip_serializing_if = "is_on")]
    pub people_keep_colour: bool,
}

impl Default for FadeTuning {
    fn default() -> Self {
        Self {
            stage: FadeStage::default(),
            fade_seconds: DEFAULT_FADE_SECONDS,
            light_level: DEFAULT_FADE_LIGHT,
            people_keep_colour: true,
        }
    }
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_default_stage(v: &FadeStage) -> bool {
    *v == FadeStage::default()
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_default_seconds(v: &f32) -> bool {
    same(*v, DEFAULT_FADE_SECONDS)
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_default_light(v: &f32) -> bool {
    same(*v, DEFAULT_FADE_LIGHT)
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_on(v: &bool) -> bool {
    *v
}

fn within(v: f32, (lo, hi): (f32, f32), usual: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        usual
    }
}

impl FadeTuning {
    /// Parameter names exposed under `/source/<id>/<name>`.
    pub const PARAMS: [&'static str; 4] = [
        "fade_stage",
        "fade_seconds",
        "fade_light_level",
        "people_keep_colour",
    ];

    /// Reads the parameter `name` if it belongs to **Fade the Room**.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<ParamValue> {
        Some(match name {
            "fade_stage" => ParamValue::Text(self.stage.slug().to_string()),
            "fade_seconds" => ParamValue::Number(f64::from(self.fade_seconds)),
            "fade_light_level" => ParamValue::Number(f64::from(self.light_level)),
            "people_keep_colour" => ParamValue::Bool(self.people_keep_colour),
            _ => return None,
        })
    }

    /// Applies `v` to parameter `name`, clamping numeric values into safe bounds.
    /// Returns `None` for unknown names and `Some(false)` for invalid values.
    pub fn apply(&mut self, name: &str, v: &ParamValue) -> Option<bool> {
        match name {
            "fade_stage" => Some(FadeStage::from_value(v).map(|s| self.stage = s).is_some()),
            "fade_seconds" => {
                let n = v.as_f64().filter(|x| x.is_finite());
                let (lo, hi) = FADE_SECONDS_RANGE;
                Some(
                    n.map(|x| self.fade_seconds = x.clamp(f64::from(lo), f64::from(hi)) as f32)
                        .is_some(),
                )
            }
            "fade_light_level" => {
                let n = v.as_f64().filter(|x| x.is_finite());
                let (lo, hi) = FADE_LIGHT_RANGE;
                Some(
                    n.map(|x| self.light_level = x.clamp(f64::from(lo), f64::from(hi)) as f32)
                        .is_some(),
                )
            }
            "people_keep_colour" => {
                Some(v.as_bool().map(|b| self.people_keep_colour = b).is_some())
            }
            _ => None,
        }
    }

    /// Returns a copy clamped to safe bounds even if loaded from a hand-edited show file.
    #[must_use]
    pub fn sane(self) -> Self {
        Self {
            stage: self.stage,
            fade_seconds: within(self.fade_seconds, FADE_SECONDS_RANGE, DEFAULT_FADE_SECONDS),
            light_level: within(self.light_level, FADE_LIGHT_RANGE, DEFAULT_FADE_LIGHT),
            people_keep_colour: self.people_keep_colour,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::{demo_project, Project, RoomEffect, RoomTuning, Source, SourceKind};

    fn show(fade: FadeTuning) -> Project {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "fade".into(),
            kind: SourceKind::Room {
                projector: "left".into(),
                effect: RoomEffect::FadeTheRoom,
                color: RoomEffect::FadeTheRoom.default_color(),
                speed: 1.0,
                text: String::new(),
                tuning: RoomTuning {
                    fade,
                    ..RoomTuning::default()
                },
            },
        });
        p
    }

    fn of(p: &Project) -> FadeTuning {
        match &p.source("fade").unwrap().kind {
            SourceKind::Room { tuning, .. } => tuning.fade,
            other => panic!("not a room source: {other:?}"),
        }
    }

    #[test]
    fn defaults_stay_out_of_toml_and_custom_values_round_trip() {
        let plain = show(FadeTuning::default()).to_toml().unwrap();
        let section = plain
            .split("id = \"fade\"")
            .nth(1)
            .unwrap()
            .split("\n[")
            .next()
            .unwrap();
        for name in ["stage", "fade_seconds", "light_level", "people_keep_colour"] {
            assert!(!section.contains(name), "{name} in {section}");
        }
        let custom = FadeTuning {
            stage: FadeStage::Blank,
            fade_seconds: 60.0,
            light_level: 0.65,
            people_keep_colour: false,
        };
        let p = show(custom);
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert_eq!(of(&back), custom);
    }

    #[test]
    fn params_patch_and_clamp_to_safe_ranges() {
        let mut p = show(FadeTuning::default());
        let mut set = |name: &str, v: ParamValue| {
            let address = ParamAddress::parse(&format!("/source/fade/{name}")).unwrap();
            let ok = p.apply_patch(&ParamPatch {
                address: address.clone(),
                value: v,
            });
            (ok.is_ok(), p.get_param(&address))
        };
        assert_eq!(
            set("fade_stage", ParamValue::Text("blank".into())),
            (true, Some(ParamValue::Text("blank".into())))
        );
        assert_eq!(
            set("fade_stage", ParamValue::Number(0.0)),
            (true, Some(ParamValue::Text("colour".into())))
        );
        assert!(!set("fade_stage", ParamValue::Text("neon".into())).0);
        assert_eq!(
            set("fade_seconds", ParamValue::Number(0.5)),
            (true, Some(ParamValue::Number(5.0)))
        );
        assert_eq!(
            set("fade_seconds", ParamValue::Number(999.0)),
            (true, Some(ParamValue::Number(120.0)))
        );
        assert_eq!(
            set("fade_light_level", ParamValue::Number(1.0)),
            (
                true,
                Some(ParamValue::Number(f64::from(FADE_LIGHT_RANGE.1)))
            )
        );
        assert_eq!(
            set("fade_light_level", ParamValue::Number(0.01)),
            (
                true,
                Some(ParamValue::Number(f64::from(FADE_LIGHT_RANGE.0)))
            )
        );
        assert_eq!(
            set("people_keep_colour", ParamValue::Bool(false)),
            (true, Some(ParamValue::Bool(false)))
        );
        assert!(!set("fade_seconds", ParamValue::Number(f64::NAN)).0);
    }

    #[test]
    fn hand_written_wild_numbers_are_clamped_safely() {
        let wild = FadeTuning {
            stage: FadeStage::Blank,
            fade_seconds: f32::NAN,
            light_level: f32::INFINITY,
            people_keep_colour: true,
        }
        .sane();
        assert_eq!(wild.fade_seconds, DEFAULT_FADE_SECONDS);
        assert_eq!(wild.light_level, DEFAULT_FADE_LIGHT);
        assert_eq!(
            FadeTuning {
                fade_seconds: 1.0,
                light_level: 0.99,
                ..FadeTuning::default()
            }
            .sane(),
            FadeTuning {
                fade_seconds: 5.0,
                light_level: 0.80,
                ..FadeTuning::default()
            }
        );
    }
}
