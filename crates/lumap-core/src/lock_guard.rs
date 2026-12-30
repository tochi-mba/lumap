//! Single-source-of-truth guard ensuring a locked surface cannot be reshaped, moved, aligned,
//! filled, deleted, or patched over OSC/MIDI/phone/lab, and does not catch canvas clicks.
//!
//! Lock is strictly about a surface's **shape and place**: live playback values (opacity,
//! level, cues), selecting from the tree, and unlocking always stay allowed. Every refusal
//! produces one plain-English status line telling the user what to press next.

/// Hover tooltip shown on disabled edit controls of a locked surface.
pub const LOCKED_HOVER_HINT: &str = "Locked. Press L to unlock.";
/// Spoken/visible badge word shown beside the padlock icon (never colour alone).
pub const LOCKED_BADGE_WORD: &str = "Locked";

/// Every way a surface can be touched from the editor, keyboard, OSC, MIDI, phone, or lab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SurfaceEdit {
    /// Dragging a surface or handle on the canvas.
    Drag,
    /// Nudging with an arrow key.
    ArrowNudge,
    /// Pressing "Fill the whole picture".
    FillWholePicture,
    /// Any Align or Distribute command.
    Align,
    /// Typing into a Precise position/size/corner field.
    PreciseField,
    /// Pressing Delete or Remove.
    Delete,
    /// Patching a corner, position, size, or shape over OSC/MIDI/phone/lab.
    ParameterShapePatch,
    /// Editing a mask or warp mesh belonging to the surface.
    MaskOrWarp,
    /// Changing layer draw order.
    Reorder,
    /// Changing a live playback value (opacity, level, cue, visibility).
    LivePlaybackValue,
    /// Selecting the surface from the tree so it can be unlocked.
    SelectFromTree,
    /// Unlocking the surface (always allowed).
    Unlock,
}

impl SurfaceEdit {
    /// Every shape/place edit that must be refused on a locked surface.
    pub const SHAPE_EDITS: [Self; 9] = [
        Self::Drag,
        Self::ArrowNudge,
        Self::FillWholePicture,
        Self::Align,
        Self::PreciseField,
        Self::Delete,
        Self::ParameterShapePatch,
        Self::MaskOrWarp,
        Self::Reorder,
    ];

    /// True if this edit changes the surface's shape, place, order, or existence.
    #[must_use]
    pub const fn is_locked_by_padlock(self) -> bool {
        !matches!(
            self,
            Self::LivePlaybackValue | Self::SelectFromTree | Self::Unlock
        )
    }
}

/// Verdict returned by [`check_edit`] and [`check_batch_edit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockVerdict {
    /// Edit may proceed.
    Allow,
    /// Edit must be refused without mutating the surface.
    Refuse {
        /// Name of the locked surface blocking the edit.
        surface_name: String,
        /// Exact status line shown to the user.
        status_line: String,
        /// Short hover hint for disabled controls.
        hover_hint: &'static str,
    },
}

impl LockVerdict {
    /// True when the edit is allowed.
    #[must_use]
    pub const fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow)
    }
}

/// Formats the single consistent refusal status line for a locked surface.
#[must_use]
pub fn refusal_status(surface_name: &str) -> String {
    let name = surface_name.trim();
    if name.is_empty() {
        "This surface is locked. Press L to unlock it.".to_string()
    } else {
        format!("{name} is locked. Press L to unlock it.")
    }
}

/// Checks whether `edit` may run on a single surface.
#[must_use]
pub fn check_edit(surface_name: &str, locked: bool, edit: SurfaceEdit) -> LockVerdict {
    if !locked || !edit.is_locked_by_padlock() {
        return LockVerdict::Allow;
    }
    LockVerdict::Refuse {
        surface_name: surface_name.trim().to_string(),
        status_line: refusal_status(surface_name),
        hover_hint: LOCKED_HOVER_HINT,
    }
}

/// Checks whether `edit` may run across a batch of `(name, locked)` surfaces.
///
/// Refuses cleanly on the first locked surface so Align/Delete/Fill never partially mutate a
/// locked selection.
#[must_use]
pub fn check_batch_edit(targets: &[(&str, bool)], edit: SurfaceEdit) -> LockVerdict {
    if !edit.is_locked_by_padlock() {
        return LockVerdict::Allow;
    }
    for &(name, locked) in targets {
        if locked {
            return check_edit(name, true, edit);
        }
    }
    LockVerdict::Allow
}

/// Classifies a `/surface/<id>/<field>` parameter tail into a guarded shape edit or an allowed
/// live playback edit.
#[must_use]
pub fn classify_surface_param(field: &str) -> SurfaceEdit {
    let f = field.trim().to_ascii_lowercase();
    let head = f.split('/').next().unwrap_or("");
    match head {
        "opacity" | "level" | "brightness" | "visible" | "enabled" | "source" | "mute" | "cue"
        | "blend" => SurfaceEdit::LivePlaybackValue,
        "mask" | "masks" | "warp" | "mesh" => SurfaceEdit::MaskOrWarp,
        "order" | "z" | "layer" => SurfaceEdit::Reorder,
        "delete" | "remove" => SurfaceEdit::Delete,
        "unlock" => SurfaceEdit::Unlock,
        _ => SurfaceEdit::ParameterShapePatch,
    }
}

/// Returns the topmost **unlocked** surface id hit by a canvas click, skipping locked surfaces
/// so clicks pass straight through to what lies underneath.
///
/// `stack_top_first` must list `(surface_id, locked, hit_at_point)` in descending paint order.
#[must_use]
pub fn pick_topmost_unlocked<'a>(stack_top_first: &'a [(&'a str, bool, bool)]) -> Option<&'a str> {
    stack_top_first
        .iter()
        .find(|&&(_, locked, hit)| hit && !locked)
        .map(|&(id, _, _)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_edit_is_refused_with_exact_status_line() {
        for edit in SurfaceEdit::SHAPE_EDITS {
            let verdict = check_edit("Left wall", true, edit);
            assert_eq!(
                verdict,
                LockVerdict::Refuse {
                    surface_name: "Left wall".into(),
                    status_line: "Left wall is locked. Press L to unlock it.".into(),
                    hover_hint: LOCKED_HOVER_HINT,
                },
                "{edit:?} should be refused on locked surface"
            );
            assert!(check_edit("Left wall", false, edit).is_allowed());
        }
    }

    #[test]
    fn live_values_select_from_tree_and_unlock_remain_allowed() {
        for edit in [
            SurfaceEdit::LivePlaybackValue,
            SurfaceEdit::SelectFromTree,
            SurfaceEdit::Unlock,
        ] {
            assert!(check_edit("Left wall", true, edit).is_allowed());
        }
    }

    #[test]
    fn canvas_click_passes_through_locked_surface_to_one_underneath() {
        let stack = [
            ("locked_top", true, true),
            ("unlocked_under", false, true),
            ("missed_bottom", false, false),
        ];
        assert_eq!(pick_topmost_unlocked(&stack), Some("unlocked_under"));

        let only_locked = [("locked_top", true, true)];
        assert_eq!(pick_topmost_unlocked(&only_locked), None);
    }

    #[test]
    fn param_field_classifier_guards_shape_and_allows_live_playback() {
        assert_eq!(
            classify_surface_param("opacity"),
            SurfaceEdit::LivePlaybackValue
        );
        assert_eq!(
            classify_surface_param("level"),
            SurfaceEdit::LivePlaybackValue
        );
        assert_eq!(
            classify_surface_param("corner/0/x"),
            SurfaceEdit::ParameterShapePatch
        );
        assert_eq!(
            classify_surface_param("x"),
            SurfaceEdit::ParameterShapePatch
        );
        assert_eq!(classify_surface_param("warp/grid"), SurfaceEdit::MaskOrWarp);
        assert_eq!(classify_surface_param("order"), SurfaceEdit::Reorder);
        assert_eq!(classify_surface_param("delete"), SurfaceEdit::Delete);
        assert_eq!(
            classify_surface_param("unknown_new_field"),
            SurfaceEdit::ParameterShapePatch
        );
    }

    #[test]
    fn batch_edit_names_first_locked_surface_and_allows_all_unlocked() {
        let mixed = [("Door", false), ("Left wall", true), ("Shelf", true)];
        let res = check_batch_edit(&mixed, SurfaceEdit::Align);
        assert_eq!(
            res,
            LockVerdict::Refuse {
                surface_name: "Left wall".into(),
                status_line: "Left wall is locked. Press L to unlock it.".into(),
                hover_hint: LOCKED_HOVER_HINT,
            }
        );
        assert!(check_batch_edit(&mixed, SurfaceEdit::LivePlaybackValue).is_allowed());
        let open = [("Door", false), ("Shelf", false)];
        assert!(check_batch_edit(&open, SurfaceEdit::Delete).is_allowed());
    }
}
