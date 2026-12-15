//! Changing one cue of a list that runs itself while every other cue keeps its time.
//!
//! A cue has no time of its own: it goes when the follow times of the cues before it add up to
//! it ([`start_times`]). So putting a cue in, taking one out or giving one longer would move
//! everything after it off the music. Here the change is made to cues that each know their time,
//! and the follow times are written back from those ([`edit_timeline`]): the cue before a gap
//! gets the gap, and a cue that is put in takes its time from the part it goes in.
//!
//! The timeline is as much of a list as runs by itself from its first cue, up to the first cue
//! that waits for GO. What comes after it has no time, and a list that waits after its first cue
//! has no timeline: nothing here touches either.

use crate::cues::{follow_wait, part_after, part_of, start_times, Cue};

/// Two times on the timeline closer than this are the same moment.
pub(crate) const EPS: f64 = 1e-6;
/// What a cue that is put in keeps clear of the parts round it, in seconds: less could not be
/// seen.
pub const ROOM: f64 = 0.5;
/// A cue stored while the show plays goes on the beat when a bar starts this close, in seconds.
pub const NEAR_BAR: f64 = 0.5;
/// How close a bar has to be for a cue that has no moment of its own: any will do.
pub const ANY_BAR: f64 = f64::INFINITY;

/// A cue and when it goes, in seconds from the first cue's GO.
#[derive(Debug, Clone, PartialEq)]
pub struct Timed {
    /// Its time.
    pub at: f64,
    /// The cue.
    pub cue: Cue,
}

/// True when `cues` go on by themselves from the first to at least the second.
#[must_use]
pub fn runs_itself(cues: &[Cue]) -> bool {
    start_times(cues).len() > 1
}

/// When a list that loops comes round to its first cue again. `None` for a list that ends.
#[must_use]
pub fn loop_end(cues: &[Cue]) -> Option<f64> {
    let times = start_times(cues);
    if times.len() != cues.len() {
        return None;
    }
    Some(times.last()? + follow_wait(cues.last()?)?)
}

/// Changes the cues on the timeline with `f` and writes the follow times back, so every cue goes
/// at the time it has after `f`. `f` may put cues in, take them out and change their times, in
/// any order; cues at the same time stay in the order it leaves them. The earliest opens the
/// show, whatever time it had. The last waits for GO, unless the list loops: then it leads
/// round at the time it did. False, with nothing changed, when the list does not run itself.
pub fn edit_timeline(cues: &mut Vec<Cue>, f: impl FnOnce(&mut Vec<Timed>)) -> bool {
    let times = start_times(cues);
    if times.len() < 2 {
        return false;
    }
    let end = loop_end(cues);
    let rest = cues.split_off(times.len());
    let mut run: Vec<Timed> = times
        .into_iter()
        .zip(cues.drain(..))
        .map(|(at, cue)| Timed { at, cue })
        .collect();
    f(&mut run);
    run.sort_by(|a, b| a.at.total_cmp(&b.at));
    if let Some(first) = run.first_mut() {
        first.at = 0.0;
    }
    for k in 0..run.len() {
        let next = run.get(k + 1).map(|n| n.at).or(end);
        let Timed { at, cue } = &mut run[k];
        match next {
            Some(next) => set_wait(cue, next - *at),
            None => cue.follow_seconds = None,
        }
    }
    cues.extend(run.into_iter().map(|t| t.cue).chain(rest));
    true
}

/// Gives a cue its follow time. One already right to within [`EPS`] keeps its bits, so an edit
/// leaves the cues it does not concern exactly as they are.
pub(crate) fn set_wait(cue: &mut Cue, wait: f64) {
    let wait = wait.max(0.0);
    if cue.follow_seconds.is_none_or(|f| (f - wait).abs() > EPS) {
        cue.follow_seconds = Some(wait);
    }
}

/// The moment for a cue wanted at about `at` in the part that runs from `from` to `to`: on the
/// nearest bar when one is within `near` seconds, and never so close to either end that the cue
/// or the one before it could not be seen. In a part too short for that, half way.
#[must_use]
pub fn settle(at: f64, from: f64, to: f64, near: f64, bars: &[f64]) -> f64 {
    let (first, last) = (from + ROOM, to - ROOM);
    if first > last || !at.is_finite() {
        return f64::midpoint(from, to);
    }
    let fits = |t: f64| (first..=last).contains(&t);
    let bar = bars
        .iter()
        .copied()
        .filter(|b| fits(*b))
        .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()));
    match bar {
        Some(bar) if (bar - at).abs() <= near || !fits(at) => bar,
        _ => at.clamp(first, last),
    }
}

/// Puts `cue` on the timeline at about `at` (see [`settle`]), leading on to what came next.
/// Where the part it goes in ends with a wait for GO, the show still waits there: after the new
/// cue now. Returns its index; `None`, with nothing changed, when the list does not run itself or
/// is over by then.
pub fn insert(
    cues: &mut Vec<Cue>,
    mut cue: Cue,
    at: f64,
    near: f64,
    bars: &[f64],
) -> Option<usize> {
    let times = start_times(cues);
    if times.len() < 2 {
        return None;
    }
    // The part that is up then, and the one after it.
    let up = (0..times.len()).rfind(|i| !cues[*i].is_hit() && times[*i] <= at);
    let from = up.map_or(0.0, |i| times[i]);
    let next = (0..times.len()).find(|i| !cues[*i].is_hit() && times[*i] > from.max(at));
    let to = next.map(|i| times[i]).or_else(|| loop_end(cues))?;
    let at = settle(at, from, to, near, bars);
    cue.follow_seconds = None;
    if let (Some(up), false) = (up, cue.is_hit()) {
        cue.wait_for_go = std::mem::take(&mut cues[up].wait_for_go);
    }
    let id = cue.id.clone();
    edit_timeline(cues, |run| {
        // Before a hit at the same moment, after the part it goes in.
        let part = run.iter().rposition(|t| !t.cue.is_hit() && t.at <= at);
        let i = run.partition_point(|t| t.at + EPS < at);
        run.insert(i.max(part.map_or(0, |p| p + 1)), Timed { at, cue });
    });
    cues.iter().position(|c| c.id == id)
}

/// What a cue that follows another waits when no bar is known, in seconds: a bar at 120 beats a
/// minute.
const BAR: f64 = 2.0;

/// Puts `cue` on the timeline in the same part of the show as cue `index`, a bar later (half way
/// to the next part when that comes first). Returns its index; `None`, with nothing changed,
/// when cue `index` has no time or nothing on the timeline comes after its part.
pub fn insert_after(cues: &mut Vec<Cue>, cue: Cue, index: usize, bars: &[f64]) -> Option<usize> {
    let times = start_times(cues);
    if times.len() < 2 {
        return None;
    }
    let at = *times.get(index)?;
    let next = part_after(cues, index).and_then(|k| times.get(k).copied());
    let next = next.or_else(|| loop_end(cues))?;
    let bar = bars.iter().copied().find(|b| *b >= at + ROOM);
    let later = bar.unwrap_or(at + BAR);
    let at = if later < next {
        later
    } else {
        f64::midpoint(at, next)
    };
    insert(cues, cue, at, ANY_BAR, bars)
}

/// Takes cue `index` out. The cue before it gets its time; when it was the first, the next one
/// opens the show. A list that ended with it ends with the cue before, which then waits for GO.
/// Where the show waited for GO at its end, it still does.
pub fn remove(cues: &mut Vec<Cue>, index: usize) -> Option<Cue> {
    if index >= cues.len() {
        return None;
    }
    let mut gone = None;
    let timed = index < start_times(cues).len()
        && edit_timeline(cues, |run| gone = Some(run.remove(index).cue));
    let Some(gone) = gone.filter(|_| timed) else {
        return Some(cues.remove(index));
    };
    let before = index.checked_sub(1).and_then(|i| part_of(cues, i));
    if let (Some(before), true, false) = (before, gone.wait_for_go, gone.is_hit()) {
        cues[before].wait_for_go = gone.follow_seconds.is_some();
    }
    Some(gone)
}

/// Moves cue `index` of the timeline to `at` seconds, as far as the parts of the show before and
/// after it let it go. Returns the time it has then; `None`, with nothing changed, for the first
/// cue (it opens the show) and for one that has no time.
pub fn retime(cues: &mut Vec<Cue>, index: usize, at: f64) -> Option<f64> {
    let (from, to) = reach(cues, index)?;
    if !at.is_finite() {
        return None;
    }
    let at = at.clamp(from, to);
    edit_timeline(cues, |run| run[index].at = at).then_some(at)
}

/// How early and how late cue `index` can go: between the parts of the show before and after it
/// (for a hit, inside its own part). `None` for the first cue and for one that has no time.
#[must_use]
pub fn reach(cues: &[Cue], index: usize) -> Option<(f64, f64)> {
    let times = start_times(cues);
    if index == 0 || index >= times.len() {
        return None;
    }
    let part = |k: &usize| !cues[*k].is_hit();
    let from = (0..index).rev().find(part).map_or(0.0, |k| times[k]);
    let to = (index + 1..times.len()).find(part).map(|k| times[k]);
    Some((from, to.or_else(|| loop_end(cues)).unwrap_or(f64::MAX)))
}

/// Moves the cue at `from` in the list to `to`. On the timeline it goes between the parts that
/// are round that place, at a bar near the middle, and the cue before its old place gets the
/// time it had. Moved to the front it opens the show, and what opened it goes on the way to the
/// part after. Moved past the timeline's last cue it waits for GO. Returns its index; `None`,
/// with nothing changed, when neither place is on a timeline.
pub fn move_to(cues: &mut Vec<Cue>, from: usize, to: usize, bars: &[f64]) -> Option<usize> {
    let times = start_times(cues);
    let n = times.len();
    if n < 2 || from == to || from.max(to) >= cues.len() || from.min(to) >= n {
        return None;
    }
    let end = loop_end(cues);
    let id = cues[from].id.clone();
    // The cues that stay, and the moved one's place among them.
    let others: Vec<(f64, bool)> = (0..n)
        .filter(|k| *k != from)
        .map(|k| (times[k], cues[k].is_hit()))
        .collect();
    if to >= others.len() && end.is_none() {
        let mut cue = remove(cues, from)?;
        cue.follow_seconds = None;
        cues.insert(to, cue);
        return Some(to);
    }
    let old = times.get(from).copied();
    let hit = cues[from].is_hit();
    let part = |(at, is_hit): &(f64, bool)| (hit || !is_hit).then_some(*at);
    let after = others[to.max(1)..].iter().find_map(part).or(end).or(old);
    let last = others[others.len() - 1].0;
    let after = after.unwrap_or(last);
    let half_way = |before: f64| settle(f64::midpoint(before, after), before, after, ANY_BAR, bars);
    let before = others[..to].iter().rev().find_map(part).unwrap_or(0.0);
    // What opened the show goes later when the moved cue opens it.
    let opened = (to == 0).then(|| {
        if others.len() == 1 && end.is_none() {
            after
        } else {
            half_way(0.0)
        }
    });
    let at = if to == 0 { 0.0 } else { half_way(before) };
    let outside = (from >= n).then(|| cues.remove(from));
    edit_timeline(cues, |run| {
        let mut cue = match outside {
            Some(cue) => cue,
            None => run.remove(from).cue,
        };
        cue.follow_seconds = None;
        if let Some(later) = opened {
            run[0].at = later;
        }
        run.insert(to, Timed { at, cue });
    });
    cues.iter().position(|c| c.id == id)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
