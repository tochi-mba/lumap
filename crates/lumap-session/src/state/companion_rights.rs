//! The companion's rights on every road in: one gate ([`Editor::companion_verdict`]) that the
//! command bus, the offline phrases, the phone and the HTTP companion API, and the start of a
//! Claude run all use, and the one thing it is waiting for a yes on ([`CompanionAsk`]).
//!
//! The groups come from `lumap_core::companion::rights`: what it just does, what it asks first
//! (said aloud, and approved by a yes typed or spoken, or tapped in lumap), and what it never does.
//! A guest's phone may ask for the first group only, at most one room change in 20 seconds each.
//! Nothing here waits: a refusal or a question is said at once and the frame goes on.

use super::companion_tell::{Listener, TellFrom};
use super::Editor;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::ambient::AmbientOp;
use lumap_core::companion::rights::{
    command_right_with, companion_command_right, local_intent_changes_room, local_intent_right,
    may_say_yes, spend_right, CompanionAsker, CompanionRight, GUEST_CHANGE_COOLDOWN_SECS,
};
use lumap_core::companion::understand::LocalIntent;
use lumap_core::companion::{CompanionCommand, CompanionMood};
use std::sync::Arc;

/// What the rights table says about one request from one asker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Do it now.
    Go,
    /// Say what it would do and wait for a yes.
    NeedsYes,
    /// Do not do it; the sentence says why in plain words.
    Refused(String),
}

/// Something the companion was asked to do and is waiting for a yes on.
#[derive(Debug, Clone, PartialEq)]
pub enum AskedAction {
    /// An offline phrase (`lumap_core::companion::understand`).
    Intent {
        /// What the phrase was understood as.
        intent: LocalIntent,
        /// The words as typed or spoken.
        text: String,
        /// Where they came from.
        from: TellFrom,
    },
    /// A request on the phone or HTTP companion API, or from an outside AI over MCP.
    Companion(CompanionCommand),
    /// A message for a Claude run that costs over a cent.
    ClaudeRun {
        /// The message.
        text: String,
    },
}

/// The one request the companion asked first about, waiting for a yes or a no.
#[derive(Debug, Clone, PartialEq)]
pub struct CompanionAsk {
    /// What it would do, in words that follow "Shall I" ("turn myself off").
    pub says: String,
    /// Who asked for it.
    pub asker: CompanionAsker,
    /// Which phone asked, when it was one.
    pub who: Option<String>,
    /// What runs on a yes.
    pub action: AskedAction,
}

impl CompanionAsk {
    /// The question the companion says, and lumap shows beside Yes and No.
    #[must_use]
    pub fn question(&self) -> String {
        format!(
            "Shall I {} ({})? Say yes, or tap Yes in lumap.",
            self.says,
            self.asker.asked_in_words()
        )
    }
}

/// Who sent a message waiting for the Co-Pilot, and whether its cost was already approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopilotAsk {
    /// Who sent it.
    pub asker: CompanionAsker,
    /// Which phone sent it.
    pub who: Option<String>,
    /// The owner already said yes to what the run costs.
    pub cost_approved: bool,
}

/// A message for the Co-Pilot taken off the queue with who sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopilotMessage {
    /// The message.
    pub text: String,
    /// Who sent it (a guest's phone when that was lost: the least trusted).
    pub asker: CompanionAsker,
    /// Which phone sent it.
    pub who: Option<String>,
    /// The owner already said yes to what the run costs.
    pub cost_approved: bool,
}

/// The sentence for something the companion never does.
#[must_use]
pub fn never_sentence(says: &str) -> String {
    format!("The companion is never allowed to {says}.")
}

/// The sentence for a guest asking for more than the first group.
#[must_use]
pub fn guest_group_sentence(says: &str) -> String {
    format!("Guests may only ask for everyday room and companion changes, not to {says}.")
}

/// The sentence for a guest's second change inside 20 seconds, with how long is left.
#[must_use]
pub fn guest_wait_sentence(wait_secs: f64) -> String {
    format!(
        "Guests may ask for one change every {GUEST_CHANGE_COOLDOWN_SECS:.0} seconds (wait {:.0} s).",
        wait_secs.ceil()
    )
}

/// What a phone or API companion request does, in words that follow "Shall I" or "allowed to".
#[must_use]
pub fn companion_command_says(cmd: &CompanionCommand) -> String {
    match cmd {
        CompanionCommand::Move { .. } => "move the companion".into(),
        CompanionCommand::Say { .. } => "say something".into(),
        CompanionCommand::Card { .. } => "show a card".into(),
        CompanionCommand::SetMood(_) => "change the companion's mood".into(),
        CompanionCommand::SetAvatar(_) => "change the companion's face".into(),
        CompanionCommand::SetAvatarRig(_) => "change the companion's animated face".into(),
        CompanionCommand::SetEnabled(true) => "turn the companion on".into(),
        CompanionCommand::SetEnabled(false) => "turn the companion off".into(),
        CompanionCommand::AddDeadZone { label, .. } => format!("keep clear of {label}"),
        CompanionCommand::RemoveDeadZone(_) => "delete a place the companion keeps clear of".into(),
        CompanionCommand::ClearDeadZones => {
            "delete every place the companion keeps clear of".into()
        }
        CompanionCommand::SetVision(_) => "change what the camera lets it see".into(),
        CompanionCommand::SetSurfacePolicy { .. } => "change which surfaces it may use".into(),
    }
}

/// What an offline phrase that asks first does, in words that follow "Shall I".
fn intent_says(intent: &LocalIntent) -> String {
    match intent {
        LocalIntent::Undo { all: true } => "undo everything I changed".into(),
        LocalIntent::Undo { all: false } => "undo my last change".into(),
        _ => "do that".into(),
    }
}

/// The bus command a phone or API companion request is, when there is one.
fn bus_form(cmd: &CompanionCommand) -> Option<Command> {
    Some(match cmd.clone() {
        CompanionCommand::Move {
            x,
            y,
            surface,
            size,
            instant,
        } => Command::CompanionMove {
            x,
            y,
            surface,
            size,
            instant,
        },
        CompanionCommand::SetMood(mood) => Command::CompanionMood { mood },
        CompanionCommand::Card {
            title,
            body,
            bullets,
            progress,
            clear,
        } => Command::CompanionCard {
            title,
            body,
            bullets,
            progress,
            clear,
        },
        CompanionCommand::SetEnabled(enabled) => Command::SetCompanionEnabled { enabled },
        _ => return None,
    })
}

/// True when `text` says yes to a question.
fn says_yes(text: &str) -> bool {
    matches!(
        text.trim()
            .trim_end_matches(['.', '!'])
            .to_ascii_lowercase()
            .as_str(),
        "yes" | "yeah" | "yep" | "ok" | "okay" | "sure" | "do it" | "go ahead" | "yes please"
    )
}

/// True when `text` says no to a question.
fn says_no(text: &str) -> bool {
    matches!(
        text.trim()
            .trim_end_matches(['.', '!'])
            .to_ascii_lowercase()
            .as_str(),
        "no" | "nope" | "no thanks" | "don't" | "dont" | "leave it" | "cancel"
    )
}

impl Editor {
    /// The one gate for every road in. `right` is the request's group, `says` what it does in
    /// words, `who` the phone (each guest has their own 20 seconds; phones that cannot be told
    /// apart share one), `approved` whether the owner said yes, `dry_run` whether this only tries
    /// it (a guest's 20 seconds are checked, not used up), and `changes_room` whether it counts as
    /// a guest's change.
    #[allow(clippy::too_many_arguments)]
    pub fn companion_verdict(
        &mut self,
        asker: CompanionAsker,
        who: Option<&str>,
        right: CompanionRight,
        says: &str,
        now: f64,
        approved: bool,
        dry_run: bool,
        changes_room: bool,
    ) -> Verdict {
        match right {
            CompanionRight::Never => Verdict::Refused(never_sentence(says)),
            CompanionRight::AsksFirst if asker.is_guest() => {
                Verdict::Refused(guest_group_sentence(says))
            }
            CompanionRight::AsksFirst if approved || dry_run => Verdict::Go,
            CompanionRight::AsksFirst => Verdict::NeedsYes,
            CompanionRight::DoesIt => {
                if asker.is_guest() && changes_room {
                    let id = who.unwrap_or("guest");
                    let gate = if dry_run {
                        self.bus.guest_cooldown.check(id, now)
                    } else {
                        self.bus.guest_cooldown.check_and_record(id, now)
                    };
                    if let Err(wait) = gate {
                        return Verdict::Refused(guest_wait_sentence(wait));
                    }
                }
                Verdict::Go
            }
        }
    }

    /// The plain sentence when the companion is never allowed to run `cmd`, else `None`.
    #[must_use]
    pub fn companion_never_sentence(&self, cmd: &Command) -> Option<String> {
        let ctx = self.companion_right_context(cmd);
        (command_right_with(cmd, &ctx) == CompanionRight::Never)
            .then(|| never_sentence(&cmd.meta().says))
    }

    /// The companion says `text` in the conversation and on the wall, and on the status line.
    pub(super) fn companion_answers(&mut self, from: TellFrom, text: &str) {
        self.push_companion_note(from, text);
        self.nod_companion_briefly();
        self.speak_companion_reply(text, Some(CompanionMood::Alert), Some(15.0));
        self.status = text.to_string();
        self.remote_dirty = true;
    }

    /// Holds `ask` until someone in charge of the room says yes or no, and says the question.
    /// A newer question replaces an older one.
    pub fn ask_companion_first(&mut self, ask: CompanionAsk, from: TellFrom) {
        let question = ask.question();
        self.bus.companion_ask = Some(ask);
        self.companion_answers(from, &question);
    }

    /// Runs the offline phrase `intent` through the gate: `true` when it may run now. When it
    /// may not, the companion has already said why, or asked first.
    pub(super) fn local_intent_allowed(
        &mut self,
        intent: &LocalIntent,
        text: &str,
        from: TellFrom,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
    ) -> bool {
        let says = intent_says(intent);
        let right = local_intent_right(intent);
        match self.companion_verdict(
            asker,
            who,
            right,
            &says,
            now,
            false,
            false,
            local_intent_changes_room(intent),
        ) {
            Verdict::Go => true,
            Verdict::NeedsYes => {
                self.emit_tell_event(text, from, Listener::Local);
                self.ask_companion_first(
                    CompanionAsk {
                        says,
                        asker,
                        who: who.map(str::to_string),
                        action: AskedAction::Intent {
                            intent: intent.clone(),
                            text: text.to_string(),
                            from,
                        },
                    },
                    from,
                );
                false
            }
            Verdict::Refused(why) => {
                self.emit_tell_event(text, from, Listener::Local);
                self.companion_answers(from, &why);
                false
            }
        }
    }

    /// When the companion is waiting for a yes and `text` is a yes or a no, answers it and
    /// returns `true`; anything else is an ordinary message (`false`).
    pub(super) fn answer_companion_ask_in_words(
        &mut self,
        text: &str,
        from: TellFrom,
        asker: CompanionAsker,
        now: f64,
    ) -> bool {
        if self.bus.companion_ask.is_none() {
            return false;
        }
        if says_yes(text) {
            if let Err(why) = self.approve_companion_ask(asker, now) {
                self.companion_answers(from, &why);
            }
            true
        } else if says_no(text) {
            if may_say_yes(asker) {
                self.decline_companion_ask();
            } else {
                self.companion_answers(from, "Only the owner can answer that.");
            }
            true
        } else {
            false
        }
    }

    /// The owner (or `by`) says yes to what the companion asked first: it runs now.
    pub fn approve_companion_ask(&mut self, by: CompanionAsker, now: f64) -> Result<(), String> {
        if !may_say_yes(by) {
            return Err("Only the owner can say yes to that.".into());
        }
        let Some(ask) = self.bus.companion_ask.take() else {
            return Err("Nothing is waiting for a yes.".into());
        };
        match ask.action {
            AskedAction::Intent { intent, text, from } => {
                let listing = self.ambient_listing(true);
                self.handle_local_intent(&intent, &text, from, &listing, ask.asker);
                Ok(())
            }
            AskedAction::Companion(cmd) => self
                .companion_command_as(cmd, ask.asker, ask.who, now, true)
                .map(|_| ()),
            AskedAction::ClaudeRun { text } => {
                self.queue_for_copilot_front(&text, ask.asker, ask.who);
                self.status = "Asking Claude.".into();
                Ok(())
            }
        }
    }

    /// The owner says no to what the companion asked first: nothing changes.
    pub fn decline_companion_ask(&mut self) {
        if self.bus.companion_ask.take().is_some() {
            self.status = "Left it as it is.".into();
            self.remote_dirty = true;
        }
    }

    /// A phone or HTTP companion API request (or an outside AI's over MCP) from `asker`. Moving,
    /// mood, card and turning it on or off go through the command bus as
    /// `Actor::Companion(asker)`; the rest pass the same gate. What asks first waits for a yes
    /// (unless `approved`); a change to the show is kept for *Undo what it did tonight*.
    pub fn companion_command_as(
        &mut self,
        cmd: CompanionCommand,
        asker: CompanionAsker,
        who: Option<String>,
        now: f64,
        approved: bool,
    ) -> Result<bool, String> {
        let right = companion_command_right(&cmd);
        let says = companion_command_says(&cmd);
        if right == CompanionRight::AsksFirst && !approved && !asker.is_guest() {
            self.ask_companion_first(
                CompanionAsk {
                    says,
                    asker,
                    who,
                    action: AskedAction::Companion(cmd),
                },
                TellFrom::Phone,
            );
            return Ok(false);
        }
        if let Some(command) = bus_form(&cmd) {
            let mut env = CommandEnvelope::new(Actor::Companion(asker), command);
            env.batch_id = who;
            let out = if approved {
                self.dispatch_approved(env, now)
            } else {
                self.dispatch(env, now)
            };
            return out.map(|o| o.changed).inspect_err(|why| {
                self.status.clone_from(why);
            });
        }
        match self.companion_verdict(
            asker,
            who.as_deref(),
            right,
            &says,
            now,
            approved,
            false,
            !matches!(cmd, CompanionCommand::Say { .. }),
        ) {
            Verdict::Go => {}
            Verdict::NeedsYes => return Err(format!("Needs your OK first: {says}.")),
            Verdict::Refused(why) => {
                self.status.clone_from(&why);
                return Err(why);
            }
        }
        let before = Arc::new(self.project.clone());
        if !self.apply_companion_command(cmd) {
            return Err("The AI Companion could not do that right now.".into());
        }
        if self.project != *before {
            let after = Arc::new(self.project.clone());
            self.record_tonight_project_edit(says, asker, before, after, None);
        }
        Ok(true)
    }

    /// An ambient change on the HTTP companion API or from an outside AI over MCP (the phone
    /// page has its own ambient panel and does not use this road). Ambient pieces are in the
    /// first group, so it runs; it is kept for *Undo what it did tonight* as asked by an outside
    /// AI.
    pub fn companion_ambient_from_api(&mut self, op: &AmbientOp) -> Result<bool, String> {
        let before = Arc::new(self.project.clone());
        if !self.apply_companion_ambient(op) {
            return Err("Could not change the ambient scene.".into());
        }
        if self.project != *before {
            let after = Arc::new(self.project.clone());
            self.record_tonight_project_edit(
                op.says(),
                CompanionAsker::OutsideAi,
                before,
                after,
                None,
            );
        }
        Ok(true)
    }

    /// Queues `text` for the Co-Pilot with who sent it.
    pub(super) fn queue_for_copilot(
        &mut self,
        text: &str,
        asker: CompanionAsker,
        who: Option<String>,
        cost_approved: bool,
    ) {
        self.resync_copilot_askers();
        self.companion.tell.for_copilot.push(text.to_string());
        self.bus.copilot_askers.push_back(CopilotAsk {
            asker,
            who,
            cost_approved,
        });
    }

    fn queue_for_copilot_front(&mut self, text: &str, asker: CompanionAsker, who: Option<String>) {
        self.resync_copilot_askers();
        self.companion.tell.for_copilot.insert(0, text.to_string());
        self.bus.copilot_askers.push_front(CopilotAsk {
            asker,
            who,
            cost_approved: true,
        });
    }

    /// If the queue and its askers ever disagree, forget the askers: each message is then
    /// treated as a guest's (fail closed), never as the owner's.
    fn resync_copilot_askers(&mut self) {
        if self.bus.copilot_askers.len() != self.companion.tell.for_copilot.len() {
            self.bus.copilot_askers.clear();
        }
    }

    /// The oldest message waiting for the Co-Pilot, with who sent it, taken off the queue.
    pub fn take_companion_message_asked(&mut self) -> Option<CopilotMessage> {
        if self.companion.tell.for_copilot.is_empty() {
            self.bus.copilot_askers.clear();
            return None;
        }
        self.resync_copilot_askers();
        let text = self.companion.tell.for_copilot.remove(0);
        let ask = self.bus.copilot_askers.pop_front().unwrap_or(CopilotAsk {
            asker: CompanionAsker::GuestPhone,
            who: None,
            cost_approved: false,
        });
        Some(CopilotMessage {
            text,
            asker: ask.asker,
            who: ask.who,
            cost_approved: ask.cost_approved,
        })
    }

    /// Whether a Claude run for `msg` that is estimated to cost `cents` US cents may start now.
    /// Over a cent asks first (a guest's phone is told it may not); a cent or less just runs.
    /// A run does not use up a guest's one change: what it changes does.
    pub fn companion_may_spend(&mut self, msg: &CopilotMessage, cents: u32, now: f64) -> bool {
        let says = format!("spend about {cents} cents on Claude to answer");
        match self.companion_verdict(
            msg.asker,
            msg.who.as_deref(),
            spend_right(cents),
            &says,
            now,
            msg.cost_approved,
            false,
            false,
        ) {
            Verdict::Go => true,
            Verdict::NeedsYes => {
                self.ask_companion_first(
                    CompanionAsk {
                        says,
                        asker: msg.asker,
                        who: msg.who.clone(),
                        action: AskedAction::ClaudeRun {
                            text: msg.text.clone(),
                        },
                    },
                    TellFrom::Lumap,
                );
                false
            }
            Verdict::Refused(why) => {
                self.companion_answers(TellFrom::Lumap, &why);
                false
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "companion_rights_tests.rs"]
mod tests;
