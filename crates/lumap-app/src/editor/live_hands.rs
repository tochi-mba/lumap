//! What the hands the cameras see do in the editor: the ring that follows them on the wall, a
//! corner held by a pinch, the fist that wipes the paint, and the signs Camera learn and the
//! automations hear. Nothing here starts on a picture that did not show the hand, and nothing
//! ends on one.

use super::panels::steps::camera_light::unasked;
use super::panels::steps::try_hand::HandNews;
use super::{Editor, LumapApp};
use lumap_core::cammap::{CamEvent, CamKey, Gesture, Held, PRESS_AT, SIGN_HOLD};
use lumap_core::game_auto_hands::{
    AutoHandsDecision, AutoHandsTracker, CameraHandsState, HandsConsumers, HandsTransition,
};
use lumap_core::geom::Vec2;
use lumap_core::project::{CameraRole, LooksAt, PaintInput, SourceKind};
use lumap_core::warp::WarpKind;
use lumap_session::camera::keep::{self, Keeper};
use lumap_session::hand_point::{meant, picture_time, reading, Followed, HandPointer, Pen};
use lumap_session::hand_shutter::{leave_alone, HandShutter, Watched};
use lumap_session::hand_sight::{late, HandSight, OnTheWall, SightHold};
use lumap_session::hand_watch::{SignNow, SteadyLine};
use lumap_session::vision::{Seen, Vision};
use lumap_vision::pointer::main_hand;
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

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
    /// Where on the wall a hand is matters to what follows it, or to somebody who only tries
    /// their hands. A sign needs no place.
    pub(super) wall_matters: bool,
    /// The line that is told of the hand.
    line: SteadyLine,
    /// Waits before showing or clearing slow-hand and covered-lens states.
    hold: SightHold,
    /// Sets the camera for a quick hand, and gives it back.
    pub(super) shutter: HandShutter,
    /// Tracks start/stop transitions for Game Mode automatic hand following.
    pub(super) auto_tracker: AutoHandsTracker,
    /// Latest automatic hand-following decision shown beside the Game Mode OSC tick box.
    pub(super) auto_decision: Option<AutoHandsDecision>,
}

impl HandsAtWork {
    /// The camera sends nothing any more: the hand it followed is gone.
    pub(super) fn camera_gone(&mut self, camera: &str) {
        self.pointers.remove(camera);
    }

    /// When the newest picture of `seen` was taken, in seconds.
    pub(super) fn picture(&mut self, seen: &Seen, now: Instant) -> f64 {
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
    /// Whether somebody only tries their hands now, so that the show hears nothing of them. A
    /// sign that is still made when the window closes was not meant for the show either: it
    /// goes on until that sign is let go.
    pub(super) fn only_trying(&self) -> bool {
        let open = self.panels.try_hand.open && !self.editor.show_mode;
        let reports = [&self.panels.seen, &self.panels.desk_seen];
        let makes_one = reports
            .into_iter()
            .flatten()
            .any(|seen| seen.gestures.iter().any(|g| g.value >= PRESS_AT));
        open || (self.editor.hands.trying && makes_one)
    }

    /// The report `seen` as the show hears it: without the hands somebody only tries.
    pub(super) fn for_the_show<'a>(&self, seen: &'a Seen) -> Cow<'a, Seen> {
        if !self.editor.hands.trying {
            return Cow::Borrowed(seen);
        }
        let mut seen = seen.clone();
        seen.hands.clear();
        seen.gestures.clear();
        Cow::Owned(seen)
    }

    /// The signs of the hand at the wall's camera, as the person who makes them means them. A
    /// pinch counts once it is held, as every other sign does; the pen alone hears it sooner.
    /// One that is still being held reads nothing, so that a fader does not creep with it.
    pub(super) fn signs(&mut self, seen: &Seen, now: Instant) -> Vec<CamEvent> {
        if !self.editor.hands_enabled() {
            return Vec::new();
        }
        let heard = self.for_the_show(seen);
        let seen = &*heard;
        let faces_person = faces_person(&self.editor);
        let picture = self.live.hands.picture(seen, now);
        let shown = main_hand(&seen.hands).is_some_and(|h| !h.carried);
        let pinching = reading(&seen.gestures, Gesture::Pinch) >= 0.5;
        let held = self.live.hands.pinch.tick(pinching, shown, picture);
        let no_pinch = held < SIGN_HOLD || seen.only_draws;
        let mut signs: Vec<CamEvent> = meant(&seen.gestures, faces_person)
            .into_iter()
            .map(|g| {
                let key = CamKey::Gesture { gesture: g.gesture };
                let held_blackout = self.live.blackout_holders.holders().contains(&key);
                let floor = if held_blackout {
                    lumap_core::cammap::RELEASE_AT
                } else {
                    PRESS_AT
                };
                CamEvent {
                    key,
                    value: if g.value < floor || (g.gesture == Gesture::Pinch && no_pinch) {
                        0.0
                    } else {
                        g.value
                    },
                }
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
        self.editor.hands.tried.clear();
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
        let draws = self.draws_with(&seen.camera);
        let mut on: Vec<(String, Vec2)> = Vec::new();
        for scan in self.editor.scans.ready() {
            if let Some(n) = super::room::map_hand_to_projector(&scan, seen, hand.at, draws) {
                on.push((scan.projector.clone(), n));
            }
        }
        // When painting by hand or trying hands on a projector with no scan yet, mirror the
        // camera view directly onto that projector so the hand ring still appears immediately.
        if seen.size.0 > 0 && seen.size.1 > 0 {
            let mirrored = Vec2::new(
                (1.0 - hand.at.x / f64::from(seen.size.0)).clamp(0.0, 1.0),
                (hand.at.y / f64::from(seen.size.1)).clamp(0.0, 1.0),
            );
            for output in &self.editor.project.outputs {
                if on.iter().any(|(pid, _)| pid == &output.id) {
                    continue;
                }
                let has_hand_paint = self.editor.project.surfaces.iter().any(|s| {
                    s.output == output.id
                        && s.visible
                        && self.editor.project.source(&s.source).is_some_and(|src| {
                            matches!(
                                src.kind,
                                SourceKind::Paint {
                                    input: PaintInput::Hand,
                                    ..
                                }
                            )
                        })
                });
                if has_hand_paint {
                    on.push((output.id.clone(), mirrored));
                }
            }
        }
        let trying = self.editor.hands.trying;
        let rings = if trying {
            &mut self.editor.hands.tried
        } else {
            &mut self.editor.hand_cursor
        };
        for (projector, n) in &on {
            rings.insert(projector.clone(), (*n, hand.pen != Pen::Up));
        }
        if trying {
            self.release_grab_of(&seen.camera);
        } else {
            // A pinch that only draws takes hold of nothing.
            let pen = if seen.only_draws { Pen::Up } else { hand.pen };
            self.move_corner(&seen.camera, Followed { pen, ..hand }, &on);
        }
    }

    /// Whether the show keeps `camera` for drawing: its picture is the whole wall, mirrored,
    /// because somebody said so.
    fn draws_with(&mut self, camera: &str) -> bool {
        let drawing = self.editor.project.camera.camera_for(CameraRole::Drawing);
        !camera.is_empty()
            && drawing
                .and_then(|d| self.camera.resolve(&d))
                .is_some_and(|d| d == camera)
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

    /// Evaluates whether Game Mode (or another consumer) should follow hands right now using
    /// [`lumap_core::game_auto_hands`], updates `self.live.hands.auto_decision`, and returns the
    /// decision along with any transition edge.
    pub(super) fn evaluate_game_auto_hands(
        &mut self,
        consumers: HandsConsumers,
    ) -> (AutoHandsDecision, HandsTransition) {
        let camera = self.auto_hands_camera_state();
        let (decision, transition) = self.live.hands.auto_tracker.update(consumers, camera);
        self.live.hands.auto_decision = Some(decision);
        (decision, transition)
    }

    /// Maps the current camera setup onto [`CameraHandsState`] for Game Mode's status line.
    fn auto_hands_camera_state(&mut self) -> CameraHandsState {
        if self.live.camera_busy {
            return CameraHandsState::Off;
        }
        let kinect = self.current_kinect_hands_state();
        let camera = self.camera_device();
        if camera.is_none_or(|d| unasked(&self.camera, &d)) {
            return if kinect.1 {
                CameraHandsState::Ready
            } else {
                CameraHandsState::Missing
            };
        }
        if super::panels::steps::room::hands_missing().is_some() && !kinect.0 {
            return CameraHandsState::Unsupported;
        }
        CameraHandsState::Ready
    }

    /// Returns `(depth_active, has_active_hands)` across vision and standalone Kinect ingest.
    fn current_kinect_hands_state(&self) -> (bool, bool) {
        let vision_depth = self.panels.seen.as_ref().map(|s| &s.depth);
        let standalone = self.live.kinect.latest_report();
        let active = vision_depth.is_some_and(|d| d.active) || standalone.active;
        let has_hands = vision_depth.is_some_and(|d| d.active && !d.hands.is_empty())
            || (standalone.active && !standalone.hands.is_empty());
        (active, has_hands)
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
        if !self.live.hands.wanted {
            self.live.hands.pointers.clear();
        }
    }

    /// Has the camera hands are followed through take shorter pictures, and gives it back when
    /// they are not, or when somebody else needs it as it is. It works in a live show too, where
    /// nothing of it is on the wall. The desk's camera comes first, as everywhere.
    pub(super) fn set_the_camera_for_hands(&mut self, now: Instant) {
        if let Some(on) = self.panels.try_hand.camera.set.take() {
            self.settings.set_camera_for_hands = on;
            self.settings.save();
        }
        let worker = self.live.desk.as_ref().or(self.vision.as_ref());
        let worker = worker.filter(|_| self.live.hands.wanted);
        let report = worker.map(|v| (v.camera().to_string(), v.seen(), v.shared().delay()));
        let watched = report.as_ref().map(|(device, seen, delay)| Watched {
            device,
            seen,
            delay: *delay,
        });
        let users = watched
            .iter()
            .flat_map(|w| self.camera.users_of(w.device))
            .collect::<Vec<_>>();
        // A Test shot holds a camera before any recording has begun.
        let films = watched
            .as_ref()
            .is_some_and(|w| lumap_session::film_camera::holds(w.device));
        let leave = leave_alone(
            self.settings.set_camera_for_hands,
            self.optical_scan_active(),
            self.record.wants_camera() || films,
            users,
        );
        let hub = &self.camera;
        let open = |device: &str| {
            let controls = hub.controls()(device)?;
            Some(Keeper::start(controls, device, keep::path()?))
        };
        let shutter = &mut self.live.hands.shutter;
        shutter.tick(watched, leave, open, now);
        let told = shutter.words();
        let view = &mut self.panels.try_hand.camera;
        view.on = self.settings.set_camera_for_hands;
        view.held = shutter.held().map(str::to_string);
        view.told = told.filter(|_| self.live.hands.wanted);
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
        let sight = self.sight_of_the_hand(seen.as_ref(), behind, now);
        let wall = self.on_the_wall(seen.as_ref(), at_desk);
        let lag = seen.as_ref().and_then(late);
        let mirrored = at_desk || faces_person(&self.editor);
        let sign = self.sign_now(seen.as_ref().filter(|_| sight.good() > 0), mirrored, now);
        // The pen's ring is filled already while it draws.
        let holds = sign.filter(|s| !s.counts() && s.gesture != Gesture::Pinch);
        self.editor.hands.signing = holds.map(|s| s.hold);
        let too_dark = self.live.hands.shutter.too_dark();
        let fps = seen.as_ref().map_or(0.0, |s| s.fps);
        let sight = self
            .live
            .hands
            .hold
            .settle(sight.and(wall, lag).in_light(too_dark), fps, now);
        self.number_the_hands();
        if !self.panels.try_hand.open {
            self.panels.try_hand.signs.start_again();
        }
        let looking = device.filter(|_| self.panels.try_hand.open);
        self.panels.try_hand.news = Some(HandNews {
            sight: self.live.hands.line.tell(sight, now),
            wanted: self.live.hands.wanted,
            mirrored,
            frame: looking.and_then(|d| self.camera.latest(&d, now)),
            seen,
            sign,
        });
        #[cfg(test)]
        if let Some(pretend) = self.panels.try_hand.pretend.clone() {
            self.panels.try_hand.news = Some(pretend);
        }
    }

    /// Whether the hand is seen in the report `seen` of a camera that is `behind`, and why not.
    fn sight_of_the_hand(
        &mut self,
        seen: Option<&Seen>,
        behind: Duration,
        now: Instant,
    ) -> HandSight {
        if self.editor.hands.off {
            return HandSight::Off;
        }
        let (kinect_active, kinect_hands) = self.current_kinect_hands_state();
        let seen_kinect = seen.is_some_and(|s| s.depth.active);
        let seen_kinect_hands = seen.is_some_and(|s| s.depth.active && !s.depth.hands.is_empty());
        let bypass_missing = kinect_active || seen_kinect;
        let has_depth_hands = kinect_hands || seen_kinect_hands;
        if !bypass_missing {
            if let Some(why) = self.panels.try_hand.missing(now) {
                return HandSight::Missing(why);
            }
        }
        if let Some(seen) = seen {
            if seen_kinect_hands || (has_depth_hands && seen.hands.is_empty()) {
                return HandSight::Seen;
            }
            return HandSight::of(seen, now, behind);
        }
        if self.optical_scan_active() || self.live.camera_busy {
            return HandSight::Busy;
        }
        let camera = self.camera_device();
        if camera.is_none_or(|d| unasked(&self.camera, &d)) {
            if has_depth_hands {
                HandSight::Seen
            } else {
                HandSight::NoCamera
            }
        } else {
            HandSight::Starting
        }
    }

    /// What is known of where on the wall the hand of the report `seen` is. A camera at a desk
    /// needs no scan: its picture is the whole wall.
    fn on_the_wall(&mut self, seen: Option<&Seen>, at_desk: bool) -> OnTheWall {
        let Some(seen) = seen.filter(|_| self.live.hands.wall_matters) else {
            return OnTheWall::NotAsked;
        };
        let placed = !self.editor.hand_cursor.is_empty() || !self.editor.hands.tried.is_empty();
        if placed || at_desk || self.draws_with(&seen.camera) {
            return OnTheWall::Placed;
        }
        if self.live.moved.untrusted(&seen.camera) {
            return OnTheWall::Moved;
        }
        let scans = &self.editor.scans;
        if scans.ready().iter().any(|s| s.eye(&seen.camera).is_some()) {
            return OnTheWall::Outside;
        }
        let outputs = &self.editor.project.outputs;
        if outputs.iter().any(|o| scans.loading(&o.id)) {
            // It may be about to say.
            return OnTheWall::NotAsked;
        }
        OnTheWall::NoMap
    }

    /// The sign the hand in `seen` makes, as the person means it. Without a hand every sign is
    /// over.
    fn sign_now(&mut self, seen: Option<&Seen>, mirrored: bool, now: Instant) -> Option<SignNow> {
        let Some(seen) = seen else {
            return self.panels.try_hand.signs.take(&[], false, 0.0, now);
        };
        let picture = self.live.hands.picture(seen, now);
        let shown = main_hand(&seen.hands).is_some_and(|h| !h.carried);
        let mut readings = meant(&seen.gestures, mirrored);
        if seen.only_draws {
            readings.retain(|r| r.gesture != Gesture::Pinch);
        }
        let signs = &mut self.panels.try_hand.signs;
        signs.take(&readings, shown, picture, now)
    }

    /// Keeps the numbers the hands have on the screen.
    fn number_the_hands(&mut self) {
        let reports = [&self.panels.seen, &self.panels.desk_seen];
        let hands = reports.into_iter().flatten().flat_map(|seen| &seen.hands);
        let tracks: Vec<u32> = hands.map(|h| h.track).collect();
        self.panels.try_hand.numbers.keep(&tracks);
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
        let heard = self.for_the_show(seen);
        let seen = &*heard;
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
