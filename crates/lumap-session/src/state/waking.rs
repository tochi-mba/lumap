//! What the editor does when the show clock did not count some of the time: the computer slept,
//! or lumap was held up. Which clocks stand still and which follow the clock on the wall is
//! decided in [`lumap_core::show_clock`]; this moves the ends of those that follow the wall.

use super::notify::with_manners_mut;
use super::Editor;
use lumap_core::show_clock::{sooner, stood_for, LONGEST_FRAME};

impl Editor {
    /// How far the song that sounds has played on since the last frame, in seconds. `None` while
    /// no song is heard.
    #[must_use]
    pub fn heard_since_last_frame(&self) -> Option<f64> {
        self.jukebox.heard_past_last_tick()
    }

    /// The show clock now says `now` and left out `missed` seconds of real time. What promised a
    /// time on the wall still keeps it, and a screen shown on the wall is covered, as it is
    /// whenever the computer wakes.
    pub fn woke_after(&mut self, missed: f64, now: f64) {
        if !missed.is_finite() || missed <= 0.0 {
            return;
        }
        // A rule held *for 10 minutes* keeps its end by the computer's clock already.
        self.rules.engine.missed(missed);
        with_manners_mut(self.session_id, |m| m.missed(missed));
        if let Some(ask) = &mut self.bus.companion_ask {
            ask.asked_at -= missed;
        }
        if self.cover_screens.check_sleep_gap(now - missed, now) {
            self.invalidate_frame_scenes();
            self.remote_dirty = true;
        }
        if missed < LONGEST_FRAME {
            return;
        }
        let stood = stood_for(missed);
        log::warn!("no frame for {stood}: the show clock did not count it");
        if self.show_mode || self.show_running() || self.countdown.is_some() {
            self.status = format!(
                "Nothing was drawn for {stood} (the computer slept or was held up). The show \
                 goes on from where it was."
            );
            self.remote_dirty = true;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::jukebox::Jukebox;
    use lumap_core::cues::Cue;
    use lumap_core::project::demo_project;
    use lumap_core::show_clock::ShowClock;
    use lumap_core::soundtrack::Track;
    use lumap_sources::audio::player::FakeOut;
    use std::sync::Arc;

    /// A show whose ten cues follow each other every five seconds, and the clock it runs by.
    struct Night {
        editor: Editor,
        clock: ShowClock,
        real: f64,
    }

    impl Night {
        fn new() -> Self {
            let mut editor = Editor::new(demo_project(), None);
            editor.project.cues = (0..10)
                .map(|i| Cue {
                    role: None,
                    wait_for_go: false,
                    id: format!("c{i}"),
                    name: format!("Cue {i}"),
                    fade_seconds: 0.0,
                    follow_seconds: Some(5.0),
                    values: std::collections::BTreeMap::new(),
                })
                .collect();
            Self {
                editor,
                clock: ShowClock::default(),
                real: 0.0,
            }
        }

        /// One frame, `gap` real seconds after the last.
        fn frame(&mut self, gap: f64) {
            self.real += gap;
            self.clock
                .tick(self.real, self.editor.heard_since_last_frame());
            let now = self.clock.time();
            self.editor.woke_after(self.clock.missed(), now);
            self.editor.tick_cues(now);
            self.clock.expect_a_frame();
        }
    }

    #[test]
    fn a_list_that_runs_itself_does_not_run_through_on_waking() {
        let mut night = Night::new();
        night.frame(0.1);
        night.editor.cue_go(0, night.clock.time());
        for _ in 0..6 {
            night.frame(1.0);
        }
        assert_eq!(night.editor.cues.current, Some(1));
        night.frame(3600.0);
        assert_eq!(night.editor.cues.current, Some(1), "still the same cue");
        assert!(
            night
                .editor
                .status
                .starts_with("Nothing was drawn for 1 h ("),
            "{}",
            night.editor.status
        );
        // Four seconds of it were left when the lid closed, and are still to come.
        night.frame(1.9);
        night.frame(1.9);
        assert_eq!(night.editor.cues.current, Some(1));
        night.frame(0.5);
        assert_eq!(
            night.editor.cues.current,
            Some(2),
            "one cue, not all of them"
        );
    }

    #[test]
    fn a_song_that_sounded_on_through_a_stall_keeps_its_cues() {
        let mut night = Night::new();
        let out = FakeOut::new(0.0);
        night.editor.jukebox = Jukebox::new(Arc::new(out.clone()));
        night.editor.project.soundtrack.tracks = vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 60.0,
        }];
        night.frame(0.1);
        night.editor.cue_go(0, night.clock.time());
        out.set_now(night.real);
        for _ in 0..3 {
            out.set_now(night.real + 0.5);
            night.frame(0.5);
        }
        // Six seconds without a frame, and the song played on: the cue it reached is up.
        out.set_now(night.real + 6.0);
        night.frame(6.0);
        assert_eq!(night.editor.cues.current, Some(1));
        let place = night.editor.jukebox.position(night.clock.time()).unwrap();
        assert!((place - 7.5).abs() < 0.1, "{place}");
        // Asleep, the song stood still, and so does the list.
        night.frame(3600.0);
        assert_eq!(night.editor.cues.current, Some(1));
    }

    #[test]
    fn what_promised_a_time_on_the_wall_keeps_it() {
        let mut night = Night::new();
        night.frame(0.1);
        let id = night.editor.session_id;
        let now = night.clock.time();
        with_manners_mut(id, |m| m.hush_for_secs(1800.0, now));
        night.frame(600.0);
        let now = night.clock.time();
        assert!(with_manners_mut(id, |m| m.is_hushed(now)));
        night.frame(1300.0);
        let now = night.clock.time();
        assert!(
            !with_manners_mut(id, |m| m.is_hushed(now)),
            "the half hour was over while it slept"
        );
    }

    #[test]
    fn a_screen_on_the_wall_is_covered_on_waking() {
        let mut night = Night::new();
        night.frame(0.1);
        night.frame(4.0);
        assert!(!night.editor.cover_screens.is_covered("screen"));
        night.frame(60.0);
        assert!(night.editor.cover_screens.is_covered("screen"));
    }
}
