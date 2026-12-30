//! The companion's rights on every road in: one gate ([`Editor::companion_verdict`]) that the
//! command bus, the offline phrases, the phone and the HTTP companion API, and the start of a
//! Claude run all use, and the one thing it is waiting for a yes on ([`CompanionAsk`]).
//!
//! The groups come from `lumap_core::companion::rights`: what it just does, what it asks first
//! (said aloud, and approved by a yes typed or spoken, or tapped in lumap), and what it never does.
//! A guest's phone may ask for the first group only, at most one room change in 20 seconds each,
//! and never starts a Claude run. Nothing here waits: a refusal or a question is said at once and
//! the frame goes on. A question nobody answers lapses after [`ASK_LAPSES_AFTER_SECS`].

#[path = "companion_avatar_guard.rs"]
mod avatar_guard;

use super::companion_tell::{Listener, TellFrom};
use super::copilot_card::YesFrom;
use super::Editor;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::ambient::AmbientOp;
use lumap_core::companion::rights::{
    command_right, command_right_with, companion_command_right, local_intent_changes_room,
    local_intent_right, may_say_yes, spend_right, CompanionAsker, CompanionRight,
    GUEST_CHANGE_COOLDOWN_SECS, SPOKEN_YES_NEEDS_TAP,
};
use lumap_core::companion::understand::LocalIntent;
use lumap_core::companion::{CompanionCommand, CompanionMood};
use std::sync::Arc;

/// How long a question waits for a yes before it lapses and nothing is done.
pub const ASK_LAPSES_AFTER_SECS: f64 = 60.0;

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
    /// Which question this is: Yes and No drawn for one question answer only that one.
    /// [`Editor::ask_companion_first`] gives it.
    pub id: u64,
    /// Show time the question was asked; it lapses [`ASK_LAPSES_AFTER_SECS`] later.
    /// [`Editor::ask_companion_first`] sets it.
    pub asked_at: f64,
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
        format!("{} Say yes, or tap Yes in lumap.", self.asks())
    }

    /// The question alone, for a page that draws its own Yes and No beside it.
    #[must_use]
    pub fn asks(&self) -> String {
        format!("Shall I {} ({})?", self.says, self.asker.asked_in_words())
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
    format!("Guests can ask questions and read written answers, not {says}.")
}

/// Plain sentence returned when a guest tries to change the room or make the companion speak.
#[must_use]
pub const fn guest_answer_only_sentence() -> &'static str {
    "Guests can ask questions and read written answers, but cannot change the room or make it speak."
}

/// The sentence when the owner changes a companion setting in lumap, not over the network.
#[must_use]
pub fn owner_setting_sentence(refusal: &str) -> String {
    format!("{refusal} The owner changes this in lumap, on the AI Companion card.")
}

/// The sentence for a new question while another waits for its answer.
#[must_use]
pub fn ask_busy_sentence(waiting: &str) -> String {
    format!("I am still waiting for an answer on whether to {waiting}. Ask again after that.")
}

/// The sentence when a question nobody answered lapses.
#[must_use]
pub fn ask_lapsed_sentence(says: &str) -> String {
    format!("Nobody said yes in time, so I did not {says}.")
}

/// What a Yes or No tapped for a question that has since changed is told.
const STALE_ANSWER: &str = "The question changed before you answered; look again.";
/// What a yes or no is told when the question it was for waits no longer.
const NO_LONGER_ASKED: &str = "That question is no longer open, so your answer did nothing.";
/// What a yes or no is told when it came after the question lapsed.
const LAPSED: &str = "That question lapsed; nothing was done.";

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
        CompanionCommand::SetAvatar(path) => match avatar_guard::sanitized_basename(path) {
            Some(name) => format!("change the companion's face to {name}"),
            None => "change the companion's face".into(),
        },
        CompanionCommand::SetAvatarRig(rig) => match rig.as_ref().and_then(|r| {
            avatar_guard::avatar_rig_paths(r)
                .into_iter()
                .find_map(avatar_guard::sanitized_basename)
        }) {
            Some(name) => format!("change the companion's animated face to {name}"),
            None => "change the companion's animated face".into(),
        },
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
pub(super) fn says_yes(text: &str) -> bool {
    matches!(
        text.trim()
            .trim_end_matches(['.', '!'])
            .to_ascii_lowercase()
            .as_str(),
        "yes" | "yeah" | "yep" | "ok" | "okay" | "sure" | "do it" | "go ahead" | "yes please"
    )
}

/// True when `text` says no to a question.
pub(super) fn says_no(text: &str) -> bool {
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
        if asker.is_guest() {
            return Verdict::Refused(guest_group_sentence(says));
        }
        match right {
            CompanionRight::Never => Verdict::Refused(never_sentence(says)),
            CompanionRight::AsksFirst if approved || dry_run => Verdict::Go,
            CompanionRight::AsksFirst => Verdict::NeedsYes,
            CompanionRight::DoesIt => {
                let _ = (who, now, changes_room);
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

    /// Holds `ask` until someone in charge of the room says yes or no, and says the question;
    /// it lapses [`ASK_LAPSES_AFTER_SECS`] after `now`. While another question waits, only the
    /// owner, a phone or a voice in the room may ask a new one, and the companion says which
    /// question is now waiting; an outside AI or the Co-Pilot is told to ask again later, and a
    /// guest never asks. `Err` is the sentence the companion said instead.
    pub fn ask_companion_first(
        &mut self,
        mut ask: CompanionAsk,
        from: TellFrom,
        now: f64,
    ) -> Result<(), String> {
        self.expire_companion_ask(now);
        let refusal = if ask.asker.is_guest() {
            Some(guest_group_sentence(&ask.says))
        } else {
            self.bus
                .companion_ask
                .as_ref()
                .filter(|_| !may_say_yes(ask.asker, ask.asker))
                .map(|waiting| ask_busy_sentence(&waiting.says))
        };
        if let Some(why) = refusal {
            self.companion_answers(from, &why);
            return Err(why);
        }
        self.bus.next_ask_id = self.bus.next_ask_id.saturating_add(1);
        ask.id = self.bus.next_ask_id;
        ask.asked_at = now;
        let question = match self.bus.companion_ask.take() {
            Some(old) => format!("No longer asking to {}. {}", old.says, ask.question()),
            None => ask.question(),
        };
        self.bus.companion_ask = Some(ask);
        self.companion_answers(from, &question);
        Ok(())
    }

    /// When the question waiting for a yes is older than [`ASK_LAPSES_AFTER_SECS`] at show time
    /// `now`, drops it and says so: `true` when it lapsed.
    pub fn expire_companion_ask(&mut self, now: f64) -> bool {
        let lapsed = self.bus.companion_ask.as_ref().is_some_and(|ask| {
            let age = now - ask.asked_at;
            !age.is_finite() || age > ASK_LAPSES_AFTER_SECS
        });
        if !lapsed {
            return false;
        }
        if let Some(ask) = self.bus.companion_ask.take() {
            self.companion_answers(TellFrom::Lumap, &ask_lapsed_sentence(&ask.says));
        }
        true
    }

    /// Drops the question waiting for a yes without a word: the room changed under it (show
    /// mode started or stopped).
    pub fn forget_companion_ask(&mut self) {
        if self.bus.companion_ask.take().is_some() {
            self.remote_dirty = true;
        }
    }

    /// Handles a message sent by a guest phone: answer-only questions with written replies,
    /// rate-limited at 6/min per phone and 20/min per link, never changing the room or making sound.
    pub(super) fn tell_companion_guest(
        &mut self,
        text: &str,
        from: TellFrom,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
    ) -> Result<Option<Listener>, String> {
        use super::companion_tell::{Listener, TellSpeaker};
        use lumap_core::companion::rights::local_intent_guest_answer_only;
        use lumap_core::companion::understand::{
            not_mine_reply_varied, understand, TalkContext, Understood,
        };
        self.bus
            .guest_questions
            .check_and_record(who.unwrap_or("guest"), "guest-link", now)?;
        let listing = self.ambient_listing(true);
        // Guests never see or advance the owner's active conversation context.
        let guest_ctx = TalkContext::default();
        let (reply, listener) = match understand(text, &listing, &guest_ctx) {
            Understood::Do(intent) if local_intent_guest_answer_only(&intent) => {
                let (reply, _, _) = self.execute_local_intent(&intent, &listing);
                (reply, Listener::Local)
            }
            Understood::Do(_) | Understood::Ask(_) => {
                let why = guest_answer_only_sentence();
                self.emit_tell_event(text, from, asker, Listener::Local);
                self.status = why.into();
                self.remote_dirty = true;
                return Err(why.into());
            }
            Understood::NotMine => {
                // Written answer only: no sound, no mood change, never reaches Claude or AI.
                let v = self.companion.tell.next_variant();
                (not_mine_reply_varied(&listing, v), Listener::Nobody)
            }
        };
        let speak_to_guest =
            listener == Listener::Local && self.project.companion.allow_speak_to_guests;
        self.companion
            .tell
            .push_turn(TellSpeaker::You, from, text.to_string(), false, None, None);
        if let Some(turn) = self.companion.tell.turns.back_mut() {
            turn.asker = Some(asker);
        }
        self.companion.tell.push_turn(
            TellSpeaker::Companion,
            from,
            reply.clone(),
            false,
            None,
            None,
        );
        if speak_to_guest {
            self.speak_companion_reply(&reply, None, Some(8.0));
        }
        if let Some(turn) = self.companion.tell.turns.back_mut() {
            turn.asker = Some(asker);
        }
        self.emit_tell_event(text, from, asker, listener);
        self.status = reply;
        self.remote_dirty = true;
        Ok(Some(listener))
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
                self.emit_tell_event(text, from, asker, Listener::Local);
                let _ = self.ask_companion_first(
                    CompanionAsk {
                        id: 0,
                        asked_at: now,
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
                    now,
                );
                false
            }
            Verdict::Refused(why) => {
                self.emit_tell_event(text, from, asker, Listener::Local);
                if !asker.is_guest() {
                    self.companion_answers(from, &why);
                }
                false
            }
        }
    }

    /// True when a waiting question exists and has not lapsed at `now`.
    pub(super) fn has_active_companion_ask(&self, now: f64) -> bool {
        self.bus.companion_ask.as_ref().is_some_and(|ask| {
            let age = now - ask.asked_at;
            age.is_finite() && age <= ASK_LAPSES_AFTER_SECS
        })
    }

    fn push_guest_refusal(&mut self, from: TellFrom, asker: CompanionAsker, why: String) {
        self.companion.tell.push_turn(
            super::companion_tell::TellSpeaker::Companion,
            from,
            why.clone(),
            false,
            None,
            None,
        );
        if let Some(turn) = self.companion.tell.turns.back_mut() {
            turn.asker = Some(asker);
        }
        self.status = why;
        self.remote_dirty = true;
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
        if asker.is_guest() {
            if !self.has_active_companion_ask(now) {
                return false;
            }
            if says_yes(text) {
                let why = self
                    .approve_companion_ask(asker, now)
                    .err()
                    .unwrap_or_else(|| "Only the owner can say yes to that.".into());
                self.push_guest_refusal(from, asker, why);
                return true;
            }
            if says_no(text) {
                self.push_guest_refusal(from, asker, "Only the owner can answer that.".into());
                return true;
            }
            return false;
        }
        let lapsed = self.expire_companion_ask(now);
        if self.bus.companion_ask.is_none() {
            // A yes or no to a question that just lapsed was answered by saying so.
            return lapsed && (says_yes(text) || says_no(text));
        }
        if says_yes(text) {
            if let Err(why) = self.approve_companion_ask(asker, now) {
                self.companion_answers(from, &why);
            }
            true
        } else if says_no(text) {
            if may_say_yes(asker, CompanionAsker::Owner) {
                self.decline_companion_ask();
            } else {
                self.companion_answers(from, "Only the owner can answer that.");
            }
            true
        } else {
            false
        }
    }

    /// A message from a page that had the question `on_page` on it (`0`: none). A yes or no
    /// answers that question or nothing: `Err` says so when another one waits now, or none.
    /// Who may answer, and everything else, is as in [`Self::tell_companion_as`].
    pub(super) fn answer_companion_from_page(
        &mut self,
        on_page: u64,
        text: &str,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
    ) -> Result<bool, String> {
        // Somebody who may not answer is told that, whichever question waits.
        if may_say_yes(asker, CompanionAsker::Owner) && (says_yes(text) || says_no(text)) {
            if self.expire_companion_ask(now) {
                return Err(LAPSED.into());
            }
            let waiting = self.bus.companion_ask.as_ref().map_or(0, |ask| ask.id);
            if waiting != on_page {
                let why = if waiting == 0 {
                    NO_LONGER_ASKED
                } else {
                    STALE_ANSWER
                };
                return Err(why.into());
            }
        }
        self.tell_companion_checked(text, TellFrom::Phone, asker, who, now, true)
            .map(|_| true)
    }

    /// The owner (or `by`) says yes to what the companion asked first: it runs now.
    pub fn approve_companion_ask(&mut self, by: CompanionAsker, now: f64) -> Result<(), String> {
        self.approve_companion_ask_for(by, None, now)
    }

    /// [`Self::approve_companion_ask`] for the question `id` (a Yes drawn beside it): a yes for
    /// a question that has since changed or lapsed runs nothing.
    pub fn approve_companion_ask_for(
        &mut self,
        by: CompanionAsker,
        id: Option<u64>,
        now: f64,
    ) -> Result<(), String> {
        if !may_say_yes(by, CompanionAsker::Owner) {
            return Err("Only the owner can say yes to that.".into());
        }
        if self.expire_companion_ask(now) {
            return Err(LAPSED.into());
        }
        if id.is_some() && self.bus.companion_ask.as_ref().map(|a| a.id) != id {
            return Err(STALE_ANSWER.into());
        }
        let Some(waiting) = self.bus.companion_ask.as_ref() else {
            return Err("Nothing is waiting for a yes.".into());
        };
        if !may_say_yes(by, waiting.asker) {
            return Err(SPOKEN_YES_NEEDS_TAP.into());
        }
        let Some(ask) = self.bus.companion_ask.take() else {
            return Err("Nothing is waiting for a yes.".into());
        };
        // Every page that shows the question stops showing it.
        self.remote_dirty = true;
        match ask.action {
            AskedAction::Intent { intent, text, from } => {
                let listing = self.ambient_listing(true);
                self.handle_local_intent(&intent, &text, from, &listing, ask.asker);
                Ok(())
            }
            AskedAction::Companion(cmd) => {
                let runner = if ask.asker.is_guest() { by } else { ask.asker };
                self.companion_command_yes(cmd, runner, ask.who, now, Some(YesFrom::of(by)))
                    .map(|_| ())
            }
            AskedAction::ClaudeRun { text } => {
                self.queue_for_copilot_front(&text, ask.asker, ask.who);
                self.status = "Asking Claude.".into();
                Ok(())
            }
        }
    }

    /// The owner says no to what the companion asked first: nothing changes.
    pub fn decline_companion_ask(&mut self) {
        self.decline_companion_ask_for(None);
    }

    /// [`Self::decline_companion_ask`] for the question `id` (a No drawn beside it): a no for a
    /// question that has since changed leaves the new one waiting.
    pub fn decline_companion_ask_for(&mut self, id: Option<u64>) {
        if id.is_some() && self.bus.companion_ask.as_ref().map(|a| a.id) != id {
            self.status = STALE_ANSWER.into();
            return;
        }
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
        // A yes that cannot say where it was given counts as one away from the computer.
        let yes = approved.then_some(YesFrom::Away);
        self.companion_command_yes(cmd, asker, who, now, yes)
    }

    /// [`Self::companion_command_as`] with where the owner's yes was given (`None`: no yes).
    pub fn companion_command_yes(
        &mut self,
        cmd: CompanionCommand,
        asker: CompanionAsker,
        who: Option<String>,
        now: f64,
        yes: Option<YesFrom>,
    ) -> Result<bool, String> {
        let approved = yes.is_some();
        if asker == CompanionAsker::OutsideAi {
            match &cmd {
                CompanionCommand::SetAvatar(path) => {
                    avatar_guard::validate_remote_avatar_path(self, path)?;
                }
                CompanionCommand::SetAvatarRig(Some(rig)) => {
                    for p in avatar_guard::avatar_rig_paths(rig) {
                        avatar_guard::validate_remote_avatar_path(self, p)?;
                    }
                }
                _ => {}
            }
        }
        let right = companion_command_right(&cmd);
        let says = companion_command_says(&cmd);
        if right == CompanionRight::AsksFirst && !approved && !asker.is_guest() {
            return self
                .ask_companion_first(
                    CompanionAsk {
                        id: 0,
                        asked_at: now,
                        says,
                        asker,
                        who,
                        action: AskedAction::Companion(cmd),
                    },
                    TellFrom::Phone,
                    now,
                )
                .map(|()| false);
        }
        if let Some(command) = bus_form(&cmd) {
            let mut env = CommandEnvelope::new(Actor::Companion(asker), command);
            env.batch_id = who;
            let out = if let Some(from) = yes {
                self.dispatch_approved(env, now, from)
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
                // Over the network, the companion's own settings are the owner's, in lumap.
                let why = if right == CompanionRight::Never && asker == CompanionAsker::OutsideAi {
                    owner_setting_sentence(&why)
                } else {
                    why
                };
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

    /// A companion request the web remote sent with who asked (`RemoteCommand::Asked`).
    pub(super) fn run_asked_command(
        &mut self,
        command: lumap_control::web::RemoteCommand,
        asker: CompanionAsker,
        who: Option<String>,
        now: f64,
    ) -> Result<bool, String> {
        use lumap_control::web::RemoteCommand;
        match command {
            RemoteCommand::Companion(cmd) => self.companion_command_as(cmd, asker, who, now, false),
            RemoteCommand::CompanionAmbient(op) => {
                self.companion_ambient_as(&op, asker, who.as_deref(), now)
            }
            RemoteCommand::CompanionTell(text) => self
                .tell_companion_checked(&text, TellFrom::Phone, asker, who.as_deref(), now, true)
                .map(|_| true),
            RemoteCommand::CompanionAnswer { question, text } => {
                self.answer_companion_from_page(question, &text, asker, who.as_deref(), now)
            }
            RemoteCommand::AssistantApprove { id, allow } => {
                self.answer_copilot_card_as(id, allow, asker, who)
            }
            RemoteCommand::Param(p) if p.address.to_string() == "/ambient/friends" => {
                self.friends_from_remote(&p.value, asker, who.as_deref())
            }
            RemoteCommand::Notify {
                topic,
                title,
                body,
                color,
                written,
            } => self.notify_from_remote(
                topic,
                title,
                body,
                color,
                written,
                asker,
                who.as_deref(),
                now,
            ),
            RemoteCommand::TrackpadKeyboard(tk) => {
                self.run_trackpad_keyboard_command_as(tk, Some((asker, who)), now)
            }
            other => self.run_remote_command(other, now),
        }
    }

    /// An ambient change on the HTTP companion API or from an outside AI over MCP (the phone
    /// page has its own ambient panel and does not use this road), as asked by an outside AI.
    pub fn companion_ambient_from_api(&mut self, op: &AmbientOp) -> Result<bool, String> {
        let now = self.sources.time();
        self.companion_ambient_as(op, CompanionAsker::OutsideAi, None, now)
    }

    /// An ambient change asked by `asker` (and the remembered phone `who`) at show time `now`.
    /// It passes the same gate as every other road: ambient pieces are in the first group, so it
    /// runs, and a guest's counts as their one change in 20 seconds. An ambient change carries
    /// no sound level, so the louder-sound rule has nothing to weigh. It is kept for *Undo what it
    /// did tonight* with who asked.
    pub fn companion_ambient_as(
        &mut self,
        op: &AmbientOp,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
    ) -> Result<bool, String> {
        let says = op.says();
        // The ambient scene's group in the one table (every ambient command shares it).
        let right = command_right(&Command::ToggleAmbient);
        match self.companion_verdict(asker, who, right, &says, now, false, false, true) {
            Verdict::Go => {}
            Verdict::NeedsYes => return Err(format!("Needs your OK first: {says}.")),
            Verdict::Refused(why) => {
                self.status.clone_from(&why);
                return Err(why);
            }
        }
        let before = Arc::new(self.project.clone());
        if !self.apply_companion_ambient(op) {
            return Err("Could not change the ambient scene.".into());
        }
        if self.project != *before {
            let after = Arc::new(self.project.clone());
            self.record_tonight_project_edit(says, asker, before, after, None);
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
    /// Over a cent asks first; a cent or less just runs. A guest's phone never starts one, at
    /// any price: it is told so (and the queue should never have held its message).
    pub fn companion_may_spend(&mut self, msg: &CopilotMessage, cents: u32, now: f64) -> bool {
        let says = format!("spend about {cents} cents on Claude to answer");
        if msg.asker.is_guest() {
            self.companion_answers(TellFrom::Lumap, &guest_group_sentence(&says));
            return false;
        }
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
                let _ = self.ask_companion_first(
                    CompanionAsk {
                        id: 0,
                        asked_at: now,
                        says,
                        asker: msg.asker,
                        who: msg.who.clone(),
                        action: AskedAction::ClaudeRun {
                            text: msg.text.clone(),
                        },
                    },
                    TellFrom::Lumap,
                    now,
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "companion_guest_tests.rs"]
mod guest_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "companion_spoken_yes_tests.rs"]
mod spoken_yes_tests;
