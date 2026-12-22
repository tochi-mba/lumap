//! The in-process Co-Pilot runtime: [`AgentLoop`] on a worker thread streaming from the Claude
//! API, with every tool call handed back to the UI thread as a [`ToolJob`] (the editor lives
//! there) and every approval waiting for the person's answer.

use super::assistant::{AssistantEvent, AssistantSidecar, SidecarRequest};
use super::assistant_anthropic::{AnthropicClient, CurlTransport};
use super::assistant_bus::{call_is_mutating, companion_tool_definitions, tool_definitions};
use super::assistant_loop::{
    AgentLoop, Effort, LoopConfig, ModelClient, ModelTurn, PromptMode, ToolCall, ToolExecutor,
    ToolPreview, ToolResult, TurnMessage,
};
use lumap_core::flight::{self, Doing};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};

/// A tool call the worker needs the UI thread to look at or run.
#[derive(Debug)]
pub enum ToolJob {
    /// Dry-run the call and describe it for the approval card.
    Preview {
        /// The call.
        call: ToolCall,
        /// Where the preview goes.
        reply: Sender<ToolPreview>,
    },
    /// Run the (approved) call.
    Execute {
        /// The call.
        call: ToolCall,
        /// Where the result goes.
        reply: Sender<ToolResult>,
    },
}

impl ToolJob {
    /// The call this job is about.
    #[must_use]
    pub fn call(&self) -> &ToolCall {
        match self {
            Self::Preview { call, .. } | Self::Execute { call, .. } => call,
        }
    }
}

/// Makes the model client for a run; given the channel streamed text should go to.
pub type ClientFactory =
    Box<dyn FnMut(Sender<AssistantEvent>) -> Result<Box<dyn ModelClient + Send>, String> + Send>;

/// The default factory: the Claude Messages API through curl, reading `key_slot` then `ANTHROPIC_API_KEY`.
fn anthropic_factory_with_slot(key_slot: Arc<Mutex<Option<String>>>) -> ClientFactory {
    Box::new(move |events: Sender<AssistantEvent>| {
        let key = key_slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut client = AnthropicClient::new(CurlTransport::from_key_or_env(key.as_deref())?);
        client.on_delta(move |t| {
            let _ = events.send(AssistantEvent::Delta {
                text: t.to_string(),
            });
        });
        Ok(Box::new(client) as Box<dyn ModelClient + Send>)
    })
}

/// The default factory: the Claude Messages API through curl, key from `ANTHROPIC_API_KEY`.
#[must_use]
pub fn anthropic_factory() -> ClientFactory {
    anthropic_factory_with_slot(Arc::new(Mutex::new(None)))
}

/// What the run's thread is doing, for the log of a hang.
const ASKING: &str = "talking to Claude";
/// The same while the app looks at a step or takes it.
const STEPPING: &str = "waiting for lumap to take a step";
/// The same while the approval card is up.
const APPROVING: &str = "waiting for a yes or no";

struct ChannelExecutor {
    jobs: Sender<ToolJob>,
    tools: Vec<Value>,
    doing: Arc<Doing>,
}

const EDITOR_GONE: &str = "The Co-Pilot was stopped before this step ran.";

impl ToolExecutor for ChannelExecutor {
    fn tools(&self) -> Vec<Value> {
        self.tools.clone()
    }

    fn preview(&mut self, call: &ToolCall) -> ToolPreview {
        self.doing.now(STEPPING);
        let (reply, rx) = channel();
        let sent = self.jobs.send(ToolJob::Preview {
            call: call.clone(),
            reply,
        });
        let preview = sent
            .ok()
            .and_then(|()| rx.recv().ok())
            .unwrap_or_else(|| ToolPreview {
                refused: Some(EDITOR_GONE.into()),
                ..ToolPreview::default()
            });
        self.doing.now(ASKING);
        preview
    }

    fn is_mutating(&self, call: &ToolCall) -> bool {
        call_is_mutating(call)
    }

    fn execute(&mut self, call: &ToolCall) -> ToolResult {
        self.doing.now(STEPPING);
        let (reply, rx) = channel();
        let sent = self.jobs.send(ToolJob::Execute {
            call: call.clone(),
            reply,
        });
        let result = sent
            .ok()
            .and_then(|()| rx.recv().ok())
            .unwrap_or_else(|| ToolResult {
                tool_use_id: call.id.clone(),
                content: EDITOR_GONE.into(),
                is_error: true,
                attachment: None,
            });
        self.doing.now(ASKING);
        result
    }
}

/// Refuses further model turns once the run was stopped, so a stopped run spends nothing more;
/// the turn in flight is ended by the client itself ([`ModelClient::set_cancel`]).
struct Cancellable {
    inner: Box<dyn ModelClient + Send>,
    cancel: Arc<AtomicBool>,
}

impl ModelClient for Cancellable {
    fn step(
        &mut self,
        system_prompt: &str,
        config: &LoopConfig,
        messages: &[TurnMessage],
        tools: &[Value],
    ) -> Result<ModelTurn, String> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(super::assistant_anthropic::STOPPED.into());
        }
        self.inner.step(system_prompt, config, messages, tools)
    }

    fn set_cancel(&mut self, cancel: Arc<AtomicBool>) {
        self.inner.set_cancel(cancel);
    }

    fn take_spent(&mut self) -> Option<ModelTurn> {
        self.inner.take_spent()
    }
}

/// A stopped run's events, still read for what its last turn cost: `credited` is the run's
/// cost already reported when it was stopped.
struct Stopped {
    events: Receiver<AssistantEvent>,
    credited: f64,
}

/// The in-process Co-Pilot backend (the app's default sidecar).
pub struct NativeSidecar {
    factory: ClientFactory,
    api_key_slot: Arc<Mutex<Option<String>>>,
    events: Option<Receiver<AssistantEvent>>,
    approvals: Option<Sender<bool>>,
    jobs: Option<Receiver<ToolJob>>,
    cancel: Arc<AtomicBool>,
    pending: Vec<AssistantEvent>,
    running: bool,
    /// The run's cost as last reported through `poll`.
    reported_usd: f64,
    stopped: Vec<Stopped>,
    late_usd: f64,
}

impl Default for NativeSidecar {
    fn default() -> Self {
        let slot = Arc::new(Mutex::new(None));
        let factory = anthropic_factory_with_slot(Arc::clone(&slot));
        Self {
            factory,
            api_key_slot: slot,
            events: None,
            approvals: None,
            jobs: None,
            cancel: Arc::new(AtomicBool::new(false)),
            pending: Vec::new(),
            running: false,
            reported_usd: 0.0,
            stopped: Vec::new(),
            late_usd: 0.0,
        }
    }
}

impl NativeSidecar {
    /// A sidecar making its model client with `factory` (tests pass a fake).
    #[must_use]
    pub fn new(factory: ClientFactory) -> Self {
        Self {
            factory,
            api_key_slot: Arc::new(Mutex::new(None)),
            events: None,
            approvals: None,
            jobs: None,
            cancel: Arc::new(AtomicBool::new(false)),
            pending: Vec::new(),
            running: false,
            reported_usd: 0.0,
            stopped: Vec::new(),
            late_usd: 0.0,
        }
    }

    /// Stops the run: the request in flight ends, no step runs, and its events are read on
    /// only for what the turn it was in cost ([`AssistantSidecar::take_late_spend`]).
    fn halt(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.approvals = None;
        self.jobs = None;
        if let Some(events) = self.events.take() {
            self.stopped.push(Stopped {
                events,
                credited: self.reported_usd,
            });
        }
        self.reported_usd = 0.0;
        self.running = false;
    }

    /// Reads stopped runs for their late cost; forgets each once its thread has ended.
    fn drain_stopped(&mut self) {
        let mut late = 0.0;
        self.stopped.retain_mut(|run| loop {
            match run.events.try_recv() {
                Ok(AssistantEvent::Cost { usd, .. }) => {
                    if usd.is_finite() && usd > run.credited {
                        late += usd - run.credited;
                        run.credited = usd;
                    }
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => break true,
                Err(TryRecvError::Disconnected) => break false,
            }
        });
        self.late_usd += late;
    }

    fn start(
        &mut self,
        prompt: String,
        config: LoopConfig,
        mode: PromptMode,
    ) -> Result<(), String> {
        self.halt();
        let (ev_tx, ev_rx) = channel::<AssistantEvent>();
        let client = (self.factory)(ev_tx.clone())?;
        let (ap_tx, ap_rx) = channel::<bool>();
        let (job_tx, job_rx) = channel::<ToolJob>();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut client = Cancellable {
            inner: client,
            cancel: Arc::clone(&cancel),
        };
        client.set_cancel(Arc::clone(&cancel));
        let stop = Arc::clone(&cancel);
        let worker_tools = if mode == PromptMode::Companion {
            companion_tool_definitions()
        } else {
            tool_definitions()
        };
        std::thread::Builder::new()
            .name("lumap-copilot".into())
            .spawn(move || {
                let doing = Arc::new(flight::thread("Co-Pilot", ASKING));
                let mut exec = ChannelExecutor {
                    jobs: job_tx,
                    tools: worker_tools,
                    doing: Arc::clone(&doing),
                };
                let approve = |_: &str, _: &str, _: bool| {
                    doing.now(APPROVING);
                    let yes = !stop.load(Ordering::Relaxed) && ap_rx.recv().unwrap_or(false);
                    doing.now(ASKING);
                    yes
                };
                let sink = ev_tx;
                AgentLoop::new(config).run_streaming(
                    &prompt,
                    mode,
                    &mut client,
                    &mut exec,
                    approve,
                    &mut |ev| {
                        let _ = sink.send(ev.clone());
                    },
                );
            })
            .map_err(|e| format!("cannot start the Co-Pilot: {e}"))?;
        self.events = Some(ev_rx);
        self.approvals = Some(ap_tx);
        self.jobs = Some(job_rx);
        self.cancel = cancel;
        self.running = true;
        Ok(())
    }
}

impl AssistantSidecar for NativeSidecar {
    fn send(&mut self, req: SidecarRequest) -> Result<(), String> {
        match req {
            SidecarRequest::Start {
                prompt,
                model,
                max_budget_usd,
                allow_photos,
                read_only,
                effort,
                fix_scan,
                notes_file,
                companion,
                system_prompt,
                history,
                max_turns,
                max_tokens,
                api_key,
            } => {
                *self
                    .api_key_slot
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = api_key;
                let config = LoopConfig {
                    model,
                    effort: effort
                        .as_deref()
                        .and_then(|e| Effort::parse_effort(e).ok())
                        .unwrap_or_default(),
                    max_budget_usd,
                    allow_photos: if companion { false } else { allow_photos },
                    read_only,
                    notes_file: if companion {
                        None
                    } else {
                        notes_file.map(Into::into)
                    },
                    notes_book: if companion {
                        None
                    } else {
                        crate::consents::default_dir()
                    },
                    max_turns,
                    max_tokens,
                    system_prompt,
                    history,
                };
                let mode = if companion {
                    PromptMode::Companion
                } else if fix_scan {
                    PromptMode::FixScan
                } else {
                    PromptMode::Chat
                };
                self.start(prompt, config, mode)
            }
            SidecarRequest::Approve { allow, .. } => match &self.approvals {
                Some(tx) => tx
                    .send(allow)
                    .map_err(|_| "The Co-Pilot run has already ended.".to_string()),
                None => Err("No Co-Pilot run is waiting for an answer.".into()),
            },
            SidecarRequest::Stop => {
                if self.running {
                    self.pending.push(AssistantEvent::Error(
                        super::assistant_anthropic::STOPPED.into(),
                    ));
                }
                self.halt();
                Ok(())
            }
        }
    }

    fn poll(&mut self) -> Vec<AssistantEvent> {
        let mut out = std::mem::take(&mut self.pending);
        if let Some(rx) = &self.events {
            while let Ok(ev) = rx.try_recv() {
                match &ev {
                    AssistantEvent::Done { .. } | AssistantEvent::Error(_) => self.running = false,
                    AssistantEvent::Cost { usd, .. } if usd.is_finite() => self.reported_usd = *usd,
                    _ => {}
                }
                out.push(ev);
            }
        }
        self.drain_stopped();
        out
    }

    fn take_late_spend(&mut self) -> f64 {
        self.drain_stopped();
        std::mem::take(&mut self.late_usd)
    }

    fn is_running(&self) -> bool {
        self.running
    }

    fn take_tool_jobs(&mut self) -> Vec<ToolJob> {
        let mut out = Vec::new();
        if let Some(rx) = &self.jobs {
            while let Ok(job) = rx.try_recv() {
                out.push(job);
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "assistant_native_tests.rs"]
mod tests;
