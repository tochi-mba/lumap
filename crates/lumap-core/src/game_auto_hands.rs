//! Automatic hands-following policy and safe fallback state for Game Mode.
//!
//! Ensures turning on Game Mode with *Send what the camera sees to the game (OSC)* ticked is
//! itself enough to follow hands and stream them to Unity, Godot, or `TouchDesigner` without
//! needing *Try your hands*, a hand rule, or a built-in game switched on as well.
//!
//! Rules carried directly from `todo/game-mode-follows-hands-by-itself.md`:
//! - Game Mode + the *Send what the camera sees to the game (OSC)* box is a first-class reason
//!   to follow hands.
//! - Turning Game Mode or that box off stops hand tracking unless another consumer still wants
//!   hands, so the camera's light and CPU work end promptly.
//! - When hands cannot be followed, exposes one plain status line and the matching fix action
//!   (`"Turn the camera on again"` when the camera is off).
//! - Game hands never trigger Blackout or start a recording (`may_trigger_blackout = false`,
//!   `may_trigger_recording = false`).
//!
//! Pure Rust, no I/O, no OSC sockets, no external dependencies.

/// Plain status shown beside the tick box when hands are actively followed.
pub const FOLLOWING_HANDS_MSG: &str = "Following hands";
/// Plain status shown when no feature currently asks for hand tracking.
pub const HANDS_OFF_MSG: &str = "Hands are off";
/// Plain status shown when the camera is turned off.
pub const CAMERA_OFF_MSG: &str = "The camera is off";
/// Plain status shown when no camera is attached.
pub const NO_CAMERA_MSG: &str = "No camera";
/// Plain status shown when the active camera cannot follow hands.
pub const CAMERA_UNSUPPORTED_MSG: &str = "Hands cannot be followed with this camera";
/// Button label offered beside [`CAMERA_OFF_MSG`].
pub const FIX_TURN_CAMERA_ON_LABEL: &str = "Turn the camera on again";
/// Exact label of the existing Game Mode tick box.
pub const STREAM_VISION_LABEL: &str = "Send what the camera sees to the game (OSC)";

/// Every reason lumap may currently want the camera to follow hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct HandsConsumers {
    /// True while Game Mode is switched on.
    pub game_mode_on: bool,
    /// True while *Send what the camera sees to the game (OSC)* is ticked.
    pub stream_vision_ticked: bool,
    /// True while the person has *Try your hands* open.
    pub try_your_hands: bool,
    /// True while at least one active rule reads hands.
    pub hand_rule_active: bool,
    /// True while a built-in arcade game uses hand tracking.
    pub builtin_game_needs_hands: bool,
}

impl HandsConsumers {
    /// True when Game Mode itself asks to follow hands (Game Mode on and OSC vision ticked).
    #[must_use]
    pub const fn game_mode_wants_hands(self) -> bool {
        self.game_mode_on && self.stream_vision_ticked
    }

    /// True when any feature currently needs hand tracking.
    #[must_use]
    pub const fn any_wants_hands(self) -> bool {
        self.game_mode_wants_hands()
            || self.try_your_hands
            || self.hand_rule_active
            || self.builtin_game_needs_hands
    }

    /// True when *Try your hands* is the only reason hands are running.
    #[must_use]
    pub const fn only_trying(self) -> bool {
        self.try_your_hands
            && !self.game_mode_wants_hands()
            && !self.hand_rule_active
            && !self.builtin_game_needs_hands
    }

    /// True when nothing wants hands anymore, so tracking and camera work should stop.
    #[must_use]
    pub const fn should_stop_hands(self) -> bool {
        !self.any_wants_hands()
    }
}

/// Whether the active camera can currently provide frames for hand tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CameraHandsState {
    /// Camera is running and supports hand tracking.
    Ready,
    /// Camera exists but is currently turned off.
    Off,
    /// No camera is connected.
    #[default]
    Missing,
    /// Connected camera cannot be used for hand tracking.
    Unsupported,
}

/// Decision produced by [`evaluate_auto_hands`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct AutoHandsDecision {
    /// True when lumap should actively track hands right now.
    pub follow_hands: bool,
    /// True when tracked hands should be emitted on the Game Mode OSC output.
    pub send_to_game_osc: bool,
    /// True when hand tracking should stop so the camera light and work end.
    pub stop_camera_work: bool,
    /// One plain status sentence for the card.
    pub status_line: &'static str,
    /// Optional button label fixing the blocked state.
    pub fix_action: Option<&'static str>,
    /// Always `false`: game hands must never trigger Blackout.
    pub may_trigger_blackout: bool,
    /// Always `false`: game hands must never start or stop recording (D2).
    pub may_trigger_recording: bool,
}

/// Transition reported by [`AutoHandsTracker::update`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandsTransition {
    /// Running state did not change.
    Unchanged,
    /// Hand tracking just started.
    Started,
    /// Hand tracking just stopped because nothing wants hands (or camera became unavailable).
    Stopped,
    /// Game Mode asked for hands, but the camera is not ready.
    BlockedByCamera,
}

/// Evaluates whether hands should be tracked, sent to Game Mode OSC, or stopped safely.
#[must_use]
pub const fn evaluate_auto_hands(
    consumers: HandsConsumers,
    camera: CameraHandsState,
) -> AutoHandsDecision {
    if !consumers.any_wants_hands() {
        return AutoHandsDecision {
            follow_hands: false,
            send_to_game_osc: false,
            stop_camera_work: true,
            status_line: HANDS_OFF_MSG,
            fix_action: None,
            may_trigger_blackout: false,
            may_trigger_recording: false,
        };
    }

    match camera {
        CameraHandsState::Ready => AutoHandsDecision {
            follow_hands: true,
            send_to_game_osc: consumers.game_mode_wants_hands(),
            stop_camera_work: false,
            status_line: FOLLOWING_HANDS_MSG,
            fix_action: None,
            may_trigger_blackout: false,
            may_trigger_recording: false,
        },
        CameraHandsState::Off => AutoHandsDecision {
            follow_hands: false,
            send_to_game_osc: false,
            stop_camera_work: true,
            status_line: CAMERA_OFF_MSG,
            fix_action: Some(FIX_TURN_CAMERA_ON_LABEL),
            may_trigger_blackout: false,
            may_trigger_recording: false,
        },
        CameraHandsState::Missing => AutoHandsDecision {
            follow_hands: false,
            send_to_game_osc: false,
            stop_camera_work: true,
            status_line: NO_CAMERA_MSG,
            fix_action: None,
            may_trigger_blackout: false,
            may_trigger_recording: false,
        },
        CameraHandsState::Unsupported => AutoHandsDecision {
            follow_hands: false,
            send_to_game_osc: false,
            stop_camera_work: true,
            status_line: CAMERA_UNSUPPORTED_MSG,
            fix_action: None,
            may_trigger_blackout: false,
            may_trigger_recording: false,
        },
    }
}

/// Stateful helper emitting start/stop transitions as Game Mode, tick box, or camera change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutoHandsTracker {
    was_following: bool,
    was_blocked: bool,
}

impl AutoHandsTracker {
    /// Creates an idle tracker.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            was_following: false,
            was_blocked: false,
        }
    }

    /// True while the tracker last saw active hand following.
    #[must_use]
    pub const fn is_following(&self) -> bool {
        self.was_following
    }

    /// Evaluates the latest inputs and reports both the decision and transition edge.
    pub fn update(
        &mut self,
        consumers: HandsConsumers,
        camera: CameraHandsState,
    ) -> (AutoHandsDecision, HandsTransition) {
        let decision = evaluate_auto_hands(consumers, camera);
        let blocked =
            consumers.game_mode_wants_hands() && !matches!(camera, CameraHandsState::Ready);

        let transition = if decision.follow_hands && !self.was_following {
            HandsTransition::Started
        } else if !decision.follow_hands && self.was_following {
            HandsTransition::Stopped
        } else if blocked && !self.was_blocked {
            HandsTransition::BlockedByCamera
        } else {
            HandsTransition::Unchanged
        };

        self.was_following = decision.follow_hands;
        self.was_blocked = blocked;
        (decision, transition)
    }

    /// Convenience check for whether a Game Mode OSC hand message may go out right now.
    #[must_use]
    pub const fn game_osc_allowed(consumers: HandsConsumers, camera: CameraHandsState) -> bool {
        evaluate_auto_hands(consumers, camera).send_to_game_osc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_mode_alone_with_tick_box_follows_and_streams_hands() {
        let consumers = HandsConsumers {
            game_mode_on: true,
            stream_vision_ticked: true,
            ..HandsConsumers::default()
        };
        assert!(consumers.game_mode_wants_hands());
        assert!(!consumers.only_trying());

        let decision = evaluate_auto_hands(consumers, CameraHandsState::Ready);
        assert!(decision.follow_hands);
        assert!(decision.send_to_game_osc);
        assert!(!decision.stop_camera_work);
        assert_eq!(decision.status_line, FOLLOWING_HANDS_MSG);
        assert!(decision.fix_action.is_none());
        assert!(!decision.may_trigger_blackout);
        assert!(!decision.may_trigger_recording);
    }

    #[test]
    fn unticked_box_stops_hands_unless_another_consumer_wants_them() {
        let unticked = HandsConsumers {
            game_mode_on: true,
            stream_vision_ticked: false,
            ..HandsConsumers::default()
        };
        let off = evaluate_auto_hands(unticked, CameraHandsState::Ready);
        assert!(!off.follow_hands);
        assert!(!off.send_to_game_osc);
        assert!(off.stop_camera_work);
        assert_eq!(off.status_line, HANDS_OFF_MSG);

        let with_rule = HandsConsumers {
            hand_rule_active: true,
            ..unticked
        };
        let kept = evaluate_auto_hands(with_rule, CameraHandsState::Ready);
        assert!(kept.follow_hands, "rule keeps hands alive");
        assert!(
            !kept.send_to_game_osc,
            "Game Mode OSC stays silent when unticked"
        );
        assert!(!kept.stop_camera_work);
    }

    #[test]
    fn camera_problems_report_plain_status_and_fix_button() {
        let consumers = HandsConsumers {
            game_mode_on: true,
            stream_vision_ticked: true,
            ..HandsConsumers::default()
        };

        let off = evaluate_auto_hands(consumers, CameraHandsState::Off);
        assert!(!off.follow_hands);
        assert!(!off.send_to_game_osc);
        assert_eq!(off.status_line, CAMERA_OFF_MSG);
        assert_eq!(off.fix_action, Some(FIX_TURN_CAMERA_ON_LABEL));

        let missing = evaluate_auto_hands(consumers, CameraHandsState::Missing);
        assert_eq!(missing.status_line, NO_CAMERA_MSG);
        assert!(missing.fix_action.is_none());

        let bad = evaluate_auto_hands(consumers, CameraHandsState::Unsupported);
        assert_eq!(bad.status_line, CAMERA_UNSUPPORTED_MSG);
        assert!(bad.fix_action.is_none());
    }

    #[test]
    fn tracker_emits_clean_start_stop_and_blocked_transitions() {
        let mut tracker = AutoHandsTracker::new();
        let on = HandsConsumers {
            game_mode_on: true,
            stream_vision_ticked: true,
            ..HandsConsumers::default()
        };

        let (_, t0) = tracker.update(on, CameraHandsState::Off);
        assert_eq!(t0, HandsTransition::BlockedByCamera);
        assert!(!tracker.is_following());

        let (d1, t1) = tracker.update(on, CameraHandsState::Ready);
        assert_eq!(t1, HandsTransition::Started);
        assert!(d1.send_to_game_osc);
        assert!(tracker.is_following());

        let (_, t2) = tracker.update(on, CameraHandsState::Ready);
        assert_eq!(t2, HandsTransition::Unchanged);

        let off = HandsConsumers::default();
        let (d3, t3) = tracker.update(off, CameraHandsState::Ready);
        assert_eq!(t3, HandsTransition::Stopped);
        assert!(d3.stop_camera_work);
        assert!(!tracker.is_following());
    }

    #[test]
    fn only_trying_distinguishes_try_mode_from_game_mode() {
        let try_only = HandsConsumers {
            try_your_hands: true,
            ..HandsConsumers::default()
        };
        assert!(try_only.only_trying());

        let both = HandsConsumers {
            game_mode_on: true,
            stream_vision_ticked: true,
            try_your_hands: true,
            ..HandsConsumers::default()
        };
        assert!(!both.only_trying());
        assert!(AutoHandsTracker::game_osc_allowed(
            both,
            CameraHandsState::Ready
        ));
        assert!(!AutoHandsTracker::game_osc_allowed(
            try_only,
            CameraHandsState::Ready
        ));
    }
}
