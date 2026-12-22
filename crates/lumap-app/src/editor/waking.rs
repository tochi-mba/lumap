//! The show clock of the app: moved once a frame, and not over the time the computer slept.

use super::LumapApp;
use std::time::Instant;

impl LumapApp {
    /// Moves the show clock, and all that goes by it, to the frame that began at `now`. The
    /// rules are in [`lumap_core::show_clock`].
    pub(super) fn move_show_clock(&mut self, now: Instant) {
        let real = now.saturating_duration_since(self.started).as_secs_f64();
        self.show_clock
            .tick(real, self.editor.heard_since_last_frame());
        let time = self.show_clock.time();
        self.editor.sources.set_time(time);
        self.editor.woke_after(self.show_clock.missed(), time);
    }
}

#[cfg(test)]
mod tests {
    use crate::editor::ui_tests::app;
    use crate::editor::Editor;
    use lumap_core::playlist::PlaylistEntry;
    use lumap_core::project::demo_project;
    use std::time::Duration;

    #[test]
    fn looks_and_a_setlists_countdown_go_on_where_they_were_after_a_sleep() {
        let mut app = app(Editor::new(demo_project(), None));
        let mut entry = PlaylistEntry::new("friday.lumap.toml");
        entry.countdown_seconds = 60.0;
        app.panels.playlist.playlist.add_entry(entry);
        let t0 = app.started + Duration::from_secs(1);
        app.move_show_clock(t0);
        app.run_playlist_action(crate::editor::playlist::PlaylistAction::PlayFrom(0), t0);
        app.show_clock.expect_a_frame();
        let awake = t0 + Duration::from_secs(1);
        app.move_show_clock(awake);
        app.tick_playlist(awake);
        let before = app.editor.sources.time();

        app.show_clock.expect_a_frame();
        let woken = awake + Duration::from_hours(1);
        app.move_show_clock(woken);
        app.tick_playlist(woken);
        let moved = app.editor.sources.time() - before;
        assert!(moved > 0.0 && moved < 0.1, "looks moved by {moved} s");
        let left = app.editor.setlist_countdown.as_ref().map(|c| c.0);
        assert!(
            left.is_some_and(|left| left > 58.0 && left < 59.5),
            "{left:?}: the hour asleep is no part of the countdown"
        );
    }
}
