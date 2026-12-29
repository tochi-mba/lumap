//! Asking the cameras whether they see the projectors: when a check runs, what it stands in
//! for, and what comes after it. The check itself is `lumap_session::sighting`'s.

use super::panels::steps::sees::{SeesAnswer, SeesAsk, SeesNow};
use super::scan::Kind;
use super::{panels, LumapApp};
use lumap_core::project::{CameraSlot, LooksAt};
use lumap_session::sighting::{Check, Sees};
use lumap_sources::camera_hub::CameraStatus;
use lumap_sources::live_input::camera::actioncam::{self, Life};
use lumap_sources::live_input::camera::is_netcam_key;
use std::time::Instant;

/// A scan that waits for the cameras to be checked.
#[derive(Debug, Clone)]
pub struct Waiting {
    kind: Kind,
    projector: Option<String>,
    careful: bool,
    spot: Option<String>,
}

/// The check under way and what waits for it.
#[derive(Default)]
pub struct Sight {
    check: Option<Check>,
    then: Option<Waiting>,
    /// How many cameras the check compares because nobody has chosen one; 0 otherwise.
    compared: usize,
}

impl Sight {
    /// True while a check has the projectors.
    pub fn busy(&self) -> bool {
        self.check.is_some()
    }

    /// True while a scan is about to follow: a check of the cameras runs, or a question about
    /// them is open.
    pub fn waits(&self) -> bool {
        self.check.is_some() || self.then.is_some()
    }
}

impl LumapApp {
    /// The cameras that should see the wall and can be asked: the main one and the extra ones a
    /// scan uses. While nobody has chosen a camera, every one there is: the one that sees the
    /// light largest becomes the show's. An action camera that has not been asked for its one
    /// picture is left alone, and so is a network camera the show names while the cameras are
    /// only being compared: it could not be picked, and somebody else may have written the show.
    fn cameras_to_ask(&mut self) -> Vec<String> {
        let main = self.camera_device();
        let setup = &self.editor.project.camera;
        let extra = setup.view_cameras().into_iter().map(CameraSlot::hub_key);
        let choosing = main.is_some() && setup.main_camera().is_empty();
        let others: Vec<String> = if choosing {
            let listed = self.camera.devices().iter();
            listed.map(|d| d.name.clone()).collect()
        } else {
            Vec::new()
        };
        let mut keys: Vec<String> = Vec::new();
        for key in main.into_iter().chain(extra).chain(others) {
            let off = self.camera.status_for(&key) == CameraStatus::Off;
            let one_picture =
                key.starts_with("actioncam://") && actioncam::life(&key) != Life::Running;
            let unasked = off && (one_picture || (choosing && is_netcam_key(&key)));
            let wall = setup.looks_at(&key) == LooksAt::Wall;
            if wall && !unasked && !self.camera.is_lent(&key) && !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }

    /// The projectors a check can light: those that are on and on a display.
    pub(super) fn projectors_to_ask(&self, only: Option<&str>) -> Vec<String> {
        let unplaced = self.editor.unplaced_projectors(&self.monitors);
        self.editor
            .project
            .outputs
            .iter()
            .filter(|o| only.map_or(o.enabled && !unplaced.contains(&o.id), |id| id == o.id))
            .map(|o| o.id.clone())
            .collect()
    }

    /// Checks what `cameras` see, or every camera that should see the wall.
    pub(crate) fn check_sight(&mut self, camera: Option<&str>) -> Result<(), String> {
        if self.editor.show_mode {
            return Err("Leave show mode to check the cameras.".into());
        }
        if self.editor.project.blackout {
            return Err("Blackout is on: the projectors cannot show anything to look for.".into());
        }
        self.editor.exit_tool_stage();
        if self.optical_scan_active() {
            return Err("The projectors are busy: check the camera when that is done.".into());
        }
        let cameras = match camera {
            Some(key) => vec![key.to_string()],
            None => self.cameras_to_ask(),
        };
        if cameras.is_empty() {
            return Err(self.no_camera());
        }
        let projectors = self.projectors_to_ask(None);
        if projectors.is_empty() {
            return Err(
                "No projector is on a display yet. In Rig, pick each projector's Display.".into(),
            );
        }
        self.start_check(cameras, &projectors);
        Ok(())
    }

    fn start_check(&mut self, cameras: Vec<String>, projectors: &[String]) {
        self.panels.sees.ask = None;
        self.editor.exit_tool_stage();
        self.live.sight.compared = self.pickable_of(&cameras).len();
        self.live.sight.check = Some(Check::start(&self.editor, cameras, projectors));
    }

    /// A scan was asked for. `true` when it has to wait: the camera is checked first, or is not
    /// meant to see the wall at all.
    pub(crate) fn scan_waits(&mut self, kind: Kind, projector: Option<&str>) -> bool {
        let scanning = self.scan.as_ref().is_some_and(|s| !s.finished());
        // `start_scan` refuses these at once: no scan is kept waiting for them to end.
        let refused = self.editor.show_mode || self.editor.project.blackout;
        if kind == Kind::Drift || !self.settings.prove_camera || scanning || refused {
            return false;
        }
        let Some(main) = self.camera_device() else {
            return false;
        };
        self.editor.exit_tool_stage();
        let wait = Waiting {
            kind,
            projector: projector.map(str::to_string),
            careful: self.live.careful,
            spot: None,
        };
        let looks_at = self.editor.project.camera.looks_at(&main);
        if looks_at != LooksAt::Wall {
            self.panels.sees.ask = Some(SeesAsk::NotMeant(looks_at));
            self.live.sight.then = Some(wait);
            return true;
        }
        let projectors = self.projectors_to_ask(projector);
        if projectors.is_empty() || self.optical_scan_active() {
            return false;
        }
        let cameras = self.cameras_to_ask();
        // With several cameras and none chosen, one that sees the wall is not enough: another
        // may see it larger.
        let compared = !self.editor.project.camera.main_camera().is_empty()
            || cameras.iter().all(|key| {
                let asked = |id: &String| self.editor.sees(key, id) != Sees::NotChecked;
                projectors.iter().all(asked)
            });
        if compared {
            // Asked one by one before, on their cards.
            if let Some(said) = self.pick_camera(&cameras) {
                self.editor.status = said;
            }
        }
        let main = self.camera_device().unwrap_or(main);
        let proved = |id: &String| self.editor.sees(&main, id) == Sees::All;
        if cameras.is_empty() || (compared && projectors.iter().all(proved)) {
            return false;
        }
        self.live.sight.then = Some(wait);
        self.start_check(cameras, &projectors);
        true
    }

    /// Ends a check under way: something else needs the projectors.
    pub(crate) fn stop_sight(&mut self) {
        self.stop_spot_test();
        if let Some(check) = self.live.sight.check.take() {
            check.stop(&mut self.editor);
        }
    }

    /// Starts the scan that waited.
    pub(super) fn wait_for_spot(&mut self, spot: Option<String>) {
        if let Some(wait) = &mut self.live.sight.then {
            wait.spot = spot;
        }
    }

    pub(super) fn capture_for_spot(&mut self, id: String) {
        if let Some(session) = &mut self.scan {
            session.for_spot(id.clone());
            self.panels.walkaround.pending_scan = Some((id, 1));
        }
    }

    fn go_on(&mut self, now: Instant) {
        let Some(wait) = self.live.sight.then.take() else {
            return;
        };
        self.live.careful = wait.careful;
        if let Err(e) = self.start_scan(wait.kind, wait.projector.as_deref(), now) {
            self.panels.error = Some(e);
        } else if let Some(id) = wait.spot {
            self.capture_for_spot(id);
        }
    }

    /// Of the cameras `asked`, those one of which becomes the show's: none once somebody has
    /// chosen, and never an extra camera, which has a place of its own.
    fn pickable_of(&mut self, asked: &[String]) -> Vec<String> {
        let setup = &self.editor.project.camera;
        if !setup.main_camera().is_empty() {
            return Vec::new();
        }
        let extra: Vec<String> = setup
            .view_cameras()
            .into_iter()
            .map(CameraSlot::hub_key)
            .collect();
        let listed = self.camera.devices();
        asked
            .iter()
            .filter(|key| !extra.contains(key) && listed.iter().any(|d| d.name == **key))
            .cloned()
            .collect()
    }

    /// Makes the camera the projector's light is largest in the show's, when several were asked
    /// and nobody has chosen one. Says which and why.
    fn pick_camera(&mut self, asked: &[String]) -> Option<String> {
        let from = self.pickable_of(asked);
        let best = self.editor.widest_camera(&from)?;
        let said = format!(
            "The scan uses {best}: the projector's light is largest in its picture. You can \
             choose another camera in Rig."
        );
        self.editor.edit(move |p| p.camera.choose_main_camera(best));
        Some(said)
    }

    /// What was asked of the check on screen.
    pub(crate) fn run_sees_actions(&mut self, actions: &panels::Actions, now: Instant) {
        if let Some(on) = actions.prove_camera {
            self.settings.prove_camera = on;
            self.settings.save();
        }
        if let Some(on) = actions.set_camera_for_scan {
            // A scan that runs keeps what it began with.
            self.settings.set_camera_for_scan = on;
            self.settings.save();
        }
        if let Some((key, looks_at)) = actions.looks_at.clone() {
            self.editor
                .edit(move |p| p.camera.set_looks_at(&key, looks_at));
        }
        if let Some(key) = &actions.check_sees {
            self.live.sight.then = None;
            if let Err(e) = self.check_sight(Some(key)) {
                self.panels.error = Some(e);
            }
        }
        let Some(answer) = actions.sees_answer else {
            return;
        };
        self.panels.sees.ask = None;
        match answer {
            SeesAnswer::Stop => {
                self.stop_sight();
                self.live.sight.then = None;
            }
            SeesAnswer::Anyway => {
                self.stop_sight();
                self.go_on(now);
            }
            SeesAnswer::Again => {
                let only = self.live.sight.then.as_ref();
                let only = only.and_then(|w| w.projector.clone());
                let projectors = self.projectors_to_ask(only.as_deref());
                let cameras = self.cameras_to_ask();
                self.start_check(cameras, &projectors);
            }
            SeesAnswer::Wall => {
                if let Some(main) = self.camera_device() {
                    self.editor
                        .edit(move |p| p.camera.set_looks_at(&main, LooksAt::Wall));
                }
                if let Some(wait) = self.live.sight.then.take() {
                    self.live.careful = wait.careful;
                    if self.scan_waits(wait.kind, wait.projector.as_deref()) {
                        self.wait_for_spot(wait.spot);
                    } else {
                        self.live.sight.then = Some(wait);
                        self.go_on(now);
                    }
                }
            }
            SeesAnswer::NotMeant => {
                if let Some(main) = self.camera_device() {
                    self.editor
                        .edit(move |p| p.camera.set_looks_at(&main, LooksAt::People));
                }
                self.live.sight.then = None;
            }
        }
    }

    /// Goes on with the check, and between checks notices a camera that was moved.
    pub(crate) fn tick_sight(&mut self, now: Instant) {
        if self.editor.sightings.is_aiming() {
            if self.panels.workspace == panels::shell::Workspace::Rig {
                let was_got_it = self
                    .editor
                    .sightings
                    .aim_status()
                    .is_some_and(|s| s.primary.kind == lumap_vision::sighting::AimKind::GotIt);
                if self.editor.tick_wall_aim(&mut self.camera, now) {
                    if was_got_it && !self.panels.sees.aim_buzz_off {
                        self.editor.game.pending_rumble =
                            Some(lumap_core::haptics::RumblePulse::new(0.65, 0.65, 180));
                    }
                    self.editor.status = if self.editor.project.blackout {
                        "Aiming stopped because blackout is on.".into()
                    } else if self.editor.show_mode {
                        "Aiming stopped because show mode started.".into()
                    } else if was_got_it {
                        "Aiming finished: Got it.".into()
                    } else {
                        "Aiming stopped.".into()
                    };
                }
            } else {
                self.editor.stop_wall_aim();
                self.editor.status = "Aiming stopped.".into();
            }
        }
        self.tick_spot_test(now);
        self.panels.sees.compares = self.settings.prove_camera;
        let root = self.editor.scan_root();
        self.editor.sightings.sync(&root);
        let Some(mut check) = self.live.sight.check.take() else {
            self.panels.sees.now = None;
            self.compare_views(now);
            return;
        };
        if !check.tick(&mut self.editor, &mut self.camera, now) {
            self.panels.sees.now = check.projector().map(|(id, after)| SeesNow {
                projector: id.to_string(),
                after,
                progress: check.progress(now),
                before_scan: self.live.sight.then.is_some(),
                compared: self.live.sight.compared,
            });
            self.live.sight.check = Some(check);
            return;
        }
        self.panels.sees.now = None;
        let mut asked: Vec<String> = check.found().iter().map(|(key, ..)| key.clone()).collect();
        asked.sort();
        asked.dedup();
        let picked = self.pick_camera(&asked);
        let main = self.camera_device().unwrap_or_default();
        let unseen: Vec<String> = check
            .found()
            .iter()
            .filter(|(key, _, said)| {
                *key == main && said.answer == lumap_vision::sighting::Answer::No
            })
            .map(|(_, id, _)| id.clone())
            .collect();
        if self.live.sight.then.is_none() {
            let (pill, name) = match check.found() {
                [(key, _, _), ..] => (self.editor.sees_wall(key).pill(), key.clone()),
                [] => return,
            };
            let slots = &self.editor.project.camera.views;
            let slot = slots.iter().find(|s| s.hub_key() == name);
            let name = slot.map_or(name.clone(), |s| s.name.clone());
            self.editor.status =
                picked.unwrap_or_else(|| format!("{name}: {}.", pill.to_lowercase()));
        } else if unseen.is_empty() {
            self.go_on(now);
            if let Some(said) = picked {
                self.editor.status = said;
            }
        } else {
            let mut answers = check.found().iter().map(|(_, _, said)| said.answer);
            let none = answers.all(|a| a == lumap_vision::sighting::Answer::No);
            self.panels.sees.none_of = if none { self.live.sight.compared } else { 0 };
            self.panels.sees.ask = Some(SeesAsk::Unseen(unseen));
        }
    }

    /// Compares what the cameras that are on anyway show with where they were checked.
    fn compare_views(&mut self, now: Instant) {
        if self.editor.scan_pattern.is_some() || !self.editor.sightings.due(now) {
            return;
        }
        let mut keys: Vec<String> = (self.editor.project.camera.views.iter())
            .map(CameraSlot::hub_key)
            .collect();
        keys.extend(self.camera_device());
        for key in keys {
            let picture = self.camera.stream(&key).and_then(|s| s.latest());
            if let Some(picture) = picture.filter(|_| self.camera.seeing(&key)) {
                self.editor.sightings.compare(&key, &picture, now);
            }
        }
    }
}
