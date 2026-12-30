//! What a new pet is doing at any moment: a life of its own, or one pose kept.
//!
//! Everything here is worked out from the settings and the time alone, so the same moment is
//! always the same, whoever asks and whatever was asked before. A life is cut into chapters of
//! [`CHAPTER`] seconds. Each is drawn up from its own number, and starts and ends with the pet
//! standing at its own place on the path, so any chapter can be played without the one before.

use super::surprise::Dice;
use super::{PetConfig, PetPose, MAX_PATROL};

/// How long one chapter of a life lasts, in seconds.
pub const CHAPTER: f64 = 240.0;
/// How long a turn on the spot takes.
pub const TURN: f64 = 0.4;
/// How long a pet gathers itself before it leaves a ledge.
const CROUCH: f64 = 0.2;
/// How long the landing of a leap takes.
const LAND: f64 = 0.18;
/// How long a walk takes to reach its speed, and to stop again.
const RAMP: f64 = 0.35;
/// The width of the picture path speeds are measured in, in its shorter side: 16 to 9.
const WIDTH: f64 = 16.0 / 9.0;
/// One jump on the spot of the Leap pose, start to start.
const JUMP_EVERY: f64 = 2.2;

/// One thing a pet does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PetAct {
    /// Stands and breathes.
    Stand,
    /// Stands and looks about.
    Look,
    /// Moves along its path.
    Walk,
    /// Sits.
    Sit,
    /// Lies down asleep.
    Nap,
    /// Waves at whoever is there.
    Greet,
    /// Gathers itself before a leap.
    Crouch,
    /// Is in the air.
    Air,
    /// Takes the weight of a landing.
    Land,
    /// Does its kind's own rare trick.
    Trick,
}

impl PetAct {
    /// How long easing into it takes, in seconds.
    #[must_use]
    pub const fn ease(self) -> f64 {
        match self {
            Self::Nap => 1.3,
            Self::Sit => 0.6,
            Self::Crouch | Self::Air | Self::Land => 0.12,
            Self::Stand | Self::Look | Self::Walk | Self::Greet | Self::Trick => 0.35,
        }
    }
}

/// What a pet is doing at one moment, and where. Lengths are in the picture's shorter side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetMoment {
    /// How far along the path it is, by distance (`0.0..=1.0`).
    pub progress: f64,
    /// Where its feet are on the path (or on the straight line across a gap), in the picture's
    /// `[0, 1]^2`.
    pub at: [f64; 2],
    /// How the path leans there, in radians: positive when it rises to the right.
    pub slope: f64,
    /// Which way it faces along the path: `1.0` right, `-1.0` left, `0.0` halfway round a turn.
    pub facing: f64,
    /// What it does.
    pub act: PetAct,
    /// For how long it has.
    pub since: f64,
    /// For how much longer it will.
    pub left: f64,
    /// What it did before, which it eases out of.
    pub before: PetAct,
    /// While it walks: how far into this stretch it is.
    pub walked: f64,
    /// While it walks: how long this stretch is.
    pub stretch: f64,
    /// While it is in the air: how high above the line from edge to edge.
    pub height: f64,
}

/// A piece of a pet's time.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Step {
    act: PetAct,
    lasts: f64,
    from: f64,
    to: f64,
    /// Facing at its start and end.
    face: [f64; 2],
}

/// A path laid out on a picture of one shape.
struct Way {
    /// How many shorter sides wide and high the picture is.
    size: [f64; 2],
    points: Vec<[f64; 2]>,
    gaps: Vec<bool>,
    /// The distance along the path at which each point is.
    marks: Vec<f64>,
}

impl Way {
    fn of(cfg: &PetConfig, aspect: f64) -> Self {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            WIDTH
        };
        let size = [aspect.max(1.0), aspect.recip().max(1.0)];
        let (points, gaps) = cfg.usable();
        let mut marks = vec![0.0];
        for w in points.windows(2) {
            let [dx, dy] = [0, 1].map(|i| (w[1][i] - w[0][i]) * size[i]);
            marks.push(marks.last().copied().unwrap_or(0.0) + dx.hypot(dy));
        }
        Self {
            size,
            points,
            gaps,
            marks,
        }
    }

    fn length(&self) -> f64 {
        self.marks.last().copied().unwrap_or(0.0)
    }

    /// The stretch between two points `d` along the path is on.
    fn stretch(&self, d: f64) -> usize {
        self.marks[1..]
            .iter()
            .position(|m| d <= *m)
            .unwrap_or(self.points.len().saturating_sub(2))
    }

    fn point(&self, d: f64) -> [f64; 2] {
        let k = self.stretch(d);
        let (a, b) = (self.points[k], self.points[k + 1]);
        let long = self.marks[k + 1] - self.marks[k];
        let f = if long > 1e-9 {
            ((d - self.marks[k]) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        [0, 1].map(|i| a[i] + (b[i] - a[i]) * f)
    }

    /// The way the path runs about `d`, as a unit step (right, up), evened out round corners.
    fn runs(&self, d: f64) -> [f64; 2] {
        let near = 0.03_f64.min(self.length() * 0.25).max(1e-6);
        let (a, b) = (
            self.point((d - near).max(0.0)),
            self.point((d + near).min(self.length())),
        );
        let step = [(b[0] - a[0]) * self.size[0], -(b[1] - a[1]) * self.size[1]];
        let long = step[0].hypot(step[1]);
        if long > 1e-9 {
            step.map(|v| v / long)
        } else {
            [1.0, 0.0]
        }
    }

    /// `d` moved to the nearer edge when it falls in a gap: a place to stand.
    fn footing(&self, d: f64) -> f64 {
        let d = d.clamp(0.0, self.length());
        let k = self.stretch(d);
        if self.gaps.get(k).copied().unwrap_or(false) {
            let (a, b) = (self.marks[k], self.marks[k + 1]);
            if d - a < b - d {
                a
            } else {
                b
            }
        } else {
            d
        }
    }

    /// Facing for going `heading` (1 or -1) along the path at `d`; a path straight up or down
    /// has no side, so it keeps the heading.
    fn face(&self, d: f64, heading: f64) -> f64 {
        let x = self.runs(d)[0];
        if x.abs() < 0.12 {
            heading
        } else {
            (x * heading).signum()
        }
    }
}

/// How long a walk of `d` takes at `speed`, starting and stopping gently.
fn walk_time(d: f64, speed: f64) -> f64 {
    let ramp = RAMP * speed;
    if d >= ramp {
        d / speed + RAMP
    } else {
        2.0 * (d * RAMP / speed).sqrt()
    }
}

/// How far a walk of `d` is after `t` seconds.
fn walked(d: f64, speed: f64, t: f64) -> f64 {
    let all = walk_time(d, speed);
    let t = t.clamp(0.0, all);
    let pull = speed / RAMP;
    let ramp = RAMP.min(all * 0.5);
    if t < ramp {
        0.5 * pull * t * t
    } else if t > all - ramp {
        d - 0.5 * pull * (all - t) * (all - t)
    } else {
        0.5 * pull * ramp * ramp + speed * (t - ramp)
    }
}

/// How long a pet is in the air over a gap `d` wide.
fn air_time(d: f64) -> f64 {
    0.4 + 0.45 * d
}

/// The top of a leap over a gap `d` wide.
fn air_top(d: f64) -> f64 {
    (0.35 * d).clamp(0.07, 0.3)
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Draws up what a pet does, one thing after another.
struct Diary<'a> {
    way: &'a Way,
    speed: f64,
    steps: Vec<Step>,
    here: f64,
    face: f64,
    /// Seconds so far.
    time: f64,
}

impl Diary<'_> {
    fn push(&mut self, act: PetAct, lasts: f64, to: f64, face: f64) {
        self.steps.push(Step {
            act,
            lasts,
            from: self.here,
            to,
            face: [self.face, face],
        });
        self.time += lasts;
        (self.here, self.face) = (to, face);
    }

    fn rest(&mut self, act: PetAct, lasts: f64) {
        self.push(act, lasts, self.here, self.face);
    }

    fn turn_to(&mut self, face: f64) {
        if (face - self.face).abs() > 0.5 {
            self.push(PetAct::Stand, TURN, self.here, face);
        }
    }

    /// How long going from `from` to `to` takes at most, a turn at each corner counted.
    fn trip(&self, from: f64, to: f64) -> f64 {
        let gaps = self.way.gaps.iter().filter(|g| **g).count() as f64;
        let corners = self.way.points.len() as f64;
        walk_time((to - from).abs(), self.speed)
            + corners * (RAMP + TURN)
            + gaps * (CROUCH + LAND + air_time(self.way.length().min(1.5)))
    }

    /// Walks to `to`, turning first when it must and leaping every gap on the way.
    fn go(&mut self, to: f64) {
        let heading = if to > self.here { 1.0 } else { -1.0 };
        while (to - self.here) * heading > 1e-6 {
            // The next corner, edge or the end of the walk, whichever is first.
            let next = self
                .way
                .marks
                .iter()
                .enumerate()
                .filter(|(i, m)| (*m - self.here) * heading > 1e-6 && self.stops_at(*i))
                .map(|(_, m)| *m)
                .fold(to, |a, m| {
                    if (m - to) * heading < 0.0 && (m - a) * heading < 0.0 {
                        m
                    } else {
                        a
                    }
                });
            let middle = f64::midpoint(self.here, next);
            self.turn_to(self.way.face(middle, heading));
            let far = (next - self.here).abs();
            if self.way.gaps.get(self.way.stretch(middle)) == Some(&true) {
                self.rest(PetAct::Crouch, CROUCH);
                self.push(PetAct::Air, air_time(far), next, self.face);
                self.rest(PetAct::Land, LAND);
            } else {
                self.push(PetAct::Walk, walk_time(far, self.speed), next, self.face);
            }
        }
    }

    /// Whether a walk is cut at waypoint `i`: at the edge of a gap, and where the path doubles
    /// back so that the pet has to turn.
    fn stops_at(&self, i: usize) -> bool {
        let gap = |k: usize| self.way.gaps.get(k).copied().unwrap_or(false);
        let across = |k: usize| self.way.points[k + 1][0] - self.way.points[k][0];
        if i == 0 || i + 1 >= self.way.points.len() {
            return true;
        }
        gap(i - 1) || gap(i) || across(i - 1) * across(i) < 0.0
    }
}

/// How a mood spends its time: the chance of a look round, a sit and a nap at each stop, and
/// how long the stops are.
const fn habits(mood: super::PetMood) -> (f64, f64, f64, f64) {
    use super::PetMood as M;
    match mood {
        M::Calm => (0.4, 0.3, 0.12, 1.0),
        M::Playful => (0.4, 0.15, 0.04, 0.55),
        M::Curious => (0.65, 0.2, 0.05, 0.8),
        M::Sleepy => (0.2, 0.3, 0.4, 1.5),
    }
}

/// One chapter of a life: exactly [`CHAPTER`] seconds, from standing at home to standing at
/// home, looking the same way.
fn chapter(cfg: &PetConfig, way: &Way, speed: f64, number: u64) -> Vec<Step> {
    let home = way.footing(cfg.home() * way.length());
    let face = way.face(home, if cfg.home() > 0.5 { -1.0 } else { 1.0 });
    let mut day = Diary {
        way,
        speed: speed.max(1e-3),
        steps: Vec::new(),
        here: home,
        face,
        time: 0.0,
    };
    let mut dice = Dice::new(number.wrapping_mul(0x5851_F42D_4C95_7F2D) ^ 0x9E37);
    let (looks, sits, naps, long) = habits(cfg.mood);
    let walks = speed > 0.0 && way.length() > 0.05;
    let mut trick = dice.between(18.0, 45.0);
    let mut greet = dice.between(30.0, 100.0);
    let mut nap = dice.between(20.0, 60.0);
    day.rest(PetAct::Look, dice.between(1.2, 2.4));
    // Time kept back at the end for the way home and a last look round.
    while day.time + day.trip(day.here, home) + 30.0 < CHAPTER {
        if walks {
            let far = dice.between(0.15, 0.6) * way.length();
            let side = if dice.chance(0.5) { far } else { -far };
            let mut to = way.footing(day.here + side);
            if (to - day.here).abs() < 0.08 * way.length() {
                to = way.footing(day.here - side);
            }
            let room = CHAPTER - 30.0 - day.time - day.trip(to, home);
            if day.trip(day.here, to) < room {
                day.go(to);
            }
        }
        if day.time > trick {
            day.rest(PetAct::Stand, 0.6);
            day.rest(PetAct::Trick, 3.6);
            trick = day.time + dice.between(40.0, 85.0);
        }
        let u = dice.between(0.0, 1.0);
        if u < naps && day.time > nap {
            day.rest(PetAct::Sit, 1.6);
            day.rest(PetAct::Nap, dice.between(9.0, 16.0) * long);
            day.rest(PetAct::Sit, 1.2);
            nap = day.time + 45.0;
        } else if u < naps + sits {
            day.rest(PetAct::Sit, dice.between(4.0, 9.0) * long);
        } else if u < naps + sits + looks {
            day.rest(PetAct::Look, dice.between(2.0, 5.0) * long);
        } else {
            day.rest(PetAct::Stand, dice.between(1.0, 2.5) * long);
        }
        if day.time > greet {
            day.rest(PetAct::Greet, 2.8);
            greet = day.time + dice.between(60.0, 120.0);
        }
    }
    if walks {
        day.go(home);
    }
    day.turn_to(face);
    let left = CHAPTER - day.time;
    day.rest(PetAct::Look, left.max(0.0));
    day.steps
}

/// The path walked to its end, back past home to its start and home again, with a rest at each
/// end: the Walk pose.
fn beat(cfg: &PetConfig, way: &Way, speed: f64) -> Vec<Step> {
    let home = way.footing(cfg.home() * way.length());
    let mut day = Diary {
        way,
        speed,
        steps: Vec::new(),
        here: home,
        face: way.face(home, 1.0),
        time: 0.0,
    };
    for end in [way.length(), 0.0] {
        day.go(end);
        day.rest(PetAct::Look, super::PATROL_DWELL);
    }
    day.go(home);
    day.steps
}

/// The act and what it was before `t` seconds into `steps`, which start again when they end.
fn during(way: &Way, steps: &[Step], speed: f64, t: f64) -> PetMoment {
    let all: f64 = steps.iter().map(|s| s.lasts).sum();
    let mut t = t.rem_euclid(all.max(1e-6));
    let mut at = steps.len() - 1;
    for (i, s) in steps.iter().enumerate() {
        if t < s.lasts || i + 1 == steps.len() {
            at = i;
            break;
        }
        t -= s.lasts;
    }
    let s = steps[at];
    let before = steps[(at + steps.len() - 1) % steps.len()].act;
    let t = t.min(s.lasts);
    let far = (s.to - s.from).abs();
    let along = match s.act {
        PetAct::Walk => walked(far, speed, t),
        PetAct::Air => far * (t / s.lasts),
        _ => 0.0,
    };
    let u = if s.act == PetAct::Air {
        t / s.lasts
    } else {
        0.0
    };
    let d = s.from + along * (s.to - s.from).signum();
    let turned = smooth(t / TURN);
    place(
        way,
        d,
        PetMoment {
            progress: 0.0,
            at: [0.0; 2],
            slope: 0.0,
            facing: s.face[0] + (s.face[1] - s.face[0]) * turned,
            act: s.act,
            since: t,
            left: s.lasts - t,
            before,
            walked: along,
            stretch: far,
            height: 4.0 * air_top(far) * u * (1.0 - u),
        },
    )
}

fn place(way: &Way, d: f64, moment: PetMoment) -> PetMoment {
    let runs = way.runs(d);
    // The lean of the line itself, whichever way along it the path runs.
    let slope = if runs[0].abs() < 1e-6 {
        0.0
    } else {
        (runs[1] / runs[0]).atan()
    };
    let long = way.length();
    PetMoment {
        progress: if long > 1e-9 { d / long } else { 0.0 },
        at: way.point(d),
        slope,
        ..moment
    }
}

impl PetConfig {
    fn home(&self) -> f64 {
        if self.position.is_finite() {
            self.position.clamp(0.0, 1.0)
        } else {
            0.5
        }
    }

    /// How fast a new pet goes, in shorter sides of its picture a second: the set speed at the
    /// mood's pace, measured so that a pet goes as many of its own lengths a second on a door
    /// as on a wall. Never faster than it can put its feet.
    #[must_use]
    pub fn stroll(&self) -> f64 {
        let set = if self.patrol.is_finite() {
            self.patrol.clamp(0.0, MAX_PATROL)
        } else {
            0.0
        };
        set * WIDTH * self.mood.pace()
    }

    /// What a new pet does at frame-clock time `t` on a picture `aspect` times as wide as it is
    /// high. In the pose [`PetPose::Roam`] it lives by itself; every other pose is kept.
    #[must_use]
    pub fn moment(&self, t: f64, aspect: f64) -> PetMoment {
        let t = if t.is_finite() { t } else { 0.0 };
        let way = Way::of(self, aspect);
        let speed = self.stroll();
        let act = match self.pose {
            PetPose::Roam => {
                let number = t.div_euclid(CHAPTER);
                let steps = chapter(self, &way, speed, number as i64 as u64);
                return during(&way, &steps, speed, t.rem_euclid(CHAPTER));
            }
            PetPose::Walk if speed > 0.0 && way.length() > 1e-6 => {
                return during(&way, &beat(self, &way, speed), speed, t);
            }
            PetPose::Walk => PetAct::Walk,
            PetPose::Idle => PetAct::Look,
            PetPose::Sit => PetAct::Sit,
            PetPose::Sleep => PetAct::Nap,
            PetPose::Greet => PetAct::Greet,
            PetPose::Leap => return self.jump(&way, t),
        };
        let home = way.footing(self.home() * way.length());
        // On the spot it walks as if at its own speed, or a gentle one when it has none.
        let on = if speed > 0.0 { speed } else { 0.14 };
        let walking = act == PetAct::Walk;
        place(
            &way,
            home,
            PetMoment {
                progress: 0.0,
                at: [0.0; 2],
                slope: 0.0,
                facing: way.face(home, if self.home() > 0.5 { -1.0 } else { 1.0 }),
                act,
                since: t.abs() + 10.0,
                left: 60.0,
                before: act,
                walked: if walking { t.abs() * on } else { 0.0 },
                stretch: if walking { f64::INFINITY } else { 0.0 },
                height: 0.0,
            },
        )
    }

    /// A jump on the spot, again and again: the Leap pose.
    fn jump(&self, way: &Way, t: f64) -> PetMoment {
        let home = way.footing(self.home() * way.length());
        let face = way.face(home, if self.home() > 0.5 { -1.0 } else { 1.0 });
        let air = air_time(0.35);
        let step = |act, lasts| Step {
            act,
            lasts,
            from: home,
            to: home,
            face: [face; 2],
        };
        let steps = [
            step(PetAct::Crouch, CROUCH),
            step(PetAct::Air, air),
            step(PetAct::Land, LAND),
            step(PetAct::Stand, JUMP_EVERY - CROUCH - air - LAND),
        ];
        let mut moment = during(way, &steps, 0.1, t);
        if moment.act == PetAct::Air {
            let u = moment.since / air;
            moment.height = 4.0 * 0.16 * u * (1.0 - u);
        }
        moment
    }
}
