//! The one road every notification takes, wherever it comes from: the computer's own toasts
//! ([`lumap_sources::live_input::notices`]), the webhook `/api/notify` and the phone remote,
//! OSC `/notify`, `Command::DispatchNotification` (MCP, the lab, the palette), the test buttons,
//! and a rule's own `/notify` patch.
//!
//! [`NoticeGate::judge`] is the one place that decides what happens to each:
//!
//! - **The same again** (same title and body, any source) within [`SAME_WITHIN`] seconds is
//!   dropped: a webhook retried, or a phone message mirrored to the computer, shows once.
//! - **A flood**: more than [`FLOOD_MAX`] within [`FLOOD_WINDOW`] seconds, the rest are held
//!   back (counted, not shown, no rules).
//! - **The wall** (the banners and glows) stays quiet while a show has the room, unless the show
//!   itself maps a notifications banner or glow on one of its surfaces; and in a blackout.
//! - **Rules** hear every notification that passes except one a rule sent itself, so a rule
//!   cannot set itself off (the rule engine's own re-entrancy guard is the second lock).
//! - **Words**: a computer's own toast's words go to the wall and to the rules only. The
//!   companion's event feed, the status line and the Automations card's recent list get the
//!   app's name instead. Nothing is ever written to disk.
//!
//! A notice someone sent on purpose (a test button, the lab, a direct call) skips the
//! de-duplication and the flood limit, never the rest.

use super::Editor;
use lumap_core::command::Actor;
use lumap_core::project::SourceKind;
use lumap_core::rules::{Notification, RuleEvent, RuleTrigger};
use lumap_core::words::count;
use lumap_sources::live_input::notices::{self, NoticeFeed, Picture};
use std::collections::VecDeque;
use std::time::Instant;

/// Seconds within which the same notification again is dropped.
pub const SAME_WITHIN: f64 = 8.0;
/// The window the flood limit counts over, in seconds.
pub const FLOOD_WINDOW: f64 = 10.0;
/// The most notifications that pass within [`FLOOD_WINDOW`].
pub const FLOOD_MAX: usize = 6;

/// Where a notification came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeOrigin {
    /// The computer's own notification centre.
    System,
    /// The webhook `/api/notify` (also what the phone page posts).
    Web,
    /// OSC `/notify` or MIDI.
    Osc,
    /// A command from the phone remote.
    Phone,
    /// An agent: MCP, the lab, the room assistant.
    Agent,
    /// A person on purpose: a test button, the palette, a shortcut.
    Hand,
    /// A rule's own action.
    Rule,
}

impl NoticeOrigin {
    /// The origin of a command sent by `actor`.
    #[must_use]
    pub fn from_actor(actor: Actor) -> Self {
        match actor {
            Actor::Person | Actor::Palette | Actor::Shortcut => Self::Hand,
            Actor::Lab | Actor::Mcp | Actor::Assistant => Self::Agent,
            Actor::PhoneRemote => Self::Phone,
            Actor::Osc | Actor::Midi => Self::Osc,
            Actor::Rule => Self::Rule,
        }
    }

    /// Short name for the companion feed.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "computer",
            Self::Web => "webhook",
            Self::Osc => "osc",
            Self::Phone => "phone",
            Self::Agent => "agent",
            Self::Hand => "hand",
            Self::Rule => "rule",
        }
    }

    /// Sent on purpose: skips the de-duplication and the flood limit.
    fn deliberate(self) -> bool {
        self == Self::Hand
    }

    /// Whether its words may go further than the wall and the rules.
    fn shares_words(self) -> bool {
        self != Self::System
    }
}

/// What the room is doing when a notification comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moment {
    /// A show has the room.
    pub show_running: bool,
    /// The show maps a notifications banner or glow itself.
    pub show_allows: bool,
    /// The projectors are blacked out.
    pub blackout: bool,
}

/// Where a notification that passed goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    /// Onto the wall's banners and glows.
    pub wall: bool,
    /// Into the rules.
    pub rules: bool,
    /// Its words to the companion feed, the status line and the recent list.
    pub share_words: bool,
}

/// What [`NoticeGate::judge`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It goes on, this way.
    Pass(Route),
    /// The same one came a moment ago.
    Same,
    /// Too many at once.
    Flood,
}

/// What the road remembers between notifications.
#[derive(Debug, Default)]
pub struct NoticeGate {
    /// `(when, title and body)` of the ones that passed lately.
    lately: VecDeque<(f64, String)>,
    /// When the ones within the flood window passed.
    passed: VecDeque<f64>,
    /// How many were dropped as the same again or as a flood.
    pub held_back: u64,
}

impl NoticeGate {
    /// Decides what happens to `n` from `origin` at `now` (seconds on the editor's clock).
    pub fn judge(
        &mut self,
        origin: NoticeOrigin,
        n: &Notification,
        m: Moment,
        now: f64,
    ) -> Verdict {
        let fresh = |t: f64, window: f64| t <= now && now - t < window;
        self.lately.retain(|(t, _)| fresh(*t, SAME_WITHIN));
        self.passed.retain(|t| fresh(*t, FLOOD_WINDOW));
        if !origin.deliberate() {
            let key = key(n);
            if self.lately.iter().any(|(_, k)| *k == key) {
                self.held_back += 1;
                return Verdict::Same;
            }
            if self.passed.len() >= FLOOD_MAX {
                self.held_back += 1;
                return Verdict::Flood;
            }
            self.lately.push_back((now, key));
            self.passed.push_back(now);
        }
        Verdict::Pass(Route {
            wall: !m.blackout && (!m.show_running || m.show_allows),
            rules: origin != NoticeOrigin::Rule,
            share_words: origin.shares_words(),
        })
    }
}

/// What makes two notifications the same: their words, or their topic when they have none.
fn key(n: &Notification) -> String {
    if n.title.is_empty() && n.body.is_empty() {
        format!("#{}", n.topic.to_lowercase())
    } else {
        format!("{}\u{1f}{}", n.title.to_lowercase(), n.body.to_lowercase())
    }
}

impl Editor {
    /// What the room is doing, for [`NoticeGate::judge`].
    #[must_use]
    pub fn notice_moment(&self) -> Moment {
        Moment {
            show_running: !self.wall_can_be_borrowed(),
            show_allows: self.show_maps_notices(),
            blackout: self.project.blackout,
        }
    }

    /// True when a visible surface of the show shows a notifications banner or glow.
    fn show_maps_notices(&self) -> bool {
        self.project.surfaces.iter().any(|s| {
            s.visible
                && self.project.source(&s.source).is_some_and(|src| {
                    matches!(
                        src.kind,
                        SourceKind::Notifications { .. } | SourceKind::NoticeGlow { .. }
                    )
                })
        })
    }

    /// True when an enabled rule listens to notifications, so the computer's own are read even
    /// with no banner or glow on the wall.
    #[must_use]
    pub fn wants_system_notices(&self) -> bool {
        self.project
            .rules
            .iter()
            .any(|r| r.enabled && matches!(r.trigger, RuleTrigger::Notification { .. }))
    }

    /// Takes the computer's new notifications from `feed` down the one road; once a frame.
    /// Returns how many passed.
    pub fn pump_system_notices(&mut self, feed: &dyn NoticeFeed, now_s: f64) -> usize {
        if self.wants_system_notices() {
            feed.want();
        }
        let mut passed = 0;
        for n in feed.take() {
            let origin = if n.by_hand {
                NoticeOrigin::Hand
            } else {
                NoticeOrigin::System
            };
            let note = Notification::new(&n.app, &n.title, &n.body);
            if self
                .receive_notice(origin, note, n.picture, now_s)
                .is_some()
            {
                passed += 1;
            }
        }
        passed
    }

    /// The one road: judges `notice` and sends it to the wall, the rules, the companion feed
    /// and the recent list as [`NoticeGate::judge`] decides. Returns how many rules fired, or
    /// `None` when it was held back.
    #[allow(clippy::needless_pass_by_value)]
    pub fn receive_notice(
        &mut self,
        origin: NoticeOrigin,
        notice: Notification,
        picture: Option<Picture>,
        now_s: f64,
    ) -> Option<usize> {
        let moment = self.notice_moment();
        let route = match self.notices.judge(origin, &notice, moment, now_s) {
            Verdict::Pass(route) => route,
            held => {
                self.status = match held {
                    Verdict::Same => {
                        format!("Notification from {} came again: shown once.", notice.topic)
                    }
                    _ => format!(
                        "Too many notifications at once: {} held back so far.",
                        self.notices.held_back
                    ),
                };
                return None;
            }
        };
        let fired = if route.rules {
            self.dispatch_rule_event(RuleEvent::Notification(notice.clone()), now_s)
        } else {
            0
        };
        let title = if notice.title.is_empty() {
            notice.topic.clone()
        } else {
            notice.title.clone()
        };
        if route.wall {
            notices::push_picture(&notice.topic, &title, &notice.body, picture);
        }
        self.tell_about_notice(origin, route, &notice, &title, fired);
        Some(fired)
    }

    /// The companion feed, the recent list and the status line, with a computer toast's words
    /// left out.
    fn tell_about_notice(
        &mut self,
        origin: NoticeOrigin,
        route: Route,
        notice: &Notification,
        title: &str,
        fired: usize,
    ) {
        let (title, body) = if route.share_words {
            (title.to_string(), notice.body.clone())
        } else {
            (notice.topic.clone(), String::new())
        };
        if self.project.companion.enabled {
            let mut data = serde_json::json!({
                "topic": notice.topic,
                "origin": origin.label(),
                "fired_rules": fired,
                "on_wall": route.wall,
            });
            if route.share_words {
                data["title"] = serde_json::json!(title);
                data["body"] = serde_json::json!(body);
            }
            self.push_companion_event(
                lumap_core::companion::CompanionEventKind::Notification,
                format!("[{}] {title}", notice.topic),
                Some(self.companion.position),
                Some(data),
            );
        }
        self.rules
            .recent
            .push_front(super::rules::NotificationRecord {
                topic: notice.topic.clone(),
                title: title.clone(),
                body,
                fired_rules: fired,
                at: Instant::now(),
            });
        while self.rules.recent.len() > RECENT {
            self.rules.recent.pop_back();
        }
        let wall = if route.wall { "" } else { " (wall kept quiet)" };
        self.status = if fired > 0 {
            format!(
                "Notification [{}: {title}] -> fired {rules}{wall}",
                notice.topic,
                rules = count(fired, "rule")
            )
        } else {
            format!(
                "Notification [{}: {title}] (no matching rule){wall}",
                notice.topic
            )
        };
    }
}

/// How many the Automations card's recent list keeps.
const RECENT: usize = 12;

#[cfg(test)]
#[path = "notify_tests.rs"]
mod tests;
