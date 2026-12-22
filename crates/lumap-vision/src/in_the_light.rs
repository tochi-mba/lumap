//! Is somebody in the projector's light? Place by place, from one camera picture, with every
//! case that cannot be told from the picture answered as if somebody were there.
//!
//! [`shadow::outside`] finds what differs from the empty room. Where it finds nothing there may
//! be nobody, or the picture may be one in which nobody could have been seen: too dark, changing
//! too much, or not in the camera's view. [`judge`] tells these apart, so whoever turns the light
//! up on a place can first ask that somebody there *would* have been seen.
//!
//! Cases it does not catch, and calls nobody:
//!
//! * A body within a margin of the lit wall's brightness (a white shirt), where it also hides
//!   its own shadow from the camera; and any brighter one where the wall is within a margin of
//!   the brightest the camera can tell.
//! * A shadow on a dim place that the rest of a bright picture lights by way of the room. That
//!   light and a room brighter than its scan share the one margin allowed for both.
//! * A soft shadow, of somebody near the lens, that takes less than a margin off a dim place.
//! * Somebody who came after the picture was taken, or who covers only a part of the place that
//!   its one camera pixel does not see.
//!
//! It decides no light and keeps nothing between pictures.

use crate::shadow::{self, ShadowSettings};
use crate::Gray;

/// Why a place cannot be judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The camera does not see it, or the pictures do not belong together.
    OutOfView,
    /// Something differs, but it is too small to be a person: the rim of one, or a speck.
    Small,
    /// So little light falls there that a shadow would look like the wall.
    TooDark,
    /// What is shown there changes so much that a body could have any of its brightnesses.
    Changing,
}

/// What one camera picture says about one place of the projector's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// The place looks as it does in the empty room, and a shadow on it would have shown.
    Nobody,
    /// Something is there that the light on the wall does not explain.
    Somebody,
    /// It cannot be told. Treated as somebody.
    CannotTell(Why),
}

impl Seen {
    /// True unless it is sure that nobody is there: the light must not be turned up here.
    #[must_use]
    pub fn treat_as_there(self) -> bool {
        self != Self::Nobody
    }
}

/// The empty room as the camera should see it. All of one size, the camera picture's.
#[derive(Debug, Clone, Copy)]
pub struct EmptyRoom<'a> {
    /// Under the least light that may have been on the wall when the picture was taken.
    pub dimmest: &'a Gray,
    /// Under the most.
    pub brightest: &'a Gray,
    /// With the projector dark.
    pub black: &'a Gray,
}

/// Judges the camera's picture `observed`. `cells` gives, for each place of the projector's
/// picture, the camera pixel that sees it; the answer has one entry for each.
///
/// `settings.margin` is how far a pixel must be off to count as different, so the room may have
/// grown brighter by nearly that much since `black` was taken without any pixel saying so. A
/// shadow is then that much brighter than `black` too, and still has to be a margin darker than
/// the wall. So a place is only judged where the wall is at least two margins over `black`.
#[must_use]
pub fn judge(
    observed: &Gray,
    room: &EmptyRoom<'_>,
    cells: &[Option<(u32, u32)>],
    settings: &ShadowSettings,
) -> Vec<Seen> {
    let (w, h) = (observed.width, observed.height);
    let fits = |g: &Gray| (g.width, g.height) == (w, h) && g.is_consistent();
    if ![observed, room.dimmest, room.brightest, room.black]
        .into_iter()
        .all(fits)
    {
        return vec![Seen::CannotTell(Why::OutOfView); cells.len()];
    }
    let different = shadow::outside(observed, room.dimmest, room.brightest, settings);
    let two_margins = 2 * u16::from(settings.margin);
    cells
        .iter()
        .map(|cell| {
            let Some((x, y)) = cell.filter(|(x, y)| *x < w && *y < h) else {
                return Seen::CannotTell(Why::OutOfView);
            };
            if different.get(x, y) > 0 {
                return Seen::Somebody;
            }
            let (o, lo, hi) = (
                observed.get(x, y),
                room.dimmest.get(x, y),
                room.brightest.get(x, y),
            );
            if lo.saturating_sub(o).max(o.saturating_sub(hi)) >= settings.margin {
                Seen::CannotTell(Why::Small)
            } else if u16::from(lo.saturating_sub(room.black.get(x, y))) < two_margins {
                Seen::CannotTell(Why::TooDark)
            } else if u16::from(hi.saturating_sub(lo)) >= two_margins {
                // The change hides at least as many brightnesses of a body as the margins do.
                Seen::CannotTell(Why::Changing)
            } else {
                Seen::Nobody
            }
        })
        .collect()
}

/// True unless every place is surely empty. No places at all is not sure.
#[must_use]
pub fn somebody_may_be_there(places: &[Seen]) -> bool {
    places.is_empty() || places.iter().any(|p| p.treat_as_there())
}

#[cfg(test)]
#[path = "in_the_light_tests.rs"]
mod tests;
