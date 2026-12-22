//! What the hands the cameras see do in the editor: the ring that follows them on the wall, a
//! corner held by a pinch, the fist that wipes the paint, and the signs Camera learn and the
//! automations hear. Nothing here starts on a picture that did not show the hand, and nothing
//! ends on one.

use super::panels::steps::camera_light::unasked;
use super::panels::steps::try_hand::HandNews;
use super::{Editor, LumapApp};
use lumap_core::cammap::{CamEvent, CamKey, Gesture, Held, SIGN_HOLD};
use lumap_core::geom::Vec2;
use lumap_core::project::{CameraRole, LooksAt, PaintInput, SourceKind};
use lumap_core::warp::WarpKind;
use lumap_session::hand_point::{meant, picture_time, reading, Followed, HandPointer, Pen};
use lumap_session::hand_sight::{late, HandSight};
use lumap_session::vision::{Seen, Vision};
use lumap_vision::pointer::main_hand;
use std::collections::{BTreeSet, HashMap};
use std::time::Instant;

/// How near a corner a pinch takes hold of it, across the projector's picture.
const GRAB: f64 = 0.04;
/// How far a hand that took hold of a corner goes before the corner follows: a pinch that only
/// rests on one leaves it, and the undo list, as they are.
const DRAGS: f64 = 0.004;
/// How long a fist is held before it wipes the paint, in seconds.
const WIPE_AFTER: f64 = 1.0;

/// What the hands the cameras see are doing, from frame to frame.
#[derive(Default)]
pub(super) struct HandsAtWork {
    /// The hand each camera follows, by the key the hub opens the camera by.
    pointers: HashMap<String, HandPointer>,
    /// The cameras whose hands were read since the last [`LumapApp::end_unwatched_hands`].
    read: BTreeSet<String>,
    grab: Option<CornerGrab>,
    fist: Fist,
    /// How long a pinch has been held, for what it is mapped to.
    pinch: Held,
    /// What a camera that does not date its pictures is timed from.
    since: Option<Instant>,
    /// Something follows hands in this frame.
    pub(super) wanted: bool,
}

impl HandsAtWork {
    /// The camera sends nothing any more: the hand it followed is gone.
    pub(super) fn camera_gone(&mut self, camera: &str) {
        self.pointers.remove(camera);
    }

    fn picture(&mut self, seen: &Seen, now: Instant) -> f64 {
        picture_time(seen, *self.since.get_or_insert(now), now)
    }
}

/// A pinch on the wall while Hands is on.
struct CornerGrab {
    camera: String,
    /// The number of the hand that pinches.
    hand: u32,
    held: Held,
    /// The corner it took hold of, when there was one near.
    corner: Option<Corner>,
}

struct Corner {
    surface: String,
    index: usize,
    projector: String,
    /// Where the hand was when the pinch was meant.
    from: Option<Vec2>,
    /// From the hand to the corner, once the corner follows it.
    apart: Option<Vec2>,
}

/// A fist that is held to wipe the paint.
#[derive(Default)]
struct Fist {
    held: Held,
    /// It has wiped already, and does so once.
    done: bool,
}

impl LumapApp {
    /// The signs of the hand at the wall's camera, as the person who makes them means them. A
    /// pinch counts once it is held, as every other sign does; the pen alone hears it sooner.
    pub(super) fn signs(&mut self, seen: &Seen, now: Instant) -> Vec<CamEvent> {
        let faces_person = faces_person(&self.editor);
        let picture = self.live.hands.picture(seen, now);
        let shown = main_hand(&seen.hands).is_some_and(|h| !h.carried);
        let pinching = reading(&seen.gestures, Gesture::Pinch) >= 0.5;
        let held = self.live.hands.pinch.tick(pinching, shown, picture);
        let mut signs: Vec<CamEvent> = meant(&seen.gestures, faces_person)
            .into_iter()
            .map(|g| CamEvent {
                key: CamKey::Gesture { gesture: g.gesture },
                value: if g.gesture == Gesture::Pinch && held < SIGN_HOLD {
                    g.value.min(0.49)
                } else {
                    g.value
                },
            })
            .collect();
        // Hands are not followed any more: what a sign held is let go.
        for before in &self.live.previous {
            let held = before.value > 0.0 && matches!(before.key, CamKey::Gesture { .. });
            if held && !signs.iter().any(|s| s.key == before.key) {
                signs.push(CamEvent {
                    key: before.key.clone(),
                    value: 0.0,
                });
            }
        }
        signs
    }

    /// Where the hand points on each scanned projector, and grabbing corners with a pinch.
    pub(super) fn hand_cursor(&mut self, seen: &Seen) {
        self.editor.hand_cursor.clear();
        if !self.allow_hand_cursor(seen) {
            self.release_grab_of(&seen.camera);
            return;
        }
        let hands = &mut self.live.hands;
        hands.read.insert(seen.camera.clone());
        let pointer = hands.pointers.entry(seen.camera.clone()).or_default();
        let Some(hand) = pointer.read(seen, Instant::now()) else {
            self.release_grab_of(&seen.camera);
            return;
        };
        // A camera the show keeps for drawing is the whole wall, mirrored: somebody said so.
        let draws = !seen.camera.is_empty()
            && self
                .editor
                .project
                .camera
                .camera_for(CameraRole::Drawing)
                .and_then(|d| self.camera.resolve(&d))
                .is_some_and(|d| d == seen.camera);
        let mut on: Vec<(String, Vec2)> = Vec::new();
        for scan in self.editor.scans.ready() {
            if let Some(n) = super::room::map_hand_to_projector(&scan, seen, hand.at, draws) {
                on.push((scan.projector.clone(), n));
            }
        }
        for (projector, n) in &on {
            self.editor
                .hand_cursor
                .insert(projector.clone(), (*n, hand.pen != Pen::Up));
        }
        self.move_corner(&seen.camera, hand, &on);
    }

    /// A pinch near a corner that is held takes hold of it, and the corner goes where the hand
    /// goes, as far from it as it was. `on` is where the hand is on each projector.
    fn move_corner(&mut self, camera: &str, hand: Followed, on: &[(String, Vec2)]) {
        if !(self.canvas.hands_map && self.editor.edit_on_wall_active()) {
            self.release_grab();
            return;
        }
        let another = |g: &CornerGrab| g.camera == camera && g.hand != hand.hand;
        if hand.pen == Pen::Up || self.live.hands.grab.as_ref().is_some_and(another) {
            self.release_grab_of(camera);
        }
        if hand.pen != Pen::Down {
            return;
        }
        if self.live.hands.grab.is_none() {
            self.live.hands.grab = Some(CornerGrab {
                camera: camera.to_string(),
                hand: hand.hand,
                held: Held::default(),
                corner: nearest_corner(&self.editor, on),
            });
        }
        let Some(grab) = &mut self.live.hands.grab else {
            return;
        };
        if grab.camera != camera || grab.held.tick(true, true, hand.picture) < SIGN_HOLD {
            return;
        }
        let Some(corner) = &mut grab.corner else {
            return;
        };
        // Off the wall for a moment: the corner waits where it is.
        let Some((_, at)) = on.iter().find(|(p, _)| *p == corner.projector) else {
            return;
        };
        let from = *corner.from.get_or_insert(*at);
        let surface = self.editor.project.surface(&corner.surface);
        let Some(WarpKind::Quad(mut quad)) = surface.map(|s| s.warp.clone()) else {
            return;
        };
        if corner.apart.is_none() && at.distance(from) < DRAGS {
            return;
        }
        let apart = *corner
            .apart
            .get_or_insert(quad.corners[corner.index] - from);
        quad.set_corner(corner.index, *at + apart);
        self.editor.set_warp(&corner.surface, WarpKind::Quad(quad));
    }

    /// Lets go of the corner the hand at `camera` holds.
    fn release_grab_of(&mut self, camera: &str) {
        let hands = &self.live.hands;
        if hands.grab.as_ref().is_some_and(|g| g.camera == camera) {
            self.release_grab();
        }
    }

    /// Lets go of a held corner; what it was moved is one step to undo.
    fn release_grab(&mut self) {
        let grab = self.live.hands.grab.take();
        let corner = grab.and_then(|g| g.corner);
        if corner.is_some_and(|c| c.apart.is_some()) {
            self.editor.commit();
        }
    }

    /// Whether the hand at the desk's camera holds a corner.
    pub(super) fn desk_holds_a_corner(&self) -> bool {
        let desk = self.live.desk.as_ref().map(Vision::camera);
        let grab = self.live.hands.grab.as_ref();
        grab.is_some_and(|g| Some(g.camera.as_str()) == desk)
    }

    /// Lets go of what the hands of cameras that are not watched any more held.
    pub(super) fn end_unwatched_hands(&mut self) {
        let hands = &mut self.live.hands;
        let read = std::mem::take(&mut hands.read);
        hands.pointers.retain(|camera, _| read.contains(camera));
        if hands
            .grab
            .as_ref()
            .is_some_and(|g| !read.contains(&g.camera))
        {
            self.release_grab();
        }
    }

    /// Works out what to tell of the hand in this frame: at the desk's camera when there is one,
    /// else at the wall's.
    pub(super) fn tell_of_the_hand(&mut self, now: Instant) {
        if self.editor.show_mode {
            self.panels.try_hand.open = false;
        }
        let at_desk = self.live.desk.is_some();
        let worker = self.live.desk.as_ref().or(self.vision.as_ref());
        let device = worker.map(|v| v.camera().to_string());
        let behind = worker.map(|v| v.shared().delay()).unwrap_or_default();
        let seen = if at_desk {
            self.panels.desk_seen.clone()
        } else {
            self.panels.seen.clone()
        };
        let sight = if self.editor.hands.off {
            HandSight::Off
        } else if let Some(why) = self.panels.try_hand.missing(now) {
            HandSight::Missing(why)
        } else if let Some(seen) = &seen {
            HandSight::of(seen, now, behind)
        } else if self.optical_scan_active() || self.live.camera_busy {
            HandSight::Busy
        } else {
            let camera = self.camera_device();
            if camera.is_none_or(|d| unasked(&self.camera, &d)) {
                HandSight::NoCamera
            } else {
                HandSight::Starting
            }
        };
        let looking = device.filter(|_| self.panels.try_hand.open);
        self.panels.try_hand.news = Some(HandNews {
            late: seen.as_ref().and_then(late),
            wanted: self.live.hands.wanted,
            mirrored: at_desk || faces_person(&self.editor),
            frame: looking.and_then(|d| self.camera.latest(&d, now)),
            sight,
            seen,
        });
        #[cfg(test)]
        if let Some(pretend) = self.panels.try_hand.pretend.clone() {
            self.panels.try_hand.news = Some(pretend);
        }
    }

    /// Watches the hand that paints for a fist: at the desk's camera when there is one, else at
    /// the wall's.
    pub(super) fn watch_fist(&mut self, now: Instant) {
        let worker = self.live.desk.as_ref().or(self.vision.as_ref());
        let seen = worker.map(|v| (v.seen(), v.shared().delay()));
        let fresh = seen.filter(|(seen, delay)| !seen.stale(now, *delay));
        let seen = fresh.map(|(seen, _)| seen).unwrap_or_default();
        self.hold_fist(&seen, now);
    }

    /// A fist held for [`WIPE_AFTER`] wipes what was painted by hand, once. Meanwhile the ring
    /// round the hand closes, so a fist somebody makes without thinking can still be opened.
    pub(super) fn hold_fist(&mut self, seen: &Seen, now: Instant) {
        let painted = self.editor.cam_learn.is_none()
            && self.editor.project.sources.iter().any(|s| {
                matches!(
                    s.kind,
                    SourceKind::Paint {
                        input: PaintInput::Hand,
                        ..
                    }
                ) && super::room::has_paint(&s.id)
            });
        let closed = reading(&seen.gestures, Gesture::Fist) >= 0.5;
        let shown = main_hand(&seen.hands).is_some_and(|h| !h.carried);
        let picture = self.live.hands.picture(seen, now);
        let fist = &mut self.live.hands.fist;
        let held = fist.held.tick(closed, shown, picture);
        self.editor.hands.wiping = None;
        if !closed {
            fist.done = false;
        } else if painted && !fist.done {
            // It was closed for a moment already before it counted as a sign.
            let share = (SIGN_HOLD + held) / WIPE_AFTER;
            if share < 1.0 - 1e-6 {
                self.editor.hands.wiping = Some(share);
            } else {
                fist.done = true;
                self.editor.wipe_hand_paint();
            }
        }
    }
}

/// Whether the show's camera faces the people whose hands it sees, rather than the wall from
/// behind them: what it looks at, as Rig says.
fn faces_person(editor: &Editor) -> bool {
    let camera = &editor.project.camera;
    camera.looks_at(&camera.main_camera()) != LooksAt::Wall
}

/// The nearest quad corner to the hand, within reach, on any projector it is on.
fn nearest_corner(editor: &Editor, on: &[(String, Vec2)]) -> Option<Corner> {
    let mut best: Option<(f64, Corner)> = None;
    for (projector, n) in on {
        for s in editor.project.surfaces_for_output(projector) {
            let WarpKind::Quad(quad) = &s.warp else {
                continue;
            };
            if editor.is_locked(&s.id) {
                continue;
            }
            for (index, corner) in quad.corners.iter().enumerate() {
                let d = corner.distance(*n);
                if d < GRAB && best.as_ref().is_none_or(|(b, _)| d < *b) {
                    let found = Corner {
                        surface: s.id.clone(),
                        index,
                        projector: projector.clone(),
                        from: None,
                        apart: None,
                    };
                    best = Some((d, found));
                }
            }
        }
    }
    best.map(|(_, corner)| corner)
}

#[cfg(test)]
#[path = "live_hands_tests.rs"]
mod tests;
