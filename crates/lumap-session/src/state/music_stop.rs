//! Stop & *Take it back* state and helpers for the show transport.
//!
//! Kept outside `Editor` fields (keyed by `Editor::session_id`) so `state/mod.rs` stays unchanged.

use super::{Editor, Transport};
use lumap_core::cues::{run_seconds, CueRunner};
use lumap_core::soundtrack::clock;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// How long after *Stop all* the *Take it back* offer stays available, in seconds.
pub const TAKE_BACK_SECONDS: f64 = 10.0;

/// Snapshot captured when *Stop all* stops an active or paused show.
#[derive(Debug, Clone)]
pub(super) struct StoppedShow {
    pub(super) stopped_at_clock: f64,
    pub(super) elapsed: f64,
    pub(super) cues: CueRunner,
    pub(super) had_music: bool,
    pub(super) music_at: Option<f64>,
    pub(super) was_paused: bool,
    pub(super) selected_cue: Option<usize>,
}

#[derive(Debug, Default)]
struct Slot {
    last_clock: Option<f64>,
    stopped: Option<StoppedShow>,
}

fn store() -> &'static Mutex<HashMap<u64, Slot>> {
    static STORE: OnceLock<Mutex<HashMap<u64, Slot>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = store().lock() {
        guard.remove(&session_id);
    }
}

pub(super) fn note_clock(session_id: u64, now: f64) {
    if !now.is_finite() {
        return;
    }
    if let Ok(mut map) = store().lock() {
        map.entry(session_id).or_default().last_clock = Some(now);
    }
}

pub(super) fn clock_for(session_id: u64) -> Option<f64> {
    store().lock().ok()?.get(&session_id)?.last_clock
}

pub(super) fn save(session_id: u64, snap: StoppedShow) {
    if let Ok(mut map) = store().lock() {
        map.entry(session_id).or_default().stopped = Some(snap);
    }
}

pub(super) fn get(session_id: u64) -> Option<StoppedShow> {
    store().lock().ok()?.get(&session_id)?.stopped.clone()
}

pub(super) fn take(session_id: u64) -> Option<StoppedShow> {
    store()
        .lock()
        .ok()?
        .get_mut(&session_id)
        .and_then(|s| s.stopped.take())
}

pub(super) fn clear(session_id: u64) {
    if let Ok(mut map) = store().lock() {
        if let Some(slot) = map.get_mut(&session_id) {
            slot.stopped = None;
        }
    }
}

/// Captures the active or paused show before *Stop all* clears the runner and music player, and
/// sets the status prompt offering *Take it back*.
pub(super) fn record_stop(editor: &mut Editor) {
    let now = clock_for(editor.session_id).unwrap_or_else(|| editor.sources.time());
    let active = editor.cues.current.is_some()
        || editor.cues.fade.is_some()
        || editor.jukebox.playing()
        || editor.jukebox.paused()
        || editor.countdown.is_some();
    if !active {
        clear(editor.session_id);
        return;
    }
    let elapsed = editor
        .jukebox
        .position(now)
        .or_else(|| editor.cues.place(&editor.project.cues, now))
        .unwrap_or(0.0);
    save(
        editor.session_id,
        StoppedShow {
            stopped_at_clock: now,
            elapsed,
            cues: editor.cues.clone(),
            had_music: editor.jukebox.playing() || editor.jukebox.paused(),
            music_at: editor
                .jukebox
                .position(now)
                .or_else(|| editor.jukebox.last_position()),
            was_paused: editor.cues.paused.is_some() || editor.jukebox.paused(),
            selected_cue: editor.selected_cue,
        },
    );
    editor.status = format!("Stopped at {}. Take it back?", clock(elapsed));
}

/// Total duration of a show from cues and soundtrack, matching [`Editor::transport`].
fn total_seconds(editor: &Editor) -> Option<f64> {
    let soundtrack = &editor.project.soundtrack;
    match (run_seconds(&editor.project.cues), soundtrack.is_empty()) {
        (Some(list), false) => Some(list.max(soundtrack.seconds())),
        (Some(list), true) => Some(list),
        (None, false) => Some(soundtrack.seconds()),
        (None, true) => None,
    }
}

impl Editor {
    /// Seconds left to press *Take it back* after *Stop all*, or `None` once expired or cleared.
    #[must_use]
    pub fn take_stop_back_remaining(&self, now: f64) -> Option<f64> {
        let snap = get(self.session_id)?;
        if !now.is_finite() || now < snap.stopped_at_clock {
            return None;
        }
        let elapsed = now - snap.stopped_at_clock;
        (elapsed < TAKE_BACK_SECONDS).then_some((TAKE_BACK_SECONDS - elapsed).max(0.0))
    }

    /// True while *Take it back* can still undo the last *Stop all*.
    #[must_use]
    pub fn can_take_stop_back(&self, now: f64) -> bool {
        self.take_stop_back_remaining(now).is_some()
    }

    /// Undoes the last *Stop all* within `TAKE_BACK_SECONDS`: restores cues and music from
    /// where they stopped. Returns `true` when restored.
    ///
    /// Note for Ctrl+Z hook (`state/session.rs` / `shortcuts.rs`, outside this module's
    /// ownership): when `self.can_take_stop_back(now)` is true, call `self.take_stop_back(now)`.
    pub fn take_stop_back(&mut self, now: f64) -> bool {
        if !self.can_take_stop_back(now) {
            return false;
        }
        let Some(snap) = take(self.session_id) else {
            return false;
        };
        note_clock(self.session_id, now);
        self.cues = snap.cues;
        if !snap.was_paused {
            if self.cues.paused.is_none() {
                self.cues.pause(snap.stopped_at_clock);
            }
            self.cues.resume(now);
        }
        self.selected_cue = snap.selected_cue;
        if snap.had_music {
            let at = snap.music_at.unwrap_or(snap.elapsed);
            if at < self.project.soundtrack.seconds() {
                self.jukebox.play(at, now);
                if snap.was_paused {
                    self.jukebox.pause(now);
                }
            }
        }
        self.send_cue_feedback();
        self.status = format!("Back at {}.", clock(snap.elapsed));
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Timeline position of a stopped show, for the stopped clock and *Start again from here*.
    #[must_use]
    pub fn stopped_transport(&self) -> Option<Transport> {
        if self.show_running() || self.show_paused() {
            return None;
        }
        let snap = get(self.session_id)?;
        let soundtrack = &self.project.soundtrack;
        Some(Transport {
            elapsed: snap.elapsed,
            total: total_seconds(self),
            song: soundtrack
                .track_at(snap.elapsed)
                .and_then(|i| soundtrack.tracks.get(i))
                .map(lumap_core::soundtrack::Track::label),
            next_in: None,
        })
    }

    /// Starts a stopped show again from where it stopped (or was scrubbed to).
    pub fn start_again_from_here(&mut self, now: f64) -> bool {
        if self.show_running() || self.show_paused() {
            return false;
        }
        let Some(snap) = take(self.session_id) else {
            return false;
        };
        note_clock(self.session_id, now);
        let at = snap.elapsed;
        self.put_cues_at(at, now);
        if !self.project.soundtrack.is_empty() && at < self.project.soundtrack.seconds() {
            self.jukebox.play(at, now);
        }
        self.status = format!("Started again from {}.", clock(at));
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Moves a stopped show to `at` seconds on its timeline while keeping it stopped so the look
    /// on the wall matches `at` and *Start again from here* starts there.
    pub(super) fn seek_stopped_show(&mut self, at: f64, now: f64) -> bool {
        let Some(mut snap) = get(self.session_id) else {
            return false;
        };
        note_clock(self.session_id, now);
        let total = total_seconds(self);
        let at = at.clamp(0.0, total.unwrap_or(f64::MAX));
        self.put_cues_at(at, now);
        self.apply_fade_pub(now);
        snap.elapsed = at;
        snap.cues = self.cues.clone();
        snap.selected_cue = self.selected_cue;
        snap.was_paused = false;
        snap.had_music = !self.project.soundtrack.is_empty();
        snap.music_at = (!self.project.soundtrack.is_empty()
            && at < self.project.soundtrack.seconds())
        .then_some(at);
        self.cues.stop();
        save(self.session_id, snap);
        self.status = format!("Stopped at {}.", clock(at));
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::jukebox::Jukebox;
    use lumap_core::cues::Cue;
    use lumap_core::params::ParamValue;
    use lumap_core::project::demo_project;
    use lumap_core::soundtrack::Track;
    use lumap_sources::audio::player::FakeOut;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn cue(id: &str, fade: f64, follow: Option<f64>, logo: f64) -> Cue {
        let mut values = BTreeMap::new();
        values.insert(
            "/surface/logo/opacity".to_string(),
            ParamValue::Number(logo),
        );
        Cue {
            role: None,
            wait_for_go: false,
            id: id.into(),
            name: id.into(),
            fade_seconds: fade,
            follow_seconds: follow,
            values,
        }
    }

    fn show() -> (Editor, FakeOut) {
        let out = FakeOut::new(0.0);
        let mut e = Editor::new(demo_project(), None);
        e.jukebox = Jukebox::new(Arc::new(out.clone()));
        e.project.soundtrack.tracks = vec![Track {
            path: "a.flac".into(),
            title: "Opening".into(),
            seconds: 120.0,
        }];
        e.project.cues = vec![
            cue("one", 0.0, Some(60.0), 0.2),
            cue("two", 2.0, Some(60.0), 0.8),
            cue("three", 0.0, None, 0.4),
        ];
        (e, out)
    }

    #[test]
    fn stop_offers_take_it_back_for_ten_seconds_and_resumes_cues_and_song() {
        let (mut e, out) = show();
        e.sources.set_time(100.0);
        e.cue_go(0, 100.0);
        out.set_now(100.0);
        e.tick_cues(100.0);
        out.set_now(106.0);
        e.tick_cues(106.0);
        assert!(!e.can_take_stop_back(106.0));

        e.cue_stop();
        assert_eq!(e.status, "Stopped at 0:06. Take it back?");
        assert!(e.can_take_stop_back(106.0));
        assert!(e.can_take_stop_back(115.9));
        assert!(!e.show_running());
        assert!(!e.jukebox.playing());

        out.set_now(110.0);
        assert!(e.take_stop_back(110.0));
        assert!(e.show_running());
        assert!(e.jukebox.playing());
        assert!(!e.can_take_stop_back(110.0));
        assert_eq!(e.status, "Back at 0:06.");
        let t = e.transport(110.0).unwrap();
        assert!((t.elapsed - 6.0).abs() < 1e-6, "{t:?}");
    }

    #[test]
    fn after_ten_seconds_start_again_and_scrub_work_on_stopped_show() {
        let (mut e, out) = show();
        e.cue_go(0, 100.0);
        out.set_now(100.0);
        e.tick_cues(100.0);
        out.set_now(106.0);
        e.tick_cues(106.0);
        e.cue_stop();

        assert!(!e.can_take_stop_back(116.0));
        assert!(!e.take_stop_back(116.0));
        let stopped = e.stopped_transport().unwrap();
        assert!((stopped.elapsed - 6.0).abs() < 1e-6);

        // Scrubbing a stopped show updates the picture and stopped position while staying stopped.
        out.set_now(120.0);
        assert!(e.seek_show(61.0, 120.0));
        assert!(!e.show_running());
        assert_eq!(e.cues.current, Some(1));
        assert!((e.project.surface("logo").unwrap().opacity - 0.5).abs() < 1e-6);
        assert!((e.stopped_transport().unwrap().elapsed - 61.0).abs() < 1e-6);

        // Start again from here resumes cues and song at the scrubbed position.
        out.set_now(125.0);
        assert!(e.start_again_from_here(125.0));
        assert!(e.show_running());
        assert!(e.jukebox.playing());
        assert_eq!(e.status, "Started again from 1:01.");
        assert!((e.transport(125.0).unwrap().elapsed - 61.0).abs() < 1e-6);
    }

    #[test]
    fn space_after_pause_resumes_instead_of_skipping_to_next_part() {
        let (mut e, out) = show();
        e.cue_go(0, 100.0);
        out.set_now(100.0);
        e.tick_cues(100.0);
        out.set_now(102.0);
        e.tick_cues(102.0);
        assert!(e.pause_show(102.0));
        assert!(e.show_paused());
        assert_eq!(e.cues.current, Some(0));

        // Space calls cue_go_with_countdown(None, now).
        out.set_now(110.0);
        assert!(e.cue_go_with_countdown(None, 110.0));
        assert!(!e.show_paused());
        assert_eq!(e.cues.current, Some(0), "resumed instead of skipping");
        assert!(e.jukebox.playing());
    }

    #[test]
    fn status_formats_minute_and_seconds_at_stop() {
        let (mut e, out) = show();
        e.cue_go(0, 0.0);
        out.set_now(0.0);
        e.tick_cues(0.0);
        out.set_now(102.0);
        e.tick_cues(102.0);
        e.cue_stop();
        assert_eq!(e.status, "Stopped at 1:42. Take it back?");
    }

    #[test]
    fn phone_remote_publishes_stop_and_take_back_restores_and_clears_it() {
        use lumap_control::web::wire::{
            STOPPED_AT_PARAM, TAKE_BACK_PARAM, TAKE_BACK_REMAINING_PARAM,
        };
        use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};

        let (mut e, out) = show();
        e.sources.set_time(100.0);
        e.cue_go(0, 100.0);
        out.set_now(100.0);
        e.tick_cues(100.0);
        out.set_now(106.0);
        e.tick_cues(106.0);
        e.cue_stop();

        let stopped = e.build_remote_state(109.0);
        let at = stopped
            .params
            .get(STOPPED_AT_PARAM)
            .and_then(ParamValue::as_f64)
            .unwrap();
        let left = stopped
            .params
            .get(TAKE_BACK_REMAINING_PARAM)
            .and_then(ParamValue::as_f64)
            .unwrap();
        assert!((at - 6.0).abs() < 1e-6, "at={at}");
        assert!((left - 7.0).abs() < 1e-6, "left={left}");

        let patch = ParamPatch {
            address: ParamAddress::parse(TAKE_BACK_PARAM).unwrap(),
            value: ParamValue::Bool(true),
        };
        out.set_now(110.0);
        assert!(e.handle_control(&patch, 110.0));
        assert!(e.show_running());
        assert!(e.jukebox.playing());

        let resumed = e.build_remote_state(110.0);
        assert!(!resumed.params.contains_key(STOPPED_AT_PARAM));
        assert!(!resumed.params.contains_key(TAKE_BACK_REMAINING_PARAM));
    }
}
