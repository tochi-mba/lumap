//! Ties a kept camera sighting to the physical display it saw.
//!
//! Resolves `a-kept-sighting-belongs-to-its-display`: two projectors of the same resolution at
//! the same desktop placement must never share a kept sighting when one replaces the other.
//! - A renamed display with the same [`DisplayIdentity`] keeps its sighting
//!   ([`SightingMatch::SameDisplayExact`]).
//! - A different display of the same size and placement is rejected for both light/beam masks
//!   and UI trust ([`SightingMatch::DifferentDisplay`]).
//! - A legacy sighting lacking [`DisplayIdentity`] is **never** accepted for light/beam masks
//!   on people ([`SightingMatch::allowed_for_light`] returns `false`).
//!
//! Preserves [`DisplayIdentity`]'s privacy guarantee: no display words or digest bytes are ever
//! formatted into logs or error strings.

use crate::project::{DisplayIdentity, Output};
use serde::{Deserialize, Serialize};

/// Snapshot of the display identity, size, and placement associated with a kept sighting.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DisplayStamp {
    /// Hardware monitor identity digest, if reported by the system.
    ///
    /// Optional so legacy sightings saved before display binding still deserialize cleanly
    /// (and are then refused for light/beam masks until re-checked).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<DisplayIdentity>,
    /// Display pixel width when checked.
    pub width: u32,
    /// Display pixel height when checked.
    pub height: u32,
    /// Placement string (such as desktop coordinates or fullscreen target key).
    pub placement_key: String,
}

impl DisplayStamp {
    /// Builds a [`DisplayStamp`] directly from a project [`Output`].
    #[must_use]
    pub fn from_output(output: &Output) -> Self {
        Self {
            identity: output.display_mark().and_then(|m| m.identity.clone()),
            width: output.width,
            height: output.height,
            placement_key: format!("{:?}", output.placement),
        }
    }

    /// True when the display has a known hardware [`DisplayIdentity`].
    #[must_use]
    pub const fn has_identity(&self) -> bool {
        self.identity.is_some()
    }
}

/// Outcome of comparing a kept sighting's [`DisplayStamp`] against the current display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SightingMatch {
    /// Both have identical [`DisplayIdentity`], size, and placement (survives display renames).
    SameDisplayExact,
    /// Neither has a [`DisplayIdentity`], though size and placement match (legacy unverified).
    SamePlacementLegacy,
    /// Kept sighting predates display identity tracking while the current display has one.
    MissingKeptIdentity,
    /// Kept sighting has an identity, but the current display no longer reports one.
    MissingCurrentIdentity,
    /// A different physical display stands at the same placement (even at the exact same size).
    DifferentDisplay,
    /// Display resolution or desktop placement changed.
    DifferentPlacementOrSize,
}

impl SightingMatch {
    /// True only when the sighting is cryptographically tied to the exact same physical display.
    ///
    /// Use this gate before enabling beam masks or any camera-driven light around people.
    #[must_use]
    pub const fn allowed_for_light(self) -> bool {
        matches!(self, Self::SameDisplayExact)
    }

    /// True when the sighting may still be shown for harmless non-light UI hints.
    #[must_use]
    pub const fn allowed_for_ui(self) -> bool {
        matches!(self, Self::SameDisplayExact | Self::SamePlacementLegacy)
    }

    /// True when the kept sighting should be dropped and re-checked.
    #[must_use]
    pub const fn should_drop(self) -> bool {
        !matches!(self, Self::SameDisplayExact | Self::SamePlacementLegacy)
    }

    /// Plain-English explanation when the sighting cannot be trusted for light.
    #[must_use]
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::SameDisplayExact => None,
            Self::SamePlacementLegacy => {
                Some("This check has no display identity. Check the camera again before dimming around people.")
            }
            Self::MissingKeptIdentity => {
                Some("This check was saved before displays were remembered. Check the camera again.")
            }
            Self::MissingCurrentIdentity => {
                Some("The display did not report its identity. Check the camera again.")
            }
            Self::DifferentDisplay => {
                Some("Another display is in this projector's place. Check the camera again.")
            }
            Self::DifferentPlacementOrSize => {
                Some("The projector's size or place changed. Check the camera again.")
            }
        }
    }
}

/// Compares a kept sighting's display stamp against the display standing there now.
#[must_use]
pub fn check_display_match(kept: &DisplayStamp, current: &DisplayStamp) -> SightingMatch {
    if kept.width != current.width
        || kept.height != current.height
        || kept.placement_key != current.placement_key
    {
        return SightingMatch::DifferentPlacementOrSize;
    }
    match (&kept.identity, &current.identity) {
        (Some(a), Some(b)) if a == b => SightingMatch::SameDisplayExact,
        (Some(_), Some(_)) => SightingMatch::DifferentDisplay,
        (Some(_), None) => SightingMatch::MissingCurrentIdentity,
        (None, Some(_)) => SightingMatch::MissingKeptIdentity,
        (None, None) => SightingMatch::SamePlacementLegacy,
    }
}

/// Strict safety gate for `eyes/trust.rs`: returns `true` only when the kept sighting is proved
/// to belong to the exact same physical display now standing in the projector's place.
#[must_use]
pub fn trust_allows_beam_mask(kept: &DisplayStamp, current: &DisplayStamp) -> bool {
    check_display_match(kept, current).allowed_for_light()
}

/// Wraps any kept sighting payload beside its [`DisplayStamp`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayBoundSighting<T> {
    /// Display snapshot captured when the sighting was proved.
    pub display: DisplayStamp,
    /// Sighting answer payload.
    pub value: T,
}

impl<T> DisplayBoundSighting<T> {
    /// Binds `value` to `display`.
    #[must_use]
    pub const fn new(display: DisplayStamp, value: T) -> Self {
        Self { display, value }
    }

    /// Evaluates match state against `current`.
    #[must_use]
    pub fn check(&self, current: &DisplayStamp) -> SightingMatch {
        check_display_match(&self.display, current)
    }

    /// Returns the payload only when verified for light/beam masks on the exact same display.
    #[must_use]
    pub fn get_for_light(&self, current: &DisplayStamp) -> Option<&T> {
        self.check(current)
            .allowed_for_light()
            .then_some(&self.value)
    }

    /// Returns the payload when valid for harmless UI hints.
    #[must_use]
    pub fn get_for_ui(&self, current: &DisplayStamp) -> Option<&T> {
        self.check(current).allowed_for_ui().then_some(&self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id_a() -> DisplayIdentity {
        DisplayIdentity::new("0123456789abcdef", "1111111111111111")
            .unwrap_or_else(|| panic!("valid hex id"))
    }

    fn id_b() -> DisplayIdentity {
        DisplayIdentity::new("0123456789abcdef", "2222222222222222")
            .unwrap_or_else(|| panic!("valid hex id"))
    }

    fn stamp(identity: Option<DisplayIdentity>, w: u32, h: u32, place: &str) -> DisplayStamp {
        DisplayStamp {
            identity,
            width: w,
            height: h,
            placement_key: place.to_owned(),
        }
    }

    #[test]
    fn another_display_of_same_size_at_same_place_drops_sighting_for_light() {
        let kept = DisplayBoundSighting::new(stamp(Some(id_a()), 1920, 1080, "pos(0,0)"), "all");
        let swapped = stamp(Some(id_b()), 1920, 1080, "pos(0,0)");
        assert_eq!(kept.check(&swapped), SightingMatch::DifferentDisplay);
        assert!(!trust_allows_beam_mask(&kept.display, &swapped));
        assert_eq!(kept.get_for_light(&swapped), None);
        assert_eq!(kept.get_for_ui(&swapped), None);
        assert!(kept.check(&swapped).should_drop());
        assert!(kept.check(&swapped).reason().is_some());
    }

    #[test]
    fn same_identity_keeps_sighting_for_light_and_ui() {
        let kept = DisplayBoundSighting::new(stamp(Some(id_a()), 1920, 1080, "pos(0,0)"), "all");
        let same = stamp(Some(id_a()), 1920, 1080, "pos(0,0)");
        assert_eq!(kept.check(&same), SightingMatch::SameDisplayExact);
        assert!(trust_allows_beam_mask(&kept.display, &same));
        assert_eq!(kept.get_for_light(&same), Some(&"all"));
        assert_eq!(kept.get_for_ui(&same), Some(&"all"));
        assert_eq!(kept.check(&same).reason(), None);
    }

    #[test]
    fn legacy_and_missing_identities_never_authorize_light_masks() {
        let legacy = stamp(None, 1920, 1080, "pos(0,0)");
        let with_id = stamp(Some(id_a()), 1920, 1080, "pos(0,0)");

        assert_eq!(
            check_display_match(&legacy, &legacy),
            SightingMatch::SamePlacementLegacy
        );
        assert!(!trust_allows_beam_mask(&legacy, &legacy));
        assert!(check_display_match(&legacy, &legacy).allowed_for_ui());

        assert_eq!(
            check_display_match(&legacy, &with_id),
            SightingMatch::MissingKeptIdentity
        );
        assert!(!trust_allows_beam_mask(&legacy, &with_id));

        assert_eq!(
            check_display_match(&with_id, &legacy),
            SightingMatch::MissingCurrentIdentity
        );
        assert!(!trust_allows_beam_mask(&with_id, &legacy));
    }

    #[test]
    fn different_size_or_placement_is_rejected_even_with_same_identity() {
        let kept = stamp(Some(id_a()), 1920, 1080, "pos(0,0)");
        let resized = stamp(Some(id_a()), 1280, 720, "pos(0,0)");
        let moved = stamp(Some(id_a()), 1920, 1080, "pos(1920,0)");

        assert_eq!(
            check_display_match(&kept, &resized),
            SightingMatch::DifferentPlacementOrSize
        );
        assert_eq!(
            check_display_match(&kept, &moved),
            SightingMatch::DifferentPlacementOrSize
        );
        assert!(!trust_allows_beam_mask(&kept, &resized));
        assert!(!trust_allows_beam_mask(&kept, &moved));
    }
}
