//! What a surface says while lumap could only guess the shape of the thing it is on.

use super::Surface;
use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

/// Why the shape of a surface made from an outline is a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeGuess {
    /// The scan read the place but not how it leans: the surface is square and level as the
    /// camera saw it.
    AsSeen,
    /// Nothing says how the place lies: the surface is an upright box in the projector's picture.
    Upright,
}

impl ShapeGuess {
    /// The guess in full, and what to do about it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::AsSeen => {
                "Its shape is a guess: the scan found too few straight edges here to tell how \
                 this place leans, so it is square as the camera saw it. If a picture on it looks \
                 squeezed, drag its corners, or scan again with more of the wall in view and \
                 outline it again."
            }
            Self::Upright => {
                "Its shape is a guess: no scan says how this place leans, so it stands upright \
                 in the projector's picture. If a picture on it looks squeezed or leans, drag its \
                 corners, or scan the room and outline it again."
            }
        }
    }
}

/// A guess, and the corners it was made with: once they are moved it is a guess no more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuessedShape {
    /// Why it is one.
    pub why: ShapeGuess,
    /// The corners lumap gave the surface, normalised output coordinates.
    pub corners: [Vec2; 4],
}

impl Surface {
    /// Whether the surface still has a shape lumap guessed. Corners somebody dragged, or that
    /// were fitted to the scan since, are not a guess.
    #[must_use]
    pub fn shape_guess(&self) -> Option<ShapeGuess> {
        let now = self.warp.outer_corners();
        self.guessed
            .as_ref()
            .filter(|g| {
                let mut pairs = g.corners.iter().zip(&now);
                pairs.all(|(a, b)| a.distance(*b) < 1e-9)
            })
            .map(|g| g.why)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::{demo_project, Project};
    use crate::warp::WarpKind;

    fn guessed(why: ShapeGuess) -> Project {
        let mut p = demo_project();
        let corners = p.surfaces[0].warp.outer_corners();
        p.surfaces[0].guessed = Some(GuessedShape { why, corners });
        p
    }

    #[test]
    fn a_guess_lasts_until_a_corner_is_moved_and_goes_along_with_a_new_scan() {
        let mut p = guessed(ShapeGuess::AsSeen);
        let s = &mut p.surfaces[0];
        assert_eq!(s.shape_guess(), Some(ShapeGuess::AsSeen));
        // A scan that finds the thing somewhere else moves the surface: still a guess.
        let moved = s.warp.map_points(|q| q + Vec2::new(0.01, 0.0));
        s.follow(moved);
        assert_eq!(s.shape_guess(), Some(ShapeGuess::AsSeen));
        // A person moves it: theirs now, also when a scan then takes it along.
        s.warp = s.warp.map_points(|q| q + Vec2::new(0.0, 0.02));
        assert_eq!(s.shape_guess(), None);
        s.follow(WarpKind::default());
        assert_eq!(s.shape_guess(), None);
    }

    #[test]
    fn a_guess_is_kept_in_the_show_and_a_show_without_one_says_nothing_of_it() {
        let p = guessed(ShapeGuess::Upright);
        let text = toml::to_string(&p).unwrap();
        assert!(text.contains("why = \"upright\""), "{text}");
        let back: Project = toml::from_str(&text).unwrap();
        assert_eq!(back.surfaces[0].shape_guess(), Some(ShapeGuess::Upright));
        let plain = toml::to_string(&demo_project()).unwrap();
        assert!(!plain.contains("guessed"), "{plain}");
    }

    #[test]
    fn a_guess_says_that_it_is_one_and_what_to_do() {
        for why in [ShapeGuess::AsSeen, ShapeGuess::Upright] {
            let said = why.words();
            assert!(said.starts_with("Its shape is a guess"), "{said}");
            assert!(said.contains("drag its corners") && said.is_ascii());
        }
    }
}
