//! Manual surface-part selection, map chip labels, single-`Star` hand-off, and
//! backwards-compatible optional JSON storage complementing
//! [`crate::autoshow::cast::SurfacePart`].
//!
//! Reuses [`SurfacePart`] directly (zero duplication). A surface defaults to
//! [`PartChoice::Auto`] (`"lumap decides"`) so old show files with no `part_choice` field
//! load identically with zero schema bump. When a person picks a part by hand:
//! - chosen parts win before automatic casting;
//! - picking a second [`SurfacePart::Star`] takes `Star` away from the first;
//! - [`SurfacePart::KeepDark`] prevents any made layer from drawing on that surface;
//! - changing a part returns a single undo record restoring the previous choice.

use crate::autoshow::cast::SurfacePart;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Plain label for letting lumap assign the surface's part automatically.
pub const AUTO_PART_LABEL: &str = "lumap decides";
/// Accessible name for the part combo box in the surface inspector.
pub const PART_COMBO_NAME: &str = "Part in a made show";

/// Optional manual override stored on a surface (serde default = [`PartChoice::Auto`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PartChoice {
    /// Let lumap decide from the surface's name, shape, and scan measurements.
    #[default]
    Auto,
    /// Explicitly chosen by the user; survives saves and new scans.
    Chosen(SurfacePart),
}

impl PartChoice {
    /// Plain label shown in the combo box and chip menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => AUTO_PART_LABEL,
            Self::Chosen(part) => part.label(),
        }
    }

    /// Stable wire string saved in optional JSON fields.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Chosen(part) => part.name(),
        }
    }

    /// Parses a wire name or display label (case-insensitive).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        if norm == "auto" || norm == "lumap_decides" {
            return Some(Self::Auto);
        }
        SurfacePart::ALL
            .into_iter()
            .find(|p| p.name() == norm || p.label().to_ascii_lowercase().replace(' ', "_") == norm)
            .map(Self::Chosen)
    }
}

impl Serialize for PartChoice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for PartChoice {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        // Unknown future part names fall back safely to Auto on older builds.
        Ok(Self::parse(&s).unwrap_or(Self::Auto))
    }
}

/// Returns all eight combo-box choices: `"lumap decides"` followed by the seven parts.
#[must_use]
pub fn combo_options() -> Vec<(&'static str, PartChoice)> {
    let mut out = Vec::with_capacity(SurfacePart::ALL.len() + 1);
    out.push((AUTO_PART_LABEL, PartChoice::Auto));
    for part in SurfacePart::ALL {
        out.push((part.label(), PartChoice::Chosen(part)));
    }
    out
}

/// Formats the map chip label (for example `"Star: door"`).
#[must_use]
pub fn chip_label(part: SurfacePart, surface_name: &str) -> String {
    let name = surface_name.trim();
    if name.is_empty() {
        part.label().to_string()
    } else {
        format!("{}: {name}", part.label())
    }
}

/// Formats the inspector summary line (for example `"Part in a made show: Star"`).
#[must_use]
pub fn inspector_line(part: SurfacePart) -> String {
    format!("{PART_COMBO_NAME}: {}", part.label())
}

/// Returns `true` if a made show may draw a layer on a surface playing `part`.
#[must_use]
pub const fn allows_made_layer(part: SurfacePart) -> bool {
    !matches!(part, SurfacePart::KeepDark)
}

/// Outcome of applying manual overrides on top of automatic casting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastOutcome {
    /// Final resolved part per surface id.
    pub parts: BTreeMap<String, SurfacePart>,
    /// Previous `Star` id if a newly chosen manual `Star` took the role from it.
    pub displaced_star: Option<String>,
}

/// Applies manual part choices before automatic parts, enforcing at most one `Star`.
///
/// `selection_order` lists surface ids in order of priority (the most recently picked `Star`
/// should appear last so it wins the single `Star` slot cleanly).
#[must_use]
pub fn apply_manual_parts(
    selection_order: &[String],
    auto_parts: &BTreeMap<String, SurfacePart>,
    manual_choices: &BTreeMap<String, PartChoice>,
) -> CastOutcome {
    let mut parts = BTreeMap::new();
    let mut star_holder: Option<String> = None;
    let mut displaced_star: Option<String> = None;

    // Pass 1: apply every explicit manual choice first.
    for id in selection_order {
        if let Some(PartChoice::Chosen(part)) = manual_choices.get(id) {
            if *part == SurfacePart::Star {
                if let Some(prev) = star_holder.replace(id.clone()) {
                    if prev != *id {
                        displaced_star = Some(prev.clone());
                        let fallback = auto_parts
                            .get(&prev)
                            .copied()
                            .filter(|&p| p != SurfacePart::Star)
                            .unwrap_or(SurfacePart::Stage);
                        parts.insert(prev, fallback);
                    }
                }
            }
            parts.insert(id.clone(), *part);
        }
    }
    // Pass 2: fill every remaining surface from automatic casting (skipping taken Star).
    for id in selection_order {
        if parts.contains_key(id) {
            continue;
        }
        let auto = auto_parts.get(id).copied().unwrap_or(SurfacePart::Stage);
        let resolved = if auto == SurfacePart::Star && star_holder.is_some() {
            SurfacePart::Stage
        } else {
            if auto == SurfacePart::Star {
                star_holder = Some(id.clone());
            }
            auto
        };
        parts.insert(id.clone(), resolved);
    }
    CastOutcome {
        parts,
        displaced_star,
    }
}

/// One undoable step produced by [`set_part_choice`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartUndoStep {
    /// Surface id edited.
    pub surface_id: String,
    /// Choice before the edit.
    pub previous: PartChoice,
    /// Choice after the edit.
    pub next: PartChoice,
}

impl PartUndoStep {
    /// Reverts the edit on `manual_choices` in one undo step.
    pub fn undo(&self, manual_choices: &mut BTreeMap<String, PartChoice>) {
        match self.previous {
            PartChoice::Auto => {
                manual_choices.remove(&self.surface_id);
            }
            choice @ PartChoice::Chosen(_) => {
                manual_choices.insert(self.surface_id.clone(), choice);
            }
        }
    }
}

/// Sets `surface_id`'s manual choice and returns a single undo step restoring its old state.
pub fn set_part_choice(
    manual_choices: &mut BTreeMap<String, PartChoice>,
    surface_id: &str,
    next: PartChoice,
) -> PartUndoStep {
    let previous = manual_choices
        .get(surface_id)
        .copied()
        .unwrap_or(PartChoice::Auto);
    match next {
        PartChoice::Auto => {
            manual_choices.remove(surface_id);
        }
        choice @ PartChoice::Chosen(_) => {
            manual_choices.insert(surface_id.to_string(), choice);
        }
    }
    PartUndoStep {
        surface_id: surface_id.to_string(),
        previous,
        next,
    }
}

/// Minimal surface JSON wrapper proving zero schema bump for older files without `part_choice`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfacePartRecord {
    /// Surface id.
    pub id: String,
    /// Optional manual part override (defaults to [`PartChoice::Auto`] when omitted).
    #[serde(default)]
    pub part_choice: PartChoice,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_canonical_seven_parts_and_lumap_decides_label() {
        let opts = combo_options();
        assert_eq!(opts.len(), 8);
        assert_eq!(opts[0], (AUTO_PART_LABEL, PartChoice::Auto));
        assert_eq!(PartChoice::parse("lumap decides"), Some(PartChoice::Auto));
        assert_eq!(
            PartChoice::parse("keep_dark"),
            Some(PartChoice::Chosen(SurfacePart::KeepDark))
        );
        assert_eq!(
            PartChoice::parse("Reading place"),
            Some(PartChoice::Chosen(SurfacePart::ReadingPlace))
        );
    }

    #[test]
    fn chip_and_inspector_labels_match_expected_words() {
        assert_eq!(chip_label(SurfacePart::Star, "door"), "Star: door");
        assert_eq!(chip_label(SurfacePart::KeepDark, "  "), "Keep dark");
        assert_eq!(
            inspector_line(SurfacePart::Star),
            "Part in a made show: Star"
        );
    }

    #[test]
    fn second_hand_chosen_star_takes_part_from_first() {
        let order = vec!["door".to_string(), "shelf".to_string(), "wall".to_string()];
        let mut auto = BTreeMap::new();
        auto.insert("door".to_string(), SurfacePart::Stage);
        auto.insert("shelf".to_string(), SurfacePart::Line);
        auto.insert("wall".to_string(), SurfacePart::Stage);
        let mut manual = BTreeMap::new();
        manual.insert("door".to_string(), PartChoice::Chosen(SurfacePart::Star));
        manual.insert("shelf".to_string(), PartChoice::Chosen(SurfacePart::Star));

        let out = apply_manual_parts(&order, &auto, &manual);
        assert_eq!(out.parts.get("shelf"), Some(&SurfacePart::Star));
        assert_eq!(out.parts.get("door"), Some(&SurfacePart::Stage));
        assert_eq!(out.displaced_star.as_deref(), Some("door"));
    }

    #[test]
    fn keep_dark_prevents_made_layers_and_undo_restores_previous() {
        let mut manual = BTreeMap::new();
        let step = set_part_choice(
            &mut manual,
            "door",
            PartChoice::Chosen(SurfacePart::KeepDark),
        );
        let order = vec!["door".to_string()];
        let mut auto = BTreeMap::new();
        auto.insert("door".to_string(), SurfacePart::Star);

        let cast = apply_manual_parts(&order, &auto, &manual);
        let part = cast
            .parts
            .get("door")
            .copied()
            .unwrap_or(SurfacePart::Stage);
        assert_eq!(part, SurfacePart::KeepDark);
        assert!(!allows_made_layer(part));

        step.undo(&mut manual);
        let undone = apply_manual_parts(&order, &auto, &manual);
        assert_eq!(undone.parts.get("door"), Some(&SurfacePart::Star));
        assert!(allows_made_layer(SurfacePart::Star));
    }

    #[test]
    fn manual_choices_survive_new_auto_scan_assignment() {
        let order = vec!["door".to_string()];
        let mut manual = BTreeMap::new();
        let _ = set_part_choice(
            &mut manual,
            "door",
            PartChoice::Chosen(SurfacePart::ReadingPlace),
        );
        let mut rescanned = BTreeMap::new();
        rescanned.insert("door".to_string(), SurfacePart::Chorus);

        let out = apply_manual_parts(&order, &rescanned, &manual);
        assert_eq!(out.parts.get("door"), Some(&SurfacePart::ReadingPlace));
    }

    #[test]
    fn old_surface_json_without_part_field_loads_as_auto() {
        let old_json = r#"{ "id": "door" }"#;
        let rec: SurfacePartRecord = serde_json::from_str(old_json)
            .unwrap_or_else(|e| panic!("old json failed to load: {e}"));
        assert_eq!(rec.id, "door");
        assert_eq!(rec.part_choice, PartChoice::Auto);

        let unknown_json = r#"{ "id": "door", "part_choice": "future_role" }"#;
        let rec2: SurfacePartRecord = serde_json::from_str(unknown_json)
            .unwrap_or_else(|e| panic!("future role failed to fall back: {e}"));
        assert_eq!(rec2.part_choice, PartChoice::Auto);
    }
}
