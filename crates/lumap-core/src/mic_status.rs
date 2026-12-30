//! Pure-Rust microphone-mute honesty and still-listening status reporting.
//!
//! Ensures the UI never displays `"Microphone is muted."` while a terminated voice helper may
//! still hold the microphone open:
//! - Within [`CLOSING_GRACE_MS`] (500 ms) of muting, a normal fast close stays quiet so the card
//!   never flickers.
//! - Between [`CLOSING_GRACE_MS`] and [`LINGER_TIMEOUT_MS`] (20 s), the report shows
//!   [`CLOSING_MIC_MESSAGE`] in place of muted.
//! - Past [`LINGER_TIMEOUT_MS`], the report escalates to [`LINGERING_HELPER_MESSAGE`].
//! - If another listener remains active, it is named explicitly.
//! - Shell or batch wrapper commands trigger [`WRAPPER_WARNING_MESSAGE`].

/// Grace period (ms) before showing `"Closing the microphone..."` so fast closes never flicker.
pub const CLOSING_GRACE_MS: u64 = 500;
/// Timeout (ms) matching the 20 s silent bound after which an ended helper is considered lingering.
pub const LINGER_TIMEOUT_MS: u64 = 20_000;

/// Status shown when every microphone listener is muted and confirmed stopped.
pub const MUTED_MESSAGE: &str = "Microphone is muted.";
/// Status shown in place of muted while an ended helper is not yet confirmed gone.
pub const CLOSING_MIC_MESSAGE: &str = "Closing the microphone...";
/// Status shown when an ended helper has not exited past [`LINGER_TIMEOUT_MS`].
pub const LINGERING_HELPER_MESSAGE: &str =
    "The microphone helper has not stopped yet. Nothing it hears reaches lumap.";
/// Advice shown when a configured STT command looks like a shell or batch wrapper script.
pub const WRAPPER_WARNING_MESSAGE: &str =
    "This voice command looks like a script wrapper. Use the recogniser program directly so muting stops it completely.";

/// Lifecycle state of one microphone helper process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MicHelperState {
    /// Confirmed stopped; microphone is released.
    Stopped,
    /// Actively listening.
    Listening,
    /// Stop requested, process not yet confirmed exited.
    Closing {
        /// Milliseconds elapsed since stop was requested.
        elapsed_ms: u64,
    },
    /// Stop requested and still alive at or past [`LINGER_TIMEOUT_MS`].
    Lingering {
        /// Milliseconds elapsed since stop was requested.
        elapsed_ms: u64,
    },
}

/// Snapshot of one component that can hold the microphone open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicListener {
    /// Plain-English listener name (for example, `"AI Companion"` or `"Sing to the door"`).
    pub name: String,
    /// True when the user muted this listener.
    pub muted: bool,
    /// Current helper process state.
    pub state: MicHelperState,
    /// True when the configured command appears to be a wrapper script or shell.
    pub command_is_wrapper: bool,
}

/// Overall privacy status across all microphone listeners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MicStatusKind {
    /// Every listener is muted and stopped (or within the fast-close grace period).
    Muted,
    /// At least one listener is actively listening.
    Listening,
    /// At least one ended helper has not exited yet (past [`CLOSING_GRACE_MS`]).
    Closing,
    /// At least one ended helper has lingered at or past [`LINGER_TIMEOUT_MS`].
    Lingering,
}

/// Honest status summary ready for UI cards and screen readers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicStatusReport {
    /// Highest-severity active state.
    pub kind: MicStatusKind,
    /// Plain-English sentence to show in place of a raw mute label.
    pub message: String,
    /// Names of listeners that are still active, closing past grace, or lingering.
    pub still_listening: Vec<String>,
    /// Warning when a configured command looks like a script wrapper.
    pub wrapper_warning: Option<&'static str>,
    /// True when the UI should show a closing or lingering indicator instead of plain muted.
    pub show_closing_indicator: bool,
}

/// Detects whether a command string starts with a shell or batch wrapper rather than a direct
/// recogniser binary.
#[must_use]
pub fn looks_like_wrapper_command(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return false;
    }
    let first = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else if let Some(rest) = trimmed.strip_prefix('\'') {
        rest.split('\'').next().unwrap_or("")
    } else {
        trimmed.split_whitespace().next().unwrap_or("")
    };
    let basename = first
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(first)
        .to_ascii_lowercase();
    if [".cmd", ".bat", ".sh", ".ps1"]
        .iter()
        .any(|ext| basename.ends_with(ext))
    {
        return true;
    }
    matches!(
        basename.as_str(),
        "cmd"
            | "cmd.exe"
            | "sh"
            | "bash"
            | "dash"
            | "zsh"
            | "powershell"
            | "powershell.exe"
            | "pwsh"
            | "pwsh.exe"
    )
}

/// Classifies one helper's lifecycle state from mute status, liveness, and elapsed close time.
#[must_use]
pub const fn classify_helper_state(
    muted: bool,
    helper_alive: bool,
    closing_elapsed_ms: Option<u64>,
) -> MicHelperState {
    if !helper_alive {
        return MicHelperState::Stopped;
    }
    if !muted {
        return MicHelperState::Listening;
    }
    let elapsed_ms = match closing_elapsed_ms {
        Some(ms) => ms,
        None => 0,
    };
    if elapsed_ms >= LINGER_TIMEOUT_MS {
        MicHelperState::Lingering { elapsed_ms }
    } else {
        MicHelperState::Closing { elapsed_ms }
    }
}

/// Formats a list of listener names in plain English (`"A"`, `"A and B"`, `"A, B, and C"`).
#[must_use]
pub fn format_still_listening(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [head @ .., last] => format!("{}, and {last}", head.join(", ")),
    }
}

/// Builds an honest [`MicStatusReport`] across all microphone listeners.
#[must_use]
pub fn report_mic_status(listeners: &[MicListener]) -> MicStatusReport {
    let mut lingering = Vec::new();
    let mut closing = Vec::new();
    let mut active = Vec::new();
    let mut has_wrapper = false;

    for listener in listeners {
        if listener.command_is_wrapper {
            has_wrapper = true;
        }
        match listener.state {
            MicHelperState::Lingering { .. } => lingering.push(listener.name.clone()),
            MicHelperState::Closing { elapsed_ms } if elapsed_ms >= CLOSING_GRACE_MS => {
                closing.push(listener.name.clone());
            }
            MicHelperState::Listening if !listener.muted => active.push(listener.name.clone()),
            MicHelperState::Stopped
            | MicHelperState::Closing { .. }
            | MicHelperState::Listening => {}
        }
    }

    let wrapper_warning = has_wrapper.then_some(WRAPPER_WARNING_MESSAGE);
    if !lingering.is_empty() {
        let mut still = lingering;
        still.extend(closing);
        still.extend(active);
        return MicStatusReport {
            kind: MicStatusKind::Lingering,
            message: LINGERING_HELPER_MESSAGE.to_string(),
            still_listening: still,
            wrapper_warning,
            show_closing_indicator: true,
        };
    }
    if !closing.is_empty() {
        let mut still = closing;
        still.extend(active);
        return MicStatusReport {
            kind: MicStatusKind::Closing,
            message: CLOSING_MIC_MESSAGE.to_string(),
            still_listening: still,
            wrapper_warning,
            show_closing_indicator: true,
        };
    }
    if !active.is_empty() {
        let who = format_still_listening(&active);
        return MicStatusReport {
            kind: MicStatusKind::Listening,
            message: format!("Still listening: {who}."),
            still_listening: active,
            wrapper_warning,
            show_closing_indicator: false,
        };
    }
    MicStatusReport {
        kind: MicStatusKind::Muted,
        message: MUTED_MESSAGE.to_string(),
        still_listening: Vec::new(),
        wrapper_warning,
        show_closing_indicator: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener(name: &str, muted: bool, state: MicHelperState, wrapper: bool) -> MicListener {
        MicListener {
            name: name.to_string(),
            muted,
            state,
            command_is_wrapper: wrapper,
        }
    }

    #[test]
    fn fast_close_within_grace_shows_muted_without_flicker() {
        let state = classify_helper_state(true, true, Some(250));
        assert_eq!(state, MicHelperState::Closing { elapsed_ms: 250 });
        let report = report_mic_status(&[listener("AI Companion", true, state, false)]);
        assert_eq!(report.kind, MicStatusKind::Muted);
        assert_eq!(report.message, MUTED_MESSAGE);
        assert!(!report.show_closing_indicator);
        assert!(report.still_listening.is_empty());
    }

    #[test]
    fn stuck_helper_shows_closing_before_twenty_seconds() {
        let state = classify_helper_state(true, true, Some(1_200));
        assert_eq!(state, MicHelperState::Closing { elapsed_ms: 1_200 });
        let report = report_mic_status(&[listener("AI Companion", true, state, false)]);
        assert_eq!(report.kind, MicStatusKind::Closing);
        assert_eq!(report.message, CLOSING_MIC_MESSAGE);
        assert!(report.show_closing_indicator);
        assert_eq!(report.still_listening, ["AI Companion"]);
        assert_ne!(report.message, MUTED_MESSAGE);
    }

    #[test]
    fn helper_past_twenty_seconds_reports_lingering() {
        let state = classify_helper_state(true, true, Some(LINGER_TIMEOUT_MS));
        assert_eq!(
            state,
            MicHelperState::Lingering {
                elapsed_ms: LINGER_TIMEOUT_MS
            }
        );
        let report = report_mic_status(&[listener("AI Companion", true, state, false)]);
        assert_eq!(report.kind, MicStatusKind::Lingering);
        assert_eq!(report.message, LINGERING_HELPER_MESSAGE);
        assert!(report.show_closing_indicator);
    }

    #[test]
    fn active_second_listener_is_named_even_when_companion_is_muted() {
        let report = report_mic_status(&[
            listener("AI Companion", true, MicHelperState::Stopped, false),
            listener("Sing to the door", false, MicHelperState::Listening, false),
        ]);
        assert_eq!(report.kind, MicStatusKind::Listening);
        assert_eq!(report.message, "Still listening: Sing to the door.");
        assert_eq!(report.still_listening, ["Sing to the door"]);
        assert!(!report.show_closing_indicator);
    }

    #[test]
    fn wrapper_command_detection_flags_scripts_and_shells_only() {
        for wrapped in [
            "run_stt.cmd",
            r#""C:\Tools\voice wrapper.bat" --model small"#,
            "/usr/local/bin/listen.sh",
            "powershell.exe -File ear.ps1",
            "bash -c whisper",
        ] {
            assert!(looks_like_wrapper_command(wrapped), "missed {wrapped}");
        }
        for direct in [
            "",
            r#""C:\Program Files\lumap\lumap-ears.exe" --json"#,
            "/usr/bin/lumap-ears",
            "whisper-cli",
        ] {
            assert!(
                !looks_like_wrapper_command(direct),
                "false positive {direct}"
            );
        }
        let report = report_mic_status(&[listener(
            "AI Companion",
            true,
            MicHelperState::Stopped,
            true,
        )]);
        assert_eq!(report.wrapper_warning, Some(WRAPPER_WARNING_MESSAGE));
    }

    #[test]
    fn all_messages_avoid_em_dashes() {
        for msg in [
            MUTED_MESSAGE,
            CLOSING_MIC_MESSAGE,
            LINGERING_HELPER_MESSAGE,
            WRAPPER_WARNING_MESSAGE,
        ] {
            assert!(!msg.contains('\u{2014}'), "em dash in {msg:?}");
        }
        assert_eq!(
            format_still_listening(&["A".into(), "B".into(), "C".into()]),
            "A, B, and C"
        );
    }
}
