//! Keeping what a person turns on (the companion's camera view, the microphone, a widget's
//! internet fetch) as what this computer agrees to for the open show. See [`crate::consents`].
//!
//! The one rule: a switch goes from off to on only through its own tick box, clicked by the
//! person at this computer ([`Editor::by_consent_control`]). Whatever else turns one on (Undo,
//! Redo, a rule's step taken back, a rule's try putting the show back, the lab, an assistant,
//! a copy of a widget) is put back off on the spot, before the change is kept, and said once.
//! Turning one off is always kept. A tick that cannot be written into the book at once is put
//! back off too; only an untick waits for the book, and one still waiting when the window
//! closes is left in a file beside the book (see [`crate::consents::pending`]).

use super::Editor;
use crate::consents::{self, Change, ShowConsents};
use lumap_core::project::Project;
use std::time::{Duration, Instant};

/// The pause between two tries at keeping a change that was not kept, so a frame is never held
/// for the lock every frame.
pub const RETRY_PAUSE: Duration = Duration::from_secs(3);

/// How long a try made from a frame waits for the lock: a moment, not the two seconds a
/// person's own click waits.
const RETRY_WAIT: Duration = Duration::from_millis(50);

/// How often the book is read for a switch another window or lumap turned off.
const LOOK_EVERY: Duration = Duration::from_secs(3);

/// Said once while an untick waits to be kept.
pub const NOT_KEPT: &str = "Your change to the camera, microphone or internet permissions for \
                            this show is not kept on this computer yet, because its consents \
                            book could not be written just now; lumap tries again every few \
                            seconds.";

/// Said in its place once the change is kept.
pub const KEPT_NOW: &str = "Your change to the camera, microphone or internet permissions for \
                            this show is kept on this computer now.";

/// Said when an untick could not be written before closing and was left beside the book.
pub const LEFT_BESIDE: &str = "Your untick of the camera, microphone or internet permissions \
                               for this show could not be written into this computer's \
                               consents book in time, so it was left in a file beside the book, \
                               and lumap puts it in the book before it opens a show again.";

/// Said when an untick could not be written before closing nor left beside the book.
const NOT_LEFT: &str = "Your untick of the camera, microphone or internet permissions for this \
                        show could not be written into this computer's consents book, nor left \
                        beside it, so untick it again the next time you open this show.";

/// What keeping the consents on closing or leaving show mode said in `status` about an untick
/// it could not write, if anything: said again by whatever is said next.
pub(super) fn said_at_closing(status: &str) -> Option<&'static str> {
    [LEFT_BESIDE, NOT_LEFT]
        .into_iter()
        .find(|said| status.contains(said))
}

/// `what` with its first letter in capitals.
fn capitalised(what: &str) -> String {
    let mut chars = what.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// Said when something other than the person's own tick turned `what` on.
fn not_a_tick(what: &str) -> String {
    format!(
        "Only your own tick turns on {what} for this show, so it stays off after Undo, Redo or \
         a change made another way."
    )
}

/// Said when the person's tick of `what` could not be kept at once.
fn tick_not_kept(what: &str) -> String {
    format!(
        "Your tick of {what} for this show could not be kept on this computer just now, \
         because its consents book could not be written, so it is off again: tick it again in \
         a moment."
    )
}

impl Editor {
    /// Runs `f`, a consent control's own change (the tick box a person clicked), as the one
    /// kind of change that may turn a camera, microphone or internet permission on. What `f`
    /// turns on is kept at once, or put back off when it cannot be. Every other path that
    /// turns one on finds it put back off.
    ///
    /// Whatever something else turned on before `f` runs is put back off first, so it never
    /// passes as part of the tick.
    pub fn by_consent_control<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.only_ticks_turn_on();
        let before = ShowConsents::of(&self.project);
        self.consents.from_control = true;
        let out = f(self);
        if self.path.is_none() {
            // A show never saved remembers what was ticked, for when it is first saved.
            let now = ShowConsents::of(&self.project);
            let ticked = &self.consents.ticked_unsaved;
            self.consents.ticked_unsaved = ticked.changed_by(&before, &now);
        }
        self.keep_consents();
        self.consents.from_control = false;
        out
    }

    /// Hands the project to the live sources (what draws and fetches), after putting back off
    /// whatever was turned on without its tick box, so no source ever sees such a yes.
    pub fn sync_live_sources(&mut self) {
        self.only_ticks_turn_on();
        self.sources.sync(&self.project);
    }

    /// Keeps what the person changed among the open show's switches as what this computer
    /// agrees to for it. Opening turned off whatever the file alone turned on, so a change now
    /// was made here. Called after every edit and on every frame: an untick that could not be
    /// kept is tried again, at most every `RETRY_PAUSE`, until it is. A show never saved
    /// keeps it in the open project only.
    pub fn keep_consents(&mut self) {
        self.keep_consents_at(Instant::now());
    }

    /// [`Editor::keep_consents`] at `now`.
    pub fn keep_consents_at(&mut self, now: Instant) {
        self.first_save_keeps_only_ticks();
        self.only_ticks_turn_on();
        self.forget_gone_widgets();
        let seen = (self.path.clone(), ShowConsents::of(&self.project));
        let changed = self.consents.last.as_ref() != Some(&seen);
        if changed {
            self.note_consent_change(&seen);
            self.consents.last = Some(seen);
        } else if self.consents.unkept.is_empty() {
            self.look_at_consents(now);
            return;
        } else if self.consents.retry_at.is_some_and(|at| now < at) {
            return;
        }
        // A person's click waits for the lock as long as a writer does; a retry a moment.
        let wait = if changed {
            consents::LOCK_WAIT
        } else {
            RETRY_WAIT
        };
        self.try_keeping(now, wait);
    }

    /// On closing, or leaving show mode: an untick still waiting is tried once more with the
    /// full [`consents::LOCK_WAIT`], whatever the pause between tries says. One that still
    /// cannot be written is left in a file beside the book, for the next write or opening to
    /// put in it, and the log and the status line say so; the close is never held for it.
    pub fn keep_consents_before_closing(&mut self) {
        self.keep_consents();
        if self.consents.unkept.is_empty() {
            return;
        }
        self.try_keeping(Instant::now(), consents::LOCK_WAIT);
        if self.consents.unkept.is_empty() {
            return;
        }
        let Some(dir) = self.consents.dir.clone() else {
            return;
        };
        let said = match consents::pending::leave(&dir, &self.consents.unkept) {
            Ok(file) => {
                log::warn!(
                    "consents: an untick could not be written into the book; left in {}",
                    file.map_or_else(|| "nothing".into(), |f| f.display().to_string())
                );
                // In the file now: the next write of the book, by any lumap, puts it there.
                self.consents.unkept.clear();
                self.consents.retry_at = None;
                LEFT_BESIDE
            }
            Err(e) => {
                log::warn!(
                    "consents: an untick could not be written nor left beside the book: {e}"
                );
                NOT_LEFT
            }
        };
        let before = self.consents.said_not_kept.take();
        self.say_instead(before.as_deref(), said);
    }

    /// Puts back off, in the open show, each switch that went from off to on since it was last
    /// looked at by any way but its own tick box, and says so once. Nothing is kept for it: the
    /// book is never told of it. A show never saved, or kept nowhere, is left as it is: there
    /// is no book to agree to it.
    /// Returns true when it put something back off.
    pub(crate) fn only_ticks_turn_on(&mut self) -> bool {
        if self.path.is_none() {
            // Not ticked, or no longer on: a yes the first save would not keep.
            let now = ShowConsents::of(&self.project);
            let ticked = &self.consents.ticked_unsaved;
            self.consents.ticked_unsaved = ticked.without(&ticked.without(&now));
        }
        if self.consents.from_control || self.path.is_none() || self.consents.dir.is_none() {
            return false;
        }
        let before = self
            .consents
            .last
            .as_ref()
            .map(|(_, before)| before.clone())
            .unwrap_or_default();
        let on = ShowConsents::of(&self.project).without(&before);
        let Some(what) = on.names() else {
            return false;
        };
        on.turn_off_in(&mut self.project);
        self.invalidate_frame_scenes();
        log::warn!("consents: {what} was turned on, not by its tick box; put back off");
        self.say_about_consents(&not_a_tick(&what));
        true
    }

    /// When a show never saved is first saved: only what was ticked in its own tick box while
    /// it had no file is kept for it; every other yes (the lab, an Atmosphere recalled, a
    /// draft) is turned off and said, so the first keep never writes it into the book.
    fn first_save_keeps_only_ticks(&mut self) {
        let was_unsaved = matches!(self.consents.last, Some((None, _)));
        if !was_unsaved || self.path.is_none() || self.consents.dir.is_none() {
            return;
        }
        let ticked = std::mem::take(&mut self.consents.ticked_unsaved);
        let untrusted = ShowConsents::of(&self.project).without(&ticked);
        let Some(what) = untrusted.names() else {
            return;
        };
        untrusted.turn_off_in(&mut self.project);
        self.invalidate_frame_scenes();
        self.say_about_consents(&format!(
            "{} was not turned on by your own tick before this show was first saved, so it is \
             off now: tick it to turn it on.",
            capitalised(&what)
        ));
    }

    /// A widget whose id went (deleted, renamed) takes its internet yes out of the book, so a
    /// later widget given the same id never inherits it.
    fn forget_gone_widgets(&mut self) {
        let now: std::collections::BTreeSet<String> = self
            .project
            .sources
            .iter()
            .filter(|s| matches!(s.kind, lumap_core::project::SourceKind::Widget(_)))
            .map(|s| s.id.clone())
            .collect();
        let Some(before) = self.consents.widget_ids.replace(now.clone()) else {
            return;
        };
        let gone: std::collections::BTreeSet<String> = before.difference(&now).cloned().collect();
        let Some(path) = self.path.clone() else {
            return;
        };
        if gone.is_empty() || self.consents.dir.is_none() {
            return;
        }
        let untick = ShowConsents {
            internet: gone,
            ..ShowConsents::default()
        };
        if let Some(waiting) = self.consents.unkept.iter_mut().find(|c| c.path == path) {
            waiting.before = waiting.before.and(&untick);
            waiting.now = waiting.now.without(&untick);
        } else {
            let now = ShowConsents::of(&self.project);
            self.consents.unkept.push(Change {
                path,
                before: now.and(&untick),
                now,
            });
        }
        // Tried at once on the next keep.
        self.consents.retry_at = None;
    }

    /// Tries to put the changes waiting on the book, waiting at most `wait` for the lock.
    fn try_keeping(&mut self, now: Instant, wait: Duration) {
        let Some(dir) = self.consents.dir.clone() else {
            self.consents.unkept.clear();
            return;
        };
        if self.consents.unkept.is_empty() {
            return;
        }
        let failed_before = self.consents.retry_at.is_some();
        match self.keep_each(&dir, wait) {
            Ok((said, book)) => {
                self.consents.retry_at = None;
                if let Some(said) = said {
                    self.say_about_consents(&said);
                }
                let before = self.consents.said_not_kept.take();
                if before.is_some() || failed_before {
                    self.say_instead(before.as_deref(), KEPT_NOW);
                }
                // A show whose file cannot be found just now is not decided for.
                if let (Some(key), Some(book)) =
                    (self.path.as_deref().and_then(consents::resolved_key), book)
                {
                    if !book.opened_before.contains(&key) {
                        let agreed = book.shows.get(&key).cloned().unwrap_or_default();
                        self.consents_toward_off(&agreed);
                    }
                }
            }
            Err(not) => {
                self.ticks_wait_no_more();
                if self.consents.unkept.is_empty() {
                    // Only ticks, now off again: nothing waits.
                    self.consents.retry_at = None;
                    if let Some(said) = not.said {
                        self.say_about_consents(&said);
                    }
                    return;
                }
                self.consents.retry_at = Some(now + RETRY_PAUSE);
                // Said on the first failure, not again at every try.
                if !failed_before {
                    let said = not.said.unwrap_or_else(|| NOT_KEPT.to_string());
                    self.say_about_consents(&said);
                    self.consents.said_not_kept = Some(said);
                }
            }
        }
    }

    /// Keeps the waiting changes one show at a time, so a show whose file cannot be found just
    /// now holds up no other. `Ok` when every one was kept, with what the book said and the
    /// book as last written; the changes not kept stay waiting.
    fn keep_each(
        &mut self,
        dir: &std::path::Path,
        wait: Duration,
    ) -> Result<(Option<String>, Option<consents::ConsentBook>), consents::NotKept> {
        let (mut said, mut book, mut failed) = (None, None, None);
        let mut stop = false;
        for change in std::mem::take(&mut self.consents.unkept) {
            if stop {
                self.consents.unkept.push(change);
                continue;
            }
            match consents::keep(dir, std::slice::from_ref(&change), wait) {
                Ok((s, b)) => {
                    said = said.or(s);
                    book = Some(b);
                }
                Err(not) => {
                    // The book itself, not this show's file: no other change fares better now.
                    stop = !not.show_lost;
                    self.consents.unkept.push(change);
                    failed = Some(not);
                }
            }
        }
        match failed {
            None => Ok((said, book)),
            Some(not) => Err(not),
        }
    }

    /// A tick that could not be kept at once never waits, so it can never land after a newer
    /// untick from another window: it is put back off here and the person is told to tick it
    /// again. Only unticks wait.
    fn ticks_wait_no_more(&mut self) {
        let mut ticks = ShowConsents::default();
        for change in &mut self.consents.unkept {
            let on = change.now.without(&change.before);
            if on.is_empty() {
                continue;
            }
            change.now = change.now.without(&on);
            if Some(&change.path) == self.path.as_ref() {
                ticks = ticks.and(&on);
            }
        }
        self.consents.unkept.retain(|c| c.before != c.now);
        let Some(what) = ticks.names() else {
            return;
        };
        ticks.turn_off_in(&mut self.project);
        self.consents.last = Some((self.path.clone(), ShowConsents::of(&self.project)));
        self.invalidate_frame_scenes();
        self.say_about_consents(&tick_not_kept(&what));
    }

    /// Adds the change from what was last seen to `seen` to the changes waiting to be kept.
    fn note_consent_change(&mut self, seen: &(Option<std::path::PathBuf>, ShowConsents)) {
        let (last_path, before) = self.consents.last.take().unwrap_or_default();
        self.consents.note_changes(&before, &seen.1);
        let Some(path) = seen.0.clone() else {
            return;
        };
        // A show that just got this name takes along all it has on.
        let before = if last_path.as_ref() == Some(&path) {
            before
        } else {
            ShowConsents::default()
        };
        if let Some(waiting) = self.consents.unkept.iter_mut().find(|c| c.path == path) {
            waiting.now = seen.1.clone();
        } else {
            self.consents.unkept.push(Change {
                path,
                before,
                now: seen.1.clone(),
            });
        }
    }

    /// Every [`LOOK_EVERY`], while the open show has something on, reads the book: a switch
    /// another window or lumap turned off for this show is turned off here too.
    fn look_at_consents(&mut self, now: Instant) {
        if self
            .consents
            .looked_at
            .is_some_and(|at| now.saturating_duration_since(at) < LOOK_EVERY)
        {
            return;
        }
        let (Some(path), Some(dir)) = (self.path.clone(), self.consents.dir.clone()) else {
            return;
        };
        if ShowConsents::of(&self.project).is_empty() {
            return;
        }
        self.consents.looked_at = Some(now);
        if let Some(agreed) = consents::agreed_now(&path, &dir) {
            self.consents_toward_off(&agreed);
        }
    }

    /// Turns off in the open show what it has on that the book, `agreed`, does not agree to
    /// (another window or lumap unticked it), and says so once. The book wins toward off.
    fn consents_toward_off(&mut self, agreed: &ShowConsents) {
        let on = ShowConsents::of(&self.project);
        let off = on.without(agreed);
        let Some(what) = off.names() else {
            return;
        };
        off.turn_off_in(&mut self.project);
        // Not a change the person made here: nothing to keep, nothing touched.
        self.consents.last = Some((self.path.clone(), ShowConsents::of(&self.project)));
        self.invalidate_frame_scenes();
        self.say_about_consents(&format!(
            "This computer's consents book no longer agrees to {what} for this show (another \
             lumap window turned it off, or the book was lost), so it is off here too."
        ));
    }

    /// Says `said` (the consents book could not be read) after what the status line says
    /// already, never instead of it, and once.
    fn say_about_consents(&mut self, said: &str) {
        if self.status.contains(said) {
            return;
        }
        self.status = if self.status.is_empty() || self.status == "ready" {
            said.to_string()
        } else {
            format!("{} {said}", self.status)
        };
    }

    /// Says `said` in place of `before` (what an earlier try said) when the status line still
    /// shows it, otherwise after what it says.
    pub(super) fn say_instead(&mut self, before: Option<&str>, said: &str) {
        match before {
            Some(before) if self.status.contains(before) => {
                self.status = self.status.replace(before, said);
            }
            _ => self.say_about_consents(said),
        }
    }

    /// `project` as the show's file should hold it: what opening turned off only because this
    /// computer has not agreed to it is put back, so saving here never takes a yes away from
    /// the person who made the show. A switch changed here is written as it is now.
    pub(super) fn for_the_file(&self, project: &Project) -> Project {
        let mut file = project.clone();
        self.consents.put_back(&mut file);
        // A switch of Game Mode during the show is not the show's (see `game_switch.rs`).
        file.game.enabled = self.saved_game_flag();
        self.give_back_in_file(&mut file);
        self.held_black_in_file(&mut file);
        file
    }

    /// Takes `said` (what a draft's file turned on before this computer's book was asked) as
    /// what the show's file says from now on, with nothing changed by the person yet.
    pub(super) fn consents_from_draft(&mut self, said: ShowConsents) {
        self.consents.file_said = said;
        self.consents.touched = ShowConsents::default();
        self.consents.last = Some((self.path.clone(), ShowConsents::of(&self.project)));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "consent_undo_tests.rs"]
mod undo_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "consent_review_tests.rs"]
mod review_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::consents::ConsentBook;
    use crate::state::Editor;
    use lumap_core::project::{
        demo_project, Project, Source, SourceKind, WidgetConfig, WidgetKind,
    };
    use std::path::Path;

    /// A show someone sent: companion camera view, microphone and a weather widget's internet
    /// fetch all turned on in its file.
    fn sent_show(path: &Path) {
        let mut p: Project = demo_project();
        p.companion.allow_camera_view = true;
        p.companion.mic.enabled = true;
        let mut weather = WidgetConfig::preset(WidgetKind::WeatherLocal);
        weather.allow_internet = true;
        weather.place = "Lagos".into();
        p.sources.push(Source {
            id: "weather".into(),
            kind: SourceKind::Widget(weather),
        });
        p.save(path).unwrap();
    }

    /// What a tick box in the AI Companion card does.
    fn tick(e: &mut Editor, f: impl FnOnce(&mut lumap_core::companion::CompanionConfig)) -> bool {
        e.by_consent_control(|e| e.companion_settings(f))
    }

    fn open(path: &Path, computer: &Path) -> Editor {
        Editor::open_in(
            path,
            lumap_sources::live_input::camera::backend(),
            Some(computer.to_path_buf()),
        )
        .unwrap()
    }

    fn internet(e: &Editor) -> bool {
        e.project.sources.iter().any(|s| match &s.kind {
            SourceKind::Widget(w) => w.allow_internet,
            _ => false,
        })
    }

    #[test]
    fn a_sent_show_opens_with_camera_microphone_and_internet_off_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let computer = dir.path().join("this-computer");
        let show = dir.path().join("sent.lumap.toml");
        sent_show(&show);
        let e = open(&show, &computer);
        assert!(!e.project.companion.allow_camera_view);
        assert!(!e.project.companion.mic.enabled);
        assert!(!internet(&e));
        assert_eq!(
            e.status.matches("This show's file turns on").count(),
            1,
            "{}",
            e.status
        );
        assert!(e
            .status
            .contains("the companion looking through the camera"));
        assert!(e.status.contains("listening through the microphone"));
        assert!(e.status.contains("internet weather for weather"));
        assert!(
            e.status.contains("Allow AI to access live camera"),
            "{}",
            e.status
        );
    }

    #[test]
    fn turned_on_here_is_kept_for_this_show_on_this_computer_only() {
        let dir = tempfile::tempdir().unwrap();
        let computer = dir.path().join("this-computer");
        let other = dir.path().join("another-computer");
        let show = dir.path().join("sent.lumap.toml");
        sent_show(&show);
        let mut e = open(&show, &computer);
        // What "Allow AI to access live camera" and "Share the live camera" do.
        assert!(tick(&mut e, |c| c.allow_camera_view = true));
        assert!(e.project.companion.allow_camera_view);
        let book = ConsentBook::load(&computer);
        let kept = &book.shows[&crate::consents::show_key(&show)];
        assert!(kept.camera_view && !kept.microphone && kept.internet.is_empty());
        // The microphone too, then the weather widget's fetch, through an edit.
        assert!(tick(&mut e, |c| c.mic.enabled = true));
        assert!(e.by_consent_control(|e| e.edit(|p| {
            for s in &mut p.sources {
                if let SourceKind::Widget(w) = &mut s.kind {
                    w.allow_internet = true;
                }
            }
        })));
        e.save().unwrap();
        drop(e);

        let again = open(&show, &computer);
        assert!(again.project.companion.allow_camera_view);
        assert!(again.project.companion.mic.enabled);
        assert!(internet(&again));
        assert!(
            !again.status.contains("This show's file turns on"),
            "{}",
            again.status
        );

        let elsewhere = open(&show, &other);
        assert!(!elsewhere.project.companion.allow_camera_view);
        assert!(!elsewhere.project.companion.mic.enabled);
        assert!(!internet(&elsewhere));
        assert!(elsewhere.status.contains("This show's file turns on"));
    }

    #[test]
    fn turning_one_off_here_takes_the_consent_back() {
        let dir = tempfile::tempdir().unwrap();
        let computer = dir.path().join("this-computer");
        let show = dir.path().join("sent.lumap.toml");
        sent_show(&show);
        let mut e = open(&show, &computer);
        assert!(tick(&mut e, |c| c.allow_camera_view = true));
        assert!(e.companion_settings(|c| c.allow_camera_view = false));
        let book = ConsentBook::load(&computer);
        assert!(!book.shows.contains_key(&crate::consents::show_key(&show)));
        // Undo takes the untick back, but only the tick box turns the camera view on: it stays
        // off, nothing is kept, and the status says to tick it.
        assert!(e.undo());
        assert!(!e.project.companion.allow_camera_view);
        let book = ConsentBook::load(&computer);
        assert!(!book.shows.contains_key(&crate::consents::show_key(&show)));
        assert!(
            e.status
                .contains("Only your own tick turns on the companion looking"),
            "{}",
            e.status
        );
    }

    fn file_internet(p: &Project) -> bool {
        p.sources.iter().any(|s| match &s.kind {
            SourceKind::Widget(w) => w.allow_internet,
            _ => false,
        })
    }

    #[test]
    fn saving_on_a_computer_that_has_not_agreed_keeps_the_files_consents() {
        let dir = tempfile::tempdir().unwrap();
        let computer = dir.path().join("show-pc");
        let show = dir.path().join("mine.lumap.toml");
        sent_show(&show);
        let mut e = open(&show, &computer);
        assert!(!e.project.companion.allow_camera_view);
        // Any edit and a save, on a computer whose book has not agreed.
        assert!(e.edit(|p| p.name = "tonight".into()));
        e.save().unwrap();
        // Still off here: the file's yes is not this computer's.
        assert!(!e.project.companion.allow_camera_view && !internet(&e));
        let file = Project::load(&show).unwrap();
        assert_eq!(file.name, "tonight");
        assert!(file.companion.allow_camera_view, "the file keeps its yes");
        assert!(file.companion.mic.enabled);
        assert!(file_internet(&file));
        // The draft says the same, so bringing it back loses nothing.
        e.autosave_now();
        let draft = Project::load(&crate::autosave::autosave_path(&show)).unwrap();
        assert!(draft.companion.allow_camera_view && file_internet(&draft));
        // Save As to another name: the new file says the same.
        let copy = dir.path().join("copy.lumap.toml");
        e.save_as(&copy).unwrap();
        let file = Project::load(&copy).unwrap();
        assert!(file.companion.allow_camera_view && file.companion.mic.enabled);
    }

    #[test]
    fn a_switch_changed_here_is_saved_as_the_person_set_it() {
        let dir = tempfile::tempdir().unwrap();
        let computer = dir.path().join("show-pc");
        let show = dir.path().join("mine.lumap.toml");
        sent_show(&show);
        let mut e = open(&show, &computer);
        // Ticked and unticked here: the person said no to the camera view on this computer.
        assert!(tick(&mut e, |c| c.allow_camera_view = true));
        assert!(e.companion_settings(|c| c.allow_camera_view = false));
        e.save().unwrap();
        let file = Project::load(&show).unwrap();
        assert!(
            !file.companion.allow_camera_view,
            "the person's no is saved"
        );
        assert!(file.companion.mic.enabled, "the untouched yes stays");
        assert!(file_internet(&file));
        // Opened again on the same computer: the camera view stays off, nothing to say for it.
        drop(e);
        let again = open(&show, &computer);
        assert!(!again.project.companion.allow_camera_view);
        assert!(!again
            .status
            .contains("the companion looking through the camera"));
    }

    #[test]
    fn an_autosave_on_offer_at_launch_is_said_after_the_consent_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let computer = dir.path().join("this-computer");
        let show = dir.path().join("sent.lumap.toml");
        sent_show(&show);
        let auto = crate::autosave::autosave_path(&show);
        demo_project().save(&auto).unwrap();
        // What lumap does at launch with a show named on the command line that has a draft.
        let mut e = open(&show, &computer);
        e.offer_recovery(crate::autosave::recoverable(&show).unwrap());
        assert!(
            e.status.contains("This show's file turns on"),
            "{}",
            e.status
        );
        assert!(e.status.contains("autosave found:"), "{}", e.status);
        assert_eq!(e.recovery.as_deref(), Some(auto.as_path()));
        // With nothing else to say, the offer stands alone.
        let mut plain = Editor::new(demo_project(), None);
        plain.offer_recovery(auto.clone());
        assert!(
            plain.status.starts_with("autosave found:"),
            "{}",
            plain.status
        );
    }

    /// A fresh folder of this test's own inside the test sandbox.
    fn sandboxed(name: &str) -> std::path::PathBuf {
        let dir = crate::folders::sandbox_root().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_book_that_does_not_parse_is_said_on_opening_and_agrees_to_nothing() {
        let dir = sandboxed("consents-said-on-opening");
        let computer = dir.join("this-computer");
        let show = dir.join("mine.lumap.toml");
        sent_show(&show);
        // A book that agreed to everything for this show, then written half.
        std::fs::create_dir_all(&computer).unwrap();
        let broken = format!(
            "migrated = true\n[shows.\"{}\"]\ncamera_view = tr",
            crate::consents::show_key(&show).replace('\\', "\\\\")
        );
        std::fs::write(computer.join(crate::consents::FILE_NAME), &broken).unwrap();
        let e = open(&show, &computer);
        assert!(!e.project.companion.allow_camera_view);
        assert!(!e.project.companion.mic.enabled);
        assert!(!internet(&e));
        let said = crate::consents::set_aside_sentence("consents.bad.toml");
        assert_eq!(e.status.matches(&said).count(), 1, "{}", e.status);
        assert!(
            e.status.contains("This show's file turns on"),
            "{}",
            e.status
        );
        let aside = std::fs::read_to_string(computer.join("consents.bad.toml")).unwrap();
        assert_eq!(aside, broken, "the copy is kept as it was");
        // Opened again, the book is gone, not broken: nothing more to say about it.
        drop(e);
        let again = open(&show, &computer);
        assert!(!again.status.contains(&said), "{}", again.status);
        assert!(!again.project.companion.allow_camera_view);
    }

    #[test]
    fn a_book_broken_while_the_show_is_open_is_said_when_a_tick_is_kept() {
        let dir = sandboxed("consents-said-on-tick");
        let computer = dir.join("this-computer");
        let show = dir.join("mine.lumap.toml");
        sent_show(&show);
        let mut e = open(&show, &computer);
        std::fs::write(computer.join(crate::consents::FILE_NAME), "shows = [half").unwrap();
        assert!(tick(&mut e, |c| c.mic.enabled = true));
        let said = crate::consents::set_aside_sentence("consents.bad.toml");
        assert!(e.status.contains(&said), "{}", e.status);
        // The tick itself is kept in a new book; nothing else is agreed.
        let book = ConsentBook::load(&computer);
        let kept = &book.shows[&crate::consents::show_key(&show)];
        assert!(kept.microphone && !kept.camera_view && kept.internet.is_empty());
    }

    #[test]
    fn a_show_in_the_recent_list_before_this_version_keeps_what_it_had() {
        let dir = tempfile::tempdir().unwrap();
        let computer = dir.path().join("this-computer");
        let show = dir.path().join("mine.lumap.toml");
        sent_show(&show);
        let mut settings = crate::settings::Settings::default();
        settings.push_recent(&show);
        settings.save_to(&computer.join("settings.toml")).unwrap();
        let e = open(&show, &computer);
        assert!(e.project.companion.allow_camera_view);
        assert!(e.project.companion.mic.enabled);
        assert!(internet(&e));
        assert!(
            !e.status.contains("This show's file turns on"),
            "{}",
            e.status
        );
        // Once: a show that comes later is not taken as agreed to.
        let later = dir.path().join("later.lumap.toml");
        sent_show(&later);
        let mut settings =
            crate::settings::Settings::load_from(&computer.join("settings.toml")).unwrap();
        settings.push_recent(&later);
        settings.save_to(&computer.join("settings.toml")).unwrap();
        let l = open(&later, &computer);
        assert!(!l.project.companion.allow_camera_view);
    }

    #[test]
    fn an_untick_while_another_lumap_holds_the_book_is_kept_once_it_is_free() {
        use super::{KEPT_NOW, NOT_KEPT, RETRY_PAUSE};
        let dir = sandboxed("consents-untick-while-held");
        let computer = dir.join("this-computer");
        let show = dir.join("mine.lumap.toml");
        sent_show(&show);
        let key = crate::consents::show_key(&show);
        let mut e = open(&show, &computer);
        assert!(tick(&mut e, |c| c.allow_camera_view = true));
        assert!(ConsentBook::load(&computer).shows[&key].camera_view);
        // Another lumap holds the book's lock for longer than a writer waits.
        let lock = computer.join(crate::consents::LOCK_FILE);
        let held = crate::folders::hold_lock(&lock).unwrap();
        assert!(e.companion_settings(|c| c.allow_camera_view = false));
        assert!(!e.project.companion.allow_camera_view);
        assert!(e.status.contains(NOT_KEPT), "{}", e.status);
        // Frames go by while it is still held: tried again after each pause, said once.
        let start = std::time::Instant::now();
        for step in 1..=4u32 {
            e.keep_consents_at(start + RETRY_PAUSE * step);
        }
        assert_eq!(e.status.matches(NOT_KEPT).count(), 1, "{}", e.status);
        assert!(
            ConsentBook::load(&computer).shows[&key].camera_view,
            "nothing written while the lock is held"
        );
        // The lock is free: the next try keeps the untick, and the status says so.
        drop(held);
        e.keep_consents_at(start + RETRY_PAUSE * 6);
        let book = ConsentBook::load(&computer);
        assert!(!book.shows.contains_key(&key), "{book:?}");
        assert!(e.status.contains(KEPT_NOW), "{}", e.status);
        assert!(!e.status.contains(NOT_KEPT), "{}", e.status);
        drop(e);
        let again = open(&show, &computer);
        assert!(!again.project.companion.allow_camera_view);
    }

    #[test]
    fn two_windows_on_one_show_each_keep_only_the_switch_they_changed() {
        let dir = sandboxed("consents-two-windows");
        let computer = dir.join("this-computer");
        let show = dir.join("mine.lumap.toml");
        sent_show(&show);
        let key = crate::consents::show_key(&show);
        let mut a = open(&show, &computer);
        assert!(tick(&mut a, |c| c.allow_camera_view = true));
        let mut b = open(&show, &computer);
        assert!(
            b.project.companion.allow_camera_view,
            "agreed before B opened"
        );
        assert!(!b.project.companion.mic.enabled);
        // A unticks the camera; B, whose copy still has it on, ticks the microphone.
        assert!(a.companion_settings(|c| c.allow_camera_view = false));
        assert!(tick(&mut b, |c| c.mic.enabled = true));
        let kept = ConsentBook::load(&computer).shows[&key].clone();
        assert!(!kept.camera_view && kept.microphone, "{kept:?}");
        // B's own copy follows the book toward off, and says so.
        assert!(!b.project.companion.allow_camera_view);
        assert!(b.project.companion.mic.enabled);
        assert!(
            b.status
                .contains("no longer agrees to the companion looking through the camera"),
            "{}",
            b.status
        );
        // B's save writes nothing back on the camera; the next open keeps it off.
        b.save().unwrap();
        let kept = ConsentBook::load(&computer).shows[&key].clone();
        assert!(!kept.camera_view && kept.microphone, "{kept:?}");
        drop(a);
        drop(b);
        let again = open(&show, &computer);
        assert!(!again.project.companion.allow_camera_view);
        assert!(again.project.companion.mic.enabled);
    }

    #[test]
    fn an_untick_in_another_window_turns_the_switch_off_here_too() {
        let dir = sandboxed("consents-untick-elsewhere");
        let computer = dir.join("this-computer");
        let show = dir.join("mine.lumap.toml");
        sent_show(&show);
        let mut a = open(&show, &computer);
        assert!(tick(&mut a, |c| c.allow_camera_view = true));
        let mut b = open(&show, &computer);
        assert!(b.project.companion.allow_camera_view);
        assert!(a.companion_settings(|c| c.allow_camera_view = false));
        // B changes nothing: a frame a few seconds on reads the book and turns it off.
        b.keep_consents_at(std::time::Instant::now() + super::RETRY_PAUSE);
        assert!(!b.project.companion.allow_camera_view);
        // Nothing B changed is kept: the book still agrees to nothing for this show.
        let book = ConsentBook::load(&computer);
        assert!(!book.shows.contains_key(&crate::consents::show_key(&show)));
    }
}
