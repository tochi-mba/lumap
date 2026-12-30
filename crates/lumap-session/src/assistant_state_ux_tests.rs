use super::super::{AssistantEvent, AssistantSidecar, AssistantState, SidecarRequest};
use crate::assistant_errors::{
    daily_cap_reached_sentence, MAX_QUEUED_PROMPTS, QUEUE_FULL_SENTENCE,
};
use crate::settings::AssistantSettings;
use crate::state::Editor;
use lumap_core::project::demo_project;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

struct RecordingSidecar {
    sent: Arc<Mutex<Vec<SidecarRequest>>>,
    replies: VecDeque<Vec<AssistantEvent>>,
    outbox: VecDeque<AssistantEvent>,
    running: bool,
}

impl RecordingSidecar {
    fn new(sent: Arc<Mutex<Vec<SidecarRequest>>>, replies: Vec<Vec<AssistantEvent>>) -> Self {
        Self {
            sent,
            replies: replies.into(),
            outbox: VecDeque::new(),
            running: false,
        }
    }
}

impl AssistantSidecar for RecordingSidecar {
    fn send(&mut self, req: SidecarRequest) -> Result<(), String> {
        if let Ok(mut log) = self.sent.lock() {
            log.push(req.clone());
        }
        if matches!(req, SidecarRequest::Start { .. }) {
            self.running = true;
            if let Some(evs) = self.replies.pop_front() {
                for ev in evs {
                    if matches!(ev, AssistantEvent::Done { .. } | AssistantEvent::Error(_)) {
                        self.running = false;
                    }
                    self.outbox.push_back(ev);
                }
            }
        } else if matches!(req, SidecarRequest::Stop) {
            self.running = false;
        }
        Ok(())
    }

    fn poll(&mut self) -> Vec<AssistantEvent> {
        self.outbox.drain(..).collect()
    }

    fn is_running(&self) -> bool {
        self.running
    }
}

#[test]
fn follow_up_keeps_conversation_history_until_new_chat() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut assistant = AssistantState::default();
    assistant.set_sidecar(Box::new(RecordingSidecar::new(
        Arc::clone(&sent),
        vec![
            vec![AssistantEvent::Done {
                summary: "Logo is on wall-left.".into(),
            }],
            vec![AssistantEvent::Done {
                summary: "Dimmed it to 50%.".into(),
            }],
            vec![AssistantEvent::Done {
                summary: "Fresh answer.".into(),
            }],
        ],
    )));

    assistant.start_run(&editor, &settings, "Where is the logo?".into());
    assert_eq!(assistant.conversation.len(), 2);

    assistant.start_run(&editor, &settings, "Dim it to half.".into());
    let second_history = sent.lock().ok().and_then(|log| match log.get(1) {
        Some(SidecarRequest::Start { history, .. }) => Some(history.clone()),
        _ => None,
    });
    let second_history = second_history.unwrap_or_default();
    assert_eq!(second_history.len(), 2);
    assert_eq!(second_history[0].content, "Where is the logo?");
    assert_eq!(second_history[1].content, "Logo is on wall-left.");
    assert_eq!(assistant.conversation.len(), 4);

    assistant.new_chat();
    assert!(assistant.conversation.is_empty());
    assert!(assistant.steps.is_empty());

    assistant.start_run(&editor, &settings, "Start over".into());
    let third_history = sent.lock().ok().and_then(|log| match log.get(2) {
        Some(SidecarRequest::Start { history, .. }) => Some(history.clone()),
        _ => None,
    });
    assert!(third_history.unwrap_or_default().is_empty());
}

#[test]
fn copilot_daily_cap_stops_run_with_plain_words() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings {
        copilot_day_limit_usd: 0.50,
        ..AssistantSettings::default()
    };
    let mut assistant = AssistantState {
        copilot_today_cost_usd: 0.50,
        ..AssistantState::default()
    };
    assistant.start_run(&editor, &settings, "Check the stage".into());
    assert!(!assistant.running);
    assert_eq!(
        assistant.last_error.as_deref(),
        Some(daily_cap_reached_sentence(0.50, 0.50).as_str())
    );
}

#[test]
fn prompt_queue_is_bounded_to_max_queued_prompts() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut assistant = AssistantState::default();
    assistant.set_sidecar(Box::new(RecordingSidecar::new(sent, vec![])));
    assistant.start_run(&editor, &settings, "First".into());
    for i in 0..MAX_QUEUED_PROMPTS {
        assistant.start_run(&editor, &settings, format!("Queued {i}"));
    }
    assert_eq!(assistant.queued_prompts.len(), MAX_QUEUED_PROMPTS);
    assistant.start_run(&editor, &settings, "One too many".into());
    assert_eq!(assistant.queued_prompts.len(), MAX_QUEUED_PROMPTS);
    assert_eq!(assistant.last_error.as_deref(), Some(QUEUE_FULL_SENTENCE));
}

#[test]
fn design_from_prompt_requires_approval_and_is_undoable() {
    let mut editor = Editor::new(demo_project(), None);
    let before_cues = editor.project.cues.len();
    let before_sources = editor.project.sources.len();
    let mut assistant = AssistantState::default();

    assistant.request_design(&editor, "calm ocean evening");
    assert!(assistant.pending_design.is_some());
    assert_eq!(editor.project.cues.len(), before_cues);
    assert_eq!(editor.project.sources.len(), before_sources);

    let applied = assistant.apply_pending_design(&mut editor);
    assert!(applied.is_ok());
    assert!(assistant.pending_design.is_none());
    assert!(assistant.design_card.is_some());
    assert_eq!(editor.project.cues.len(), before_cues + 3);
    assert!(assistant.can_undo(&editor));

    let undone = assistant.undo_changes(&mut editor);
    assert_eq!(undone, 1);
    assert_eq!(editor.project.cues.len(), before_cues);
    assert_eq!(editor.project.sources.len(), before_sources);
}

#[test]
fn wrong_key_and_offline_errors_translate_to_plain_english() {
    let editor = Editor::new(demo_project(), None);
    let settings = AssistantSettings::default();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut assistant = AssistantState::default();
    assistant.set_sidecar(Box::new(RecordingSidecar::new(
        Arc::clone(&sent),
        vec![
            vec![AssistantEvent::Error(
                "authentication_error: invalid x-api-key".into(),
            )],
            vec![AssistantEvent::Error(
                "could not reach the Claude API: curl: (6) Could not resolve host".into(),
            )],
        ],
    )));

    assistant.start_run(&editor, &settings, "Hi".into());
    let auth_err = assistant.last_error.clone().unwrap_or_default();
    assert!(!auth_err.contains("authentication_error"));
    assert!(auth_err.contains("Try again"));

    assistant.start_run(&editor, &settings, "Hi again".into());
    let offline_err = assistant.last_error.clone().unwrap_or_default();
    assert!(!offline_err.contains("curl"));
    assert!(!assistant.last_try_ok);
    assert!(offline_err.contains("internet connection"));
    assert!(offline_err.contains("Try again"));
}
