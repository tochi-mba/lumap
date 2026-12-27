//! Context-aware arrow-key nudging, undo coalescing, copy offsets, and zoom clamping for the
//! canvas editor.
//!
//! Captures the pure-Rust editing rules from `todo/editor-arrows-move-what-you-clicked.md`:
//!
//! - Clicking a surface and pressing an arrow key moves it immediately (no handle click or Tab
//!   required), unless a text field has focus or the target is locked.
//! - Step sizes in projector pixels: plain arrow `1.0 px`, `Shift` `10.0 px`, `Alt` `0.1 px`.
//! - Consecutive nudges on the same target within [`COALESCE_WINDOW_SECS`] collapse into one
//!   undo step labelled in plain words (`"Move Left wall"`), never a parameter address.
//! - New or duplicated surfaces offset by [`DUPLICATE_OFFSET_PX`] (`24 px` down and right) so
//!   they never hide the original.
//! - Zoom clamps to `[MIN_ZOOM, MAX_ZOOM]` and pan keeps the canvas in view.
//!
//! Pure Rust, no UI types, no I/O, no external dependencies.

/// Default arrow-key nudge step in projector pixels.
pub const BASE_NUDGE_PX: f64 = 1.0;
/// Step multiplier while holding Shift.
pub const SHIFT_NUDGE_MULT: f64 = 10.0;
/// Step multiplier while holding Alt.
pub const ALT_NUDGE_MULT: f64 = 0.1;
/// Seconds within which repeated arrow nudges on the same target merge into one undo step.
pub const COALESCE_WINDOW_SECS: f64 = 0.6;
/// Offset (projector pixels, down and right) applied to new or duplicated surfaces.
pub const DUPLICATE_OFFSET_PX: f64 = 24.0;
/// Smallest allowed canvas zoom factor.
pub const MIN_ZOOM: f64 = 0.25;
/// Largest allowed canvas zoom factor.
pub const MAX_ZOOM: f64 = 16.0;
/// Multiplicative factor applied by the *Zoom in* and *Zoom out* buttons.
pub const ZOOM_STEP_FACTOR: f64 = 1.25;

/// One-time status hint shown the first time a surface is nudged with arrow keys.
pub const FIRST_ARROW_HINT: &str = "Arrows move it. Shift for bigger steps, Alt for finer.";
/// Refusal shown when pasting with an empty surface clipboard.
pub const NOTHING_TO_PASTE_MSG: &str =
    "Nothing to paste yet. Select a surface and press Ctrl+C first.";
/// Refusal shown when confirming an empty surface rename.
pub const EMPTY_RENAME_MSG: &str =
    "Name cannot be empty. Type a name, or press Escape to keep the old one.";

/// Cardinal arrow-key direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArrowDir {
    /// Left (`-x`).
    Left,
    /// Right (`+x`).
    Right,
    /// Up (`-y`).
    Up,
    /// Down (`+y`).
    Down,
}

/// Modifier keys held alongside an arrow press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NudgeModifiers {
    /// True when Shift is held (`10x` larger step).
    pub shift: bool,
    /// True when Alt is held (`0.1x` finer step).
    pub alt: bool,
}

/// Editor selection and focus state inspected before applying an arrow key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeContext<'a> {
    /// True while a text input field has keyboard focus (arrows must move the cursor instead).
    pub text_field_focused: bool,
    /// True when the active surface/selection is locked against edits.
    pub selection_locked: bool,
    /// Active corner handle `(surface_id, corner_index)` when a handle is focused.
    pub focused_handle: Option<(&'a str, usize)>,
    /// Selected `(surface_id, display_name)` pairs in selection order.
    pub selected_surfaces: &'a [(&'a str, &'a str)],
}

/// What an arrow press should move (or why it should do nothing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NudgeTarget {
    /// Arrows are reserved by a focused text field.
    ReservedForTextField,
    /// Target is locked; do not move it.
    Locked,
    /// Nothing is selected.
    NothingSelected,
    /// Move one focused corner handle.
    Handle {
        /// Owning surface id.
        surface_id: String,
        /// Corner index on that surface.
        corner_index: usize,
        /// Human-readable surface name for undo text.
        surface_name: String,
    },
    /// Move all selected surfaces together.
    Surfaces {
        /// Ids of the surfaces to move.
        ids: Vec<String>,
        /// Plain-English undo description (e.g. `"Move Left wall"` or `"Move 2 surfaces"`).
        undo_label: String,
    },
}

impl NudgeTarget {
    /// Plain-English undo label when this target is movable.
    #[must_use]
    pub fn undo_label(&self) -> Option<String> {
        match self {
            Self::Handle {
                corner_index,
                surface_name,
                ..
            } => Some(format!(
                "Move corner {} of {surface_name}",
                corner_index + 1
            )),
            Self::Surfaces { undo_label, .. } => Some(undo_label.clone()),
            Self::ReservedForTextField | Self::Locked | Self::NothingSelected => None,
        }
    }

    /// Stable grouping key used to coalesce consecutive nudges on the same target.
    #[must_use]
    pub fn coalesce_key(&self) -> Option<String> {
        match self {
            Self::Handle {
                surface_id,
                corner_index,
                ..
            } => Some(format!("handle:{surface_id}:{corner_index}")),
            Self::Surfaces { ids, .. } => Some(format!("surfaces:{}", ids.join(","))),
            Self::ReservedForTextField | Self::Locked | Self::NothingSelected => None,
        }
    }
}

/// Result emitted by [`NudgeCoalescer::record`].
#[derive(Debug, Clone, PartialEq)]
pub struct CoalescedNudge {
    /// Plain-English undo/redo label (`"Move Left wall"`).
    pub undo_label: String,
    /// Total accumulated delta in projector pixels for the current undo entry.
    pub total_dx_px: f64,
    /// Total accumulated delta in projector pixels for the current undo entry.
    pub total_dy_px: f64,
    /// True when this press merged into the previous undo entry rather than starting a new one.
    pub merged: bool,
}

/// Resolves which editor target (if any) an arrow press should nudge.
#[must_use]
pub fn resolve_nudge_target(ctx: &NudgeContext<'_>) -> NudgeTarget {
    if ctx.text_field_focused {
        return NudgeTarget::ReservedForTextField;
    }
    if ctx.selection_locked {
        return NudgeTarget::Locked;
    }
    if let Some((surf_id, corner_index)) = ctx.focused_handle {
        let name = ctx
            .selected_surfaces
            .iter()
            .find(|(id, _)| *id == surf_id)
            .map(|(_, n)| *n)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(surf_id);
        return NudgeTarget::Handle {
            surface_id: surf_id.to_owned(),
            corner_index,
            surface_name: name.to_owned(),
        };
    }
    if ctx.selected_surfaces.is_empty() {
        return NudgeTarget::NothingSelected;
    }
    let ids: Vec<String> = ctx
        .selected_surfaces
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    let undo_label = if ctx.selected_surfaces.len() == 1 {
        let (id, name) = ctx.selected_surfaces[0];
        let shown = if name.trim().is_empty() { id } else { name };
        format!("Move {shown}")
    } else {
        format!("Move {} surfaces", ctx.selected_surfaces.len())
    };
    NudgeTarget::Surfaces { ids, undo_label }
}

/// Computes the nudge magnitude in projector pixels for `mods`.
#[must_use]
pub fn nudge_step_px(mods: NudgeModifiers) -> f64 {
    let mut step = BASE_NUDGE_PX;
    if mods.shift {
        step *= SHIFT_NUDGE_MULT;
    }
    if mods.alt {
        step *= ALT_NUDGE_MULT;
    }
    step
}

/// Computes the `[dx_px, dy_px]` delta in projector pixels for `dir` and `mods`.
#[must_use]
pub fn nudge_delta_px(dir: ArrowDir, mods: NudgeModifiers) -> [f64; 2] {
    let s = nudge_step_px(mods);
    match dir {
        ArrowDir::Left => [-s, 0.0],
        ArrowDir::Right => [s, 0.0],
        ArrowDir::Up => [0.0, -s],
        ArrowDir::Down => [0.0, s],
    }
}

/// Converts a projector-pixel nudge into normalized `[0..=1]` canvas units.
#[must_use]
pub fn nudge_delta_norm(
    dir: ArrowDir,
    mods: NudgeModifiers,
    projector_width: f64,
    projector_height: f64,
) -> [f64; 2] {
    let [dx, dy] = nudge_delta_px(dir, mods);
    let nx = if projector_width.is_finite() && projector_width > 0.0 {
        dx / projector_width
    } else {
        0.0
    };
    let ny = if projector_height.is_finite() && projector_height > 0.0 {
        dy / projector_height
    } else {
        0.0
    };
    [nx, ny]
}

/// Groups rapid consecutive arrow nudges on the same target into a single undo step.
#[derive(Debug, Clone, Default)]
pub struct NudgeCoalescer {
    last_key: Option<String>,
    last_label: String,
    last_time_secs: f64,
    total_dx_px: f64,
    total_dy_px: f64,
    hint_shown: bool,
}

impl NudgeCoalescer {
    /// Creates an empty coalescer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_key: None,
            last_label: String::new(),
            last_time_secs: 0.0,
            total_dx_px: 0.0,
            total_dy_px: 0.0,
            hint_shown: false,
        }
    }

    /// Returns [`FIRST_ARROW_HINT`] once on the first successful nudge, then `None`.
    pub fn take_first_hint(&mut self) -> Option<&'static str> {
        if self.hint_shown {
            None
        } else {
            self.hint_shown = true;
            Some(FIRST_ARROW_HINT)
        }
    }

    /// Clears the active coalescing group (call on selection change, mouse drag, or undo).
    pub fn reset_group(&mut self) {
        self.last_key = None;
        self.last_label.clear();
        self.total_dx_px = 0.0;
        self.total_dy_px = 0.0;
    }

    /// Records a nudge step at `now_secs`, returning the coalesced undo step description.
    pub fn record(
        &mut self,
        target: &NudgeTarget,
        delta_px: [f64; 2],
        now_secs: f64,
    ) -> Option<CoalescedNudge> {
        let key = target.coalesce_key()?;
        let label = target.undo_label()?;
        let now = if now_secs.is_finite() {
            now_secs.max(0.0)
        } else {
            0.0
        };
        let dt = now - self.last_time_secs;
        let same_group = self.last_key.as_deref() == Some(key.as_str())
            && (0.0..=COALESCE_WINDOW_SECS).contains(&dt);

        if same_group {
            self.total_dx_px += delta_px[0];
            self.total_dy_px += delta_px[1];
        } else {
            self.last_key = Some(key);
            self.last_label = label;
            self.total_dx_px = delta_px[0];
            self.total_dy_px = delta_px[1];
        }
        self.last_time_secs = now;

        Some(CoalescedNudge {
            undo_label: self.last_label.clone(),
            total_dx_px: self.total_dx_px,
            total_dy_px: self.total_dy_px,
            merged: same_group,
        })
    }
}

/// Computes the offset (projector pixels) for the `copy_index`-th new or duplicated surface so
/// it lands visibly down and right instead of covering the original.
#[must_use]
pub fn copy_offset_px(copy_index: usize) -> [f64; 2] {
    let slot = ((copy_index.saturating_sub(1)) % 6 + 1) as f64;
    let step = DUPLICATE_OFFSET_PX * slot;
    [step, step]
}

/// Formats the status message after adding or duplicating a surface.
#[must_use]
pub fn format_added_surface_notice(name: &str) -> String {
    format!("Added {name}. Ctrl+Z takes it back.")
}

/// Validates a surface rename from F2 or double-click in the outliner tree.
pub fn validate_surface_rename(proposed: &str) -> Result<String, &'static str> {
    let trimmed = proposed.trim();
    if trimmed.is_empty() {
        Err(EMPTY_RENAME_MSG)
    } else {
        Ok(trimmed.to_owned())
    }
}

/// Clamps canvas zoom into `[MIN_ZOOM, MAX_ZOOM]`.
#[must_use]
pub fn clamp_zoom(zoom: f64) -> f64 {
    if zoom.is_finite() {
        zoom.clamp(MIN_ZOOM, MAX_ZOOM)
    } else {
        1.0
    }
}

/// Clamps pan offsets (normalized canvas units) so at least part of the canvas stays in view.
#[must_use]
pub fn clamp_pan(pan: [f64; 2], zoom: f64) -> [f64; 2] {
    let z = clamp_zoom(zoom);
    let max_offset = (z * 0.75).max(0.5);
    let px = if pan[0].is_finite() {
        pan[0].clamp(-max_offset, max_offset)
    } else {
        0.0
    };
    let py = if pan[1].is_finite() {
        pan[1].clamp(-max_offset, max_offset)
    } else {
        0.0
    };
    [px, py]
}

/// Applies the *Zoom in* (`+`), *Zoom out* (`-`), or *Fit* (`0`) buttons safely.
#[must_use]
pub fn step_zoom(current: f64, delta_steps: i32) -> f64 {
    if delta_steps == 0 {
        return clamp_zoom(current);
    }
    let factor = ZOOM_STEP_FACTOR.powi(delta_steps);
    clamp_zoom(clamp_zoom(current) * factor)
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_clicked_surface_without_handle_and_respect_text_focus() {
        let surfaces = [("s1", "Left wall")];
        let surface_ctx = NudgeContext {
            text_field_focused: false,
            selection_locked: false,
            focused_handle: None,
            selected_surfaces: &surfaces,
        };
        let target = resolve_nudge_target(&surface_ctx);
        assert_eq!(target.undo_label().as_deref(), Some("Move Left wall"));

        let text_ctx = NudgeContext {
            text_field_focused: true,
            ..surface_ctx
        };
        assert_eq!(
            resolve_nudge_target(&text_ctx),
            NudgeTarget::ReservedForTextField
        );

        let locked_ctx = NudgeContext {
            selection_locked: true,
            ..surface_ctx
        };
        assert_eq!(resolve_nudge_target(&locked_ctx), NudgeTarget::Locked);
    }

    #[test]
    fn modifier_steps_and_normalized_conversion_are_exact() {
        assert!((nudge_step_px(NudgeModifiers::default()) - 1.0).abs() < 1e-9);
        assert!(
            (nudge_step_px(NudgeModifiers {
                shift: true,
                alt: false
            }) - 10.0)
                .abs()
                < 1e-9
        );
        assert!(
            (nudge_step_px(NudgeModifiers {
                shift: false,
                alt: true
            }) - 0.1)
                .abs()
                < 1e-9
        );
        let norm = nudge_delta_norm(
            ArrowDir::Right,
            NudgeModifiers {
                shift: true,
                alt: false,
            },
            1000.0,
            500.0,
        );
        assert!((norm[0] - 0.01).abs() < 1e-9);
        assert!((norm[1] - 0.0).abs() < 1e-9);
    }

    #[test]
    fn coalescer_merges_rapid_nudges_and_splits_after_pause_or_target_change() {
        let mut c = NudgeCoalescer::new();
        let wall = resolve_nudge_target(&NudgeContext {
            text_field_focused: false,
            selection_locked: false,
            focused_handle: None,
            selected_surfaces: &[("s1", "Left wall")],
        });
        let shelf = resolve_nudge_target(&NudgeContext {
            text_field_focused: false,
            selection_locked: false,
            focused_handle: None,
            selected_surfaces: &[("s2", "Shelf")],
        });

        assert_eq!(c.take_first_hint(), Some(FIRST_ARROW_HINT));
        assert_eq!(c.take_first_hint(), None);

        let first = c.record(&wall, [1.0, 0.0], 10.0);
        assert!(first.is_some_and(|n| !n.merged && n.undo_label == "Move Left wall"));

        let second = c.record(&wall, [10.0, 0.0], 10.3);
        assert!(second.is_some_and(|n| n.merged && (n.total_dx_px - 11.0).abs() < 1e-9));

        let after_pause = c.record(&wall, [0.0, -1.0], 11.5);
        assert!(after_pause.is_some_and(|n| !n.merged && (n.total_dy_px + 1.0).abs() < 1e-9));

        let switched = c.record(&shelf, [1.0, 0.0], 11.6);
        assert!(switched.is_some_and(|n| !n.merged && n.undo_label == "Move Shelf"));
    }

    #[test]
    fn duplicate_offset_rename_and_zoom_clamps_stay_safe() {
        assert_eq!(copy_offset_px(1), [24.0, 24.0]);
        assert_eq!(copy_offset_px(2), [48.0, 48.0]);
        assert_eq!(
            format_added_surface_notice("Surface 3"),
            "Added Surface 3. Ctrl+Z takes it back."
        );
        assert_eq!(validate_surface_rename("   "), Err(EMPTY_RENAME_MSG));
        assert_eq!(validate_surface_rename("  Door  "), Ok("Door".to_owned()));

        assert!((clamp_zoom(0.01) - MIN_ZOOM).abs() < 1e-9);
        assert!((clamp_zoom(99.0) - MAX_ZOOM).abs() < 1e-9);
        assert!(step_zoom(1.0, 1) > 1.0);
        assert!(step_zoom(1.0, -1) < 1.0);
        let pan = clamp_pan([100.0, -100.0], 2.0);
        assert!((pan[0] - 1.5).abs() < 1e-9);
        assert!((pan[1] + 1.5).abs() < 1e-9);
    }
}
