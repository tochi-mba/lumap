//! Queue of dark-hour scheduled wall previews (`POST /lab/preview/schedule`).
//!
//! Clients can schedule a preview for a target local hour (defaulting to dark hours `21:00`) with
//! exposure locking and settle duration. Items stay listed in `/lab/state.scheduled_previews` and
//! become due when the current local hour enters the dark-hour window for the requested hour.

use super::LumapApp;
use lumap_control::lab::{Pending, Reply};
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
    ///
    /// Evening dark-hour schedules (`target_hour >= 18`) remain due across midnight through `05:59`
    /// so an overnight run that slips past `00:00` still captures the wall.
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

/// Validates and enqueues a `POST /lab/preview/schedule` request.
pub(crate) fn handle_request(
    queue: &mut ScheduledPreviewQueue,
    app: &LumapApp,
    pending: Pending,
    projector: &str,
    hour: u8,
    lock_exposure: bool,
    seconds: f64,
) {
    if app.editor.project.output(projector).is_none() {
        pending.reply(Reply::Error(404, format!("No projector {projector}.")));
        return;
    }
    let entry = queue.enqueue(projector.to_string(), hour, lock_exposure, seconds);
    pending.reply(Reply::Json(json!({
        "ok": true,
        "scheduled": {
            "id": entry.id,
            "projector": entry.projector,
            "hour": entry.hour,
            "lock_exposure": entry.lock_exposure,
            "seconds": entry.seconds,
        },
        "queued": queue.list_json().len(),
    })));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_hour_due_check_handles_midnight_wrap() {
        assert!(ScheduledPreviewQueue::due_now(22, 22));
        assert!(ScheduledPreviewQueue::due_now(21, 23));
        assert!(ScheduledPreviewQueue::due_now(21, 1));
        assert!(!ScheduledPreviewQueue::due_now(22, 14));
        assert!(!ScheduledPreviewQueue::due_now(21, 8));
        assert!(ScheduledPreviewQueue::due_now(2, 4));
        assert!(!ScheduledPreviewQueue::due_now(2, 23));
    }

    #[test]
    fn enqueue_list_and_take_due() {
        let mut q = ScheduledPreviewQueue::default();
        let a = q.enqueue("left".into(), 22, true, 1.2);
        assert_eq!(a.id, 1);
        q.enqueue("right".into(), 10, false, 1.5);
        assert_eq!(q.list_json().len(), 2);

        let due_night = q.take_due(23);
        assert_eq!(due_night.len(), 1);
        assert_eq!(due_night[0].projector, "left");
        assert_eq!(q.list_json().len(), 1);

        let due_morning = q.take_due(11);
        assert_eq!(due_morning.len(), 1);
        assert_eq!(due_morning[0].projector, "right");
        assert!(q.list_json().is_empty());
    }
}
