//! Keeping or dropping a party's show: saving under a dated name, deferring *Keep this show...*
//! while songs are still being analyzed, and asking what to do with an unsaved party show after
//! the party ends.

use super::{party_over, LumapApp, DROP};
use eframe::egui;

impl LumapApp {
    /// Asks once what is to become of the changes in the show of a party that was ended from a
    /// phone, by another show or by closing lumap. Nothing but an answer takes the question away.
    pub(super) fn ask_about_dropped(&mut self, ctx: &egui::Context) {
        let Some(dropped) = &self.party.dropped else {
            return;
        };
        let mut keep = None;
        egui::Modal::new(egui::Id::unique("lumap-party-dropped"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_max_width((ctx.content_rect().width() - 48.0).clamp(280.0, 440.0));
                ui.heading(lumap_session::party::KEEP_TONIGHTS_SHOW);
                ui.add_space(4.0);
                ui.label(format!(
                    "Its show has changes that are not saved: {}. They are dropped unless you \
                     keep the party's show. Your own show is not part of this.",
                    dropped.changed
                ));
                if let Some(trouble) = &dropped.trouble {
                    let said = format!("It could not be saved: {trouble}");
                    crate::theme::notice(ui, &said, crate::theme::WARNING);
                }
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let save = ui
                        .button(party_over::KEEP_SHOW)
                        .on_hover_text("Saves the party's show to a file of its own");
                    if ui.memory(|m| m.focused().is_none()) {
                        save.request_focus();
                    }
                    if save.clicked() {
                        keep = Some(true);
                    }
                    if crate::theme::danger_button(ui, DROP).clicked() {
                        keep = Some(false);
                    }
                });
            });
        let done = match keep {
            Some(true) => self.keep_dropped(),
            Some(false) => {
                if let Some(mut dropped) = self.party.dropped.take() {
                    dropped.show.drop_autosave();
                }
                true
            }
            None => false,
        };
        if done {
            if let Some(action) = self.party.then.take() {
                self.request(action);
            }
        }
    }

    /// Saves the show of the party that is over. False, with the question still there and why in
    /// it, when it could not be.
    fn keep_dropped(&mut self) -> bool {
        let Some(mut dropped) = self.party.dropped.take() else {
            return false;
        };
        let at = dropped.show.path.clone();
        let at = at.or_else(|| self.free_file(&dropped.show.project.name));
        let saved = at
            .ok_or_else(|| "there is no folder to save to".to_string())
            .and_then(|at| dropped.show.save_as(&at).map(|()| at));
        match saved {
            Ok(at) => {
                self.settings.push_recent(&at);
                self.settings.save();
                // The show that is open stays the one opened last.
                self.note_recent();
                self.editor.status = format!("The party's show is kept in {}.", at.display());
                true
            }
            Err(why) => {
                dropped.trouble = Some(why);
                self.party.dropped = Some(dropped);
                false
            }
        }
    }

    /// Saves the party's show under a dated name (`Party 22 December`) and announces it.
    pub(super) fn save_kept_party_show(&mut self) {
        let name = lumap_session::party::kept_party_name_now();
        let target = self.editor.path.clone().or_else(|| self.free_file(&name));
        let Some(at) = target else {
            self.panels.error =
                Some("There is no folder to save to. Leave the show, then press Ctrl+S.".into());
            return;
        };
        let label = at
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|s| s.strip_suffix(".lumap.toml"))
            .unwrap_or(&name)
            .to_string();
        self.editor.project.name.clone_from(&label);
        self.save_to(&at);
        if self.editor.path.is_some() && !self.editor.dirty {
            self.editor.status = lumap_session::party::party_keep_status(&label);
        }
    }

    /// Handles *Keep this show...*: pressed before the song-made show exists, remembers to keep
    /// it once it replaces the placeholder; otherwise saves right away.
    pub(super) fn keep_party_show(&mut self) {
        if lumap_session::party::party_songs_pending(&self.editor.project) {
            self.party.keep_when_made = true;
            self.editor.status = "Will keep this show once it is made to your songs.".into();
            return;
        }
        if self.editor.path.is_some() {
            self.save();
        } else {
            self.save_kept_party_show();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::Editor;
    use super::LumapApp;
    use lumap_core::{project::demo_project, soundtrack::Track};
    use lumap_session::{jukebox::Jukebox, party::room_of, showmaker::ShowMaker};
    use lumap_sources::audio::{player::FakeOut, FakeEar};
    use std::sync::Arc;

    fn party_app() -> LumapApp {
        let mut e = Editor::new(demo_project(), None);
        e.jukebox = Jukebox::new(Arc::new(FakeOut::new(0.0)));
        e.maker = ShowMaker::new(Arc::new(FakeEar::default()));
        let mut app = super::super::super::ui_tests::app(e);
        let room = room_of(&app.editor.project, &app.editor.base_dir()).unwrap();
        app.editor.begin_party(room, &[]).unwrap();
        app.editor.project.outside_music = false;
        app.editor.project.beatmap.made_from = None;
        app.editor.dirty = false;
        app
    }

    fn add_song(app: &mut LumapApp) {
        app.editor.project.soundtrack.tracks.push(Track {
            path: "song.flac".into(),
            title: "Song".into(),
            seconds: 120.0,
        });
    }

    fn finish_made_show(app: &mut LumapApp) {
        if app.editor.project.soundtrack.is_empty() {
            add_song(app);
        }
        app.editor.project.beatmap.made_from = Some("fp-made".into());
        app.tick_the_party();
    }

    #[test]
    fn keep_early_saves_once_made_and_marks_placeholder_replacement_unsaved() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("other.lumap.toml");
        demo_project().save(&other).unwrap();
        let mut app = party_app();
        app.settings.recent = vec![other];
        add_song(&mut app);
        app.keep_party_show();
        assert!(app.party.keep_when_made && app.editor.path.is_none());
        assert_eq!(
            app.editor.status,
            "Will keep this show once it is made to your songs."
        );
        finish_made_show(&mut app);
        assert!(!app.party.keep_when_made && app.party.saw_made_show);
        assert!(app.editor.path.clone().unwrap().is_file());
        let expected = lumap_session::party::kept_party_name_now();
        assert_eq!(
            app.editor.status,
            lumap_session::party::party_keep_status(&expected)
        );

        let mut app2 = party_app();
        finish_made_show(&mut app2);
        assert!(app2.editor.dirty && app2.editor.party_changes().is_some());
    }

    #[test]
    fn keep_on_songless_party_saves_immediately_instead_of_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("other.lumap.toml");
        demo_project().save(&other).unwrap();
        let mut app = party_app();
        app.settings.recent = vec![other];
        assert!(app.editor.project.soundtrack.is_empty());
        assert!(!app.editor.project.outside_music);
        app.keep_party_show();
        assert!(!app.party.keep_when_made);
        assert!(app.editor.path.clone().unwrap().is_file());
    }
}
