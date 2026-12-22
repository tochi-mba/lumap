//! The keys of a live show, in one table. `shortcuts.rs` lets nothing else through
//! (`Shortcuts::in_a_live_show`), and the list on the live screen, the Keyboard card in Perform
//! and `docs/reference/shortcuts.md` are all made from it.

/// What a key does in a live show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiveAct {
    /// GO, the next cue.
    Go,
    /// Read and answered by `blackout_key::heed` alone, whatever is open or focused.
    Blackout,
    /// The ambient scene, brought or sent away.
    Ambient,
    /// All sound, off and on again. Not saved, and no undo step.
    Mute,
    /// The recording: starts at once, stops on a second press.
    Record,
    /// The big moment of every room effect on the wall.
    Moment,
    /// Brings wiped paint back. It undoes nothing else in a live show.
    BringPaintBack,
    /// Saves the show to its file.
    Save,
    /// This list.
    Keys,
    /// Practice wall.
    WallSim,
    /// Leaves the show, on the second press.
    Leave,
}

/// One row of the table.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LiveKey {
    /// The key as the guide writes it; ` / ` stands between two that do the same.
    pub key: &'static str,
    /// What it does, in plain words.
    pub what: &'static str,
    /// What `shortcuts.rs` lets through for it.
    pub act: LiveAct,
}

const fn row(key: &'static str, what: &'static str, act: LiveAct) -> LiveKey {
    LiveKey { key, what, act }
}

/// The heading over the table, in the app and in the guide.
pub(crate) const GROUP: &str = "In a live show";

/// Every key that acts in a live show.
pub(crate) const LIVE_KEYS: &[LiveKey] = &[
    row("Space", "GO: fade to the next cue", LiveAct::Go),
    row(
        "B",
        "Blackout on and off; the music plays on",
        LiveAct::Blackout,
    ),
    row(
        "M",
        "Mute all sound; again to hear it (not saved)",
        LiveAct::Mute,
    ),
    row(
        "R",
        "Record the show; twice in two seconds to stop",
        LiveAct::Record,
    ),
    row("A", "Show or hide the ambient scene", LiveAct::Ambient),
    row(
        "E",
        "Big moment now: every room effect on the wall",
        LiveAct::Moment,
    ),
    row(
        "Ctrl+Z",
        "Bring back the paint a hand wiped away",
        LiveAct::BringPaintBack,
    ),
    row(
        "Ctrl+S",
        "Save the show to its file, nothing asked",
        LiveAct::Save,
    ),
    row(
        "Ctrl+Shift+M",
        "Open or close Wall Sim, the simulated wall",
        LiveAct::WallSim,
    ),
    row("? / F1", "This list", LiveAct::Keys),
    row("Escape twice", "Leave show mode", LiveAct::Leave),
];

/// What is said under the table.
pub(crate) const NOTES: &[&str] = &[
    "While this list or a question is open, only Blackout and GO act on the show.",
    "While a built-in game runs, the arrows, W, A, S, D, Space and Enter play it, and E and Ctrl+Z do nothing.",
    "With a projector window in front, only Blackout, GO, Escape and a game's keys act; with the Practice wall's own window in front, only Blackout.",
];
