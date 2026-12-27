//! Non-destructive cue updates, show-mode cue keys, multi-cue selection, and pre-live recovery.
//!
//! Pure-Rust building blocks for `cues-edit-fast-and-keep-hand-work`:
//! - Merging live captures into an existing [`Cue`] preserves every hand-written address.
//! - Show-mode cue keys map `Space` (GO), `Backspace` (Back), `Shift+Escape` (Stop all), and
//!   `Down`/`Up` (move selection without firing), ignoring held key-repeats and blocking Delete
//!   during a live show.
//! - Multi-cue selection (`click`, `ctrl_click`, `shift_click`) supports copy, paste into any
//!   show with unique ids, duplicate, and Delete with a confirmation prompt only for `> 1` cues.
//! - Pre-live recovery keeps the projector black, lets Escape or a 30 s timeout pick the saved
//!   show, and never leaves a timed show stuck behind a dialog.

use crate::cues::Cue;
use crate::params::ParamValue;
use std::collections::{BTreeMap, BTreeSet};

/// Seconds before an unanswered pre-live recovery prompt falls back to the saved show.
pub const RECOVERY_TIMEOUT_SECS: f64 = 30.0;
/// Button label choosing the autosaved safety copy.
pub const USE_SAFETY_COPY_LABEL: &str = "Use the safety copy";
/// Button label choosing the last explicitly saved show file.
pub const USE_SAVED_SHOW_LABEL: &str = "Use the saved show";
/// Status line emitted when Escape or timeout chooses the saved show.
pub const SAVED_SHOW_FALLBACK_MSG: &str = "Started from the saved show.";

/// Result of merging a live parameter capture into an existing cue without data loss.
#[derive(Debug, Clone, PartialEq)]
pub struct CueMergeReport {
    /// Merged parameter map containing all captured values plus preserved hand-written keys.
    pub values: BTreeMap<String, ParamValue>,
    /// Captured addresses that overwrote an existing entry in the cue.
    pub updated_addresses: Vec<String>,
    /// Captured addresses newly added to the cue.
    pub added_addresses: Vec<String>,
    /// Existing addresses not produced by capture that were kept untouched.
    pub kept_hand_written: Vec<String>,
    /// Plain-English status line summarising what changed.
    pub status_line: String,
}

/// Merges `captured` into `existing` while preserving every hand-written address.
#[must_use]
pub fn merge_cue_values(
    existing: &BTreeMap<String, ParamValue>,
    captured: &BTreeMap<String, ParamValue>,
) -> CueMergeReport {
    let mut values = existing.clone();
    let mut updated_addresses = Vec::new();
    let mut added_addresses = Vec::new();
    let mut kept_hand_written = Vec::new();

    for key in existing.keys() {
        if !captured.contains_key(key) {
            kept_hand_written.push(key.clone());
        }
    }
    for (key, next_val) in captured {
        if let Some(prev_val) = existing.get(key) {
            if prev_val != next_val {
                updated_addresses.push(key.clone());
            }
        } else {
            added_addresses.push(key.clone());
        }
        values.insert(key.clone(), next_val.clone());
    }

    let changed = updated_addresses.len() + added_addresses.len();
    let kept = kept_hand_written.len();
    let status_line = format_merge_status(changed, kept);
    CueMergeReport {
        values,
        updated_addresses,
        added_addresses,
        kept_hand_written,
        status_line,
    }
}

fn format_merge_status(changed: usize, kept: usize) -> String {
    let val_word = if changed == 1 { "value" } else { "values" };
    if kept == 0 {
        format!("Updated {changed} {val_word}.")
    } else {
        format!("Updated {changed} {val_word}. Kept {kept} you wrote by hand.")
    }
}

/// Cue-list keyboard action available in show mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShowCueAction {
    /// Fire the next cue (`Space`).
    Go,
    /// Step back (`Backspace`).
    Back,
    /// Stop all running cues (`Shift+Escape`, distinct from double-Escape leaving show mode).
    StopAll,
    /// Move selection to the next cue without firing (`Down`).
    SelectNext,
    /// Move selection to the previous cue without firing (`Up`).
    SelectPrevious,
}

/// Canonical show-mode key bindings shared by the key sheet (`?`/`F1`) and shortcuts docs.
pub const SHOW_CUE_SHORTCUTS: &[(ShowCueAction, &str, &str)] = &[
    (ShowCueAction::Go, "Space", "GO (fire next cue)"),
    (ShowCueAction::Back, "Backspace", "Back"),
    (ShowCueAction::StopAll, "Shift+Escape", "Stop all cues"),
    (
        ShowCueAction::SelectNext,
        "Down",
        "Select next cue (does not fire)",
    ),
    (
        ShowCueAction::SelectPrevious,
        "Up",
        "Select previous cue (does not fire)",
    ),
];

/// Resolves a key name in show mode, ignoring held key-repeats so cues never double-fire.
#[must_use]
pub fn resolve_show_cue_key(key_name: &str, shift: bool, is_repeat: bool) -> Option<ShowCueAction> {
    if is_repeat {
        return None;
    }
    match key_name.trim() {
        "Space" | " " if !shift => Some(ShowCueAction::Go),
        "Backspace" if !shift => Some(ShowCueAction::Back),
        "Escape" if shift => Some(ShowCueAction::StopAll),
        "Down" | "ArrowDown" if !shift => Some(ShowCueAction::SelectNext),
        "Up" | "ArrowUp" if !shift => Some(ShowCueAction::SelectPrevious),
        _ => None,
    }
}

/// Multi-cue selection state supporting plain click, Ctrl-toggle, and Shift-range.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CueSelection {
    selected: BTreeSet<usize>,
    anchor: Option<usize>,
}

impl CueSelection {
    /// Creates an empty cue selection.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Plain click selects only `index` and sets it as the range anchor.
    pub fn click(&mut self, index: usize, total: usize) {
        self.selected.clear();
        if index < total {
            self.selected.insert(index);
            self.anchor = Some(index);
        } else {
            self.anchor = None;
        }
    }

    /// Ctrl-click toggles `index` without disturbing other selected cues.
    pub fn ctrl_click(&mut self, index: usize, total: usize) {
        if index >= total {
            return;
        }
        if !self.selected.insert(index) {
            self.selected.remove(&index);
        }
        self.anchor = Some(index);
    }

    /// Shift-click selects the contiguous range from the anchor through `index`.
    pub fn shift_click(&mut self, index: usize, total: usize) {
        if index >= total {
            return;
        }
        let start = self.anchor.unwrap_or(index).min(total - 1);
        let (lo, hi) = if start <= index {
            (start, index)
        } else {
            (index, start)
        };
        self.selected.clear();
        for i in lo..=hi {
            self.selected.insert(i);
        }
        if self.anchor.is_none() {
            self.anchor = Some(index);
        }
    }

    /// Moves selection down by one cue without firing it.
    pub fn select_next(&mut self, total: usize) {
        if total == 0 {
            self.selected.clear();
            self.anchor = None;
            return;
        }
        let next = self
            .selected
            .iter()
            .next_back()
            .map_or(0, |&i| (i + 1).min(total - 1));
        self.click(next, total);
    }

    /// Moves selection up by one cue without firing it.
    pub fn select_previous(&mut self, total: usize) {
        if total == 0 {
            self.selected.clear();
            self.anchor = None;
            return;
        }
        let prev = self
            .selected
            .iter()
            .next()
            .map_or(0, |&i| i.saturating_sub(1));
        self.click(prev, total);
    }

    /// True when `index` is currently selected (for non-colour row tick/bar marking).
    #[must_use]
    pub fn contains(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    /// Selected indices in ascending order.
    #[must_use]
    pub fn indices(&self) -> Vec<usize> {
        self.selected.iter().copied().collect()
    }

    /// Screen-reader announcement describing how many cues are selected.
    #[must_use]
    pub fn screen_reader_summary(&self) -> String {
        match self.selected.len() {
            0 => "No cues selected".to_string(),
            1 => "1 cue selected".to_string(),
            n => format!("{n} cues selected"),
        }
    }

    /// Confirmation prompt asked only when deleting more than one cue at once.
    #[must_use]
    pub fn delete_prompt(&self) -> Option<String> {
        let n = self.selected.len();
        (n > 1).then(|| format!("Delete {n} cues?"))
    }
}

/// Copies the selected cues in list order for pasting into the same or another show.
#[must_use]
pub fn copy_cues(cues: &[Cue], indices: &[usize]) -> Vec<Cue> {
    let unique: BTreeSet<usize> = indices
        .iter()
        .copied()
        .filter(|&i| i < cues.len())
        .collect();
    unique.into_iter().map(|i| cues[i].clone()).collect()
}

/// Pastes `clipboard` cues after `insert_after` (or at the end), generating unique ids.
///
/// Returns `(updated_cue_list, inserted_ids)`.
#[must_use]
pub fn paste_cues(
    target: &[Cue],
    clipboard: &[Cue],
    insert_after: Option<usize>,
    id_prefix: &str,
) -> (Vec<Cue>, Vec<String>) {
    let mut used_ids: BTreeSet<String> = target.iter().map(|c| c.id.clone()).collect();
    let mut seq = 1usize;
    let mut pasted = Vec::with_capacity(clipboard.len());
    let mut inserted_ids = Vec::with_capacity(clipboard.len());
    let prefix = if id_prefix.trim().is_empty() {
        "cue"
    } else {
        id_prefix.trim()
    };
    for cue in clipboard {
        let mut next_id = format!("{prefix}-{seq}");
        while used_ids.contains(&next_id) {
            seq += 1;
            next_id = format!("{prefix}-{seq}");
        }
        used_ids.insert(next_id.clone());
        inserted_ids.push(next_id.clone());
        let mut copy = cue.clone();
        copy.id = next_id;
        pasted.push(copy);
        seq += 1;
    }
    let mut out = target.to_vec();
    let at = insert_after.map_or(out.len(), |i| i.saturating_add(1).min(out.len()));
    for (offset, cue) in pasted.into_iter().enumerate() {
        out.insert(at + offset, cue);
    }
    (out, inserted_ids)
}

/// Deletes the selected cues unless in show mode (where Delete always does nothing).
///
/// Returns `(updated_cue_list, removed_count)`.
#[must_use]
pub fn delete_cues(cues: &[Cue], indices: &[usize], in_show_mode: bool) -> (Vec<Cue>, usize) {
    if in_show_mode {
        return (cues.to_vec(), 0);
    }
    let drop_set: BTreeSet<usize> = indices.iter().copied().collect();
    let mut out = Vec::with_capacity(cues.len());
    let mut removed = 0usize;
    for (i, cue) in cues.iter().enumerate() {
        if drop_set.contains(&i) {
            removed += 1;
        } else {
            out.push(cue.clone());
        }
    }
    (out, removed)
}

/// Choice made on the pre-live recovery question after an unexpected exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryChoice {
    /// Load the autosaved safety copy.
    UseSafetyCopy,
    /// Load the last explicitly saved show file.
    UseSavedShow,
}

/// Pre-live laptop-only recovery prompt that holds the projector black until answered.
#[derive(Debug, Clone, PartialEq)]
pub struct PreLiveRecoveryPrompt {
    /// Local time string (`"HH:MM"`) of the autosaved safety copy.
    pub safety_time_hhmm: String,
    elapsed_secs: f64,
    choice: Option<RecoveryChoice>,
}

impl PreLiveRecoveryPrompt {
    /// Creates a new unanswered prompt holding the wall black behind it.
    #[must_use]
    pub fn new(safety_time_hhmm: &str) -> Self {
        Self {
            safety_time_hhmm: safety_time_hhmm.trim().to_string(),
            elapsed_secs: 0.0,
            choice: None,
        }
    }

    /// Plain-English laptop prompt wording.
    #[must_use]
    pub fn question(&self) -> String {
        format!(
            "lumap closed unexpectedly last time. Use the safety copy from {}, or the show as it was saved?",
            self.safety_time_hhmm
        )
    }

    /// True while the projector must remain black awaiting a choice.
    #[must_use]
    pub const fn holds_wall_black(&self) -> bool {
        self.choice.is_none()
    }

    /// True: recovery prompts stay on the laptop only and never appear on the wall.
    #[must_use]
    pub const fn show_on_wall() -> bool {
        false
    }

    /// Selected choice, once answered or timed out.
    #[must_use]
    pub const fn choice(&self) -> Option<RecoveryChoice> {
        self.choice
    }

    /// Chooses the safety copy explicitly.
    pub fn use_safety_copy(&mut self) {
        self.choice = Some(RecoveryChoice::UseSafetyCopy);
    }

    /// Chooses the saved show explicitly.
    pub fn use_saved_show(&mut self) {
        self.choice = Some(RecoveryChoice::UseSavedShow);
    }

    /// Handles Escape as `"not now"` and starts from the saved show.
    pub fn escape(&mut self) -> &'static str {
        self.choice = Some(RecoveryChoice::UseSavedShow);
        SAVED_SHOW_FALLBACK_MSG
    }

    /// Advances the 30 s timeout; falls back to the saved show when time runs out.
    pub fn tick(&mut self, dt_secs: f64) -> Option<&'static str> {
        if self.choice.is_some() || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return None;
        }
        self.elapsed_secs += dt_secs;
        if self.elapsed_secs >= RECOVERY_TIMEOUT_SECS {
            self.choice = Some(RecoveryChoice::UseSavedShow);
            return Some(SAVED_SHOW_FALLBACK_MSG);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cue(id: &str, name: &str) -> Cue {
        Cue {
            id: id.to_string(),
            name: name.to_string(),
            fade_seconds: 1.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: BTreeMap::new(),
        }
    }

    #[test]
    fn merge_keeps_hand_written_addresses_and_updates_captured_ones() {
        let mut existing = BTreeMap::new();
        existing.insert("/surface/a/opacity".to_string(), ParamValue::Number(0.2));
        existing.insert("/custom/hand/written".to_string(), ParamValue::Bool(true));
        existing.insert("/custom/second".to_string(), ParamValue::Number(0.75));

        let mut captured = BTreeMap::new();
        captured.insert("/surface/a/opacity".to_string(), ParamValue::Number(0.9));
        captured.insert("/output/p1/brightness".to_string(), ParamValue::Number(1.0));

        let report = merge_cue_values(&existing, &captured);
        assert_eq!(
            report.values.get("/surface/a/opacity"),
            Some(&ParamValue::Number(0.9))
        );
        assert_eq!(
            report.values.get("/output/p1/brightness"),
            Some(&ParamValue::Number(1.0))
        );
        assert_eq!(
            report.values.get("/custom/hand/written"),
            Some(&ParamValue::Bool(true))
        );
        assert_eq!(report.kept_hand_written.len(), 2);
        assert_eq!(
            report.status_line,
            "Updated 2 values. Kept 2 you wrote by hand."
        );
    }

    #[test]
    fn show_mode_keys_ignore_repeats_and_avoid_plain_escape() {
        assert_eq!(
            resolve_show_cue_key("Space", false, false),
            Some(ShowCueAction::Go)
        );
        assert_eq!(
            resolve_show_cue_key("Backspace", false, false),
            Some(ShowCueAction::Back)
        );
        assert_eq!(
            resolve_show_cue_key("Escape", true, false),
            Some(ShowCueAction::StopAll)
        );
        assert_eq!(resolve_show_cue_key("Escape", false, false), None);
        assert_eq!(resolve_show_cue_key("Space", false, true), None);
        assert_eq!(
            resolve_show_cue_key("Down", false, false),
            Some(ShowCueAction::SelectNext)
        );
        assert_eq!(
            resolve_show_cue_key("Up", false, false),
            Some(ShowCueAction::SelectPrevious)
        );
        assert_eq!(SHOW_CUE_SHORTCUTS.len(), 5);
    }

    #[test]
    fn multi_select_copy_paste_across_shows_and_delete_guard_work() {
        let cues = vec![
            sample_cue("cue-1", "Intro"),
            sample_cue("cue-2", "Verse"),
            sample_cue("cue-3", "Chorus"),
            sample_cue("cue-4", "Outro"),
        ];
        let mut sel = CueSelection::new();
        sel.click(1, cues.len());
        sel.shift_click(3, cues.len());
        assert_eq!(sel.indices(), [1, 2, 3]);
        assert_eq!(sel.screen_reader_summary(), "3 cues selected");
        assert_eq!(sel.delete_prompt().as_deref(), Some("Delete 3 cues?"));

        let copied = copy_cues(&cues, &sel.indices());
        assert_eq!(copied.len(), 3);
        let other_show = vec![sample_cue("cue-1", "Existing")];
        let (merged, ids) = paste_cues(&other_show, &copied, Some(0), "cue");
        assert_eq!(merged.len(), 4);
        assert_eq!(ids.len(), 3);
        assert!(ids.iter().all(|id| id != "cue-1"));

        // Show mode blocks Delete completely.
        let (same, removed_live) = delete_cues(&cues, &sel.indices(), true);
        assert_eq!(removed_live, 0);
        assert_eq!(same.len(), 4);

        let (after, removed_edit) = delete_cues(&cues, &sel.indices(), false);
        assert_eq!(removed_edit, 3);
        assert_eq!(after.len(), 1);
    }

    #[test]
    fn pre_live_recovery_holds_black_and_escape_or_timeout_uses_saved_show() {
        let mut prompt = PreLiveRecoveryPrompt::new("21:40");
        assert!(prompt.holds_wall_black());
        assert!(!PreLiveRecoveryPrompt::show_on_wall());
        assert!(prompt.question().contains("21:40"));

        assert!(prompt.tick(29.0).is_none());
        assert!(prompt.holds_wall_black());
        assert_eq!(prompt.tick(1.0), Some(SAVED_SHOW_FALLBACK_MSG));
        assert_eq!(prompt.choice(), Some(RecoveryChoice::UseSavedShow));
        assert!(!prompt.holds_wall_black());

        let mut esc = PreLiveRecoveryPrompt::new("21:40");
        assert_eq!(esc.escape(), SAVED_SHOW_FALLBACK_MSG);
        assert_eq!(esc.choice(), Some(RecoveryChoice::UseSavedShow));
    }

    #[test]
    fn all_copy_has_no_em_dashes() {
        for s in [
            USE_SAFETY_COPY_LABEL,
            USE_SAVED_SHOW_LABEL,
            SAVED_SHOW_FALLBACK_MSG,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
