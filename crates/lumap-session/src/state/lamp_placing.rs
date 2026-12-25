//! Putting a lamp in its place by hand, and a lamp with no place following where its controller
//! points.
//!
//! To place one, somebody points the controller at the spot where it will stand and pulls the
//! trigger. A ring in the lamp's colour shows where it points, on the wall and on the canvas
//! ([`Editor::placing_rings`]). A controller that cannot point, or is not here, is put there
//! with a click or a drag on the canvas instead. Several take their turns ([`Placing`]).
//!
//! A lamp that has no place stands, for the room's effects, where its controller points while
//! its trigger is held ([`Editor::lamp_stands`]). A place the camera found always wins over
//! that.

use super::Editor;
use crate::scan::beacon::{describe_place, place_by_hand, seen_by_camera, BeaconView};
use lumap_core::arcade::player_rgb;
use lumap_core::game::{ControllerLocation, RumblePulse};
use lumap_core::geom::Vec2;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How far a trigger is pulled (`0..=255`) when it counts as pulled.
pub(super) const PULLED: u8 = 64;
/// How long the ring stays, locked, where a lamp was put.
const LOCKED_FOR: Duration = Duration::from_millis(1200);
/// A controller that has lain this still for so many seconds is not in a hand: something leans
/// on its trigger.
const LAID_DOWN: f64 = 6.0;
/// Why no lamp can be placed while a show runs.
pub const OFF_IN_A_SHOW: &str = "The show is running: leave show mode to place a lamp.";
/// Why no lamp can be placed while the camera looks for one.
pub const OFF_WHILE_LOOKING: &str = "The camera is looking for a lamp now.";
/// Why no lamp can be placed in a show with no projector.
pub const OFF_WITH_NO_PROJECTOR: &str = "Add a projector first: a lamp is placed on its picture.";

/// The lamp being put in its place, and those after it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Placing {
    /// The controller whose turn it is; empty while none is connected and the show has no
    /// lamps.
    pub id: String,
    /// Those whose turn comes.
    pub waiting: VecDeque<String>,
    /// How many have had theirs.
    pub done: usize,
    /// The projector whose picture it is put on: the one the canvas shows.
    pub on: Option<String>,
    /// Where the mouse holds the ring, `0..=1` across and down.
    pub dragged: Option<[f64; 2]>,
    /// The trigger was seen let go of since its turn came: the next pull counts.
    ready: bool,
}

impl Placing {
    /// The next one's turn, or `None` when that was the last.
    fn next(self) -> Option<Self> {
        let mut waiting = self.waiting;
        Some(Self {
            id: waiting.pop_front()?,
            waiting,
            done: self.done + 1,
            on: self.on,
            ..Self::default()
        })
    }
}

/// The ring that shows where a lamp is about to stand, or was just put.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacingRing {
    /// The projector whose picture it is on.
    pub projector: String,
    /// Where on that picture, `0..=1` across and down.
    pub pos: [f64; 2],
    /// The lamp's colour.
    pub rgb: [u8; 3],
    /// The lamp was put here a moment ago.
    pub locked: bool,
}

/// A lamp put in its place a moment ago.
#[derive(Debug, Clone, PartialEq)]
pub struct JustPlaced {
    id: String,
    ring: PlacingRing,
    until: Instant,
    /// The pull that put it there has not ended: it paints and steers nothing.
    held: bool,
}

/// What lumap knows of where a lamp stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// The camera found it.
    Found,
    /// Somebody put it there.
    ByHand,
    /// It has no place, and stands where its controller points for now.
    Following,
    /// It was moved from where it was found or put.
    Moved,
    /// Nobody knows.
    NotPlaced,
}

impl Stands {
    /// What the lamp's row says.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Found => "Found by the camera",
            Self::ByHand => "Placed by you",
            Self::Following => "Following where you point",
            Self::Moved => "Moved: place it again",
            Self::NotPlaced => "Not placed yet",
        }
    }

    /// Whether it needs a place.
    #[must_use]
    pub const fn needs_a_place(self) -> bool {
        !matches!(self, Self::Found | Self::ByHand)
    }
}

/// `rgb`, or `other` for a colour too dark to see.
fn seen_or(rgb: Option<[u8; 3]>, other: [u8; 3]) -> [u8; 3] {
    rgb.filter(|c| c.iter().any(|v| *v >= 40)).unwrap_or(other)
}

impl Editor {
    /// Why no lamp can be placed now.
    #[must_use]
    pub fn placing_blocked(&self) -> Option<&'static str> {
        if self.show_mode {
            Some(OFF_IN_A_SHOW)
        } else if matches!(self.game.beacon_view, Some(BeaconView::Running(_))) {
            Some(OFF_WHILE_LOOKING)
        } else if self.project.outputs.is_empty() {
            Some(OFF_WITH_NO_PROJECTOR)
        } else {
            None
        }
    }

    /// Starts placing the lamp `id`. `false`, with the reason in the status line, when that
    /// cannot be done now.
    pub fn start_placing(&mut self, id: &str) -> bool {
        self.start_placing_each(vec![id.to_string()])
    }

    /// Starts placing every lamp that needs a place, one after another: those that are here, or
    /// else those that are away. When none needs one, every lamp here again.
    pub fn start_placing_all(&mut self) -> bool {
        let lamps = self.room_lamps();
        let ids = |here: bool, needs: bool| -> Vec<String> {
            let wanted = lamps
                .iter()
                .filter(|l| l.here == here && (!needs || l.stands.needs_a_place()));
            wanted.map(|l| l.id.clone()).collect()
        };
        let each = [ids(true, true), ids(false, true), ids(true, false)];
        let ids = each.into_iter().find(|ids| !ids.is_empty());
        self.start_placing_each(ids.unwrap_or_else(|| vec![String::new()]))
    }

    fn start_placing_each(&mut self, ids: Vec<String>) -> bool {
        if let Some(why) = self.placing_blocked() {
            self.problem(why);
            return false;
        }
        let mut waiting = VecDeque::from(ids);
        let Some(id) = waiting.pop_front() else {
            return false;
        };
        self.game.pads.just_placed = None;
        self.game.pads.placing = Some(Placing {
            id,
            waiting,
            ..Placing::default()
        });
        self.recentre_placing();
        true
    }

    /// Ends placing. What was placed so far stays. Returns whether anything was being placed.
    pub fn stop_placing(&mut self) -> bool {
        self.game.pads.placing.take().is_some()
    }

    /// The controller being placed points at the middle of the picture now.
    pub fn recentre_placing(&mut self) {
        let Some(id) = self.game.pads.placing.as_ref().map(|p| p.id.clone()) else {
            return;
        };
        let entries = &mut self.game.pads.motion.pointers.entries;
        if let Some(entry) = entries.get_mut(&id) {
            entry.pointer.recenter();
        }
    }

    /// Whether the controller being placed is here and can point.
    #[must_use]
    pub fn placing_points(&self) -> bool {
        let placing = self.game.pads.placing.as_ref();
        placing
            .and_then(|p| self.game.pads.find(&p.id))
            .is_some_and(|p| p.state.connected && p.state.motion)
    }

    /// The lamp being placed, by name.
    #[must_use]
    pub fn placing_name(&self) -> Option<String> {
        let id = &self.game.pads.placing.as_ref()?.id;
        Some(self.lamp_name(id))
    }

    fn lamp_name(&self, id: &str) -> String {
        if id.is_empty() {
            "The controller".into()
        } else {
            self.pad_name(id)
        }
    }

    /// The one line that says what to do to place the lamp whose turn it is.
    #[must_use]
    pub fn placing_hint(&self) -> Option<String> {
        let placing = self.game.pads.placing.as_ref()?;
        let name = self.lamp_name(&placing.id);
        let total = placing.done + 1 + placing.waiting.len();
        let turn = if total > 1 {
            format!("Lamp {} of {total}. ", placing.done + 1)
        } else {
            String::new()
        };
        let what = if self.placing_points() {
            format!(
                "Point {name} at the spot where it will stand and pull the trigger. If the ring \
                 is off, point at the middle of the picture and press a stick in to recentre."
            )
        } else if self.game.pads.find(&placing.id).is_some() {
            format!(
                "{name} sends no motion, so it cannot point. Drag the ring to where it stands, \
                 or click there."
            )
        } else if placing.id.is_empty() {
            "No controller is connected. Drag the ring to where it will stand, or click there, \
             or connect one that can point."
                .into()
        } else {
            format!(
                "{name} is not connected. Drag the ring to where it stands, or click there, or \
                 switch it on and point it."
            )
        };
        Some(format!("{turn}{what} Esc stops."))
    }

    /// The canvas shows the picture of `output`: that is the one the lamp is put on.
    pub fn placing_on(&mut self, output: &str) {
        if let Some(placing) = &mut self.game.pads.placing {
            if placing.on.as_deref() != Some(output) {
                placing.on = Some(output.to_string());
                placing.dragged = None;
            }
        }
    }

    /// The mouse holds the ring at `at`, `0..=1` across and down the picture it is on.
    pub fn drag_placing(&mut self, at: Vec2) {
        if let Some(placing) = &mut self.game.pads.placing {
            placing.dragged = Some([at.x.clamp(0.0, 1.0), at.y.clamp(0.0, 1.0)]);
        }
    }

    /// The projector on whose picture a controller points: the one a lamp is being placed on,
    /// else the one it paints on, else the first that was scanned, else the first.
    pub(super) fn pointed_projector(&self) -> Option<String> {
        let placing = self.game.pads.placing.as_ref();
        placing
            .and_then(|p| p.on.clone())
            .or_else(|| self.pointer_target())
            .or_else(|| self.project.outputs.first().map(|o| o.id.clone()))
    }

    /// The rings to draw: the locked one of the lamp just placed, then the one of the lamp being
    /// placed. Never any while a show runs.
    #[must_use]
    pub fn placing_rings(&self, now: Instant) -> Vec<PlacingRing> {
        if self.show_mode {
            return Vec::new();
        }
        let just = self.game.pads.just_placed.as_ref();
        let just = just.filter(|j| now < j.until).map(|j| j.ring.clone());
        just.into_iter().chain(self.ring_now()).collect()
    }

    /// The ring of the lamp being placed.
    fn ring_now(&self) -> Option<PlacingRing> {
        let placing = self.game.pads.placing.as_ref()?;
        let pointed = self.placing_points().then(|| self.points_at(&placing.id));
        Some(PlacingRing {
            projector: self.pointed_projector()?,
            pos: placing
                .dragged
                .or_else(|| pointed.flatten())
                .unwrap_or([0.5, 0.5]),
            rgb: self.placing_rgb(&placing.id),
            locked: false,
        })
    }

    /// The colour the lamp `id` is placed in: its own, or the colour of its number.
    #[must_use]
    pub fn placing_rgb(&self, id: &str) -> [u8; 3] {
        let game = &self.project.game;
        let number = game.lamp_number(id).unwrap_or(1);
        let number = u8::try_from(number).unwrap_or(u8::MAX);
        seen_or(game.lamp(id).and_then(|l| l.rgb), player_rgb(number))
    }

    /// Where the controller `id` points, `0..=1` across and down.
    fn points_at(&self, id: &str) -> Option<[f64; 2]> {
        let entry = self.game.pads.motion.pointers.entries.get(id)?;
        Some(entry.pointer.pos)
    }

    /// Whether the trigger of the controller `id` belongs to placing it, so it neither paints
    /// nor steers: `(it is being placed, it is or its pull has not ended)`.
    pub(super) fn trigger_places(&self, id: &str) -> (bool, bool) {
        let pads = &self.game.pads;
        let placing = pads.placing.as_ref().is_some_and(|p| p.id == id);
        let just = pads.just_placed.as_ref();
        (
            placing,
            placing || just.is_some_and(|j| j.held && j.id == id),
        )
    }

    /// Where a lamp at `at` (`0..=1`) of `output`'s picture stands, put there by hand.
    #[must_use]
    pub fn place_on(&self, output: &str, at: Vec2) -> ControllerLocation {
        let scan = self.scans.get(output);
        let camera = scan.and_then(|s| seen_by_camera(&s, at));
        place_by_hand(&self.project, output, at, camera)
    }

    /// Puts the lamp being placed at `place`: one undo step, a tap in the hand, and the next
    /// one's turn. `pointed`: by pointing it, so it is still to be put down there.
    pub fn put_lamp(&mut self, place: ControllerLocation, pointed: bool, now: Instant) {
        if self.show_mode {
            self.stop_placing();
            self.problem(OFF_IN_A_SHOW);
            return;
        }
        let Some(placing) = self.game.pads.placing.take() else {
            return;
        };
        let id = placing.id.clone();
        let mut said = format!("{}.", describe_place(&self.lamp_name(&id), &place));
        let ring = place.projector.clone().zip(place.projector_pos);
        self.game.pads.just_placed = ring.map(|(projector, pos)| JustPlaced {
            id: id.clone(),
            ring: PlacingRing {
                projector,
                pos,
                rgb: self.placing_rgb(&id),
                locked: true,
            },
            until: now + LOCKED_FOR,
            held: pointed,
        });
        self.place_lamp(&id, place);
        if pointed {
            said.push_str(" Stand it there now.");
            if let Some(live) = self.game.pads.live.get_mut(&id) {
                live.settle_from_hand();
            }
        }
        self.trigger_pad_rumble(&id, RumblePulse::TAP);
        self.game.pads.placing = placing.next();
        self.recentre_placing();
        if let Some(next) = self.placing_name() {
            said.push_str(" Next: ");
            said.push_str(&next);
            said.push('.');
        }
        self.status = said;
    }

    /// Follows the controller being placed at `now`: a pull of its trigger puts it where it
    /// points. Called with every reading of the controllers.
    pub(super) fn step_placing(&mut self, now: Instant) {
        let pulled = |e: &Self, id: &str| {
            let pad = e.game.pads.find(id);
            pad.is_some_and(|p| p.state.connected && p.state.lt.max(p.state.rt) >= PULLED)
        };
        if let Some(just) = self.game.pads.just_placed.take() {
            let held = just.held && pulled(self, &just.id);
            if held || now < just.until {
                self.game.pads.just_placed = Some(JustPlaced { held, ..just });
            }
        }
        if self.game.pads.placing.is_none() {
            return;
        }
        if self.placing_blocked().is_some() {
            self.stop_placing();
            return;
        }
        self.keep_placing_a_lamp();
        let Some(placing) = &self.game.pads.placing else {
            return;
        };
        let pull = pulled(self, &placing.id);
        let ready = placing.ready;
        if !self.placing_points() || !pull || !ready {
            // Only a controller that is here and let go of is ready for a pull.
            let ready = self.placing_points() && (!pull || ready);
            if let Some(placing) = &mut self.game.pads.placing {
                placing.ready = ready;
            }
            return;
        }
        let spot = self.points_at(&placing.id).zip(self.pointed_projector());
        if let Some(([x, y], projector)) = spot {
            let place = self.place_on(&projector, Vec2::new(x, y));
            self.put_lamp(place, true, now);
        }
    }

    /// The one whose turn it is may have stopped being a lamp, or be the one controller of a
    /// show with no lamps that has just been switched on.
    fn keep_placing_a_lamp(&mut self) {
        let Some(placing) = self.game.pads.placing.clone() else {
            return;
        };
        if self.project.game.has_lamps() {
            if !self.project.game.is_lamp(&placing.id) {
                self.game.pads.placing = placing.next();
                self.recentre_placing();
            }
            return;
        }
        let only = self.lamps_to_locate().into_iter().next();
        if let Some(id) = only.filter(|id| !id.is_empty() && *id != placing.id) {
            self.game.pads.placing = Some(Placing {
                id,
                ready: false,
                ..placing
            });
            self.recentre_placing();
        }
    }

    /// What is known of where the lamp `id`, whose place the show keeps as `place`, stands, and
    /// where the room's effects take it to stand now.
    #[must_use]
    pub fn lamp_stands(
        &self,
        id: &str,
        place: Option<&ControllerLocation>,
    ) -> (Stands, Option<ControllerLocation>) {
        let moved = place.is_some() && self.lamp_moved(id);
        // The camera's place wins, and in a show every lamp keeps the place it has.
        if let Some(p) = place.filter(|p| !p.by_hand || !moved || self.show_mode) {
            let stands = match (moved, p.by_hand) {
                (true, _) => Stands::Moved,
                (false, true) => Stands::ByHand,
                (false, false) => Stands::Found,
            };
            let ring = p.by_hand.then(|| self.aimed_at(id, true)).flatten();
            return match ring {
                Some(at) => (Stands::Following, Some(at)),
                None => (stands, Some(p.clone())),
            };
        }
        match self.aimed_at(id, false) {
            Some(at) => (Stands::Following, Some(at)),
            None if place.is_some() => (Stands::Moved, None),
            None => (Stands::NotPlaced, None),
        }
    }

    /// Where the controller `id` steers its lamp now: its ring while it is being placed, or
    /// (unless `placing_only`) where it points while its trigger is held.
    fn aimed_at(&self, id: &str, placing_only: bool) -> Option<ControllerLocation> {
        let (placing, taken) = self.trigger_places(id);
        let dragged = self.game.pads.placing.as_ref().and_then(|p| p.dragged);
        if placing && !self.show_mode && (dragged.is_some() || self.placing_points()) {
            let [x, y] = dragged.or_else(|| self.points_at(id))?;
            return Some(self.place_on(&self.pointed_projector()?, Vec2::new(x, y)));
        }
        if placing_only || taken {
            return None;
        }
        let pad = self.game.pads.find(id)?;
        let pulled = pad.state.connected && pad.state.lt.max(pad.state.rt) >= PULLED;
        // The trigger of the one controller there is belongs to the game while one runs.
        let plays = !self.project.game.has_lamps() && self.builtin_game_active();
        let entry = self.game.pads.motion.pointers.entries.get(id)?;
        let in_a_hand = entry.pointer.still_secs < LAID_DOWN;
        if !pulled || !pad.state.motion || plays || !in_a_hand {
            return None;
        }
        let [x, y] = entry.pointer.pos;
        Some(self.place_on(&self.pointed_projector()?, Vec2::new(x, y)))
    }
}

#[cfg(test)]
#[path = "lamp_placing_tests.rs"]
mod tests;
