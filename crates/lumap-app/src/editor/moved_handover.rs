//! A second camera follows hands while the main one is lost in a live show: knocked, carried off,
//! covered, frozen or unplugged. Which one may is the trust table's to say
//! (`lumap_session::eyes::handover`). It only looks: how it is set, and what it does to keep the
//! light out of people's eyes, stay as they are.

use super::Watch;
use crate::editor::camera::CameraHub;
use crate::editor::vision::{self, Seen, Vision, Wants};
use crate::editor::LumapApp;
use lumap_core::geom::Vec2;
use lumap_core::project::CameraSlot;
use lumap_session::eyes::handover::second_camera;
use lumap_session::eyes::CameraLiveStatus;
use std::time::Instant;

/// Whether `camera` is open and shows the room as it is now.
fn shows_the_room(hub: &CameraHub, camera: &str) -> bool {
    hub.stream(camera).is_some() && hub.problem(camera).is_none() && !hub.is_frozen(camera)
}

impl Watch {
    /// True while hands `camera` sees are not to be placed on the wall: it has moved, or it does
    /// not show the room any more.
    fn lost(&self, camera: &str) -> bool {
        self.untrusted(camera) || self.feed.lost(camera)
    }

    /// The camera hands are followed through in the main one's place.
    pub(in crate::editor) fn hands_through(&self) -> Option<&str> {
        self.backup_worker.as_ref().map(Vision::camera)
    }

    fn is_second(&self, camera: &str) -> bool {
        self.second.as_ref().is_some_and(|s| s.key == camera)
    }

    /// Whether `camera` may place a hand on `projector`: a second camera only where the trust
    /// table lets it.
    pub(in crate::editor) fn may_place(&self, camera: &str, projector: &str) -> bool {
        self.second
            .as_ref()
            .filter(|s| s.key == camera)
            .is_none_or(|s| s.projectors.iter().any(|p| p == projector))
    }

    /// No second camera follows hands any more. True when one was said to.
    pub(super) fn end_handover(&mut self) -> bool {
        self.second = None;
        self.backup_worker = None;
        self.takeover_note.take().is_some()
    }
}

impl LumapApp {
    /// Whether a live show follows hands at the wall now, and nothing measures the room.
    fn follows_hands_live(&self) -> bool {
        self.editor.show_mode && self.live.hands.at_the_wall && !self.optical_scan_active()
    }

    /// Notices that the main camera shows nothing any more, in a live show that follows hands
    /// through it, and has another one looked for at once.
    pub(super) fn watch_feed(&mut self, now: Instant) {
        let watched = self.follows_hands_live();
        let main = if watched { self.camera_device() } else { None };
        let shows = main
            .as_deref()
            .is_some_and(|m| shows_the_room(&self.camera, m));
        let w = &mut self.live.moved;
        if w.feed.tick(main.as_deref(), shows, now) {
            w.nudge_next = None;
        }
    }

    /// How the camera in `slot` is now, for the trust table. One that is off may be started only
    /// while something follows hands at the wall, and never an action camera: its one
    /// picture is a person's to spend.
    fn how_it_is(&self, slot: &CameraSlot) -> CameraLiveStatus {
        let key = slot.hub_key();
        let stream = self.camera.stream(&key);
        let works = if stream.is_some() {
            shows_the_room(&self.camera, &key)
        } else {
            self.live.hands.at_the_wall
                && !slot.is_actioncam()
                && self.camera.problem(&key).is_none()
        };
        let lent = self.camera_is_busy(&slot.id) || self.camera_is_busy(&key);
        let nudge = &self.live.moved.nudge;
        CameraLiveStatus {
            healthy: works && !lent,
            being_carried: nudge.being_carried(&key),
            nudge_lost: nudge.lost_proof(&key),
            frame_size: stream.and_then(|s| s.latest()).map(|f| (f.width, f.height)),
            ..CameraLiveStatus::default()
        }
    }

    /// Chooses who follows hands: `main`, or a second camera while that one is lost in a live
    /// show. The main one has them back once it has been good for two seconds.
    pub(super) fn choose_hands_camera(&mut self, main: Option<&str>) {
        let follows = self.follows_hands_live();
        let w = &self.live.moved;
        let lost = main.filter(|_| follows).and_then(|m| {
            if w.untrusted(m) {
                Some((m, "moved"))
            } else {
                w.feed.lost(m).then_some((m, "stopped"))
            }
        });
        let Some((main, how)) = lost else {
            let said = self.live.moved.end_handover();
            if said && follows && main.is_some() {
                self.editor.status = "Hands are with the main camera again.".into();
            }
            return;
        };
        let using = w.second.as_ref().map(|s| s.key.as_str());
        let second = second_camera(&self.editor, main, using, |slot| self.how_it_is(slot));
        let w = &mut self.live.moved;
        if second.is_none() {
            w.end_handover();
        }
        w.second = second;
        w.lost_how = how;
    }

    /// Keeps the second camera on and looking for hands, and says that it does. It is let go in
    /// the frame that nothing follows hands any more, or that the camera is turned off.
    pub(super) fn keep_second_camera(&mut self, now: Instant) {
        if !self.follows_hands_live() {
            self.live.moved.end_handover();
            return;
        }
        let Some(second) = self.live.moved.second.clone() else {
            return;
        };
        let Some(stream) = self.camera.ensure(&second.key, now) else {
            // Turned off, lent or starting again: the worker would hold its stream open.
            self.live.moved.backup_worker = None;
            return;
        };
        let delay = self.editor.scans.lag(&second.key).unwrap_or_default();
        let w = &mut self.live.moved;
        let other = |v: &Vision| v.camera() != second.key || !v.watches(&stream);
        if w.backup_worker.as_ref().is_none_or(other) {
            w.backup_worker = Some(Vision::start(&second.key, stream, vision::models_dir()));
        }
        if let Some(v) = &w.backup_worker {
            v.set_delay(delay);
            v.want(Wants {
                hands: true,
                ..Wants::default()
            });
        }
        let how = w.lost_how;
        let note = format!("Hands now through {}: the main one {how}.", second.name);
        if w.takeover_note.as_deref() != Some(&note) {
            log::warn!("{note}");
            self.editor.status = if how == "moved" {
                format!("{note} Put it back and hands go back to it.")
            } else {
                format!("{note} Hands go back to it when it works again.")
            };
            w.takeover_note = Some(note);
        }
    }

    /// Whether the camera of `seen` may still place hands on the wall. While it may not, the
    /// second camera's hand is placed instead.
    pub(in crate::editor) fn allow_hand_cursor(&mut self, seen: &Seen) -> bool {
        if seen.camera.is_empty() || !self.live.moved.lost(&seen.camera) {
            return true;
        }
        self.hand_from_second(Instant::now());
        false
    }

    /// Places the hand the second camera sees, when one stands in for the main camera.
    pub(in crate::editor) fn hand_from_second(&mut self, now: Instant) {
        let w = &self.live.moved;
        let Some(second) = w.second.as_ref().map(|s| s.key.clone()) else {
            return;
        };
        if w.lost(&second) || self.optical_scan_active() {
            return;
        }
        let report = w
            .backup_worker
            .as_ref()
            .map(|v| (v.seen(), v.shared().delay()))
            .filter(|(seen, _)| seen.camera == second);
        let seen = match report {
            Some((mut seen, delay)) => {
                if seen.stale(now, delay) {
                    seen.let_go();
                    self.live.hands.camera_gone(&second);
                }
                seen
            }
            // It is starting: the pointer waits for it where it was.
            None => Seen {
                camera: second,
                ..Seen::default()
            },
        };
        self.hand_cursor(&seen);
    }

    /// Moves the hand's places `on`, as `camera` sees them, so that a hand that has just gone
    /// over to this camera glides there. A desk's camera follows a hand of its own.
    pub(in crate::editor) fn carry_over(
        &mut self,
        camera: &str,
        on: &mut [(String, Vec2)],
        pressed: bool,
        now: Instant,
    ) {
        if self.is_at_the_desk(camera) {
            return;
        }
        let w = &mut self.live.moved;
        let second = w.is_second(camera);
        w.swap.place(camera, second, on, pressed, now);
    }

    fn is_at_the_desk(&self, camera: &str) -> bool {
        let desk = self.live.desk.as_ref();
        desk.is_some_and(|v| v.camera() == camera)
    }

    /// `camera` has no hand: while it has only just taken over, the pointer waits where the
    /// camera before it had one, and what it holds is not let go.
    pub(in crate::editor) fn wait_for_the_hand(&mut self, camera: &str, now: Instant) {
        let w = &self.live.moved;
        let followed = self.live.hands.at_the_wall && !self.editor.hands.trying;
        if !followed || self.is_at_the_desk(camera) {
            return;
        }
        if let Some(places) = w.swap.waits(camera, w.is_second(camera), now) {
            self.editor.hand_cursor.clone_from(places);
        }
    }
}
