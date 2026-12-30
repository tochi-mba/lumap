//! Built-in Library metadata, search, and filtering for standalone FX pieces.
//!
//! Implements the owner's rule from `todo/fx-pieces-are-library-items.md`: whatever is drawn
//! new for an effect (a room effect, a game, a creature) is also offered by itself as a
//! built-in Library item so a person can put that piece on a single surface without the whole
//! effect.
//!
//! Reuses [`crate::library::Kind`] and [`crate::project::PHOTOSAFE_FLASHES_PER_SECOND`] with
//! zero duplication. Pure Rust, no rendering, no I/O, no external dependencies.

use crate::library::Kind;
use crate::project::PHOTOSAFE_FLASHES_PER_SECOND;
use std::collections::HashSet;

/// Number of full animation tours verified by flash tests for each standalone FX piece.
pub const REQUIRED_FLASH_TOURS: u8 = 2;
/// Frame rates (fps) required in flash verification for standalone FX pieces.
pub const REQUIRED_FLASH_FPS: &[u32] = &[30, 60];
/// Default safe peak RGB channel cap shared across Glass Lagoon and its pieces.
pub const SAFE_PEAK_CHANNEL: u8 = 235;
/// Canonical identifier for the Glass Lagoon room effect.
pub const GLASS_LAGOON_ID: &str = "glass_lagoon";
/// Canonical identifier for the Glass Lagoon style pack.
pub const GLASS_LAGOON_STYLE_PACK_ID: &str = "glass_lagoon_style_pack";

/// The five built-in palettes shared by Glass Lagoon and each of its four standalone pieces.
pub const GLASS_LAGOON_PALETTES: &[&str] = &[
    "Aqua dawn",
    "Sea glass",
    "Lagoon noon",
    "Mint mist",
    "Twilight reef",
];

/// Shared aero-family search keywords from `todo/fx-pieces-are-library-items.md`.
pub const GLASS_LAGOON_SHARED_TAGS: &[&str] =
    &["aero", "frutiger aero", "glossy", "bubbles", "aqua"];

/// Light-safety contract recorded for each built-in FX Library item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightRules {
    /// Maximum allowed flashes per second (must not exceed [`PHOTOSAFE_FLASHES_PER_SECOND`]).
    pub max_flashes_per_sec: f32,
    /// Maximum allowed RGB channel value (strictly below `255`, no pure white).
    pub max_channel: u8,
    /// True when the piece contains no marching stripes.
    pub no_marching_stripes: bool,
    /// True when the piece avoids saturated red light.
    pub no_saturated_red: bool,
    /// Frame rates at which flash safety was checked.
    pub checked_fps: &'static [u32],
    /// Number of complete animation tours covered by flash checks.
    pub full_tours_checked: u8,
}

impl LightRules {
    /// Standard light-safety contract for standalone FX pieces.
    pub const STANDARD: Self = Self {
        max_flashes_per_sec: PHOTOSAFE_FLASHES_PER_SECOND,
        max_channel: SAFE_PEAK_CHANNEL,
        no_marching_stripes: true,
        no_saturated_red: true,
        checked_fps: REQUIRED_FLASH_FPS,
        full_tours_checked: REQUIRED_FLASH_TOURS,
    };

    /// True when every field satisfies the project's safety bounds.
    #[must_use]
    pub fn is_compliant(&self) -> bool {
        self.max_flashes_per_sec.is_finite()
            && self.max_flashes_per_sec >= 0.0
            && self.max_flashes_per_sec <= PHOTOSAFE_FLASHES_PER_SECOND
            && self.max_channel < 255
            && self.no_marching_stripes
            && self.no_saturated_red
            && self.full_tours_checked >= REQUIRED_FLASH_TOURS
            && REQUIRED_FLASH_FPS
                .iter()
                .all(|fps| self.checked_fps.contains(fps))
    }
}

/// One built-in FX effect, standalone piece, or companion style-pack entry in the Library.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxPieceItem {
    /// Stable unique identifier.
    pub id: &'static str,
    /// Plain display name shown on the Library tile.
    pub name: &'static str,
    /// One-line plain description for hover text and screen readers.
    pub summary: &'static str,
    /// Identifier of the parent effect this entry belongs to.
    pub parent_effect_id: &'static str,
    /// Display name of the parent effect.
    pub parent_effect_name: &'static str,
    /// Library shelf kind (reusing `crate::library::Kind`).
    pub kind: Kind,
    /// True for a standalone piece that can be dropped on one surface without the whole effect.
    pub is_standalone_piece: bool,
    /// Search keywords matched case-insensitively by [`search_fx_items`].
    pub tags: &'static [&'static str],
    /// Built-in palettes available on this item.
    pub palettes: &'static [&'static str],
    /// Light-safety verification rules attached to this item.
    pub rules: LightRules,
}

/// Audit record proving a newly built effect either exposed standalone pieces or stated why
/// exposing a piece alone makes no sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FxExposureNote {
    /// Effect identifier.
    pub effect_id: &'static str,
    /// Standalone piece IDs exported to the Library.
    pub piece_ids: &'static [&'static str],
    /// Required explanation when `piece_ids` is empty.
    pub omission_reason: Option<&'static str>,
}

/// First built-in catalog: Glass Lagoon, its four standalone pieces, and its style pack.
pub const BUILTIN_FX_ITEMS: &[FxPieceItem] = &[
    FxPieceItem {
        id: GLASS_LAGOON_ID,
        name: "Glass Lagoon",
        summary:
            "Glossy aqua water, rising bubbles, sky ribbons, and a dew meadow across your room.",
        parent_effect_id: GLASS_LAGOON_ID,
        parent_effect_name: "Glass Lagoon",
        kind: Kind::RoomEffect,
        is_standalone_piece: false,
        tags: GLASS_LAGOON_SHARED_TAGS,
        palettes: GLASS_LAGOON_PALETTES,
        rules: LightRules::STANDARD,
    },
    FxPieceItem {
        id: "glass_lagoon_water",
        name: "Lagoon water",
        summary: "Soft level water line with shimmering caustics and sunlit rays for one surface.",
        parent_effect_id: GLASS_LAGOON_ID,
        parent_effect_name: "Glass Lagoon",
        kind: Kind::Look,
        is_standalone_piece: true,
        tags: &[
            "aero",
            "frutiger aero",
            "glossy",
            "bubbles",
            "aqua",
            "water",
            "caustics",
            "rays",
        ],
        palettes: GLASS_LAGOON_PALETTES,
        rules: LightRules::STANDARD,
    },
    FxPieceItem {
        id: "glass_lagoon_bubbles",
        name: "Glass bubbles",
        summary: "Drifting glossy bubbles with soft tinted highlights for one surface.",
        parent_effect_id: GLASS_LAGOON_ID,
        parent_effect_name: "Glass Lagoon",
        kind: Kind::Look,
        is_standalone_piece: true,
        tags: &[
            "aero",
            "frutiger aero",
            "glossy",
            "bubbles",
            "aqua",
            "glass",
        ],
        palettes: GLASS_LAGOON_PALETTES,
        rules: LightRules::STANDARD,
    },
    FxPieceItem {
        id: "glass_lagoon_sky",
        name: "Lagoon sky",
        summary: "Slow sweeping sky ribbons and a gentle sun glow for one surface.",
        parent_effect_id: GLASS_LAGOON_ID,
        parent_effect_name: "Glass Lagoon",
        kind: Kind::Look,
        is_standalone_piece: true,
        tags: &[
            "aero",
            "frutiger aero",
            "glossy",
            "bubbles",
            "aqua",
            "sky",
            "ribbons",
            "sun",
        ],
        palettes: GLASS_LAGOON_PALETTES,
        rules: LightRules::STANDARD,
    },
    FxPieceItem {
        id: "glass_lagoon_meadow",
        name: "Dew meadow",
        summary: "Gentle grass blades dotted with soft glistening dew for one surface.",
        parent_effect_id: GLASS_LAGOON_ID,
        parent_effect_name: "Glass Lagoon",
        kind: Kind::Look,
        is_standalone_piece: true,
        tags: &[
            "aero",
            "frutiger aero",
            "glossy",
            "bubbles",
            "aqua",
            "meadow",
            "grass",
            "dew",
        ],
        palettes: GLASS_LAGOON_PALETTES,
        rules: LightRules::STANDARD,
    },
    FxPieceItem {
        id: GLASS_LAGOON_STYLE_PACK_ID,
        name: "Glass Lagoon style pack",
        summary: "The five aqua glossy palettes shared across Glass Lagoon and its four pieces.",
        parent_effect_id: GLASS_LAGOON_ID,
        parent_effect_name: "Glass Lagoon",
        kind: Kind::Look,
        is_standalone_piece: false,
        tags: &[
            "aero",
            "frutiger aero",
            "glossy",
            "bubbles",
            "aqua",
            "style pack",
            "palette",
        ],
        palettes: GLASS_LAGOON_PALETTES,
        rules: LightRules::STANDARD,
    },
];

/// Exposure note proving Glass Lagoon exports all four standalone pieces.
pub const BUILTIN_EXPOSURE_NOTES: &[FxExposureNote] = &[FxExposureNote {
    effect_id: GLASS_LAGOON_ID,
    piece_ids: &[
        "glass_lagoon_water",
        "glass_lagoon_bubbles",
        "glass_lagoon_sky",
        "glass_lagoon_meadow",
    ],
    omission_reason: None,
}];

/// Searches `items` case-insensitively across id, name, summary, parent name, tags, and
/// palettes. Every whitespace-separated term in `query` must match somewhere in the item.
/// An empty or whitespace-only query returns all items.
#[must_use]
pub fn search_fx_items<'a>(items: &'a [FxPieceItem], query: &str) -> Vec<&'a FxPieceItem> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .filter(|t| !t.is_empty())
        .collect();
    if terms.is_empty() {
        return items.iter().collect();
    }
    items
        .iter()
        .filter(|item| terms.iter().all(|term| item_matches_term(item, term)))
        .collect()
}

fn item_matches_term(item: &FxPieceItem, term: &str) -> bool {
    if item.id.to_ascii_lowercase().contains(term)
        || item.name.to_ascii_lowercase().contains(term)
        || item.summary.to_ascii_lowercase().contains(term)
        || item.parent_effect_name.to_ascii_lowercase().contains(term)
    {
        return true;
    }
    if item
        .tags
        .iter()
        .any(|tag| tag.to_ascii_lowercase().contains(term))
    {
        return true;
    }
    item.palettes
        .iter()
        .any(|pal| pal.to_ascii_lowercase().contains(term))
}

/// Filters `items` to entries belonging to one Library [`Kind`].
#[must_use]
pub fn filter_by_kind(items: &[FxPieceItem], kind: Kind) -> Vec<&FxPieceItem> {
    items.iter().filter(|item| item.kind == kind).collect()
}

/// Returns only the standalone pieces that can be placed on a single surface by themselves.
#[must_use]
pub fn standalone_pieces(items: &[FxPieceItem]) -> Vec<&FxPieceItem> {
    items
        .iter()
        .filter(|item| item.is_standalone_piece)
        .collect()
}

/// Returns every standalone piece exported by `effect_id`.
#[must_use]
pub fn pieces_of_effect<'a>(items: &'a [FxPieceItem], effect_id: &str) -> Vec<&'a FxPieceItem> {
    items
        .iter()
        .filter(|item| item.is_standalone_piece && item.parent_effect_id == effect_id)
        .collect()
}

/// Checks whether a catalog satisfies uniqueness, metadata, palette, and light-safety rules.
/// Returns an empty vector when valid, or plain error strings describing each defect.
#[must_use]
pub fn validate_fx_catalog(items: &[FxPieceItem], notes: &[FxExposureNote]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut seen_ids = HashSet::new();

    for item in items {
        if item.id.trim().is_empty() {
            errors.push("item has empty id".to_owned());
        } else if !seen_ids.insert(item.id) {
            errors.push(format!("duplicate item id '{}'", item.id));
        }
        if item.name.trim().is_empty() || item.summary.trim().is_empty() {
            errors.push(format!("item '{}' is missing name or summary", item.id));
        }
        if item.tags.is_empty() {
            errors.push(format!("item '{}' has no search tags", item.id));
        }
        if item.is_standalone_piece && item.palettes.is_empty() {
            errors.push(format!(
                "standalone piece '{}' has no built-in palettes",
                item.id
            ));
        }
        if !item.rules.is_compliant() {
            errors.push(format!(
                "item '{}' fails light-safety rules (<= 3 Hz, capped peak, no stripes/red, 30/60 fps, 2 tours)",
                item.id
            ));
        }
    }

    for note in notes {
        if note.piece_ids.is_empty() {
            if note.omission_reason.is_none_or(|r| r.trim().is_empty()) {
                errors.push(format!(
                    "effect '{}' exports no standalone pieces and gives no reason",
                    note.effect_id
                ));
            }
        } else {
            for &pid in note.piece_ids {
                if !seen_ids.contains(pid) {
                    errors.push(format!(
                        "effect '{}' references missing standalone piece '{}'",
                        note.effect_id, pid
                    ));
                }
            }
        }
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_catalog_and_exposure_notes_pass_validation() {
        let errors = validate_fx_catalog(BUILTIN_FX_ITEMS, BUILTIN_EXPOSURE_NOTES);
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    }

    #[test]
    fn aero_queries_find_glass_lagoon_its_four_pieces_and_style_pack() {
        for query in ["aero", "frutiger aero", "glossy", "bubbles", "aqua"] {
            let hits = search_fx_items(BUILTIN_FX_ITEMS, query);
            assert_eq!(hits.len(), 6, "query '{query}' returned {}", hits.len());
            assert!(hits.iter().any(|i| i.id == GLASS_LAGOON_ID));
            assert!(hits.iter().any(|i| i.id == GLASS_LAGOON_STYLE_PACK_ID));
            let pieces: Vec<&str> = hits
                .iter()
                .filter(|i| i.is_standalone_piece)
                .map(|i| i.id)
                .collect();
            assert_eq!(pieces.len(), 4);
        }

        // Unrelated query returns nothing.
        assert!(search_fx_items(BUILTIN_FX_ITEMS, "campfire").is_empty());
    }

    #[test]
    fn piece_specific_search_and_kind_filters_narrow_cleanly() {
        let dew = search_fx_items(BUILTIN_FX_ITEMS, "dew meadow");
        assert_eq!(dew.len(), 2);
        assert!(dew.iter().any(|i| i.id == GLASS_LAGOON_ID));
        assert!(dew.iter().any(|i| i.id == "glass_lagoon_meadow"));

        let fx_only = filter_by_kind(BUILTIN_FX_ITEMS, Kind::RoomEffect);
        assert_eq!(fx_only.len(), 1);
        assert_eq!(fx_only[0].id, GLASS_LAGOON_ID);

        let lagoon_pieces = pieces_of_effect(BUILTIN_FX_ITEMS, GLASS_LAGOON_ID);
        assert_eq!(lagoon_pieces.len(), 4);
        for piece in lagoon_pieces {
            assert_eq!(piece.palettes.len(), 5);
            assert!(piece.rules.is_compliant());
        }
    }

    #[test]
    fn validator_catches_bad_light_rules_and_unexplained_omission() {
        let bad_items = [FxPieceItem {
            id: "bad_piece",
            name: "Bad",
            summary: "Unsafe test item.",
            parent_effect_id: "bad_fx",
            parent_effect_name: "Bad FX",
            kind: Kind::Look,
            is_standalone_piece: true,
            tags: &["test"],
            palettes: &[],
            rules: LightRules {
                max_flashes_per_sec: 5.0,
                max_channel: 255,
                no_marching_stripes: false,
                no_saturated_red: false,
                checked_fps: &[30],
                full_tours_checked: 1,
            },
        }];
        let bad_notes = [FxExposureNote {
            effect_id: "silent_fx",
            piece_ids: &[],
            omission_reason: None,
        }];
        let errors = validate_fx_catalog(&bad_items, &bad_notes);
        assert!(errors.iter().any(|e| e.contains("no built-in palettes")));
        assert!(errors
            .iter()
            .any(|e| e.contains("fails light-safety rules")));
        assert!(errors.iter().any(|e| e.contains("gives no reason")));
    }

    #[test]
    fn standalone_pieces_helper_excludes_parent_and_style_pack() {
        let only = standalone_pieces(BUILTIN_FX_ITEMS);
        let ids: HashSet<&str> = only.iter().map(|i| i.id).collect();
        assert_eq!(ids.len(), 4);
        assert!(!ids.contains(GLASS_LAGOON_ID));
        assert!(!ids.contains(GLASS_LAGOON_STYLE_PACK_ID));
        assert!(ids.contains("glass_lagoon_water"));
        assert!(ids.contains("glass_lagoon_bubbles"));
        assert!(ids.contains("glass_lagoon_sky"));
        assert!(ids.contains("glass_lagoon_meadow"));
    }
}
