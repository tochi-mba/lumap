//! Who may start the recording of the show through the camera, and what a message asks of it. The
//! camera films the room and the people in it, so a recording starts only from a person.
//!
//! [`may_start`] is the one place that decides. Nothing starts the recorder without the
//! [`MayStart`] it gives, and nothing else can make one: a new way to start a recording does not
//! compile until it says who asks ([`Asker`]). Stopping one is never refused.

use crate::command::Actor;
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

/// Who asks. Every way to the recorder has its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    /// The person at this computer: a key or a button.
    Hand,
    /// A phone lumap knows by name: it joined by an invitation or a PIN.
    JoinedPhone,
    /// A button on a MIDI controller, which a hand presses.
    Midi,
    /// A step of the Co-Pilot, which runs only once a person said yes on its card.
    CoPilotApproved,
    /// The lab: it runs only when the person started lumap with it. The one program that may.
    Lab,
    /// A show of a setlist a person set going, with *Record this show* ticked.
    Setlist,
    /// *Every live show*: the film of a show that went live.
    LiveShow {
        /// Whether a person took it live ([`Asker::is_a_person`]).
        by_a_person: bool,
    },
    /// The token of a phone link, with no phone lumap knows: a program may hold it.
    Link,
    /// An OSC message.
    Osc,
    /// A rule, whatever set it off.
    Rule,
    /// A button on the wall: a hand sign, a link and a shortcut's address press it too.
    WallButton,
    /// A zone or a hand sign tied to it with Camera learn.
    CameraLearn,
    /// An outside AI (MCP).
    Mcp,
    /// The companion, whoever asked it.
    Companion,
    /// lumap itself as it starts: with the computer, with `--show`, or again after a crash.
    StartUp,
    /// A way in that did not say who asks. It starts nothing.
    Unsaid,
}

impl From<Actor> for Asker {
    /// Who a command's actor is here. The phone remote does not say in its actor whether the
    /// phone joined, so it counts as a link's until the one who runs it says so.
    fn from(actor: Actor) -> Self {
        match actor {
            Actor::Person | Actor::Palette | Actor::Shortcut => Self::Hand,
            Actor::Midi => Self::Midi,
            Actor::Assistant => Self::CoPilotApproved,
            Actor::Lab => Self::Lab,
            Actor::PhoneRemote => Self::Link,
            Actor::Osc => Self::Osc,
            Actor::Rule => Self::Rule,
            Actor::Mcp => Self::Mcp,
            Actor::Companion(_) => Self::Companion,
        }
    }
}

impl Asker {
    /// Whether this is a person's own press. A show one of these took live is filmed by *Every
    /// live show*.
    #[must_use]
    pub const fn is_a_person(self) -> bool {
        matches!(self, Self::Hand | Self::JoinedPhone | Self::Midi)
    }
}

/// Why a program may not start a recording.
pub const NEEDS_A_PERSON: &str = "only a person can start a recording, on this computer or on the \
                                  phone remote. Send /record/stop to stop one";

/// Why a link alone cannot start a recording, and what can.
pub const LINK_DOES_NOT_START: &str =
    "Only a person can start a recording, and this link may be a \
     program. Start it on the computer, or on a phone lumap knows by name: open an invitation on \
     it, or type a PIN made for it under This phone. Stopping one always works (/record/stop).";

/// What a rule that asked for a recording says it did, in its live trace.
pub const RULE_DID_NOT_START: &str =
    "it did not start a recording: a recording starts only from a \
                                      person (to stop one: /record/stop)";

/// Why a button on the wall starts no recording: a hand sign, a link and a shortcut's address
/// press it too, and nothing says which of them did.
pub const BUTTON_DOES_NOT_START: &str = "A button on the wall cannot start a recording: only a \
     person can, with Record now or R on this computer, or a phone that joined. To stop one, it \
     sets /record/stop";

/// Why Camera learn starts no recording: a hand sign, or a picture that moves in a zone.
pub const CAMERA_DOES_NOT_START: &str = "A move or a hand sign cannot start a recording: only a \
     person can, with Record now or R on this computer, or a phone that joined. To stop one, tie \
     it to /record/stop";

/// Said when a show goes live that *Every live show* does not film, as nobody took it live.
pub const SHOW_NOT_FILMED: &str = "This show is not being filmed, because nobody pressed Go live. \
                                   Press R to film it.";

/// [`SHOW_NOT_FILMED`] while the film before is still being finished: `R` starts nothing until
/// that is done.
pub const SHOW_NOT_FILMED_WHILE_FINISHING: &str =
    "This show is not being filmed, because nobody pressed Go live. When the last recording is \
     finished, press R to film it.";

/// Leave to start a recording, given by [`may_start`] and by nothing else. The recorder takes
/// it, so each one starts one recording at most.
#[derive(Debug, PartialEq, Eq)]
pub struct MayStart {
    who: Asker,
}

impl MayStart {
    /// Who asked.
    #[must_use]
    pub const fn who(&self) -> Asker {
        self.who
    }

    /// Whether the film ends with the show it was started for, rather than when somebody stops
    /// it.
    #[must_use]
    pub const fn ends_with_its_show(&self) -> bool {
        matches!(self.who, Asker::LiveShow { .. })
    }
}

/// Whether `who` may start a recording: the leave to, or why not in a sentence. Every start of a
/// recording passes here.
pub const fn may_start(who: Asker) -> Result<MayStart, &'static str> {
    match who {
        Asker::Hand
        | Asker::JoinedPhone
        | Asker::Midi
        | Asker::CoPilotApproved
        | Asker::Lab
        | Asker::Setlist
        | Asker::LiveShow { by_a_person: true } => Ok(MayStart { who }),
        Asker::LiveShow { by_a_person: false } | Asker::StartUp => Err(SHOW_NOT_FILMED),
        Asker::Link => Err(LINK_DOES_NOT_START),
        Asker::Rule => Err(RULE_DID_NOT_START),
        Asker::WallButton => Err(BUTTON_DOES_NOT_START),
        Asker::CameraLearn => Err(CAMERA_DOES_NOT_START),
        Asker::Osc | Asker::Mcp | Asker::Companion | Asker::Unsaid => Err(NEEDS_A_PERSON),
    }
}

/// What may be asked of the recorder. A stop anybody may ask; the others carry the leave to
/// start.
#[derive(Debug, PartialEq, Eq)]
pub enum Allowed {
    /// Start recording.
    Start(MayStart),
    /// Stop recording.
    Stop,
    /// Whichever applies.
    Toggle(MayStart),
}

impl Allowed {
    /// What it asks.
    #[must_use]
    pub const fn ask(&self) -> Ask {
        match self {
            Self::Start(_) => Ask::Start,
            Self::Stop => Ask::Stop,
            Self::Toggle(_) => Ask::Toggle,
        }
    }

    /// The leave to start it carries: none for a stop.
    #[must_use]
    pub fn into_start(self) -> Option<MayStart> {
        match self {
            Self::Start(may) | Self::Toggle(may) => Some(may),
            Self::Stop => None,
        }
    }
}

/// `ask` as `who` may ask it, or why not. A toggle could start one, so it needs the leave to,
/// whether or not one is running: nothing here depends on what the recorder does at that moment.
pub fn allow(ask: Ask, who: Asker) -> Result<Allowed, &'static str> {
    Ok(match ask {
        Ask::Stop => Allowed::Stop,
        Ask::Start => Allowed::Start(may_start(who)?),
        Ask::Toggle => Allowed::Toggle(may_start(who)?),
    })
}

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

/// What `address` set to `value` asks of the recorder, when it is the recorder's.
fn asked_by(address: &ParamAddress, value: &ParamValue) -> Option<Ask> {
    match address.segments() {
        [first, verb] if first == "record" => asked(verb, value),
        _ => None,
    }
}

/// Why `who` may not set `address` to `value`, when that asks the recorder for something `who`
/// may not. An address that cannot be read asks for nothing.
#[must_use]
pub fn refused(address: &str, value: &ParamValue, who: Asker) -> Option<String> {
    let ask = asked_by(&ParamAddress::parse(address).ok()?, value)?;
    let why = allow(ask, who).err()?;
    Some(match who {
        // Whoever sent an address is told which one.
        Asker::Osc | Asker::Mcp | Asker::Companion | Asker::Unsaid => {
            format!("{address} is refused: {why}")
        }
        _ => why.into(),
    })
}

/// Whether `patch` stops a recording and can do nothing else.
#[must_use]
pub fn ends_a_recording(patch: &ParamPatch) -> bool {
    asked_by(&patch.address, &patch.value) == Some(Ask::Stop)
}

/// Whether `rule` has an action that would start a recording. lumap keeps it and never runs it.
#[must_use]
pub fn rule_asks_for_one(rule: &Rule) -> bool {
    rule.actions.iter().any(|action| {
        matches!(action, RuleAction::Param { address, value }
            if refused(address, value, Asker::Rule).is_some())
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

    /// Every asker, and whether it may start a recording.
    const ASKERS: [(Asker, bool); 17] = [
        (Asker::Hand, true),
        (Asker::JoinedPhone, true),
        (Asker::Midi, true),
        (Asker::CoPilotApproved, true),
        (Asker::Lab, true),
        (Asker::Setlist, true),
        (Asker::LiveShow { by_a_person: true }, true),
        (Asker::LiveShow { by_a_person: false }, false),
        (Asker::Link, false),
        (Asker::Osc, false),
        (Asker::Rule, false),
        (Asker::WallButton, false),
        (Asker::CameraLearn, false),
        (Asker::Mcp, false),
        (Asker::Companion, false),
        (Asker::StartUp, false),
        (Asker::Unsaid, false),
    ];

    #[test]
    fn only_a_person_or_what_a_person_set_going_may_start_a_recording() {
        for (who, may) in ASKERS {
            assert_eq!(may_start(who).is_ok(), may, "{who:?}");
            for ask in [Ask::Start, Ask::Toggle] {
                let answer = allow(ask, who);
                assert_eq!(answer.is_ok(), may, "{who:?} {ask:?}");
                if let Ok(allowed) = answer {
                    assert_eq!(allowed.ask(), ask);
                    assert_eq!(allowed.into_start().unwrap().who(), who);
                }
            }
        }
    }

    #[test]
    fn everybody_may_stop_a_recording() {
        for (who, _) in ASKERS {
            assert_eq!(allow(Ask::Stop, who), Ok(Allowed::Stop), "{who:?}");
            for (address, value, _, ends) in table() {
                if ends {
                    assert_eq!(refused(address, &value, who), None, "{who:?} {address}");
                }
            }
        }
        assert_eq!(Allowed::Stop.into_start(), None);
    }

    #[test]
    fn a_program_whose_toggle_is_refused_is_told_how_to_stop_one() {
        for who in [
            Asker::Link,
            Asker::Osc,
            Asker::Rule,
            Asker::WallButton,
            Asker::CameraLearn,
            Asker::Mcp,
            Asker::Companion,
            Asker::Unsaid,
        ] {
            let why = refused("/record/toggle", &ParamValue::Bool(true), who).unwrap();
            assert!(why.contains("/record/stop"), "{who:?}: {why}");
        }
    }

    #[test]
    fn an_actor_is_a_person_here_only_when_it_is_one() {
        use crate::companion::rights::CompanionAsker;
        for (actor, who) in [
            (Actor::Person, Asker::Hand),
            (Actor::Palette, Asker::Hand),
            (Actor::Shortcut, Asker::Hand),
            (Actor::Midi, Asker::Midi),
            (Actor::PhoneRemote, Asker::Link),
            (Actor::Lab, Asker::Lab),
            (Actor::Assistant, Asker::CoPilotApproved),
            (Actor::Companion(CompanionAsker::Owner), Asker::Companion),
            (Actor::Mcp, Asker::Mcp),
            (Actor::Osc, Asker::Osc),
            (Actor::Rule, Asker::Rule),
        ] {
            assert_eq!(Asker::from(actor), who);
        }
        for (who, _) in ASKERS {
            let person = [Asker::Hand, Asker::JoinedPhone, Asker::Midi].contains(&who);
            assert_eq!(who.is_a_person(), person, "{who:?}");
        }
    }

    #[test]
    fn only_a_start_a_toggle_and_active_on_could_start_a_recording() {
        for (address, value, starts, ends) in table() {
            let patch = ParamPatch {
                address: ParamAddress::parse(address).unwrap(),
                value: value.clone(),
            };
            assert_eq!(ends_a_recording(&patch), ends, "{address} {value:?}");
            let refusal = refused(address, &value, Asker::Osc);
            assert_eq!(refusal.is_some(), starts, "{address} {value:?}");
        }
        assert_eq!(
            refused("record/start", &ParamValue::Bool(true), Asker::Osc),
            None
        );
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
