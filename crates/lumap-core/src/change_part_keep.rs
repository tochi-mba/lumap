//! Per-part edits that change one stretch of a show while leaving every other cue untouched.
//!
//! Supports the five strip actions (*Try another*, *Calmer*, *Bigger*, *Colours*, *Keep*),
//! automatic locking of any part holding a person's own cue, splitting one repeated part off
//! with *Only here*, deferring changes when the playhead is inside the part, warning when bars
//! shift under a kept part, and putting a person's own cues back at their original timestamps
//! instead of pushing them to the end of the list.
//!
//! Reuses [`crate::autoshow::is_made`], [`crate::cues::start_times`], and
//! [`crate::timeline::set_wait`] directly.

use crate::autoshow::is_made;
use crate::cues::{start_times, Cue};
use crate::timeline::{set_wait, EPS};
use serde::{Deserialize, Serialize};

/// Plain-English notice shown when a part holds a person's own cue and is kept automatically.
pub const AUTO_KEPT_NOTICE: &str = "Kept: you changed a cue here.";

/// Plain-English notice shown when a kept part's underlying song bars have shifted.
pub const BARS_MOVED_NOTICE: &str = "Kept, but the bars moved";

/// Plain-English status shown when the playhead is inside the part being edited.
pub const DEFERRED_NOTICE: &str = "Changes when this part ends";

/// Button label when a part is unlocked.
pub const KEEP_BUTTON_LABEL: &str = "Keep";

/// Button label when a part is currently kept.
pub const UNKEEP_BUTTON_LABEL: &str = "Let lumap change this part again";

/// Lead-in seconds before a kept part when pressing *Show me*.
pub const SHOW_ME_LEAD_IN_SECS: f64 = 2.0;

/// Number of colour variants cycled by *Colours*.
pub const COLOR_VARIANTS: u8 = 5;

/// Smallest allowed per-part energy/size multiplier (`Calmer` floor).
pub const MIN_ENERGY_STEP: i8 = -3;

/// Largest allowed per-part energy/size multiplier (`Bigger` ceiling).
pub const MAX_ENERGY_STEP: i8 = 3;

/// Action requested on one selected part of the song strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartAction {
    /// Generate another look using an explicit seed or the next deterministic seed.
    TryAnother {
        /// Optional explicit seed typed in the hover menu.
        seed: Option<u64>,
    },
    /// Make the part quieter, sparser, and slower.
    Calmer,
    /// Make the part fuller, brighter, and more active.
    Bigger,
    /// Cycle to the next colour variant for this part.
    Colours,
    /// Toggle manual keep lock on this part.
    ToggleKeep,
}

impl PartAction {
    /// Plain-English label shown on buttons and right-click menus.
    #[must_use]
    pub const fn label(self, is_kept: bool) -> &'static str {
        match self {
            Self::TryAnother { .. } => "Try another",
            Self::Calmer => "Calmer",
            Self::Bigger => "Bigger",
            Self::Colours => "Colours",
            Self::ToggleKeep if is_kept => UNKEEP_BUTTON_LABEL,
            Self::ToggleKeep => KEEP_BUTTON_LABEL,
        }
    }
}

/// Editable plan entry for one part on the song strip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartPlanState {
    /// Zero-based index in the song's part list.
    pub index: usize,
    /// Shared group id for repeated parts (for example, both choruses).
    pub group: u16,
    /// Plain-English part word (for example `"big"`, `"quiet"`, `"steady"`).
    pub kind_label: String,
    /// Start time in seconds.
    pub from_secs: f64,
    /// End time in seconds.
    pub to_secs: f64,
    /// First bar number (1-based for display).
    pub start_bar: usize,
    /// Last bar number (1-based inclusive for display).
    pub end_bar: usize,
    /// Deterministic seed for *Try another*.
    pub seed: u64,
    /// Relative size/energy adjustment (`-3..=3`, `0` default).
    pub energy_step: i8,
    /// Colour rotation index (`0..COLOR_VARIANTS`).
    pub color_variant: u8,
    /// True when locked manually by the person with *Keep*.
    pub user_kept: bool,
    /// True when locked automatically because the person changed a cue inside this part.
    pub auto_kept: bool,
    /// True once split off from its repeat group with *Only here*.
    pub detached: bool,
}

impl PartPlanState {
    /// True when lumap must leave this part untouched (manual or automatic keep).
    #[must_use]
    pub const fn is_kept(&self) -> bool {
        self.user_kept || self.auto_kept
    }

    /// Screen-reader / strip label (`"Part 4, big, bars 33 to 48"`).
    #[must_use]
    pub fn display_name(&self) -> String {
        format!(
            "Part {}, {}, bars {} to {}",
            self.index + 1,
            self.kind_label,
            self.start_bar,
            self.end_bar
        )
    }

    /// Plain-English badge wording when kept.
    #[must_use]
    pub const fn kept_label(&self) -> Option<&'static str> {
        if self.auto_kept {
            Some(AUTO_KEPT_NOTICE)
        } else if self.user_kept {
            Some("Kept")
        } else {
            None
        }
    }

    /// Playback start position for *Show me* (2 seconds before this part).
    #[must_use]
    pub fn show_me_from_secs(&self) -> f64 {
        if self.from_secs.is_finite() {
            (self.from_secs - SHOW_ME_LEAD_IN_SECS).max(0.0)
        } else {
            0.0
        }
    }
}

/// Outcome returned after applying a [`PartAction`].
#[derive(Debug, Clone, PartialEq)]
pub struct PartEditOutcome {
    /// Part indices modified by this action.
    pub changed_indices: Vec<usize>,
    /// True when the action must wait until the playhead leaves the selected part.
    pub deferred_until_end: bool,
    /// True when repeated parts also changed together and *Only here* should be offered.
    pub offer_only_here: bool,
    /// One-line plain-English status message for the strip.
    pub message: String,
    /// Time in seconds for *Play this part* / *Show me*.
    pub play_from_secs: Option<f64>,
}

/// Marks every part containing a non-made (hand-edited or user-stored) cue as `auto_kept`.
///
/// Returns the indices of parts newly or currently marked `auto_kept`.
pub fn mark_auto_kept_parts(parts: &mut [PartPlanState], cues: &[Cue]) -> Vec<usize> {
    let times = start_times(cues);
    let mut kept_indices = Vec::new();
    for part in parts.iter_mut() {
        let has_own = cues.iter().zip(&times).any(|(cue, &at)| {
            !is_made(&cue.id) && at >= part.from_secs - EPS && at < part.to_secs - EPS
        });
        part.auto_kept = has_own;
        if has_own {
            kept_indices.push(part.index);
        }
    }
    kept_indices
}

/// Checks whether a kept part's bar boundaries shifted compared to its earlier snapshot.
///
/// Returns [`BARS_MOVED_NOTICE`] and the *Show me* timestamp when moved.
#[must_use]
pub fn check_bars_moved(
    kept_part: &PartPlanState,
    new_start_bar: usize,
    new_end_bar: usize,
) -> Option<(&'static str, f64)> {
    if !kept_part.is_kept() {
        return None;
    }
    if kept_part.start_bar != new_start_bar || kept_part.end_bar != new_end_bar {
        Some((BARS_MOVED_NOTICE, kept_part.show_me_from_secs()))
    } else {
        None
    }
}

/// Applies `action` to `target_idx` (and matching unlocked repeats unless `only_here` is true).
///
/// Defers modification without mutating `parts` if `playhead_secs` lies inside the target part
/// (except for [`PartAction::ToggleKeep`], which toggles immediately).
pub fn apply_part_action(
    parts: &mut [PartPlanState],
    target_idx: usize,
    action: PartAction,
    only_here: bool,
    playhead_secs: Option<f64>,
) -> PartEditOutcome {
    let Some(target) = parts.get(target_idx).cloned() else {
        return PartEditOutcome {
            changed_indices: Vec::new(),
            deferred_until_end: false,
            offer_only_here: false,
            message: "Part not found.".into(),
            play_from_secs: None,
        };
    };

    if matches!(action, PartAction::ToggleKeep) {
        let p = &mut parts[target_idx];
        p.user_kept = !p.user_kept;
        let msg = if p.user_kept {
            "Kept.".into()
        } else if p.auto_kept {
            AUTO_KEPT_NOTICE.into()
        } else {
            format!("lumap may change Part {} again.", p.index + 1)
        };
        return PartEditOutcome {
            changed_indices: vec![target_idx],
            deferred_until_end: false,
            offer_only_here: false,
            message: msg,
            play_from_secs: None,
        };
    }

    if target.is_kept() {
        let msg = if target.auto_kept {
            AUTO_KEPT_NOTICE.into()
        } else {
            format!(
                "Part {} is kept. Unlock it to make changes.",
                target.index + 1
            )
        };
        return PartEditOutcome {
            changed_indices: Vec::new(),
            deferred_until_end: false,
            offer_only_here: false,
            message: msg,
            play_from_secs: Some(target.show_me_from_secs()),
        };
    }

    if let Some(now) = playhead_secs.filter(|t| t.is_finite()) {
        if now >= target.from_secs - EPS && now < target.to_secs - EPS {
            return PartEditOutcome {
                changed_indices: Vec::new(),
                deferred_until_end: true,
                offer_only_here: false,
                message: DEFERRED_NOTICE.into(),
                play_from_secs: Some(target.from_secs),
            };
        }
    }

    let targets: Vec<usize> = if only_here || target.detached {
        vec![target_idx]
    } else {
        parts
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                *i == target_idx || (!p.detached && !p.is_kept() && p.group == target.group)
            })
            .map(|(i, _)| i)
            .collect()
    };

    if only_here {
        parts[target_idx].detached = true;
    }

    for &idx in &targets {
        mutate_part(&mut parts[idx], action);
    }

    let offer_only_here = targets.len() > 1;
    let message = format_change_message(&target, targets.len());
    PartEditOutcome {
        changed_indices: targets,
        deferred_until_end: false,
        offer_only_here,
        message,
        play_from_secs: Some(target.from_secs),
    }
}

fn mutate_part(part: &mut PartPlanState, action: PartAction) {
    match action {
        PartAction::TryAnother { seed } => {
            part.seed = seed.unwrap_or_else(|| next_part_seed(part.seed));
        }
        PartAction::Calmer => {
            part.energy_step = part.energy_step.saturating_sub(1).max(MIN_ENERGY_STEP);
        }
        PartAction::Bigger => {
            part.energy_step = part.energy_step.saturating_add(1).min(MAX_ENERGY_STEP);
        }
        PartAction::Colours => {
            part.color_variant = (part.color_variant + 1) % COLOR_VARIANTS;
        }
        PartAction::ToggleKeep => {}
    }
}

fn format_change_message(target: &PartPlanState, count: usize) -> String {
    match count {
        0 => "Nothing changed.".into(),
        1 => format!("Part {} changed.", target.index + 1),
        2 => format!("Both {} parts changed.", target.kind_label),
        n => format!("{n} {} parts changed.", target.kind_label),
    }
}

/// Deterministic seed step for *Try another*.
#[must_use]
pub const fn next_part_seed(seed: u64) -> u64 {
    seed.wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
}

/// Replaces only made cues inside `[start_secs, end_secs)`, keeping every cue outside that
/// range byte-for-byte identical and keeping any own cues inside the range at their timestamps.
#[must_use]
pub fn replace_part_cues(
    existing: &[Cue],
    start_secs: f64,
    end_secs: f64,
    replacement_made: &[Cue],
) -> Vec<Cue> {
    let times = start_times(existing);
    let Some(i0) = times.iter().position(|&t| t >= start_secs - EPS) else {
        return existing.to_vec();
    };
    let i1 = (i0..times.len())
        .find(|&k| times[k] >= end_secs - EPS)
        .unwrap_or(times.len());
    let t0 = times[i0];
    let t1 = times.get(i1).copied();

    let mut inside: Vec<(f64, Cue, bool)> = Vec::new();
    let rep_times = start_times(replacement_made);
    for (cue, &t) in replacement_made.iter().zip(&rep_times) {
        if is_made(&cue.id) {
            inside.push((t0 + t, cue.clone(), false));
        }
    }
    for (cue, &t) in existing[i0..i1].iter().zip(&times[i0..i1]) {
        if !is_made(&cue.id) {
            inside.push((t, cue.clone(), true));
        }
    }
    inside.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)));
    rechain_segment(&mut inside, t1);

    let mut out = Vec::with_capacity(existing.len() - (i1 - i0) + inside.len());
    out.extend_from_slice(&existing[..i0]);
    out.extend(inside.into_iter().map(|(_, cue, _)| cue));
    out.extend_from_slice(&existing[i1..]);
    out
}

/// Inserts a person's own cues back at their original timestamps inside a rebuilt cue list so
/// *Make the show again* never pushes a mid-show cue to the very end.
#[must_use]
pub fn place_own_cues_in_time(made_cues: &[Cue], own_cues_at: &[(f64, Cue)]) -> Vec<Cue> {
    let made_times = start_times(made_cues);
    let mut merged: Vec<(f64, Cue, bool)> = made_cues
        .iter()
        .zip(&made_times)
        .map(|(c, &t)| (t, c.clone(), false))
        .collect();
    for (at, cue) in own_cues_at {
        if at.is_finite() && *at >= 0.0 {
            merged.push((*at, cue.clone(), true));
        }
    }
    merged.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)));
    rechain_segment(&mut merged, None);
    merged.into_iter().map(|(_, cue, _)| cue).collect()
}

fn rechain_segment(items: &mut [(f64, Cue, bool)], next_after_secs: Option<f64>) {
    let n = items.len();
    for k in 0..n {
        let next = if k + 1 < n {
            Some(items[k + 1].0)
        } else {
            next_after_secs
        };
        let (at, cue, mine) = &mut items[k];
        let Some(next) = next else {
            continue;
        };
        if *mine && cue.follow_seconds.is_none() {
            continue;
        }
        let wait = (next - *at).max(0.0);
        set_wait(cue, wait);
        if !*mine && cue.fade_seconds > wait + EPS {
            cue.fade_seconds = wait;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::ParamValue;
    use std::collections::BTreeMap;

    fn cue(id: &str, name: &str, follow: Option<f64>, val: f64) -> Cue {
        let mut values = BTreeMap::new();
        values.insert("/surface/wall/opacity".into(), ParamValue::Number(val));
        Cue {
            id: id.into(),
            name: name.into(),
            fade_seconds: 0.5,
            follow_seconds: follow,
            wait_for_go: false,
            role: None,
            values,
        }
    }

    fn sample_parts() -> Vec<PartPlanState> {
        vec![
            PartPlanState {
                index: 0,
                group: 0,
                kind_label: "quiet".into(),
                from_secs: 0.0,
                to_secs: 16.0,
                start_bar: 1,
                end_bar: 8,
                seed: 1,
                energy_step: 0,
                color_variant: 0,
                user_kept: false,
                auto_kept: false,
                detached: false,
            },
            PartPlanState {
                index: 1,
                group: 1,
                kind_label: "big".into(),
                from_secs: 16.0,
                to_secs: 32.0,
                start_bar: 9,
                end_bar: 16,
                seed: 2,
                energy_step: 0,
                color_variant: 0,
                user_kept: false,
                auto_kept: false,
                detached: false,
            },
            PartPlanState {
                index: 2,
                group: 0,
                kind_label: "quiet".into(),
                from_secs: 32.0,
                to_secs: 48.0,
                start_bar: 17,
                end_bar: 24,
                seed: 1,
                energy_step: 0,
                color_variant: 0,
                user_kept: false,
                auto_kept: false,
                detached: false,
            },
            PartPlanState {
                index: 3,
                group: 1,
                kind_label: "big".into(),
                from_secs: 48.0,
                to_secs: 64.0,
                start_bar: 25,
                end_bar: 32,
                seed: 2,
                energy_step: 0,
                color_variant: 0,
                user_kept: false,
                auto_kept: false,
                detached: false,
            },
        ]
    }

    #[test]
    fn try_another_changes_both_repeats_and_only_here_splits_one_off() {
        let mut parts = sample_parts();
        let out = apply_part_action(
            &mut parts,
            3,
            PartAction::TryAnother { seed: None },
            false,
            None,
        );
        assert_eq!(out.changed_indices, vec![1, 3]);
        assert!(out.offer_only_here);
        assert_eq!(out.message, "Both big parts changed.");
        assert_eq!(parts[1].seed, parts[3].seed);

        let split = apply_part_action(&mut parts, 3, PartAction::Colours, true, None);
        assert_eq!(split.changed_indices, vec![3]);
        assert!(!split.offer_only_here);
        assert!(parts[3].detached);
        assert_eq!(parts[3].color_variant, 1);
        assert_eq!(parts[1].color_variant, 0);
    }

    #[test]
    fn auto_kept_part_refuses_change_with_exact_copy() {
        let mut parts = sample_parts();
        let cues = vec![
            cue("show-001-a", "Intro", Some(20.0), 0.2),
            cue("my-hand-cue", "Mine", Some(12.0), 0.9),
            cue("show-002-b", "Later", Some(16.0), 0.5),
        ];
        let kept = mark_auto_kept_parts(&mut parts, &cues);
        assert_eq!(kept, vec![1]);
        assert_eq!(parts[1].kept_label(), Some("Kept: you changed a cue here."));

        let res = apply_part_action(&mut parts, 1, PartAction::Bigger, false, None);
        assert!(res.changed_indices.is_empty());
        assert_eq!(res.message, "Kept: you changed a cue here.");
    }

    #[test]
    fn playhead_inside_part_defers_change_until_end() {
        let mut parts = sample_parts();
        let res = apply_part_action(&mut parts, 1, PartAction::Calmer, false, Some(20.0));
        assert!(res.deferred_until_end);
        assert!(res.changed_indices.is_empty());
        assert_eq!(res.message, "Changes when this part ends");
        assert_eq!(parts[1].energy_step, 0);
    }

    #[test]
    fn bars_moved_notice_provides_show_me_two_seconds_before() {
        let mut parts = sample_parts();
        let _ = apply_part_action(&mut parts, 1, PartAction::ToggleKeep, false, None);
        assert_eq!(parts[1].kept_label(), Some("Kept"));
        assert_eq!(
            check_bars_moved(&parts[1], 10, 17),
            Some(("Kept, but the bars moved", 14.0))
        );
        assert_eq!(check_bars_moved(&parts[1], 9, 16), None);
    }

    #[test]
    fn replace_part_cues_preserves_every_outside_cue_byte_for_byte() {
        let existing = vec![
            cue("show-001-a", "P1", Some(16.0), 0.1),
            cue("show-002-b", "P2", Some(16.0), 0.5),
            cue("show-003-c", "P3", Some(16.0), 0.3),
            cue("show-004-d", "P4", Some(16.0), 0.8),
        ];
        let replacement = vec![
            cue("show-090-x", "NewP2A", Some(8.0), 0.65),
            cue("show-091-y", "NewP2B", Some(8.0), 0.95),
        ];
        let updated = replace_part_cues(&existing, 16.0, 32.0, &replacement);
        assert_eq!(updated.len(), 5);
        assert_eq!(updated[0], existing[0]);
        assert_eq!(updated[3], existing[2]);
        assert_eq!(updated[4], existing[3]);
    }

    #[test]
    fn place_own_cues_restores_mid_show_cue_at_its_second() {
        let made = vec![
            cue("show-001-a", "Start", Some(10.0), 0.2),
            cue("show-002-b", "Mid", Some(10.0), 0.6),
            cue("show-003-c", "End", None, 0.0),
        ];
        let own = vec![(5.0, cue("my-spot", "My cue", Some(1.0), 1.0))];
        let merged = place_own_cues_in_time(&made, &own);
        assert_eq!(merged[1].id, "my-spot");
        let times = start_times(&merged);
        assert!((times[1] - 5.0).abs() < 1e-6);
        assert!((times[2] - 10.0).abs() < 1e-6);
    }

    #[test]
    fn display_name_and_action_labels_match_copy() {
        let parts = sample_parts();
        assert_eq!(parts[3].display_name(), "Part 4, big, bars 25 to 32");
        assert_eq!(PartAction::ToggleKeep.label(false), "Keep");
        assert_eq!(
            PartAction::ToggleKeep.label(true),
            "Let lumap change this part again"
        );
    }
}
