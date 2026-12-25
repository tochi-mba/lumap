//! What moves in a widget, and until when: values that glide to what they became, words that
//! give way to other words, endings, and the moment the picture is at rest again.
//!
//! A widget is drawn whole each time and asks here how far along each change is; nothing is
//! kept in the widget itself. The first time a value is seen it simply is what it is, so a
//! picture drawn once (a render, a preview) shows how things are and not how they came to be.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Pictures a second while something moves.
pub const MOVING_FPS: f64 = 30.0;
/// How long a changed value takes to get where it is going, in seconds.
pub const CHANGE: f64 = 0.4;

/// Fast at first and slow to arrive: `1 - (1 - x)^3`.
#[must_use]
pub fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// One number the same for the same `value`.
pub(crate) fn mark_of(value: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// What is remembered of one thing that can change.
#[derive(Debug, Clone, Default)]
struct Kept {
    /// What it is now: a number, words, or the mark of anything else.
    to: f32,
    words: String,
    mark: u64,
    /// What it was before the last change.
    from: f32,
    words_before: String,
    /// When it last changed; `None` for something that never has.
    at: Option<f64>,
    /// Asked for in the picture being drawn.
    seen: bool,
}

/// The changes under way in one widget.
#[derive(Debug, Clone, Default)]
pub struct Motion {
    now: f64,
    until: f64,
    wake: Option<f64>,
    kept: HashMap<u64, Kept>,
}

impl Motion {
    /// Starts a picture at `now`, in seconds.
    pub(crate) fn begin(&mut self, now: f64) {
        if now < self.now {
            // The show went back to an earlier moment: what was changing has changed.
            for k in self.kept.values_mut() {
                k.at = None;
            }
        }
        self.now = now;
        self.until = f64::MIN;
        self.wake = None;
        for k in self.kept.values_mut() {
            k.seen = false;
        }
    }

    /// Ends the picture: what it did not ask about is forgotten.
    pub(crate) fn end(&mut self) {
        self.kept.retain(|_, k| k.seen);
    }

    /// Whether the picture drawn last has to be drawn again at `t`: something is still moving
    /// and its next picture is due, it has just come to rest, or a moment asked for has come.
    pub(crate) fn due(&self, t: f64) -> bool {
        let picture = |t: f64| (t * MOVING_FPS + 1e-6).floor();
        t < self.now
            || (self.now < self.until && (t >= self.until || picture(t) > picture(self.now)))
            || self.wake.is_some_and(|w| t >= w)
    }

    /// Something moves until `t`: the widget is drawn [`MOVING_FPS`] times a second until then,
    /// once more when it is there, and then rests.
    pub(crate) fn moving_until(&mut self, t: f64) {
        self.until = self.until.max(t);
    }

    /// Draws the widget again at `t` whatever else happens (the start of a fade, midnight).
    pub(crate) fn wake_at(&mut self, t: f64) {
        if t > self.now {
            self.wake = Some(self.wake.map_or(t, |w| w.min(t)));
        }
    }

    /// How far into a change of `secs` seconds that began at `at` it is, 0 to 1; `None` once it
    /// is over.
    fn through(&mut self, at: Option<f64>, secs: f64) -> Option<f32> {
        let at = at?;
        let x = (self.now - at) / secs.max(1e-3);
        if !(0.0..1.0).contains(&x) {
            return None;
        }
        self.moving_until(at + secs);
        Some(x as f32)
    }

    fn kept(&mut self, key: u64, first: impl FnOnce() -> Kept) -> &mut Kept {
        let k = self.kept.entry(key).or_insert_with(first);
        k.seen = true;
        k
    }

    /// `target`, reached over `secs` seconds each time it changes, from wherever it was.
    pub(crate) fn eased(&mut self, key: u64, target: f32, secs: f64) -> f32 {
        let k = self.kept(key, || Kept {
            to: target,
            ..Kept::default()
        });
        let (from, to, at) = (k.from, k.to, k.at);
        let x = self.through(at, secs);
        let here = x.map_or(to, |x| from + (to - from) * ease_out(x));
        if (target - to).abs() <= f32::EPSILON * target.abs().max(1.0) {
            return here;
        }
        let now = self.now;
        let k = self.kept(key, Kept::default);
        k.from = here;
        k.to = target;
        k.at = Some(now);
        self.moving_until(now + secs);
        here
    }

    /// How far into a change of `secs` seconds `value` is, 0 to 1, since it last became
    /// something else; `None` when it has not changed, or that is over.
    pub(crate) fn changing(&mut self, key: u64, mark: u64, secs: f64) -> Option<f32> {
        let now = self.now;
        let k = self.kept(key, || Kept {
            mark,
            ..Kept::default()
        });
        if k.mark != mark {
            k.mark = mark;
            k.at = Some(now);
        }
        let at = k.at;
        self.through(at, secs)
    }

    /// How far into an ending of `secs` seconds it is, 0 to 1, since `done` came true; `None`
    /// before, after, and for something that was done when it was first seen.
    pub(crate) fn ending(&mut self, key: u64, done: bool, secs: f64) -> Option<f32> {
        let x = self.changing(key, u64::from(done), secs);
        x.filter(|_| done)
    }

    /// The words `words` had before they changed and how far the change is, while it lasts.
    pub(crate) fn swapped(&mut self, key: u64, words: &str, secs: f64) -> Option<(String, f32)> {
        let now = self.now;
        let k = self.kept(key, || Kept {
            words: words.to_string(),
            ..Kept::default()
        });
        if k.words != words {
            k.words_before = std::mem::replace(&mut k.words, words.to_string());
            k.at = Some(now);
        }
        let at = k.at;
        let x = self.through(at, secs)?;
        let before = self.kept.get(&key).map(|k| k.words_before.clone());
        before.map(|w| (w, x))
    }
}

/// How far, in whole pixels right and down, the picture stands from its place at `t` seconds: it
/// goes once round a small ellipse in eleven minutes, so no line burns into a panel or a lamp.
/// It starts at its place and is never further than a hundredth of the short side from it.
#[must_use]
pub fn drift(t: f64, short: f64) -> (i32, i32) {
    const ROUND: f64 = 660.0;
    if !t.is_finite() || !short.is_finite() {
        return (0, 0);
    }
    let reach = short * 0.006;
    let a = t.rem_euclid(ROUND) / ROUND * std::f64::consts::TAU;
    (
        (reach * a.sin()).round() as i32,
        (reach * 0.5 * (1.0 - a.cos())).round() as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_what_it_is_at_first_and_glides_when_it_changes() {
        let mut m = Motion::default();
        m.begin(10.0);
        assert!((m.eased(1, 0.8, CHANGE) - 0.8).abs() < 1e-6);
        m.end();
        assert!(!m.due(10.5), "nothing moves");
        m.begin(11.0);
        assert!((m.eased(1, 0.2, CHANGE) - 0.8).abs() < 1e-6, "sets off");
        assert!(!m.due(11.01) && m.due(11.05), "thirty times a second");
        m.begin(11.2);
        let half = m.eased(1, 0.2, CHANGE);
        assert!((half - (0.8 - 0.6 * 0.875)).abs() < 1e-3, "{half}");
        // Turned back half way: from where it is, with no jump.
        assert!((m.eased(1, 0.8, CHANGE) - half).abs() < 1e-6);
        m.begin(11.59);
        assert!(m.eased(1, 0.8, CHANGE) < 0.8);
        assert!(m.due(11.6), "one more picture when it is there");
        m.begin(11.61);
        assert!((m.eased(1, 0.8, CHANGE) - 0.8).abs() < 1e-6);
        assert!(!m.due(100.0), "and then it rests");
    }

    #[test]
    fn an_ending_is_told_once_when_it_comes_true() {
        let mut m = Motion::default();
        m.begin(0.0);
        assert_eq!(m.ending(1, false, 2.0), None);
        assert_eq!(m.ending(2, true, 2.0), None, "done before it was seen");
        m.begin(1.0);
        assert_eq!(m.ending(1, true, 2.0), Some(0.0));
        m.begin(2.0);
        assert_eq!(m.ending(1, true, 2.0), Some(0.5));
        m.begin(3.5);
        assert_eq!(m.ending(1, true, 2.0), None);
        m.begin(4.0);
        assert_eq!(m.ending(1, false, 2.0), None, "started again: no ending");
    }

    #[test]
    fn words_give_way_and_a_show_gone_back_is_at_rest() {
        let mut m = Motion::default();
        m.begin(5.0);
        assert_eq!(m.swapped(1, "one", 0.4), None);
        m.begin(6.0);
        assert_eq!(m.swapped(1, "two", 0.4), Some(("one".into(), 0.0)));
        assert!(m.due(1.0), "back in time: drawn again");
        m.begin(1.0);
        assert_eq!(m.swapped(1, "two", 0.4), None);
        // Something not asked about is forgotten, and new when it comes back.
        m.begin(2.0);
        m.end();
        m.begin(3.0);
        assert_eq!(m.swapped(1, "three", 0.4), None);
    }

    #[test]
    fn a_moment_asked_for_wakes_the_widget() {
        let mut m = Motion::default();
        m.begin(5.0);
        m.wake_at(9.0);
        m.wake_at(8.0);
        m.wake_at(4.0);
        assert!(!m.due(7.9) && m.due(8.0));
    }

    #[test]
    fn the_picture_drifts_slowly_round_and_comes_back() {
        assert_eq!(drift(0.0, 1080.0), (0, 0));
        assert_eq!(drift(660.0, 1080.0), (0, 0));
        assert_eq!(drift(165.0, 1080.0), (6, 3));
        assert_eq!(drift(3.5, 288.0), (0, 0));
        let mut last = drift(0.0, 1080.0);
        for s in 0..660 {
            let next = drift(f64::from(s), 1080.0);
            assert!((next.0 - last.0).abs() <= 1 && (next.1 - last.1).abs() <= 1);
            assert!(next.0.abs() <= 7 && (0..=7).contains(&next.1));
            last = next;
        }
    }
}
