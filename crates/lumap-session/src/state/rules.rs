//! IFTTT runtime: evaluates [`Rule`]s against incoming notifications, cues, Ambient state,
//! camera zones/gestures, controller buttons, and time-of-day transitions, firing controller
//! haptics, notification lightbar flashes, projector wall toasts, cues, and parameters.

use super::Editor;
use lumap_core::cammap::{CamEvent, CamKey};
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::rules::{
    FiredRule, Notification, Rule, RuleAction, RuleContext, RuleEngine, RuleEvent, RuleTrigger,
};
use lumap_core::undo::Command;
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct SetRules {
    before: Vec<Rule>,
    after: Vec<Rule>,
}

impl Command<Project> for SetRules {
    fn apply(&self, p: &mut Project) {
        p.rules.clone_from(&self.after);
    }
    fn revert(&self, p: &mut Project) {
        p.rules.clone_from(&self.before);
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Recent notifications kept for the Automations card and `/lab/state`.
const MAX_RECENT_NOTIFICATIONS: usize = 12;

/// One logged incoming notification for UI/lab telemetry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationRecord {
    /// Normalised topic (`"alert"`, `"doorbell"`, `"notice"`, …).
    pub topic: String,
    /// Notification headline.
    pub title: String,
    /// Optional detail body.
    pub body: String,
    /// How many IFTTT rules fired for this notification.
    pub fired_rules: usize,
    /// Local wall-clock timestamp when received.
    pub at: Instant,
}

/// Live IFTTT runtime state stored on [`Editor`].
#[derive(Debug, Default)]
pub struct RuleRuntime {
    /// Cooldown-aware evaluator.
    pub engine: RuleEngine,
    /// Most recent incoming notifications (newest first).
    pub recent: VecDeque<NotificationRecord>,
    /// Temporary `(rgb, blink, expiry)` lightbar override with `Notification` priority.
    pub notice_lightbar: Option<([u8; 3], bool, Instant)>,
    /// Temporary projector wall banner `(text, accent_rgb, started, until)`.
    pub wall_toast: Option<(String, [u8; 3], Instant, Instant)>,
    /// Last firing time per rule id for glowing UI feedback dots.
    pub last_fired_ui: HashMap<String, Instant>,
    /// Re-entrancy guard preventing rule actions from triggering recursive rule storms.
    dispatching: bool,
    /// Edge detector for Ambient mode visibility transitions.
    prev_ambient_showing: Option<bool>,
    /// Edge detector for local clock day-part transitions.
    prev_day_part: Option<&'static str>,
    /// Previous controller button mask for rising-edge button triggers.
    prev_pad_buttons: u16,
}

impl Editor {
    fn edit_rules(&mut self, label: impl Into<String>, f: impl FnOnce(&mut Vec<Rule>)) -> bool {
        let mut after = self.project.rules.clone();
        f(&mut after);
        if after == self.project.rules {
            return false;
        }
        let before = std::mem::replace(&mut self.project.rules, after.clone());
        self.history.commit();
        self.history
            .push_applied(Some(label.into()), Box::new(SetRules { before, after }));
        self.history.commit();
        self.dirty = true;
        self.invalidate_frame_scenes();
        if self.show_mode {
            self.autosave_now();
        }
        true
    }

    /// Adds a [`Rule`] with a unique id (undoable in both edit mode and live mode).
    pub fn add_rule(&mut self, mut rule: Rule) -> String {
        let base = if rule.id.trim().is_empty() {
            "rule"
        } else {
            rule.id.trim()
        };
        rule.id = self.fresh_id(base);
        let id = rule.id.clone();
        let label = format!("Add rule {id}");
        self.edit_rules(label, move |rules| rules.push(rule));
        id
    }

    /// Removes a rule by id.
    pub fn remove_rule(&mut self, id: &str) -> bool {
        let target = id.to_string();
        self.edit_rules(format!("Remove rule {id}"), move |rules| {
            rules.retain(|r| r.id != target);
        })
    }

    /// Enables or disables a rule by id.
    pub fn set_rule_enabled(&mut self, id: &str, enabled: bool) -> bool {
        if !self.project.rules.iter().any(|r| r.id == id) {
            return false;
        }
        let target = id.to_string();
        let label = format!("{} rule {id}", if enabled { "Enable" } else { "Disable" });
        self.edit_rules(label, move |rules| {
            if let Some(r) = rules.iter_mut().find(|r| r.id == target) {
                r.enabled = enabled;
            }
        });
        true
    }

    /// Dispatches an incoming [`Notification`] into the IFTTT engine and records it.
    pub fn dispatch_notification(&mut self, notice: Notification, now_s: f64) -> usize {
        let fired = self.dispatch_rule_event(RuleEvent::Notification(notice.clone()), now_s);
        let title = if notice.title.is_empty() {
            notice.topic.clone()
        } else {
            notice.title
        };
        // An OSC /notify or a phone notification also reaches the wall's notification banner
        // and glow, as a computer notification does.
        lumap_sources::live_input::notices::push(&notice.topic, &title, &notice.body);
        if self.project.companion.enabled {
            self.push_companion_event(
                lumap_core::companion::CompanionEventKind::Notification,
                format!("[{}] {title}", notice.topic),
                Some(self.companion.position),
                Some(serde_json::json!({
                    "topic": notice.topic,
                    "title": title,
                    "body": notice.body,
                    "fired_rules": fired,
                })),
            );
        }
        self.rules.recent.push_front(NotificationRecord {
            topic: notice.topic.clone(),
            title: title.clone(),
            body: notice.body,
            fired_rules: fired,
            at: Instant::now(),
        });
        while self.rules.recent.len() > MAX_RECENT_NOTIFICATIONS {
            self.rules.recent.pop_back();
        }
        self.status = if fired > 0 {
            format!(
                "Notification [{}: {title}] -> fired {fired} rule(s)",
                notice.topic
            )
        } else {
            format!(
                "Notification [{}: {title}] (no matching rule)",
                notice.topic
            )
        };
        fired
    }

    /// Current room snapshot evaluated against `IF` conditions and `run_during_show`.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn rule_context(&self) -> RuleContext {
        RuleContext {
            hour: (self.local_hour().rem_euclid(24.0).floor() as u8) % 24,
            ambient_on: self.ambient.showing(),
            show_running: !self.wall_can_be_borrowed(),
        }
    }

    /// True while a rule's actions are being carried out: what changes now is automation, not
    /// a person's hand (the manual override tells the two apart by this).
    #[must_use]
    pub fn rule_is_acting(&self) -> bool {
        self.rules.dispatching
    }

    /// Evaluates `event` against enabled project rules and executes matching actions.
    #[allow(clippy::needless_pass_by_value)]
    pub fn dispatch_rule_event(&mut self, event: RuleEvent, now_s: f64) -> usize {
        if self.rules.dispatching || self.project.rules.is_empty() {
            return 0;
        }
        self.rules.dispatching = true;
        let rules = self.project.rules.clone();
        let ctx = self.rule_context();
        let fired = self
            .rules
            .engine
            .evaluate_with_context(&rules, &event, &ctx, now_s);
        let now = Instant::now();
        for f in &fired {
            self.rules.last_fired_ui.insert(f.rule_id.clone(), now);
            self.execute_rule_actions(f, now_s, now);
        }
        self.rules.dispatching = false;
        fired.len()
    }

    /// Fires one rule immediately from the UI or `/lab` Test button (bypassing cooldown).
    pub fn test_rule(&mut self, rule_id: &str, now_s: f64) -> bool {
        let Some(rule) = self.project.rules.iter().find(|r| r.id == rule_id).cloned() else {
            return false;
        };
        let sample = match &rule.trigger {
            RuleTrigger::Notification { topic } => {
                let t = if topic.trim().is_empty() || topic.trim() == "*" {
                    "notice"
                } else {
                    topic.trim()
                };
                Some(Notification::new(
                    t,
                    &rule.name,
                    "Triggered via test button",
                ))
            }
            _ => None,
        };
        let fired = self.rules.engine.trigger_one(&rule, sample.clone(), now_s);
        let now = Instant::now();
        self.rules.last_fired_ui.insert(fired.rule_id.clone(), now);
        self.execute_rule_actions(&fired, now_s, now);
        if let Some(n) = sample {
            self.rules.recent.push_front(NotificationRecord {
                topic: n.topic,
                title: n.title,
                body: n.body,
                fired_rules: 1,
                at: now,
            });
            while self.rules.recent.len() > MAX_RECENT_NOTIFICATIONS {
                self.rules.recent.pop_back();
            }
        }
        self.status = format!("Tested rule: {}", fired.rule_name);
        true
    }

    /// Dispatches camera zone & gesture rising edges into the IFTTT engine.
    pub fn dispatch_camera_rules(&mut self, edges: &[CamEvent], now_s: f64) {
        for e in edges {
            if e.value < 0.5 {
                continue;
            }
            let ev = match &e.key {
                CamKey::Zone { zone } => RuleEvent::CameraZone { zone: zone.clone() },
                CamKey::Gesture { gesture } => RuleEvent::HandGesture {
                    gesture: format!("{gesture:?}").to_ascii_lowercase(),
                },
            };
            self.dispatch_rule_event(ev, now_s);
        }
    }

    /// True when any enabled rule listens to controller buttons or drives haptics/lamp.
    #[must_use]
    pub fn rules_need_gamepad(&self) -> bool {
        self.project.rules.iter().filter(|r| r.enabled).any(|r| {
            matches!(r.trigger, RuleTrigger::GamepadButton { .. })
                || r.actions.iter().any(|a| {
                    matches!(
                        a,
                        RuleAction::Rumble { .. }
                            | RuleAction::LightbarFlash { .. }
                            | RuleAction::LampMode { .. }
                    )
                })
        })
    }

    /// Checks Ambient visibility, `DayPart` transitions, and controller button edges for rules.
    pub fn tick_rule_edges(&mut self, now_s: f64, pad_buttons: u16, pad_connected: bool) {
        let showing = self.ambient.showing();
        if let Some(prev) = self.rules.prev_ambient_showing {
            if prev != showing {
                self.dispatch_rule_event(RuleEvent::AmbientChanged { on: showing }, now_s);
            }
        }
        self.rules.prev_ambient_showing = Some(showing);

        let hour = self.local_hour();
        let part = lumap_core::project::DAY_PARTS
            .iter()
            .find(|p| p.hours.holds(hour))
            .map_or("night", |p| p.name);
        if let Some(prev) = self.rules.prev_day_part {
            if prev != part {
                self.dispatch_rule_event(
                    RuleEvent::DayPart {
                        part: part.to_string(),
                    },
                    now_s,
                );
            }
        }
        self.rules.prev_day_part = Some(part);

        if pad_connected && !self.builtin_game_active() {
            let rising = pad_buttons & !self.rules.prev_pad_buttons;
            if rising != 0 {
                for &(mask, name) in BUTTON_NAMES {
                    if (rising & mask) != 0 {
                        self.dispatch_rule_event(
                            RuleEvent::GamepadButton {
                                button: name.to_string(),
                            },
                            now_s,
                        );
                    }
                }
            }
            self.rules.prev_pad_buttons = pad_buttons;
        } else {
            self.rules.prev_pad_buttons = 0;
        }
    }

    /// Current fading projector wall toast `(text, accent_rgb, alpha)` if active.
    #[must_use]
    pub fn active_wall_toast(&self, now: Instant) -> Option<(&str, [u8; 3], f32)> {
        let (text, rgb, started, until) = self.rules.wall_toast.as_ref()?;
        if now >= *until {
            return None;
        }
        let fade_in =
            (now.saturating_duration_since(*started).as_secs_f32() / 0.22).clamp(0.0, 1.0);
        let fade_out = (until.saturating_duration_since(now).as_secs_f32() / 0.5).clamp(0.0, 1.0);
        Some((text.as_str(), *rgb, fade_in.min(fade_out)))
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::too_many_lines
    )]
    fn execute_rule_actions(&mut self, fired: &FiredRule, now_s: f64, now: Instant) {
        let notice_color = fired.notification.as_ref().and_then(|n| n.color);
        let mut toast_accent = notice_color.unwrap_or([56, 189, 248]);
        for action in &fired.actions {
            match action {
                RuleAction::Rumble { spec } => {
                    self.game_rumble_control(&ParamValue::Text(spec.clone()));
                }
                RuleAction::LightbarFlash {
                    rgb,
                    duration_ms,
                    blink,
                } => {
                    let colour = notice_color.unwrap_or(*rgb);
                    toast_accent = colour;
                    if !self.project.blackout {
                        let ms = u64::from((*duration_ms).clamp(200, 15_000));
                        self.rules.notice_lightbar =
                            Some((colour, *blink, now + Duration::from_millis(ms)));
                        let (on, off) = if *blink { (22, 22) } else { (0, 0) };
                        self.set_lightbar(colour, on, off);
                    }
                }
                RuleAction::LampMode { mode } => {
                    let target = *mode;
                    self.game_settings(|g| g.lightbar.lamp_mode = target);
                }
                RuleAction::CueGo { cue } => {
                    let id = (!cue.trim().is_empty()).then(|| cue.trim().to_string());
                    let _ = self.dispatch(
                        lumap_core::command::CommandEnvelope::new(
                            lumap_core::command::Actor::Rule,
                            lumap_core::command::Command::GoCue { id },
                        ),
                        now_s,
                    );
                }
                RuleAction::Ambient { on } => {
                    let _ = self.dispatch(
                        lumap_core::command::CommandEnvelope::new(
                            lumap_core::command::Actor::Rule,
                            lumap_core::command::Command::ShowAmbient { on: *on },
                        ),
                        now_s,
                    );
                }
                RuleAction::Param { address, value } => {
                    let _ = self.dispatch(
                        lumap_core::command::CommandEnvelope::new(
                            lumap_core::command::Actor::Rule,
                            lumap_core::command::Command::SetParam {
                                address: address.clone(),
                                value: value.clone(),
                            },
                        ),
                        now_s,
                    );
                }
                RuleAction::WallToast { text, duration_ms } => {
                    if !self.project.blackout {
                        let msg = if !text.trim().is_empty() {
                            text.trim().to_string()
                        } else if let Some(n) = &fired.notification {
                            match (n.title.is_empty(), n.body.is_empty()) {
                                (false, false) => format!("{}: {}", n.title, n.body),
                                (false, true) => n.title.clone(),
                                (true, false) => n.body.clone(),
                                (true, true) => format!("Notification: {}", n.topic),
                            }
                        } else {
                            fired.rule_name.clone()
                        };
                        let ms = u64::from((*duration_ms).clamp(500, 15_000));
                        self.rules.wall_toast =
                            Some((msg, toast_accent, now, now + Duration::from_millis(ms)));
                    }
                }
                RuleAction::Blackout { on } => {
                    let _ = self.dispatch(
                        lumap_core::command::CommandEnvelope::new(
                            lumap_core::command::Actor::Rule,
                            lumap_core::command::Command::SetParam {
                                address: "/show/blackout".into(),
                                value: ParamValue::Bool(*on),
                            },
                        ),
                        now_s,
                    );
                }
                RuleAction::ShowSurface { surface, visible } => {
                    let _ = self.dispatch(
                        lumap_core::command::CommandEnvelope::new(
                            lumap_core::command::Actor::Rule,
                            lumap_core::command::Command::SetParam {
                                address: format!("/surface/{}/visible", surface.trim()),
                                value: ParamValue::Bool(*visible),
                            },
                        ),
                        now_s,
                    );
                }
                RuleAction::FlashSurface {
                    surface,
                    rgb,
                    duration_ms,
                } => {
                    if !self.project.blackout {
                        let ms = u64::from((*duration_ms).clamp(200, 15_000));
                        self.rules.notice_lightbar =
                            Some((*rgb, true, now + Duration::from_millis(ms)));
                        self.set_lightbar(*rgb, 22, 22);
                        self.rules.wall_toast = Some((
                            format!("Flash {surface}"),
                            *rgb,
                            now,
                            now + Duration::from_millis(ms),
                        ));
                    }
                }
            }
        }
    }
}

const BUTTON_NAMES: &[(u16, &str)] = &[
    (GamepadButtons::SOUTH, "south"),
    (GamepadButtons::EAST, "east"),
    (GamepadButtons::WEST, "west"),
    (GamepadButtons::NORTH, "north"),
    (GamepadButtons::L1, "l1"),
    (GamepadButtons::R1, "r1"),
    (GamepadButtons::OPTIONS, "options"),
    (GamepadButtons::SHARE, "share"),
];

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn notification_fires_controller_rumble_lightbar_flash_and_wall_toast() {
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule::preset("notification_rumble").unwrap());

        let count = e.dispatch_notification(
            Notification::new("doorbell", "Front Door", "Visitor waiting"),
            10.0,
        );
        assert_eq!(count, 1);
        assert!(e.game.pending_rumble.is_some());
        assert!(e.rules.notice_lightbar.is_some());
        assert_eq!(e.rules.recent.len(), 1);
        assert_eq!(e.rules.recent[0].fired_rules, 1);

        let toast = e.active_wall_toast(Instant::now() + Duration::from_millis(250));
        assert!(toast.is_some());
        assert_eq!(toast.unwrap().0, "Front Door: Visitor waiting");

        let (_, on, off) = e.eval_lamp(10.0);
        assert_eq!(e.game.lamp_owner, "Notification");
        assert_eq!((on, off), (22, 22));
    }

    #[test]
    fn blackout_suppresses_haptics_lightbar_flash_and_wall_toast() {
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule::preset("urgent_alert").unwrap());
        e.edit(|p| p.blackout = true);

        let count = e.dispatch_notification(Notification::new("alert", "Test Alert", ""), 5.0);
        assert_eq!(count, 1);
        assert!(e.game.pending_rumble.is_none());
        assert!(e.rules.notice_lightbar.is_none());
        assert!(e.rules.wall_toast.is_none());
    }

    #[test]
    fn gamepad_button_edge_triggers_rule_when_game_is_off() {
        let mut e = Editor::new(demo_project(), None);
        e.add_rule(Rule::preset("pad_ambient").unwrap());
        e.tick_rule_edges(1.0, 0, true);
        assert!(e.game.pending_rumble.is_none());

        // Press Triangle / North button -> fires rule once.
        e.tick_rule_edges(2.0, GamepadButtons::NORTH, true);
        assert!(e.game.pending_rumble.take().is_some());

        // Holding it down on next frame does not re-trigger.
        e.tick_rule_edges(3.0, GamepadButtons::NORTH, true);
        assert!(e.game.pending_rumble.is_none());
    }
}
