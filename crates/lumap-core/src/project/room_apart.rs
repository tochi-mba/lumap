//! What a person can set of the room effect The room comes apart, beside the settings every
//! room effect has ([`super::RoomTuning`]): how wild it is, how many points of light, how long
//! the room stays apart, and whether it takes the room's own colours or two that were chosen.
//!
//! Each is left out of a project file while it is at its default, and each is a parameter of
//! the source (`/source/<id>/wildness` and the rest), so OSC, MIDI, cues and undo reach it.

use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// The least and the most seconds the room stays apart.
pub const APART_SECONDS: (f32, f32) = (4.0, 90.0);

/// How The room comes apart is set.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApartTuning {
    /// How wild the points fly, 0 (a slow drift) to 1 (a storm).
    #[serde(skip_serializing_if = "is_wildness")]
    pub wildness: f32,
    /// How many points of light, 0 (a few thousand) to 1 (all there are).
    #[serde(skip_serializing_if = "is_points")]
    pub points: f32,
    /// How long the room stays apart each time, in seconds.
    #[serde(skip_serializing_if = "is_seconds")]
    pub apart_seconds: f32,
    /// The points take the colours of the room; off, the source's tint and `second_color`.
    #[serde(skip_serializing_if = "is_on")]
    pub room_colors: bool,
    /// The second of the two chosen colours, red, green and blue, 0 to 1.
    #[serde(skip_serializing_if = "is_second")]
    pub second_color: [f32; 3],
}

impl Default for ApartTuning {
    fn default() -> Self {
        Self {
            wildness: 0.5,
            points: 0.6,
            apart_seconds: 16.0,
            room_colors: true,
            second_color: [1.0, 0.35, 0.75],
        }
    }
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_wildness(v: &f32) -> bool {
    same(*v, ApartTuning::default().wildness)
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_points(v: &f32) -> bool {
    same(*v, ApartTuning::default().points)
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_seconds(v: &f32) -> bool {
    same(*v, ApartTuning::default().apart_seconds)
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_on(v: &bool) -> bool {
    *v
}

fn is_second(v: &[f32; 3]) -> bool {
    let usual = ApartTuning::default().second_color;
    v.iter().zip(usual).all(|(a, b)| same(*a, b))
}

/// `v` within `lo` to `hi`; `usual` when it is not a number.
fn within(v: f32, (lo, hi): (f32, f32), usual: f32) -> f32 {
    if v.is_nan() {
        usual
    } else {
        v.clamp(lo, hi)
    }
}

impl ApartTuning {
    /// The parameter names, in the order an inspector shows them. The second colour has one
    /// for each of its parts.
    pub const PARAMS: [&'static str; 7] = [
        "wildness",
        "points",
        "apart_seconds",
        "room_colors",
        "second_r",
        "second_g",
        "second_b",
    ];

    fn part(name: &str) -> Option<usize> {
        ["second_r", "second_g", "second_b"]
            .iter()
            .position(|p| *p == name)
    }

    /// The value of the setting called `name`, as a parameter.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<ParamValue> {
        let number = |v: f32| Some(ParamValue::Number(f64::from(v)));
        match name {
            "wildness" => number(self.wildness),
            "points" => number(self.points),
            "apart_seconds" => number(self.apart_seconds),
            "room_colors" => Some(ParamValue::Bool(self.room_colors)),
            _ => number(self.second_color[Self::part(name)?]),
        }
    }

    /// Sets `name` to `v`, kept in its range: `None` when `name` is not one of these,
    /// `Some(false)` when `v` is not a value it takes.
    pub fn apply(&mut self, name: &str, v: &ParamValue) -> Option<bool> {
        if name == "room_colors" {
            return Some(v.as_bool().map(|b| self.room_colors = b).is_some());
        }
        let (slot, (lo, hi)) = match name {
            "wildness" => (&mut self.wildness, (0.0, 1.0)),
            "points" => (&mut self.points, (0.0, 1.0)),
            "apart_seconds" => (&mut self.apart_seconds, APART_SECONDS),
            _ => (&mut self.second_color[Self::part(name)?], (0.0, 1.0)),
        };
        let number = v.as_f64().filter(|n| n.is_finite());
        let set = number.map(|n| *slot = n.clamp(f64::from(lo), f64::from(hi)) as f32);
        Some(set.is_some())
    }

    /// These settings as the effect may draw with them, whatever a hand-written file said.
    #[must_use]
    pub fn sane(self) -> Self {
        let usual = Self::default();
        Self {
            wildness: within(self.wildness, (0.0, 1.0), usual.wildness),
            points: within(self.points, (0.0, 1.0), usual.points),
            apart_seconds: within(self.apart_seconds, APART_SECONDS, usual.apart_seconds),
            room_colors: self.room_colors,
            second_color: std::array::from_fn(|i| {
                within(self.second_color[i], (0.0, 1.0), usual.second_color[i])
            }),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::{demo_project, Project, RoomEffect, RoomTuning, Source, SourceKind};

    fn show(apart: ApartTuning) -> Project {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "apart".into(),
            kind: SourceKind::Room {
                projector: "left".into(),
                effect: RoomEffect::RoomApart,
                color: RoomEffect::RoomApart.default_color(),
                speed: 1.0,
                text: String::new(),
                tuning: RoomTuning {
                    apart,
                    ..RoomTuning::default()
                },
            },
        });
        p
    }

    fn of(p: &Project) -> ApartTuning {
        match &p.source("apart").unwrap().kind {
            SourceKind::Room { tuning, .. } => tuning.apart,
            other => panic!("not a room source: {other:?}"),
        }
    }

    #[test]
    fn the_defaults_stay_out_of_a_file_and_the_rest_comes_back() {
        let plain = show(ApartTuning::default()).to_toml().unwrap();
        let apart_section = plain
            .split("id = \"apart\"")
            .nth(1)
            .unwrap()
            .split("\n[")
            .next()
            .unwrap();
        for name in [
            "wildness",
            "points",
            "apart_seconds",
            "room_colors",
            "second_color",
        ] {
            assert!(!apart_section.contains(name), "{name}");
        }
        let set = ApartTuning {
            wildness: 0.25,
            points: 1.0,
            apart_seconds: 30.0,
            room_colors: false,
            second_color: [0.0, 0.5, 1.0],
        };
        let p = show(set);
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert_eq!(back, p);
        assert_eq!(of(&back), set);
    }

    #[test]
    fn every_setting_is_a_parameter_of_the_source_and_keeps_its_range() {
        let mut p = show(ApartTuning::default());
        let mut set = |name: &str, v: ParamValue| {
            let address = ParamAddress::parse(&format!("/source/apart/{name}")).unwrap();
            let ok = p.apply_patch(&ParamPatch {
                address: address.clone(),
                value: v,
            });
            (ok.is_ok(), p.get_param(&address))
        };
        for name in ApartTuning::PARAMS {
            let (ok, now) = set(name, ParamValue::Number(1.0));
            assert!(ok && now.is_some(), "{name}");
        }
        let (_, long) = set("apart_seconds", ParamValue::Number(9000.0));
        assert_eq!(long, Some(ParamValue::Number(90.0)));
        let (_, none) = set("wildness", ParamValue::Number(-2.0));
        assert_eq!(none, Some(ParamValue::Number(0.0)));
        assert!(!set("points", ParamValue::Number(f64::NAN)).0);
        assert!(!set("points", ParamValue::Text("many".into())).0);
        assert!(!set("third_r", ParamValue::Number(1.0)).0);
        assert_eq!(of(&p).second_color, [1.0; 3]);
    }

    #[test]
    fn a_hand_written_file_cannot_hand_it_a_wild_number() {
        let wild = ApartTuning {
            wildness: f32::NAN,
            points: 7.0,
            apart_seconds: -1.0,
            room_colors: true,
            second_color: [f32::NAN, 2.0, -1.0],
        };
        let sane = wild.sane();
        assert_eq!((sane.wildness, sane.points), (0.5, 1.0));
        assert_eq!(sane.apart_seconds, APART_SECONDS.0);
        assert_eq!(sane.second_color, [1.0, 1.0, 0.0]);
        assert_eq!(ApartTuning::default().sane(), ApartTuning::default());
    }
}
