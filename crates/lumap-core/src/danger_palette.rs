//! Decision D8 two-colour theme rules, destructive-button classification, WCAG contrast checks,
//! notice labels, and length-aware toast timing (`danger-looks-like-danger-and-one-live-colour`).
//!
//! Pure, `egui`-free, deterministic rules ready to be shared by `lumap-app` and `xtask`:
//! - **D8 rule:** only **Signal** and **Live** are accent colours; destructive choices use **Live**.
//! - Notices never rely on edge colour alone: every [`NoticeTone`] carries a plain word and icon
//!   name (`"Done"`, `"Careful"`, `"Could not"`, `"Note"`).
//! - Destructive labels starting with `Delete`, `Remove`, `Clear`, or `Forget` are detected cleanly
//!   for the `danger_button` check.
//! - Toast lifetime follows word count (`4 s + 1 s` per 12 words) and pauses while hovered.

/// Minimum WCAG contrast ratio for normal-sized text (`AA`).
pub const AA_NORMAL_CONTRAST: f64 = 4.5;

/// Minimum WCAG contrast ratio for large text and UI controls (`AA`).
pub const AA_LARGE_CONTRAST: f64 = 3.0;

/// Base toast duration before adding reading time (seconds).
pub const TOAST_BASE_SECS: f64 = 4.0;

/// Words adding one extra second to toast display time.
pub const WORDS_PER_EXTRA_SEC: f64 = 12.0;

/// Upper bound on automatic toast duration (seconds).
pub const MAX_TOAST_SECS: f64 = 15.0;

/// The two permitted accent colours under Decision D8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccentRole {
    /// Active focus, selection, handles, and primary action.
    Signal,
    /// On-air broadcasting, recording, blackout, and destructive actions.
    Live,
}

impl AccentRole {
    /// Both permitted accent roles.
    pub const ALL: [Self; 2] = [Self::Signal, Self::Live];

    /// Plain name for docs and audits.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Signal => "Signal",
            Self::Live => "Live",
        }
    }

    /// True when this accent covers destructive choices and stops.
    #[must_use]
    pub const fn is_destructive_role(self) -> bool {
        matches!(self, Self::Live)
    }
}

/// The four canonical verbs for removing or resetting things.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DestructiveVerb {
    /// Permanently removes something from the show.
    Delete,
    /// Takes something off a list without deleting it.
    Remove,
    /// Empties a collection or canvas.
    Clear,
    /// Drops something lumap remembered.
    Forget,
}

impl DestructiveVerb {
    /// All four canonical verbs.
    pub const ALL: [Self; 4] = [Self::Delete, Self::Remove, Self::Clear, Self::Forget];

    /// Exact leading word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Delete => "Delete",
            Self::Remove => "Remove",
            Self::Clear => "Clear",
            Self::Forget => "Forget",
        }
    }

    /// One-line guideline explaining when to use this verb.
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Delete => "For things in the show",
            Self::Remove => "For taking something off a list without deleting it",
            Self::Clear => "For emptying",
            Self::Forget => "For something lumap remembered",
        }
    }
}

/// Returns the [`DestructiveVerb`] when `label` starts with one as a whole word.
#[must_use]
pub fn classify_destructive_verb(label: &str) -> Option<DestructiveVerb> {
    let trimmed = label.trim();
    let first_word = trimmed.split(|c: char| !c.is_ascii_alphabetic()).next()?;
    if first_word.eq_ignore_ascii_case("delete") {
        Some(DestructiveVerb::Delete)
    } else if first_word.eq_ignore_ascii_case("remove") {
        Some(DestructiveVerb::Remove)
    } else if first_word.eq_ignore_ascii_case("clear") {
        Some(DestructiveVerb::Clear)
    } else if first_word.eq_ignore_ascii_case("forget") {
        Some(DestructiveVerb::Forget)
    } else {
        None
    }
}

/// True when a button with `label` must be rendered as a `danger_button`.
#[must_use]
pub fn is_destructive_label(label: &str) -> bool {
    classify_destructive_verb(label).is_some()
}

/// Notice tone paired with an explicit word and icon key (never edge colour alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoticeTone {
    /// Completed action.
    Done,
    /// Caution or degraded state.
    Careful,
    /// Failure requiring a next step.
    CouldNot,
    /// Neutral informational note.
    Info,
}

impl NoticeTone {
    /// All four notice tones.
    pub const ALL: [Self; 4] = [Self::Done, Self::Careful, Self::CouldNot, Self::Info];

    /// Plain-English prefix word shown inside the notice.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::Careful => "Careful",
            Self::CouldNot => "Could not",
            Self::Info => "Note",
        }
    }

    /// Logical icon identifier rendered beside the word.
    #[must_use]
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Done => "check",
            Self::Careful => "warning",
            Self::CouldNot => "error",
            Self::Info => "info",
        }
    }

    /// Which D8 accent this notice uses (`Signal` or `Live`).
    #[must_use]
    pub const fn accent(self) -> AccentRole {
        match self {
            Self::Done | Self::Info => AccentRole::Signal,
            Self::Careful | Self::CouldNot => AccentRole::Live,
        }
    }
}

/// Computes WCAG 2.1 relative luminance (`0.0..=1.0`) for an sRGB triple.
#[must_use]
pub fn relative_luminance(rgb: [u8; 3]) -> f64 {
    let lin = |c: u8| {
        let v = f64::from(c) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// Computes the WCAG 2.1 contrast ratio (`1.0..=21.0`) between two sRGB triples.
#[must_use]
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// True when `fg` over `bg` meets WCAG AA contrast for normal text (`>= 4.5:1`).
#[must_use]
pub fn meets_aa_normal(fg: [u8; 3], bg: [u8; 3]) -> bool {
    contrast_ratio(fg, bg) >= AA_NORMAL_CONTRAST
}

/// Computes toast display duration from message length: `4 s + 1 s` per 12 words, capped at 15 s.
#[must_use]
pub fn toast_duration_secs(message: &str) -> f64 {
    let words = message.split_whitespace().count() as f64;
    (TOAST_BASE_SECS + words / WORDS_PER_EXTRA_SEC).min(MAX_TOAST_SECS)
}

/// Advances a toast's remaining lifetime, pausing while the pointer hovers over it.
#[must_use]
pub fn tick_toast_remaining(remaining_secs: f64, dt_secs: f64, hovered: bool) -> f64 {
    let rem = if remaining_secs.is_finite() {
        remaining_secs.max(0.0)
    } else {
        0.0
    };
    if hovered {
        return rem;
    }
    let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
        dt_secs
    } else {
        0.0
    };
    (rem - dt).max(0.0)
}

/// Normalises mixed ellipsis forms (`\u{2026}`) to the single ASCII form (`"..."`).
#[must_use]
pub fn normalize_ellipsis(text: &str) -> String {
    text.replace('\u{2026}', "...")
}

/// Replaces raw `"autosave failed: ..."` copy with a plain next-step message, keeping the
/// technical detail in brackets for experts.
#[must_use]
pub fn format_autosave_error(raw_reason: &str) -> String {
    let detail = raw_reason.trim();
    if detail.is_empty() {
        "Could not save a safety copy. Free some disk space, then press Ctrl+S.".to_owned()
    } else {
        format!("Could not save a safety copy. Free some disk space, then press Ctrl+S. ({detail})")
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn destructive_verbs_match_whole_leading_words() {
        assert_eq!(
            classify_destructive_verb("Delete selected"),
            Some(DestructiveVerb::Delete)
        );
        assert_eq!(
            classify_destructive_verb("Remove surface"),
            Some(DestructiveVerb::Remove)
        );
        assert_eq!(
            classify_destructive_verb("Clear everything"),
            Some(DestructiveVerb::Clear)
        );
        assert_eq!(
            classify_destructive_verb("Forget camera"),
            Some(DestructiveVerb::Forget)
        );
        assert!(!is_destructive_label("Clearance check"));
        assert!(!is_destructive_label("Deleted yesterday"));
        assert!(!is_destructive_label("Save show"));
    }

    #[test]
    fn notices_always_carry_words_and_use_only_d8_accents() {
        for tone in NoticeTone::ALL {
            assert!(!tone.word().is_empty());
            assert!(!tone.icon_name().is_empty());
            let _ = tone.accent().label();
        }
        assert_eq!(NoticeTone::CouldNot.accent(), AccentRole::Live);
        assert!(AccentRole::Live.is_destructive_role());
        assert!(!AccentRole::Signal.is_destructive_role());
    }

    #[test]
    fn wcag_contrast_and_toast_timing_and_copy_helpers_work() {
        let bw = contrast_ratio([0, 0, 0], [255, 255, 255]);
        assert!((bw - 21.0).abs() < 1e-6);
        assert!(meets_aa_normal([240, 240, 240], [18, 18, 22]));
        assert!(!meets_aa_normal([100, 100, 100], [90, 90, 90]));

        assert_eq!(toast_duration_secs(""), TOAST_BASE_SECS);
        let twelve = "one two three four five six seven eight nine ten eleven twelve";
        assert!((toast_duration_secs(twelve) - 5.0).abs() < 1e-6);
        assert_eq!(tick_toast_remaining(3.0, 1.0, true), 3.0);
        assert_eq!(tick_toast_remaining(3.0, 1.0, false), 2.0);

        assert_eq!(normalize_ellipsis("Loading\u{2026}"), "Loading...");
        assert_eq!(
            format_autosave_error("disk full"),
            "Could not save a safety copy. Free some disk space, then press Ctrl+S. (disk full)"
        );
    }
}
