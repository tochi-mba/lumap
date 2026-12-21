//! Keeping what a person turns on (the companion's camera view, the microphone, a widget's
//! internet fetch) as what this computer agrees to for the open show. See [`crate::consents`].

use super::Editor;
use crate::consents::{self, ShowConsents};
use lumap_core::project::Project;

impl Editor {
    /// Keeps what the open show turns on as what this computer agrees to for it, when that
    /// changed since it was last kept. Opening turned off whatever the file alone turned on,
    /// so anything on now was turned on here, by a person. A show never saved keeps it in the
    /// open project only.
    pub fn keep_consents(&mut self) {
        let now = (self.path.clone(), ShowConsents::of(&self.project));
        if self.consents.last.as_ref() == Some(&now) {
            return;
        }
        if let Some((_, before)) = self.consents.last.take() {
            self.consents.note_changes(&before, &now.1);
        }
        if let (Some(path), Some(dir)) = (&self.path, &self.consents.dir) {
            if let Some(said) = consents::keep(&self.project, path, dir) {
                self.say_about_consents(&said);
            }
        }
        self.consents.last = Some(now);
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
}
