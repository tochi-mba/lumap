//! What a person answers when closing or leaving would lose something.

/// The user's explicit choice when an unsaved project blocks an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingChoice {
    /// Save first; proceed only if writing succeeds.
    Save,
    /// Proceed without saving.
    Discard,
    /// Keep editing; do not proceed.
    Cancel,
}

/// The user's choice in the live-show close confirmation modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveCloseAnswer {
    /// Keep the live show running.
    KeepRunning,
    /// Stop the show and continue closing (optionally remembering not to ask again).
    StopAndClose {
        /// Persist `allow_close_during_show = true` when checked.
        dont_ask_again: bool,
    },
}
