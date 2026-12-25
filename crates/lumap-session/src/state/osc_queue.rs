//! Priority-ordered, coalescing OSC queue and refusal tracking.
//!
//! Blackout and cue transport messages (`/show/blackout`, `/cue/go`, `/cue/<id>/go`,
//! `/cue/back`, `/cue/stop`, `/cue/pause`, `/cue/resume`) are kept in a separate priority queue:
//! they are never dropped and always drain before normal parameter messages. Normal faders and
//! state parameters coalesce per address so a flood of updates keeps only the newest value.

use super::Editor;
use lumap_core::params::ParamPatch;
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;

/// Maximum refused OSC sentences kept for the status-bar popup list.
pub const OSC_REFUSED_MAX: usize = 50;

/// One queued OSC patch and its sender address, if received over UDP.
#[derive(Debug, Clone)]
pub struct OscQueued {
    /// Parameter patch to execute.
    pub patch: ParamPatch,
    /// Sender socket address for `/lumap/error` replies.
    pub from: Option<SocketAddr>,
}

/// True for safety and show-transport addresses that must never be dropped or delayed behind
/// fader traffic.
#[must_use]
pub fn is_priority_address(address: &str) -> bool {
    if matches!(
        address,
        "/show/blackout"
            | "/cue/go"
            | "/cue/back"
            | "/cue/stop"
            | "/cue/pause"
            | "/cue/resume"
    ) {
        return true;
    }
    address
        .strip_prefix("/cue/")
        .and_then(|rest| rest.strip_suffix("/go"))
        .is_some_and(|id| !id.is_empty() && !id.contains('/'))
}

/// True when repeated messages to `address` in the same backlog may safely collapse to the
/// newest value. Event messages (notifications, companion speech) keep arrival order.
#[must_use]
fn is_coalesceable(address: &str) -> bool {
    !address.starts_with("/notify") && address != "/companion/say"
}

/// Two-tier queue: un-droppable priority queue plus bounded normal queue with per-address
/// coalescing for faders and state parameters.
#[derive(Debug, Default)]
pub struct OscQueue {
    priority: VecDeque<OscQueued>,
    normal_order: VecDeque<String>,
    normal_latest: HashMap<String, OscQueued>,
    events: VecDeque<OscQueued>,
    /// Total OSC messages refused during this session.
    pub refused_count: u64,
    /// Most recent OSC refusal sentences (capped at [`OSC_REFUSED_MAX`]).
    pub refused_recent: VecDeque<String>,
    /// Detailed refusal reason for the last `control_refused` call.
    pub last_refusal: Option<(String, String)>,
    /// MIDI port the user wants open (kept across unplug/replug until disconnected by hand).
    pub midi_wanted: Option<String>,
    /// Controller status text for the MIDI card (`"Controller unplugged"` / `"Controller back"`).
    pub midi_notice: Option<String>,
}

impl OscQueue {
    /// Enqueues `item`. Returns `true` if an oldest normal message had to be dropped because the
    /// normal queue exceeded `max_normal`.
    pub fn push(&mut self, item: OscQueued, max_normal: usize) -> bool {
        let addr = item.patch.address.to_string();
        if is_priority_address(&addr) {
            self.priority.push_back(item);
            return false;
        }
        if !is_coalesceable(&addr) {
            let dropped = if self.events.len() >= max_normal {
                self.events.pop_front();
                true
            } else {
                false
            };
            self.events.push_back(item);
            return dropped;
        }
        if let Some(slot) = self.normal_latest.get_mut(&addr) {
            *slot = item;
            return false;
        }
        let dropped = if self.normal_latest.len() >= max_normal {
            if let Some(old_addr) = self.normal_order.pop_front() {
                self.normal_latest.remove(&old_addr);
                true
            } else {
                false
            }
        } else {
            false
        };
        self.normal_order.push_back(addr.clone());
        self.normal_latest.insert(addr, item);
        dropped
    }

    /// Drains ALL priority messages first, then up to `normal_budget` normal messages (events
    /// and coalesced faders/parameters).
    pub fn drain_frame(&mut self, normal_budget: usize) -> Vec<OscQueued> {
        let mut out = Vec::with_capacity(self.priority.len() + normal_budget);
        out.extend(self.priority.drain(..));
        let mut remaining = normal_budget;
        while remaining > 0 {
            if let Some(ev) = self.events.pop_front() {
                out.push(ev);
                remaining -= 1;
                continue;
            }
            if let Some(addr) = self.normal_order.pop_front() {
                if let Some(item) = self.normal_latest.remove(&addr) {
                    out.push(item);
                    remaining -= 1;
                }
            } else {
                break;
            }
        }
        out
    }

    /// Total messages currently waiting across priority, event, and coalesced normal queues.
    #[must_use]
    pub fn len(&self) -> usize {
        self.priority.len() + self.events.len() + self.normal_latest.len()
    }

    /// True when no OSC messages are waiting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Formats the refusal summary shown in the status bar and live show status line.
#[must_use]
pub fn refused_summary(count: u64, last: &str) -> String {
    if count == 1 {
        format!("1 OSC message refused. Last: {last}")
    } else {
        format!("{count} OSC messages refused. Last: {last}")
    }
}

impl Editor {
    /// Records one refused OSC message in the session counter and recent list.
    pub(super) fn note_osc_refused(&mut self, reason: String) {
        self.bus.osc_waiting.refused_count = self.bus.osc_waiting.refused_count.saturating_add(1);
        self.bus.osc_waiting.refused_recent.push_back(reason);
        while self.bus.osc_waiting.refused_recent.len() > OSC_REFUSED_MAX {
            self.bus.osc_waiting.refused_recent.pop_front();
        }
    }

    /// Total OSC messages refused during this session.
    #[must_use]
    pub fn osc_refused_count(&self) -> u64 {
        self.bus.osc_waiting.refused_count
    }

    /// Most recent OSC refusal sentence, if any.
    #[must_use]
    pub fn osc_refused_last(&self) -> Option<&str> {
        self.bus.osc_waiting.refused_recent.back().map(String::as_str)
    }

    /// Recent OSC refusal sentences, oldest first (capped at [`OSC_REFUSED_MAX`]).
    #[must_use]
    pub fn osc_refused_recent(&self) -> &VecDeque<String> {
        &self.bus.osc_waiting.refused_recent
    }

    /// Clears the refused OSC counter and recent list.
    pub fn clear_osc_refused(&mut self) {
        self.bus.osc_waiting.refused_count = 0;
        self.bus.osc_waiting.refused_recent.clear();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "osc_queue_tests.rs"]
mod tests;
