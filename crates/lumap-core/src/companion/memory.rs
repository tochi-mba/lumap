//! What the companion remembers, as lines a person can read.
//!
//! Today that is what this show says places are called: the names people use for a surface
//! ([`Surface::nicknames`](crate::project::Surface)) and the named spots on it. Both are kept in
//! the show, and [`super::places`] finds a place by them. This module only reads: nothing here
//! saves, changes or forgets anything.

use crate::project::Project;

/// Every name `project` gives the companion for a place, one plain line each, in the order the
/// show lists its surfaces. Empty when no place has been given a name.
#[must_use]
pub fn place_names(project: &Project) -> Vec<String> {
    let mut lines = Vec::new();
    for s in &project.surfaces {
        for name in &s.nicknames {
            lines.push(format!("\"{name}\" means {}", s.id));
        }
        for pin in &s.pins {
            lines.push(format!("\"{}\" is a spot on {}", pin.name, s.id));
        }
    }
    lines
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::companion::places::{resolve_place, room_surfaces};
    use crate::geom::Vec2;
    use crate::project::{demo_project, Pin};

    #[test]
    fn every_name_for_a_place_is_listed_and_an_unnamed_room_has_none() {
        let mut p = demo_project();
        assert!(place_names(&p).is_empty());
        let logo = p.surface_mut("logo").unwrap();
        logo.nicknames = vec!["the shelf".into(), "the top".into()];
        logo.pins.push(Pin {
            name: "keyhole".into(),
            at: Vec2::new(0.5, 0.5),
        });
        p.surface_mut("wall-left").unwrap().nicknames = vec!["the big wall".into()];
        assert_eq!(
            place_names(&p),
            [
                "\"the big wall\" means wall-left",
                "\"the shelf\" means logo",
                "\"the top\" means logo",
                "\"keyhole\" is a spot on logo",
            ]
        );
        // The list is true: the companion finds the place by the name it shows.
        assert_eq!(
            resolve_place(&room_surfaces(&p), "the big wall").unwrap(),
            "wall-left"
        );
    }
}
