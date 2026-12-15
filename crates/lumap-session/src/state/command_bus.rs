//! Unified `CommandBus`: single dispatch funnel with authorization scopes, live Show Mode
//! policy, hardware busy guards, dry-run validation, camera-privacy audit trail, and event stream.

use super::{Editor, Selection};
use lumap_control::lab::Action;
use lumap_core::command::{
    Actor, Command, CommandEnvelope, CommandEvent, CommandMeta, CommandOutcome, LivePolicy, Risk,
};
use lumap_core::looks;
use lumap_core::params::{ParamAddress, ParamPatch};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::Instant;

const MAX_AUDIT_ENTRIES: usize = 128;

/// Immutable audit record emitted for every accepted or refused command dispatch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    /// Monotonic bus sequence number.
    pub seq: u64,
    /// Origin actor.
    pub actor: Actor,
    /// Stable dotted command identifier.
    pub command_id: String,
    /// Plain-English summary.
    pub says: String,
    /// True when the command touches cameras, optics, or room scans.
    pub camera_sensitive: bool,
    /// True when evaluated under `dry_run`.
    pub dry_run: bool,
    /// Whether the command passed all guards and executed.
    pub accepted: bool,
    /// Rejection or refusal detail when `accepted` is `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Centralized command audit log and live event stream owned by [`Editor`].
#[derive(Debug, Default)]
pub struct CommandBus {
    /// Ring buffer of recent dispatch audit records (capped at 128 entries).
    pub audit: VecDeque<AuditEntry>,
    /// Queued command events for Activity feeds and subscribers.
    pub events: VecDeque<CommandEvent>,
    next_seq: u64,
}

impl CommandBus {
    /// Recent audit records (most recent last).
    #[must_use]
    pub fn recent_audit(&self) -> &VecDeque<AuditEntry> {
        &self.audit
    }

    /// Drains pending command broadcast events.
    pub fn drain_events(&mut self) -> Vec<CommandEvent> {
        self.events.drain(..).collect()
    }

    fn record(
        &mut self,
        env: &CommandEnvelope,
        meta: &CommandMeta,
        accepted: bool,
        reason: Option<String>,
    ) -> u64 {
        self.next_seq = self.next_seq.saturating_add(1);
        let seq = self.next_seq;
        self.audit.push_back(AuditEntry {
            seq,
            actor: env.actor,
            command_id: meta.id.to_string(),
            says: meta.says.clone(),
            camera_sensitive: meta.camera_sensitive,
            dry_run: env.dry_run,
            accepted,
            reason,
        });
        while self.audit.len() > MAX_AUDIT_ENTRIES {
            self.audit.pop_front();
        }
        if accepted && !env.dry_run {
            self.events.push_back(CommandEvent {
                seq,
                actor: env.actor,
                command_id: meta.id.to_string(),
                says: meta.says.clone(),
                camera_sensitive: meta.camera_sensitive,
            });
            while self.events.len() > MAX_AUDIT_ENTRIES {
                self.events.pop_front();
            }
        }
        seq
    }
}

/// Canonical Show Mode live policy table for Lab HTTP actions (`lumap --lab`).
///
/// Exhaustive over every `Action` variant with no catch-all so new actions must declare their
/// Show Mode safety rules explicitly.
#[must_use]
pub fn refused_lab_action_live(action: &Action, wall_free: bool) -> Option<&'static str> {
    match action {
        Action::Step { .. }
        | Action::Select { .. }
        | Action::Wait { .. }
        | Action::Pace { .. }
        | Action::Go { .. }
        | Action::StopShow
        | Action::Param { .. }
        | Action::Seek { .. }
        | Action::Recording { .. }
        | Action::Save { .. }
        | Action::GoLive
        | Action::LeaveLive
        | Action::OpenWindow { .. }
        | Action::FollowCamera { .. }
        | Action::Ambient { .. }
        | Action::AmbientPut { .. }
        | Action::AmbientRemove { .. }
        | Action::AmbientClear
        | Action::Notice { .. }
        | Action::AmbientKeepWall
        | Action::AddSource { .. }
        | Action::SetContent { .. }
        | Action::SaveMapping { .. }
        | Action::ExportMapping { .. }
        | Action::DeleteMapping { .. }
        | Action::Game { .. }
        | Action::Lamp { .. }
        | Action::Notify { .. }
        | Action::Rule { .. }
        | Action::Companion { .. } => None,
        Action::CloseWindow { .. } => Some("A projector's window stays open during the show."),
        Action::Camera { device, .. } => device
            .is_some()
            .then_some("Leave show mode to choose another camera."),
        Action::CameraRotation { .. } => Some("Leave show mode to turn the camera's picture."),
        Action::ApplyMapping { .. } | Action::ImportMapping { .. } => {
            Some("Leave show mode to change the room mapping.")
        }
        Action::Open { .. } | Action::Demo | Action::New { .. } => {
            Some("Leave show mode to open or start another show.")
        }
        Action::StraightScreen { .. }
        | Action::OutlineSurface { .. }
        | Action::BalanceLevels
        | Action::SquareSurface { .. }
        | Action::SnapEdges { .. }
        | Action::MakeLevel { .. }
        | Action::AcrossRoom { .. }
        | Action::SharePicture { .. }
        | Action::OwnPicture { .. }
        | Action::Pin { .. }
        | Action::Unpin { .. }
        | Action::SetCorners { .. }
        | Action::ApplyLook { .. }
        | Action::Delete { .. }
        | Action::Duplicate { .. }
        | Action::Lock { .. }
        | Action::Align { .. }
        | Action::Curve { .. }
        | Action::Mask { .. }
        | Action::IllusionViewpoint { .. } => Some("Leave show mode to change the surfaces."),
        Action::AddSurface { .. }
        | Action::RenameSurface { .. }
        | Action::Identify
        | Action::Overlay { .. }
        | Action::ShowPattern { .. }
            if wall_free =>
        {
            None
        }
        Action::AddSurface { .. } | Action::RenameSurface { .. } => Some(
            "A show is running: wait for it to end, or leave show mode, to change the surfaces.",
        ),
        Action::AlignCheck { .. } => Some("Leave show mode to check the alignment."),
        Action::ScanCloser { .. } | Action::ScanControl { .. } => Some("Leave show mode to scan."),
        Action::StoreCue { .. } => Some("Leave show mode to store a cue."),
        Action::AddSongs { .. } | Action::MakeShow { .. } | Action::ClearShow => {
            Some("Leave show mode to change the music or the made show.")
        }
        Action::Identify => Some(
            "A show is running: wait for it to end, or leave show mode, to identify the projectors.",
        ),
        Action::Overlay { .. } | Action::ShowPattern { .. } => Some(
            "A show is running: wait for it to end, or leave show mode, to put up a pattern.",
        ),
        Action::Undo | Action::Redo => Some("Leave show mode to undo or redo."),
    }
}

impl Editor {
    /// Centralized typed command funnel enforcing authorization scopes, live Show Mode safety,
    /// hardware optical busy guards, dry-run checks, audit logging, and event broadcast.
    #[allow(clippy::needless_pass_by_value)]
    pub fn dispatch(&mut self, env: CommandEnvelope, now: f64) -> Result<CommandOutcome, String> {
        let meta = env.command.meta();
        if !env.actor.allows_scope(meta.auth_scope) {
            let msg = format!(
                "{} is not authorized to invoke {}",
                env.actor.label(),
                meta.id
            );
            self.bus.record(&env, &meta, false, Some(msg.clone()));
            return Err(msg);
        }
        if self.show_mode {
            let refused = match meta.live_policy {
                LivePolicy::Allowed => None,
                LivePolicy::AllowedWhenWallFree => (!self.wall_can_be_borrowed()).then(|| {
                    meta.live_refusal
                        .unwrap_or("Show is running; wait for it to finish or leave show mode.")
                }),
                LivePolicy::RefusedLive => Some(
                    meta.live_refusal
                        .unwrap_or("Leave show mode to run this command."),
                ),
            };
            if let Some(why) = refused {
                let msg = why.to_string();
                self.bus.record(&env, &meta, false, Some(msg.clone()));
                return Err(msg);
            }
        }
        if meta.risk == Risk::HardwareOptical && self.scan_pattern.is_some() {
            let msg = "a room scan is already running".to_string();
            self.bus.record(&env, &meta, false, Some(msg.clone()));
            return Err(msg);
        }
        let by_hand = super::ambient_presence::command_takes_over(&env.command);
        if by_hand && env.actor == Actor::Rule && self.presence.takeover.is_some() {
            let msg = "Manual override active: rules leave the ambient scene alone until Resume \
                       Auto."
                .to_string();
            self.bus.record(&env, &meta, false, Some(msg.clone()));
            return Err(msg);
        }
        if let Some(why) = self.command_precheck(&env.command) {
            self.bus.record(&env, &meta, false, Some(why.clone()));
            return Err(why);
        }
        if env.dry_run {
            self.bus.record(&env, &meta, true, None);
            return Ok(CommandOutcome {
                ok: true,
                command_id: meta.id.to_string(),
                says: meta.says,
                dry_run: true,
                changed: false,
                message: None,
            });
        }

        let outcome = self.execute_command(&env, &meta, now);
        match &outcome {
            Ok(out) => {
                self.bus.record(&env, &meta, true, out.message.clone());
                if by_hand && env.actor != Actor::Rule {
                    self.take_over(&format!("{} by {}", meta.id, env.actor.label()));
                }
            }
            Err(why) => {
                self.bus.record(&env, &meta, false, Some(why.clone()));
            }
        }
        outcome
    }

    #[allow(clippy::too_many_lines)]
    fn execute_command(
        &mut self,
        env: &CommandEnvelope,
        meta: &CommandMeta,
        now: f64,
    ) -> Result<CommandOutcome, String> {
        let mut changed = true;
        let mut message = None;
        match env.command.clone() {
            Command::SetParam { address, value } => {
                let addr = ParamAddress::parse(&address).map_err(|e| e.to_string())?;
                let live_bus = matches!(
                    env.actor,
                    Actor::Osc
                        | Actor::Midi
                        | Actor::PhoneRemote
                        | Actor::Rule
                        | Actor::Mcp
                        | Actor::Assistant
                ) || self.show_mode
                    || address.starts_with("/cue/")
                    || address.starts_with("/ambient/")
                    || address.starts_with("/game/")
                    || address.starts_with("/lightbar/")
                    || address.starts_with("/companion/")
                    || address.starts_with("/notify")
                    || address.starts_with("/record/")
                    || address.starts_with("/paint/");
                if live_bus {
                    changed = self.handle_control(
                        &ParamPatch {
                            address: addr,
                            value,
                        },
                        now,
                    );
                    if !changed {
                        return Err(format!("Refused {address}"));
                    }
                } else {
                    if !self.set_param(&address, value) {
                        return Err(format!("Unknown parameter {address}"));
                    }
                    self.commit();
                }
            }
            Command::GoCue { id: Some(id) } => {
                if !self.cue_go_id(&id, now) {
                    return Err(format!("No cue {id}"));
                }
            }
            Command::GoCue { id: None } => {
                if !self.cue_go_with_countdown(None, now) {
                    return Err(if self.go_guard_holds(now) {
                        "GO held by the GO guard".into()
                    } else {
                        "No next cue".into()
                    });
                }
            }
            Command::StopShow => self.cue_stop(),
            Command::StoreCue { name, fade_seconds } => {
                let id = self.store_cue(&name, fade_seconds);
                message = Some(id);
            }
            Command::ToggleBlackout => {
                changed = self.toggle_blackout(now);
            }
            Command::Identify => {
                self.identify(Instant::now());
            }
            Command::SetWallHeld { held } => {
                self.set_wall_held(held);
            }
            Command::PushToWall => {
                self.push_to_wall();
            }
            Command::GoLive => {
                self.enter_show_mode();
            }
            Command::LeaveLive => {
                self.exit_show_mode();
            }
            Command::SetAmbientEnabled { enabled } => {
                changed = self.ambient_settings(|a| a.enabled = enabled);
            }
            Command::ShowAmbient { on } => {
                self.ambient_show(on);
            }
            Command::ToggleAmbient => {
                let _ = self.ambient_toggle();
            }
            Command::ApplyAtmosphere { preset } => {
                let found = super::rules::find_atmosphere(&preset)
                    .ok_or_else(|| format!("there is no atmosphere called \"{preset}\""))?;
                // The bus takes the room over for a person after it runs (not for a rule), so
                // the atmosphere itself does not.
                if !self.apply_ambient_preset_by(found, false) {
                    return Err(self.status.clone());
                }
                message = Some(self.status.clone());
            }
            Command::PlayRoomBreaker => {
                self.start_builtin_game();
            }
            Command::StopRoomBreaker => {
                self.stop_builtin_game();
            }
            Command::PlayRoomGame { game } => {
                if !self.start_room_game_named(&game) {
                    return Err(format!("there is no built-in game called \"{game}\""));
                }
            }
            Command::ToggleGameMode { enabled } => {
                changed = self.toggle_game_mode(enabled);
            }
            Command::SetCompanionEnabled { enabled } => {
                changed = self.apply_companion_command(
                    lumap_core::companion::CompanionCommand::SetEnabled(enabled),
                );
            }
            Command::DispatchNotification { topic, title, body } => {
                message = Some(
                    match self.receive_notice(
                        super::notify::NoticeOrigin::from_actor(env.actor),
                        lumap_core::rules::Notification::new(&topic, &title, &body),
                        None,
                        now,
                    ) {
                        Some(count) => format!(
                            "fired {rules}",
                            rules = lumap_core::words::count(count, "rule")
                        ),
                        None => "held back: the same again, or too many at once".to_string(),
                    },
                );
            }
            Command::SelectSurface { id } => {
                if self.project.surface(&id).is_none() {
                    return Err(format!("No surface {id:?}"));
                }
                self.selection = Selection::Surface { id, mask: None };
                self.extra_selected.clear();
                changed = false;
            }
            Command::AddSurface { output } => {
                let id = self.add_surface_named(&output, None, None, true)?;
                message = Some(id);
            }
            Command::RenameSurface { old, new } => {
                let renamed = self.rename_surface_live(&old, &new, false)?;
                message = Some(renamed);
            }
            Command::SetSurfaceNicknames { surface, nicknames } => {
                self.set_surface_nicknames(&surface, &nicknames)?;
            }
            cmd @ (Command::AmbientAddPiece { .. }
            | Command::AmbientRemovePiece { .. }
            | Command::AmbientReplacePiece { .. }
            | Command::AmbientMovePiece { .. }
            | Command::AmbientSetPiece { .. }) => {
                let req = cmd
                    .ambient_request()
                    .ok_or_else(|| "not an ambient command".to_string())?;
                let done = self
                    .ambient_request(&req, env.actor.label(), false)
                    .map_err(|u| u.message)?;
                message = Some(done);
            }
            Command::ApplyLook { look, surface } => {
                let found = looks::find(&look).ok_or_else(|| format!("Unknown look {look:?}"))?;
                let targets: Vec<String> = match surface {
                    Some(s) => vec![s],
                    None => self.project.surfaces.iter().map(|s| s.id.clone()).collect(),
                };
                if !self.edit(|p| {
                    for s in &targets {
                        found.apply(p, s);
                    }
                }) {
                    return Err("Look was not applied.".into());
                }
                self.reload_sources();
            }
            Command::SetOverlay { output, overlay } => {
                if !self.set_overlay(&output, overlay) {
                    return Err(format!("Could not set overlay on {output}"));
                }
            }
            Command::OpenWindow { output } => {
                if self.project.output(&output).is_none() {
                    return Err(format!("Unknown output {output:?}"));
                }
                if !self.open_outputs.contains(&output) {
                    self.open_outputs.push(output);
                }
            }
            Command::CloseWindow { output } => {
                self.open_outputs.retain(|o| o != &output);
            }
            Command::Undo => {
                changed = self.undo();
                if !changed {
                    return Err("Nothing to undo".into());
                }
            }
            Command::Redo => {
                changed = self.redo();
                if !changed {
                    return Err("Nothing to redo".into());
                }
            }
            Command::ToggleProjectors
            | Command::Save
            | Command::RescanDisplays
            | Command::ScanAll
            | Command::AlignCheck
            | Command::ApplyRoomEffect { .. } => {
                changed = false;
                message = Some("deferred-to-shell".into());
            }
        }
        Ok(CommandOutcome {
            ok: true,
            command_id: meta.id.to_string(),
            says: meta.says.clone(),
            dry_run: false,
            changed,
            message,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn command_bus_parity_across_actors_and_dry_run_audit() {
        let mut e = Editor::new(demo_project(), None);
        let sid = e.project.surfaces[0].id.clone();

        // Dry run validates without mutating state and logs audit entry without event emission.
        let dry = e
            .dispatch(
                CommandEnvelope {
                    actor: Actor::Palette,
                    command: Command::ToggleBlackout,
                    dry_run: true,
                    batch_id: None,
                },
                0.0,
            )
            .unwrap();
        assert!(dry.dry_run && !dry.changed);
        assert!(!e.project.blackout);
        assert_eq!(e.bus.recent_audit().len(), 1);
        assert!(e.bus.drain_events().is_empty());

        // Parity across Palette, PhoneRemote, Osc, Mcp, Rule, and Lab.
        for actor in [
            Actor::Palette,
            Actor::PhoneRemote,
            Actor::Osc,
            Actor::Mcp,
            Actor::Rule,
            Actor::Lab,
        ] {
            let before = e.project.blackout;
            let out = e
                .dispatch(CommandEnvelope::new(actor, Command::ToggleBlackout), 1.0)
                .unwrap();
            assert!(out.ok);
            assert_ne!(e.project.blackout, before);
        }
        assert_eq!(e.bus.drain_events().len(), 6);

        // Room Breaker + Hold Wall + Push to Wall parity via Palette/Remote.
        e.dispatch(
            CommandEnvelope::new(Actor::Palette, Command::PlayRoomBreaker),
            2.0,
        )
        .unwrap();
        assert!(e.builtin_game_active());
        e.dispatch(
            CommandEnvelope::new(Actor::PhoneRemote, Command::SetWallHeld { held: true }),
            2.1,
        )
        .unwrap();
        assert!(e.stage_state().wall_held);
        e.dispatch(
            CommandEnvelope::new(Actor::PhoneRemote, Command::PushToWall),
            2.2,
        )
        .unwrap();
        e.dispatch(
            CommandEnvelope::new(Actor::PhoneRemote, Command::StopRoomBreaker),
            2.3,
        )
        .unwrap();
        assert!(!e.builtin_game_active());
        // It stops whichever game runs, so it names none.
        assert_eq!(Command::StopRoomBreaker.meta().title, "Stop the room game");
        // Any built-in game by name; a name that is no game starts nothing.
        let play = |game: &str| Command::PlayRoomGame { game: game.into() };
        e.dispatch(
            CommandEnvelope::new(Actor::PhoneRemote, play("Light Chase")),
            2.4,
        )
        .unwrap();
        assert_eq!(
            e.builtin_game_kind(),
            Some(lumap_core::arcade::GameKind::LightChase)
        );
        assert_eq!(play("light_chase").meta().says, "play Light Chase");
        assert_eq!(play("pong").meta().says, "play pong");
        let refused = e.dispatch(CommandEnvelope::new(Actor::Palette, play("pong")), 2.5);
        assert!(refused.unwrap_err().contains("pong"));
        e.dispatch(
            CommandEnvelope::new(Actor::Palette, Command::StopRoomBreaker),
            2.6,
        )
        .unwrap();
        assert!(!e.builtin_game_active());

        // SelectSurface and Param dispatch work end-to-end.
        e.dispatch(
            CommandEnvelope::new(Actor::Lab, Command::SelectSurface { id: sid }),
            3.0,
        )
        .unwrap();
        assert!(matches!(e.selection, Selection::Surface { .. }));
    }

    #[test]
    fn command_bus_enforces_auth_scope_live_policy_and_busy_guard() {
        let mut e = Editor::new(demo_project(), None);
        let out_id = e.project.outputs[0].id.clone();

        // Osc / PhoneRemote are blocked from LocalUi-only structural commands like AddSurface/Undo.
        let err = e
            .dispatch(
                CommandEnvelope::new(
                    Actor::Osc,
                    Command::AddSurface {
                        output: out_id.clone(),
                    },
                ),
                0.0,
            )
            .unwrap_err();
        assert!(err.contains("not authorized"), "{err}");

        let err_remote = e
            .dispatch(CommandEnvelope::new(Actor::PhoneRemote, Command::Undo), 0.0)
            .unwrap_err();
        assert!(err_remote.contains("not authorized"), "{err_remote}");

        // Live Show Mode blocks RefusedLive commands while allowing Blackout / SetParam.
        e.store_cue("Opening", 0.0);
        e.store_cue("Closing", 0.0);
        e.enter_show_mode();
        assert!(e
            .dispatch(
                CommandEnvelope::new(
                    Actor::Lab,
                    Command::AddSurface {
                        output: out_id.clone(),
                    },
                ),
                1.0,
            )
            .is_ok());

        e.cue_go(0, 1.0);
        e.tick_ambient(1.1);
        assert!(!e.wall_can_be_borrowed());
        assert!(e
            .dispatch(
                CommandEnvelope::new(Actor::Lab, Command::AddSurface { output: out_id }),
                1.2,
            )
            .is_err());
        assert!(e
            .dispatch(
                CommandEnvelope::new(Actor::Osc, Command::ToggleBlackout),
                1.3
            )
            .is_ok());
        e.exit_show_mode();

        // BusyGuard blocks HardwareOptical scans while scan_pattern is active.
        e.scan_pattern = Some((
            "left".into(),
            std::sync::Arc::new(lumap_sources::Frame::solid(4, 4, [0, 0, 0, 255])),
        ));
        let busy_err = e
            .dispatch(CommandEnvelope::new(Actor::Palette, Command::ScanAll), 2.0)
            .unwrap_err();
        assert!(busy_err.contains("scan is already running"), "{busy_err}");
        e.scan_pattern = None;
    }
}
