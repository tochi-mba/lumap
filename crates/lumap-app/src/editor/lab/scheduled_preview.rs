//! `POST /lab/preview/schedule`: a dark-hour wall preview for later. Not run yet.
//!
//! The route still parses and checks its body, so a malformed request is told what is wrong, but
//! the editor answers `501`: nothing would take a scheduled item and run it, and saying ok would
//! promise a picture that is never taken. Until it is wired, call `POST /lab/preview` once the
//! room is dark.

use lumap_control::lab::{Pending, Reply};

/// What the editor answers a scheduled preview.
pub(crate) const NOT_RUN_YET: &str =
    "Scheduled previews are not run yet: call POST /lab/preview once the room is dark.";

/// Refuses a `POST /lab/preview/schedule` request with `501`.
pub(crate) fn refuse(pending: Pending) {
    pending.reply(Reply::Error(501, NOT_RUN_YET.into()));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use eframe::egui;
    use lumap_core::project::demo_project;
    use std::time::Instant;

    #[test]
    fn a_scheduled_preview_is_answered_501_through_the_route_and_the_frame_step() {
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        let ctx = egui::Context::default();
        let request = lumap_control::lab::route(
            "POST",
            "/lab/preview/schedule",
            br#"{"projector":"left","hour":21,"lock_exposure":true,"seconds":1.2}"#,
        )
        .unwrap();
        let rx = app.lab.submit(request);
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(&mut app, &ctx, Instant::now());
        app.lab = lab;
        match rx.try_recv().unwrap() {
            Reply::Error(status, why) => {
                assert_eq!(status, 501);
                assert_eq!(why, NOT_RUN_YET);
            }
            other => panic!("expected 501, got {other:?}"),
        }

        // And nothing claims a queued one.
        let rx = app.lab.submit(lumap_control::lab::LabRequest::State);
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(&mut app, &ctx, Instant::now());
        app.lab = lab;
        let Reply::Json(state) = rx.try_recv().unwrap() else {
            panic!("expected the state as JSON");
        };
        assert!(state.get("scheduled_previews").is_none(), "{state}");
    }
}
