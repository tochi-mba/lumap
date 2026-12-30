//! Who may answer a Co-Pilot card from the phone remote. A card is the Claude assistant asking
//! before it does something (and a companion run's step that asks first waits on one), so its
//! Yes is the owner's alone (ADR 0007): the owner in lumap, or the owner's own paired phone on
//! the full link. A full link opened by a program with no paired phone is an outside AI, which
//! may never say yes; a guest or game link cannot send an answer at all.

use super::Editor;
use lumap_control::web::RemoteCommand;
use lumap_core::companion::rights::{may_say_yes, CompanionAsker};

/// What a yes from a phone or a voice is told when the card is for one of lumap's own controls
/// (a command only lumap's window may run): the card stays up for the computer to answer.
pub const NEEDS_YES_AT_COMPUTER: &str =
    "That needs a yes at the computer: answer it in lumap, where the question is still waiting.";

/// Where the owner's yes to something the companion asked was given. Only a yes at the computer
/// (the Yes button or a typed yes in lumap's own window) lets the companion use one of lumap's
/// own controls (`AuthScope::LocalUi`); a yes from a phone or a voice counts for the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YesFrom {
    /// In lumap's own window on this computer.
    Computer,
    /// From a phone or a voice in the room.
    Away,
}

impl YesFrom {
    /// Where a yes from `by` was given: the owner in lumap is at the computer, anyone else is not.
    #[must_use]
    pub const fn of(by: CompanionAsker) -> Self {
        match by {
            CompanionAsker::Owner => Self::Computer,
            _ => Self::Away,
        }
    }
}

/// Whether a companion step running `cmd` needs a yes at the computer: it is one of lumap's own
/// controls, which no phone or voice may open for the companion.
#[must_use]
pub fn needs_yes_at_computer(cmd: &lumap_core::command::Command) -> bool {
    cmd.meta().auth_scope == lumap_core::command::AuthScope::LocalUi
}

/// What an answer to a Co-Pilot card from anyone but the owner is told.
pub const CARD_ANSWER_REFUSED: &str =
    "Only the owner can answer the Co-Pilot. Pair this phone with lumap, or answer in lumap.";

/// The card answer in `cmd` that lumap takes, as the card's id and whether it was a yes: only
/// an answer the phone remote wrapped with who gave it ([`RemoteCommand::Asked`]), from someone
/// who may say yes. A bare answer cannot say who sent it, so it is never taken.
#[must_use]
pub fn copilot_card_answer(cmd: &RemoteCommand) -> Option<(&str, bool)> {
    let RemoteCommand::Asked { asker, command, .. } = cmd else {
        return None;
    };
    match command.as_ref() {
        RemoteCommand::AssistantApprove { id, allow }
            if may_say_yes(*asker, CompanionAsker::CoPilot) =>
        {
            Some((id.as_str(), *allow))
        }
        _ => None,
    }
}

impl Editor {
    /// An answer to a Co-Pilot card from `asker` on the phone remote (and the remembered phone
    /// `who`): the owner's is handed on to the assistant with who gave it; anyone else's is
    /// refused with a plain sentence, which the phone shows, and changes nothing.
    pub(super) fn answer_copilot_card_as(
        &mut self,
        id: String,
        allow: bool,
        asker: CompanionAsker,
        who: Option<String>,
    ) -> Result<bool, String> {
        if !may_say_yes(asker, CompanionAsker::CoPilot) {
            self.status = CARD_ANSWER_REFUSED.into();
            self.remote_dirty = true;
            return Err(CARD_ANSWER_REFUSED.into());
        }
        self.pending_phone_assistant.push(RemoteCommand::Asked {
            asker,
            who,
            command: Box::new(RemoteCommand::AssistantApprove { id, allow }),
        });
        self.remote_dirty = true;
        Ok(true)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "copilot_card_tests.rs"]
mod tests;
