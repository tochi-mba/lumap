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
    /// Edge detector for Ambient mode visibility transitions.
    prev_ambient_showing: Option<bool>,
    /// Previous controller button mask for rising-edge button triggers.
    prev_pad_buttons: u16,
    /// The clock, sun, device, room, music and presence monitors.
    pub(super) watch: super::rules_watch::Watches,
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
        rule.id = self.fresh_id(base);
        let id = rule.id.clone();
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

    /// Dispatches an incoming [`Notification`] into the IFTTT engine and records it. The one
    /// place a notification becomes a rule event, so the notices pipeline can be re-pointed
    /// here without touching the rules.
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

    /// Checks Ambient visibility, the clock, the sun, presence, the quiet room, and controller
    /// button edges for rules. Called every frame.
    pub fn tick_rule_edges(&mut self, now_s: f64, pad_buttons: u16, pad_connected: bool) {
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
            RuleAction::AmbientPreset { preset } => match find_atmosphere(preset) {
                None => notes.push(format!("there is no atmosphere called \"{preset}\"")),
                Some(_) if self.show_mode && !self.wall_can_be_borrowed() => {
                    notes.push("the show holds the wall, so the atmosphere waits".into());
                }
                Some(p) => {
                    if !self.apply_ambient_preset(p) {
                        notes.push(self.status.clone());
                    }
                }
            },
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
            _ => {}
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
