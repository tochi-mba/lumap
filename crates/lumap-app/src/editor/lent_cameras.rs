//! Which camera a feature may open, which are lent to another app meanwhile, and a camera's own
//! settings while a scan holds others.

use super::super::camera::Lent;
use super::super::LumapApp;
use super::BUSY;
use lumap_session::camera::keep;
use std::path::PathBuf;

impl LumapApp {
    /// Returns true when all cameras are busy or the specific `id_or_device` is marked busy.
    #[must_use]
    pub(crate) fn camera_is_busy(&self, id_or_device: &str) -> bool {
        self.live.camera_busy
            || self.live.busy_cameras.contains(id_or_device)
            || self
                .live
                .busy_cameras
                .contains(&self.camera_key(id_or_device))
    }

    /// The key the hub opens the camera by that `named` means: a slot's id, its role or its
    /// address, or a device by its name.
    fn camera_key(&self, named: &str) -> String {
        let slots = self.editor.project.camera.all_slots();
        match crate::editor::lab::rig::slot_named(&slots, named) {
            Some(slot) => slot.hub_key(),
            // The main camera of a show that has not chosen one.
            None if named == "main" => self.camera.usual().unwrap_or_default(),
            None => named.to_string(),
        }
    }

    /// Tells the hub which cameras are lent to another app, so that nothing opens them.
    pub(crate) fn lend_cameras(&mut self) {
        self.camera.lend(Lent {
            all: self.live.camera_busy,
            keys: self.live.busy_cameras.clone(),
        });
    }

    /// Updates global or per-camera busy state and closes any matching open stream.
    pub(crate) fn set_camera_busy(&mut self, id_or_device: Option<&str>, busy: bool) {
        match id_or_device {
            None => {
                self.live.camera_busy = busy;
                if busy {
                    self.live.camera_hold = None;
                } else {
                    self.live.busy_cameras.clear();
                }
            }
            Some(named) => {
                let key = self.camera_key(named);
                if busy {
                    self.live.busy_cameras.insert(key);
                } else {
                    self.live.busy_cameras.remove(&key);
                }
            }
        }
        self.lend_cameras();
    }

    /// Where a scan keeps the camera's own settings while it holds others; `None` when the
    /// person wants the camera left alone.
    pub(crate) fn own_camera_settings(&self) -> Option<PathBuf> {
        self.settings.set_camera_for_scan.then(keep::path).flatten()
    }

    /// What comes before anything opens a camera: which are lent, and settings to put back.
    pub(super) fn lend_and_put_back(&mut self) {
        self.lend_cameras();
        self.put_camera_back_after_a_crash();
    }

    /// Puts a camera's own settings back that a lumap which crashed during a scan could not:
    /// when lumap has started, and when a camera is no longer lent, which nothing could be put
    /// back on before. On a thread. A show that lumap starts with goes first.
    fn put_camera_back_after_a_crash(&mut self) {
        let live = &self.live;
        let done = (live.camera_put_back.as_ref())
            .is_some_and(|(all, keys)| *all == live.camera_busy && *keys == live.busy_cameras);
        let scanning = self.scan.as_ref().is_some_and(|scan| !scan.finished());
        if done || scanning || self.editor.show_mode {
            return;
        }
        self.live.camera_put_back = Some((self.live.camera_busy, self.live.busy_cameras.clone()));
        if let Some(path) = keep::path() {
            keep::put_leftovers_back(self.camera.controls(), path);
        }
    }

    /// The show's camera (its choice, or the first one), if there is a camera at all. `None`
    /// too while the cameras are still being listed and the show has not chosen one.
    pub(crate) fn camera_device(&mut self) -> Option<String> {
        if self.live.camera_busy {
            return None;
        }
        if let Some(slot) = self
            .editor
            .project
            .camera
            .views
            .iter()
            .find(|v| v.role == lumap_core::project::CameraRole::Main)
        {
            // Opened by the key every feature shares: an action camera keeps the Wi-Fi
            // adapter it binds to.
            let key = slot.hub_key();
            if self.camera_is_busy(&slot.id) || self.camera_is_busy(&key) {
                return None;
            }
            return self.camera.resolve_kept(&key);
        }
        let chosen = self.editor.project.camera.main_camera();
        if !chosen.is_empty() && self.camera_is_busy(&chosen) {
            return None;
        }
        self.camera
            .resolve_kept(&chosen)
            .filter(|device| !self.camera.is_lent(device))
    }

    /// What to say when [`LumapApp::camera_device`] has no camera: that there is none, or that
    /// the cameras are still being listed (on a thread of their own) and the answer is a
    /// moment away.
    pub(crate) fn no_camera(&self) -> String {
        if self.live.camera_busy {
            BUSY.into()
        } else if self.camera.looking() {
            "Still looking for cameras. Try again in a moment.".into()
        } else {
            "There is no camera.".into()
        }
    }
}
