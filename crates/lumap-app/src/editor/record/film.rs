//! What a film needs of its camera: a Test shot that says how the wall comes out before a show,
//! the camera held at what keeps the wall's colours while it films, and its bigger picture where
//! it has one that suits.
//!
//! All of it is the camera's of this computer and is remembered here ([`FilmCamera`]), never in
//! the show. While a scan runs the film lets go of the camera's settings: a scan sets them itself.

use super::{Outcome, Phase, Trouble};
use crate::editor::panels::steps::test_shot::{FilmAsk, ShotSeen};
use crate::editor::LumapApp;
use lumap_core::params::ParamValue;
use lumap_session::camera::keep;
use lumap_session::film_camera::{FilmCamera, Setter, Unset, Values, Went};
use lumap_session::film_try::{stays_big, Around, Fit, Next, SizeTry};
use lumap_session::sighting::Sees;
use lumap_sources::camera_hub::User;
use lumap_sources::live_input::camera::{
    gives_picture_once, is_actioncam_key, is_netcam_key, CameraStream, FILM_SIZE,
};
use lumap_sources::record::crop;
use lumap_sources::recorder::exposure::{Burn, Exposure, Verdict};
use lumap_sources::Frame;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a camera that just opened or was just set is left before it is judged.
const SETTLE: Duration = Duration::from_secs(2);
/// How long something lit is waited for after that: a cue may be dark for a moment.
const LIT_WAIT: Duration = Duration::from_secs(5);
/// How long the camera's picture is waited for: a phone needs up to half a minute.
const PICTURE_WAIT: Duration = Duration::from_secs(35);
/// How long the camera may take to say which pictures it can send.
const SIZES_WAIT: Duration = Duration::from_secs(20);
/// A film of a bigger picture that stays jerky for this long goes on with the usual one.
const JERKY_WAIT: Duration = Duration::from_secs(10);
/// The share of a film that may be missing before the next is made from the usual picture.
const MISSING: f64 = 0.03;
/// Where Master goes when the camera cannot take in less light.
const DIMMED: f64 = 0.8;

/// How far a Test shot is.
enum Step {
    /// Waits for the picture, there since then.
    Picture(Option<Instant>),
    /// The camera is asked which pictures it can send.
    Sizes(Receiver<Option<(u32, u32)>>, Instant),
    /// Its bigger picture is tried.
    Size(SizeTry),
}

struct Shot {
    since: Instant,
    step: Step,
}

/// The film's hold on its camera.
#[derive(Default)]
pub(crate) struct Film {
    shot: Option<Shot>,
    setter: Option<Setter>,
    /// The setter looks for values because somebody asked, not to hold known ones.
    finding: bool,
    /// Holding the known values failed in this film: it is not tried again every frame.
    gave_up: bool,
    /// The camera opened at its bigger picture.
    big: Option<String>,
    /// Since when a film of the bigger picture is jerky.
    jerky: Option<Instant>,
    /// What the go-live check saw of the wall lately.
    burn: Option<Burn>,
}

impl Film {
    /// True while the camera is needed though nothing films.
    pub(crate) fn uses_camera(&self) -> bool {
        self.shot.is_some() || self.finding
    }
}

impl LumapApp {
    /// The film's part of a frame, before the recorder is fed. `warming`: the go-live check is up
    /// for a show that will be recorded.
    pub(super) fn tick_film(&mut self, warming: bool, now: Instant) {
        let device = self.camera_device();
        let ask = self.panels.record_card.film.ask.take();
        let Some(device) = device else {
            // Its settings go back as the setter goes; the size it is opened at next is the usual.
            if let Some(big) = std::mem::take(&mut self.live.film).big {
                self.camera.set_film_size(&big, None);
            }
            self.show_film(None);
            return;
        };
        if let Some(ask) = ask {
            self.film_asked(ask, &device, now);
        }
        let filming = self.record.wants_camera() || warming;
        self.tick_setter(&device, filming, now);
        self.tick_shot(&device, now);
        self.tick_film_size(&device, filming, now);
        self.show_film(Some(&device));
    }

    fn film_camera(&self, device: &str) -> FilmCamera {
        let known = self.settings.film_cameras.get(device);
        known.copied().unwrap_or_default()
    }

    /// Remembers what suits a camera of this computer.
    fn note_film_camera(&mut self, device: &str, is: FilmCamera) {
        if is == self.film_camera(device) {
            return;
        }
        if is == FilmCamera::default() {
            self.settings.film_cameras.remove(device);
        } else {
            self.settings.film_cameras.insert(device.to_string(), is);
        }
        self.settings.save();
    }

    fn film_asked(&mut self, ask: FilmAsk, device: &str, now: Instant) {
        match ask {
            FilmAsk::Shot => {
                if self.shot_blocked().is_none() && self.live.film.shot.is_none() {
                    self.panels.record_card.film.clear();
                    self.live.film.shot = Some(Shot {
                        since: now,
                        step: Step::Picture(None),
                    });
                }
            }
            FilmAsk::Set => self.find_values(device, now),
            FilmAsk::Leave => {
                let known = self.film_camera(device);
                self.note_film_camera(
                    device,
                    FilmCamera {
                        values: None,
                        ..known
                    },
                );
                self.live.film.setter = None;
                self.live.film.finding = false;
                self.panels.record_card.film.clear();
                self.editor.status =
                    "The camera is left as it is while it films: it sets its own light.".into();
            }
            FilmAsk::Window => {
                let opened = !self.editor.show_mode && self.camera.open_settings_window(device);
                self.editor.status = if opened {
                    "Opening the camera's own settings. Turn its exposure and gain down there, \
                     then press Test shot again."
                } else {
                    "This camera has no settings window that lumap can open."
                }
                .into();
            }
            FilmAsk::Dim => {
                let dimmed = self
                    .editor
                    .set_param("/show/master", ParamValue::Number(DIMMED));
                if dimmed {
                    self.panels.record_card.film.clear();
                    self.editor.status =
                        "Master is at 80 %. Undo puts it back. Press Test shot to look again."
                            .into();
                }
            }
        }
    }

    /// Starts looking for what keeps the wall's colours in the film.
    fn find_values(&mut self, device: &str, now: Instant) {
        if self.film_scans() || self.live.film.finding {
            return;
        }
        let card = &mut self.panels.record_card.film;
        card.unset = None;
        card.window = self.camera.has_settings_window(device);
        let controls = self.camera.controls()(device);
        let (Some(controls), Some(path)) = (controls, keep::path()) else {
            card.unset = Some(Unset::Nothing.says());
            return;
        };
        let lag = self.lag_of(Some(device));
        let film = &mut self.live.film;
        // One that holds other values puts the camera's own back first: the search begins there.
        film.setter = None;
        film.setter = Some(Setter::find(controls, device, path, lag, now));
        film.finding = true;
    }

    /// A scan runs, or something that sets the camera like one.
    fn film_scans(&self) -> bool {
        self.optical_scan_active() || self.scan_running()
    }

    /// Why no Test shot can be made now, when none can.
    fn shot_blocked(&self) -> Option<&'static str> {
        let editor = &self.editor;
        if editor.show_mode || self.record.active() {
            Some("The film is checked by itself while it is made.")
        } else if self.film_scans() {
            Some("A scan is running. Make the Test shot when it is done.")
        } else if editor.open_outputs.is_empty() {
            Some("No projector window is open, so nothing is on the wall. Open one first.")
        } else if editor.project.blackout {
            Some("The wall is blacked out. Turn Blackout off first.")
        } else {
            None
        }
    }

    /// The newest whole picture as a film would keep it: cut to the projection.
    fn film_picture(&self, stream: &dyn CameraStream, device: &str) -> Option<Arc<Frame>> {
        let whole = stream.full()?;
        if lumap_vision::feed::is_dead(whole.width, whole.height, &whole.rgba) {
            return None;
        }
        Some(match self.record_crop(Some(device)) {
            Some(area) => Arc::new(crop::cut(&whole, area)),
            None => whole,
        })
    }

    /// Whether the go-live check's camera has shown the wall burnt out for a while.
    pub(super) fn wall_burnt(
        &mut self,
        stream: Option<&Arc<dyn CameraStream>>,
        now: Instant,
    ) -> bool {
        let Some(device) = self.camera_device() else {
            return false;
        };
        if self.editor.open_outputs.is_empty() {
            self.live.film.burn = None;
            return false;
        }
        let burn = self.live.film.burn.get_or_insert_with(|| Burn::new(now));
        if !burn.due(now) {
            return burn.is();
        }
        let picture = stream.and_then(|s| self.film_picture(s.as_ref(), &device));
        match (&mut self.live.film.burn, picture) {
            (Some(burn), Some(picture)) => burn.look(&picture, now),
            _ => false,
        }
    }

    /// Holds the camera at what suits it while it films, or looks for that when asked.
    fn tick_setter(&mut self, device: &str, filming: bool, now: Instant) {
        let scans = self.film_scans();
        let film = &mut self.live.film;
        let wanted = (filming || film.shot.is_some() || film.finding) && !scans;
        if !wanted || film.setter.as_ref().is_some_and(|s| s.device() != device) {
            film.setter = None;
            film.finding = false;
        }
        if !wanted {
            film.gave_up = false;
            return;
        }
        if film.setter.is_none() {
            if let Some(values) = self.film_camera(device).values {
                self.hold_values(device, values, now);
            }
        }
        let Some(mut setter) = self.live.film.setter.take() else {
            return;
        };
        let finding = self.live.film.finding;
        let stream = if finding {
            self.camera.ensure(device, now)
        } else {
            None
        };
        let was = setter.went();
        let went = setter.tick(|| self.film_picture(stream.as_ref()?.as_ref(), device), now);
        if went == was {
            self.live.film.setter = Some(setter);
            return;
        }
        match went {
            Went::Set(values, seen) if finding => {
                self.live.film.finding = false;
                self.live.film.setter = Some(setter);
                self.values_found(device, values, seen, stream.as_ref());
            }
            Went::Not(why) => {
                self.live.film.gave_up = true;
                self.live.film.finding = false;
                if finding {
                    self.panels.record_card.film.unset = Some(why.says());
                }
                self.editor.status = why.says().into();
            }
            _ => self.live.film.setter = Some(setter),
        }
    }

    fn hold_values(&mut self, device: &str, values: Values, now: Instant) {
        if self.live.film.gave_up {
            return;
        }
        match (self.camera.controls()(device), keep::path()) {
            (Some(controls), Some(path)) => {
                let setter = Setter::hold(controls, device, path, values, now);
                self.live.film.setter = Some(setter);
            }
            _ => self.live.film.gave_up = true,
        }
    }

    /// The camera is set: remembered for every film to come, and shown.
    fn values_found(
        &mut self,
        device: &str,
        values: Values,
        seen: Option<Exposure>,
        stream: Option<&Arc<dyn CameraStream>>,
    ) {
        let known = self.film_camera(device);
        self.note_film_camera(
            device,
            FilmCamera {
                values: Some(values),
                ..known
            },
        );
        let still = seen.is_some_and(|s| s.verdict() == Verdict::Burnt);
        self.editor.status = if still {
            "The camera takes in as little light as it can, and the wall is still too bright for it."
        } else {
            "The camera is set for the film. It has its own settings back whenever it does not film."
        }
        .into();
        let picture = stream.and_then(|s| self.film_picture(s.as_ref(), device));
        self.panels.record_card.film.show(ShotSeen {
            exposure: seen,
            trouble: None,
            nothing: false,
            picture: picture.as_deref().map(preview),
        });
    }

    /// Goes on with the Test shot.
    fn tick_shot(&mut self, device: &str, now: Instant) {
        let Some(mut shot) = self.live.film.shot.take() else {
            return;
        };
        // A show, a film or a scan that begins comes first; the wall going dark ends it too.
        if self.shot_blocked().is_some() {
            return;
        }
        let stream = self.camera.ensure(device, now);
        let next = match shot.step {
            Step::Picture(shown) => {
                self.shot_picture(device, stream.as_ref(), shown, shot.since, now)
            }
            Step::Sizes(told, since) => self.shot_sizes(device, told, since, now),
            Step::Size(size) => self.shot_size(device, stream.as_ref(), size, now),
        };
        if let Some(step) = next {
            shot.step = step;
            self.live.film.shot = Some(shot);
        }
    }

    /// Judges the wall once the camera shows it as it will. Returns what comes next.
    fn shot_picture(
        &mut self,
        device: &str,
        stream: Option<&Arc<dyn CameraStream>>,
        shown: Option<Instant>,
        since: Instant,
        now: Instant,
    ) -> Option<Step> {
        let setting = self.live.film.setter.as_ref();
        let setting = setting.is_some_and(|s| s.went() == Went::Busy);
        let picture = stream.and_then(|s| self.film_picture(s.as_ref(), device));
        let Some(picture) = picture.filter(|_| !setting) else {
            if now.saturating_duration_since(since) < PICTURE_WAIT {
                return Some(Step::Picture(None));
            }
            self.panels.record_card.film.show(ShotSeen {
                nothing: true,
                ..ShotSeen::default()
            });
            return None;
        };
        let shown = shown.unwrap_or(now);
        let waited = now.saturating_duration_since(shown);
        let exposure = Exposure::of(&picture);
        if waited < SETTLE || (exposure.is_none() && waited < SETTLE + LIT_WAIT) {
            return Some(Step::Picture(Some(shown)));
        }
        let trouble = if self.camera.is_frozen(device) {
            Some(Trouble::Stuck)
        } else {
            (self.editor.sees_wall(device) == Sees::No).then_some(Trouble::NotWall)
        };
        self.panels.record_card.film.show(ShotSeen {
            exposure,
            trouble,
            nothing: false,
            picture: Some(preview(&picture)),
        });
        let system = !is_netcam_key(device) && !is_actioncam_key(device);
        let ask = system && !gives_picture_once(device) && !self.film_camera(device).tried;
        ask.then(|| Step::Sizes(self.camera.ask_film_size(device), now))
    }

    fn shot_sizes(
        &mut self,
        device: &str,
        told: Receiver<Option<(u32, u32)>>,
        since: Instant,
        now: Instant,
    ) -> Option<Step> {
        match told.try_recv() {
            Ok(Some(_)) => Some(Step::Size(SizeTry::new(now))),
            Ok(None) => {
                self.size_tried(device, None);
                None
            }
            Err(TryRecvError::Empty) if now.saturating_duration_since(since) < SIZES_WAIT => {
                Some(Step::Sizes(told, since))
            }
            Err(_) => None,
        }
    }

    fn shot_size(
        &mut self,
        device: &str,
        stream: Option<&Arc<dyn CameraStream>>,
        mut size: SizeTry,
        now: Instant,
    ) -> Option<Step> {
        match size.tick(stream, now) {
            Next::Busy => {}
            Next::OpenBig => {
                self.camera.set_film_size(device, Some(FILM_SIZE));
                self.live.film.big = Some(device.to_string());
            }
            Next::Done(fit) => {
                match fit {
                    Fit::Good => self.size_tried(device, Some(FILM_SIZE)),
                    Fit::Slow => self.size_tried(device, None),
                    // Something moved, or the camera was away: the next Test shot tries again.
                    Fit::Unlike | Fit::Nothing => {}
                }
                return None;
            }
        }
        Some(Step::Size(size))
    }

    fn size_tried(&mut self, device: &str, size: Option<(u32, u32)>) {
        let known = self.film_camera(device);
        self.note_film_camera(
            device,
            FilmCamera {
                tried: true,
                size,
                ..known
            },
        );
    }

    /// Opens the camera at its bigger picture for a film and at the usual one after it, and goes
    /// back to the usual one when the bigger makes a jerky film.
    fn tick_film_size(&mut self, device: &str, filming: bool, now: Instant) {
        if self.live.film.shot.is_some() {
            return;
        }
        if let Some(other) = self.live.film.big.take_if(|big| big.as_str() != device) {
            self.camera.set_film_size(&other, None);
        }
        let big = self.live.film.big.is_some();
        let rolling = self.record.phase() == Phase::Recording;
        let jerky = big && rolling && self.panels.record.trouble == Some(Trouble::Jerky);
        if !jerky {
            self.live.film.jerky = None;
        } else if now.saturating_duration_since(*self.live.film.jerky.get_or_insert(now))
            >= JERKY_WAIT
        {
            self.back_to_usual(device);
            return;
        }
        let size = self.film_camera(device).size;
        if big && size.is_none() {
            // Something came in between while it was being tried.
            self.camera.set_film_size(device, None);
            self.live.film.big = None;
            return;
        }
        let around = Around {
            wanted: filming,
            rolling,
            scanning: self.film_scans(),
            live: self.editor.show_mode,
            shared: self.camera.users_of(device).any(|user| {
                !matches!(
                    user,
                    User::Recording | User::RecordingSoon | User::Ready | User::Kept
                )
            }),
        };
        let wants = stays_big(size.is_some(), big, around);
        if wants != big {
            self.camera.set_film_size(device, size.filter(|_| wants));
            self.live.film.big = wants.then(|| device.to_string());
        }
    }

    /// The bigger picture is too much for this camera or computer: remembered, and said.
    fn back_to_usual(&mut self, device: &str) {
        self.size_tried(device, None);
        self.camera.set_film_size(device, None);
        self.live.film.big = None;
        self.live.film.jerky = None;
        self.editor.status =
            "The camera's bigger picture made the film jerky, so it goes on with the usual one."
                .into();
    }

    /// A film ended: one of the bigger picture that this computer could not write whole is the
    /// last of that size.
    pub(super) fn film_was_whole(&mut self, outcome: &Outcome, device: Option<&str>) {
        let Some(device) = device.filter(|d| self.film_camera(d).size.is_some()) else {
            return;
        };
        if self.live.film.big.is_some() && outcome.missing > (outcome.seconds * MISSING).max(1.0) {
            self.size_tried(device, None);
            log::info!("films are made from the usual picture from now on: pieces were missing");
        }
    }

    /// What the card shows of all this.
    fn show_film(&mut self, device: Option<&str>) {
        let known = device.map_or_else(FilmCamera::default, |d| self.film_camera(d));
        let blocked = self.shot_blocked();
        let film = &self.live.film;
        let busy = match &film.shot {
            _ if film.finding => Some("Setting the camera, a step at a time..."),
            Some(shot) => Some(match shot.step {
                Step::Picture(_) => "Looking at the wall through the camera...",
                Step::Sizes(..) | Step::Size(_) => "Trying the camera's bigger picture...",
            }),
            None => None,
        };
        let card = &mut self.panels.record_card.film;
        card.blocked = blocked;
        card.busy = busy;
        card.held = known.values.is_some();
        card.size = known.size;
    }
}

/// `picture` small enough for the card.
fn preview(picture: &Frame) -> egui::ColorImage {
    crate::editor::thumbs::downscale_rgba(&picture.rgba, picture.width, picture.height, 480)
}
