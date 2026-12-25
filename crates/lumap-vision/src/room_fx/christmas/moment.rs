//! When the lights are on: they come on one after another as the effect starts, and in the big
//! moment go dark for a breath before the star catches, the light runs down the tree and out
//! along every string, and it snows gold. It comes on a press, now and then by itself, and at
//! midnight on Christmas Eve.

#![allow(clippy::unnecessary_wraps)]
use super::super::fx_kit::BigMoments;
use super::canvas::smooth;

/// Seconds between two moments nobody asked for, at the least and the most.
const LEAST: f32 = 300.0;
const MOST: f32 = 600.0;
/// A press while the lights still run waits until they are all on, this long after the last.
const RUNS: f32 = 14.0;
/// How long a moment lasts with its gold snow.
const LASTS: f32 = 34.0;
/// When the star catches, the tree begins and the strings follow, in seconds after the press.
const STAR: f32 = 2.45;
const TREE: f32 = 2.95;
const STRINGS: f32 = 5.0;
/// How long the light takes down the tree, and how fast it runs along a string (in pixels of
/// a frame 360 high).
const DOWN: f32 = 2.3;
const RUN: f32 = 170.0;
/// How long after midnight it is still midnight, in seconds.
const MIDNIGHT: f64 = 120.0;

/// The date and time by the computer's clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// Year, month (1 to 12) and day (1 to 31).
    pub date: (i32, u32, u32),
    /// Seconds since local midnight.
    pub seconds: f64,
}

/// Which light is asked about.
#[derive(Debug, Clone, Copy)]
pub(super) enum Where {
    /// On the tree, this share of the way down.
    Tree(f32),
    /// On a string, this far from the star along it.
    String(f32),
}

/// The state of the lights.
#[derive(Debug, Clone)]
pub(super) struct Timeline {
    moments: BigMoments,
    /// Seconds since it started, and since the moment that runs did.
    woke: f32,
    since: Option<f32>,
    /// One was asked for while another ran.
    waits: bool,
    /// It is late: the moment comes without its flare.
    soft: bool,
    /// It was Christmas Eve on the last frame.
    eve: bool,
    gold: f32,
}

impl Timeline {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            moments: BigMoments::new(seed, LEAST, MOST),
            woke: 0.0,
            since: None,
            waits: false,
            soft: false,
            eve: false,
            gold: 0.0,
        }
    }

    /// Moves it on by `dt` seconds. `hit` is the frame's beat or a person's call; in `quiet`
    /// only a person or midnight brings the moment. True on the frame one starts.
    pub(super) fn step(&mut self, dt: f32, hit: f32, clock: Option<Clock>, quiet: bool) -> bool {
        self.woke += dt;
        let called = hit > 1.0;
        let came = self.moments.step(dt, hit);
        let midnight = self.midnight(clock);
        self.waits |= midnight || called || (came && !quiet && self.since.is_none());
        if let Some(q) = &mut self.since {
            *q += dt;
            if *q > LASTS {
                self.since = None;
            }
        }
        let starts = self.waits && self.since.is_none_or(|q| q >= RUNS);
        if starts {
            self.waits = false;
            self.since = Some(0.0);
            self.soft = quiet;
        }
        let gold = self.since.is_some_and(|q| q > 3.2 && q < LASTS - 8.0);
        let toward = if gold { 1.0 } else { 0.0 };
        self.gold += (toward - self.gold) * (1.0 - (-dt / 1.6).exp());
        starts
    }

    /// Whether Christmas Eve has just turned into Christmas, seen from here.
    fn midnight(&mut self, clock: Option<Clock>) -> bool {
        let Some(clock) = clock else {
            return false;
        };
        let was = self.eve;
        self.eve = (clock.date.1, clock.date.2) == (12, 24);
        was && (clock.date.1, clock.date.2) == (12, 25) && clock.seconds < MIDNIGHT
    }

    /// Whether the lights are all on and nothing happens.
    pub(super) fn calm(&self) -> bool {
        self.woke > 8.0 && self.since.is_none()
    }

    /// How bright the light at `at` is: 0 out, 1 on, a little over 1 as it catches. `own` (0 to
    /// 1) is when its turn to go out comes.
    pub(super) fn power(&self, own: f32, at: Where) -> f32 {
        let wake = match at {
            Where::Tree(down) => 0.6 + DOWN * down,
            Where::String(far) => 2.6 + far / RUN,
        };
        let woken = smooth(0.0, 0.3, self.woke - wake);
        let Some(q) = self.since else {
            return woken;
        };
        if q < STAR {
            return woken * (1.0 - smooth(own * 0.9, own * 0.9 + 0.45, q));
        }
        let on = match at {
            Where::Tree(down) => TREE + DOWN * down,
            Where::String(far) => STRINGS + far / RUN,
        };
        self.catches(q - on, 0.35)
    }

    /// How bright the star is.
    pub(super) fn star(&self) -> f32 {
        let woken = smooth(0.1, 0.9, self.woke);
        match self.since {
            None => woken,
            Some(q) if q < STAR => woken * (1.0 - smooth(0.5, 1.3, q)),
            Some(q) => self.catches(q - STAR, 0.8),
        }
    }

    /// A light `e` seconds after it caught: up at once, a flare that dies away, then on.
    fn catches(&self, e: f32, flare: f32) -> f32 {
        if e <= 0.0 {
            return 0.0;
        }
        let much = if self.soft { 0.2 } else { 0.95 };
        let settles = 1.0 - smooth(LASTS - STRINGS - 14.0, LASTS - STRINGS - 8.0, e);
        let over = much * (-e / flare).exp() + 0.12 * (-e / 9.0).exp() * settles;
        (1.0 + over) * smooth(0.0, 0.2, e)
    }

    /// How much of the light that belongs to no lamp is there: the snow's, the ice's.
    pub(super) fn dusk(&self) -> f32 {
        self.since.map_or(1.0, |q| {
            0.10 + 0.90 * (1.0 - smooth(0.2, 1.4, q)).max(smooth(3.0, 8.0, q))
        })
    }

    /// How golden the snow is.
    pub(super) fn gold(&self) -> f32 {
        self.gold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn on(eve: (u32, u32), seconds: f64) -> Option<Clock> {
        Some(Clock {
            date: (2026, eve.0, eve.1),
            seconds,
        })
    }

    #[test]
    fn midnight_on_christmas_eve_brings_it_once_and_no_other_night_does() {
        let mut t = Timeline::new(1);
        assert!(!t.step(DT, 0.0, on((12, 24), 86_399.0), true));
        assert!(
            t.step(DT, 0.0, on((12, 25), 0.1), true),
            "even in the quiet"
        );
        let mut again = 0;
        for i in 0..1_200 {
            let clock = on((12, 25), 0.2 + f64::from(i) / 30.0);
            again += u32::from(t.step(DT, 0.0, clock, true));
        }
        assert_eq!(again, 0);
        // A room switched on on Christmas morning, or on another night, has no midnight.
        for (before, after, at) in [
            ((12, 25), (12, 25), 3.0),
            ((12, 23), (12, 24), 0.1),
            ((12, 31), (1, 1), 0.1),
            ((12, 24), (12, 25), 30_000.0),
        ] {
            let mut t = Timeline::new(1);
            t.step(DT, 0.0, on(before, 0.0), false);
            assert!(
                !t.step(DT, 0.0, on(after, at), false),
                "{before:?} {after:?}"
            );
        }
    }

    #[test]
    fn a_press_goes_dark_then_star_then_tree_then_strings() {
        let mut t = Timeline::new(1);
        for _ in 0..900 {
            assert!(!t.step(DT, 0.0, None, false));
        }
        assert!(t.power(0.5, Where::String(900.0)) > 0.99 && t.calm());
        assert!(t.step(DT, 1.001, None, false));
        let mut order = [f32::INFINITY; 4];
        let mut darkest = f32::INFINITY;
        for i in 1..450 {
            t.step(DT, 0.0, None, false);
            let q = i as f32 * DT;
            let lit = [
                t.star(),
                t.power(0.5, Where::Tree(0.1)),
                t.power(0.5, Where::Tree(0.95)),
                t.power(0.5, Where::String(600.0)),
            ];
            if q > 1.5 && q < 2.4 {
                darkest = darkest.min(lit.iter().fold(0.0, |a, b| a.max(*b)));
            }
            for (o, v) in order.iter_mut().zip(lit) {
                if q > 2.4 && v > 0.5 {
                    *o = o.min(q);
                }
            }
        }
        assert!(darkest < 0.001, "a breath of dark: {darkest}");
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        assert!(order[3] < 10.0);
        assert!(t.gold() > 0.95, "and it snows gold");
    }

    #[test]
    fn a_hammered_button_never_makes_a_flicker() {
        let mut t = Timeline::new(1);
        let starts: Vec<u32> = (0..1_800)
            .filter(|_| t.step(DT, 1.001, None, false))
            .collect();
        assert!(starts.windows(2).all(|w| w[1] - w[0] >= 419), "{starts:?}");
        assert!(starts.len() >= 4);
    }
}
