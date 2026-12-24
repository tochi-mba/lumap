//! Sources that only the running app can draw, and the black that stands in for them.
//!
//! A snow dome and the hidden strip lights are drawn by the app over the whole of a projector's
//! picture, and are added to what is there. In the project each is a plain solid with its
//! settings under [`Project::extra`]. Whatever does not draw them (`lumap render`, a thumbnail,
//! the first moment after opening a show, a dome whose object is gone) shows that solid, so it
//! has to add nothing: a white one lights the whole wall.
//!
//! Shows saved before this kept a white or a warm solid. Opening one turns it to [`STAND_IN`]
//! ([`darken`]); nothing else about the show changes and the file format is the same.

use crate::project::{Project, SourceKind};
use crate::snow_dome::SNOW_DOME_EXTRA_KEY;

/// The colour an app-drawn source keeps in the project: no light at all.
pub const STAND_IN: [f32; 4] = [0.0; 4];

/// Where the settings of each app-drawn source live under [`Project::extra`], by source id.
const APP_DRAWN: [&str; 2] = [SNOW_DOME_EXTRA_KEY, "hidden_strip_lights"];

/// True when only the running app draws `source_id`, so its colour in the project is a stand-in
/// and never something to pick, tint or fade.
#[must_use]
pub fn is_app_drawn(project: &Project, source_id: &str) -> bool {
    APP_DRAWN.iter().any(|key| {
        project
            .extra
            .get(*key)
            .and_then(toml::Value::as_table)
            .is_some_and(|sources| sources.contains_key(source_id))
    })
}

/// Turns the solid behind every app-drawn source to [`STAND_IN`]. Returns how many were not.
pub fn darken(project: &mut Project) -> usize {
    let lit: Vec<usize> = project
        .sources
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            matches!(s.kind, SourceKind::Solid { color } if color != STAND_IN)
                && is_app_drawn(project, &s.id)
        })
        .map(|(i, _)| i)
        .collect();
    for i in &lit {
        project.sources[*i].kind = SourceKind::Solid { color: STAND_IN };
    }
    lit.len()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::params::{ParamAddress, ParamPatch, ParamValue};
    use crate::project::{demo_project, Source};
    use crate::snow_dome::{read_snow_dome, write_snow_dome, DomeFalls, SnowDomeSettings};

    fn solid(p: &Project, id: &str) -> [f32; 4] {
        match p.source(id).unwrap().kind {
            SourceKind::Solid { color } => color,
            _ => panic!("{id} is not a solid"),
        }
    }

    /// A show as lumap saved it before: a white dome, warm strip lights and a real white light.
    fn old_show() -> Project {
        let mut p = demo_project();
        for (id, color) in [
            ("dome", [1.0; 4]),
            ("strip", [1.0, 0.82, 0.58, 1.0]),
            ("lamp", [1.0; 4]),
        ] {
            p.sources.push(Source {
                id: id.into(),
                kind: SourceKind::Solid { color },
            });
        }
        let dome = SnowDomeSettings {
            object: "logo".into(),
            dome_scale: 2.0,
            falls: DomeFalls::Gold,
            ..SnowDomeSettings::default()
        };
        write_snow_dome(&mut p, "dome", dome);
        let mut strips = toml::Table::new();
        strips.insert("strip".into(), toml::Value::Table(toml::Table::new()));
        p.extra
            .insert("hidden_strip_lights".into(), toml::Value::Table(strips));
        p
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_show_saved_with_a_white_dome_opens_dark_and_keeps_its_settings() {
        let old = old_show();
        let back = Project::from_toml(&old.to_toml().unwrap()).unwrap();
        assert_eq!(solid(&back, "dome"), STAND_IN);
        assert_eq!(solid(&back, "strip"), STAND_IN);
        assert_eq!(solid(&back, "lamp"), [1.0; 4], "a real light stays lit");
        assert_eq!(read_snow_dome(&back, "dome"), read_snow_dome(&old, "dome"));
        let mut again = back.clone();
        assert_eq!(darken(&mut again), 0);
        assert_eq!(again, back);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_cue_or_a_fader_cannot_light_a_stand_in() {
        let mut p = old_show();
        darken(&mut p);
        for id in ["dome", "strip", "lamp"] {
            for part in ["r", "g", "b", "a"] {
                p.apply_patch(&ParamPatch {
                    address: ParamAddress::parse(&format!("/source/{id}/color/{part}")).unwrap(),
                    value: ParamValue::Number(0.5),
                })
                .unwrap();
            }
        }
        assert_eq!(solid(&p, "dome"), STAND_IN);
        assert_eq!(solid(&p, "strip"), STAND_IN);
        assert_eq!(solid(&p, "lamp"), [0.5; 4]);
    }
}
