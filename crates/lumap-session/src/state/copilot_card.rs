//! Who may answer a Co-Pilot card from the phone remote. A card is the Claude assistant asking
//! before it does something (and a companion run's step that asks first waits on one), so its
//! Yes is the owner's alone (ADR 0007): the owner in lumap, or the owner's own paired phone on
//! the full link. A full link opened by a program with no paired phone is an outside AI, which
//! may never say yes; a guest or game link cannot send an answer at all.

use super::Editor;
use lumap_control::web::RemoteCommand;
use lumap_core::companion::rights::{may_say_yes, CompanionAsker};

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
        RemoteCommand::AssistantApprove { id, allow } if may_say_yes(*asker) => {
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
        if !may_say_yes(asker) {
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
