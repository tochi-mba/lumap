//! Trying an automation by hand: it does for real what it would do by itself, never while a
//! show runs, and what it changed can be put back.

use super::Editor;
use lumap_core::cues::CueRunner;
use lumap_core::project::Project;
use std::time::{Duration, Instant};

/// Why a rule is not tried while the show runs.
pub const NOT_IN_A_SHOW: &str =
    "The show is running, and this would change it for real. Stop the show first, then try it.";

/// How long the way back is offered, as the length of most flashes and fades.
pub const PUT_BACK_FOR: Duration = Duration::from_secs(10);

/// What [`Editor::can_put_back`] and [`Editor::put_back_rule`] call camera zone `zone`.
pub fn zone_key(zone: &str) -> String {
    format!("zone {zone}")
}

/// What a tried rule or zone found, to put back.
#[derive(Debug)]
pub struct RuleTry {
    rule: String,
    project: Box<Project>,
    cues: CueRunner,
    ambient: bool,
    steps: usize,
    at: Instant,
}

impl Editor {
    /// Runs rule `id` now, as a press of *Try it* does, and keeps what was there before.
    ///
    /// # Errors
    /// While the show runs, and when there is no such rule.
    pub fn try_rule(&mut self, id: &str, now_s: f64, now: Instant) -> Result<(), String> {
        if !self.project.rules.iter().any(|r| r.id == id) {
            return Err("That automation is not in the show any more.".into());
        }
        self.try_for_real(id, now, |e| {
            e.test_rule(id, now_s);
        })
    }

    /// Fires camera zone `zone` now as if somebody walked through it, and keeps what was there
    /// before under [`zone_key`].
    ///
    /// # Errors
    /// While the show runs.
    pub fn try_zone(&mut self, zone: &str, now_s: f64, now: Instant) -> Result<(), String> {
        self.try_for_real(&zone_key(zone), now, |e| {
            e.test_fire_zone(zone, now_s);
        })
    }

    fn try_for_real(
        &mut self,
        key: &str,
        now: Instant,
        run: impl FnOnce(&mut Self),
    ) -> Result<(), String> {
        if self.show_mode {
            return Err(NOT_IN_A_SHOW.into());
        }
        self.stop_trying();
        let project = Box::new(self.project.clone());
        let cues = self.cues.clone();
        let ambient = self.ambient.asked_for();
        self.history.commit();
        run(self);
        self.history.commit();
        self.rules.tried = Some(RuleTry {
            rule: key.to_string(),
            project,
            cues,
            ambient,
            steps: self.history.undo_len(),
            at: now,
        });
        Ok(())
    }

    /// Whether what trying rule `id` changed can still be put back: for [`PUT_BACK_FOR`], while
    /// nobody has changed the show since and it does not run.
    pub fn can_put_back(&self, id: &str, now: Instant) -> bool {
        self.rules.tried.as_ref().is_some_and(|t| {
            t.rule == id
                && !self.show_mode
                && now.saturating_duration_since(t.at) < PUT_BACK_FOR
                && self.history.undo_len() == t.steps
        })
    }

    /// Puts the room back as it was before rule `id` was tried: the show, the cue and the
    /// ambient scene, and ends its notice, its flashes and its light. One undo step.
    pub fn put_back_rule(&mut self, id: &str, now: Instant) -> bool {
        if !self.can_put_back(id, now) {
            return false;
        }
        let Some(tried) = self.rules.tried.take() else {
            return false;
        };
        self.cancel_master_fade();
        if tried.cues.since != self.cues.since {
            self.cue_stop();
        }
        let ambient = self.project.ambient != tried.project.ambient;
        self.edit_named("Put back what the automation did", |p| *p = *tried.project);
        if ambient {
            self.keep_room_ambient();
        }
        if tried.cues.since.is_none() {
            self.cues = tried.cues;
        }
        if self.ambient.asked_for() != tried.ambient {
            self.ambient_show(tried.ambient);
        }
        self.rules.wall_toast = None;
        self.rules.notice_lightbar = None;
        self.rules.flashes.clear();
        self.status = "Put back as it was before you tried it.".into();
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_core::rules::{Rule, RuleAction, RuleTrigger};

    /// An editor whose one rule, "r", does `actions`.
    fn with_rule(actions: Vec<RuleAction>) -> Editor {
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule {
            id: "r".into(),
            name: "r".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: false,
            actions,
            cooldown_seconds: 0.0,
        });
        e
    }

    #[test]
    fn a_tried_rule_works_for_real_and_is_put_back() {
        let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
        let (show, now) = (e.project.clone(), Instant::now());
        assert!(!e.can_put_back("r", now));
        e.try_rule("r", 1.0, now).unwrap();
        assert!(e.project.blackout && e.can_put_back("r", now));
        assert!(e.put_back_rule("r", now));
        assert_eq!(e.project, show);
        assert!(!e.can_put_back("r", now), "once is enough");
        // And again: the second time is like the first.
        e.try_rule("r", 2.0, now).unwrap();
        assert!(e.project.blackout);
        assert!(e.put_back_rule("r", now));
        assert!(!e.project.blackout);
    }

    #[test]
    fn a_cue_and_the_ambient_scene_are_put_back_too() {
        let mut e = with_rule(vec![
            RuleAction::CueGo { cue: String::new() },
            RuleAction::Ambient { on: true },
        ]);
        e.store_cue("A look", 0.0);
        let now = Instant::now();
        e.try_rule("r", 1.0, now).unwrap();
        assert!(e.put_back_rule("r", now));
        assert!(!e.ambient.asked_for());
        assert!(e.cues.since.is_none(), "no cue is left running");
    }

    #[test]
    fn what_a_zone_did_is_put_back() {
        let mut e = with_rule(Vec::new());
        let map = &mut e.project.camera.map;
        let key = lumap_core::cammap::CamKey::Zone {
            zone: "door".into(),
        };
        map.learn(key, "/show/blackout", lumap_core::midimap::MidiMode::Switch);
        let now = Instant::now();
        e.try_zone("door", 1.0, now).unwrap();
        assert!(e.project.blackout);
        assert!(e.put_back_rule(&zone_key("door"), now));
        assert!(!e.project.blackout);
    }

    #[test]
    fn a_running_show_is_not_for_trying_things() {
        let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
        e.enter_show_mode();
        let refused = e.try_rule("r", 1.0, Instant::now());
        assert_eq!(refused, Err(NOT_IN_A_SHOW.into()));
        assert!(!e.project.blackout);
    }

    #[test]
    fn the_way_back_ends_with_time_and_with_the_next_edit() {
        let mut e = with_rule(vec![RuleAction::Blackout { on: true }]);
        let now = Instant::now();
        e.try_rule("r", 1.0, now).unwrap();
        assert!(!e.can_put_back("r", now + PUT_BACK_FOR));
        e.edit(|p| p.surfaces[0].visible = false);
        assert!(!e.can_put_back("r", now), "it would take that edit away");
    }
}
