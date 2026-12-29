//! IFTTT runtime: evaluates [`Rule`]s against incoming notifications, cues, Ambient state,
//! camera zones/gestures, controller buttons, the clock, the sun, the battery, the Wi-Fi, the
//! room's presence, the music and the rig (the monitors are in `rules_watch.rs`), firing
//! controller haptics, lightbar flashes, wall toasts, surface flashes on the projector, cues,
//! atmospheres, pieces, the pet, and parameters. Everything a rule changes in the show goes
//! through the command bus, so show mode, blackout and the live lock apply to rules as they do
//! to a person. What a firing leaves in Undo is in `rule_steps.rs`.

use super::ambient::AmbientPreset;
use super::Editor;
use lumap_core::cammap::{CamEvent, CamKey};
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::rules::remap::RuleTargets;
use lumap_core::rules::{
    FiredRule, Notification, Rule, RuleAction, RuleEngine, RuleEvent, RuleTrigger,
};
use lumap_core::undo::Command as UndoCommand;
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

#[derive(Debug, Clone)]
struct SetRules {
    before: Vec<Rule>,
    after: Vec<Rule>,
}

impl UndoCommand<Project> for SetRules {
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

/// A rule's glow on one surface, on the show clock.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceFlash {
    /// The surface lit.
    pub surface: String,
    /// Its colour.
    pub rgb: [u8; 3],
    /// Show-clock seconds it started.
    pub from: f64,
    /// Show-clock seconds it ends.
    pub until: f64,
    /// Whether it comes at full light in quiet hours (a safety alert, or the one let through).
    pub through: bool,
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
    /// Surface flashes on the wall (or about to end).
    pub flashes: Vec<SurfaceFlash>,
    /// What the quiet hours remember (`quiet.rs`).
    pub(crate) quiet: super::quiet::QuietRuntime,
    /// Re-entrancy guard preventing rule actions from triggering recursive rule storms.
    pub(super) dispatching: bool,
    /// True while a firing (or a try) is being recorded as one undo step (`rule_steps.rs`).
    pub(super) automation_step: bool,
    /// The history's count of steps just after a rule's step was recorded, to fold into it.
    pub(super) automation_top: Option<u64>,
    /// What the rule tried last found, to put back.
    pub(super) tried: Option<super::rule_tries::RuleTry>,
    /// Live changes nothing records in Undo (a controller, OSC, MIDI, the phone, a cue Go),
    /// counted so a try knows the show changed under it (`rule_tries.rs`).
    pub(super) touches: u64,
    /// Edge detector for Ambient mode visibility transitions.
    prev_ambient_showing: Option<bool>,
    /// Previous controller button mask for rising-edge button triggers.
    prev_pad_buttons: u16,
    /// The clock, sun, device, room, music and presence monitors.
    pub(super) watch: super::rules_watch::Watches,
    /// Non-blocking bounded background worker for outbound smart home / webhook calls.
    webhook: Option<lumap_control::webhook::WebhookDispatcher>,
    /// Latest outbound webhook delivery status per target id `(ok, message, when)`.
    pub webhook_status: HashMap<String, (bool, String, Instant)>,
    /// Calls handed to the webhook worker, which nothing can take back: a tried rule says so.
    pub(super) sent_out: u64,
    /// Active rule-owned override snapshots (restored cleanly when rules end).
    pub held: lumap_core::rules::held::HeldRegistry,
    /// True once `held` has been hydrated from `project.extra`.
    pub(super) held_hydrated: bool,
    /// Rule ids that already fired/caught up in the current active state spell.
    pub(super) active_spells: HashSet<String>,
    /// Previous blackout state for detecting wake-from-blackout catch-up.
    pub(super) prev_blackout: Option<bool>,
    /// Previous show-running state for `ShowStarts` end triggers.
    pub(super) prev_show_running: Option<bool>,
}

impl RuleRuntime {
    pub(super) fn adopt_webhook(&mut self, old: &mut Self) {
        if let Some(w) = old.webhook.take() {
            self.webhook = Some(w);
        }
        if !old.webhook_status.is_empty() {
            self.webhook_status = std::mem::take(&mut old.webhook_status);
        }
    }
}

/// The atmosphere called `name` (its label or its id, any case, spaces or underscores).
#[must_use]
pub fn find_atmosphere(name: &str) -> Option<AmbientPreset> {
    let norm = |s: &str| s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    let want = norm(name);
    AmbientPreset::ALL
        .into_iter()
        .find(|p| norm(p.label()) == want || norm(&format!("{p:?}")) == want.replace('_', ""))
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
            // A rule changed while live belongs to the room: it is written to the show file.
            self.keep_rules_live();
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
        // The project's fresh ids do not look at rules, so a copy needs its own check.
        let stem = self.fresh_id(base);
        let taken = |id: &str| self.project.rules.iter().any(|r| r.id == id);
        let mut id = stem.clone();
        let mut n = 2;
        while taken(&id) {
            id = format!("{stem}-{n}");
            n += 1;
        }
        rule.id.clone_from(&id);
        let label = format!("Add rule {id}");
        self.edit_rules(label, move |rules| rules.push(rule));
        id
    }

    /// Adds the starter recipe `preset` fitted to this show (its surface, cue and zone names
    /// pointed at ones the show has). Returns the new rule's id and what was moved or missing,
    /// which is also put in the status line.
    pub fn add_starter_rule(&mut self, preset: &str) -> Option<(String, Vec<String>)> {
        let mut rule = Rule::preset(preset)?;
        let notes = rule.fit_to(&RuleTargets::of(&self.project));
        let name = rule.name.clone();
        let id = self.add_rule(rule);
        self.status = if notes.is_empty() {
            format!("Added \"{name}\"")
        } else {
            format!("Added \"{name}\": {}", notes.join("; "))
        };
        Some((id, notes))
    }

    /// What this room and computer can currently do, for filtering starter automation cards.
    #[must_use]
    pub fn room_capabilities(&self) -> lumap_core::rules::suggest::RoomCapabilities {
        let mut caps = lumap_core::rules::suggest::RoomCapabilities::from_project(&self.project);
        caps.has_camera |= self.rules.watch.camera_at.is_some() || self.presence.seeing;
        caps.has_battery |=
            self.power.laptop_percent.is_some() || self.rules.watch.last_battery.is_some();
        caps.has_controller |= !self.game.pads.pads.is_empty() || self.game.gamepad_state.connected;
        caps.has_remote |= self.remote.is_some();
        caps.has_music |= self.jukebox.playing() || self.rules.watch.last_music.0;
        caps
    }

    /// Keeps a suggested `rule` (after clearing any active preview trial), enables it, and
    /// returns `(rule_id, confirmation)` saying what will happen and when next.
    pub fn keep_suggested_rule(&mut self, mut rule: Rule) -> (String, String) {
        self.restore_any_rule_try();
        rule.enabled = true;
        let _ = rule.fit_to(&RuleTargets::of(&self.project));
        let summary = lumap_core::rules::suggest::describe_kept_rule(
            &rule,
            self.local_hour(),
            self.today_sun(),
        );
        let id = self.add_rule(rule);
        self.status.clone_from(&summary);
        (id, summary)
    }

    /// Puts `rule` in place of the rule with its id (one undo step; kept in the show file when
    /// changed live). Returns false when there is no such rule or nothing changed.
    pub fn replace_rule(&mut self, rule: Rule) -> bool {
        let target = rule.id.clone();
        if !self.project.rules.iter().any(|r| r.id == target) {
            return false;
        }
        self.edit_rules(format!("Edit rule {target}"), move |rules| {
            if let Some(slot) = rules.iter_mut().find(|r| r.id == target) {
                *slot = rule;
            }
        })
    }

    /// Removes a rule by id, ending any active hold first.
    pub fn remove_rule(&mut self, id: &str) -> bool {
        let now_s = self.sources.time();
        self.end_rule_hold(id, now_s);
        let target = id.to_string();
        self.edit_rules(format!("Remove rule {id}"), move |rules| {
            rules.retain(|r| r.id != target);
        })
    }

    /// Enables or disables a rule by id, ending any active hold when disabled.
    pub fn set_rule_enabled(&mut self, id: &str, enabled: bool) -> bool {
        if !self.project.rules.iter().any(|r| r.id == id) {
            return false;
        }
        if !enabled {
            let now_s = self.sources.time();
            self.end_rule_hold(id, now_s);
            self.rules.active_spells.remove(id);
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

    /// Sends a [`Notification`] asked for directly down the one notification road
    /// ([`super::notify`]): wall, rules, companion feed and recent list.
    pub fn dispatch_notification(&mut self, notice: Notification, now_s: f64) -> usize {
        self.receive_notice(super::notify::NoticeOrigin::Hand, notice, None, now_s)
            .unwrap_or(0)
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
        if self.rules.dispatching {
            return 0;
        }
        self.sync_held_from_project_once();
        self.rules.dispatching = true;
        let rules = self.project.rules.clone();
        let ctx = self.rule_context();
        let fired = self
            .rules
            .engine
            .evaluate_with_context(&rules, &event, &ctx, now_s);
        let now = Instant::now();
        self.note_what_comes(Some(&event));
        for f in &fired {
            self.rules.last_fired_ui.insert(f.rule_id.clone(), now);
            self.rules.active_spells.insert(f.rule_id.clone());
            let filtered = self.filter_hand_rule_actions(&event, f);
            self.execute_rule_actions(&filtered, now_s, now);
        }
        self.note_what_comes(None);
        self.rules.dispatching = false;
        self.end_rules_for_event(&event, now_s);
        fired.len()
    }

    /// Validates an incoming `/api/hook/<hook_id>` request against `project.smart_home.inbound_hooks`,
    /// checks its secret in constant time when configured, and dispatches [`RuleEvent::InboundHook`].
    pub fn dispatch_inbound_hook(
        &mut self,
        hook_id: &str,
        secret_or_header: Option<&str>,
        payload_json: &str,
        now_s: f64,
    ) -> Result<usize, String> {
        let id = hook_id.trim();
        if id.is_empty() {
            return Err("Missing inbound webhook id.".into());
        }
        let Some(hook) = self.project.smart_home.inbound_hook(id).cloned() else {
            return Err(format!("Unknown inbound webhook \"{id}\"."));
        };
        if !hook.has_secret() {
            // The caller gets no answer from this, so the person at the computer is told here.
            let why = format!(
                "Webhook \"{}\" has no secret, so it is off until you set one in Controllers.",
                hook.display_name()
            );
            self.status.clone_from(&why);
            return Err(why);
        }
        if !hook.matches_secret(secret_or_header) {
            return Err("Unauthorized: webhook secret did not match.".into());
        }
        let normalized_payload = if payload_json.trim().is_empty() {
            "{}".to_string()
        } else {
            payload_json.to_string()
        };
        let fired = self.dispatch_rule_event(
            RuleEvent::InboundHook {
                hook_id: hook.id.clone(),
                payload_json: normalized_payload,
            },
            now_s,
        );
        self.rules.recent.push_front(NotificationRecord {
            topic: format!("hook:{}", hook.id),
            title: hook.display_name().to_string(),
            body: String::new(),
            fired_rules: fired,
            at: Instant::now(),
        });
        while self.rules.recent.len() > MAX_RECENT_NOTIFICATIONS {
            self.rules.recent.pop_back();
        }
        Ok(fired)
    }

    /// Drains completed background outbound webhook results into `rules.webhook_status` without blocking.
    pub fn poll_webhooks(&mut self) -> usize {
        self.say_held_call();
        let Some(dispatcher) = &self.rules.webhook else {
            return 0;
        };
        let results = dispatcher.drain_results();
        let count = results.len();
        let now = Instant::now();
        for res in results {
            self.rules
                .webhook_status
                .insert(res.target_id, (res.ok, res.message, now));
        }
        count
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
        // A tested rule acts as a rule, not as a person: without this its own first action (an
        // atmosphere that dims the room, say) counted as a hand on the scene, the manual
        // override began, and the rule's next actions were refused by it.
        let was = std::mem::replace(&mut self.rules.dispatching, true);
        self.execute_rule_actions(&fired, now_s, now);
        self.rules.dispatching = was;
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

    /// Runs `rule`'s actions for real as a temporary preview without adding `rule` to the project.
    pub(super) fn execute_preview_rule(&mut self, rule: &Rule, now_s: f64) {
        let sample = lumap_core::rules::suggest::sample_notification_for(rule);
        let fired = FiredRule {
            rule_id: rule.id.clone(),
            rule_name: rule.name.clone(),
            actions: rule.actions.clone(),
            notification: sample,
        };
        let now = Instant::now();
        let was = std::mem::replace(&mut self.rules.dispatching, true);
        self.execute_rule_actions(&fired, now_s, now);
        self.rules.dispatching = was;
        self.status = format!("Trying for 10 seconds: {}", rule.name);
    }

    /// Tells the rules which camera zones and gestures were just pressed, whether or not they
    /// are also tied to something with Camera learn.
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
            matches!(
                r.trigger,
                RuleTrigger::GamepadButton { .. } | RuleTrigger::GamepadShake
            ) || r.actions.iter().any(|a| {
                matches!(
                    a,
                    RuleAction::Rumble { .. }
                        | RuleAction::LightbarFlash { .. }
                        | RuleAction::LampMode { .. }
                )
            })
        })
    }

    /// Checks Ambient visibility, the clock, the sun, presence, the quiet room, and controller
    /// button edges for rules. Called every frame.
    pub fn tick_rule_edges(&mut self, now_s: f64, pad_buttons: u16, pad_connected: bool) {
        self.poll_webhooks();
        let showing = self.ambient.showing();
        if let Some(prev) = self.rules.prev_ambient_showing {
            if prev != showing {
                self.dispatch_rule_event(RuleEvent::AmbientChanged { on: showing }, now_s);
            }
        }
        self.rules.prev_ambient_showing = Some(showing);

        self.tick_rule_watches(now_s);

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

    /// The surface flashes lit at show-clock `now_s`, as `(surface, rgb, strength 0..=1)`.
    /// None during a blackout.
    #[must_use]
    pub fn active_surface_flashes(&self, now_s: f64) -> Vec<(String, [u8; 3], f64)> {
        if self.project.blackout {
            return Vec::new();
        }
        self.rules
            .flashes
            .iter()
            .filter_map(|f| {
                let k = lumap_core::rules::watch::flash_level(now_s - f.from, f.until - f.from);
                (k > 0.0).then(|| (f.surface.clone(), f.rgb, k))
            })
            .collect()
    }

    /// The surfaces a rule's flash aimed at `needle` lights: the surface with that id, else
    /// every surface whose id holds it.
    fn flash_targets(&self, needle: &str) -> Vec<String> {
        let needle = needle.trim();
        if needle.is_empty() {
            return Vec::new();
        }
        if let Some(s) = self.project.surface(needle) {
            return vec![s.id.clone()];
        }
        let low = needle.to_ascii_lowercase();
        self.project
            .surfaces
            .iter()
            .filter(|s| s.id.to_ascii_lowercase().contains(&low))
            .map(|s| s.id.clone())
            .collect()
    }

    /// Sets a parameter for a rule through the command bus; a refusal goes in `notes`.
    pub(super) fn rule_param(
        &mut self,
        address: String,
        value: ParamValue,
        now_s: f64,
        notes: &mut Vec<String>,
    ) {
        let env = CommandEnvelope::new(Actor::Rule, Command::SetParam { address, value });
        if let Err(why) = self.dispatch(env, now_s) {
            notes.push(why);
        }
    }

    pub(super) fn rule_command(&mut self, command: Command, now_s: f64, notes: &mut Vec<String>) {
        if let Err(why) = self.dispatch(CommandEnvelope::new(Actor::Rule, command), now_s) {
            notes.push(why);
        }
    }
}

#[path = "rules_exec.rs"]
mod exec;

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
#[path = "rules_tests.rs"]
mod tests;

impl RuleRuntime {
    /// Whether the camera has provided an observation.
    pub fn has_camera_observation(&self) -> bool {
        self.watch.camera_at.is_some()
    }
}
