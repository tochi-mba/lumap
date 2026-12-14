//! The Co-Pilot answering what the person typed to the companion (`state::companion_tell`) when
//! no outside AI is listening. The run is an ordinary Co-Pilot run with one difference: an
//! ambient-only change (`ambient_add_piece` ... `ambient_set_piece`) is made without an approval
//! card, and only while the person lets the companion change the ambient scene and no show has
//! the room (the gate `state::ambient_ask` uses for the companion's own AI). Anything else it
//! proposes still asks. When the run ends the companion says what it did in a bubble.

use super::assistant::AssistantState;
use super::assistant_bus::parse_command;
use super::assistant_loop::ToolCall;
use super::Editor;
use crate::settings::AssistantSettings;

/// The longest bubble the companion says about a run, in characters.
pub const MAX_REPLY_CHARS: usize = 240;

/// A Co-Pilot run that answers a message typed to the companion.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanionRun {
    /// The current run answers the companion.
    pub active: bool,
    /// The companion already said that a step waits for the person's OK.
    pub told_waiting: bool,
}

impl CompanionRun {
    /// True when `call` may run without an approval card: this run answers the companion, the
    /// call is an ambient change, the companion is on and allowed to change the ambient scene,
    /// and no show has the room.
    #[must_use]
    pub fn may_skip_approval(&self, editor: &Editor, call: &ToolCall) -> bool {
        self.active
            && parse_command(call)
                .ok()
                .and_then(|c| c.ambient_request())
                .is_some()
            && editor.project.companion.enabled
            && editor.project.companion.allow_ambient_edits
            && editor.ambient_change_blocked().is_none()
    }
}

/// The prompt the Co-Pilot is given for a message typed to the companion.
#[must_use]
pub fn companion_prompt(text: &str) -> String {
    format!(
        "The person typed this to the room's AI companion: \"{text}\"\n\
         Answer as the companion, in one or two short sentences. To change the ambient scene, \
         read it with the `ambient` query and use the ambient commands (ambient_add_piece, \
         ambient_remove_piece, ambient_replace_piece, ambient_move_piece, ambient_set_piece); \
         places may be surface ids, names, nicknames, \"surface N\", scanned features or \
         positions. If a place or piece is unclear, ask which one rather than guess. End with \
         one short line saying what you did."
    )
}

/// `text` cut to [`MAX_REPLY_CHARS`] at a word, with "..." when cut.
#[must_use]
pub fn bubble_text(text: &str) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= MAX_REPLY_CHARS {
        return clean;
    }
    let mut out = String::new();
    for word in clean.split(' ') {
        if out.chars().count() + word.chars().count() + 1 > MAX_REPLY_CHARS - 3 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.is_empty() {
        out = clean.chars().take(MAX_REPLY_CHARS - 3).collect();
    }
    out.push_str("...");
    out
}

impl AssistantState {
    /// Starts a Co-Pilot run that answers `text`, typed to the companion. Returns false (and
    /// starts nothing) while another run is going or the Co-Pilot is off.
    pub fn start_companion_run(
        &mut self,
        editor: &Editor,
        settings: &AssistantSettings,
        text: &str,
    ) -> bool {
        if self.running || !settings.enabled || text.trim().is_empty() {
            return false;
        }
        let prompt = companion_prompt(text.trim());
        self.start_run(editor, settings, prompt);
        // Even a run that failed to start is told back, so the companion can say why.
        self.companion.active = true;
        true
    }

    /// What the companion should say about its run, once: that a step waits for the person's
    /// OK, then how the run ended (its answer, or why it stopped).
    pub fn take_companion_reply(&mut self) -> Option<String> {
        if !self.companion.active {
            return None;
        }
        if let Some(pending) = &self.pending_approval {
            if self.companion.told_waiting {
                return None;
            }
            self.companion.told_waiting = true;
            return Some(bubble_text(&format!(
                "I need your OK in the Co-Pilot panel: {}",
                pending.summary
            )));
        }
        if self.running {
            return None;
        }
        self.companion = CompanionRun::default();
        let said = match (&self.last_summary, &self.last_error) {
            (_, Some(why)) => format!("I could not do that: {why}"),
            (Some(summary), None) if !summary.trim().is_empty() => summary.clone(),
            _ => "Done.".to_string(),
        };
        Some(bubble_text(&said))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "assistant_companion_tests.rs"]
mod tests;
