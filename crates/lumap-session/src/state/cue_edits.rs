//! Changing the cue list. In a list that runs itself every edit leaves the other cues at their
//! times ([`lumap_core::timeline`]), so a made show stays on its music while it is worked on,
//! playing or not.

use super::Editor;
use lumap_core::autoshow::{Score, MAX_SECONDS};
use lumap_core::cues::{capture, part_after, part_of, start_times, Cue};
use lumap_core::project::Project;
use lumap_core::soundtrack::clock;
use lumap_core::timeline::{self, Timed, NEAR_BAR};

/// Two times closer than this are the same.
const SAME: f64 = 1e-5;

/// What a cue is called: its name, or its id when it has none.
fn title(cue: &Cue) -> &str {
    if cue.name.is_empty() {
        &cue.id
    } else {
        &cue.name
    }
}

/// What an edit did to the cues it was not about, for the status line: all of them stay in time,
/// but for one that had to make way at the opening of the show.
fn rest_stays(before: &[Cue], after: &[Cue], about: &str) -> String {
    let (was, is) = (start_times(before), start_times(after));
    let moved = after.iter().zip(&is).find(|(cue, at)| {
        let old = before.iter().position(|c| c.id == cue.id);
        let old = old.and_then(|i| was.get(i));
        cue.id != about && old.is_some_and(|old| (old - **at).abs() > SAME)
    });
    match moved {
        Some((cue, at)) if *at <= SAME => {
            format!("{} opens the show now. The rest stays in time.", title(cue))
        }
        Some((cue, at)) => format!(
            "{} goes at {} now. The rest stays in time.",
            title(cue),
            clock(*at)
        ),
        None => "The rest stays in time.".into(),
    }
}

impl Editor {
    /// Stores the live look as a new cue and selects it. Returns its id.
    ///
    /// While the show plays or is paused the cue goes where the playhead is, else a bar after
    /// the selected cue; it leads on to what came next, and no other cue changes its time. In a
    /// list that waits for every GO it goes after the selected cue, and after the last one when
    /// none is selected.
    pub fn store_cue(&mut self, name: &str, fade_seconds: f64) -> String {
        self.store_cue_at(name, fade_seconds, self.sources.time())
    }

    /// [`Editor::store_cue`] at show-clock time `now`.
    pub fn store_cue_at(&mut self, name: &str, fade_seconds: f64, now: f64) -> String {
        let id = self.fresh_id(if name.trim().is_empty() {
            "cue"
        } else {
            name.trim()
        });
        let cue = Cue {
            role: None,
            wait_for_go: false,
            id: id.clone(),
            name: name.trim().to_string(),
            fade_seconds: fade_seconds.max(0.0),
            follow_seconds: None,
            values: capture(&self.project),
        };
        let bars = self.show_bars();
        let cues = &self.project.cues;
        let timed = start_times(cues).len();
        let looping = timeline::loop_end(cues).is_some();
        let (playhead, playing) = self.playhead(now);
        let after = playing
            .or(self.selected_cue.filter(|i| *i < cues.len()))
            .or_else(|| looping.then(|| cues.len() - 1));
        // Where it goes when it has no time: never between cues that have one.
        let mut at = after.map_or(cues.len(), |i| i + 1);
        if timed > 1 {
            at = at.max(timed);
        }
        let before = cues.clone();
        let mut stored = None;
        let done = self.edit_named(format!("Store cue {id}"), |p| {
            let cues = &mut p.cues;
            stored = match (playhead, after) {
                (Some(at), _) => timeline::insert(cues, cue.clone(), at, NEAR_BAR, &bars),
                (None, Some(i)) => timeline::insert_after(cues, cue.clone(), i, &bars),
                (None, None) => None,
            };
            if stored.is_none() {
                cues.insert(at, cue);
            }
        });
        if !done {
            return id;
        }
        self.selected_cue = Some(stored.unwrap_or(at));
        let cues = &self.project.cues;
        if let Some(at) = stored.and_then(|i| start_times(cues).get(i).copied()) {
            let rest = rest_stays(&before, cues, &id);
            self.status = format!("Stored at {}. {rest}", clock(at));
        } else if timed > 1 {
            self.status = "Stored after the end of the show: it waits for GO.".into();
        }
        id
    }

    /// Where the show is on its timeline while it plays or is paused, and the cue that is live
    /// then. Music played on its own, with no cue live, is a playhead too. A show that waits for
    /// GO is past the end of its part: there is the cue, and no place in it.
    fn playhead(&self, now: f64) -> (Option<f64>, Option<usize>) {
        let cues = &self.project.cues;
        if !self.show_running() || !timeline::runs_itself(cues) {
            return (None, None);
        }
        match self.cues.place(cues, now) {
            Some(_) if self.cues.waiting.is_some() => (None, self.cues.current),
            Some(at) => (Some(at), self.cues.current),
            None if self.cues.since.is_none() => (self.jukebox.position(now), None),
            None => (None, None),
        }
    }

    /// When each bar of the show begins, in seconds on its timeline: as heard in its songs, or
    /// the steady bars a show without music is made to. Empty when nothing is known.
    fn show_bars(&self) -> Vec<f64> {
        let p = &self.project;
        let score = if !p.soundtrack.is_empty() {
            p.beatmap.score(&p.soundtrack)
        } else if self.has_made_show() {
            Score::silent(MAX_SECONDS)
        } else {
            return Vec::new();
        };
        score.songs.into_iter().flat_map(|s| s.bars).collect()
    }

    /// Overwrites a cue's values with the live look.
    pub fn update_cue(&mut self, index: usize) -> bool {
        if index >= self.project.cues.len() {
            return false;
        }
        let values = capture(&self.project);
        self.edit_named("Update cue", move |p| {
            if let Some(c) = p.cues.get_mut(index) {
                c.values = values;
            }
        })
    }

    /// Deletes a cue. In a list that runs itself the cue before it gets its time.
    pub fn delete_cue(&mut self, index: usize) -> bool {
        let before = self.project.cues.clone();
        let Some(gone) = before.get(index) else {
            return false;
        };
        let deleted = self.edit_named("Delete cue", |p| {
            timeline::remove(&mut p.cues, index);
        });
        if !deleted {
            return false;
        }
        let left = self.project.cues.len();
        self.selected_cue = (left > 0).then(|| index.min(left - 1));
        if index < start_times(&before).len() && left > 0 {
            let rest = rest_stays(&before, &self.project.cues, &gone.id);
            self.status = format!("Deleted {}. {rest}", title(gone));
        }
        true
    }

    /// Moves a cue up (`-1`) or down (`+1`) in the list: a part of the show past the part next
    /// to it, with the hits in it, and a hit past its neighbour.
    pub fn move_cue(&mut self, index: usize, delta: i32) -> bool {
        let cues = &self.project.cues;
        let Some(cue) = cues.get(index) else {
            return false;
        };
        let to = match (delta < 0, cue.is_hit()) {
            (true, true) => index.checked_sub(1),
            (true, false) => index.checked_sub(1).map(|i| part_of(cues, i).unwrap_or(0)),
            (false, true) => Some(index + 1),
            (false, false) => {
                part_after(cues, index).map(|next| part_after(cues, next).unwrap_or(cues.len()) - 1)
            }
        };
        to.is_some_and(|to| self.move_cue_to(index, to))
    }

    /// Moves the cue at `from` to `to` and selects it. The running cue stays the running cue,
    /// wherever it ends up, so GO still goes to the one after it. In a list that runs itself the
    /// moved cue goes between the parts round its new place, and the others keep their times.
    pub fn move_cue_to(&mut self, from: usize, to: usize) -> bool {
        let before = self.project.cues.clone();
        if from.max(to) >= before.len() || from == to {
            return false;
        }
        let bars = self.show_bars();
        let mut landed = None;
        let moved = self.edit_named("Reorder cue", |p| {
            landed = timeline::move_to(&mut p.cues, from, to, &bars);
            if landed.is_none() {
                let cue = p.cues.remove(from);
                p.cues.insert(to, cue);
            }
        });
        if !moved {
            return false;
        }
        self.selected_cue = Some(landed.unwrap_or(to));
        if let Some(index) = landed {
            let cues = &self.project.cues;
            let rest = rest_stays(&before, cues, &before[from].id);
            self.status = match start_times(cues).get(index) {
                Some(at) => format!("Moved to {}. {rest}", clock(*at)),
                None => format!("Moved after the end of the show: it waits for GO. {rest}"),
            };
        }
        true
    }

    /// Renames a cue (its id, used by OSC, stays).
    pub fn rename_cue(&mut self, index: usize, name: &str) -> bool {
        let name = name.trim().to_string();
        if self.project.cues.get(index).is_none_or(|c| c.name == name) {
            return false;
        }
        self.edit_named("Rename cue", move |p| {
            if let Some(c) = p.cues.get_mut(index) {
                c.name = name;
            }
        })
    }

    /// Copies cue `index` (its look, fade and follow) to just after it, under a fresh id, and
    /// selects the copy. Returns the copy's id. In a list that runs itself the copy goes a bar
    /// later, and no other cue changes its time.
    pub fn duplicate_cue(&mut self, index: usize) -> Option<String> {
        let source = self.project.cues.get(index)?.clone();
        let taken =
            |id: &str| self.project.id_in_use(id) || self.project.cues.iter().any(|c| c.id == id);
        let id = (2..self.project.cues.len() + 3)
            .map(|n| format!("{}-{n}", source.id))
            .find(|id| !taken(id))?;
        let copy = Cue {
            id: id.clone(),
            name: if source.name.is_empty() {
                String::new()
            } else {
                format!("{} copy", source.name)
            },
            wait_for_go: false,
            ..source
        };
        let before = self.project.cues.clone();
        let timed = start_times(&before).len();
        let timed = (index < timed && timed > 1).then_some(timed);
        let bars = self.show_bars();
        let mut landed = None;
        let done = self.edit_named(format!("Duplicate cue {id}"), |p| {
            if timed.is_some() && copy.is_hit() {
                // A flash and its fall are one moment: the copy stays in it until it is moved.
                timeline::edit_timeline(&mut p.cues, |run| {
                    let at = run[index].at;
                    run.insert(index + 1, Timed { at, cue: copy });
                });
                return;
            }
            landed = timeline::insert_after(&mut p.cues, copy.clone(), index, &bars);
            if landed.is_none() {
                p.cues.insert(timed.unwrap_or(index + 1), copy);
            }
        });
        if !done {
            return None;
        }
        self.selected_cue = self.project.cues.iter().position(|c| c.id == id);
        let cues = &self.project.cues;
        if let Some(at) = landed.and_then(|i| start_times(cues).get(i).copied()) {
            let rest = rest_stays(&before, cues, &id);
            self.status = format!("Copied to {}. {rest}", clock(at));
        }
        Some(id)
    }

    /// Sets how long GO takes to fade into cue `index` (`0` cuts). False when nothing changes.
    pub fn set_cue_fade(&mut self, index: usize, seconds: f64) -> bool {
        if !seconds.is_finite()
            || self
                .project
                .cues
                .get(index)
                .is_none_or(|c| (c.fade_seconds - seconds.max(0.0)).abs() < 1e-9)
        {
            return false;
        }
        let seconds = seconds.max(0.0);
        self.edit_named("Edit cue fade", move |p| {
            if let Some(c) = p.cues.get_mut(index) {
                c.fade_seconds = seconds;
            }
        })
    }

    /// True when the cue after cue `index` goes by itself: it has a follow time, and its part of
    /// the show does not wait for GO.
    #[must_use]
    pub fn cue_goes_on(&self, index: usize) -> bool {
        let cues = &self.project.cues;
        let holds = part_of(cues, index).is_some_and(|i| cues[i].wait_for_go);
        !holds && cues.get(index).is_some_and(|c| c.follow_seconds.is_some())
    }

    /// Whether the show goes on by itself after cue `index`, or waits there for GO.
    ///
    /// On the timeline of a list that runs itself a part that waits keeps its time, and so does
    /// every cue after it: the show and its song stop at the end of it, and GO runs both on from
    /// there. Any other cue gets a follow time (its fade, a second at least) or loses it.
    pub fn set_cue_goes_on(&mut self, index: usize, on: bool) -> bool {
        let cues = &self.project.cues;
        if index >= cues.len() || self.cue_goes_on(index) == on {
            return false;
        }
        let timed = start_times(cues).len();
        let part = part_of(cues, index).unwrap_or(index);
        let leads_on = index < timed
            && timed > 1
            && (part_after(cues, index).is_some_and(|next| next < timed)
                || timeline::loop_end(cues).is_some());
        let name = title(&cues[part]).to_string();
        let done = self.edit_named("Change what follows a cue", move |p| {
            if leads_on {
                p.cues[part].wait_for_go = !on;
                return;
            }
            p.cues[part].wait_for_go = false;
            let cue = &mut p.cues[index];
            cue.follow_seconds = on.then(|| cue.fade_seconds.max(1.0));
        });
        if done && leads_on {
            self.status = if on {
                format!("The show goes on by itself after {name}.")
            } else {
                format!(
                    "The show waits for GO after {name}, and its music with it. The rest stays \
                     in time."
                )
            };
        }
        done
    }

    /// Turns cue `index`'s follow-on off or on again ([`Editor::set_cue_goes_on`]).
    pub fn toggle_cue_follow(&mut self, index: usize) -> bool {
        self.set_cue_goes_on(index, !self.cue_goes_on(index))
    }

    /// How long after cue `index` the next part of the show goes by itself (for a hit, the next
    /// cue), in seconds. `None` when it has no follow time.
    #[must_use]
    pub fn cue_wait(&self, index: usize) -> Option<f64> {
        let cues = &self.project.cues;
        let own = cues.get(index)?.follow_seconds;
        let times = start_times(cues);
        let at = times.get(index).copied();
        match (at, self.leads_to(index, times.len())) {
            (Some(at), Some(next)) => Some(times[next] - at),
            (Some(at), None) => timeline::loop_end(cues).map(|end| end - at).or(own),
            (None, _) => own,
        }
    }

    /// The cue on the timeline that cue `index` leads on to: the next part, or for a hit the
    /// cue after it. `timed` is how many cues have a time.
    fn leads_to(&self, index: usize, timed: usize) -> Option<usize> {
        let cues = &self.project.cues;
        let next = if cues.get(index)?.is_hit() {
            Some(index + 1)
        } else {
            part_after(cues, index)
        };
        next.filter(|next| *next < timed)
    }

    /// Sets how long after cue `index` the next part of the show goes (for a hit, the next cue).
    /// In a list that runs itself only that one moves, as far as the one after it.
    pub fn set_cue_wait(&mut self, index: usize, seconds: f64) -> bool {
        if !seconds.is_finite() || index >= self.project.cues.len() {
            return false;
        }
        let seconds = seconds.max(0.0);
        let times = start_times(&self.project.cues);
        if let (Some(at), Some(next)) = (times.get(index), self.leads_to(index, times.len())) {
            return self.set_cue_time(next, at + seconds);
        }
        // The last one before the list goes round: when it does is this cue's to say.
        let last = times.len().saturating_sub(1);
        let round = timeline::loop_end(&self.project.cues).filter(|_| index <= last);
        let (index, seconds) = match round {
            Some(_) => (last, (times[index] + seconds - times[last]).max(0.0)),
            None => (index, seconds),
        };
        self.edit_named("Edit cue follow", move |p| {
            p.cues[index].follow_seconds = Some(seconds);
        })
    }

    /// Moves cue `index` to `at` seconds on the show's timeline, as far as the parts before and
    /// after it. Every other cue keeps its time. False for a cue that has none, and for the first.
    pub fn set_cue_time(&mut self, index: usize, at: f64) -> bool {
        let Some((from, to)) = timeline::reach(&self.project.cues, index) else {
            return false;
        };
        if !at.is_finite() {
            return false;
        }
        let at = at.clamp(from, to);
        let done = self.edit_named("Move cue in time", move |p| {
            timeline::retime(&mut p.cues, index, at);
        });
        if done {
            self.status = format!("It goes at {} now. The rest stays in time.", clock(at));
        }
        done
    }

    /// After a change of the project: the selected cue and the live one stay the cues they were,
    /// wherever they are in the list now. When the live one has gone, or goes at another time,
    /// the show stays at its moment: the cue that is up then is live, and what comes next comes
    /// in time with the music.
    pub(super) fn keep_cue_places(&mut self, prev: &Project) {
        let (old, new) = (&prev.cues, &self.project.cues);
        if old == new {
            return;
        }
        let now_at = |i: usize| {
            let id = &old.get(i)?.id;
            new.iter().position(|c| c.id == *id)
        };
        self.selected_cue = self
            .selected_cue
            .and_then(|i| now_at(i).or((i < new.len()).then_some(i)));
        let Some(current) = self.cues.current else {
            return;
        };
        let here = now_at(current);
        // The one before it that is left: GO goes on from there, not from the top.
        let before = || (0..current).rev().find_map(now_at);
        let now = self.sources.time();
        let times = start_times(new);
        let place = self
            .cues
            .place(old, now)
            .filter(|_| timeline::runs_itself(old) && times.len() > 1);
        let (Some(place), Some(went)) = (place, start_times(old).get(current).copied()) else {
            self.cues.current = here.or_else(before);
            if here.is_none() {
                self.cues.since = None;
                self.cues.waiting = None;
            }
            return;
        };
        let timed = |i: &usize| *i < times.len();
        let index = if self.cues.waiting.is_some() {
            // It waits at the end of a part: what is put in there is up too, but for what still
            // needs its GO.
            let holds = |i: usize| part_of(new, i).is_some_and(|p| new[p].wait_for_go);
            let mut index = here.or_else(before).filter(timed).unwrap_or(0);
            while (times.get(index + 1)).is_some_and(|at| *at < place - SAME)
                && (new[index + 1].is_hit() || !holds(index))
            {
                index += 1;
            }
            index
        } else {
            here.filter(timed)
                .filter(|i| (times[*i] - went).abs() <= SAME)
                .or_else(|| times.iter().rposition(|at| *at <= place + SAME))
                .unwrap_or(0)
        };
        if Some(index) != here || (times[index] - went).abs() > SAME {
            self.cues.since = Some(self.cues.clock(now) - (place - times[index]).max(0.0));
        }
        self.cues.current = Some(index);
    }
}
