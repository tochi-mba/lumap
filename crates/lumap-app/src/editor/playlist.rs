//! In-app multi-show playlist coordinator: steps through `self.panels.playlist`, opens each
//! show in sequence without losing live projector windows or services, starts cue 0, records
//! the entries that opted in (`entry.record`) unless the recording policy is off, and returns
//! to Ambient at the end.
//!
//! During a show (show mode, or a projector window open) the next show is opened ahead and the
//! last one stays on the wall until the next one's films and pictures have their first picture,
//! or have failed, or [`NEXT_SHOW_WAIT`] has passed; then it takes the wall and fires cue 0.
//! Outside a show the next one takes the editor at once.

use super::record::{Ask, Phase};
use super::{Editor, LumapApp, Pending};
use crate::settings::RecordPolicy;
use lumap_core::playlist::{PlaylistCommand, PlaylistEntry, PlaylistPhase};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The longest the last show stays on the wall while the next one's films and pictures open.
/// Probing a film and decoding a 4K picture take a second or two on a show computer, and a
/// cold ffmpeg on Windows a little more: five seconds covers that with room to spare, and a
/// probe that hangs (a sleeping network drive, a virus scanner holding the file) never keeps the
/// audience looking at the end of the last show for longer. The music waits with the pictures:
/// both start with cue 0.
pub(crate) const NEXT_SHOW_WAIT: Duration = Duration::from_secs(5);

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
    /// The next show, opened ahead while the last one stays on the wall.
    pub next: Option<NextShow>,
}

/// A show the setlist moved on to during a show, waiting for its films and pictures.
pub(crate) struct NextShow {
    /// The show, opened, with no services and no cue fired yet.
    pub editor: Box<Editor>,
    /// Whether its entry asked to be recorded.
    pub record: bool,
    /// What the last show missed of its recording, said beside this one.
    pub missed: String,
    /// When it takes the wall whatever has arrived.
    pub until: Instant,
}

impl std::fmt::Debug for NextShow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("next_show")
            .field("show", &self.editor.project.name)
            .field("arriving", &self.editor.arriving.ids())
            .field("record", &self.record)
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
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
            PlaylistAction::Remove(i) => self.take_off_playlist(i, now),
            PlaylistAction::MoveUp(i) => self.move_in_playlist(i, false),
            PlaylistAction::MoveDown(i) => self.move_in_playlist(i, true),
            // The party ends first, as for any other show, and the show that waits behind it is
            // the one that is asked about.
            PlaylistAction::PlayFrom(i) if self.editor.party_on() => {
                self.request(Pending::Playlist(i));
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
                self.live.playlist.next = None;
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

    /// Takes entry `i` off the playlist. While it runs, says what comes now.
    fn take_off_playlist(&mut self, i: usize, now: Instant) {
        let runner = &mut self.panels.playlist;
        let Some(name) = runner
            .playlist
            .entries
            .get(i)
            .map(PlaylistEntry::display_name)
        else {
            return;
        };
        let on = runner.phase == PlaylistPhase::Playing { index: i };
        runner.remove(i);
        if !runner.phase.is_active() {
            return;
        }
        if on && self.live.playlist.next.is_some() {
            // It was opened ahead and never took the wall, and the show before it is over: the
            // one after it is opened instead.
            self.live.playlist.show_started = false;
            if let Some(cmd) = self.panels.playlist.skip_next() {
                self.apply_playlist_command(cmd, now);
            }
            return;
        }
        let then = self.what_comes_next();
        self.editor.status = if on {
            format!("{name} is off the setlist. It plays on to its end, then {then}.")
        } else {
            format!("{name} is off the setlist. After this, {then}.")
        };
    }

    /// Moves entry `i` one place in the playlist, or says why it stays. While it runs, says
    /// what comes now.
    fn move_in_playlist(&mut self, i: usize, later: bool) {
        let runner = &mut self.panels.playlist;
        if let Some(why) = runner.move_blocked(i, later) {
            self.editor.status = why.into();
            return;
        }
        if later {
            runner.move_down(i);
        } else {
            runner.move_up(i);
        }
        if runner.phase.is_active() {
            self.editor.status =
                format!("Setlist changed. After this, {}.", self.what_comes_next());
        }
    }

    /// What a running playlist does after the show that is on, or after the wait, in words.
    fn what_comes_next(&self) -> String {
        self.panels.playlist.coming().map_or_else(
            || "the setlist ends".into(),
            |entry| format!("{} comes", entry.display_name()),
        )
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
            self.live.playlist.next = None;
            self.editor.setlist_countdown = None;
            return;
        }
        if self.live.playlist.next.is_some() {
            self.wait_for_next_show(now);
            self.live.playlist.last_tick = Some(now);
            self.sync_setlist_countdown();
            return;
        }
        let prev = self.live.playlist.last_tick.replace(now).unwrap_or(now);
        // Asleep or held up, a countdown and a gap stand still with the show.
        let gap = now.saturating_duration_since(prev).as_secs_f64();
        let dt = (gap - self.show_clock.missed()).max(0.0);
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
        // A show waiting to take the wall is passed over by whatever the playlist does next.
        self.live.playlist.next = None;
        // A show over before its recording could begin: said beside what comes next.
        let missed = self
            .live
            .playlist
            .active_recording
            .then(|| self.forget_next_recording())
            .flatten()
            .map_or_else(String::new, |missed| format!(". {missed}"));
        let filming = self.record.active() && self.record.phase() != Phase::Finishing;
        if self.live.playlist.active_recording && filming {
            self.record_ask(Ask::Stop, super::record::By::Hand, now);
        }
        self.live.playlist.active_recording = false;
        match cmd {
            PlaylistCommand::LoadAndPlay { path, record, .. } => {
                let p = PathBuf::from(&path);
                match Editor::open_with(&p, self.editor.cameras.clone()) {
                    Ok(next) => {
                        // On the wall, the last show stays up while this one's films and
                        // pictures open, rather than its first seconds playing to empty
                        // surfaces.
                        let on_wall = self.editor.show_mode || !self.editor.open_outputs.is_empty();
                        if on_wall && !next.arriving.ids().is_empty() {
                            self.editor.status = format!(
                                "Playlist: {} is opening; the last show stays up until it is \
                                 ready.",
                                next.project.name
                            );
                            self.live.playlist.next = Some(NextShow {
                                editor: Box::new(next),
                                record,
                                missed,
                                until: now + NEXT_SHOW_WAIT,
                            });
                        } else {
                            self.play_next_show(next, record, &missed, now);
                        }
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

    /// Looks at the show opened ahead: once its films and pictures have arrived (or failed), or
    /// [`NEXT_SHOW_WAIT`] has passed, it takes the wall.
    fn wait_for_next_show(&mut self, now: Instant) {
        let Some(next) = self.live.playlist.next.as_mut() else {
            return;
        };
        next.until += Duration::from_secs_f64(self.show_clock.missed());
        next.editor.sources.set_time(self.editor.sources.time());
        next.editor.poll_arriving();
        let ready = next.editor.arriving.ids().is_empty();
        if !ready && now < next.until {
            return;
        }
        let Some(next) = self.live.playlist.next.take() else {
            return;
        };
        if !ready {
            log::warn!(
                "the next show took the wall after {} s with {} still opening",
                NEXT_SHOW_WAIT.as_secs(),
                next.editor.arriving.ids().join(", ")
            );
        }
        self.play_next_show(*next.editor, next.record, &next.missed, now);
    }

    /// Puts `next` in the place of the show on the wall, keeping the windows, show mode and
    /// services, and fires its cue 0.
    fn play_next_show(&mut self, mut next: Editor, record: bool, missed: &str, now: Instant) {
        // What opening it said (a film that failed, a consent still to give) stays said.
        let opened = std::mem::take(&mut next.status);
        self.reset_placed_check();
        self.editor.keep_unsaved();
        next.adopt_services(&mut self.editor);
        next.show_mode = self.editor.show_mode;
        next.follow_in_playlist(&mut self.editor);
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
            // Without a camera it waits for one, and ends with this show all the same.
            self.record_show(super::record::By::Hand, now);
            self.live.playlist.active_recording = self.record.active() || self.show_waits();
        }
        let playing = format!("Playlist: playing {}{missed}", self.editor.project.name);
        self.editor.status = match opened.trim() {
            "" | "ready" => playing,
            opened => format!("{playing}. {opened}"),
        };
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
        app.tick_playlist(t0 + Duration::from_millis(50));
        clock += 0.65;
        app.editor.tick_show(clock);
        app.tick_playlist(t0 + Duration::from_millis(700));
        assert_eq!(app.editor.project.name, "Show B");
        assert!(!app.record.active());

        clock += 0.10;
        app.editor.tick_show(clock);
        app.tick_playlist(t0 + Duration::from_millis(800));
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
        app.tick_playlist(t0 + Duration::from_secs(4));
        assert!((app.editor.setlist_countdown.as_ref().unwrap().0 - 6.0).abs() < 1e-9);
        // Stopped, the countdown leaves the walls.
        app.run_playlist_action(PlaylistAction::Stop, t0);
        assert_eq!(app.editor.wall_countdown(clock), None);
    }

    #[test]
    fn two_rounds_of_a_show_in_a_failing_folder_keep_the_live_changes_of_both() {
        use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
        let _settings = crate::editor::ui_tests::settings_guard();
        let dir = tempfile::tempdir().unwrap();
        let show = write_show(dir.path(), "a.lumap.toml", "Show A", false);
        // The show can be read and not written, for any user: folders stand where its new file
        // and its autosave would go. (With its folder gone the next round could not open.)
        let blocks = [
            dir.path()
                .join(format!(".a.lumap.toml.tmp-{}", std::process::id())),
            crate::autosave::autosave_path(&show),
        ];
        for block in &blocks {
            std::fs::create_dir_all(block.join("in the way")).unwrap();
        }
        let live = |app: &mut LumapApp, address: &str, value: f64| {
            let clock = app.editor.sources.time();
            let patch = ParamPatch {
                address: ParamAddress::parse(address).unwrap(),
                value: ParamValue::Number(value),
            };
            assert!(app.editor.handle_control(&patch, clock));
            assert!(!app.editor.write_kept(clock + 10.0));
        };
        let held = |file: &std::path::Path| {
            let p = lumap_core::project::Project::load(file).unwrap();
            let (left, right) = (&p.outputs[0], &p.outputs[1]);
            (left.blend.right.width, right.color.brightness)
        };
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor.enter_show_mode();
        for _ in 0..2 {
            let mut entry = PlaylistEntry::new(show.display().to_string());
            entry.gap_seconds = 0.0;
            app.panels.playlist.playlist.add_entry(entry);
        }
        let t0 = Instant::now();
        app.run_playlist_action(PlaylistAction::PlayFrom(0), t0);
        live(&mut app, "/output/left/blend/right/width", 0.35);
        let copy = crate::autosave::fallback_path(&show).unwrap();
        assert_eq!(held(&copy).0.to_bits(), 0.35_f64.to_bits());

        let mut clock = app.editor.sources.time();
        for i in 1..40_u32 {
            if app.panels.playlist.phase == (PlaylistPhase::Playing { index: 1 }) {
                break;
            }
            clock += 0.1;
            app.editor.tick_show(clock);
            app.tick_playlist(t0 + Duration::from_millis(100) * i);
        }
        assert_eq!(
            app.panels.playlist.phase,
            PlaylistPhase::Playing { index: 1 }
        );
        live(&mut app, "/output/right/brightness", 0.8);
        assert_eq!(held(&copy), (0.35, 0.8), "both rounds, in one copy");
        assert_eq!(
            app.editor.safety.as_ref().unwrap().tries,
            1,
            "the folder was tried once in the whole session"
        );
        assert_ne!(held(&show), (0.35, 0.8));

        for block in &blocks {
            std::fs::remove_dir_all(block).unwrap();
        }
        app.editor.exit_show_mode();
        assert_eq!(held(&show), (0.35, 0.8));
    }

    /// A show like [`write_show`] whose first content is a picture, `pic.png`, beside it. The
    /// picture's source id is returned with the path.
    fn write_show_with_a_picture(dir: &std::path::Path, name: &str) -> (PathBuf, String) {
        let path = write_show(dir, "pictured.lumap.toml", name, false);
        image::RgbaImage::from_pixel(4, 2, image::Rgba([200, 10, 10, 255]))
            .save(dir.join("pic.png"))
            .unwrap();
        let mut p = lumap_core::project::Project::load(&path).unwrap();
        p.sources[0].kind = lumap_core::project::SourceKind::Image {
            path: "pic.png".into(),
        };
        p.save(&path).unwrap();
        (path, p.sources[0].id.clone())
    }

    /// A live app whose setlist plays show A (no pictures), then `next`. Returns the app, the
    /// time show A finished and the moment the setlist moved on.
    fn live_setlist_to(next: &std::path::Path, live: bool) -> (LumapApp, Instant) {
        let dir = tempfile::tempdir().unwrap();
        let show_a = write_show(dir.path(), "a.lumap.toml", "Show A", false);
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        if live {
            app.editor.enter_show_mode();
        }
        let mut e0 = PlaylistEntry::new(show_a.display().to_string());
        e0.gap_seconds = 0.5;
        app.panels.playlist.playlist.add_entry(e0);
        app.panels
            .playlist
            .playlist
            .add_entry(PlaylistEntry::new(next.display().to_string()));
        let t0 = Instant::now();
        app.run_playlist_action(PlaylistAction::PlayFrom(0), t0);
        assert_eq!(app.editor.project.name, "Show A", "{}", app.editor.status);
        let mut clock = app.editor.sources.time() + 0.05;
        app.editor.tick_show(clock);
        app.tick_playlist(t0 + Duration::from_millis(50));
        clock += 0.65;
        app.editor.tick_show(clock);
        let moved = t0 + Duration::from_millis(700);
        app.tick_playlist(moved);
        (app, moved)
    }

    #[test]
    fn during_a_show_the_last_show_stays_up_until_the_next_ones_picture_has_arrived() {
        let dir = tempfile::tempdir().unwrap();
        let (show_b, pic) = write_show_with_a_picture(dir.path(), "Show B");
        let (mut app, moved) = live_setlist_to(&show_b, true);
        assert_eq!(
            app.editor.project.name, "Show A",
            "show B's picture is still opening: the last show stays on the wall"
        );
        assert!(app.live.playlist.next.is_some());
        assert!(
            app.editor.status.contains("Show B is opening"),
            "{}",
            app.editor.status
        );
        // Frames go by, well inside the wait, until the picture has arrived.
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut now = moved;
        while app.editor.project.name == "Show A" && Instant::now() < deadline {
            now += Duration::from_millis(1);
            app.tick_playlist(now);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            now < moved + NEXT_SHOW_WAIT,
            "it did not wait out the bound"
        );
        assert_eq!(app.editor.project.name, "Show B");
        assert!(
            app.editor.sources.frame(&pic).is_some(),
            "show B takes the wall with its picture there"
        );
        assert!(app.editor.show_mode, "still live");
        assert!(app.live.playlist.show_started, "its cue 0 was fired");
        assert!(app.live.playlist.next.is_none());
        assert!(
            app.editor.status.starts_with("Playlist: playing Show B"),
            "{}",
            app.editor.status
        );
    }

    #[test]
    fn during_a_show_the_next_show_takes_the_wall_when_the_wait_runs_out() {
        let dir = tempfile::tempdir().unwrap();
        let (show_b, _) = write_show_with_a_picture(dir.path(), "Show B");
        let (mut app, moved) = live_setlist_to(&show_b, true);
        assert_eq!(app.editor.project.name, "Show A");
        app.tick_playlist(moved + NEXT_SHOW_WAIT);
        assert_eq!(app.editor.project.name, "Show B");
        assert!(app.editor.show_mode);
        assert!(app.live.playlist.show_started, "its cue 0 was fired");
    }

    #[test]
    fn outside_a_show_the_next_show_opens_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let (show_b, _) = write_show_with_a_picture(dir.path(), "Show B");
        let (app, _) = live_setlist_to(&show_b, false);
        assert_eq!(app.editor.project.name, "Show B");
        assert!(app.live.playlist.next.is_none());
    }

    #[test]
    fn stopping_the_setlist_drops_the_show_waiting_to_take_the_wall() {
        let dir = tempfile::tempdir().unwrap();
        let (show_b, _) = write_show_with_a_picture(dir.path(), "Show B");
        let (mut app, moved) = live_setlist_to(&show_b, true);
        assert!(app.live.playlist.next.is_some());
        app.run_playlist_action(PlaylistAction::Stop, moved);
        assert!(app.live.playlist.next.is_none());
        app.tick_playlist(moved + NEXT_SHOW_WAIT);
        assert_eq!(
            app.editor.project.name, "Show A",
            "the stopped setlist plays nothing"
        );
    }

    #[test]
    fn an_entry_taken_off_while_the_setlist_runs_neither_skips_nor_repeats_a_show() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        for name in ["a", "b", "c", "d"] {
            let show = write_show(dir.path(), &format!("{name}.lumap.toml"), name, false);
            let mut entry = PlaylistEntry::new(show.display().to_string());
            entry.gap_seconds = 0.0;
            app.panels.playlist.playlist.add_entry(entry);
        }
        let t0 = Instant::now();
        app.run_playlist_action(PlaylistAction::PlayFrom(1), t0);
        assert_eq!(app.editor.project.name, "b");
        // One that has been, or is not wanted, goes: the place is kept.
        app.run_playlist_action(PlaylistAction::Remove(0), t0);
        assert_eq!(
            app.panels.playlist.phase,
            PlaylistPhase::Playing { index: 0 }
        );
        assert!(
            app.editor.status.contains("c comes"),
            "{}",
            app.editor.status
        );
        // The one that is on does not move, and says so.
        app.run_playlist_action(PlaylistAction::MoveDown(0), t0);
        assert_eq!(app.editor.status, lumap_core::playlist::IS_ON);
        // The two still to come change places.
        app.run_playlist_action(PlaylistAction::MoveUp(2), t0);
        assert!(
            app.editor.status.contains("d comes"),
            "{}",
            app.editor.status
        );
        // The one that is on is taken off: it plays on, then d and c come, once each.
        app.run_playlist_action(PlaylistAction::Remove(0), t0);
        assert_eq!(app.editor.project.name, "b");
        assert_eq!(
            app.editor.status,
            "b is off the setlist. It plays on to its end, then d comes."
        );
        let mut seen = vec![app.editor.project.name.clone()];
        let mut clock = app.editor.sources.time();
        for i in 1..40_u32 {
            clock += 0.1;
            app.editor.tick_show(clock);
            app.tick_playlist(t0 + Duration::from_millis(100) * i);
            if seen.last() != Some(&app.editor.project.name) {
                seen.push(app.editor.project.name.clone());
            }
        }
        assert_eq!(seen, ["b", "d", "c"]);
        assert_eq!(app.panels.playlist.phase, PlaylistPhase::Finished);
    }

    #[test]
    fn a_show_taken_off_while_it_waits_to_take_the_wall_never_takes_it() {
        let dir = tempfile::tempdir().unwrap();
        let (show_b, _) = write_show_with_a_picture(dir.path(), "Show B");
        let show_c = write_show(dir.path(), "c.lumap.toml", "Show C", false);
        let (mut app, moved) = live_setlist_to(&show_b, true);
        app.panels
            .playlist
            .playlist
            .add_entry(PlaylistEntry::new(show_c.display().to_string()));
        assert!(app.live.playlist.next.is_some());
        app.run_playlist_action(PlaylistAction::Remove(1), moved);
        app.tick_playlist(moved + NEXT_SHOW_WAIT);
        assert_eq!(app.editor.project.name, "Show C", "{}", app.editor.status);
    }
}
