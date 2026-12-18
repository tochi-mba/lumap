//! IFTTT runtime: evaluates [`Rule`]s against incoming notifications, cues, Ambient state,
//! camera zones/gestures, controller buttons, the clock, the sun, the battery, the Wi-Fi, the
//! room's presence, the music and the rig (the monitors are in `rules_watch.rs`), firing
//! controller haptics, lightbar flashes, wall toasts, surface flashes on the projector, cues,
//! atmospheres, pieces, the pet, and parameters. Everything a rule changes in the show goes
//! through the command bus, so show mode, blackout and the live lock apply to rules as they do
//! to a person.

use super::ambient::AmbientPreset;
use super::Editor;
use lumap_core::cammap::{CamEvent, CamKey};
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::params::ParamValue;
use lumap_core::project::{Project, SourceKind};
use lumap_core::rules::remap::RuleTargets;
use lumap_core::rules::{
    FiredRule, Notification, Rule, RuleAction, RuleEngine, RuleEvent, RuleTrigger,
};
use lumap_core::undo::Command as UndoCommand;
use lumap_sources::live_input::gamepad::GamepadButtons;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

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
    /// Re-entrancy guard preventing rule actions from triggering recursive rule storms.
    dispatching: bool,
    /// What the rule tried last found, to put back.
    pub(super) tried: Option<super::rule_tries::RuleTry>,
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
    fn rule_param(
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

    fn rule_command(&mut self, command: Command, now_s: f64, notes: &mut Vec<String>) {
        if let Err(why) = self.dispatch(CommandEnvelope::new(Actor::Rule, command), now_s) {
            notes.push(why);
        }
    }

    fn execute_rule_actions(&mut self, fired: &FiredRule, now_s: f64, now: Instant) {
        let notice_color = fired.notification.as_ref().and_then(|n| n.color);
        let mut toast_accent = notice_color.unwrap_or([56, 189, 248]);
        let mut notes = Vec::new();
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
                    self.rule_command(Command::GoCue { id }, now_s, &mut notes);
                }
                RuleAction::Ambient { on } => {
                    self.rule_command(Command::ShowAmbient { on: *on }, now_s, &mut notes);
                }
                RuleAction::Param { address, value } => {
                    self.rule_param(address.clone(), value.clone(), now_s, &mut notes);
                }
                RuleAction::WallToast { text, duration_ms } => {
                    if !self.project.blackout {
                        let msg = toast_text(text, fired);
                        let ms = u64::from((*duration_ms).clamp(500, 15_000));
                        self.rules.wall_toast =
                            Some((msg, toast_accent, now, now + Duration::from_millis(ms)));
                    }
                }
                RuleAction::Blackout { on } => {
                    let address = "/show/blackout".to_string();
                    self.rule_param(address, ParamValue::Bool(*on), now_s, &mut notes);
                }
                _ => self.execute_room_action(action, now_s, &mut notes),
            }
        }
        if !notes.is_empty() {
            self.rules
                .engine
                .note_action(&fired.rule_id, now_s, notes.join("; "));
        }
    }

    /// The actions that change the room's pictures: surfaces, flashes, atmospheres, pieces
    /// and the pet.
    fn execute_room_action(&mut self, action: &RuleAction, now_s: f64, notes: &mut Vec<String>) {
        match action {
            RuleAction::ShowSurface { surface, visible } => {
                let id = surface.trim().to_string();
                let on = ParamValue::Bool(*visible);
                let pieces: Vec<String> = if self.project.ambient.piece(&id).is_some() {
                    vec![id.clone()]
                } else {
                    let on_surface = self.project.ambient.pieces.iter();
                    on_surface
                        .filter(|p| p.surface == id)
                        .map(|p| p.id.clone())
                        .collect()
                };
                let is_surface = self.project.surface(&id).is_some();
                if is_surface {
                    self.rule_param(format!("/surface/{id}/visible"), on.clone(), now_s, notes);
                }
                for p in &pieces {
                    self.rule_param(
                        format!("/ambient/piece/{p}/visible"),
                        on.clone(),
                        now_s,
                        notes,
                    );
                }
                if !is_surface && pieces.is_empty() {
                    notes.push(format!("there is no surface or piece called \"{id}\""));
                }
            }
            RuleAction::FlashSurface {
                surface,
                rgb,
                duration_ms,
            } => {
                if self.project.blackout {
                    notes.push("the room is blacked out".into());
                    return;
                }
                let targets = self.flash_targets(surface);
                if targets.is_empty() {
                    notes.push(format!("there is no surface called \"{}\"", surface.trim()));
                }
                let seconds = f64::from((*duration_ms).clamp(200, 15_000)) / 1000.0;
                for id in targets {
                    self.rules.flashes.retain(|f| f.surface != id);
                    self.rules.flashes.push(SurfaceFlash {
                        surface: id,
                        rgb: *rgb,
                        from: now_s,
                        until: now_s + seconds,
                    });
                }
                self.invalidate_frame_scenes();
            }
            // Through the bus, so a show that has the room refuses it as it refuses the
            // companion's changes, and a manual override keeps rules away from the scene.
            RuleAction::AmbientPreset { preset } => self.rule_command(
                Command::ApplyAtmosphere {
                    preset: preset.clone(),
                },
                now_s,
                notes,
            ),
            RuleAction::StylePack { pack } => {
                let value = ParamValue::Text(pack.name().to_string());
                self.rule_param("/ambient/style_pack".into(), value, now_s, notes);
            }
            RuleAction::AmbientPieceVisible { piece, visible } => {
                let address = format!("/ambient/piece/{}/visible", piece.trim());
                self.rule_param(address, ParamValue::Bool(*visible), now_s, notes);
            }
            RuleAction::CreatureAct { creature, pose } => {
                let want = creature.trim();
                let pets: Vec<String> = self
                    .project
                    .sources
                    .iter()
                    .filter(|s| matches!(s.kind, SourceKind::Pet(_)))
                    .filter(|s| want.is_empty() || s.id == want)
                    .map(|s| s.id.clone())
                    .collect();
                if pets.is_empty() {
                    notes.push("there is no pet in the show".into());
                }
                for id in pets {
                    let value = ParamValue::Text(pose.trim().to_string());
                    self.rule_param(format!("/source/{id}/pose"), value, now_s, notes);
                }
            }
            RuleAction::CallWebhook {
                target_id,
                service,
                payload_json,
            } => self.execute_webhook_action(target_id, service, payload_json, notes),
            _ => {}
        }
    }

    fn execute_webhook_action(
        &mut self,
        target_id: &str,
        service: &str,
        payload_json: &str,
        notes: &mut Vec<String>,
    ) {
        let tid = target_id.trim();
        let Some(target) = self.project.smart_home.target(tid).cloned() else {
            notes.push(format!("there is no smart home target called \"{tid}\""));
            return;
        };
        let allow_non_lan = self.project.smart_home.allow_non_lan;
        let dispatcher = self
            .rules
            .webhook
            .get_or_insert_with(lumap_control::webhook::WebhookDispatcher::new);
        if let Err(err) = dispatcher.enqueue(
            target,
            service.to_string(),
            payload_json.to_string(),
            allow_non_lan,
        ) {
            self.rules
                .webhook_status
                .insert(tid.to_string(), (false, err.clone(), Instant::now()));
            notes.push(err);
        }
    }
}

fn toast_text(text: &str, fired: &FiredRule) -> String {
    if !text.trim().is_empty() {
        return text.trim().to_string();
    }
    let Some(n) = &fired.notification else {
        return fired.rule_name.clone();
    };
    match (n.title.is_empty(), n.body.is_empty()) {
        (false, false) => format!("{}: {}", n.title, n.body),
        (false, true) => n.title.clone(),
        (true, false) => n.body.clone(),
        (true, true) => format!("Notification: {}", n.topic),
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
#[path = "rules_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod smart_home_hook_tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_core::smart_home::{InboundHookConfig, SmartHomeTarget};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn inbound_hook_checks_secret_and_dispatches_matching_rule() {
        let mut e = Editor::new(demo_project(), None);
        e.add_inbound_hook(InboundHookConfig {
            id: "doorbell".into(),
            name: "Front doorbell".into(),
            secret: "top-secret".into(),
        });
        e.add_rule(Rule {
            id: "bell_toast".into(),
            name: "Doorbell toast".into(),
            enabled: true,
            trigger: RuleTrigger::InboundHook {
                hook_id: "doorbell".into(),
            },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::WallToast {
                text: "Someone is at the door".into(),
                duration_ms: 2000,
            }],
            cooldown_seconds: 0.0,
        });

        assert!(e.dispatch_inbound_hook("missing", None, "{}", 1.0).is_err());
        assert!(e
            .dispatch_inbound_hook("doorbell", Some("wrong"), "{}", 1.0)
            .is_err());
        assert!(e
            .dispatch_inbound_hook("doorbell", None, "{}", 1.0)
            .is_err());

        let fired = e
            .dispatch_inbound_hook(
                "doorbell",
                Some("Bearer top-secret"),
                r#"{"ring":true}"#,
                2.0,
            )
            .unwrap();
        assert_eq!(fired, 1);
        assert!(e.rules.wall_toast.is_some());
        assert!(!e.rules.recent[0].title.contains("top-secret"));
    }

    #[test]
    fn call_webhook_rule_action_dispatches_async_and_records_status() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0u8; 512];
            let header_end = loop {
                let n = sock.read(&mut chunk).unwrap();
                assert!(n > 0, "unexpected EOF");
                raw.extend_from_slice(&chunk[..n]);
                if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
            };
            let head_str = String::from_utf8_lossy(&raw[..header_end]).into_owned();
            let content_len: usize = head_str
                .lines()
                .find_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    k.trim()
                        .eq_ignore_ascii_case("content-length")
                        .then(|| v.trim().parse().ok())
                        .flatten()
                })
                .unwrap_or(0);
            while raw.len() < header_end + content_len {
                let n = sock.read(&mut chunk).unwrap();
                assert!(n > 0, "unexpected EOF reading body");
                raw.extend_from_slice(&chunk[..n]);
            }
            let req = String::from_utf8_lossy(&raw).into_owned();
            sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                .unwrap();
            req
        });

        let mut e = Editor::new(demo_project(), None);
        e.add_smart_home_target(SmartHomeTarget {
            id: "ha_main".into(),
            name: "Home Assistant".into(),
            url: format!("http://127.0.0.1:{port}"),
            bearer_token: "ha-tok".into(),
            is_home_assistant: true,
        });
        e.add_rule(Rule {
            id: "call_ha".into(),
            name: "Turn off lights".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::CallWebhook {
                target_id: "ha_main".into(),
                service: "light.turn_off".into(),
                payload_json: r#"{"entity_id":"light.room"}"#.into(),
            }],
            cooldown_seconds: 0.0,
        });

        let count = e.dispatch_notification(Notification::new("show", "Movie", ""), 5.0);
        assert_eq!(count, 1);

        let raw_req = server.join().unwrap();
        assert!(raw_req.starts_with("POST /api/services/light/turn_off HTTP/1.1\r\n"));
        assert!(raw_req.contains("Authorization: Bearer ha-tok\r\n"));

        let deadline = Instant::now() + Duration::from_secs(2);
        while !e.rules.webhook_status.contains_key("ha_main") {
            assert!(Instant::now() < deadline, "webhook status never arrived");
            e.poll_webhooks();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(e.rules.webhook_status["ha_main"].0);
    }
}
