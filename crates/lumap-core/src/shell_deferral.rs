//! Honest outcomes for command-bus steps that require the desktop shell
//! (`deferred-to-shell-steps-say-so`).
//!
//! Ensures the six commands historically marked `"deferred-to-shell"` (`ToggleProjectors`,
//! `Save`, `RescanDisplays`, `ScanAll`, `AlignCheck`, `ApplyRoomEffect`) never pretend to have
//! succeeded when nothing ran:
//! - During a live show, window/display/scan commands refuse with `"Not during a show"`.
//! - When no shell handler ran the command, answers `ok: false` with a plain next step (never
//!   the internal string `"deferred-to-shell"`).
//! - The Co-Pilot card only ticks a step as done when it actually ran.

/// Internal sentinel string that must never reach a user or tool reply.
pub const FORBIDDEN_SENTINEL: &str = "deferred-to-shell";

/// Refusal message during a live show for display, window, or scan steps.
pub const NOT_DURING_SHOW: &str = "Not during a show.";

/// The six commands that historically returned `"deferred-to-shell"` on the headless bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShellCommand {
    /// Open or close projector windows (`F10` / output pill).
    ToggleProjectors,
    /// Save the open show file (`Ctrl+S`).
    Save,
    /// Refresh connected displays list.
    RescanDisplays,
    /// Run a structured-light room scan.
    ScanAll,
    /// Run camera/projector alignment check.
    AlignCheck,
    /// Apply a room effect from the shell.
    ApplyRoomEffect,
}

impl ShellCommand {
    /// All six shell-backed commands.
    pub const ALL: [Self; 6] = [
        Self::ToggleProjectors,
        Self::Save,
        Self::RescanDisplays,
        Self::ScanAll,
        Self::AlignCheck,
        Self::ApplyRoomEffect,
    ];

    /// True when this command must be refused while a live show is running.
    #[must_use]
    pub const fn blocked_during_live_show(self) -> bool {
        matches!(
            self,
            Self::ToggleProjectors | Self::RescanDisplays | Self::ScanAll | Self::AlignCheck
        )
    }

    /// Plain-English refusal with a concrete next step when the shell cannot run this command.
    #[must_use]
    pub const fn cannot_run_message(self) -> &'static str {
        match self {
            Self::Save => "I cannot save from here. Press Ctrl+S.",
            Self::ToggleProjectors => {
                "I cannot open the projector windows from here. Press F10 or use the output pill."
            }
            Self::RescanDisplays => {
                "I cannot check displays from here. Open Rig and press Refresh displays."
            }
            Self::ScanAll => {
                "I cannot start a room scan from here. Open Rig and press Scan the room."
            }
            Self::AlignCheck => {
                "I cannot start the alignment check from here. Open Rig and run Check alignment."
            }
            Self::ApplyRoomEffect => {
                "I cannot apply that room effect from here. Pick it from Library under Room FX."
            }
        }
    }
}

/// Truthful execution state shown on the Co-Pilot card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepStatus {
    /// The shell actually executed the command and confirmed completion.
    Ran,
    /// Handed off to the shell; awaiting execution (never shown as done yet).
    WaitingForShell,
    /// Not executed (`ok = false`) with a plain explanation and next step.
    Refused(String),
}

impl StepStatus {
    /// True only when the step genuinely ran and may show a completion tick.
    #[must_use]
    pub const fn ticked_done(&self) -> bool {
        matches!(self, Self::Ran)
    }
}

/// Honest reply returned by the command bus for a [`ShellCommand`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusStepReply {
    /// `true` only when the action genuinely ran.
    pub ok: bool,
    /// User-safe sentence (never contains [`FORBIDDEN_SENTINEL`]).
    pub message: String,
    /// Card display state.
    pub status: StepStatus,
}

/// Computes the honest bus reply for `cmd` given whether a shell handler is attached, whether it
/// actually completed, and whether a live show is running.
#[must_use]
pub fn resolve_shell_command(
    cmd: ShellCommand,
    live_show_running: bool,
    shell_attached: bool,
    shell_executed: bool,
) -> BusStepReply {
    if live_show_running && cmd.blocked_during_live_show() {
        return BusStepReply {
            ok: false,
            message: NOT_DURING_SHOW.to_owned(),
            status: StepStatus::Refused(NOT_DURING_SHOW.to_owned()),
        };
    }
    if shell_executed {
        return BusStepReply {
            ok: true,
            message: "Done.".to_owned(),
            status: StepStatus::Ran,
        };
    }
    if shell_attached {
        return BusStepReply {
            ok: false,
            message: "Waiting for lumap to finish this step.".to_owned(),
            status: StepStatus::WaitingForShell,
        };
    }
    let msg = cmd.cannot_run_message().to_owned();
    BusStepReply {
        ok: false,
        message: msg.clone(),
        status: StepStatus::Refused(msg),
    }
}

/// Guards any bus reply so the legacy `"deferred-to-shell"` sentinel never reports success.
#[must_use]
pub fn sanitize_bus_reply(cmd: Option<ShellCommand>, ok: bool, message: &str) -> BusStepReply {
    if message.contains(FORBIDDEN_SENTINEL) {
        let fallback = cmd.map_or(
            "I cannot run that from here. Use the editor button or shortcut instead.",
            ShellCommand::cannot_run_message,
        );
        return BusStepReply {
            ok: false,
            message: fallback.to_owned(),
            status: StepStatus::Refused(fallback.to_owned()),
        };
    }
    let trimmed = message.trim();
    BusStepReply {
        ok,
        message: trimmed.to_owned(),
        status: if ok {
            StepStatus::Ran
        } else {
            StepStatus::Refused(trimmed.to_owned())
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_of_the_six_commands_report_success_or_deferred_sentinel_without_running() {
        for cmd in ShellCommand::ALL {
            let reply = resolve_shell_command(cmd, false, false, false);
            assert!(!reply.ok, "{cmd:?} lied about succeeding");
            assert!(!reply.status.ticked_done());
            assert!(!reply.message.contains(FORBIDDEN_SENTINEL));
            assert!(!reply.message.is_empty());
        }
    }

    #[test]
    fn live_show_blocks_window_display_and_scan_commands_with_plain_words() {
        for cmd in [
            ShellCommand::ToggleProjectors,
            ShellCommand::RescanDisplays,
            ShellCommand::ScanAll,
            ShellCommand::AlignCheck,
        ] {
            let reply = resolve_shell_command(cmd, true, true, false);
            assert!(!reply.ok);
            assert_eq!(reply.message, NOT_DURING_SHOW);
            assert!(!reply.status.ticked_done());
        }
        // Save is still allowed to execute during a show when the shell runs it.
        let saved = resolve_shell_command(ShellCommand::Save, true, true, true);
        assert!(saved.ok);
        assert!(saved.status.ticked_done());
    }

    #[test]
    fn waiting_for_shell_is_not_ticked_and_legacy_sentinel_is_scrubbed() {
        let wait = resolve_shell_command(ShellCommand::Save, false, true, false);
        assert!(!wait.ok);
        assert_eq!(wait.status, StepStatus::WaitingForShell);
        assert!(!wait.status.ticked_done());

        let scrubbed = sanitize_bus_reply(Some(ShellCommand::Save), true, "deferred-to-shell");
        assert!(!scrubbed.ok);
        assert!(!scrubbed.message.contains(FORBIDDEN_SENTINEL));
        assert_eq!(scrubbed.message, "I cannot save from here. Press Ctrl+S.");
    }
}
