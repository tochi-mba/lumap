//! Borrow a Colour's ring in the app: it hands the camera's pictures to the editor, which does
//! the rest (`lumap_session::borrow_ring`), opens the projector's window for the ring, and takes
//! the ring down when something else needs the wall.

use super::super::{panels, LumapApp};
use eframe::egui;
use lumap_session::borrow_ring::CameraNow;
use lumap_sources::camera_hub::NightVision;
use std::time::Instant;

const NO_DISPLAY: &str =
    "The projector is on no display, so the ring cannot be seen. Place it in Rig, then show the \
     ring again.";
const CLOSED: &str = "The projector's window was closed, so the ring went away.";
const WALL_TAKEN: &str =
    "A scan or a check is using the wall. Show the ring again when it is done.";
const NIGHT_VISION: &str =
    "This camera sees in black and white just now, so it cannot pick up a colour. Turn its night \
     light off, or choose another camera.";

impl LumapApp {
    /// Moves the ring on by a frame. `camera` is the show's camera, when there is one.
    pub(crate) fn tick_borrow(&mut self, ctx: &egui::Context, camera: Option<&str>, now: Instant) {
        // The tile and the ring's settings say so before anybody presses anything.
        let missing = camera.is_none() && (self.live.camera_busy || !self.camera.looking());
        // A camera in night vision has no colour to give: the ring would take a wrong one.
        let sight = camera.map_or(NightVision::No, |d| self.camera.night_vision(d));
        self.editor.borrow.may_see_no_colour = sight == NightVision::NotSure;
        self.editor.borrow.no_camera = if missing {
            Some(self.no_camera())
        } else {
            (sight == NightVision::Yes).then(|| NIGHT_VISION.into())
        };
        if !self.editor.borrow.on_the_wall() {
            self.live.borrow_window = false;
            return;
        }
        if self.editor.borrow.up() {
            if let Some(why) = self.ring_cannot_stay() {
                self.editor.stop_ring(Some(why.into()));
            }
        }
        let has = match (camera, &self.editor.borrow.no_camera) {
            // While it fades, no camera is asked for.
            _ if !self.editor.borrow.up() => CameraNow::Starts(None),
            (_, Some(why)) => CameraNow::Missing(why.clone()),
            (None, None) => CameraNow::Starts(None),
            (Some(device), None) => match self.camera.latest(device, now) {
                Some(frame) => CameraNow::Picture {
                    camera: device.into(),
                    frame,
                },
                None if self.camera.starting(device) => CameraNow::Starts(None),
                None => CameraNow::Starts(self.camera.problem(device)),
            },
        };
        self.editor.tick_borrow(&has, now);
        ctx.request_repaint();
    }

    /// Why the ring has to go, or `None`. Opens the projector's window the first time.
    fn ring_cannot_stay(&mut self) -> Option<&'static str> {
        if self.optical_scan_active() || self.wall_in_use().is_some() {
            return Some(WALL_TAKEN);
        }
        // A ring whose surface is gone says so itself.
        let projector = self.editor.borrow_projector()?;
        let open = |app: &Self| app.editor.open_outputs.contains(&projector);
        if open(self) {
            self.live.borrow_window = true;
            return None;
        }
        if std::mem::replace(&mut self.live.borrow_window, true) {
            return Some(CLOSED);
        }
        panels::steps::room::open_placed_window(&mut self.editor, &projector);
        (!open(self)).then_some(NO_DISPLAY)
    }
}
