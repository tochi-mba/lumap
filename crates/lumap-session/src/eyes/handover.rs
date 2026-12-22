//! Which camera follows hands while the main one is lost, and how the pointer goes over to it.
//!
//! The trust table ([`super::trust()`]) says which second camera may place hands on which
//! projector. [`Feed`] says when a camera stopped showing the room, and [`HandSwap`] takes the
//! pointer, and what it holds, from where one camera put it to where the other does.

use super::trust::{trust, CameraLiveStatus, TrustKind, WallTrust};
use crate::state::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::{CameraRole, CameraSlot};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long the pointer takes from one camera's place to the other's, and how long it waits
/// where it was for the other camera to find the hand.
pub const TAKES: Duration = Duration::from_secs(1);
/// How long a camera shows nothing of the room before it counts as lost.
const GONE_AFTER: Duration = Duration::from_millis(500);
/// How long it shows the room again before it counts as back: as long as a nudged one.
const BACK_AFTER: Duration = Duration::from_secs(2);

/// A camera that follows hands in the main one's place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondCamera {
    /// What the hub opens it by.
    pub key: String,
    /// What it is called.
    pub name: String,
    /// The projectors it may place hands on.
    pub projectors: Vec<String>,
}

/// Whether the trust table lets `camera` place hands on `projector` now.
///
/// A camera nobody has checked, with its own map from the scan, may: the scan read its stripes
/// through that camera, which shows that it sees the light as well as the quick check does. Any
/// other answer of the table stands, so a check that says no is believed over an old scan.
#[must_use]
pub fn places_hands(
    editor: &Editor,
    camera: &str,
    projector: &str,
    live: &CameraLiveStatus,
) -> bool {
    // An old scan that never wrote its camera down cannot say that the map is this one's.
    let own_map = editor
        .scans
        .get(projector)
        .is_some_and(|s| !s.stats.camera.is_empty() && s.eye(camera).is_some());
    let said = trust(editor, camera, projector, live);
    own_map && (said.wall == WallTrust::Exact || said.kind == TrustKind::NeverProved)
}

/// The second camera that is to follow hands while `main` is lost, or `None` when there is none.
///
/// The one in use (`using`) stays while it may, so hands never go to and fro between two second
/// cameras. Else it is the one that knows the most projectors, and of equals one that does not
/// also keep light out of people's eyes. `live` says how each camera is now.
#[must_use]
pub fn second_camera(
    editor: &Editor,
    main: &str,
    using: Option<&str>,
    live: impl Fn(&CameraSlot) -> CameraLiveStatus,
) -> Option<SecondCamera> {
    let mut best: Option<((bool, usize, bool), SecondCamera)> = None;
    for slot in editor.project.camera.view_cameras() {
        let key = slot.hub_key();
        if slot.role != CameraRole::SecondView || key.is_empty() || key == main {
            continue;
        }
        let status = live(slot);
        let projectors: Vec<String> = editor
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled && places_hands(editor, &key, &o.id, &status))
            .map(|o| o.id.clone())
            .collect();
        if projectors.is_empty() {
            continue;
        }
        let rank = (
            using == Some(key.as_str()),
            projectors.len(),
            !slot.beam_dimming,
        );
        if best.as_ref().is_none_or(|(r, _)| rank > *r) {
            let name = slot.name.clone();
            best = Some((
                rank,
                SecondCamera {
                    key,
                    name,
                    projectors,
                },
            ));
        }
    }
    best.map(|(_, second)| second)
}

/// Whether a camera that showed the room has stopped to: lost after half a second without, and
/// back after two seconds with it, so a picture that comes and goes changes nothing.
#[derive(Debug, Default)]
pub struct Feed {
    /// The camera watched, once it has shown the room: one that is starting is not lost.
    camera: String,
    lost: bool,
    /// Since when it has been the other way round.
    since: Option<Instant>,
}

impl Feed {
    /// Takes in whether `camera` shows the room at `now`; `None` while nobody needs to know.
    /// True when that changed whether a camera is lost.
    pub fn tick(&mut self, camera: Option<&str>, shows: bool, now: Instant) -> bool {
        if camera != Some(self.camera.as_str()) {
            let was = self.lost;
            *self = Self::default();
            if let Some(camera) = camera.filter(|_| shows) {
                self.camera = camera.to_string();
            }
            return was;
        }
        if shows != self.lost {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        let wait = if self.lost { BACK_AFTER } else { GONE_AFTER };
        if now.saturating_duration_since(since) < wait {
            return false;
        }
        self.lost = !self.lost;
        self.since = None;
        true
    }

    /// True while `camera` is lost.
    #[must_use]
    pub fn lost(&self, camera: &str) -> bool {
        self.lost && self.camera == camera
    }
}

/// Where a hand is on each projector, and whether thumb and finger are together.
type Places = HashMap<String, (Vec2, bool)>;

/// The pointer on its way from one camera's hand to the other's.
#[derive(Debug, Default)]
pub struct HandSwap {
    /// The camera whose hand was placed last, and whether it stood in for the main one.
    camera: String,
    second: bool,
    shown: Places,
    at: Option<Instant>,
    /// When the last change of camera began, and how far the places were apart then.
    began: Option<Instant>,
    apart: HashMap<String, Vec2>,
}

impl HandSwap {
    /// Whether a hand at `camera` now comes in place of one another camera showed just before.
    /// Only a second camera takes a hand over: a desk's camera follows a hand of its own.
    fn changes(&self, camera: &str, second: bool, now: Instant) -> bool {
        self.camera != camera
            && (second || self.second)
            && self
                .at
                .is_some_and(|at| now.saturating_duration_since(at) <= TAKES)
    }

    /// `camera` sees the hand at the places `on`: moves them towards where the camera before it
    /// had the hand, less and less over [`TAKES`], so nothing it holds jumps. `second` is true
    /// for a camera that stands in for the main one.
    pub fn place(
        &mut self,
        camera: &str,
        second: bool,
        on: &mut [(String, Vec2)],
        pressed: bool,
        now: Instant,
    ) {
        if self.changes(camera, second, now) {
            self.apart = on
                .iter()
                .filter_map(|(p, to)| Some((p.clone(), self.shown.get(p)?.0 - *to)))
                .collect();
            self.began = Some(now);
        } else if self.camera != camera {
            self.apart.clear();
        }
        let done = self.began.map_or(1.0, |t| {
            now.saturating_duration_since(t).as_secs_f64() / TAKES.as_secs_f64()
        });
        if done >= 1.0 {
            self.apart.clear();
        }
        let left = 1.0 - done * done * (3.0 - 2.0 * done);
        for (projector, at) in on.iter_mut() {
            if let Some(apart) = self.apart.get(projector) {
                *at = *at + *apart * left;
            }
        }
        self.shown = on
            .iter()
            .map(|(p, at)| (p.clone(), (*at, pressed)))
            .collect();
        self.camera = camera.to_string();
        self.second = second;
        self.at = Some(now);
    }

    /// Where the hand waits while `camera`, which has just taken over, has not found it yet.
    #[must_use]
    pub fn waits(&self, camera: &str, second: bool, now: Instant) -> Option<&Places> {
        self.changes(camera, second, now).then_some(&self.shown)
    }
}

#[cfg(test)]
#[path = "handover_tests.rs"]
mod tests;
