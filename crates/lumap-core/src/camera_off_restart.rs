//! Persistent, fail-closed camera-off state across restarts (`camera-off-stays-off-after-a-restart`).
//!
//! Ensures that pressing **Turn the camera off** holds across restarts and autostart rooms:
//! - Saved in per-computer settings via [`CameraOffState::to_toml`] and loaded via
//!   [`CameraOffState::from_toml_fail_closed`].
//! - If saved settings are unreadable or malformed, fails **closed** (`camera_off = true`) so a
//!   corrupt file can never silently open the camera.
//! - Any actor may turn the camera **off**, while only the owner at lumap
//!   ([`CameraSwitchActor::OwnerAtEditor`]) may turn it back **on**.
//! - Supplies the exact camera-pill and go-live sheet wording so nobody wonders why zones do
//!   nothing while the camera is off.
//!
//! Pure, deterministic, no filesystem I/O, no platform `cfg`.

use serde::{Deserialize, Serialize};

/// Button label turning the camera off.
pub const TURN_OFF_LABEL: &str = "Turn the camera off";

/// Button label turning the camera back on.
pub const TURN_ON_LABEL: &str = "Turn the camera on";

/// Camera pill label when the camera is off.
pub const PILL_OFF_LABEL: &str = "Camera is off";

/// Camera pill label when the camera is permitted to open.
pub const PILL_ON_LABEL: &str = "Camera is on";

/// Hint shown on the go-live sheet while the camera is turned off.
pub const GO_LIVE_OFF_NOTE: &str =
    "The camera is turned off, so camera zones and hands will stay still until you turn it on again.";

/// Notice shown when saved camera settings could not be read and lumap failed closed.
pub const CORRUPT_OFF_NOTE: &str =
    "Camera settings could not be read, so the camera stayed off to be safe.";

/// Who requested a camera power-state change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraSwitchActor {
    /// A real person clicking in lumap's own window.
    OwnerAtEditor,
    /// Room autostart launching with the computer.
    Autostart,
    /// An MCP tool client (program).
    Mcp,
    /// The lab harness or test client (program).
    Lab,
    /// Any other automated script or rule (program).
    Automation,
}

impl CameraSwitchActor {
    /// True only for the owner clicking in lumap's editor window.
    #[must_use]
    pub const fn is_owner(self) -> bool {
        matches!(self, Self::OwnerAtEditor)
    }
}

/// Decision returned before opening any camera handle at startup, restart, or room autostart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraStartDecision {
    /// Camera is allowed to open.
    AllowOpen,
    /// Camera must remain closed until the owner turns it on again.
    KeepClosed {
        /// Label shown on the camera pill.
        pill_label: &'static str,
        /// Explanation shown on the go-live sheet.
        go_live_note: &'static str,
    },
}

/// Persisted per-computer camera-off state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CameraOffState {
    /// When `true`, lumap must never open any camera on startup, restart, or room autostart.
    #[serde(default)]
    pub camera_off: bool,
    /// Runtime-only flag set when settings failed to parse and lumap failed closed.
    #[serde(skip)]
    pub failed_closed_on_read: bool,
}

impl CameraOffState {
    /// Default state for a fresh computer with no prior settings file (camera allowed).
    #[must_use]
    pub const fn allowed() -> Self {
        Self {
            camera_off: false,
            failed_closed_on_read: false,
        }
    }

    /// Explicit camera-off state.
    #[must_use]
    pub const fn off() -> Self {
        Self {
            camera_off: true,
            failed_closed_on_read: false,
        }
    }

    /// Fails closed when saved settings could not be read or parsed.
    #[must_use]
    pub const fn failed_closed() -> Self {
        Self {
            camera_off: true,
            failed_closed_on_read: true,
        }
    }

    /// True while the camera must stay closed.
    #[must_use]
    pub const fn is_off(&self) -> bool {
        self.camera_off
    }

    /// Turns the camera off (allowed for any actor, including emergency/automation stops).
    pub fn turn_off(&mut self, _actor: CameraSwitchActor) {
        self.camera_off = true;
        self.failed_closed_on_read = false;
    }

    /// Turns the camera back on; allowed only for [`CameraSwitchActor::OwnerAtEditor`].
    pub fn turn_on(&mut self, actor: CameraSwitchActor) -> Result<(), &'static str> {
        if !actor.is_owner() {
            return Err("Only the owner at lumap can turn the camera back on.");
        }
        self.camera_off = false;
        self.failed_closed_on_read = false;
        Ok(())
    }

    /// Decides whether startup or room autostart may open a camera right now.
    #[must_use]
    pub const fn start_decision(&self, _autostart_room: bool) -> CameraStartDecision {
        if self.camera_off {
            CameraStartDecision::KeepClosed {
                pill_label: PILL_OFF_LABEL,
                go_live_note: if self.failed_closed_on_read {
                    CORRUPT_OFF_NOTE
                } else {
                    GO_LIVE_OFF_NOTE
                },
            }
        } else {
            CameraStartDecision::AllowOpen
        }
    }

    /// Label shown on the camera pill.
    #[must_use]
    pub const fn pill_label(&self) -> &'static str {
        if self.camera_off {
            PILL_OFF_LABEL
        } else {
            PILL_ON_LABEL
        }
    }

    /// Optional note shown on the go-live sheet when the camera is off.
    #[must_use]
    pub const fn go_live_note(&self) -> Option<&'static str> {
        if !self.camera_off {
            None
        } else if self.failed_closed_on_read {
            Some(CORRUPT_OFF_NOTE)
        } else {
            Some(GO_LIVE_OFF_NOTE)
        }
    }

    /// Serializes this state as TOML for storage in per-computer settings.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    /// Parses saved TOML, failing **closed** (`camera_off = true`) on malformed input.
    #[must_use]
    pub fn from_toml_fail_closed(text: &str) -> Self {
        toml::from_str::<Self>(text).map_or_else(
            |_| Self::failed_closed(),
            |mut s| {
                s.failed_closed_on_read = false;
                s
            },
        )
    }

    /// Resolves an optional settings file read: `None` means fresh install (allowed),
    /// `Some(Ok(text))` parses fail-closed, and `Some(Err(_))` fails closed.
    #[must_use]
    pub fn load_optional(read: Option<Result<&str, &str>>) -> Self {
        match read {
            None => Self::allowed(),
            Some(Ok(text)) => Self::from_toml_fail_closed(text),
            Some(Err(_)) => Self::failed_closed(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_off_survives_restart_and_blocks_autostart() {
        let mut state = CameraOffState::allowed();
        assert_eq!(state.start_decision(false), CameraStartDecision::AllowOpen);
        assert_eq!(state.go_live_note(), None);

        state.turn_off(CameraSwitchActor::OwnerAtEditor);
        let saved = state.to_toml().unwrap_or_else(|e| panic!("{e}"));

        // Fresh process reads the same settings file.
        let reloaded = CameraOffState::from_toml_fail_closed(&saved);
        assert!(reloaded.is_off());
        assert_eq!(reloaded.pill_label(), "Camera is off");
        assert_eq!(reloaded.go_live_note(), Some(GO_LIVE_OFF_NOTE));
        assert_eq!(
            reloaded.start_decision(true),
            CameraStartDecision::KeepClosed {
                pill_label: PILL_OFF_LABEL,
                go_live_note: GO_LIVE_OFF_NOTE,
            }
        );
    }

    #[test]
    fn corrupt_or_unreadable_settings_fail_closed() {
        let bad_toml = CameraOffState::from_toml_fail_closed("camera_off = [not valid");
        assert!(bad_toml.is_off());
        assert!(bad_toml.failed_closed_on_read);
        assert_eq!(bad_toml.go_live_note(), Some(CORRUPT_OFF_NOTE));

        let io_err = CameraOffState::load_optional(Some(Err("permission denied")));
        assert!(io_err.is_off());
        assert!(io_err.failed_closed_on_read);

        let fresh = CameraOffState::load_optional(None);
        assert!(!fresh.is_off());
        assert_eq!(fresh.start_decision(false), CameraStartDecision::AllowOpen);
    }

    #[test]
    fn only_owner_can_turn_camera_back_on_while_any_actor_can_turn_it_off() {
        let mut state = CameraOffState::allowed();
        state.turn_off(CameraSwitchActor::Automation);
        assert!(state.is_off());

        for non_owner in [
            CameraSwitchActor::Autostart,
            CameraSwitchActor::Mcp,
            CameraSwitchActor::Lab,
            CameraSwitchActor::Automation,
        ] {
            assert!(state.turn_on(non_owner).is_err());
            assert!(state.is_off());
        }

        assert!(state.turn_on(CameraSwitchActor::OwnerAtEditor).is_ok());
        assert!(!state.is_off());
        assert_eq!(state.pill_label(), "Camera is on");
        assert_eq!(state.start_decision(false), CameraStartDecision::AllowOpen);
    }
}
