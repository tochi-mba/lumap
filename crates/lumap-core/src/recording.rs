//! What a message asks of the recording of the show through the camera, and whether it could
//! start one. The camera films the room and the people in it, so a recording starts only from a
//! person; every door a program can use asks [`starts_a_recording`], here, and nothing else.
//! Stopping one is never refused.

use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::rules::{Rule, RuleAction};

/// What a controller, a key or a button asks of the recorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Start recording, if it is not.
    Start,
    /// Stop recording, if it is.
    Stop,
    /// Whichever applies.
    Toggle,
}

/// Why a program may not start a recording, after the address it sent.
pub const NEEDS_A_PERSON: &str = "is refused: only a person can start a recording, on this \
                                  computer or on the phone remote. Send /record/stop to stop one";

/// What a rule that asked for a recording says it did, in its live trace.
pub const RULE_DID_NOT_START: &str =
    "it did not start a recording: a recording starts only from a person";

/// Why a button on the wall starts no recording: a hand sign, a link and a shortcut's address
/// press it too, and nothing says which of them did.
pub const BUTTON_DOES_NOT_START: &str = "A button on the wall cannot start a recording: only a \
     person can, with Record now or R on this computer, or a phone that joined";

/// What `/record/<verb>` with `value` asks of the recorder; `None` when it asks for nothing. A
/// button that sends 1 when pressed and 0 when let go would start and at once stop a recording,
/// so the three commands ignore a zero.
#[must_use]
pub fn asked(verb: &str, value: &ParamValue) -> Option<Ask> {
    let on = value.as_bool().unwrap_or(true);
    match verb {
        "active" => Some(if on { Ask::Start } else { Ask::Stop }),
        "start" if on => Some(Ask::Start),
        "stop" if on => Some(Ask::Stop),
        "toggle" if on => Some(Ask::Toggle),
        _ => None,
    }
}

/// What `patch` asks of the recorder, when it is for the recorder.
fn asked_by(patch: &ParamPatch) -> Option<Ask> {
    match patch.address.segments() {
        [first, verb] if first == "record" => asked(verb, &patch.value),
        _ => None,
    }
}

/// Whether `patch` could start a recording through the camera: it asks the recorder for
/// anything but a stop. A toggle counts whether or not one is running, so nothing here depends
/// on what the recorder is doing at that moment.
#[must_use]
pub fn starts_a_recording(patch: &ParamPatch) -> bool {
    asked_by(patch).is_some_and(|ask| ask != Ask::Stop)
}

/// [`starts_a_recording`], for an address not read yet. One that cannot be read starts nothing.
#[must_use]
pub fn setting_starts_a_recording(address: &str, value: &ParamValue) -> bool {
    ParamAddress::parse(address).is_ok_and(|address| {
        starts_a_recording(&ParamPatch {
            address,
            value: value.clone(),
        })
    })
}

/// Whether `patch` stops a recording and can do nothing else.
#[must_use]
pub fn ends_a_recording(patch: &ParamPatch) -> bool {
    asked_by(patch) == Some(Ask::Stop)
}

/// Whether `rule` has an action that would start a recording. lumap keeps it and never runs it.
#[must_use]
pub fn rule_asks_for_one(rule: &Rule) -> bool {
    rule.actions.iter().any(|action| {
        matches!(action, RuleAction::Param { address, value }
            if setting_starts_a_recording(address, value))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::rules::RuleTrigger;

    /// The address, the value, whether it could start a recording and whether it ends one.
    fn table() -> Vec<(&'static str, ParamValue, bool, bool)> {
        let text = |t: &str| ParamValue::Text(t.into());
        let (on, off) = (ParamValue::Bool(true), ParamValue::Number(0.0));
        vec![
            ("/record/start", on.clone(), true, false),
            ("/record/start", text("now"), true, false),
            ("/record/start", off.clone(), false, false),
            ("/record/toggle", on.clone(), true, false),
            ("/record/toggle", off.clone(), false, false),
            ("/record/active", on.clone(), true, false),
            ("/record/active", text("off"), false, true),
            ("/record/active", off.clone(), false, true),
            ("/record/stop", on.clone(), false, true),
            ("/record/stop", off, false, false),
            ("/record/other", on.clone(), false, false),
            ("/record/start/now", on.clone(), false, false),
            ("/show/master", on, false, false),
        ]
    }

    #[test]
    fn only_a_start_a_toggle_and_active_on_could_start_a_recording() {
        for (address, value, starts, ends) in table() {
            let patch = ParamPatch {
                address: ParamAddress::parse(address).unwrap(),
                value: value.clone(),
            };
            assert_eq!(starts_a_recording(&patch), starts, "{address} {value:?}");
            assert_eq!(ends_a_recording(&patch), ends, "{address} {value:?}");
            assert_eq!(
                setting_starts_a_recording(address, &value),
                starts,
                "{address} {value:?}"
            );
        }
        assert!(!setting_starts_a_recording(
            "record/start",
            &ParamValue::Bool(true)
        ));
    }

    #[test]
    fn a_rule_asks_for_a_recording_when_any_action_would_start_one() {
        for (address, value, starts, _) in table() {
            let rule = Rule {
                id: "film".into(),
                name: "Film".into(),
                enabled: true,
                trigger: RuleTrigger::WifiLost,
                conditions: Vec::new(),
                run_during_show: false,
                actions: vec![
                    RuleAction::Blackout { on: false },
                    RuleAction::Param {
                        address: address.into(),
                        value: value.clone(),
                    },
                ],
                cooldown_seconds: 0.0,
            };
            assert_eq!(rule_asks_for_one(&rule), starts, "{address} {value:?}");
        }
    }
}
