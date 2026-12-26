//! Soundtrack editing, the show maker, and own-surface opacity snapshots so a made show that
//! fades your own surfaces out while it plays gives them back on stop and on removal.

use super::super::super::showmaker::{Picked, Report};
use super::super::new_show::NewShow;
use super::super::Editor;
use super::music_stop;
use lumap_core::autoshow::{self, Score};
use lumap_core::cues::CueRunner;
use lumap_core::soundtrack::clock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

type SavedOpacities = HashMap<u64, Vec<(String, f64)>>;

/// Saved opacities of the user's own (non-made) surfaces before a made show drives them.
/// Keyed by `Editor::session_id` (matching `music_stop.rs`) so `state/mod.rs` stays unchanged.
fn surface_snapshots() -> &'static Mutex<SavedOpacities> {
    static STORE: OnceLock<Mutex<SavedOpacities>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn save_snapshot(session_id: u64, opacities: Vec<(String, f64)>) {
    if let Ok(mut map) = surface_snapshots().lock() {
        map.insert(session_id, opacities);
    }
}

fn has_snapshot(session_id: u64) -> bool {
    surface_snapshots()
        .lock()
        .ok()
        .is_some_and(|map| map.contains_key(&session_id))
}

fn take_own_opacities(session_id: u64) -> Option<Vec<(String, f64)>> {
    surface_snapshots().lock().ok()?.remove(&session_id)
}

fn clear_snapshot(session_id: u64) {
    if let Ok(mut map) = surface_snapshots().lock() {
        map.remove(&session_id);
    }
}

/// Captures own surface opacities when a made show starts from idle, so `cue_stop` and
/// `clear_show` restore them even for a show opened from disk.
pub(super) fn note_made_show_start(editor: &mut Editor, cue_id: &str) {
    let already_running = editor.cues.since.is_some() || editor.cues.current.is_some();
    if !autoshow::is_made(cue_id) {
        if !already_running {
            clear_snapshot(editor.session_id);
        }
        return;
    }
    if already_running && has_snapshot(editor.session_id) {
        return;
    }
    if autoshow::made_cues_touch_own_surfaces(&editor.project) {
        save_snapshot(editor.session_id, autoshow::own_opacities(&editor.project));
    } else {
        clear_snapshot(editor.session_id);
    }
}

/// Restores snapshotted own surface opacities when a made show stops.
pub(super) fn restore_own_opacities_on_stop(editor: &mut Editor) {
    if let Some(saved) = take_own_opacities(editor.session_id) {
        if editor.has_made_show() {
            autoshow::restore_own_opacities(&mut editor.project, &saved);
        }
    }
}

impl Editor {
    /// Adds picked files to the soundtrack. They are read in the background (how long, what
    /// they are called) and join the list when that is done. Returns how many were sent off.
    pub fn add_songs(&mut self, files: &[PathBuf]) -> usize {
        if self.show_mode || files.is_empty() {
            return 0;
        }
        let picked = files
            .iter()
            .map(|file| Picked {
                file: file.clone(),
                stored: self.relative_path(file),
            })
            .collect();
        // A song that could not be listened to before is tried again when it is added again.
        self.maker.retry_unheard();
        self.maker.read(picked);
        files.len()
    }

    /// Edit the queue without stopping the transport or interrupting unchanged voices.
    pub(in crate::state) fn edit_soundtrack(
        &mut self,
        f: impl FnOnce(&mut lumap_core::soundtrack::Soundtrack),
    ) -> bool {
        if self.show_mode {
            return false;
        }
        let before = self.project.soundtrack.clone();
        let changed = self.edit(|p| {
            f(&mut p.soundtrack);
            p.soundtrack.length = None;
            p.beatmap.retain_songs_of(&p.soundtrack);
        });
        if changed && self.jukebox.replan(&before, &self.project.soundtrack) {
            self.status = self.soundtrack_edit_status();
        }
        changed
    }

    /// Plain-English status line when editing the song list shifted, replaced, or ended what
    /// was playing or paused.
    fn soundtrack_edit_status(&self) -> String {
        if !self.jukebox.playing() {
            return if self.project.soundtrack.is_empty() {
                "Music stopped: no songs left in the list.".into()
            } else {
                "Music stopped: the list now ends before this point in the show.".into()
            };
        }
        let Some(at) = self.jukebox.last_position() else {
            return "Music changed. Continuing from the same point in the show.".into();
        };
        let when = clock(at);
        let song = self
            .project
            .soundtrack
            .track_at(at)
            .and_then(|i| self.project.soundtrack.tracks.get(i))
            .map(lumap_core::soundtrack::Track::label);
        match (self.jukebox.paused(), song) {
            (true, Some(name)) => format!("Music changed. Paused at {when} with {name}."),
            (true, None) => format!("Music changed. Paused at {when} in the show."),
            (false, Some(name)) => {
                format!("Music changed. Continuing with {name} from {when} in the show.")
            }
            (false, None) => format!("Music changed. Continuing from {when} in the show."),
        }
    }

    /// Takes a song off the soundtrack.
    pub fn remove_song(&mut self, index: usize) -> bool {
        index < self.project.soundtrack.tracks.len()
            && self.edit_soundtrack(|s| {
                s.tracks.remove(index);
            })
    }

    /// Moves a song up (`-1`) or down (`+1`) the playing order.
    pub fn move_song(&mut self, index: usize, delta: i32) -> bool {
        let to = index as i64 + i64::from(delta);
        if to < 0 || to as usize >= self.project.soundtrack.tracks.len() || delta == 0 {
            return false;
        }
        index < self.project.soundtrack.tracks.len()
            && self.edit_soundtrack(|s| s.tracks.swap(index, to as usize))
    }

    /// Moves a song directly to `to` in the playing order (drag-to-reorder).
    pub fn move_song_to(&mut self, from: usize, to: usize) -> bool {
        let len = self.project.soundtrack.tracks.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        self.edit_soundtrack(|s| {
            let track = s.tracks.remove(from);
            s.tracks.insert(to, track);
        })
    }

    /// Sets how long one song fades into the next, in seconds.
    pub fn set_crossfade(&mut self, seconds: f64) -> bool {
        seconds.is_finite() && self.edit_soundtrack(|s| s.crossfade = seconds.clamp(0.0, 30.0))
    }

    /// True when the project holds a show that was made (not stored by hand).
    pub fn has_made_show(&self) -> bool {
        self.project.cues.iter().any(|c| autoshow::is_made(&c.id))
    }

    /// Makes the show: `seconds` long, to the soundtrack when there is one. With music the
    /// songs are listened to first, in the background, and the show appears when that is done.
    /// A show that is on is never stopped for it: the new one waits until that is over
    /// ([`Editor::new_show_note`]).
    pub fn make_show(&mut self, seconds: f64) {
        if self.show_mode {
            self.problem("The show is locked live: unlock it to make a new one.");
            return;
        }
        if self.project.soundtrack.is_empty() {
            self.put_in_show(NewShow::new(seconds, None));
        } else if self.project.beatmap.covers(&self.project.soundtrack) {
            // Every song was heard before: what was kept is the score, at once.
            let score = self.project.beatmap.score(&self.project.soundtrack);
            self.put_in_show(NewShow::new(seconds, Some(score)));
        } else {
            // Only to what nobody has listened to yet.
            let (base, kept) = (self.base_dir(), self.kept_of_songs());
            self.maker
                .listen_to_the_rest(&self.project.soundtrack, &base, seconds, kept);
        }
    }

    /// Makes the show after listening to every song again, whatever was heard before (a song
    /// whose file changed, a tempo put right by hand that should be heard afresh).
    pub fn listen_and_make(&mut self, seconds: f64) {
        if self.show_mode || self.project.soundtrack.is_empty() {
            return;
        }
        let base = self.base_dir();
        self.maker.listen(&self.project.soundtrack, &base, seconds);
    }

    /// Takes the made show out again: its layers, looks and cues. Yours stay, and own surface
    /// opacities are restored in the same undo step.
    pub fn clear_show(&mut self) -> bool {
        if self.show_mode || !self.has_made_show() {
            return false;
        }
        let saved = take_own_opacities(self.session_id);
        self.cue_stop();
        music_stop::clear(self.session_id);
        self.edit(|p| {
            if let Some(saved) = saved.as_deref() {
                autoshow::restore_own_opacities(p, saved);
            }
            autoshow::clear(p);
            p.soundtrack.length = None;
            p.beatmap.made_from = None;
            p.beatmap.clear_surfaces();
        });
        self.reload_sources();
        self.cues = CueRunner::default();
        self.selected_cue = None;
        self.status = "The made show is gone. Your own surfaces and cues are as they were.".into();
        true
    }

    /// Builds the show into the project as one undo step. The caller has seen to it that none is
    /// on ([`Editor::put_in_show`]); music that plays by itself stops.
    pub(in crate::state) fn finish_show(&mut self, seconds: f64, score: Option<&Score>) -> bool {
        let mut draft = self.project.clone();
        draft.soundtrack.length = None;
        let soft = self.soft_surfaces();
        let parts = self.surface_parts();
        let keep = draft.beatmap.keep_surfaces;
        let made = match autoshow::build_keeping(&mut draft, seconds, score, &soft, &parts, keep) {
            Ok(made) => made,
            Err(why) => {
                self.problem(why);
                return false;
            }
        };
        let saved_before =
            autoshow::made_cues_touch_own_surfaces(&draft).then(|| autoshow::own_opacities(&draft));
        // A show shorter than its music fades the music out where the show ends.
        if !draft.soundtrack.is_empty() && made.seconds < draft.soundtrack.seconds() - 0.5 {
            draft.soundtrack.length = Some(made.seconds);
        }
        // What it was made from, so the editor can tell when the music has changed since.
        draft.beatmap.made_from =
            (!draft.soundtrack.is_empty()).then(|| draft.beatmap.fingerprint(&draft.soundtrack));
        draft.beatmap.record_surfaces(&draft.surfaces);
        if !self.edit(move |p| *p = draft) {
            return false;
        }
        clear_snapshot(self.session_id);
        self.cue_stop();
        music_stop::clear(self.session_id);
        if let Some(saved) = saved_before {
            save_snapshot(self.session_id, saved);
        }
        self.reload_sources();
        self.cues = CueRunner::default();
        // Nobody stores into second place by accident: a cue is picked first.
        self.selected_cue = None;
        self.status = format!(
            "The show is made: {} long, {} scenes, {} cues. Press GO.",
            clock(made.seconds),
            made.scenes,
            made.cues
        );
        true
    }

    /// The surfaces out of their projector's focus, by its scan: thin looks blur away there.
    pub(in crate::state) fn soft_surfaces(&self) -> Vec<String> {
        self.project
            .surfaces
            .iter()
            .filter(|s| {
                self.scans
                    .get(&s.output)
                    .and_then(|scan| crate::scan::surface::seen(&scan, s))
                    .is_some_and(|seen| seen.soft())
            })
            .map(|s| s.id.clone())
            .collect()
    }

    /// Picks up what the show maker has finished: songs that were read join the soundtrack,
    /// and music that was listened to becomes the show. Then the next song nobody has heard is
    /// listened to. While a show is on, or the editor is
    /// locked live, both wait.
    pub fn poll_maker(&mut self) {
        self.put_in_waiting();
        for report in self.maker.poll() {
            match report {
                Report::Songs { tracks, failed } => self.put_in_songs(tracks, &failed),
                Report::Score {
                    score,
                    seconds,
                    failed,
                    beats,
                } => self.put_in_show(NewShow {
                    seconds,
                    score: Some(score),
                    failed,
                    beats,
                }),
                Report::Heard { file, beat } => self.put_in_heard(file, *beat),
            }
        }
        self.listen_on();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::jukebox::Jukebox;
    use lumap_core::cues::Cue;
    use lumap_core::params::ParamValue;
    use lumap_core::project::{demo_project, Project};
    use lumap_sources::audio::player::FakeOut;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn editor_with_opacity_one() -> (Editor, String) {
        let out = FakeOut::new(0.0);
        let mut p = demo_project();
        let id = p.surfaces[0].id.clone();
        p.surfaces[0].opacity = 1.0;
        let mut e = Editor::new(p, None);
        e.jukebox = Jukebox::new(Arc::new(out));
        (e, id)
    }

    #[test]
    fn clear_show_restores_user_surface_opacities_and_saves_to_disk() {
        let (mut e, id) = editor_with_opacity_one();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("restored.lumap.toml");

        e.make_show(60.0);
        assert!(e.has_made_show());
        assert_eq!(e.project.surface(&id).unwrap().opacity, 1.0);

        // Run the opening cue long enough to fade the user's surface down to 0.
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(20.0);
        assert_eq!(
            e.project.surface(&id).unwrap().opacity,
            0.0,
            "the made show faded the user's own surface out"
        );

        let undo_before = e.history.undo_len();
        assert!(e.clear_show());
        assert!(!e.has_made_show());
        assert_eq!(e.history.undo_len(), undo_before + 1, "one undo step");
        assert_eq!(
            e.project.surface(&id).unwrap().opacity,
            1.0,
            "Remove made show restored the user's own surface"
        );

        e.project.save(&path).unwrap();
        let loaded = Project::load(&path).unwrap();
        assert_eq!(
            loaded.surface(&id).unwrap().opacity,
            1.0,
            "saved file preserves the restored surface opacity"
        );
    }

    #[test]
    fn stopping_a_made_show_restores_user_surface_opacities() {
        let (mut e, id) = editor_with_opacity_one();
        e.make_show(60.0);
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(20.0);
        assert_eq!(e.project.surface(&id).unwrap().opacity, 0.0);

        e.cue_stop();
        assert_eq!(
            e.project.surface(&id).unwrap().opacity,
            1.0,
            "Stop restored the user's own surface"
        );
    }

    #[test]
    fn reopened_made_show_snapshots_and_restores_own_surface_on_stop() {
        let (mut e, id) = editor_with_opacity_one();
        e.make_show(60.0);
        // Simulate reopening from disk with an empty snapshot map.
        clear_snapshot(e.session_id);
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(20.0);
        assert_eq!(e.project.surface(&id).unwrap().opacity, 0.0);

        e.cue_stop();
        assert_eq!(e.project.surface(&id).unwrap().opacity, 1.0);
    }

    #[test]
    fn keep_surfaces_leaves_user_surfaces_lit_while_made_show_plays() {
        let (mut e, id) = editor_with_opacity_one();
        assert!(e.set_keep_surfaces(true));
        e.make_show(60.0);
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(20.0);
        assert_eq!(
            e.project.surface(&id).unwrap().opacity,
            1.0,
            "keep_surfaces keeps own surface lit during playback"
        );
    }

    #[test]
    fn stopping_a_hand_made_show_leaves_surfaces_alone() {
        let (mut e, id) = editor_with_opacity_one();
        let mut values = BTreeMap::new();
        values.insert(format!("/surface/{id}/opacity"), ParamValue::Number(0.25));
        e.project.cues.push(Cue {
            id: "mine".into(),
            name: "Mine".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            role: None,
            wait_for_go: false,
            values,
        });
        assert!(e.cue_go(0, 10.0));
        e.tick_cues(10.0);
        assert_eq!(e.project.surface(&id).unwrap().opacity, 0.25);

        e.cue_stop();
        assert_eq!(e.project.surface(&id).unwrap().opacity, 0.25);
    }

    #[test]
    fn make_show_puts_no_made_layer_on_a_box_covered_by_scan_clutter() {
        use lumap_core::geom::Vec2;
        use lumap_core::project::{demo_project, Surface};
        use lumap_core::warp::{Quad, WarpKind};
        use lumap_vision::room_features::{FeatureKind, RoomFeature};
        use lumap_vision::Rgba;

        let rect = |[l, t, r, b]: [f64; 4]| {
            [
                Vec2::new(l, t),
                Vec2::new(r, t),
                Vec2::new(r, b),
                Vec2::new(l, b),
            ]
        };
        let mut p = demo_project();
        let like = p.surfaces[0].clone();
        p.surfaces = [
            ("wall", [0.05, 0.05, 0.95, 0.9]),
            ("box", [0.6, 0.55, 0.9, 0.85]),
        ]
        .into_iter()
        .map(|(id, at)| Surface {
            id: id.into(),
            warp: WarpKind::Quad(Quad { corners: rect(at) }),
            ..like.clone()
        })
        .collect();
        let mut e = Editor::new(p, None);
        let folder = std::env::temp_dir().join("lumap-make-show-clutter");
        let mut scan = crate::scan::beam_wall(folder, 0, None);
        scan.sharp = Rgba::from_fn(720, 420, |_, _| [95, 95, 98, 100]);
        scan.features = vec![RoomFeature::from_outline(
            "clutter-1",
            FeatureKind::Clutter,
            rect([0.55, 0.5, 0.95, 0.9]).to_vec(),
        )];
        e.scans.put(scan);
        assert_eq!(
            e.surface_parts()["box"],
            autoshow::SurfacePart::KeepDark
        );

        e.make_show(60.0);
        assert!(!e.project.cues.is_empty());
        let box_layers: Vec<&str> = e
            .project
            .surfaces
            .iter()
            .filter(|s| autoshow::is_made(&s.id) && s.id.contains("box"))
            .map(|s| s.id.as_str())
            .collect();
        assert!(
            box_layers.is_empty(),
            "cluttered box got made layers: {box_layers:?}"
        );
    }
}
