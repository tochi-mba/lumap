//! Pure state-machine safety rules for single-display first light, keeping scans on Back,
//! specific failure messages, camera ordering, wake timeouts, and practice-path exit prompts.
//!
//! Designed so a first-time user can run lumap when the projector is the only display without
//! getting stuck on an unreadable full screen, never loses a finished scan when pressing Back,
//! and never sees an empty or unrelated failure line.

/// Seconds before an unconfirmed single-display projector test reverts automatically.
pub const SINGLE_DISPLAY_REVERT_SECS: f64 = 10.0;

/// Seconds to wait while a camera wakes up before reporting timeout.
pub const CAMERA_WAKE_TIMEOUT_SECS: f64 = 20.0;

/// First-choice button when only one display is attached.
pub const THIS_SCREEN_IS_PROJECTOR: &str = "This screen is my projector";

/// Second-choice button when only one display is attached.
pub const TRY_PRACTICE_WALL: &str = "Try it on the practice wall";

/// Full-screen prompt shown during the 10-second single-display keep-or-revert check.
pub const SINGLE_DISPLAY_CONFIRM_PROMPT: &str = "Do you see this on your wall? Keep / Go back";

/// Button shown on Look after pressing Back from Pick when a scan is already kept.
pub const USE_SAVED_SCAN_LABEL: &str = "Use the scan I have";

/// Button shown beside [`USE_SAVED_SCAN_LABEL`] to start a fresh scan.
pub const SCAN_AGAIN_LABEL: &str = "Scan again";

/// Fallback reason when a scan fails with no details (never empty or unrelated).
pub const EMPTY_FAILURE_FALLBACK: &str = "It stopped before it was done.";

/// Bright-room failure title.
pub const BRIGHT_ROOM_TITLE: &str = "The room is too bright for the camera";

/// Bright-room failure next step.
pub const BRIGHT_ROOM_NEXT_STEP: &str =
    "Close the curtains or switch off a lamp, then press Look again.";

/// Camera wake-up timeout title.
pub const CAMERA_WAKE_TIMEOUT_TITLE: &str = "The camera did not answer";

/// First action after a camera wake timeout.
pub const TRY_AGAIN_LABEL: &str = "Try again";

/// Second action after a camera wake timeout.
pub const PICK_ANOTHER_CAMERA_LABEL: &str = "Pick another camera";

/// Label attached to a laptop's built-in lid camera (always ordered last).
pub const LID_CAMERA_LABEL: &str = "This laptop's camera (it faces you, not the wall)";

/// Confirmation prompt shown when pressing Escape once on the practice path.
pub const PRACTICE_LEAVE_PROMPT: &str = "Leave the set-up? You can come back from the start page.";

/// Button confirming leaving first light.
pub const LEAVE_LABEL: &str = "Leave";

/// Button staying in first light.
pub const STAY_LABEL: &str = "Stay";

/// Help guide path opened in the browser (QR code is reserved for the phone camera only).
pub const HELP_GUIDE_PATH: &str = "docs/get-started/first-light.md";

/// State of the 10-second keep-or-revert check when the projector is the only display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SingleDisplayPhase {
    /// Showing the two choices: [`THIS_SCREEN_IS_PROJECTOR`] and [`TRY_PRACTICE_WALL`].
    Choosing,
    /// Full-screen projector preview waiting for Keep, Go back, Esc, or 10 s timeout.
    Confirming {
        /// Monotonic time (seconds) when preview began.
        started_at_secs: f64,
    },
    /// User pressed Keep; this single screen is accepted as the projector.
    Confirmed,
    /// User chose the practice wall.
    PracticeWall,
}

/// Outcome from advancing or answering [`SingleDisplayGuard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingleDisplayOutcome {
    /// Still showing the choice buttons.
    ShowingChoices,
    /// Preview is active on screen with keep-or-revert controls.
    Previewing,
    /// User confirmed this screen as the projector.
    ConfirmedProjector,
    /// Reverted back to the choice screen (via Go back, Esc, or 10 s timeout).
    Reverted,
    /// Switched to the practice wall.
    EnteredPractice,
}

/// Keep-or-revert guard preventing single-display mode from trapping a user on a full screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SingleDisplayGuard {
    phase: SingleDisplayPhase,
}

impl Default for SingleDisplayGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl SingleDisplayGuard {
    /// Creates a guard at the initial two-choice screen.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: SingleDisplayPhase::Choosing,
        }
    }

    /// Returns the current phase.
    #[must_use]
    pub const fn phase(&self) -> SingleDisplayPhase {
        self.phase
    }

    /// Starts the 10-second full-screen preview after pressing [`THIS_SCREEN_IS_PROJECTOR`].
    pub fn choose_this_screen(&mut self, now_secs: f64) -> SingleDisplayOutcome {
        if !now_secs.is_finite() {
            return SingleDisplayOutcome::ShowingChoices;
        }
        self.phase = SingleDisplayPhase::Confirming {
            started_at_secs: now_secs,
        };
        SingleDisplayOutcome::Previewing
    }

    /// Selects the practice wall immediately.
    pub fn choose_practice_wall(&mut self) -> SingleDisplayOutcome {
        self.phase = SingleDisplayPhase::PracticeWall;
        SingleDisplayOutcome::EnteredPractice
    }

    /// Confirms this screen as the projector when pressed within the 10-second window.
    pub fn press_keep(&mut self, now_secs: f64) -> SingleDisplayOutcome {
        let SingleDisplayPhase::Confirming { started_at_secs } = self.phase else {
            return SingleDisplayOutcome::ShowingChoices;
        };
        if !now_secs.is_finite() || now_secs < started_at_secs {
            self.phase = SingleDisplayPhase::Choosing;
            return SingleDisplayOutcome::Reverted;
        }
        if now_secs - started_at_secs >= SINGLE_DISPLAY_REVERT_SECS {
            self.phase = SingleDisplayPhase::Choosing;
            return SingleDisplayOutcome::Reverted;
        }
        self.phase = SingleDisplayPhase::Confirmed;
        SingleDisplayOutcome::ConfirmedProjector
    }

    /// Cancels preview immediately on **Go back** or `Esc`.
    pub fn cancel(&mut self) -> SingleDisplayOutcome {
        if matches!(self.phase, SingleDisplayPhase::Confirming { .. }) {
            self.phase = SingleDisplayPhase::Choosing;
            SingleDisplayOutcome::Reverted
        } else {
            SingleDisplayOutcome::ShowingChoices
        }
    }

    /// Advances the 10-second revert timer; automatically returns to choices at or after 10 s.
    pub fn tick(&mut self, now_secs: f64) -> SingleDisplayOutcome {
        match self.phase {
            SingleDisplayPhase::Choosing => SingleDisplayOutcome::ShowingChoices,
            SingleDisplayPhase::Confirmed => SingleDisplayOutcome::ConfirmedProjector,
            SingleDisplayPhase::PracticeWall => SingleDisplayOutcome::EnteredPractice,
            SingleDisplayPhase::Confirming { started_at_secs } => {
                if !now_secs.is_finite()
                    || now_secs < started_at_secs
                    || now_secs - started_at_secs >= SINGLE_DISPLAY_REVERT_SECS
                {
                    self.phase = SingleDisplayPhase::Choosing;
                    SingleDisplayOutcome::Reverted
                } else {
                    SingleDisplayOutcome::Previewing
                }
            }
        }
    }

    /// Whole seconds remaining before automatic revert while confirming.
    #[must_use]
    pub fn seconds_left(&self, now_secs: f64) -> Option<u32> {
        let SingleDisplayPhase::Confirming { started_at_secs } = self.phase else {
            return None;
        };
        if !now_secs.is_finite() || now_secs < started_at_secs {
            return Some(0);
        }
        let left = (SINGLE_DISPLAY_REVERT_SECS - (now_secs - started_at_secs)).max(0.0);
        Some(left.ceil() as u32)
    }
}

/// First-light step subset relevant to preserving a finished scan across Back / Esc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScanStep {
    /// On the Look page (camera choice and scan trigger).
    Look,
    /// On the Pick page (choosing a look using the finished scan).
    Pick,
}

/// Preserves a completed scan when returning from Pick to Look via Back or Escape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedScanState {
    /// Active step (`Look` or `Pick`).
    pub step: ScanStep,
    /// Retained scan identifier, if a scan has finished.
    pub saved_scan_id: Option<String>,
}

impl Default for SavedScanState {
    fn default() -> Self {
        Self::new()
    }
}

impl SavedScanState {
    /// Starts on Look with no saved scan yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            step: ScanStep::Look,
            saved_scan_id: None,
        }
    }

    /// Records a finished scan and moves to Pick.
    pub fn finish_scan(&mut self, scan_id: impl Into<String>) {
        self.saved_scan_id = Some(scan_id.into());
        self.step = ScanStep::Pick;
    }

    /// Moves from Pick back to Look **keeping** the finished scan intact.
    pub fn go_back(&mut self) {
        if self.step == ScanStep::Pick {
            self.step = ScanStep::Look;
        }
    }

    /// True when Look should offer [`USE_SAVED_SCAN_LABEL`] beside [`SCAN_AGAIN_LABEL`].
    #[must_use]
    pub const fn can_reuse_scan(&self) -> bool {
        matches!(self.step, ScanStep::Look) && self.saved_scan_id.is_some()
    }

    /// Returns straight to Pick using the saved scan without running another scan.
    pub fn use_saved_scan(&mut self) -> bool {
        if self.can_reuse_scan() {
            self.step = ScanStep::Pick;
            true
        } else {
            false
        }
    }

    /// Clears the saved scan only when the person explicitly asks to scan again.
    pub fn start_rescan(&mut self) {
        self.saved_scan_id = None;
        self.step = ScanStep::Look;
    }
}

/// Specific first-light failure copy: always a clear title and one next step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureCopy {
    /// Short plain-English title.
    pub title: &'static str,
    /// One concrete next step (never empty or unrelated).
    pub next_step: String,
    /// Primary button label.
    pub primary_action: &'static str,
    /// Optional secondary button label.
    pub secondary_action: Option<&'static str>,
}

/// Failure cases surfaced in first light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirstLightFailure {
    /// Room is too bright for structured-light scanning.
    BrightRoom,
    /// Scan stopped early or failed with an optional raw reason.
    ScanFailed {
        /// Optional failure reason from the scanner (empty falls back safely).
        reason: Option<String>,
    },
    /// Camera stayed in wake-up past [`CAMERA_WAKE_TIMEOUT_SECS`].
    CameraWakeTimeout,
}

/// Formats a guaranteed non-empty, plain-English title and next step for `failure`.
#[must_use]
pub fn failure_copy(failure: &FirstLightFailure) -> FailureCopy {
    match failure {
        FirstLightFailure::BrightRoom => FailureCopy {
            title: BRIGHT_ROOM_TITLE,
            next_step: BRIGHT_ROOM_NEXT_STEP.to_string(),
            primary_action: "Look again",
            secondary_action: None,
        },
        FirstLightFailure::ScanFailed { reason } => {
            let clean = reason
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(EMPTY_FAILURE_FALLBACK);
            FailureCopy {
                title: "The scan could not finish",
                next_step: format!("{clean} Check that the camera sees the wall, then try again."),
                primary_action: SCAN_AGAIN_LABEL,
                secondary_action: Some(TRY_PRACTICE_WALL),
            }
        }
        FirstLightFailure::CameraWakeTimeout => FailureCopy {
            title: CAMERA_WAKE_TIMEOUT_TITLE,
            next_step: "Make sure the camera is plugged in and not used by another app."
                .to_string(),
            primary_action: TRY_AGAIN_LABEL,
            secondary_action: Some(PICK_ANOTHER_CAMERA_LABEL),
        },
    }
}

/// Tracks the 20-second wake-up deadline while a camera opens.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraWakeTimer {
    started_at_secs: Option<f64>,
}

impl CameraWakeTimer {
    /// Creates an idle timer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            started_at_secs: None,
        }
    }

    /// Starts or resets timing when waking a camera at `now_secs`.
    pub fn start(&mut self, now_secs: f64) {
        self.started_at_secs = now_secs.is_finite().then_some(now_secs);
    }

    /// Clears the timer once the camera answers or the user cancels.
    pub fn stop(&mut self) {
        self.started_at_secs = None;
    }

    /// True once waiting has lasted at least [`CAMERA_WAKE_TIMEOUT_SECS`].
    #[must_use]
    pub fn timed_out(&self, now_secs: f64) -> bool {
        let Some(start) = self.started_at_secs else {
            return false;
        };
        now_secs.is_finite()
            && start.is_finite()
            && now_secs >= start
            && now_secs - start >= CAMERA_WAKE_TIMEOUT_SECS
    }
}

/// Minimal camera entry for ordering wall-facing cameras before the laptop lid camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraChoice {
    /// Stable camera identifier.
    pub id: String,
    /// Display name shown in the picker.
    pub name: String,
    /// True when this is the laptop's built-in screen-facing lid camera.
    pub is_laptop_lid: bool,
}

impl CameraChoice {
    /// User-facing label, marking built-in lid cameras clearly.
    #[must_use]
    pub fn display_label(&self) -> String {
        if self.is_laptop_lid {
            LID_CAMERA_LABEL.to_string()
        } else {
            self.name.clone()
        }
    }
}

/// Orders cameras with external/wall-facing cameras first and laptop lid cameras last.
#[must_use]
pub fn order_cameras(cameras: &[CameraChoice]) -> Vec<CameraChoice> {
    let mut external = Vec::with_capacity(cameras.len());
    let mut lid = Vec::new();
    for cam in cameras {
        if cam.is_laptop_lid {
            lid.push(cam.clone());
        } else {
            external.push(cam.clone());
        }
    }
    external.extend(lid);
    external
}

/// True when warm alignment light may safely be shown on this target display.
///
/// Never lands on the laptop screen unless single-display projector mode was explicitly confirmed.
#[must_use]
pub const fn may_emit_warm_light(
    target_is_laptop_screen: bool,
    single_display_confirmed: bool,
) -> bool {
    !target_is_laptop_screen || single_display_confirmed
}

/// Guards the practice path so one Escape press asks instead of leaving immediately.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PracticeEscapeGuard {
    asking: bool,
}

/// Outcome of handling Escape, Stay, or Leave on the practice path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PracticeEscapeOutcome {
    /// Remain in first light with no prompt.
    Staying,
    /// Show [`PRACTICE_LEAVE_PROMPT`] with [`LEAVE_LABEL`] and [`STAY_LABEL`].
    AskLeave,
    /// Exit first light back to the start page.
    Left,
}

impl PracticeEscapeGuard {
    /// Creates an idle guard.
    #[must_use]
    pub const fn new() -> Self {
        Self { asking: false }
    }

    /// True while the leave confirmation prompt is visible.
    #[must_use]
    pub const fn is_asking(&self) -> bool {
        self.asking
    }

    /// Handles pressing Escape: first press opens the prompt instead of leaving.
    pub fn press_escape(&mut self) -> PracticeEscapeOutcome {
        self.asking = true;
        PracticeEscapeOutcome::AskLeave
    }

    /// Dismisses the prompt and stays on the practice path.
    pub fn press_stay(&mut self) -> PracticeEscapeOutcome {
        self.asking = false;
        PracticeEscapeOutcome::Staying
    }

    /// Leaves first light once the prompt is confirmed.
    pub fn press_leave(&mut self) -> PracticeEscapeOutcome {
        if self.asking {
            self.asking = false;
            PracticeEscapeOutcome::Left
        } else {
            self.asking = true;
            PracticeEscapeOutcome::AskLeave
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_display_keep_and_ten_second_auto_revert() {
        let mut g = SingleDisplayGuard::new();
        assert_eq!(g.choose_this_screen(10.0), SingleDisplayOutcome::Previewing);
        assert_eq!(g.seconds_left(14.2), Some(6));
        assert_eq!(g.press_keep(19.0), SingleDisplayOutcome::ConfirmedProjector);

        let mut g2 = SingleDisplayGuard::new();
        assert_eq!(
            g2.choose_this_screen(10.0),
            SingleDisplayOutcome::Previewing
        );
        assert_eq!(g2.tick(19.9), SingleDisplayOutcome::Previewing);
        assert_eq!(g2.tick(20.0), SingleDisplayOutcome::Reverted);
        assert_eq!(g2.phase(), SingleDisplayPhase::Choosing);

        let mut g3 = SingleDisplayGuard::new();
        assert_eq!(g3.choose_this_screen(1.0), SingleDisplayOutcome::Previewing);
        assert_eq!(g3.cancel(), SingleDisplayOutcome::Reverted);
    }

    #[test]
    fn back_from_pick_keeps_scan_and_offers_reuse() {
        let mut state = SavedScanState::new();
        state.finish_scan("scan-42");
        assert_eq!(state.step, ScanStep::Pick);

        state.go_back();
        assert_eq!(state.step, ScanStep::Look);
        assert!(state.can_reuse_scan());
        assert_eq!(state.saved_scan_id.as_deref(), Some("scan-42"));

        assert!(state.use_saved_scan());
        assert_eq!(state.step, ScanStep::Pick);

        state.start_rescan();
        assert!(!state.can_reuse_scan());
    }

    #[test]
    fn failure_copy_never_empty_and_bright_room_matches_exact_words() {
        let bright = failure_copy(&FirstLightFailure::BrightRoom);
        assert_eq!(bright.title, "The room is too bright for the camera");
        assert_eq!(
            bright.next_step,
            "Close the curtains or switch off a lamp, then press Look again."
        );

        let blank = failure_copy(&FirstLightFailure::ScanFailed {
            reason: Some("   ".into()),
        });
        assert!(blank.next_step.contains("It stopped before it was done."));

        let timeout = failure_copy(&FirstLightFailure::CameraWakeTimeout);
        assert_eq!(timeout.title, "The camera did not answer");
        assert_eq!(timeout.primary_action, "Try again");
        assert_eq!(timeout.secondary_action, Some("Pick another camera"));
    }

    #[test]
    fn wake_timeout_triggers_at_twenty_seconds() {
        let mut timer = CameraWakeTimer::new();
        timer.start(5.0);
        assert!(!timer.timed_out(24.9));
        assert!(timer.timed_out(25.0));
        timer.stop();
        assert!(!timer.timed_out(99.0));
    }

    #[test]
    fn lid_camera_last_warm_light_guard_and_practice_escape() {
        let cams = vec![
            CameraChoice {
                id: "lid".into(),
                name: "Integrated Camera".into(),
                is_laptop_lid: true,
            },
            CameraChoice {
                id: "usb".into(),
                name: "USB Wall Camera".into(),
                is_laptop_lid: false,
            },
        ];
        let ordered = order_cameras(&cams);
        assert_eq!(ordered[0].id, "usb");
        assert_eq!(ordered[1].id, "lid");
        assert_eq!(
            ordered[1].display_label(),
            "This laptop's camera (it faces you, not the wall)"
        );

        assert!(!may_emit_warm_light(true, false));
        assert!(may_emit_warm_light(true, true));
        assert!(may_emit_warm_light(false, false));

        let mut esc = PracticeEscapeGuard::new();
        assert_eq!(esc.press_escape(), PracticeEscapeOutcome::AskLeave);
        assert_eq!(esc.press_stay(), PracticeEscapeOutcome::Staying);
        assert_eq!(esc.press_escape(), PracticeEscapeOutcome::AskLeave);
        assert_eq!(esc.press_leave(), PracticeEscapeOutcome::Left);
    }
}
