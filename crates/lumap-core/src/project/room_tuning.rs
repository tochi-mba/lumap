//! How a room effect is tuned: how strong it is, how much it answers to the room's sound, and
//! whether it keeps off the clutter and watches the camera.
//!
//! These sit beside a room source's other settings in a project file, each left out while it
//! is at its default, so a show written before they existed reads and writes as it always
//! did. Each is a parameter of the source (`/source/<id>/intensity` and the rest), so OSC,
//! MIDI, cues and undo reach it like any other.

use super::{ApartTuning, ChristmasLook, FadeTuning};
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// How strong a room effect is when a show does not say.
pub const ROOM_INTENSITY: f32 = 0.75;
/// How much a room effect answers to sound when a show does not say.
pub const ROOM_AUDIO_REACT: f32 = 0.5;

/// A room effect's tuning.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RoomTuning {
    /// How strong the effect is, 0 (barely there) to 1 (all of it): how much light, how many
    /// particles, how far it reaches. Each effect reads it its own way.
    #[serde(default = "default_intensity", skip_serializing_if = "is_intensity")]
    pub intensity: f32,
    /// How much the effect moves with the room's sound, 0 (not at all) to 1; read by the
    /// effects that say they use sound.
    #[serde(
        default = "default_audio_react",
        skip_serializing_if = "is_audio_react"
    )]
    pub audio_react: f32,
    /// Keeps the effect's light off what the scan marked as clutter to keep dark.
    #[serde(default = "super::default_true", skip_serializing_if = "is_true")]
    pub respect_clutter: bool,
    /// Lets the live camera add to an effect that does not need it: people's shadows and
    /// hands join in while a camera watches. Off, such an effect never opens the camera.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camera_react: bool,
    /// How *Christmas room* is dressed; read by that effect alone.
    #[serde(flatten)]
    pub christmas: ChristmasLook,
    /// What only The room comes apart has.
    #[serde(flatten)]
    pub apart: ApartTuning,
    /// What only Fade the Room has.
    #[serde(flatten)]
    pub fade: FadeTuning,
}

impl super::RoomEffect {
    /// The tuning it starts with when a person adds it. *Hold still* and *Fade the Room* use
    /// the camera for people by default; every other effect starts as [`RoomTuning::default`].
    #[must_use]
    pub fn start_tuning(self) -> RoomTuning {
        RoomTuning {
            camera_react: matches!(self, Self::Stillness | Self::FadeTheRoom),
            ..RoomTuning::default()
        }
    }
}

impl Default for RoomTuning {
    fn default() -> Self {
        Self {
            intensity: ROOM_INTENSITY,
            audio_react: ROOM_AUDIO_REACT,
            respect_clutter: true,
            camera_react: false,
            christmas: ChristmasLook::default(),
            apart: ApartTuning::default(),
            fade: FadeTuning::default(),
        }
    }
}

fn default_intensity() -> f32 {
    ROOM_INTENSITY
}

fn default_audio_react() -> f32 {
    ROOM_AUDIO_REACT
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_intensity(v: &f32) -> bool {
    (*v - ROOM_INTENSITY).abs() < f32::EPSILON
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_audio_react(v: &f32) -> bool {
    (*v - ROOM_AUDIO_REACT).abs() < f32::EPSILON
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_true(v: &bool) -> bool {
    *v
}

/// A share from 0 to 1 out of a number a file or a controller gave: not-a-number reads as
/// `fallback`, anything else as the nearest share.
fn share(v: f32, fallback: f32) -> f32 {
    if v.is_nan() {
        fallback
    } else {
        v.clamp(0.0, 1.0)
    }
}

impl RoomTuning {
    /// The parameter names, in the order an inspector shows them.
    pub const PARAMS: [&'static str; 4] = [
        "intensity",
        "audio_react",
        "respect_clutter",
        "camera_react",
    ];

    /// The value of the setting called `name`, as a parameter.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<ParamValue> {
        Some(match name {
            "intensity" => ParamValue::Number(f64::from(self.intensity)),
            "audio_react" => ParamValue::Number(f64::from(self.audio_react)),
            "respect_clutter" => ParamValue::Bool(self.respect_clutter),
            "camera_react" => ParamValue::Bool(self.camera_react),
            _ => {
                return self
                    .christmas
                    .param(name)
                    .or_else(|| self.apart.param(name))
                    .or_else(|| self.fade.param(name))
            }
        })
    }

    /// Sets `name` to `v`: `None` when `name` is not one of these settings, `Some(false)` when
    /// `v` is not a value it takes. The two shares take any finite number (a switch counts as
    /// 0 or 1) and keep it within 0 to 1; the two switches take a switch, a number (anything
    /// but 0 is on) or `on`/`off`.
    pub fn apply(&mut self, name: &str, v: &ParamValue) -> Option<bool> {
        let number = || v.as_f64().filter(|n| n.is_finite());
        let ok = match name {
            "intensity" => number().map(|n| self.intensity = n.clamp(0.0, 1.0) as f32),
            "audio_react" => number().map(|n| self.audio_react = n.clamp(0.0, 1.0) as f32),
            "respect_clutter" => v.as_bool().map(|b| self.respect_clutter = b),
            "camera_react" => v.as_bool().map(|b| self.camera_react = b),
            _ => {
                return self
                    .christmas
                    .apply(name, v)
                    .or_else(|| self.apart.apply(name, v))
                    .or_else(|| self.fade.apply(name, v))
            }
        };
        Some(ok.is_some())
    }

    /// These settings as an effect may draw with them: both shares finite and within 0 to 1,
    /// whatever a hand-written file said.
    #[must_use]
    pub fn sane(self) -> Self {
        Self {
            intensity: share(self.intensity, ROOM_INTENSITY),
            audio_react: share(self.audio_react, ROOM_AUDIO_REACT),
            christmas: self.christmas.sane(),
            apart: self.apart.sane(),
            fade: self.fade.sane(),
            ..self
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::{demo_project, Project, RoomEffect, Source, SourceKind};

    /// A room source as a show written before the tuning existed names it.
    const OLD_SOURCE: &str = r#"
id = "snow"
kind = "room"
projector = "left"
effect = "snow"
color = [1.0, 1.0, 1.0, 1.0]
speed = 1.5
"#;

    fn tuning_of(source: &Source) -> RoomTuning {
        match &source.kind {
            SourceKind::Room { tuning, .. } => *tuning,
            other => panic!("not a room source: {other:?}"),
        }
    }

    fn with_snow(tuning: RoomTuning) -> Project {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "snow".into(),
            kind: SourceKind::Room {
                projector: "left".into(),
                effect: RoomEffect::Snow,
                color: [1.0; 4],
                speed: 1.0,
                text: String::new(),
                tuning,
            },
        });
        p
    }

    fn patch(p: &mut Project, name: &str, value: ParamValue) -> bool {
        let address = ParamAddress::parse(&format!("/source/snow/{name}")).unwrap();
        p.apply_patch(&ParamPatch { address, value }).is_ok()
    }

    fn read(p: &Project, name: &str) -> Option<ParamValue> {
        p.get_param(&ParamAddress::parse(&format!("/source/snow/{name}")).unwrap())
    }

    #[test]
    fn a_show_written_before_the_tuning_reads_with_the_defaults_and_writes_back_the_same() {
        let old: Source = toml::from_str(OLD_SOURCE).unwrap();
        let tuning = tuning_of(&old);
        assert_eq!(tuning, RoomTuning::default());
        assert_eq!(tuning.intensity, 0.75);
        assert_eq!(tuning.audio_react, 0.5);
        assert!(tuning.respect_clutter && !tuning.camera_react);
        // Nothing of the tuning is written while it is at its defaults.
        let written = toml::to_string(&old).unwrap();
        for name in RoomTuning::PARAMS {
            assert!(!written.contains(name), "{name} in {written}");
        }
        assert_eq!(toml::from_str::<Source>(&written).unwrap(), old);
        // The same inside a whole show from before: it opens, valid, with the defaults.
        let show = r#"
name = "winter"
[[outputs]]
id = "left"
size = [1280, 720]
[[sources]]
id = "snow"
kind = "room"
projector = "left"
effect = "snow"
"#;
        let p = Project::from_toml(show).unwrap();
        assert!(p.is_valid());
        assert_eq!(tuning_of(p.source("snow").unwrap()), RoomTuning::default());
        assert!(!p.to_toml().unwrap().contains("intensity"));
    }

    #[test]
    fn a_tuned_source_round_trips_through_toml_and_through_a_whole_show() {
        let tuned = RoomTuning {
            intensity: 0.25,
            audio_react: 1.0,
            respect_clutter: false,
            camera_react: true,
            ..RoomTuning::default()
        };
        let p = with_snow(tuned);
        let text = p.to_toml().unwrap();
        for line in [
            "intensity = 0.25",
            "audio_react = 1.0",
            "respect_clutter = false",
            "camera_react = true",
        ] {
            assert!(text.contains(line), "{line} not in {text}");
        }
        let back = Project::from_toml(&text).unwrap();
        assert_eq!(back, p);
        assert_eq!(tuning_of(back.source("snow").unwrap()), tuned);
        // A file that sets one of them leaves the others at their defaults.
        let one: Source = toml::from_str(&format!("{OLD_SOURCE}camera_react = true\n")).unwrap();
        assert_eq!(
            tuning_of(&one),
            RoomTuning {
                camera_react: true,
                ..RoomTuning::default()
            }
        );
    }

    #[test]
    fn every_setting_is_a_parameter_of_the_source() {
        let mut p = with_snow(RoomTuning::default());
        assert_eq!(read(&p, "intensity"), Some(ParamValue::Number(0.75)));
        assert_eq!(read(&p, "audio_react"), Some(ParamValue::Number(0.5)));
        assert_eq!(read(&p, "respect_clutter"), Some(ParamValue::Bool(true)));
        assert_eq!(read(&p, "camera_react"), Some(ParamValue::Bool(false)));
        assert!(patch(&mut p, "intensity", ParamValue::Number(0.25)));
        assert!(patch(&mut p, "audio_react", ParamValue::Number(1.0)));
        assert!(patch(&mut p, "respect_clutter", ParamValue::Bool(false)));
        assert!(patch(&mut p, "camera_react", ParamValue::Bool(true)));
        assert_eq!(read(&p, "intensity"), Some(ParamValue::Number(0.25)));
        assert_eq!(read(&p, "audio_react"), Some(ParamValue::Number(1.0)));
        assert_eq!(read(&p, "respect_clutter"), Some(ParamValue::Bool(false)));
        assert_eq!(read(&p, "camera_react"), Some(ParamValue::Bool(true)));
        assert_eq!(
            tuning_of(p.source("snow").unwrap()),
            RoomTuning {
                intensity: 0.25,
                audio_react: 1.0,
                respect_clutter: false,
                camera_react: true,
                ..RoomTuning::default()
            }
        );
        // The source's older parameters are where they were.
        assert_eq!(read(&p, "speed"), Some(ParamValue::Number(1.0)));
        assert!(patch(&mut p, "speed", ParamValue::Number(2.0)));
        assert_eq!(read(&p, "speed"), Some(ParamValue::Number(2.0)));
        // No such setting, and no such setting on another kind of source.
        assert_eq!(read(&p, "glow"), None);
        assert!(!patch(&mut p, "glow", ParamValue::Number(1.0)));
        assert!(matches!(
            p.source("grid").unwrap().kind,
            SourceKind::TestPattern { .. }
        ));
        let other = ParamAddress::parse("/source/grid/intensity").unwrap();
        assert_eq!(p.get_param(&other), None);
        let refused = p.apply_patch(&ParamPatch {
            address: other,
            value: ParamValue::Number(0.5),
        });
        assert!(refused.is_err());
    }

    #[test]
    fn values_are_kept_in_range_and_only_what_is_no_value_is_refused() {
        let mut p = with_snow(RoomTuning::default());
        // A share past either end is the nearest end.
        assert!(patch(&mut p, "intensity", ParamValue::Number(7.0)));
        assert_eq!(read(&p, "intensity"), Some(ParamValue::Number(1.0)));
        assert!(patch(&mut p, "audio_react", ParamValue::Number(-3.0)));
        assert_eq!(read(&p, "audio_react"), Some(ParamValue::Number(0.0)));
        // A switch is a number (0 or 1) and a number is a switch (anything but 0 is on).
        assert!(patch(&mut p, "intensity", ParamValue::Bool(false)));
        assert_eq!(read(&p, "intensity"), Some(ParamValue::Number(0.0)));
        assert!(patch(&mut p, "intensity", ParamValue::Bool(true)));
        assert_eq!(read(&p, "intensity"), Some(ParamValue::Number(1.0)));
        assert!(patch(&mut p, "camera_react", ParamValue::Number(1.0)));
        assert_eq!(read(&p, "camera_react"), Some(ParamValue::Bool(true)));
        assert!(patch(&mut p, "respect_clutter", ParamValue::Number(0.0)));
        assert_eq!(read(&p, "respect_clutter"), Some(ParamValue::Bool(false)));
        // Text that says a number or a switch is one.
        assert!(patch(
            &mut p,
            "audio_react",
            ParamValue::Text("0.25".into())
        ));
        assert_eq!(read(&p, "audio_react"), Some(ParamValue::Number(0.25)));
        assert!(patch(
            &mut p,
            "respect_clutter",
            ParamValue::Text("on".into())
        ));
        assert_eq!(read(&p, "respect_clutter"), Some(ParamValue::Bool(true)));
        // Not-a-number, an infinity and words that say nothing are refused, and change nothing.
        let before = tuning_of(p.source("snow").unwrap());
        assert!(!patch(&mut p, "intensity", ParamValue::Number(f64::NAN)));
        assert!(!patch(
            &mut p,
            "audio_react",
            ParamValue::Number(f64::INFINITY)
        ));
        assert!(!patch(&mut p, "intensity", ParamValue::Text("loud".into())));
        assert!(!patch(
            &mut p,
            "camera_react",
            ParamValue::Text("maybe".into())
        ));
        assert_eq!(tuning_of(p.source("snow").unwrap()), before);
    }

    #[test]
    fn a_hand_written_file_cannot_hand_an_effect_a_wild_number() {
        let wild = RoomTuning {
            intensity: f32::NAN,
            audio_react: 9.0,
            respect_clutter: false,
            camera_react: true,
            ..RoomTuning::default()
        };
        let sane = wild.sane();
        assert_eq!(sane.intensity, ROOM_INTENSITY);
        assert_eq!(sane.audio_react, 1.0);
        assert!(!sane.respect_clutter && sane.camera_react);
        let low = RoomTuning {
            intensity: -1.0,
            audio_react: f32::NAN,
            ..RoomTuning::default()
        };
        assert_eq!(low.sane().intensity, 0.0);
        assert_eq!(low.sane().audio_react, ROOM_AUDIO_REACT);
        assert_eq!(RoomTuning::default().sane(), RoomTuning::default());
        // The helpers that keep defaults out of a file.
        assert!(is_intensity(&ROOM_INTENSITY) && !is_intensity(&0.5));
        assert!(is_audio_react(&ROOM_AUDIO_REACT) && !is_audio_react(&0.75));
        let mut t = RoomTuning::default();
        assert_eq!(t.apply("nothing", &ParamValue::Bool(true)), None);
        assert_eq!(t.param("nothing"), None);
        assert_eq!(
            t.apply("intensity", &ParamValue::Text("x".into())),
            Some(false)
        );
        for name in RoomTuning::PARAMS {
            assert!(t.param(name).is_some(), "{name}");
        }
    }
}
