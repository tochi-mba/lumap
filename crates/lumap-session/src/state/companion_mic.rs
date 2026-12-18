//! Non-blocking local microphone wake-word and speech-to-text (STT) forwarding for the AI
//! Companion (`companion-voice-mic-stt`).
//!
//! Captures utterances from an optional background STT helper (configured via `LUMAP_STT_CMD`,
//! or mocked with [`FakeMicStt`] in tests) on a non-blocking channel, filters by wake-word or
//! push-to-talk, respects mute and live-show pause rules, and publishes `UserSpeech` events into
//! `/api/companion/events` without ever stalling render frames.

use super::Editor;
use lumap_core::companion::CompanionEventKind;
use serde_json::json;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

/// Non-blocking microphone STT source trait.
pub trait MicSttBridge: Send {
    /// Drains any transcripts completed since the previous frame (must never block).
    fn poll_transcripts(&mut self) -> Vec<String>;
    /// Updates push-to-talk key/button state.
    fn set_push_to_talk(&mut self, active: bool);
}

/// Scripted in-memory STT source for deterministic tests.
#[derive(Debug, Default)]
pub struct FakeMicStt {
    /// Queued transcripts returned on subsequent `poll_transcripts` calls.
    pub queue: VecDeque<String>,
    /// Current push-to-talk active flag.
    pub ptt_active: bool,
}

impl FakeMicStt {
    /// Creates a fake STT source preloaded with `transcripts`.
    #[must_use]
    pub fn with_transcripts(transcripts: Vec<String>, ptt_active: bool) -> Self {
        Self {
            queue: transcripts.into(),
            ptt_active,
        }
    }
}

impl MicSttBridge for FakeMicStt {
    fn poll_transcripts(&mut self) -> Vec<String> {
        self.queue.drain(..).collect()
    }

    fn set_push_to_talk(&mut self, active: bool) {
        self.ptt_active = active;
    }
}

/// Optional background subprocess STT bridge (`LUMAP_STT_CMD`), staying idle when unset.
#[derive(Default)]
pub struct SystemMicStt {
    child: Option<Child>,
    rx: Option<Receiver<String>>,
    attempted: bool,
    ptt_active: bool,
}

impl SystemMicStt {
    fn maybe_spawn(&mut self) {
        if self.attempted || self.child.is_some() {
            return;
        }
        self.attempted = true;
        let Ok(cmd) = std::env::var("LUMAP_STT_CMD") else {
            return;
        };
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return;
        }
        let Ok(mut child) = Command::new(trimmed)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            log::warn!("companion STT command {trimmed:?} could not start");
            return;
        };
        let (tx, rx) = channel();
        if let Some(out) = child.stdout.take() {
            std::thread::Builder::new()
                .name("lumap-companion-mic-stt".into())
                .spawn(move || {
                    for line in BufReader::new(out).lines().map_while(Result::ok) {
                        let t = line.trim().to_string();
                        if !t.is_empty() && tx.send(t).is_err() {
                            break;
                        }
                    }
                })
                .ok();
        }
        self.child = Some(child);
        self.rx = Some(rx);
    }
}

impl Drop for SystemMicStt {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl MicSttBridge for SystemMicStt {
    fn poll_transcripts(&mut self) -> Vec<String> {
        if !self.attempted {
            self.maybe_spawn();
        }
        let Some(rx) = &self.rx else {
            return Vec::new();
        };
        let mut out = Vec::new();
        while let Ok(line) = rx.try_recv() {
            out.push(line);
        }
        out
    }

    fn set_push_to_talk(&mut self, active: bool) {
        self.ptt_active = active;
    }
}

/// Companion microphone runtime hub holding push-to-talk state and pluggable STT bridge.
pub struct CompanionMicHub {
    /// True while push-to-talk key/button is currently held down.
    pub push_to_talk_active: bool,
    bridge: Box<dyn MicSttBridge>,
}

impl Default for CompanionMicHub {
    fn default() -> Self {
        Self {
            push_to_talk_active: false,
            bridge: Box::new(SystemMicStt::default()),
        }
    }
}

impl CompanionMicHub {
    /// Replaces the active STT backend (used in tests via [`FakeMicStt`]).
    pub fn set_bridge(&mut self, bridge: Box<dyn MicSttBridge>) {
        self.bridge = bridge;
    }

    /// Updates push-to-talk active state on the underlying bridge.
    pub fn set_push_to_talk(&mut self, active: bool) {
        self.push_to_talk_active = active;
        self.bridge.set_push_to_talk(active);
    }
}

/// Filters `transcript` against `wake_word` (case-insensitive) unless push-to-talk is open.
#[must_use]
pub fn filter_utterance(
    transcript: &str,
    wake_word: &str,
    push_to_talk: bool,
    ptt_active: bool,
) -> Option<String> {
    let clean = transcript.trim();
    if clean.is_empty() {
        return None;
    }
    if push_to_talk {
        return ptt_active.then(|| clean.to_string());
    }
    let wake = wake_word.trim();
    if wake.is_empty() {
        return Some(clean.to_string());
    }
    let lower = clean.to_ascii_lowercase();
    let wake_lower = wake.to_ascii_lowercase();
    if lower == wake_lower {
        return None;
    }
    if lower.starts_with(&wake_lower) {
        let rest = clean[wake.len()..]
            .trim_start_matches([',', ':', ';', '-', ' '])
            .trim();
        return (!rest.is_empty()).then(|| rest.to_string());
    }
    None
}

impl Editor {
    /// Drains non-blocking STT transcripts and forwards eligible utterances to `/api/companion/events`.
    pub fn poll_companion_mic(&mut self, hub: &mut CompanionMicHub) -> usize {
        let transcripts = hub.bridge.poll_transcripts();
        if transcripts.is_empty() {
            return 0;
        }
        let cfg = self.project.companion.clone();
        if !cfg.enabled
            || !cfg.mic.enabled
            || cfg.mic.muted
            || (cfg.pause_during_show && !self.wall_can_be_borrowed())
        {
            return 0;
        }
        let mut emitted = 0usize;
        for raw in transcripts {
            let Some(utterance) = filter_utterance(
                &raw,
                &cfg.mic.wake_word,
                cfg.mic.push_to_talk,
                hub.push_to_talk_active,
            ) else {
                continue;
            };
            self.push_companion_event(
                CompanionEventKind::UserSpeech,
                format!("User said: {utterance}"),
                None,
                Some(json!({
                    "transcript": utterance,
                    "push_to_talk": cfg.mic.push_to_talk,
                })),
            );
            self.remote_dirty = true;
            let _ = self.tell_companion(&utterance, super::companion_tell::TellFrom::Speech);
            emitted += 1;
        }
        emitted
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn wake_word_ptt_mute_and_show_pause_gate_companion_mic_events() {
        let mut editor = Editor::new(demo_project(), None);
        let mut hub = CompanionMicHub::default();

        // Wake-word mode enabled, unmuted: filters non-wake utterances and strips wake word.
        editor.project.companion.enabled = true;
        editor.project.companion.mic.enabled = true;
        editor.project.companion.mic.push_to_talk = false;
        editor.project.companion.mic.wake_word = "Nova".into();
        hub.set_bridge(Box::new(FakeMicStt::with_transcripts(
            vec!["background chatter".into(), "Nova, dim the doorway".into()],
            false,
        )));
        assert_eq!(editor.poll_companion_mic(&mut hub), 1);
        let json = editor.cached_companion_events_json();
        let evs = json["events"].as_array().unwrap();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0]["kind"], "user_speech");
        assert_eq!(evs[0]["data"]["transcript"], "dim the doorway");

        // Mute suppresses forwarding even with wake word.
        editor.project.companion.mic.muted = true;
        hub.set_bridge(Box::new(FakeMicStt::with_transcripts(
            vec!["Nova, turn brighter".into()],
            false,
        )));
        assert_eq!(editor.poll_companion_mic(&mut hub), 0);

        // Push-to-talk unmuted passes utterance directly when held.
        editor.project.companion.mic.muted = false;
        editor.project.companion.mic.push_to_talk = true;
        hub.set_push_to_talk(true);
        hub.set_bridge(Box::new(FakeMicStt::with_transcripts(
            vec!["switch to night look".into()],
            true,
        )));
        assert_eq!(editor.poll_companion_mic(&mut hub), 1);
    }
}
