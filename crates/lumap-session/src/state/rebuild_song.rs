//! Making one song's cues of the made show again, from what was heard in the music, leaving
//! every other cue (made or yours) as it is.

use super::Editor;
use lumap_core::autoshow;
use lumap_core::cues::CueRunner;

impl Editor {
    /// Why song `track`'s cues cannot be made again now, or `None` when they can.
    #[must_use]
    pub fn rebuild_song_blocked(&self, track: usize) -> Option<&'static str> {
        if self.show_mode {
            Some("The show is locked live: unlock it to change the cues.")
        } else if self.maker.making() {
            Some("Listening to the music and building cues...")
        } else if !self.has_made_show() {
            Some("Make the show first: this rebuilds the made cues of one song.")
        } else if track >= self.project.soundtrack.tracks.len()
            || !self.project.beatmap.covers(&self.project.soundtrack)
        {
            Some("Listen to the songs first: lumap needs every song's beats to place the cues.")
        } else {
            None
        }
    }

    /// Makes the made cues inside song `track`'s stretch of the timeline again, to what was
    /// heard in it now (a tempo put right, a song heard afresh), as one undo step. The cues of
    /// the other songs and every cue of your own stay as they are, and a show that is on plays
    /// on. False, with the reason in the status line, when it cannot be done.
    pub fn rebuild_song_cues(&mut self, track: usize, seconds: f64) -> bool {
        if let Some(why) = self.rebuild_song_blocked(track) {
            self.problem(why);
            return false;
        }
        let score = self.project.beatmap.score(&self.project.soundtrack);
        let mut whole = self.project.soundtrack.clone();
        whole.length = None;
        let Some(song) = whole.segments().iter().position(|s| s.track == track) else {
            self.problem("This song does not play: it has no length yet.");
            return false;
        };
        let soft: Vec<String> = self
            .project
            .surfaces
            .iter()
            .filter(|s| {
                self.scans
                    .get(&s.output)
                    .and_then(|scan| crate::scan::surface::seen(&scan, s))
                    .is_some_and(|seen| seen.soft())
            })
            .map(|s| s.id.clone())
            .collect();
        let parts = self.surface_parts();
        let keep = self.project.beatmap.keep_surfaces;
        let mut draft = self.project.clone();
        let made =
            match autoshow::rebuild_song(&mut draft, seconds, &score, song, &soft, &parts, keep) {
                Ok(made) => made,
                Err(why) => {
                    self.problem(why);
                    return false;
                }
            };
        // A show that is on plays on from the same moment, in the new scene when that is in
        // this song.
        let now = self.sources.time();
        let on = self.show_is_on();
        let place = self.cues.place(&self.project.cues, now).filter(|_| on);
        if !self.edit_named("Rebuild one song's cues", move |p| *p = draft) {
            return false;
        }
        if !on {
            self.cue_stop();
            self.cues = CueRunner::default();
        }
        self.reload_sources();
        if let (Some(at), None) = (place, self.cues.waiting) {
            let paused = self.cues.paused.is_some();
            self.put_cues_at(at, now);
            if paused {
                self.cues.pause(now);
            }
        }
        self.status = format!(
            "Song {} has new cues: {} scenes, {} cues. The other songs' cues are as they were.",
            track + 1,
            made.scenes,
            made.cues
        );
        true
    }
}
