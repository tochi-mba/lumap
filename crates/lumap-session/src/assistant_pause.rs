//! **Pause** for lumap's own Co-Pilot. Every step of a run comes to the editor through
//! [`AssistantState::service_tools`], and that is where it is refused. Pressing Pause ends the run
//! that is going, with its approval card, the steps that wait and the questions that wait; none of
//! it runs on Resume. A question asked while paused is still answered: only a change is refused.
//! A note is written by the run's own thread, and only after a yes to its card: that yes is not
//! taken while paused.

use super::assistant::{AssistantState, ToolJob};
use super::assistant_bus::COMMAND_TOOL;
use super::assistant_loop::{ToolPreview, ToolResult};

/// Said in the Co-Pilot's own panel, and by the companion, when Pause ended a run.
pub const RUN_PAUSED: &str =
    "You paused the programs at this computer, so the Co-Pilot stopped here. What was left is \
     dropped and will not run on Resume. What it had done stays: Undo Co-Pilot changes takes it \
     back.";

/// Said when a yes to one of its cards comes while it is paused.
pub const NOT_WHILE_PAUSED: &str =
    "The Co-Pilot is paused. Press Resume first, then answer this card.";

/// What a step that would change something is told while paused.
const STEP_REFUSED: &str =
    "Paused at the editor: the person paused every program, you included. This was not done and \
     will not run later. Do not try again; tell the person to press Resume and ask you again.";

impl AssistantState {
    /// True while a person has the programs paused.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Pauses the Co-Pilot or lets it go on. Pausing ends the run that is going and drops what
    /// waits, and says so in its panel.
    pub fn set_paused(&mut self, paused: bool) {
        if std::mem::replace(&mut self.paused, paused) || !paused {
            return;
        }
        let at_work = self.running
            || self.pending_approval.is_some()
            || !self.waiting.is_empty()
            || !self.queued_prompts.is_empty();
        if at_work {
            self.stop();
            self.record_phone_event("error", "Paused", RUN_PAUSED);
            self.last_error = Some(RUN_PAUSED.into());
        }
    }

    /// `job` when it may go on. While paused a command, tried or run, is refused here and its
    /// caller answered.
    pub(crate) fn unless_paused(&self, job: ToolJob) -> Option<ToolJob> {
        if !self.paused || job.call().name != COMMAND_TOOL {
            return Some(job);
        }
        match job {
            ToolJob::Preview { reply, .. } => {
                let _ = reply.send(ToolPreview {
                    refused: Some(STEP_REFUSED.into()),
                    ..ToolPreview::default()
                });
            }
            ToolJob::Execute { call, reply } => {
                let _ = reply.send(ToolResult {
                    tool_use_id: call.id,
                    content: STEP_REFUSED.into(),
                    is_error: true,
                    attachment: None,
                });
            }
        }
        None
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::assistant::{AssistantEvent, AssistantSidecar, PendingApproval, SidecarRequest};
    use crate::assistant_loop::ToolCall;
    use crate::settings::AssistantSettings;
    use crate::state::Editor;
    use lumap_core::project::demo_project;
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::{Arc, Mutex};

    type Jobs = Arc<Mutex<Vec<ToolJob>>>;

    /// A run whose steps the test hands over.
    struct Hands(Jobs);

    impl AssistantSidecar for Hands {
        fn send(&mut self, _: SidecarRequest) -> Result<(), String> {
            Ok(())
        }
        fn poll(&mut self) -> Vec<AssistantEvent> {
            Vec::new()
        }
        fn is_running(&self) -> bool {
            true
        }
        fn take_tool_jobs(&mut self) -> Vec<ToolJob> {
            std::mem::take(&mut self.0.lock().unwrap())
        }
    }

    fn opacity(to: f64) -> ToolCall {
        ToolCall {
            id: "c1".into(),
            name: COMMAND_TOOL.into(),
            input: serde_json::json!({"command": {
                "cmd": "set_param", "address": "/surface/logo/opacity", "value": to
            }}),
        }
    }

    fn step(jobs: &Jobs, to: f64) -> Receiver<ToolResult> {
        let (reply, answer) = channel();
        let call = opacity(to);
        jobs.lock().unwrap().push(ToolJob::Execute { call, reply });
        answer
    }

    /// Without the drop the waiting step runs as soon as the person is done, paused or not.
    #[test]
    fn pause_drops_what_waits_refuses_what_comes_and_resume_brings_nothing_back() {
        let mut e = Editor::new(demo_project(), None);
        let settings = AssistantSettings::default();
        let jobs = Jobs::default();
        let mut s = AssistantState::default();
        s.set_sidecar(Box::new(Hands(Arc::clone(&jobs))));
        let before = e.project.clone();
        s.running = true;
        s.queued_prompts.push_back("and then this".into());
        s.pending_approval = Some(PendingApproval {
            id: "c0".into(),
            action: "a".into(),
            summary: "b".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        });
        let waits = step(&jobs, 0.2);
        s.service_tools(&mut e, &settings, 0.0, Some("dragging"));
        assert_eq!(s.waiting.len(), 1);

        s.set_paused(true);
        assert!(waits.recv().is_err(), "dropped");
        assert!(s.waiting.is_empty() && s.queued_prompts.is_empty());
        assert!(s.pending_approval.is_none() && !s.running);
        assert_eq!(s.last_error.as_deref(), Some(RUN_PAUSED));

        let refused = step(&jobs, 0.3);
        let (reply, tried) = channel();
        let call = opacity(0.4);
        jobs.lock().unwrap().push(ToolJob::Preview { call, reply });
        let (reply, look) = channel();
        let call = ToolCall {
            id: "q".into(),
            name: crate::assistant_bus::QUERY_TOOL.into(),
            input: serde_json::json!({"query": {"query": "ambient"}}),
        };
        jobs.lock().unwrap().push(ToolJob::Execute { call, reply });
        let done = s.service_tools(&mut e, &settings, 0.0, None);
        let refused = refused.try_recv().unwrap();
        assert!(refused.is_error && refused.content.contains("Paused at the editor"));
        assert!(tried.try_recv().unwrap().refused.is_some(), "no card");
        let look = look.try_recv().unwrap();
        assert!(!look.content.contains("Paused"), "it may look");
        assert_eq!(done.len(), 1);

        s.set_paused(false);
        s.service_tools(&mut e, &settings, 0.0, None);
        assert_eq!(e.project, before);
        let after = step(&jobs, 0.5);
        s.service_tools(&mut e, &settings, 0.0, None);
        assert!(!after.try_recv().unwrap().is_error);
    }

    #[test]
    fn a_pause_with_nothing_under_way_says_nothing_and_a_yes_waits_for_resume() {
        let mut s = AssistantState::default();
        s.set_paused(true);
        assert_eq!(s.last_error, None);
        s.pending_approval = Some(PendingApproval {
            id: "note".into(),
            action: "save_note".into(),
            summary: "b".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        });
        s.decide_approval(true, false);
        assert!(s.pending_approval.is_some());
        assert_eq!(s.last_error.as_deref(), Some(NOT_WHILE_PAUSED));
    }
}
