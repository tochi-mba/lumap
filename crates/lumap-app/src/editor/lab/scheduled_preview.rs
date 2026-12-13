//! Queue of dark-hour scheduled wall previews (`POST /lab/preview/schedule`).
//!
//! Clients can schedule a preview for a target local hour (defaulting to dark hours `21:00`) with
//! exposure locking and settle duration. Items stay listed in `/lab/state.scheduled_previews` and
//! become due when the current local hour enters the dark-hour window for the requested hour.

use super::LumapApp;
use lumap_control::lab::{Pending, Reply};
pub use lumap_session::lab::scheduled_preview::{ScheduledPreview, ScheduledPreviewQueue};
use serde_json::json;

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
