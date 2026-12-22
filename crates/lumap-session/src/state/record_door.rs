//! The editor's one way to the recorder, and who took the show live. Whatever starts a recording
//! asks here and says who it is; [`lumap_core::recording`] decides, and the app takes what was
//! allowed ([`Editor::take_recording_ask`]).

use super::Editor;
use lumap_core::command::{Actor, Command, CommandEnvelope, CommandOutcome};
use lumap_core::params::ParamPatch;
use lumap_core::recording::{self, Allowed, Ask, Asker};

/// What waits for the app's recorder, and who took the show live. Both can be set only here.
#[derive(Debug, Default)]
pub(super) struct RecordDoor {
    /// What was asked of the recorder and allowed.
    asked: Option<Allowed>,
    /// Who took the show live, while it is.
    live_by: Option<Asker>,
}

impl RecordDoor {
    /// `who` takes the show live. One that is live already (`live`) stays whoever's it was.
    pub(super) fn goes_live(&mut self, live: bool, who: Asker) {
        if !live {
            self.live_by = Some(who);
        }
    }

    /// The show is not live any more.
    pub(super) fn show_is_over(&mut self) {
        self.live_by = None;
    }
}

impl Editor {
    /// Asks the recorder to start or stop, as `who`. False, with the reason on the status line,
    /// when `who` may not. A stop is never refused.
    pub fn ask_recording(&mut self, ask: Ask, who: Asker) -> bool {
        match recording::allow(ask, who) {
            Ok(allowed) => {
                self.record_door.asked = Some(allowed);
                true
            }
            Err(why) => {
                self.status = why.into();
                false
            }
        }
    }

    /// What was asked of the recorder since the last time, once: the app does it.
    pub fn take_recording_ask(&mut self) -> Option<Allowed> {
        self.record_door.asked.take()
    }

    /// What is asked of the recorder and not done yet.
    #[must_use]
    pub fn recording_asked(&self) -> Option<Ask> {
        self.record_door.asked.as_ref().map(Allowed::ask)
    }

    /// Who the film of this show is asked by, under *Every live show*: that depends on who took
    /// the show live.
    #[must_use]
    pub fn live_show_asker(&self) -> Asker {
        Asker::LiveShow {
            by_a_person: self.show_mode && self.record_door.live_by.is_some_and(Asker::is_a_person),
        }
    }

    /// Goes on with the live show of `last`, which this one takes the place of: live when that
    /// was, and by whoever took that live.
    pub fn goes_on_live_from(&mut self, last: &Self) {
        self.show_mode = last.show_mode;
        self.record_door.live_by = last.record_door.live_by;
    }

    /// Centralized typed command funnel enforcing authorization scopes, live Show Mode safety,
    /// hardware optical busy guards, dry-run checks, audit logging, and event broadcast.
    pub fn dispatch(&mut self, env: CommandEnvelope, now: f64) -> Result<CommandOutcome, String> {
        let who = Asker::from(env.actor);
        self.dispatch_as(env, who, now)
    }

    /// Why the command bus refuses `env`, asked by `who`, before anything of it runs.
    pub(super) fn refused_before_it_runs(
        &self,
        env: &CommandEnvelope,
        who: Asker,
    ) -> Option<String> {
        let recording = match &env.command {
            Command::SetParam { address, value } => recording::refused(address, value, who),
            _ => None,
        };
        recording.or_else(|| self.command_precheck(&env.command))
    }

    /// Sets a parameter from the phone remote, for `who`: a phone that joined, or a link.
    pub(super) fn phone_sets(
        &mut self,
        patch: ParamPatch,
        who: Asker,
        now: f64,
    ) -> Result<bool, String> {
        let set = Command::SetParam {
            address: patch.address.to_string(),
            value: patch.value,
        };
        self.dispatch_as(CommandEnvelope::new(Actor::PhoneRemote, set), who, now)
            .map(|done| done.changed)
    }
}
