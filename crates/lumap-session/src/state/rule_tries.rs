//! Trying an automation by hand: it does for real what it would do by itself, never while a
//! show runs, and what it changed can be put back. A try is one undo step; putting it back
//! takes that step away again, and when the try cannot put things back it says why. Going
//! live ends a running try first, so nothing of it is left to change the show once it runs.

use super::master_fade::MasterFade;
use super::show_gives_back::Taken;
use super::{Editor, Snapshot};
use lumap_core::cues::CueRunner;
use lumap_core::params::{ParamAddress, ParamValue};
use lumap_core::project::Project;
use lumap_core::rules::held::HeldRegistry;
use lumap_core::rules::Rule;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Why a rule is not tried while the show runs.
pub const NOT_IN_A_SHOW: &str =
    "The show is running, and this would change it for real. Stop the show first, then try it.";

/// The Master address a timed fade drives.
const MASTER: &str = "/show/master";

/// How long the way back is offered, as the length of most flashes and fades.
pub const PUT_BACK_FOR: Duration = Duration::from_secs(10);

/// What the status line says once a try is put back.
pub const PUT_BACK_DONE: &str = "Put back as it was before you tried it.";

/// What the status line says when the show changed during a try, so it was left as it is.
pub const NOT_PUT_BACK_CHANGED: &str = "Not put back: the show changed while it was being \
     tried, and putting it back would throw that change away. What the try did is one step in \
     Undo.";

/// What the status line says when a show started during a try, so it was left as it is.
pub const NOT_PUT_BACK_SHOW: &str = "Not put back: a show started while it was being tried, \
     and lumap does not change a running show. What the try did is one step in Undo.";

/// What the status line adds when going live put a running try back first.
pub const PUT_BACK_FOR_THE_SHOW: &str =
    "What you were trying was put back first, so the show starts as it was before you tried it.";

/// What the status line adds when saving put a running try back first.
pub const PUT_BACK_FOR_SAVING: &str =
    "What you were trying was put back first, so the file has the show as it was before you \
     tried it.";

/// What the status line adds when a try left as it is still held something for a while: that
/// is put back now, not later in a show.
pub const LET_GO: &str = " What it held for a while was put back now.";

/// What the status line adds when the try sent something out that cannot be called back.
pub const SENT_OUT: &str =
    " What it sent to your smart home or webhooks cannot be taken back from here.";

/// What [`Editor::can_put_back`] and [`Editor::put_back_rule`] call camera zone `zone`.
pub fn zone_key(zone: &str) -> String {
    format!("zone {zone}")
}

/// The name of the undo step a try leaves, for the automation or zone called `what` (not
/// "Try it: ...", which names the buttons).
#[must_use]
pub fn try_step_name(what: &str) -> String {
    format!("Tried {what}")
}

/// What a tried rule or zone found, to put back.
#[derive(Debug)]
pub struct RuleTry {
    rule: String,
    project: Box<Project>,
    cues: CueRunner,
    /// What a made show held of the person's surfaces, which `project` has as it left them.
    taken: Taken,
    ambient: bool,
    held: HeldRegistry,
    active_spells: HashSet<String>,
    dirty: bool,
    /// Whether the try left its one undo step (it changed the show).
    step: bool,
    steps: usize,
    recorded: u64,
    /// [`super::rules::RuleRuntime::touches`] once the try had run.
    touches: u64,
    /// The cue the try left running, to stop with it (not one somebody started since).
    cue_after: Option<f64>,
    /// The timed Master fade before the try and once it had run, and Master before it.
    fade_before: Option<MasterFade>,
    fade_after: Option<MasterFade>,
    master_before: Option<ParamValue>,
    /// Seconds of Path Light left before the try (0 when none was on).
    path_light_before: f64,
    sent_out: u64,
    at: Instant,
}

impl Editor {
    /// Runs rule `id` now, as a press of *Try it* does, and keeps what was there before.
    ///
    /// # Errors
    /// While the show runs, and when there is no such rule.
    pub fn try_rule(&mut self, id: &str, now_s: f64, now: Instant) -> Result<(), String> {
        let Some(name) = self
            .project
            .rules
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.name.clone())
        else {
            return Err("That automation is not in the show any more.".into());
        };
        self.try_for_real(id, &name, now, |e| {
            e.test_rule(id, now_s);
        })
    }

    /// Runs an unsaved suggestion `rule` under trial key `key` for 10 seconds without adding it
    /// to the project, keeping everything needed to put the room back cleanly.
    ///
    /// # Errors
    /// While the show runs.
    pub fn try_preview_rule(
        &mut self,
        key: &str,
        rule: &Rule,
        now_s: f64,
        now: Instant,
    ) -> Result<(), String> {
        let preview = rule.clone();
        self.try_for_real(key, &rule.name, now, |e| {
            e.execute_preview_rule(&preview, now_s);
        })
    }

    /// Fires camera zone `zone` now as if somebody walked through it, and keeps what was there
    /// before under [`zone_key`].
    ///
    /// # Errors
    /// While the show runs.
    pub fn try_zone(&mut self, zone: &str, now_s: f64, now: Instant) -> Result<(), String> {
        let key = zone_key(zone);
        self.try_for_real(&key, &key, now, |e| {
            e.test_fire_zone(zone, now_s);
        })
    }

    fn try_for_real(
        &mut self,
        key: &str,
        name: &str,
        now: Instant,
        run: impl FnOnce(&mut Self),
    ) -> Result<(), String> {
        if self.show_mode {
            return Err(NOT_IN_A_SHOW.into());
        }
        self.stop_trying();
        self.restore_any_rule_try();
        let project = Box::new(self.project.clone());
        let cues = self.cues.clone();
        let taken = self.taken.clone();
        let ambient = self.ambient.asked_for();
        let held = self.rules.held.clone();
        let active_spells = self.rules.active_spells.clone();
        let dirty = self.dirty;
        let sent_out = self.rules.sent_out;
        let fade_before = self.master_fade.fade;
        let master_before = self.master_value();
        let path_light_before = self.path_light_remaining_secs(self.sources.time());
        self.history.commit();
        let recorded = self.history.recorded();
        // The try is the one step: the firing inside it does not record one of its own.
        let was = std::mem::replace(&mut self.rules.automation_step, true);
        run(self);
        self.rules.automation_step = was;
        // However many steps the actions left (a rule's own changes, as a controller's, leave
        // none), the try is one step in Undo when it changed the show, and none when it did not.
        let made =
            usize::try_from(self.history.recorded().wrapping_sub(recorded)).unwrap_or(usize::MAX);
        let step = self.project != *project;
        if step {
            let before = Arc::new((*project).clone());
            let after = Arc::new(self.project.clone());
            self.history.squash_top(
                made,
                Some(try_step_name(name)),
                Box::new(Snapshot { before, after }),
            );
        } else {
            for _ in 0..made {
                self.history.forget_top();
            }
        }
        self.history.commit();
        self.rules.tried = Some(RuleTry {
            rule: key.to_string(),
            project,
            cues,
            taken,
            ambient,
            held,
            active_spells,
            dirty,
            step,
            steps: self.history.undo_len(),
            recorded: self.history.recorded(),
            touches: self.rules.touches,
            cue_after: self.cues.since,
            fade_before,
            fade_after: self.master_fade.fade,
            master_before,
            path_light_before,
            sent_out,
            at: now,
        });
        Ok(())
    }

    /// Whether the show was changed (or undone) since `t` was tried: an edit or Undo, or a
    /// live change that leaves no step (see [`Self::note_live_touch`]).
    fn changed_since(&self, t: &RuleTry) -> bool {
        self.history.undo_len() != t.steps
            || self.history.recorded() != t.recorded
            || self.rules.touches != t.touches
    }

    /// Counts a live change that Undo does not record: a controller, OSC, MIDI or phone value,
    /// a cue Go, a command from a person. Not one a rule (or a try) makes by itself.
    pub(crate) fn note_live_touch(&mut self) {
        if !self.rules.dispatching && !self.rules.automation_step {
            self.rules.touches = self.rules.touches.wrapping_add(1);
        }
    }

    /// Remaining duration for an active *Try it* on `key`, or `None` when none is active.
    #[must_use]
    pub fn active_try_remaining(&self, key: &str, now: Instant) -> Option<Duration> {
        let t = self.rules.tried.as_ref()?;
        if t.rule != key || self.show_mode || self.changed_since(t) {
            return None;
        }
        let elapsed = now.saturating_duration_since(t.at);
        if elapsed >= PUT_BACK_FOR {
            None
        } else {
            PUT_BACK_FOR.checked_sub(elapsed)
        }
    }

    /// Whether what trying rule `id` changed can still be put back: for [`PUT_BACK_FOR`], while
    /// nobody has changed the show since and it does not run.
    pub fn can_put_back(&self, id: &str, now: Instant) -> bool {
        self.active_try_remaining(id, now).is_some()
    }

    /// Automatically puts the room back when the 10-second trial window expires. When the show
    /// changed meanwhile it leaves everything as it is and says so on the status line.
    pub fn tick_rule_tries(&mut self, now: Instant) -> bool {
        let expired = self.rules.tried.as_ref().is_some_and(|t| {
            !self.show_mode && now.saturating_duration_since(t.at) >= PUT_BACK_FOR
        });
        if !expired {
            return false;
        }
        let Some(tried) = self.rules.tried.take() else {
            return false;
        };
        if self.changed_since(&tried) {
            self.left_as_it_is(&tried, NOT_PUT_BACK_CHANGED);
            return false;
        }
        self.restore_tried(tried)
    }

    /// Puts back any active trial regardless of key (e.g. before keeping or starting another
    /// try). When it cannot, it says why on the status line.
    pub fn restore_any_rule_try(&mut self) -> bool {
        let Some(tried) = self.rules.tried.take() else {
            return false;
        };
        if self.show_mode {
            self.left_as_it_is(&tried, NOT_PUT_BACK_SHOW);
            return false;
        }
        if self.changed_since(&tried) {
            self.left_as_it_is(&tried, NOT_PUT_BACK_CHANGED);
            return false;
        }
        self.restore_tried(tried)
    }

    /// Ends a running try before the show goes live, while the show can still be changed: it
    /// is put back as it was before the try (the try's step leaves Undo), or, when the show
    /// was changed since, left as it is. Either way nothing of the try is left to put the show
    /// back once it runs. Returns the one sentence the status line adds, if any.
    pub(super) fn settle_try_for_the_show(&mut self) -> Option<String> {
        self.settle_try(PUT_BACK_FOR_THE_SHOW)
    }

    /// Ends a running try before the show is saved, so the file never keeps what was only
    /// tried under a clean name: put back as before, or left as it is when the show changed.
    pub(super) fn settle_try_for_saving(&mut self) -> Option<String> {
        self.settle_try(PUT_BACK_FOR_SAVING)
    }

    fn settle_try(&mut self, put_back: &str) -> Option<String> {
        let tried = self.rules.tried.take()?;
        if self.changed_since(&tried) {
            return self
                .left_as_it_is(&tried, NOT_PUT_BACK_CHANGED)
                .then(|| self.status.clone());
        }
        let sent = self.sent_out_since(&tried);
        self.restore_tried(tried);
        Some(format!("{put_back}{sent}"))
    }

    /// Puts the room back as it was before rule `id` was tried: the show, the cue and the
    /// ambient scene, and ends its notice, its flashes and its light.
    pub fn put_back_rule(&mut self, id: &str, now: Instant) -> bool {
        if !self.can_put_back(id, now) {
            return false;
        }
        let Some(tried) = self.rules.tried.take() else {
            return false;
        };
        self.restore_tried(tried)
    }

    /// Says that `tried` was left as it is, `why`, and what it sent out. Not when the person
    /// already took the try away with Undo: then there is nothing left to say. Returns whether
    /// it said something.
    fn left_as_it_is(&mut self, tried: &RuleTry, why: &str) -> bool {
        let undone_by_hand = tried.step
            && self.history.recorded() == tried.recorded
            && self.history.undo_len() < tried.steps;
        let let_go = self.end_what_the_try_left(tried);
        if !undone_by_hand {
            let held = if let_go { LET_GO } else { "" };
            self.status = format!("{why}{held}{}", self.sent_out_since(tried));
        }
        !undone_by_hand
    }

    /// Ends what a try left running while the show itself is left as it is: the holds it
    /// began (each puts its value back now, unless somebody changed it since), its flashes,
    /// notice and light, and the cue it started if that cue still runs. Nothing of it can then
    /// change a show later. Returns whether a hold was ended.
    fn end_what_the_try_left(&mut self, tried: &RuleTry) -> bool {
        let now_s = self.sources.time();
        let began: Vec<String> = self
            .rules
            .held
            .holds
            .iter()
            .filter(|h| !tried.held.is_holding(&h.rule_id))
            .map(|h| h.rule_id.clone())
            .collect();
        let mut put_back = false;
        for id in &began {
            put_back |= self.end_rule_hold(id, now_s);
        }
        self.rules.wall_toast = None;
        self.rules.notice_lightbar = None;
        self.rules.flashes.clear();
        let started = tried.cue_after.is_some() && tried.cue_after != tried.cues.since;
        if started && self.cues.since == tried.cue_after {
            self.cue_stop();
        }
        self.end_timed_things_of(tried);
        put_back
    }

    /// Master as the show has it now.
    fn master_value(&self) -> Option<ParamValue> {
        ParamAddress::parse(MASTER)
            .ok()
            .and_then(|a| self.project.get_param(&a))
    }

    /// Ends the timed things `tried` started that would outlive it: a Master fade still
    /// running as the try left it (Master goes back to where it was before the try; a hand on
    /// Master since already stopped the fade, and then Master stays where the hand left it),
    /// and a Path Light that was not on before the try (it fades out as when cancelled).
    fn end_timed_things_of(&mut self, tried: &RuleTry) {
        let started = tried.fade_after.is_some() && tried.fade_after != tried.fade_before;
        if started && self.master_fade.fade == tried.fade_after {
            self.cancel_master_fade();
            if let Some(master) = tried.master_before.clone() {
                let _ = self.set_param(MASTER, master);
            }
        }
        self.end_path_light_of(tried);
    }

    /// Fades out a Path Light `tried` turned on (none was on before it).
    fn end_path_light_of(&mut self, tried: &RuleTry) {
        let now = self.sources.time();
        if tried.path_light_before <= 0.0 && self.path_light_remaining_secs(now) > 0.0 {
            self.cancel_path_light(now);
        }
    }

    /// [`SENT_OUT`] when `tried` handed calls to the webhook worker, else nothing.
    fn sent_out_since(&self, tried: &RuleTry) -> &'static str {
        if self.rules.sent_out == tried.sent_out {
            ""
        } else {
            SENT_OUT
        }
    }

    fn restore_tried(&mut self, tried: RuleTry) -> bool {
        // The try's one step goes first, before anything else here can touch the history:
        // put back, the show is as it was and Undo is as it was.
        if tried.step {
            self.history.forget_top();
        }
        // The project below brings Master back; the fade and a Path Light end here.
        self.end_path_light_of(&tried);
        self.cancel_master_fade();
        if tried.cues.since != self.cues.since {
            self.cue_stop();
        }
        let ambient = self.project.ambient != tried.project.ambient;
        let sent = self.sent_out_since(&tried);
        let prev = std::mem::replace(&mut self.project, *tried.project);
        self.reconcile_after_project_change(&prev);
        self.dirty = tried.dirty;
        if ambient {
            self.keep_room_ambient();
        }
        if tried.cues.since.is_none() {
            self.cues = tried.cues;
        }
        self.taken = tried.taken;
        if self.cues.since.is_none() {
            self.give_back_surfaces();
        }
        if self.ambient.asked_for() != tried.ambient {
            self.ambient_show(tried.ambient);
        }
        self.rules.held = tried.held;
        self.rules.active_spells = tried.active_spells;
        self.rules.wall_toast = None;
        self.rules.notice_lightbar = None;
        self.rules.flashes.clear();
        self.status = format!("{PUT_BACK_DONE}{sent}");
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "rule_tries_tests.rs"]
mod tests;
