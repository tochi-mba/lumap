//! Execution of fired IFTTT rules: action dispatch, rule-owned hold snapshots, surface flashes,
//! room-picture changes, and outbound webhook calls. Split from `rules.rs` to keep both files well
//! under the line limit.

use super::super::{big_moment, rule_steps};
use super::{Editor, SurfaceFlash};
use lumap_core::command::Command;
use lumap_core::params::ParamValue;
use lumap_core::project::SourceKind;
use lumap_core::quiet::RoomKind;
use lumap_core::rules::held::{HeldChange, HeldTarget, HeldValue};
use lumap_core::rules::{FiredRule, Rule, RuleAction, RuleEnd, RuleTrigger};
use std::time::{Duration, Instant};

impl Editor {
    /// Carries out a fired rule's actions: one named undo step when they change the saved
    /// show, none when they only move live values (see `rule_steps.rs`).
    pub(in crate::state) fn execute_rule_actions(
        &mut self,
        fired: &FiredRule,
        now_s: f64,
        now: Instant,
    ) {
        self.as_automation(
            &fired.rule_id,
            || rule_steps::automation_step_name(&fired.rule_name),
            |e| e.execute_rule_actions_now(fired, now_s, now),
        );
    }

    fn execute_rule_actions_now(&mut self, fired: &FiredRule, now_s: f64, now: Instant) {
        self.sync_held_from_project_once();
        let rule_meta = self
            .project
            .rules
            .iter()
            .find(|r| r.id == fired.rule_id)
            .cloned();
        let end_policy = rule_meta.as_ref().map_or(RuleEnd::Never, Rule::end_policy);
        let mut captured: Vec<(HeldTarget, HeldValue)> = Vec::new();
        if end_policy != RuleEnd::Never {
            for action in &fired.actions {
                for target in self.targets_for_action(action) {
                    if !captured.iter().any(|(t, _)| t == &target) {
                        if let Some(before) = self.capture_held_value(&target) {
                            captured.push((target, before));
                        }
                    }
                }
            }
        }
        let notice_color = fired.notification.as_ref().and_then(|n| n.color);
        let mut toast_accent = notice_color.unwrap_or([56, 189, 248]);
        let mut notes = Vec::new();

        // Welcome back lifts a blackout only if a rule set it (never a manual blackout).
        let is_welcome = fired.rule_id.starts_with("welcome_back")
            || matches!(
                rule_meta.as_ref().map(|r| &r.trigger),
                Some(RuleTrigger::RoomActive)
            );
        if is_welcome
            && fired
                .actions
                .iter()
                .any(|a| matches!(a, RuleAction::Ambient { on: true }))
            && self.rules.held.rule_blackout
            && self.project.blackout
        {
            self.rule_param(
                "/show/blackout".into(),
                ParamValue::Bool(false),
                now_s,
                &mut notes,
            );
            self.rules.held.rule_blackout = false;
            self.persist_held();
        }

        let mut blackout_set: Option<bool> = None;
        for action in &fired.actions {
            self.execute_single_rule_action(
                action,
                fired,
                notice_color,
                &mut toast_accent,
                &mut blackout_set,
                now_s,
                now,
                &mut notes,
            );
        }
        if let Some(on) = blackout_set {
            self.rules.held.rule_blackout = on;
            self.persist_held();
        }
        self.record_rule_hold(fired, rule_meta, end_policy, captured, now_s);
        if !notes.is_empty() {
            self.rules
                .engine
                .note_action(&fired.rule_id, now_s, notes.join("; "));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_single_rule_action(
        &mut self,
        action: &RuleAction,
        fired: &FiredRule,
        notice_color: Option<[u8; 3]>,
        toast_accent: &mut [u8; 3],
        blackout_set: &mut Option<bool>,
        now_s: f64,
        now: Instant,
        notes: &mut Vec<String>,
    ) {
        if self.notices.keeps_off_the_wall() && is_seen_on_the_wall(action) {
            notes.push("kept off the wall, as you picked for the app that set it off".into());
            return;
        }
        match action {
            RuleAction::Rumble { spec } => {
                let through = self.rule_is_let_through(fired);
                self.with_let_through_rule(through, |e| {
                    e.rule_param(
                        "/game/rumble".into(),
                        ParamValue::Text(spec.clone()),
                        now_s,
                        notes,
                    );
                });
            }
            RuleAction::LightbarFlash {
                rgb,
                duration_ms,
                blink,
            } => {
                let colour = notice_color.unwrap_or(*rgb);
                *toast_accent = colour;
                if !self.project.blackout {
                    let ms = u64::from((*duration_ms).clamp(200, 15_000));
                    let (colour, blink) = self.rule_lamp_flash((colour, *blink), fired, notes);
                    self.rules.notice_lightbar =
                        Some((colour, blink, now + Duration::from_millis(ms)));
                    let (on, off) = if blink { (22, 22) } else { (0, 0) };
                    self.set_lightbar(colour, on, off);
                }
            }
            RuleAction::LampMode { mode } => {
                let mode = ParamValue::Text(mode.slug().to_string());
                self.rule_param("/lightbar/mode".into(), mode, now_s, notes);
            }
            RuleAction::CueGo { cue } => {
                let id = (!cue.trim().is_empty()).then(|| cue.trim().to_string());
                self.rule_command(Command::GoCue { id }, now_s, notes);
            }
            RuleAction::Ambient { on } => {
                self.rule_command(Command::ShowAmbient { on: *on }, now_s, notes);
            }
            RuleAction::Param { address, value } => {
                if address == "/show/blackout" {
                    if let Some(b) = value.as_bool() {
                        *blackout_set = Some(b);
                    }
                }
                self.rule_param(address.clone(), value.clone(), now_s, notes);
            }
            RuleAction::WallToast { text, duration_ms } => {
                if !self.project.blackout {
                    let msg = toast_text(text, fired);
                    let ms = u64::from((*duration_ms).clamp(500, 15_000));
                    self.rules.wall_toast =
                        Some((msg, *toast_accent, now, now + Duration::from_millis(ms)));
                    self.rule_toast_shown(now, fired, notes);
                }
            }
            RuleAction::FlashSurface {
                surface,
                rgb,
                duration_ms,
            } => {
                let seconds = f64::from((*duration_ms).clamp(200, 15_000)) / 1000.0;
                let through = self.rule_comes_through(RoomKind::Flash, fired, notes);
                let flash = SurfaceFlash {
                    surface: surface.clone(),
                    rgb: *rgb,
                    from: now_s,
                    until: now_s + seconds,
                    through,
                };
                self.flash_surface(&flash, notes);
            }
            RuleAction::Blackout { on } => {
                *blackout_set = Some(*on);
                let address = "/show/blackout".to_string();
                self.rule_param(address, ParamValue::Bool(*on), now_s, notes);
            }
            _ => self.execute_room_action(action, &fired.rule_name, now_s, notes),
        }
    }

    fn record_rule_hold(
        &mut self,
        fired: &FiredRule,
        rule_meta: Option<Rule>,
        end_policy: RuleEnd,
        captured: Vec<(HeldTarget, HeldValue)>,
        now_s: f64,
    ) {
        if end_policy == RuleEnd::Never || captured.is_empty() {
            return;
        }
        let changes: Vec<HeldChange> = captured
            .into_iter()
            .filter_map(|(target, before)| {
                let applied = self.capture_held_value(&target)?;
                Some(HeldChange {
                    target,
                    before,
                    applied,
                })
            })
            .collect();
        if changes.is_empty() {
            return;
        }
        let (expires_at, expires_utc) = match &end_policy {
            RuleEnd::ForMinutes { minutes } => {
                let secs = f64::from((*minutes).max(1)) * 60.0;
                let utc = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_secs_f64());
                (Some(now_s + secs), Some(utc + secs))
            }
            _ => (None, None),
        };
        let trig = rule_meta.map_or(RuleTrigger::WifiLost, |r| r.trigger);
        self.rules.held.begin_or_refresh(
            &fired.rule_id,
            now_s,
            expires_at,
            expires_utc,
            end_policy,
            trig,
            changes,
        );
        self.persist_held();
    }

    /// Lights up every surface that `flash` names.
    fn flash_surface(&mut self, flash: &SurfaceFlash, notes: &mut Vec<String>) {
        let surface = flash.surface.as_str();
        if self.project.blackout {
            notes.push("the room is blacked out".into());
            return;
        }
        let targets = self.flash_targets(surface);
        if targets.is_empty() {
            notes.push(format!("there is no surface called \"{}\"", surface.trim()));
        }
        for id in targets {
            self.rules.flashes.retain(|f| f.surface != id);
            self.rules.flashes.push(SurfaceFlash {
                surface: id,
                ..flash.clone()
            });
        }
        self.invalidate_frame_scenes();
    }

    /// The actions that change the room's pictures: surfaces, atmospheres, pieces and the pet.
    fn execute_room_action(
        &mut self,
        action: &RuleAction,
        from: &str,
        now_s: f64,
        notes: &mut Vec<String>,
    ) {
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
            RuleAction::EffectMoment { effect } => {
                let address = big_moment::address_of(effect);
                self.rule_param(address, ParamValue::Bool(true), now_s, notes);
            }
            RuleAction::CallWebhook {
                target_id,
                service,
                payload_json,
            } => self.execute_webhook_action(from, (target_id, service, payload_json), notes),
            RuleAction::PathLight { .. }
                if self.night_status().asleep
                    && !self.show_mode
                    && !self.project.blackout
                    && self.project.night_mode.movement_wakes_at_night =>
            {
                self.trigger_path_light_from_rule(action, now_s);
            }
            _ => {}
        }
    }

    /// Sends one call through the gate every call passes ([`Editor::target_for_call`]).
    fn execute_webhook_action(
        &mut self,
        from: &str,
        (target_id, service, payload_json): (&str, &str, &str),
        notes: &mut Vec<String>,
    ) {
        let allow_non_lan = self.project.smart_home.allow_non_lan;
        let sent = self
            .target_for_call(from, target_id, service, payload_json)
            .and_then(|target| {
                self.rules
                    .webhook
                    .get_or_insert_with(lumap_control::webhook::WebhookDispatcher::new)
                    .enqueue(
                        target,
                        service.to_string(),
                        payload_json.to_string(),
                        allow_non_lan,
                    )
            });
        if let Err(err) = sent {
            self.rules.webhook_status.insert(
                target_id.trim().to_string(),
                (false, err.clone(), Instant::now()),
            );
            notes.push(err);
        } else {
            self.rules.sent_out = self.rules.sent_out.wrapping_add(1);
        }
    }
}

/// Whether `action` says on the wall that something came: what an app kept off the wall may not
/// do through a rule.
fn is_seen_on_the_wall(action: &RuleAction) -> bool {
    match action {
        RuleAction::WallToast { .. } | RuleAction::FlashSurface { .. } => true,
        RuleAction::Param { address, .. } => {
            address.starts_with("/notify") || address == "/companion/say"
        }
        _ => false,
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod rumble_bus_tests {
    use super::*;
    use lumap_core::command::Actor;
    use lumap_core::project::demo_project;
    use lumap_core::rules::Notification;

    #[test]
    fn rule_rumble_routes_through_command_bus_and_is_held_in_quiet_hours() {
        let mut e = Editor::new(demo_project(), None);
        e.project.night_mode.quiet.on = true;
        let mut rule = Rule::preset("notification_rumble").unwrap();
        rule.id = "bell-rumble".into();
        e.add_rule(rule);
        let bell = || Notification::new("doorbell", "Front door", "Visitor");

        // During quiet hours (03:00): refused by the command bus, counted, and logged.
        e.fixed_clock_secs = Some(3.0 * 3600.0);
        e.dispatch_notification(bell(), 10.0);
        assert!(e.game.pending_rumble.is_none());
        let held = e.quiet_held_line().unwrap();
        assert!(held.contains("Held"), "{held}");
        assert!(e.bus.recent_audit().iter().any(|entry| {
            entry.actor == Actor::Rule
                && entry.command_id == "param.set"
                && !entry.accepted
                && entry
                    .reason
                    .as_deref()
                    .is_some_and(|r| r.contains("kept silent"))
        }));

        // Outside quiet hours (12:00): accepted on the command bus and vibrates once.
        e.fixed_clock_secs = Some(12.0 * 3600.0);
        e.dispatch_notification(bell(), 70.0);
        assert!(e.game.pending_rumble.take().is_some());
        assert!(e.bus.recent_audit().iter().any(|entry| {
            entry.actor == Actor::Rule && entry.command_id == "param.set" && entry.accepted
        }));
    }
}
