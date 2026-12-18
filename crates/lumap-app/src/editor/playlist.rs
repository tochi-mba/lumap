//! In-app multi-show playlist coordinator: steps through `self.panels.playlist`, opens each
//! show in sequence without losing live projector windows or services, starts cue 0, records
//! the entries that opted in (`entry.record`) unless the recording policy is off, and returns
//! to Ambient at the end.

use super::record::{Ask, Phase};
use super::{Editor, LumapApp, Pending};
use crate::settings::RecordPolicy;
use lumap_core::playlist::{PlaylistCommand, PlaylistEntry};
use std::path::PathBuf;
use std::time::Instant;

/// Actions triggered by the Setlist card.
#[derive(Debug, Clone, Copy)]
pub enum PlaylistAction {
    /// Add the currently open saved show file to the playlist.
    AddCurrent,
    /// Open a file picker to add a `.lumap.toml` show.
    AddFile,
    /// Remove entry `usize`.
    Remove(usize),
    /// Move entry `usize` up.
    MoveUp(usize),
    /// Move entry `usize` down.
    MoveDown(usize),
    /// Start / resume playback from entry `usize`.
    PlayFrom(usize),
    /// Skip the current entry or timer.
    SkipNext,
    /// Stop the running playlist.
    Stop,
    /// Save the playlist as a `.lumap-setlist.toml` setlist.
    SaveSetlist,
    /// Open a `.lumap-setlist.toml` setlist in place of the playlist.
    OpenSetlist,
    /// Open the setlist saved or opened last, without a dialog.
    OpenLastSetlist,
}

/// Runtime timing & recording tracking held on `LiveState` for multi-show playlist playback.
#[derive(Debug, Default)]
pub(crate) struct PlaylistState {
    pub last_tick: Option<Instant>,
    pub active_recording: bool,
    pub show_started: bool,
}

impl LumapApp {
    /// Applies a UI [`PlaylistAction`] to the playlist state.
    pub(crate) fn run_playlist_action(&mut self, action: PlaylistAction, now: Instant) {
        match action {
            PlaylistAction::AddCurrent => {
                let Some(path) = self.editor.path.as_ref() else {
                    self.editor.status =
                        "Save this show first before adding it to a playlist.".into();
                    return;
                };
                let mut entry = PlaylistEntry::new(path.display().to_string());
                if !self.editor.project.name.trim().is_empty() {
                    entry.label = self.editor.project.name.trim().to_string();
                }
                self.panels.playlist.playlist.add_entry(entry);
            }
            PlaylistAction::AddFile => {
                self.choose(
                    move |dialogs| dialogs.pick_project(),
                    move |app, answer| {
                        if let Some(path) = answer {
                            app.panels
                                .playlist
                                .playlist
                                .add_entry(PlaylistEntry::new(path.display().to_string()));
                        }
                    },
                );
            }
            PlaylistAction::Remove(i) => {
                self.panels.playlist.playlist.remove_entry(i);
            }
            PlaylistAction::MoveUp(i) => {
                self.panels.playlist.playlist.move_up(i);
            }
            PlaylistAction::MoveDown(i) => {
                self.panels.playlist.playlist.move_down(i);
            }
            PlaylistAction::PlayFrom(i) => {
                // Asked once, when a person starts it: between its shows nobody may be there.
                let first = !self.panels.playlist.phase.is_active() && !self.editor.show_mode;
                if !first || self.editor.request(Pending::Playlist(i)) {
                    self.play_playlist_from(i, now);
                }
            }
            PlaylistAction::SkipNext => {
                self.live.playlist.show_started = false;
                if let Some(cmd) = self.panels.playlist.skip_next() {
                    self.apply_playlist_command(cmd, now);
                }
            }
            PlaylistAction::Stop => {
                let playing = self.live.playlist.active_recording;
                let missed = playing.then(|| self.forget_next_recording()).flatten();
                if self.live.playlist.active_recording && self.record.active() {
                    self.record_ask(Ask::Stop, super::record::By::Hand, now);
                }
                self.live.playlist.active_recording = false;
                self.live.playlist.show_started = false;
                self.panels.playlist.stop();
                self.editor.status = missed.map_or_else(
                    || "Playlist stopped.".into(),
                    |missed| format!("Playlist stopped. {missed}"),
                );
            }
            PlaylistAction::SaveSetlist => self.save_setlist(),
            PlaylistAction::OpenSetlist => self.open_setlist(),
            PlaylistAction::OpenLastSetlist => self.open_last_setlist(),
        }
        self.sync_setlist_countdown();
    }

    /// Plays the playlist from entry `i`. False when its show could not be opened.
    pub(crate) fn play_playlist_from(&mut self, i: usize, now: Instant) -> bool {
        self.live.playlist.last_tick = Some(now);
        self.live.playlist.show_started = false;
        let started = self
            .panels
            .playlist
            .start_from(i)
            .is_some_and(|cmd| self.apply_playlist_command(cmd, now));
        self.sync_setlist_countdown();
        started
    }

    /// Saves the playlist as a setlist file, where the save dialog says.
    fn save_setlist(&mut self) {
        let playlist = self.panels.playlist.playlist.clone();
        let suggested = lumap_core::playlist::setlist_file_name(&playlist.name);
        self.choose(
            move |d| d.save_setlist(&suggested),
            move |app, answer| {
                let Some(path) = answer else {
                    return;
                };
                match super::setlist::save_setlist(&playlist, &path) {
                    Ok(written) => {
                        app.editor.status = format!("Setlist saved: {}", written.display());
                        app.remember_setlist(&written);
                    }
                    Err(why) => app.panels.error = Some(why),
                }
            },
        );
    }

    /// Opens a setlist file in place of the playlist. Not while the playlist runs.
    fn open_setlist(&mut self) {
        if self.panels.playlist.phase.is_active() {
            self.editor
                .problem("Stop the playlist before opening another setlist.");
            return;
        }
        self.choose(
            |d| d.pick_setlist(),
            |app, answer| {
                if let Some(path) = answer {
                    app.open_setlist_at(&path);
                }
            },
        );
    }

    /// Opens the setlist saved or opened last. Not while the playlist runs.
    fn open_last_setlist(&mut self) {
        if self.panels.playlist.phase.is_active() {
            self.editor
                .problem("Stop the playlist before opening another setlist.");
            return;
        }
        let Some(path) = self.settings.last_setlist.clone() else {
            self.editor
                .problem("No setlist has been saved or opened yet.");
            return;
        };
        self.panels.last_setlist = super::setlist::LastSetlist::of(Some(&path));
        if !self.panels.last_setlist.there {
            self.editor
                .problem(format!("The last setlist is gone: {}", path.display()));
            return;
        }
        self.open_setlist_at(&path);
    }

    /// Reads the setlist at `path` in place of the playlist.
    fn open_setlist_at(&mut self, path: &std::path::Path) {
        match super::setlist::load_setlist(path) {
            Ok(playlist) => {
                let count = playlist.entries.len();
                self.editor.status = format!("Setlist {}: {count} shows.", playlist.name);
                self.panels.playlist = lumap_core::playlist::PlaylistRunner::new(playlist);
                self.remember_setlist(path);
            }
            Err(why) => self.panels.error = Some(why),
        }
    }

    /// Keeps `path` in the settings as the last setlist.
    fn remember_setlist(&mut self, path: &std::path::Path) {
        self.panels.last_setlist = super::setlist::LastSetlist::of(Some(path));
        if self.settings.last_setlist.as_deref() != Some(path) {
            self.settings.last_setlist = Some(path.to_path_buf());
            self.settings.save();
        }
    }

    /// Hands the setlist's countdown to its next show to the editor, for the projectors.
    fn sync_setlist_countdown(&mut self) {
        self.editor.setlist_countdown = super::setlist::wall_countdown(&self.panels.playlist);
    }

    /// Advances countdowns, gaps, and show-completion transitions once per frame.
    pub(crate) fn tick_playlist(&mut self, now: Instant) {
        if !self.panels.playlist.phase.is_active() {
            self.live.playlist.last_tick = None;
            self.editor.setlist_countdown = None;
            return;
        }
        let prev = self.live.playlist.last_tick.replace(now).unwrap_or(now);
        let dt = now.saturating_duration_since(prev).as_secs_f64();
        let active_running = self.editor.show_running() || self.editor.cues.fade.is_some();
        if active_running {
            self.live.playlist.show_started = true;
        }
        let finished = !active_running
            && (self.live.playlist.show_started || self.editor.project.cues.is_empty());
        if let Some(cmd) = self.panels.playlist.tick(dt, finished) {
            self.apply_playlist_command(cmd, now);
        }
        self.sync_setlist_countdown();
    }

    /// Carries out what the playlist asks for. False when a show could not be opened.
    fn apply_playlist_command(&mut self, cmd: PlaylistCommand, now: Instant) -> bool {
        // A show over before its recording could begin: said beside what comes next.
        let missed = self
            .live
            .playlist
            .active_recording
            .then(|| self.forget_next_recording())
            .flatten()
            .map_or_else(String::new, |missed| format!(". {missed}"));
        if self.live.playlist.active_recording && self.record.active() {
            if self.record.phase() != Phase::Finishing {
                self.record_ask(Ask::Stop, super::record::By::Hand, now);
            }
            self.live.playlist.active_recording = false;
        }
        match cmd {
            PlaylistCommand::LoadAndPlay { path, record, .. } => {
                let p = PathBuf::from(&path);
                match Editor::open_with(&p, self.editor.cameras.clone()) {
                    Ok(mut next) => {
                        self.reset_placed_check();
                        self.editor.keep_unsaved();
                        next.adopt_services(&mut self.editor);
                        next.show_mode = self.editor.show_mode;
                        next.open_outputs.clone_from(&self.editor.open_outputs);
                        self.editor = next;
                        self.canvas.reset_view();
                        self.panels.home = false;
                        self.note_recent();
                        let clock = self.editor.sources.time();
                        self.live.playlist.show_started = self.editor.cue_go(0, clock);
                        self.editor.tick_show(clock);
                        // A film of the whole evening goes on: it is not this show's to stop.
                        let off = self.settings.record_policy == RecordPolicy::Off;
                        // One that is being finished is followed by this show's own.
                        let free = !self.record.active() || self.record.phase() == Phase::Finishing;
                        if record && !off && free {
                            self.record_ask(Ask::Start, super::record::By::Hand, now);
                            self.live.playlist.active_recording = self.record.active();
                        }
                        self.editor.status =
                            format!("Playlist: playing {}{missed}", self.editor.project.name);
                        true
                    }
                    Err(e) => {
                        self.panels.error = Some(format!("Playlist could not open {path}: {e}"));
                        self.panels.playlist.stop();
                        false
                    }
                }
            }
            PlaylistCommand::ReturnToAmbient => {
                self.live.playlist.show_started = false;
                if self.editor.project.ambient_has_pieces() {
                    self.editor.ambient_show(true);
                }
                self.editor.status = if missed.is_empty() {
                    "Playlist finished - returned to ambient.".into()
                } else {
                    format!("Playlist finished{missed}")
                };
                true
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::cues::Cue;
    use lumap_core::project::demo_project;

    fn write_show(dir: &std::path::Path, file: &str, name: &str, ambient_bg: bool) -> PathBuf {
        let mut p = demo_project();
        p.name = name.into();
        if ambient_bg {
            let src = p.sources[0].id.clone();
            let surf = p.surfaces[0].id.clone();
            p.ambient.enabled = true;
            p.ambient
                .put(lumap_core::project::Piece::new("bg", &surf, &src));
        }
        p.cues.push(Cue {
            role: None,
            wait_for_go: false,
            id: "c1".into(),
            name: "First".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            values: std::collections::BTreeMap::new(),
        });
        let path = dir.join(file);
        p.save(&path).unwrap();
        path
    }

    #[test]
    fn playlist_plays_shows_resumes_never_records_unless_asked_and_returns_to_ambient() {
        let dir = tempfile::tempdir().unwrap();
        let show_a = write_show(dir.path(), "a.lumap.toml", "Show A", false);
        let show_b = write_show(dir.path(), "b.lumap.toml", "Show B", true);

        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.settings.record_policy = RecordPolicy::PlaylistOptIn;

        let mut e0 = PlaylistEntry::new(show_a.display().to_string());
        e0.gap_seconds = 0.5;
        let mut e1 = PlaylistEntry::new(show_b.display().to_string());
        e1.gap_seconds = 0.0;
        app.panels.playlist.playlist.add_entry(e0);
        app.panels.playlist.playlist.add_entry(e1);

        let t0 = Instant::now();
        app.run_playlist_action(PlaylistAction::PlayFrom(0), t0);
        assert_eq!(app.editor.project.name, "Show A");
        assert!(
            !app.record.active(),
            "playlist record=false must not record"
        );

        let mut clock = app.editor.sources.time();
        clock += 0.05;
        app.editor.tick_show(clock);
        app.tick_playlist(t0 + std::time::Duration::from_millis(50));
        clock += 0.65;
        app.editor.tick_show(clock);
        app.tick_playlist(t0 + std::time::Duration::from_millis(700));
        assert_eq!(app.editor.project.name, "Show B");
        assert!(!app.record.active());

        clock += 0.10;
        app.editor.tick_show(clock);
        app.tick_playlist(t0 + std::time::Duration::from_millis(800));
        assert!(app.editor.status.contains("returned to ambient"));
    }

    #[test]
    fn a_setlist_is_saved_opened_again_and_counts_down_on_the_projectors() {
        use crate::editor::panels::FakeDialogs;
        let _settings = crate::editor::ui_tests::settings_guard();
        let dir = tempfile::tempdir().unwrap();
        let show = write_show(dir.path(), "a.lumap.toml", "Show A", false);
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        let mut entry = PlaylistEntry::new(show.display().to_string());
        entry.countdown_seconds = 10.0;
        app.panels.playlist.playlist.name = "Friday".into();
        app.panels.playlist.playlist.add_entry(entry);
        let saved = app.panels.playlist.playlist.clone();
        let file = dir.path().join("friday.lumap-setlist.toml");
        app.panels.dialogs = Box::new(FakeDialogs {
            setlist_save: Some(dir.path().join("friday")),
            setlist_open: Some(file.clone()),
            ..FakeDialogs::default()
        });
        let t0 = Instant::now();
        app.run_playlist_action(PlaylistAction::SaveSetlist, t0);
        assert!(file.exists(), "{}", app.editor.status);
        app.panels.playlist.playlist = lumap_core::playlist::Playlist::default();
        app.run_playlist_action(PlaylistAction::OpenSetlist, t0);
        assert_eq!(app.panels.playlist.playlist, saved);
        assert_eq!(app.editor.status, "Setlist Friday: 1 shows.");
        // Played, it counts down on the projectors before the show opens.
        assert_eq!(app.editor.setlist_countdown, None);
        app.run_playlist_action(PlaylistAction::PlayFrom(0), t0);
        let clock = app.editor.sources.time();
        let (left, total, words) = app.editor.wall_countdown(clock).unwrap();
        assert!((left - 10.0).abs() < 1e-9 && (total - 10.0).abs() < 1e-9);
        assert_eq!(words, "Next: a");
        app.tick_playlist(t0 + std::time::Duration::from_secs(4));
        assert!((app.editor.setlist_countdown.as_ref().unwrap().0 - 6.0).abs() < 1e-9);
        // Stopped, the countdown leaves the walls.
        app.run_playlist_action(PlaylistAction::Stop, t0);
        assert_eq!(app.editor.wall_countdown(clock), None);
    }
}
