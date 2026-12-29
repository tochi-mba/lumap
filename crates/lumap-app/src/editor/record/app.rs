//! The recorder's place in the app: who may start and stop it, what keeps its camera on, and
//! what closing lumap does to a recording under way.

use super::{
    angles, files, tail, takes, Ask, Blocked, By, CardTarget, Music, Phase, Sound, Trouble,
    NO_CAMERA_YET,
};
use crate::editor::panels::steps::test_shot::ShotSeen;
use crate::editor::scan::times::How;
use crate::editor::LumapApp;
use crate::settings::RecordPolicy;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_session::sighting::Sees;
use lumap_session::state::private_here::Say;
use std::time::{Duration, Instant};

/// How long closing lumap waits for a recording's file to be finished.
const CLOSE_WAIT: Duration = Duration::from_secs(15);
/// How long it waits when the show's music is being laid under the film: that reads every
/// song that was heard, which a long show needs longer for.
const CLOSE_WAIT_SOUND: Duration = Duration::from_mins(2);
/// Said of a film with music from a camera whose delay nobody has measured.
const UNMEASURED: &str = "The music may be out of step: this camera's delay is not measured yet. \
                          A scan measures it, and so does the flash at the start of a recording.";
/// What is said when a recording is asked for while the one before it is being finished.
pub(crate) const RECORD_NEXT: &str =
    "The last recording is still being finished. This one starts right after it.";

/// What the status line says when Blackout keeps the sync flash off the wall.
pub(in crate::editor) const NO_FLASH_UNDER_BLACKOUT: &str =
    "The wall is blacked out, so the projectors did not flash to line the cameras up.";

impl LumapApp {
    /// The recorder's part of a frame: what controllers and buttons asked for, recording
    /// shows that go live, the camera kept on and handed over, and how a recording that ended
    /// went. Runs before the camera hub's own tick, which lets go of a camera nobody asked for.
    pub(crate) fn tick_record(&mut self, now: Instant) {
        if let Some(ask) = self.editor.record_ask.take() {
            let asker = self
                .editor
                .record_asker
                .take()
                .unwrap_or(lumap_core::recording_consent::RecordingAsker::PersonUi);
            self.record_ask_as(ask, asker, By::Hand, now);
        }
        // A recording that starts with the show ends with the show; under a playlist it is one
        // film of them all.
        let every_show = self.settings.record_policy == RecordPolicy::EveryLiveShow;
        self.follow_show(every_show, now);
        // While the go-live check is up with every live show recorded, the camera is already
        // started: a phone needs up to half a minute, and the check can say how it stands.
        let warming = self.panels.golive && every_show;
        self.tick_film(warming, now);
        let (camera_ready, trouble) = if self.record.wants_camera() || warming {
            self.feed_recorder(now)
        } else {
            (false, None)
        };
        self.tick_flash(now);
        if let Some(id) = self.panels.record_card.pull.take() {
            self.pull_card(&id);
        }
        if let Some(stage) = self.record.poll_card() {
            self.editor.status = stage.text();
            // The pulled clip is listed with its take.
            self.panels.cut.ask = Some(crate::editor::panels::steps::record_cut::CutAsk::Scan);
        }
        // The film has no sound of its own: what the jukebox played while it was filmed is
        // laid under it when it is written, as late in the film as the camera's pictures are.
        let (main, angles) = self.filming();
        let lag = self.lag_of(main.as_deref());
        let lags: Vec<(String, Duration)> = angles
            .iter()
            .filter_map(|(name, key)| Some((name.clone(), self.editor.scans.lag(key)?)))
            .collect();
        let (jukebox, clock) = (&self.editor.jukebox, self.editor.sources.time());
        let music = || Music {
            heard: jukebox.heard(clock),
            clock,
            lag: lag.unwrap_or_default(),
            lags,
        };
        if let Some(outcome) = self.record.poll_with(now, music) {
            self.take_ended(&outcome, main.as_deref(), &angles, lag);
            self.record_feedback(false);
            // Listed off the frame loop, so the last take's line can offer its delete.
            self.panels.cut.ask = Some(crate::editor::panels::steps::record_cut::CutAsk::Scan);
        }
        self.start_next_recording(now);
        self.editor.jukebox.note(self.record.wants_camera());
        self.record_preferences();
        let mut view = self.record.view();
        view.every_show = every_show;
        view.blocked = self.record_blocked();
        view.camera_ready = camera_ready;
        view.trouble = view.trouble.or(trouble.filter(|_| !view.active()));
        view.wanted = self.show_waits();
        self.say_trouble(&view);
        self.editor.recording = view.active();
        self.panels.record = view;
    }

    /// Says it once when something goes wrong with the film under way, and once when it is right
    /// again: the pill shows it all the while, and this is what calls somebody to the pill.
    fn say_trouble(&mut self, view: &super::View) {
        let was = &self.panels.record;
        if view.phase != Phase::Recording || view.trouble == was.trouble {
            return;
        }
        self.editor.status = match view.trouble {
            Some(trouble) => format!("Recording: {}", trouble.says()),
            None if was.phase == Phase::Recording => {
                "Recording: the camera's picture is good again.".into()
            }
            None => return,
        };
    }

    /// Keeps the show's camera on and hands the recorder its stream, and the other cameras' that
    /// film the take. Returns whether the camera shows the room, and what is wrong with its
    /// picture that a film of it would show.
    fn feed_recorder(&mut self, now: Instant) -> (bool, Option<Trouble>) {
        let device = self.camera_device();
        let stream = device
            .as_deref()
            .and_then(|device| self.camera.ensure(device, now));
        let ready = stream
            .as_ref()
            .and_then(|s| s.latest())
            .is_some_and(|f| !lumap_vision::feed::is_dead(f.width, f.height, &f.rgba));
        let key = device.as_deref().unwrap_or_default();
        let off_wall = self.editor.sees_wall(key) == Sees::No;
        // A film under way is judged by its own writer.
        let burnt = !self.record.wants_camera() && self.wall_burnt(stream.as_ref(), now);
        self.record.feed(stream);
        self.record.note_off_wall(off_wall);
        // The other cameras chosen to film the take, through the hub like every camera.
        if self.record.wants_camera() {
            let streams: Vec<_> = self
                .record_angles(device.as_deref())
                .into_iter()
                .map(|(name, key)| (name, self.camera.ensure(&key, now)))
                .collect();
            self.record.feed_angles(&streams);
        }
        let trouble = if self.camera.is_frozen(key) {
            Some(Trouble::Stuck)
        } else {
            let burnt = burnt.then_some(Trouble::Burnt);
            off_wall.then_some(Trouble::NotWall).or(burnt)
        };
        (ready, trouble)
    }

    /// The cameras that film the take under way: the show's own, and the others by the name
    /// their films carry, each with the key the hub opens it by. Nothing is asked of the
    /// cameras while nothing records.
    fn filming(&mut self) -> (Option<String>, Vec<(String, String)>) {
        if self.record.phase() == Phase::Off {
            return (None, Vec::new());
        }
        let main = self.camera_device();
        let (names, keys): (Vec<_>, Vec<_>) =
            self.record_angles(main.as_deref()).into_iter().unzip();
        let angles = angles::unique(&names).into_iter().zip(keys).collect();
        (main, angles)
    }

    /// Says how a recording went, and keeps the delays its sync flash measured for the films to
    /// come. `lag` is the show's camera's as it was known before.
    fn take_ended(
        &mut self,
        outcome: &super::Outcome,
        main: Option<&str>,
        angles: &[(String, String)],
        lag: Option<Duration>,
    ) {
        for (camera, lag) in &outcome.lags {
            let key = match camera {
                None => main,
                Some(name) => angles
                    .iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, key)| key.as_str()),
            };
            if let Some(key) = key {
                self.editor.scans.note_lag(key, *lag, How::Flash);
            }
        }
        self.film_was_whole(outcome, main);
        let mut said = outcome.summary();
        let measured = lag.is_some() || outcome.lags.iter().any(|(camera, _)| camera.is_none());
        if outcome.sound == Sound::Added && !measured {
            said.push(' ');
            said.push_str(UNMEASURED);
        }
        self.editor.status = said;
    }

    /// How far `camera` runs behind the projectors: as it was last measured, kept from one day
    /// to the next, else what the last scan here found.
    pub(in crate::editor) fn lag_of(&self, camera: Option<&str>) -> Option<Duration> {
        camera
            .and_then(|key| self.editor.scans.lag(key))
            .or(self.live.camera_lag)
    }

    /// The other cameras chosen to film each take, by the name their films carry and the name
    /// the camera hub opens them by: never the show's own camera (`main`).
    pub(in crate::editor) fn record_angles(&self, main: Option<&str>) -> Vec<(String, String)> {
        let chosen = &self.settings.record_cameras;
        crate::editor::panels::steps::record::others(&self.editor.project.camera.views)
            .into_iter()
            .filter(|(slot, _)| chosen.contains(&slot.id))
            .map(|(slot, name)| (name, slot.hub_key()))
            .filter(|(_, key)| Some(key.as_str()) != main && !key.is_empty())
            .collect()
    }

    /// The projectors' sync flash: asked for when a recording starts with it on and no show
    /// running, shown once every camera films, and over after half a second. A show that goes
    /// live meanwhile is never interrupted by it, and a Blackout takes it back, even one on the
    /// wall: the wall stays dark, the films are not lined up by a flash cut short, and the
    /// status line says why.
    fn tick_flash(&mut self, now: Instant) {
        if self.editor.project.blackout {
            if self.record.drop_flash(now) {
                self.editor.sync_flash = None;
                self.editor.status = NO_FLASH_UNDER_BLACKOUT.into();
            }
        } else if !self.editor.show_mode && self.record.flash_due(now) {
            self.editor.sync_flash = Some(now);
        }
        if self
            .editor
            .sync_flash
            .is_some_and(|at| now.saturating_duration_since(at) >= angles::FLASH)
        {
            self.editor.sync_flash = None;
        }
    }

    /// Starts pulling the card of the action camera `id` beside the last take.
    fn pull_card(&mut self, id: &str) {
        let others =
            crate::editor::panels::steps::record::others(&self.editor.project.camera.views);
        let Some((slot, name)) = others.into_iter().find(|(s, _)| s.id == id) else {
            return;
        };
        let address = slot.hub_key();
        // Its card is read down a connection of its own, which no camera's opening passes.
        let say = self.editor.camera_say(&address);
        if say.is_some_and(|say| say != Say::Yes) {
            self.editor.status = format!(
                "{name} was not called: nobody has allowed its address on this computer. Answer \
                 on its card in Rig."
            );
            return;
        }
        let show = self.editor.project.name.clone();
        let take = self.record.last().and_then(|last| {
            let film = last.files.first()?;
            let file = film.file_name()?.to_string_lossy().into_owned();
            let (number, _) = takes::parse(&file, &files::clean_name(&show))?;
            Some((film.parent()?.to_path_buf(), number))
        });
        let Some((folder, take)) = take else {
            self.editor.status = "Cannot pull the card: record a take first.".into();
            return;
        };
        let target = CardTarget {
            address,
            port: self.record.card_port(),
            camera: name.clone(),
            folder,
            show,
            take,
        };
        self.editor.status = match self.record.pull_card(target) {
            Ok(()) => format!(
                "Pulling the clip off {name}'s card. That ends its live picture: take its battery \
                 out and back in to have it again."
            ),
            Err(why) => format!("Cannot pull the card: {why}."),
        };
    }

    /// What the panels changed of the recorder's preferences, remembered; and the folder
    /// field kept showing the folder in use while nobody is typing in it.
    fn record_preferences(&mut self) {
        let mut changed = false;
        let card = &mut self.panels.record_card;
        if let Some((id, on)) = card.choose.take() {
            let chosen = &mut self.settings.record_cameras;
            chosen.retain(|c| *c != id);
            if on {
                chosen.push(id);
            }
            changed = true;
        }
        if let Some(flash) = card.flash_set.take() {
            changed |= self.settings.record_flash != flash;
            self.settings.record_flash = flash;
        }
        card.chosen.clone_from(&self.settings.record_cameras);
        card.flash = self.settings.record_flash;
        if let Some(policy) = self.panels.record_policy_set.take() {
            changed |= self.settings.record_policy != policy;
            self.settings.record_policy = policy;
        }
        self.panels.record_policy = self.settings.record_policy;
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
    pub(super) fn record_blocked(&mut self) -> Option<Blocked> {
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

    /// Starts or stops the recording, as asked. One asked for while the last is being finished
    /// starts when that is done.
    pub(crate) fn record_ask(&mut self, ask: Ask, by: By, now: Instant) {
        self.record_ask_as(
            ask,
            lumap_core::recording_consent::RecordingAsker::PersonUi,
            by,
            now,
        );
    }

    /// Starts or stops the recording through the single recording consent gate.
    pub(crate) fn record_ask_as(
        &mut self,
        ask: Ask,
        asker: lumap_core::recording_consent::RecordingAsker,
        by: By,
        now: Instant,
    ) {
        use lumap_core::recording_consent::{
            check_recording_permission, external_action_notice, RecordingAction, RecordingDecision,
        };
        if let RecordingDecision::Refused { message } = check_recording_permission(asker) {
            self.editor.status = message.to_string();
            return;
        }
        let active = self.record.active();
        let action = match ask {
            Ask::Start => RecordingAction::Start,
            Ask::Stop => RecordingAction::Stop,
            Ask::Toggle if active => RecordingAction::Stop,
            Ask::Toggle => RecordingAction::Start,
        };
        if self.record.phase() == Phase::Finishing {
            if ask == Ask::Start {
                self.live.record_next = Some((self.editor.project.name.clone(), by));
                self.live.record_waits = None;
                self.editor.status = RECORD_NEXT.into();
                return;
            }
            if let Some(missed) = self.forget_next_recording() {
                self.editor.status = missed;
                return;
            }
        }
        if !active && self.show_waits() {
            // A show waits for a camera. Only Stop gives that up: a stray key must not lose the
            // film of a live show.
            self.editor.status = if ask == Ask::Stop {
                self.forget_next_recording().unwrap_or_default()
            } else {
                NO_CAMERA_YET.into()
            };
            return;
        }
        let start = matches!(ask, Ask::Start | Ask::Toggle) && !active;
        let stop = matches!(ask, Ask::Stop | Ask::Toggle) && active;
        if start {
            if let Some(why) = self.record_blocked() {
                self.editor.status = format!("Cannot record: {}", why.text());
                return;
            }
            let camera = self.camera_device();
            let mut plan = self.record_plan(camera.as_deref());
            if let Some(name) = self.live.record_name.take() {
                plan.show = name;
            }
            if self.record.start(plan, by) {
                // Lights the projectors only when no show is on and the wall is not blacked out.
                let dark = self.editor.project.blackout;
                if self.settings.record_flash && !self.editor.show_mode && !dark {
                    self.record.ask_flash(now);
                }
                self.editor.status = if self.record.phase() == Phase::Waiting {
                    crate::editor::lab::warm::WAKE_PHONE.into()
                } else if dark && self.settings.record_flash && !self.editor.show_mode {
                    format!("Recording through the camera. {NO_FLASH_UNDER_BLACKOUT}")
                } else if let Some(notice) = external_action_notice(asker, action) {
                    notice.to_string()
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
            let camera = self.camera_device();
            let lag = self.lag_of(camera.as_deref());
            self.record.stop(tail(lag), now);
            self.editor.status = external_action_notice(asker, action)
                .unwrap_or("Finishing the recording.")
                .to_string();
        }
        self.live.record_armed = None;
    }

    /// The recording key. In the editor it starts and stops. In show mode it starts at once,
    /// and stops only on a second press: a stray key must not end the film of a live show.
    pub(crate) fn record_key(&mut self, now: Instant) {
        use lumap_core::recording_consent::{
            RecordingAction, RecordingAsker, RecordingDecision, LIVE_STOP_CONFIRM_SECS,
        };
        if let Some(at) = self.live.record_armed {
            if now.saturating_duration_since(at) > Duration::from_secs_f64(LIVE_STOP_CONFIRM_SECS) {
                self.editor.record_stop_guard.reset();
                self.live.record_armed = None;
            }
        }
        let decision = self.editor.record_stop_guard.check(
            RecordingAsker::Shortcut,
            RecordingAction::Toggle,
            self.record.active(),
            self.editor.show_mode,
            self.editor.sources.time(),
        );
        match decision {
            RecordingDecision::Allowed => {
                self.record_ask_as(Ask::Toggle, RecordingAsker::Shortcut, By::Hand, now);
            }
            RecordingDecision::NeedsSecondPress { .. } => {
                self.live.record_armed = Some(now);
                self.editor.status = "press R again to stop recording".into();
            }
            RecordingDecision::Refused { message } => {
                self.editor.status = message.to_string();
            }
        }
    }

    /// Where the next recording goes: the folder in the settings, `recordings` beside the
    /// show, then lumap's folder among the user's videos.
    pub(super) fn record_plan(&self, camera: Option<&str>) -> files::Plan {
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
            crop: self.record_crop(camera),
        }
    }

    /// Where the projectors show in the camera's picture, as the scans saw it (moved with the
    /// camera when it has moved since): the part a recording keeps. Only scans made through
    /// `camera` count: where another camera saw the projection says nothing of this one's
    /// picture, and a film cut to that would be of the wrong part of the room.
    pub(crate) fn record_crop(&self, camera: Option<&str>) -> Option<[f64; 4]> {
        let camera = camera.unwrap_or_default();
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
            .filter(|s| s.eye(camera).is_some_and(|eye| eye.main))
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
        if self.record.active() || self.show_waits() {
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
                self.live.record_next = None;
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
            "trouble": view.trouble.map(Trouble::pill),
            "waits_for_camera": view.waits(),
            "test_shot": self.panels.record_card.film.seen().map(ShotSeen::says),
            "film_size": self.panels.record_card.film.size,
            "every_show": view.every_show,
            "adding_sound": view.sounding,
            "angles": view.angles,
            "card": view.card.as_ref().map(|(camera, stage)| serde_json::json!({
                "camera": camera,
                "text": stage.text(),
                "over": stage.over(),
            })),
            "last": view.last.as_ref().map(|last| serde_json::json!({
                "sound": last.sound == Sound::Added,
                "sound_problem": match &last.sound {
                    Sound::Failed(why) => Some(why.as_str()),
                    _ => None,
                },
                "files": last.files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>(),
                "angles": last.angles.iter().map(|a| serde_json::json!({
                    "camera": a.camera,
                    "file": a.file.display().to_string(),
                    "flash": a.sync.flash,
                    "offset": a.sync.offset,
                })).collect::<Vec<_>>(),
                "seconds": last.seconds,
                "missing": last.missing,
                "no_picture": last.no_picture,
                "late": last.late.map(|(seconds, _)| seconds),
                "marks": last.marks.iter().map(|m| serde_json::json!({
                    "what": m.trouble.pill(),
                    "at": m.at,
                    "seconds": m.seconds,
                })).collect::<Vec<_>>(),
                "problem": last.problem,
                "summary": last.summary(),
            })),
        })
    }
}
