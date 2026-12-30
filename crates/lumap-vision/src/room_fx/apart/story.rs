//! The story The room comes apart tells, and its clock: the room is traced, shivers, leaves its
//! place, drifts, is gathered into a shape that bursts, comes home, locks with a flash and
//! rests. Every round is made of its own seed, so no two go the same way.

use crate::physics::rng::{mix, Rng};

/// What is happening now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    /// A ring of light runs over the room and draws it.
    Trace,
    /// It trembles.
    Shiver,
    /// The points let go, one thing after another.
    Leave,
    /// They are out, on the flow.
    Drift,
    /// They are pulled together into a shape.
    Gather,
    /// The shape has burst, and they are out again.
    Burst,
    /// They go home.
    Home,
    /// Every one is home: the edges flash.
    Lock,
    /// The room, drawn and still.
    Rest,
}

/// How the points let go this round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// Off the wall and toward the room, nearer things first.
    Lift,
    /// Along the wall on a gust.
    Blow,
    /// Into a doorway or a frame.
    Swallow,
    /// Off the shelves and down, like sand.
    Pour,
}

/// What they are gathered into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// A leaning spiral of stars.
    Galaxy,
    /// A turning ball.
    Ball,
    /// A turning knot.
    Knot,
    /// The far end of a doorway.
    Door,
}

/// How long each act lasts, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Plan {
    pub trace: f32,
    pub shiver: f32,
    /// From the first point that lets go to the last.
    pub leave: f32,
    /// From the last point that lets go to the first that turns home.
    pub apart: f32,
    /// From the first point that turns home to the last.
    pub home: f32,
    /// How long one point's way home is, at most.
    pub flight: f32,
    pub lock: f32,
    pub rest: f32,
    /// Whether there is a shape that bursts.
    pub shape: bool,
}

/// The longest a turn of the story waits for the beat, in seconds.
const BEAT_WAIT: f32 = 1.2;

impl Plan {
    /// The whole story, `apart` seconds out of place.
    pub(super) fn whole(apart: f32) -> Self {
        Self {
            trace: 4.0,
            shiver: 2.0,
            leave: 4.5,
            apart: if apart.is_finite() {
                apart.clamp(4.0, 120.0)
            } else {
                16.0
            },
            home: 3.6,
            flight: 3.2,
            lock: 2.6,
            rest: 3.0,
            shape: true,
        }
    }

    /// The six seconds after a scan.
    pub(super) const SHORT: Self = Self {
        trace: 0.8,
        shiver: 0.3,
        leave: 0.7,
        apart: 1.2,
        home: 0.7,
        flight: 1.2,
        lock: 1.1,
        rest: 1.0e9,
        shape: false,
    };

    /// How long the shape is held.
    fn gather(&self) -> f32 {
        (self.apart * 0.3).clamp(1.8, 5.5)
    }
}

/// The story's clock.
#[derive(Debug, Clone)]
pub(super) struct Story {
    seed: u64,
    pub round: u64,
    pub act: Act,
    /// Seconds into the act.
    pub at: f32,
    pub way: Way,
    pub shape: Shape,
    /// Where the ring of light and the flash start, as a share of the picture.
    pub heart: [f32; 2],
    /// Which way things turn and blow: 1 or -1.
    pub turn: f32,
    /// Seconds since the shape burst, since every point was home (large when long ago).
    pub since_burst: f32,
    pub since_lock: f32,
    /// What this round's flow is made of.
    pub flow_seed: u64,
}

impl Story {
    pub(super) fn new(seed: u64) -> Self {
        let mut out = Self {
            seed,
            round: 0,
            act: Act::Trace,
            at: 0.0,
            way: Way::Lift,
            shape: Shape::Galaxy,
            heart: [0.5; 2],
            turn: 1.0,
            since_burst: 1.0e6,
            since_lock: 1.0e6,
            flow_seed: seed,
        };
        out.deal(false, false);
        out
    }

    /// Makes this round's choices. The first is always the lift, then the ways come in turn
    /// from a place the seed picks, leaving out what the room has nothing for.
    fn deal(&mut self, door: bool, shelves: bool) {
        let mut rng = Rng::new(mix(self.seed ^ self.round.wrapping_mul(0x9E37_79B9)));
        let ways = [Way::Lift, Way::Swallow, Way::Pour, Way::Blow];
        let mut way = ways[(self.round % 4) as usize];
        if (way == Way::Swallow && !door) || (way == Way::Pour && !shelves) {
            way = if rng.unit() < 0.5 {
                Way::Lift
            } else {
                Way::Blow
            };
        }
        self.way = way;
        let shapes = [Shape::Galaxy, Shape::Knot, Shape::Ball];
        self.shape = if way == Way::Swallow {
            Shape::Door
        } else {
            shapes[((self.round + self.seed % 3) % 3) as usize]
        };
        self.heart = [rng.range(0.25, 0.75) as f32, rng.range(0.3, 0.7) as f32];
        self.turn = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        self.flow_seed = rng.next_u64();
    }

    /// Moves on by `dt` seconds. True when a new act begins. `hit` is the beat, `music`
    /// whether there has been one lately, `home` whether every point is home.
    pub(super) fn step(
        &mut self,
        plan: &Plan,
        dt: f32,
        beat: bool,
        music: bool,
        home: bool,
        (door, shelves): (bool, bool),
    ) -> bool {
        self.at += dt;
        self.since_burst += dt;
        self.since_lock += dt;
        let (lasts, next, on_beat) = match self.act {
            Act::Trace => (plan.trace, Act::Shiver, false),
            Act::Shiver => (plan.shiver, Act::Leave, true),
            Act::Leave => (plan.leave, Act::Drift, false),
            Act::Drift if plan.shape => (plan.apart * 0.3, Act::Gather, true),
            Act::Drift => (plan.apart, Act::Home, false),
            Act::Gather => (plan.gather(), Act::Burst, true),
            Act::Burst => (
                (plan.apart * 0.7 - plan.gather()).max(1.0),
                Act::Home,
                false,
            ),
            // The end of this one is the points' to say, not the clock's.
            Act::Home => (plan.home, Act::Lock, false),
            Act::Lock => (plan.lock, Act::Rest, false),
            Act::Rest => (plan.rest, Act::Trace, false),
        };
        if self.at < lasts || (self.act == Act::Home && !home) {
            return false;
        }
        if on_beat && music && !beat && self.at < lasts + BEAT_WAIT {
            return false;
        }
        self.act = next;
        self.at = 0.0;
        match next {
            Act::Burst => self.since_burst = 0.0,
            Act::Lock => self.since_lock = 0.0,
            Act::Trace => {
                self.round = self.round.wrapping_add(1);
                self.deal(door, shelves);
            }
            _ => {}
        }
        true
    }

    /// Whether the room is in its place, or on its way there for good.
    pub(super) fn settled(&self) -> bool {
        matches!(self.act, Act::Home | Act::Lock)
    }

    /// Forces an immediate jump into leaving or bursting when a person asks for the big moment.
    /// Returns `true` when the act changed so the caller can schedule points right away.
    pub(super) fn trigger_moment(&mut self) -> bool {
        let next = match self.act {
            Act::Trace | Act::Shiver | Act::Lock | Act::Rest => Act::Leave,
            Act::Drift | Act::Gather => Act::Burst,
            Act::Leave | Act::Burst | Act::Home => return false,
        };
        self.act = next;
        self.at = 0.0;
        if next == Act::Burst {
            self.since_burst = 0.0;
        }
        true
    }
}
