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

/// State carried while the Co-Pilot answers one message typed to the companion.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanionRun {
    /// The current run answers the companion.
    pub active: bool,
    /// The companion already said that a step waits for the person's OK.
    pub told_waiting: bool,
    /// Byte offset inside `AssistantState::streaming` already sent to speech synthesis.
    pub spoken_bytes: usize,
    /// Index into `AssistantState::steps` already forwarded into the turn state.
    pub step_cursor: usize,
}

/// Companion-formatted reply returned by [`AssistantState::take_companion_reply_full`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionReply {
    /// Normalized display text for the wall bubble (never truncated).
    pub text: String,
    /// True when pausing for user approval (`Alert` / `AskedYou`, not `Speaking`).
    pub is_approval: bool,
    /// Remaining portion of the reply not yet dispatched by streaming sentence TTS.
    pub tts_tail: Option<String>,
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

/// Normalizes whitespace for `text` without dropping any characters or words.
#[must_use]
pub fn bubble_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits completed sentences ending with `.`, `!`, or `?` followed by whitespace from `text`
/// starting at `offset`, returning `(new_offset, completed_sentences)`.
fn extract_completed_sentences(text: &str, offset: usize) -> (usize, Vec<String>) {
    let mut cursor = offset.min(text.len());
    if !text.is_char_boundary(cursor) {
        cursor = 0;
    }
    let slice = &text[cursor..];
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut end_byte = None;
    let chars: Vec<(usize, char)> = slice.char_indices().collect();
    for i in 0..chars.len() {
        let (idx, ch) = chars[i];
        if matches!(ch, '.' | '!' | '?') {
            let next_is_ws = chars.get(i + 1).is_some_and(|(_, c)| c.is_whitespace());
            if next_is_ws {
                let finish = idx + ch.len_utf8();
                let sentence = slice[start..finish].trim();
                if !sentence.is_empty() {
                    out.push(sentence.to_string());
                }
                start = finish;
                end_byte = Some(finish);
            }
        }
    }
    let advanced = end_byte.map_or(cursor, |b| cursor + b);
    (advanced, out)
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

    /// Any new progress steps emitted since the previous tick while answering the companion.
    pub fn take_companion_steps(&mut self) -> Vec<(String, String)> {
        if !self.companion.active || self.companion.step_cursor >= self.steps.len() {
            return Vec::new();
        }
        let slice = self.steps[self.companion.step_cursor..].to_vec();
        self.companion.step_cursor = self.steps.len();
        slice
    }

    /// Live partial answer plus any newly completed sentences while streaming an answer.
    pub fn take_companion_stream(&mut self) -> Option<(String, Vec<String>)> {
        if !self.companion.active || !self.running || self.pending_approval.is_some() {
            return None;
        }
        if self.streaming.len() < self.companion.spoken_bytes {
            self.companion.spoken_bytes = 0;
        }
        let trimmed = self.streaming.trim();
        if trimmed.is_empty() {
            return None;
        }
        let (next_offset, sentences) =
            extract_completed_sentences(&self.streaming, self.companion.spoken_bytes);
        self.companion.spoken_bytes = next_offset;
        Some((bubble_text(trimmed), sentences))
    }

    /// Full companion reply metadata (bubble text, approval vs final, unspoken audio tail).
    pub fn take_companion_reply_full(&mut self) -> Option<CompanionReply> {
        if !self.companion.active {
            return None;
        }
        if let Some(pending) = &self.pending_approval {
            if self.companion.told_waiting {
                return None;
            }
            self.companion.told_waiting = true;
            let text = bubble_text(&format!(
                "I need your OK in the Co-Pilot panel: {}",
                pending.summary
            ));
            return Some(CompanionReply {
                tts_tail: Some(text.clone()),
                text,
                is_approval: true,
            });
        }
        if self.running {
            return None;
        }
        let spoken_bytes = self.companion.spoken_bytes;
        self.companion = CompanionRun::default();
        let said = match (&self.last_summary, &self.last_error) {
            (_, Some(why)) => format!("I could not do that: {why}"),
            (Some(summary), None) if !summary.trim().is_empty() => summary.clone(),
            _ => "Done.".to_string(),
        };
        let text = bubble_text(&said);
        let tts_tail = if self.last_error.is_none() && spoken_bytes > 0 {
            let trimmed_raw = said.trim();
            if spoken_bytes < trimmed_raw.len() && trimmed_raw.is_char_boundary(spoken_bytes) {
                let tail = bubble_text(&trimmed_raw[spoken_bytes..]);
                (!tail.is_empty()).then_some(tail)
            } else if trimmed_raw.len() <= spoken_bytes {
                None
            } else {
                Some(text.clone())
            }
        } else {
            Some(text.clone())
        };
        Some(CompanionReply {
            text,
            is_approval: false,
            tts_tail,
        })
    }

    /// What the companion should say about its run, once: that a step waits for the person's
    /// OK, then how the run ended (its answer, or why it stopped).
    pub fn take_companion_reply(&mut self) -> Option<String> {
        self.take_companion_reply_full().map(|r| r.text)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "assistant_companion_tests.rs"]
mod tests;
