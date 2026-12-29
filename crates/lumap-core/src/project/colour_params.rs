//! A source's colour as four live values, `/source/<id>/color/r|g|b|a`, for every kind that
//! has a colour: a solid, a generator's tint, a room effect's, paint's and the room edges'
//! colour, a clock, the notifications banner and glow, the device status and now-playing
//! panels, a pet, an illusion and a wall widget. One reader and one writer for all of them,
//! so OSC, MIDI, cues and the inspector's colour menu see the same four addresses.

use super::SourceKind;
use crate::params::ParamValue;

/// The four parts of a colour, in the order they are stored.
pub const COLOUR_PARTS: [&str; 4] = ["r", "g", "b", "a"];

/// The colour a panel that follows its style (`auto`) starts from when one part of it is set
/// by number: white, opaque.
const AUTO_BASE: [f32; 4] = [1.0; 4];

/// The four addresses of `id`'s colour, one per line: what the colour menu copies.
#[must_use]
pub fn colour_paths(id: &str) -> String {
    COLOUR_PARTS
        .iter()
        .map(|p| format!("/source/{id}/color/{p}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn part_index(part: &str) -> Option<usize> {
    COLOUR_PARTS.iter().position(|p| *p == part)
}

/// A source's colour: one of its own, or (for the device status and now-playing panels only)
/// its style's own, `auto`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SourceColour {
    /// RGBA in `[0,1]`.
    Rgba([f32; 4]),
    /// The style's own colour.
    Auto,
}

impl SourceColour {
    /// The colour's own RGBA, `None` for `auto`.
    #[must_use]
    pub fn rgba(self) -> Option<[f32; 4]> {
        match self {
            Self::Rgba(c) => Some(c),
            Self::Auto => None,
        }
    }

    /// Whether two colours are the same, parts to within a hair.
    #[must_use]
    pub fn same(self, other: Self) -> bool {
        match (self, other) {
            (Self::Rgba(a), Self::Rgba(b)) => {
                a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-6)
            }
            (Self::Auto, Self::Auto) => true,
            _ => false,
        }
    }
}

impl SourceKind {
    /// The colour of a kind that has one; `None` for a kind with no colour of its own.
    #[must_use]
    pub fn colour(&self) -> Option<SourceColour> {
        let own = |c: &[f32; 4]| Some(SourceColour::Rgba(*c));
        let panel = |c: &Option<[f32; 4]>| Some(c.map_or(SourceColour::Auto, SourceColour::Rgba));
        match self {
            Self::Solid { color }
            | Self::Room { color, .. }
            | Self::Paint { color, .. }
            | Self::RoomEdges { color, .. }
            | Self::Generator { color, .. }
            | Self::Clock { color, .. }
            | Self::Notifications { color, .. }
            | Self::NoticeGlow { color, .. } => own(color),
            Self::Pet(p) => own(&p.color),
            Self::Illusion(i) => own(&i.color),
            Self::Widget(w) => own(&w.color),
            Self::DeviceStatus(d) => panel(&d.color),
            Self::NowPlaying(np) => panel(&np.color),
            Self::TestPattern { .. }
            | Self::Image { .. }
            | Self::Spout { .. }
            | Self::Video { .. }
            | Self::Sequence { .. }
            | Self::Camera { .. }
            | Self::RoomView { .. }
            | Self::Screen(_)
            | Self::Turns(_)
            | Self::BringToLife(_) => None,
        }
    }

    /// Sets the colour of a kind that has one. Only the device status and now-playing panels
    /// take `auto`. False when the kind has no colour or cannot be `auto`.
    pub fn set_colour(&mut self, colour: SourceColour) -> bool {
        let fixed = match self {
            Self::Solid { color }
            | Self::Room { color, .. }
            | Self::Paint { color, .. }
            | Self::RoomEdges { color, .. }
            | Self::Generator { color, .. }
            | Self::Clock { color, .. }
            | Self::Notifications { color, .. }
            | Self::NoticeGlow { color, .. } => color,
            Self::Pet(p) => &mut p.color,
            Self::Illusion(i) => &mut i.color,
            Self::Widget(w) => &mut w.color,
            Self::DeviceStatus(d) => {
                d.color = colour.rgba();
                return true;
            }
            Self::NowPlaying(np) => {
                np.color = colour.rgba();
                return true;
            }
            _ => return false,
        };
        match colour {
            SourceColour::Rgba(c) => {
                *fixed = c;
                true
            }
            SourceColour::Auto => false,
        }
    }
}

/// Whether `/source/<id>/<rest>` is one part of a colour of this kind: `rest` is
/// `color/<r|g|b|a>` and the kind has a colour.
pub(super) fn is_colour_address(kind: &SourceKind, rest: &[&str]) -> bool {
    matches!(rest, ["color", part] if part_index(part).is_some()) && kind.colour().is_some()
}

/// The value at a colour address (see [`is_colour_address`]); `None` for a panel that follows
/// its style (it has no number until one part is set) or any other address.
pub(super) fn colour_param(kind: &SourceKind, rest: &[&str]) -> Option<ParamValue> {
    let ["color", part] = rest else {
        return None;
    };
    let i = part_index(part)?;
    let c = kind.colour()?.rgba()?;
    Some(ParamValue::Number(f64::from(c[i])))
}

/// Sets one part of a colour, clamped to 0..1: `Some(true)` when set, `Some(false)` for a
/// value that is not a finite number, `None` when `rest` is not `color/<r|g|b|a>` or the kind
/// has no colour. A panel that followed its style starts from white.
pub(super) fn apply_colour(
    kind: &mut SourceKind,
    rest: &[&str],
    value: &ParamValue,
) -> Option<bool> {
    let ["color", part] = rest else {
        return None;
    };
    let colour = kind.colour()?;
    let i = part_index(part)?;
    let Some(v) = value.as_f64().filter(|v| v.is_finite()) else {
        return Some(false);
    };
    let mut c = colour.rgba().unwrap_or(AUTO_BASE);
    #[allow(clippy::cast_possible_truncation)]
    {
        c[i] = v.clamp(0.0, 1.0) as f32;
    }
    Some(kind.set_colour(SourceColour::Rgba(c)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch};
    use crate::project::{
        demo_project, BannerLook, DeviceStatus, LookTuning, NowPlaying, PictureFrame, Project,
        Source, WidgetConfig,
    };

    fn every_coloured_kind() -> Vec<(&'static str, SourceKind)> {
        vec![
            ("solid", SourceKind::Solid { color: [0.5; 4] }),
            (
                "gen",
                SourceKind::Generator {
                    pattern: crate::project::GeneratorKind::ALL[0],
                    speed: 1.0,
                    color: [0.5; 4],
                    audio_reactive: false,
                    beats_per_cycle: None,
                    dial: None,
                    restart_token: 0,
                    own: LookTuning::default(),
                },
            ),
            (
                "banner",
                SourceKind::Notifications {
                    speed: 2.5,
                    color: [0.5; 4],
                    passes: 2,
                    wide: 4.0,
                    images: true,
                    image_peak: 0.5,
                    picture: PictureFrame::default(),
                    banner: BannerLook::default(),
                },
            ),
            (
                "glow",
                serde_json::from_value(serde_json::json!({"kind": "notice_glow"})).unwrap(),
            ),
            (
                "clock",
                serde_json::from_value(serde_json::json!({"kind": "clock"})).unwrap(),
            ),
            ("pet", SourceKind::Pet(crate::pet::PetConfig::default())),
            (
                "illusion",
                SourceKind::Illusion(crate::illusion::IllusionConfig::default()),
            ),
            ("widget", SourceKind::Widget(WidgetConfig::default())),
            ("status", SourceKind::DeviceStatus(DeviceStatus::default())),
            ("playing", SourceKind::NowPlaying(NowPlaying::default())),
        ]
    }

    fn project() -> Project {
        let mut p = demo_project();
        for (id, kind) in every_coloured_kind() {
            p.sources.push(Source {
                id: id.into(),
                kind,
            });
        }
        p
    }

    fn get(p: &Project, a: &str) -> Option<ParamValue> {
        p.get_param(&ParamAddress::parse(a).unwrap())
    }

    fn set(p: &mut Project, a: &str, v: f64) -> Result<(), crate::project::ProjectError> {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(a).unwrap(),
            value: ParamValue::Number(v),
        })
    }

    #[test]
    fn every_colour_has_four_live_parts() {
        let mut p = project();
        for (id, _) in every_coloured_kind() {
            for (n, part) in COLOUR_PARTS.iter().enumerate() {
                let a = format!("/source/{id}/color/{part}");
                let v = 0.1 + 0.2 * n as f64;
                set(&mut p, &a, v).unwrap_or_else(|e| panic!("{a}: {e}"));
                let got = get(&p, &a).and_then(|v| v.as_f64()).unwrap();
                assert!((got - v).abs() < 1e-6, "{a}: {got}");
            }
        }
    }

    #[test]
    fn a_part_is_clamped_and_a_bad_value_or_part_refused() {
        let mut p = project();
        set(&mut p, "/source/widget/color/r", 7.0).unwrap();
        assert_eq!(
            get(&p, "/source/widget/color/r"),
            Some(ParamValue::Number(1.0))
        );
        set(&mut p, "/source/pet/color/g", -1.0).unwrap();
        assert_eq!(
            get(&p, "/source/pet/color/g"),
            Some(ParamValue::Number(0.0))
        );
        assert!(set(&mut p, "/source/banner/color/b", f64::NAN).is_err());
        assert!(set(&mut p, "/source/illusion/color/x", 0.5).is_err());
        assert_eq!(get(&p, "/source/illusion/color/x"), None);
        // A kind with no colour has no colour address.
        assert_eq!(get(&p, "/source/grid/color/r"), None);
        assert!(set(&mut p, "/source/grid/color/r", 0.5).is_err());
    }

    #[test]
    fn a_panel_that_follows_its_style_has_no_number_until_one_part_is_set() {
        let mut p = project();
        assert_eq!(get(&p, "/source/status/color/r"), None);
        set(&mut p, "/source/status/color/r", 0.25).unwrap();
        let Some(SourceKind::DeviceStatus(d)) = p.source("status").map(|s| s.kind.clone()) else {
            panic!("status");
        };
        assert_eq!(d.color, Some([0.25, 1.0, 1.0, 1.0]));
        set(&mut p, "/source/playing/color/a", 0.5).unwrap();
        assert_eq!(
            get(&p, "/source/playing/color/a"),
            Some(ParamValue::Number(0.5))
        );
        // The hex address still reads and sets the whole colour.
        assert_eq!(
            get(&p, "/source/status/color"),
            Some(ParamValue::Text("#40ffff".into()))
        );
    }

    #[test]
    fn a_colour_is_set_whole_and_only_panels_go_back_to_auto() {
        let mut k = SourceKind::Widget(WidgetConfig::default());
        assert!(k.set_colour(SourceColour::Rgba([0.1, 0.2, 0.3, 0.4])));
        assert_eq!(k.colour(), Some(SourceColour::Rgba([0.1, 0.2, 0.3, 0.4])));
        assert!(
            !k.set_colour(SourceColour::Auto),
            "a widget always has a colour of its own"
        );
        let mut d = SourceKind::DeviceStatus(DeviceStatus::default());
        assert!(d.set_colour(SourceColour::Rgba([0.5; 4])));
        assert!(d.set_colour(SourceColour::Auto));
        assert_eq!(d.colour(), Some(SourceColour::Auto));
        let mut grid = SourceKind::TestPattern {
            pattern: crate::project::TestPattern::Grid,
        };
        assert_eq!(grid.colour(), None);
        assert!(!grid.set_colour(SourceColour::Rgba([1.0; 4])));
        assert!(SourceColour::Rgba([0.5; 4]).same(SourceColour::Rgba([0.5; 4])));
        assert!(!SourceColour::Rgba([0.5; 4]).same(SourceColour::Rgba([0.6; 4])));
        assert!(!SourceColour::Rgba([0.5; 4]).same(SourceColour::Auto));
        assert!(SourceColour::Auto.same(SourceColour::Auto));
        assert_eq!(SourceColour::Auto.rgba(), None);
        assert_eq!(
            colour_paths("w"),
            "/source/w/color/r\n/source/w/color/g\n/source/w/color/b\n/source/w/color/a"
        );
    }
}
