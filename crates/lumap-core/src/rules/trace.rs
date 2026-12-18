//! What each rule did the last time its trigger came, and why: the one-line Live Trace on a
//! rule card ("Fired 2m ago", "Blocked: After sunset false").

use super::{Rule, RuleContext};

/// What happened when a rule's trigger came.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// It ran its actions.
    Fired,
    /// It ran, but one action could not do what it asked (the reason).
    FiredWithNote(String),
    /// The rule is switched off.
    Off,
    /// The rule has no actions.
    NoActions,
    /// A show was running and the rule does not run during shows.
    PausedForShow,
    /// An `AND IF` condition did not hold (its summary).
    Blocked(String),
    /// It fired a moment ago and waits out its cooldown (seconds left).
    Cooling(f64),
    /// A scheduled moment was missed by too long on wake and waited for its next time.
    SkippedLate(u32),
}

impl Outcome {
    /// True when the rule ran its actions.
    #[must_use]
    pub const fn fired(&self) -> bool {
        matches!(self, Self::Fired | Self::FiredWithNote(_))
    }
}

/// The last outcome of one rule, on the session clock.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleTrace {
    /// Session seconds when the trigger came.
    pub at: f64,
    /// What happened.
    pub outcome: Outcome,
}

impl RuleTrace {
    /// The trace line at `now_s`.
    #[must_use]
    pub fn line(&self, now_s: f64) -> String {
        let ago = ago(now_s - self.at);
        match &self.outcome {
            Outcome::Fired => format!("Fired {ago}"),
            Outcome::FiredWithNote(note) => format!("Fired {ago}, but {note}"),
            Outcome::Off => format!("Skipped {ago}: the rule is off"),
            Outcome::NoActions => format!("Skipped {ago}: nothing to do yet"),
            Outcome::PausedForShow => format!("Blocked {ago}: a show was running"),
            Outcome::Blocked(why) => format!("Blocked: {why} false ({ago})"),
            Outcome::Cooling(left) => {
                format!("Cooling down {ago}: {:.0}s left", left.max(0.0).ceil())
            }
            Outcome::SkippedLate(late_min) => {
                format!("Skipped {ago}: missed by {late_min} min")
            }
        }
    }
}

/// The trace line for a rule that may never have been triggered.
#[must_use]
pub fn line(trace: Option<&RuleTrace>, now_s: f64) -> String {
    trace.map_or_else(
        || "Waiting: not triggered yet".to_string(),
        |t| t.line(now_s),
    )
}

/// How long ago, said short: `just now`, `5s ago`, `2m ago`, `3h ago`.
#[must_use]
pub fn ago(seconds: f64) -> String {
    let s = if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    };
    if s < 2.0 {
        "just now".to_string()
    } else if s < 60.0 {
        format!("{:.0}s ago", s.floor())
    } else if s < 3600.0 {
        format!("{:.0}m ago", (s / 60.0).floor())
    } else {
        format!("{:.0}h ago", (s / 3600.0).floor())
    }
}

/// Every check the rule makes before it fires, as `(what, holds now)`: the show guard first,
/// then each `AND IF` condition, for the card's live checklist.
#[must_use]
pub fn checks(rule: &Rule, ctx: &RuleContext) -> Vec<(String, bool)> {
    let mut out = Vec::with_capacity(rule.conditions.len() + 1);
    if !rule.run_during_show {
        out.push(("No show running".to_string(), !ctx.show_running));
    }
    out.extend(
        rule.conditions
            .iter()
            .filter(|c| c.is_gate())
            .map(|c| (c.summary(), c.holds(ctx))),
    );
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::rules::{
        Notification, RuleAction, RuleCondition, RuleEngine, RuleEvent, RuleTrigger,
    };

    fn rule(conditions: Vec<RuleCondition>) -> Rule {
        Rule {
            id: "r".into(),
            name: "R".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions,
            run_during_show: false,
            actions: vec![RuleAction::Blackout { on: true }],
            cooldown_seconds: 10.0,
        }
    }

    fn ping() -> RuleEvent {
        RuleEvent::Notification(Notification::new("x", "y", ""))
    }

    #[test]
    fn the_trace_reports_fired_blocked_paused_and_cooling() {
        let mut engine = RuleEngine::default();
        let night = RuleContext {
            hour: 22,
            ..RuleContext::default()
        };
        let r = rule(vec![RuleCondition::SunIs { up: true }]);
        assert!(engine
            .evaluate_with_context(std::slice::from_ref(&r), &ping(), &night, 5.0)
            .is_empty());
        let t = engine.trace("r").unwrap();
        assert_eq!(t.outcome, Outcome::Blocked("Sun is up".into()));
        assert_eq!(t.line(5.0), "Blocked: Sun is up false (just now)");

        let day = RuleContext {
            sun_up: true,
            ..RuleContext::default()
        };
        assert_eq!(
            engine
                .evaluate_with_context(std::slice::from_ref(&r), &ping(), &day, 10.0)
                .len(),
            1
        );
        assert_eq!(engine.trace("r").unwrap().line(130.0), "Fired 2m ago");

        assert!(engine
            .evaluate_with_context(std::slice::from_ref(&r), &ping(), &day, 14.0)
            .is_empty());
        assert_eq!(
            engine.trace("r").unwrap().line(14.0),
            "Cooling down just now: 6s left"
        );

        let show = RuleContext {
            sun_up: true,
            show_running: true,
            ..RuleContext::default()
        };
        assert!(engine
            .evaluate_with_context(std::slice::from_ref(&r), &ping(), &show, 40.0)
            .is_empty());
        assert_eq!(engine.trace("r").unwrap().outcome, Outcome::PausedForShow);

        let mut off = r.clone();
        off.enabled = false;
        engine.evaluate_with_context(&[off], &ping(), &day, 60.0);
        assert_eq!(engine.trace("r").unwrap().outcome, Outcome::Off);

        let mut empty = r;
        empty.actions.clear();
        engine.evaluate_with_context(&[empty], &ping(), &day, 70.0);
        assert_eq!(
            engine.trace("r").unwrap().line(75.0),
            "Skipped 5s ago: nothing to do yet"
        );
    }

    #[test]
    fn a_trigger_that_does_not_match_leaves_the_trace_alone() {
        let mut engine = RuleEngine::default();
        let mut r = rule(Vec::new());
        r.trigger = RuleTrigger::WifiLost;
        engine.evaluate(&[r], &ping(), 1.0);
        assert!(engine.trace("r").is_none());
        assert_eq!(line(None, 1.0), "Waiting: not triggered yet");
    }

    #[test]
    fn notes_and_lines_read_plainly() {
        let t = RuleTrace {
            at: 0.0,
            outcome: Outcome::FiredWithNote("the atmosphere waits for the show".into()),
        };
        assert!(t.outcome.fired());
        assert_eq!(
            t.line(7200.0),
            "Fired 2h ago, but the atmosphere waits for the show"
        );
        assert_eq!(ago(f64::NAN), "just now");
        assert_eq!(ago(42.7), "42s ago");
        let p = RuleTrace {
            at: 0.0,
            outcome: Outcome::PausedForShow,
        };
        assert!(!p.outcome.fired());
        assert_eq!(p.line(3.0), "Blocked 3s ago: a show was running");
    }

    #[test]
    fn checks_list_the_show_guard_and_each_condition() {
        let mut r = rule(vec![
            RuleCondition::SunIs { up: false },
            RuleCondition::AmbientIs { on: true },
        ]);
        let ctx = RuleContext {
            ambient_on: true,
            ..RuleContext::default()
        };
        assert_eq!(
            checks(&r, &ctx),
            vec![
                ("No show running".to_string(), true),
                ("After sunset".to_string(), true),
                ("Ambient is on".to_string(), true),
            ]
        );
        r.run_during_show = true;
        assert_eq!(checks(&r, &ctx).len(), 2);

        r.set_end_policy(crate::rules::RuleEnd::While);
        r.set_catch_up_policy(crate::rules::CatchUpPolicy::Never);
        assert_eq!(checks(&r, &ctx).len(), 2);

        let late = RuleTrace {
            at: 0.0,
            outcome: Outcome::SkippedLate(65),
        };
        assert_eq!(late.line(0.0), "Skipped just now: missed by 65 min");
    }
}
