//! Quick sideways swipes, and how fast a hand moves.
//!
//! A swipe has a beginning, a direction and an end: an open hand that rests, moves sideways at
//! once and quickly, and stops. A hand that swings past, that comes in at one side and leaves at
//! the other, or that reaches for something makes none. It is told when it ends, which is when
//! the person who made it expects something to happen. All lengths are in palms, wrist to
//! knuckles, so nothing depends on how far the hand is from the camera.

use lumap_core::Vec2;
use std::collections::VecDeque;

/// Seconds a hand's speed is measured over: long enough that the points' shiver is none.
const SPEED_OVER: f64 = 0.2;
/// The hand rests this long, in seconds, before it can swipe.
const REST: f64 = 0.12;
/// It has set off when one step is quicker than this many palms a second...
const SETS_OFF: f64 = 3.0;
/// ...no longer than this after it rested, in seconds.
const FROM_REST: f64 = 0.35;
/// A swipe gets at least this quick, in palms a second...
const PEAK: f64 = 8.0;
/// ...goes at least this far, in palms, and at most...
const LONG: f64 = 1.8;
const LONGEST: f64 = 9.0;
/// ...at least this many times further sideways than up or down...
const STRAIGHT: f64 = 2.0;
/// ...and takes no longer than this, in seconds, from the rest before it.
const WITHIN: f64 = 0.7;
/// It ends when the hand is slower than this part of its quickest.
const ENDS: f64 = 0.45;
/// Seconds after a quick movement in which none begins: the hand comes back.
const QUIET: f64 = 0.8;

/// Where the hand was in one picture.
#[derive(Debug, Clone, Copy)]
struct Step {
    t: f64,
    at: Vec2,
    palm: f64,
}

/// Where a hand was in the last few pictures.
#[derive(Debug, Clone, Default)]
pub(crate) struct Moves(VecDeque<Step>);

impl Moves {
    /// Adds where the middle of the palm is at `t`; the same time again is ignored.
    pub(crate) fn push(&mut self, t: f64, at: Vec2, palm: f64) {
        if self.0.back().is_some_and(|last| t <= last.t) {
            return;
        }
        self.0.push_back(Step { t, at, palm });
        while self.0.len() > 2 && self.0.front().is_some_and(|s| s.t < t - SPEED_OVER - 1e-6) {
            self.0.pop_front();
        }
    }

    /// How fast the hand moves, in palms a second: the later half of its places against the
    /// earlier, so that one misread picture says little. `None` until two pictures showed it.
    pub(crate) fn speed(&self) -> Option<f64> {
        let half = (self.0.len() / 2).max(1);
        let palm = self.0.back()?.palm;
        let mean = |first: usize| {
            let steps = self.0.iter().skip(first).take(half);
            let sum = steps.fold((0.0, Vec2::ZERO), |(t, at), s| (t + s.t, at + s.at));
            let share = 1.0 / half as f64;
            (sum.0 * share, sum.1 * share)
        };
        let (then, from) = mean(0);
        let (now, to) = mean(self.0.len() - half);
        (now > then).then(|| to.distance(from) / (now - then) / palm)
    }

    /// The same over no more than `over` seconds, or from the picture before when they are
    /// further apart: quicker to say that the hand has stopped, and easier to fool.
    pub(crate) fn quick(&self, over: f64) -> Option<f64> {
        let now = self.0.back()?;
        let before = self.0.len().checked_sub(2)?;
        let recent = self.0.iter().position(|s| s.t >= now.t - over - 1e-6)?;
        let then = self.0[recent.min(before)];
        Some(now.at.distance(then.at) / (now.t - then.t) / now.palm)
    }

    /// How fast it went sideways from the picture before to the newest, in palms a second: to
    /// the right of the picture above nought.
    fn sideways(&self) -> Option<f64> {
        let mut newest = self.0.iter().rev();
        let (now, before) = (newest.next()?, newest.next()?);
        Some((now.at.x - before.at.x) / (now.t - before.t) / now.palm)
    }
}

/// A swipe under way.
#[derive(Debug, Clone, Copy)]
struct Going {
    since: f64,
    from: Vec2,
    /// 1 to the right of the picture, -1 to the left.
    way: f64,
    peak: f64,
    /// Pictures in which its fingers were not out.
    curled: u32,
}

/// Finds the swipes of one hand.
#[derive(Debug, Clone, Default)]
pub(crate) struct Swipes {
    /// Since when the hand rests...
    resting: Option<f64>,
    /// ...and when and where it last did, long enough to swipe from.
    rested: Option<(f64, Vec2)>,
    going: Option<Going>,
    quiet_until: f64,
}

impl Swipes {
    /// Nothing is under way any more.
    pub(crate) fn stop(&mut self) {
        (self.resting, self.rested, self.going) = (None, None, None);
    }

    /// Takes the newest picture, taken at `t`, where the hand is at the end of `moves`. `rests`
    /// says that it is open, held up and nearly still, and `out` that its fingers are out: a
    /// swiping hand stays open, but for one picture that is misread. Gives the way of a swipe that has just
    /// ended: 1 to the right of the picture, -1 to the left.
    pub(crate) fn update(
        &mut self,
        moves: &Moves,
        (rests, out): (bool, bool),
        t: f64,
    ) -> Option<f64> {
        let step = moves.sideways()?;
        let now = *moves.0.back()?;
        let mut going = match self.going {
            Some(going) => going,
            None => self.sets_off(step, &now, rests, t)?,
        };
        let forward = step * going.way;
        going.peak = going.peak.max(forward);
        going.curled += u32::from(!out);
        self.going = Some(going);
        let gone = (now.at - going.from) * (1.0 / now.palm);
        let far = gone.x * going.way;
        let too_much = t - going.since > WITHIN || far > LONGEST;
        if forward > ENDS * going.peak && !too_much {
            return None;
        }
        self.stop();
        if going.peak < PEAK {
            return None;
        }
        // Whether it was one or not, the hand comes back now, and that is none.
        self.quiet_until = t + QUIET;
        let meant = !too_much && going.curled <= 1 && far >= LONG && far >= STRAIGHT * gone.y.abs();
        meant.then_some(going.way)
    }

    /// The swipe that begins with this picture, if one does.
    fn sets_off(&mut self, step: f64, now: &Step, rests: bool, t: f64) -> Option<Going> {
        if step.abs() <= SETS_OFF {
            if rests {
                let since = *self.resting.get_or_insert(t);
                if t - since >= REST - 1e-6 && t >= self.quiet_until {
                    self.rested = Some((t, now.at));
                }
            } else {
                self.resting = None;
            }
            return None;
        }
        self.resting = None;
        let rested = self.rested.take().filter(|(at, _)| t - at <= FROM_REST);
        let Some((since, from)) = rested else {
            if step.abs() >= PEAK {
                self.quiet_until = t + QUIET;
            }
            return None;
        };
        Some(Going {
            since,
            from,
            way: step.signum(),
            peak: 0.0,
            curled: 0,
        })
    }
}
