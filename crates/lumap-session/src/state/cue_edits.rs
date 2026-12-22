//! Changing the cue list. In a list that runs itself every edit leaves the other cues at their
//! times ([`lumap_core::timeline`]), so a made show stays on its music while it is worked on,
//! playing or not.

use super::big_moment::is_moment;
use super::Editor;
use lumap_core::autoshow::{is_made, Score, MAX_SECONDS};
use lumap_core::cues::{capture, part_after, part_of, start_times, Cue};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{Project, SourceKind};
use lumap_core::soundtrack::clock;
use lumap_core::timeline::{self, Timed, NEAR_BAR};
use std::collections::BTreeMap;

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

/// Whether a cue still sets `address` once the live look is saved into it. What it asks for as it
/// goes and what a person wrote in the show file stay; a thing that has left the show does not,
/// and neither does ending a blackout, which cues of an older lumap did.
fn stays(project: &Project, address: &str, value: &ParamValue) -> bool {
    if is_moment(address) {
        return true;
    }
    let mut parts = address.split('/').skip(1);
    match (parts.next(), parts.next()) {
        (Some("show"), Some("blackout")) => value.as_bool() != Some(false),
        (Some("surface"), Some(id)) => project.surface(id).is_some(),
        (Some("output"), Some(id)) => project.output(id).is_some(),
        (Some("source"), Some(id)) => project.source(id).is_some(),
        _ => true,
    }
}

/// What is on now at `address`, when it is a colour or a speed of some content: *Remix look*
/// puts those in a cue, so they are part of its look though a new cue does not store them.
/// `None` for any other address, and when `stored` is that value already (a colour is kept with
/// fewer digits than a cue has).
fn remixed_now(project: &Project, address: &str, stored: &ParamValue) -> Option<ParamValue> {
    let parsed = ParamAddress::parse(address).ok()?;
    if !matches!(
        (parsed.seg(0), parsed.seg(2)),
        (Some("source"), Some("color" | "speed"))
    ) {
        return None;
    }
    let now = project.get_param(&parsed)?;
    let same = match (stored.as_f64(), now.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() < SAME,
        _ => *stored == now,
    };
    (!same).then_some(now)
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

    /// What cue `index` would hold with the live look saved into it: every live value as it is
    /// now, and whatever else the cue sets ([`Editor::cue_keeps`]).
    #[must_use]
    pub fn look_saved_into(&self, index: usize) -> Option<BTreeMap<String, ParamValue>> {
        let cue = self.project.cues.get(index)?;
        let mut out: BTreeMap<String, ParamValue> = cue
            .values
            .iter()
            .filter(|(address, value)| stays(&self.project, address, value))
            .map(|(address, value)| {
                let now = remixed_now(&self.project, address, value);
                (address.clone(), now.unwrap_or_else(|| value.clone()))
            })
            .collect();
        out.extend(capture(&self.project));
        Some(out)
    }

    /// The addresses cue `index` sets that a new cue would not store, and that stay in it when
    /// the live look is saved into it: written in the show file by hand, or put there by
    /// *Remix look*. A big moment has its own tick, so it is not one of them.
    #[must_use]
    pub fn cue_keeps(&self, index: usize) -> Vec<String> {
        let Some(cue) = self.project.cues.get(index) else {
            return Vec::new();
        };
        let live = capture(&self.project);
        cue.values
            .iter()
            .filter(|(address, value)| {
                !live.contains_key(*address)
                    && !is_moment(address)
                    && stays(&self.project, address, value)
            })
            .map(|(address, _)| address.clone())
            .collect()
    }

    /// Saves the live look into a cue. What else the cue sets stays in it, and the status line
    /// says how much changed and how much was kept.
    pub fn update_cue(&mut self, index: usize) -> bool {
        let Some(values) = self.look_saved_into(index) else {
            return false;
        };
        let changed = crate::plain_words::cue_changes(self, index).len();
        let cue = &self.project.cues[index];
        let name = title(cue).to_string();
        let kept = self
            .cue_keeps(index)
            .iter()
            .filter(|address| cue.values.get(*address) == values.get(*address))
            .count();
        let done = self.edit_named("Update cue", move |p| {
            if let Some(c) = p.cues.get_mut(index) {
                c.values = values;
            }
        });
        if done && changed > 0 {
            let settings = if changed == 1 { "setting" } else { "settings" };
            self.status = if kept > 0 {
                format!("Changed {changed} {settings} in {name}. Kept {kept} more that it sets.")
            } else {
                format!("Changed {changed} {settings} in {name}.")
            };
        }
        done
    }

    /// Deletes a cue. In a list that runs itself the cue before it gets its time.
    pub fn delete_cue(&mut self, index: usize) -> bool {
        let before = self.project.cues.clone();
        let Some(gone) = before.get(index) else {
            return false;
        };
        let gone_id = gone.id.clone();
        let deleted = self.edit_named("Delete cue", move |p| {
            timeline::remove(&mut p.cues, index);
            p.forget_id(lumap_core::project::IdKind::Cue, &gone_id);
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

    /// Next plain-English moment name (`Moment 1`, `Moment 2`, ...), skipping names already used.
    #[must_use]
    pub fn next_moment_name(&self) -> String {
        let mut n = self.project.cues.iter().filter(|c| !c.is_hit()).count() + 1;
        loop {
            let candidate = format!("Moment {n}");
            let taken = self
                .project
                .cues
                .iter()
                .any(|c| c.name.eq_ignore_ascii_case(&candidate) || c.id == candidate);
            if !taken {
                return candidate;
            }
            n += 1;
        }
    }

    /// Captures the live room as the next Storyboard moment with a smart 1 s smooth fade.
    pub fn store_moment(&mut self) -> String {
        let name = self.next_moment_name();
        self.store_cue(&name, 1.0)
    }

    /// Sets how long moment `index` stays before the next one goes automatically (turning auto-go on).
    pub fn set_cue_stay_seconds(&mut self, index: usize, seconds: f64) -> bool {
        if !seconds.is_finite() || index >= self.project.cues.len() {
            return false;
        }
        let mut changed = false;
        if !self.cue_goes_on(index) {
            changed |= self.set_cue_goes_on(index, true);
        }
        changed |= self.set_cue_wait(index, seconds.max(0.2));
        changed
    }

    /// Returns `(hit_count, any_active)` for the child beat-flash hits of parent scene `scene_index`.
    #[must_use]
    pub fn part_hits_state(&self, scene_index: usize) -> Option<(usize, bool)> {
        let cues = &self.project.cues;
        let scene = cues.get(scene_index)?;
        if scene.is_hit() {
            return None;
        }
        let end = part_after(cues, scene_index).unwrap_or(cues.len());
        let mut count = 0usize;
        let mut active = false;
        for cue in &cues[scene_index + 1..end] {
            if !cue.is_hit() {
                break;
            }
            count += 1;
            if hit_is_lit(cue) {
                active = true;
            }
        }
        (count > 0).then_some((count, active))
    }

    /// Turns child beat-flash hit cues under parent scene `scene_index` on or off in one undo step.
    pub fn set_part_hits_enabled(&mut self, scene_index: usize, enabled: bool) -> bool {
        if self.show_mode || self.part_hits_state(scene_index).is_none() {
            return false;
        }
        let end = part_after(&self.project.cues, scene_index).unwrap_or(self.project.cues.len());
        let label = if enabled {
            "Enable beat flashes"
        } else {
            "Mute beat flashes"
        };
        let done = self.edit_named(label, move |p| {
            for cue in &mut p.cues[scene_index + 1..end] {
                if !cue.is_hit() {
                    break;
                }
                set_hit_cue_lit(cue, enabled);
            }
        });
        if done {
            self.status = if enabled {
                "Beat flashes turned on for this moment.".into()
            } else {
                "Beat flashes muted for this moment.".into()
            };
        }
        done
    }

    /// Tries another look on just moment `index` (cycling colors, speeds, and active layers in one
    /// undo step) without rebuilding the rest of the show.
    pub fn remix_cue(&mut self, index: usize) -> bool {
        if self.show_mode || index >= self.project.cues.len() {
            return false;
        }
        let (palette_idx, palette_name, rgb) = next_remix_palette(&self.project, index);
        let speed = REMIX_SPEEDS[palette_idx % REMIX_SPEEDS.len()];
        let cue_title = title(&self.project.cues[index]).to_string();
        let preview_live = !self.show_running();
        let done = self.edit_named("Remix moment look", move |p| {
            apply_remix_to_project_cue(p, index, palette_idx, rgb, speed);
            if preview_live {
                if let Some(cue) = p.cues.get(index).cloned() {
                    for (k, value) in cue.values {
                        if let Ok(address) = ParamAddress::parse(&k) {
                            let _ = p.apply_patch(&ParamPatch { address, value });
                        }
                    }
                }
            }
        });
        if done {
            self.selected_cue = Some(index);
            self.invalidate_frame_scenes();
            self.status = format!("Remixed {cue_title} ({palette_name}).");
        }
        done
    }

    /// Updates the live look and Practice Wall preview to time `at` seconds without altering undo
    /// history or restarting audio playback. Returns the active cue index when on a timeline.
    pub fn scrub_preview_at(&mut self, at: f64, now: f64) -> Option<usize> {
        if self.project.cues.is_empty() || !at.is_finite() {
            return None;
        }
        let at = at.max(0.0);
        if timeline::runs_itself(&self.project.cues) {
            self.put_cues_at(at, now);
            self.cues.pause(now);
            self.invalidate_frame_scenes();
        }
        self.cues.current
    }
}

const REMIX_PALETTES: [([f64; 3], &str); 6] = [
    ([1.0, 0.78, 0.28], "Warm gold"),
    ([0.24, 0.86, 1.0], "Ocean cyan"),
    ([1.0, 0.36, 0.48], "Sunset coral"),
    ([0.32, 0.94, 0.62], "Emerald aurora"),
    ([0.68, 0.44, 1.0], "Twilight violet"),
    ([0.84, 1.0, 0.25], "Electric lime"),
];

const REMIX_SPEEDS: [f64; 6] = [0.85, 1.15, 1.4, 0.95, 1.25, 1.0];

fn hit_is_lit(cue: &Cue) -> bool {
    cue.values.iter().any(|(k, v)| {
        (k.ends_with("/opacity") || k == "/lightbar/brightness")
            && v.as_f64().is_some_and(|n| n > 0.01)
    })
}

fn set_hit_cue_lit(cue: &mut Cue, enabled: bool) {
    if !enabled {
        for (k, v) in &mut cue.values {
            if k.ends_with("/opacity") || k == "/lightbar/brightness" {
                *v = ParamValue::Number(0.0);
            }
        }
        return;
    }
    if cue.name == "Fall" {
        return;
    }
    let mut first_surface = true;
    for (k, v) in &mut cue.values {
        if k.ends_with("/opacity") {
            *v = ParamValue::Number(if first_surface { 0.9 } else { 0.45 });
            first_surface = false;
        } else if k == "/lightbar/brightness" {
            *v = ParamValue::Number(1.0);
        }
    }
}

fn current_cue_rgb(project: &Project, cue: &Cue) -> Option<[f64; 3]> {
    if let Some(src) = project.sources.first() {
        let r = cue
            .values
            .get(&format!("/source/{}/color/r", src.id))?
            .as_f64()?;
        let g = cue
            .values
            .get(&format!("/source/{}/color/g", src.id))?
            .as_f64()?;
        let b = cue
            .values
            .get(&format!("/source/{}/color/b", src.id))?
            .as_f64()?;
        return Some([r, g, b]);
    }
    let r = cue.values.get("/lightbar/r").and_then(ParamValue::as_f64);
    let g = cue.values.get("/lightbar/g").and_then(ParamValue::as_f64);
    let b = cue.values.get("/lightbar/b").and_then(ParamValue::as_f64);
    if let (Some(r), Some(g), Some(b)) = (r, g, b) {
        if r + g + b > 0.02 {
            return Some([r, g, b]);
        }
    }
    for s in &project.sources {
        if let SourceKind::Generator { color, .. } | SourceKind::Solid { color } = s.kind {
            return Some([
                f64::from(color[0]),
                f64::from(color[1]),
                f64::from(color[2]),
            ]);
        }
    }
    None
}

fn next_remix_palette(project: &Project, index: usize) -> (usize, &'static str, [f64; 3]) {
    let cur = project
        .cues
        .get(index)
        .and_then(|c| current_cue_rgb(project, c));
    let next_idx = match cur {
        Some([r, g, b]) => {
            let best = REMIX_PALETTES
                .iter()
                .enumerate()
                .min_by(|(_, (a, _)), (_, (c, _))| {
                    let da = (a[0] - r).powi(2) + (a[1] - g).powi(2) + (a[2] - b).powi(2);
                    let dc = (c[0] - r).powi(2) + (c[1] - g).powi(2) + (c[2] - b).powi(2);
                    da.total_cmp(&dc)
                })
                .map_or(0, |(i, _)| i);
            (best + 1) % REMIX_PALETTES.len()
        }
        None => index % REMIX_PALETTES.len(),
    };
    let (rgb, label) = REMIX_PALETTES[next_idx];
    (next_idx, label, rgb)
}

fn apply_remix_to_project_cue(
    project: &mut Project,
    index: usize,
    palette_idx: usize,
    rgb: [f64; 3],
    speed: f64,
) {
    let surface_sources: Vec<(String, String, bool)> = project
        .surfaces
        .iter()
        .map(|s| (s.id.clone(), s.source.clone(), is_made(&s.id)))
        .collect();
    let tintable: Vec<String> = project
        .sources
        .iter()
        .filter(|s| {
            matches!(
                s.kind,
                SourceKind::Generator { .. } | SourceKind::Solid { .. } | SourceKind::Room { .. }
            )
        })
        .map(|s| s.id.clone())
        .collect();
    let Some(cue) = project.cues.get_mut(index) else {
        return;
    };
    cue.values
        .insert("/lightbar/r".into(), ParamValue::Number(rgb[0]));
    cue.values
        .insert("/lightbar/g".into(), ParamValue::Number(rgb[1]));
    cue.values
        .insert("/lightbar/b".into(), ParamValue::Number(rgb[2]));
    cue.values
        .insert("/lightbar/brightness".into(), ParamValue::Number(1.0));

    for sid in &tintable {
        cue.values
            .insert(format!("/source/{sid}/color/r"), ParamValue::Number(rgb[0]));
        cue.values
            .insert(format!("/source/{sid}/color/g"), ParamValue::Number(rgb[1]));
        cue.values
            .insert(format!("/source/{sid}/color/b"), ParamValue::Number(rgb[2]));
        cue.values
            .insert(format!("/source/{sid}/speed"), ParamValue::Number(speed));
    }

    let made_layers: Vec<String> = surface_sources
        .iter()
        .filter(|(id, _, made)| *made && !id.ends_with("-flash"))
        .map(|(id, _, _)| id.clone())
        .collect();
    if made_layers.len() > 1 {
        let pick = palette_idx % made_layers.len();
        let pick2 = (palette_idx + 1) % made_layers.len();
        for (k, id) in made_layers.iter().enumerate() {
            let level = if k == pick {
                1.0
            } else if k == pick2 {
                0.7
            } else {
                0.0
            };
            cue.values
                .insert(format!("/surface/{id}/opacity"), ParamValue::Number(level));
        }
    } else if surface_sources.len() > 1 {
        for (k, (id, _, _)) in surface_sources.iter().enumerate() {
            let level = if k == (palette_idx % surface_sources.len()) {
                1.0
            } else {
                0.45 + 0.15 * (((k + palette_idx) % 4) as f64)
            };
            cue.values.insert(
                format!("/surface/{id}/opacity"),
                ParamValue::Number(level.min(1.0)),
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn store_moment_auto_names_and_captures() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.next_moment_name(), "Moment 1");
        e.store_moment();
        assert_eq!(e.project.cues.len(), 1);
        assert_eq!(e.project.cues[0].name, "Moment 1");
        assert!((e.project.cues[0].fade_seconds - 1.0).abs() < 1e-9);
        e.store_moment();
        assert_eq!(e.project.cues[1].name, "Moment 2");
    }

    #[test]
    fn remix_cue_cycles_look_in_one_undo_step() {
        let mut e = Editor::new(demo_project(), None);
        e.store_moment();
        let before = e.project.cues[0].values.clone();
        let undo_before = e.history.undo_len();
        assert!(e.remix_cue(0));
        assert_eq!(e.history.undo_len(), undo_before + 1);
        assert_ne!(e.project.cues[0].values, before);
        assert!(e.undo());
        assert_eq!(e.project.cues[0].values, before);
    }

    #[test]
    fn set_part_hits_enabled_mutes_and_restores_hits_in_one_undo_step() {
        let mut e = Editor::new(demo_project(), None);
        e.make_show(60.0);
        let scene_idx = e
            .project
            .cues
            .iter()
            .enumerate()
            .find_map(|(i, _)| e.part_hits_state(i).map(|_| i))
            .unwrap();
        let (count, active) = e.part_hits_state(scene_idx).unwrap();
        assert!(count > 0 && active);
        assert!(e.set_part_hits_enabled(scene_idx, false));
        assert_eq!(e.part_hits_state(scene_idx), Some((count, false)));
        assert!(e.set_part_hits_enabled(scene_idx, true));
        assert_eq!(e.part_hits_state(scene_idx), Some((count, true)));
        assert!(e.undo());
        assert_eq!(e.part_hits_state(scene_idx), Some((count, false)));
    }

    #[test]
    fn scrub_preview_at_updates_active_moment_and_live_params() {
        let mut e = Editor::new(demo_project(), None);
        e.make_show(60.0);
        let picked = e.scrub_preview_at(25.0, 100.0);
        assert!(picked.is_some());
        assert_eq!(e.cues.current, picked);
        assert!(e.show_paused());
    }
}
