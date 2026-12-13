//! Queue of dark-hour scheduled wall previews (`POST /lab/preview/schedule`).

use serde_json::{json, Value};

/// A single dark-hour preview queued for unattended wall capture.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledPreview {
    /// Monotonic identifier within this session.
    pub id: u64,
    /// Target projector (output) id.
    pub projector: String,
    /// Target local hour (`0..=23`) when the preview becomes due.
    pub hour: u8,
    /// Whether to lock camera exposure during capture.
    pub lock_exposure: bool,
    /// Settle wait before capture, in seconds.
    pub seconds: f64,
}

/// Queue of pending [`ScheduledPreview`] entries exposed through `/lab/state`.
#[derive(Debug, Clone, Default)]
pub struct ScheduledPreviewQueue {
    entries: Vec<ScheduledPreview>,
    next_id: u64,
}

impl ScheduledPreviewQueue {
    /// Appends a new scheduled preview and returns a copy of it.
    pub fn enqueue(
        &mut self,
        projector: String,
        hour: u8,
        lock_exposure: bool,
        seconds: f64,
    ) -> ScheduledPreview {
        self.next_id = self.next_id.saturating_add(1);
        let item = ScheduledPreview {
            id: self.next_id,
            projector,
            hour,
            lock_exposure,
            seconds,
        };
        self.entries.push(item.clone());
        item
    }

    /// Returns `true` when `current_hour` is inside the scheduled window for `target_hour`.
    #[must_use]
    pub fn due_now(target_hour: u8, current_hour: u8) -> bool {
        if current_hour == target_hour {
            return true;
        }
        if target_hour >= 18 {
            current_hour >= target_hour || current_hour < 6
        } else {
            current_hour >= target_hour && current_hour < 12
        }
    }

    /// Removes and returns every queued preview that is due at `current_hour`.
    pub fn take_due(&mut self, current_hour: u8) -> Vec<ScheduledPreview> {
        let mut due = Vec::new();
        let mut keep = Vec::with_capacity(self.entries.len());
        for item in self.entries.drain(..) {
            if Self::due_now(item.hour, current_hour) {
                due.push(item);
            } else {
                keep.push(item);
            }
        }
        self.entries = keep;
        due
    }

    /// Serializes queued previews for `GET /lab/state` (`scheduled_previews`).
    #[must_use]
    pub fn list_json(&self) -> Vec<Value> {
        self.entries
            .iter()
            .map(|e| {
                json!({
                    "id": e.id,
                    "projector": e.projector,
                    "hour": e.hour,
                    "lock_exposure": e.lock_exposure,
                    "seconds": e.seconds,
                })
            })
            .collect()
    }
}
