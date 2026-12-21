//! Keeping what a person turns on (the companion's camera view, the microphone, a widget's
//! internet fetch) as what this computer agrees to for the open show. See [`crate::consents`].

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

/// How often the book is read for a switch another window or lumap turned off for this show.
const LOOK_EVERY: Duration = Duration::from_secs(3);

/// Said once while a change to the switches waits to be kept.
pub const NOT_KEPT: &str = "Your change to the camera, microphone or internet permissions for \
                            this show is not kept on this computer yet, because its consents \
                            book could not be written just now; lumap tries again every few \
                            seconds.";

/// Said in its place once the change is kept.
pub const KEPT_NOW: &str = "Your change to the camera, microphone or internet permissions for \
                            this show is kept on this computer now.";

impl Editor {
    /// Keeps what the person changed among the open show's switches as what this computer
    /// agrees to for it. Opening turned off whatever the file alone turned on, so a change now
    /// was made here, by a person. Called after every edit and on every frame: a change that
    /// could not be kept is tried again, at most every [`RETRY_PAUSE`], until it is. A show
    /// never saved keeps it in the open project only.
    pub fn keep_consents(&mut self) {
        self.keep_consents_at(Instant::now());
    }

    /// [`Editor::keep_consents`] at `now`.
    pub fn keep_consents_at(&mut self, now: Instant) {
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
        let Some(dir) = self.consents.dir.clone() else {
            self.consents.unkept.clear();
            return;
        };
        if self.consents.unkept.is_empty() {
            return;
        }
        // A person's click waits for the lock as long as a writer does; a retry a moment.
        let wait = if changed {
            consents::LOCK_WAIT
        } else {
            RETRY_WAIT
        };
        let failed_before = self.consents.retry_at.is_some();
        match consents::keep(&dir, &self.consents.unkept, wait) {
            Ok((said, book)) => {
                self.consents.unkept.clear();
                self.consents.retry_at = None;
                if let Some(said) = said {
                    self.say_about_consents(&said);
                }
                if self.status.contains(NOT_KEPT) {
                    self.status = self.status.replace(NOT_KEPT, KEPT_NOW);
                } else if failed_before {
                    self.say_about_consents(KEPT_NOW);
                }
                if let Some(path) = self.path.clone() {
                    let key = consents::show_key(&path);
                    if !book.opened_before.contains(&key) {
                        let agreed = book.shows.get(&key).cloned().unwrap_or_default();
                        self.consents_toward_off(&agreed);
                    }
                }
            }
            Err(not) => {
                self.consents.retry_at = Some(now + RETRY_PAUSE);
                // Said on the first failure, not again at every try.
                if !failed_before {
                    self.say_about_consents(not.said.as_deref().unwrap_or(NOT_KEPT));
                }
            }
        }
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

    /// `project` as the show's file should hold it: what opening turned off only because this
    /// computer has not agreed to it is put back, so saving here never takes a yes away from
    /// the person who made the show. A switch changed here is written as it is now.
    pub(super) fn for_the_file(&self, project: &Project) -> Project {
        let mut file = project.clone();
        self.consents.put_back(&mut file);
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
        assert!(e.companion_settings(|c| c.allow_camera_view = true));
        assert!(e.project.companion.allow_camera_view);
        let book = ConsentBook::load(&computer);
        let kept = &book.shows[&crate::consents::show_key(&show)];
        assert!(kept.camera_view && !kept.microphone && kept.internet.is_empty());
        // The microphone too, then the weather widget's fetch, through an edit.
        assert!(e.companion_settings(|c| c.mic.enabled = true));
        assert!(e.edit(|p| {
            for s in &mut p.sources {
                if let SourceKind::Widget(w) = &mut s.kind {
                    w.allow_internet = true;
                }
            }
        }));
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
        assert!(e.companion_settings(|c| c.allow_camera_view = true));
        assert!(e.companion_settings(|c| c.allow_camera_view = false));
        let book = ConsentBook::load(&computer);
        assert!(!book.shows.contains_key(&crate::consents::show_key(&show)));
        // An undo is a person's choice too: the camera view comes back, and is kept.
        assert!(e.undo());
        assert!(e.project.companion.allow_camera_view);
        let book = ConsentBook::load(&computer);
        assert!(book.shows[&crate::consents::show_key(&show)].camera_view);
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
        assert!(e.companion_settings(|c| c.allow_camera_view = true));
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
        assert!(e.companion_settings(|c| c.mic.enabled = true));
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
        assert!(e.companion_settings(|c| c.allow_camera_view = true));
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
        assert!(a.companion_settings(|c| c.allow_camera_view = true));
        let mut b = open(&show, &computer);
        assert!(
            b.project.companion.allow_camera_view,
            "agreed before B opened"
        );
        assert!(!b.project.companion.mic.enabled);
        // A unticks the camera; B, whose copy still has it on, ticks the microphone.
        assert!(a.companion_settings(|c| c.allow_camera_view = false));
        assert!(b.companion_settings(|c| c.mic.enabled = true));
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
        assert!(a.companion_settings(|c| c.allow_camera_view = true));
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
