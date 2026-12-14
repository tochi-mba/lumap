//! The recorder's place in the app: who may start and stop it, what keeps its camera on, and
//! what closing lumap does to a recording under way.

use super::{files, tail, Ask, Blocked, By, Music, Phase, Sound};
use crate::editor::LumapApp;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use std::time::{Duration, Instant};

/// How long closing lumap waits for a recording's file to be finished.
const CLOSE_WAIT: Duration = Duration::from_secs(15);
/// How long it waits when the show's music is being laid under the film: that reads every
/// song that was heard, which a long show needs longer for.
const CLOSE_WAIT_SOUND: Duration = Duration::from_mins(2);
/// In show mode the recording stops on the second press of its key within this long.
const TWICE: Duration = Duration::from_secs(2);

impl LumapApp {
    /// The recorder's part of a frame: what controllers and buttons asked for, "record every
    /// show", the camera kept on and handed over, and how a recording that ended went. Runs
    /// before the camera hub's own tick, which lets go of a camera nobody asked for.
    pub(crate) fn tick_record(&mut self, now: Instant) {
        if let Some(ask) = self.editor.record_ask.take() {
            self.record_ask(ask, By::Hand, now);
        }
        // A recording that starts with the show ends with the show (except under a playlist,
        // where nothing is recorded unless that playlist entry opted in).
        let live = self.editor.show_mode;
        if live != self.live.was_live {
            self.live.was_live = live;
            if live && self.settings.record_shows && !self.panels.playlist.phase.is_active() {
                self.record_ask(Ask::Start, By::Show, now);
            } else if !live && self.record.by() == Some(By::Show) {
                self.record_ask(Ask::Stop, By::Show, now);
            }
        }
        // While the go-live check is up with "record every show" on, the camera is already
        // started: a phone needs up to half a minute, and the check can say how it stands.
        let warming = self.panels.golive && self.settings.record_shows;
        let mut camera_ready = false;
        if self.record.wants_camera() || warming {
            let stream = self
                .camera_device()
                .and_then(|device| self.camera.ensure(&device, now));
            camera_ready = stream
                .as_ref()
                .and_then(|s| s.latest())
                .is_some_and(|f| !lumap_vision::feed::is_dead(f.width, f.height, &f.rgba));
            self.record.feed(stream);
        }
        // The film has no sound of its own: what the jukebox played while it was filmed is
        // laid under it when it is written, as late in the film as the camera's pictures are.
        let (jukebox, clock) = (&self.editor.jukebox, self.editor.sources.time());
        let lag = self.live.camera_lag.unwrap_or_default();
        let music = || Music {
            heard: jukebox.heard(clock),
            clock,
            lag,
        };
        if let Some(outcome) = self.record.poll_with(now, music) {
            self.editor.status = outcome.summary();
            self.record_feedback(false);
        }
        self.editor.jukebox.note(self.record.wants_camera());
        self.record_preferences();
        let mut view = self.record.view();
        view.every_show = self.settings.record_shows;
        view.blocked = self.record_blocked();
        view.camera_ready = camera_ready;
        self.editor.recording = view.active();
        self.panels.record = view;
    }

    /// What the panels changed of the recorder's preferences, remembered; and the folder
    /// field kept showing the folder in use while nobody is typing in it.
    fn record_preferences(&mut self) {
        let mut changed = false;
        if let Some(every) = self.panels.record_every.take() {
            changed |= self.settings.record_shows != every;
            self.settings.record_shows = every;
        }
        if let Some(folder) = self.panels.record_folder_set.take() {
            changed |= self.settings.record_folder != folder;
            self.settings.record_folder = folder;
        }
        if changed {
            self.settings.save();
        }
        if !self.panels.settings_open {
            self.panels
                .record_folder
                .clone_from(&self.settings.record_folder);
        }
    }

    /// Why no recording can start now, when none can.
    fn record_blocked(&mut self) -> Option<Blocked> {
        if self.camera_device().is_none() {
            return Some(if self.camera.looking() {
                Blocked::Looking
            } else {
                Blocked::NoCamera
            });
        }
        (!self.panels.ffmpeg_ok).then_some(Blocked::NoFfmpeg)
    }

    /// True while nothing may interrupt: a show is on, or a recording is being written.
    pub(crate) fn on_air(&self) -> bool {
        self.editor.show_mode || self.record.active()
    }

    /// Starts or stops the recording, as asked.
    pub(crate) fn record_ask(&mut self, ask: Ask, by: By, now: Instant) {
        let active = self.record.active();
        let start = matches!(ask, Ask::Start | Ask::Toggle) && !active;
        let stop = matches!(ask, Ask::Stop | Ask::Toggle) && active;
        if start {
            if let Some(why) = self.record_blocked() {
                self.editor.status = format!("Cannot record: {}", why.text());
                return;
            }
            let mut plan = self.record_plan();
            if let Some(name) = self.live.record_name.take() {
                plan.show = name;
            }
            if self.record.start(plan, by) {
                self.editor.status = if self.record.phase() == Phase::Waiting {
                    crate::editor::lab::warm::WAKE_PHONE.into()
                } else {
                    "Recording through the camera.".into()
                };
                self.record_feedback(true);
            } else if let Some(last) = self.record.last() {
                self.editor.status = last.summary();
            }
        } else if stop && self.record.sounding() {
            self.editor.status = "Adding the show's music to the recording.".into();
        } else if stop && self.record.phase() != Phase::Finishing {
            self.record.stop(tail(self.live.camera_lag), now);
            self.editor.status = "Finishing the recording.".into();
        }
        self.live.record_armed = None;
    }

    /// The recording key. In the editor it starts and stops. In show mode it starts at once,
    /// and stops only on a second press: a stray key must not end the film of a live show.
    pub(crate) fn record_key(&mut self, now: Instant) {
        if !(self.editor.show_mode && self.record.active()) {
            self.record_ask(Ask::Toggle, By::Hand, now);
            return;
        }
        match self.live.record_armed {
            Some(at) if now.saturating_duration_since(at) <= TWICE => {
                self.record_ask(Ask::Stop, By::Hand, now);
            }
            _ => {
                self.live.record_armed = Some(now);
                self.editor.status = "press R again to stop recording".into();
            }
        }
    }

    /// Where the next recording goes: the folder in the settings, `recordings` beside the
    /// show, then lumap's folder among the user's videos.
    pub(super) fn record_plan(&self) -> files::Plan {
        let mut folders = files::folders(
            &self.settings.record_folder,
            self.editor.path.as_deref(),
            dirs::video_dir(),
        );
        if folders.is_empty() {
            folders.extend(dirs::home_dir().map(|home| home.join("lumap recordings")));
        }
        // A show opened by a relative path still gets a folder that can be shown and copied.
        let folders = folders
            .into_iter()
            .map(|dir| std::path::absolute(&dir).unwrap_or(dir))
            .collect();
        files::Plan {
            show: self.editor.project.name.clone(),
            folders,
            space: files::disk(),
            crop: self.record_crop(),
        }
    }

    /// Where the projectors show in the camera's picture, as the scans saw it (moved with the
    /// camera when it has moved since): the part a recording keeps.
    fn record_crop(&self) -> Option<[f64; 4]> {
        let shift = self
            .live
            .moved
            .moved
            .as_ref()
            .map_or((0.0, 0.0), |m| (m.dx, m.dy));
        let surfaces = &self.editor.project.surfaces;
        let lit: Vec<[f64; 4]> = self
            .editor
            .scans
            .ready()
            .iter()
            .filter_map(|s| {
                let [x0, y0, x1, y1] = crate::editor::scan::surface::shown(s, surfaces)?;
                let (dx, dy) = (
                    shift.0 / f64::from(s.white.width),
                    shift.1 / f64::from(s.white.height),
                );
                Some([x0 + dx, y0 + dy, x1 + dx, y1 + dy])
            })
            .collect();
        lumap_sources::record::crop::around(&lit)
    }

    /// Tells an OSC controller whether a recording is on (`/record/active`), for its light.
    fn record_feedback(&self, on: bool) {
        let (Some(feedback), Ok(address)) =
            (&self.editor.feedback, ParamAddress::parse("/record/active"))
        else {
            return;
        };
        feedback.send(&ParamPatch {
            address,
            value: ParamValue::Bool(on),
        });
    }

    /// Opening another show ends the recording of this one: the film belongs to the show it
    /// was started in.
    pub(crate) fn record_ends_with_its_show(&mut self) {
        if self.record.active() {
            self.record_ask(Ask::Stop, By::Hand, Instant::now());
        }
    }

    /// Closing lumap while it records: the close is held until the file is finished, for up
    /// to [`CLOSE_WAIT`]. After that lumap closes anyway; the file then plays up to its last
    /// two seconds and is finished the next time a recording starts in its folder. While the
    /// show's music is being laid under the film the close is held for up to
    /// [`CLOSE_WAIT_SOUND`]; after that the film stays silent.
    pub(crate) fn hold_close_for_recording(&mut self, ctx: &egui::Context, now: Instant) {
        let asked = ctx.input(|i| i.viewport().close_requested());
        match self.live.closing {
            None if asked && self.record.active() => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.record.stop(Duration::ZERO, now);
                self.live.closing = Some(now);
                self.editor.status = "Finishing the recording, then closing.".into();
            }
            Some(since) => {
                let waited = now.saturating_duration_since(since);
                let patience = if self.record.sounding() {
                    self.editor.status = "Adding the music to the recording, then closing.".into();
                    CLOSE_WAIT_SOUND
                } else {
                    CLOSE_WAIT
                };
                if !self.record.active() || waited >= patience {
                    self.record.give_up_sound();
                    self.live.closing = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else if asked {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
            None => {}
        }
    }

    /// The recorder, for the lab's state.
    pub(crate) fn record_state(&self) -> serde_json::Value {
        let view = &self.panels.record;
        let phase = match view.phase {
            Phase::Off => "off",
            Phase::Waiting => "waiting",
            Phase::Recording => "recording",
            Phase::Finishing => "finishing",
        };
        serde_json::json!({
            "phase": phase,
            "seconds": view.seconds,
            "file": view.file.as_ref().map(|f| f.display().to_string()),
            "low_space": view.low_space,
            "blocked": view.blocked.map(Blocked::text),
            "camera_ready": view.camera_ready,
            "every_show": view.every_show,
            "adding_sound": view.sounding,
            "last": view.last.as_ref().map(|last| serde_json::json!({
                "sound": last.sound == Sound::Added,
                "sound_problem": match &last.sound {
                    Sound::Failed(why) => Some(why.as_str()),
                    _ => None,
                },
                "files": last.files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>(),
                "seconds": last.seconds,
                "missing": last.missing,
                "no_picture": last.no_picture,
                "problem": last.problem,
                "summary": last.summary(),
            })),
        })
    }
}
