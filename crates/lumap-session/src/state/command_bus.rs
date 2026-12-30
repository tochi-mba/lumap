//! Unified `CommandBus`: single dispatch funnel with authorization scopes, live Show Mode
//! policy, hardware busy guards, dry-run validation, camera-privacy audit trail, and event stream.

use super::{Editor, Selection};
use lumap_control::lab::{Action, Pattern};
use lumap_core::command::{
    Actor, Command, CommandEnvelope, CommandEvent, CommandMeta, CommandOutcome, LivePolicy, Risk,
};
use lumap_core::companion::{CompanionCommand, CompanionMood};
use lumap_core::looks;
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::Overlay;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::time::Instant;

#[path = "command_bus_tonight.rs"]
mod tonight;
pub use tonight::{friendly_kept_name, TonightEntry, TonightRevert, TonightUndoReport};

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
    /// Companion edits from this evening for *Undo what it did tonight* (persists across runs).
    pub tonight: Vec<TonightEntry>,
    /// Per-guest-phone 20 s rate limiter (kept for tests/legacy callers).
    pub guest_cooldown: lumap_core::companion::rights::GuestCooldown,
    /// Per-phone (6/min) and per-link (20/min) guest question rate limiter.
    pub guest_questions: lumap_core::companion::rights::GuestQuestionLimiter,
    /// Optional local Unix seconds override for deterministic tests.
    pub clock_override_local_secs: Option<i64>,
    /// What the companion asked first and is waiting for a yes on (see `companion_rights`).
    pub companion_ask: Option<super::companion_rights::CompanionAsk>,
    /// The id the last question was given (`CompanionAsk::id`).
    pub(super) next_ask_id: u64,
    /// Who sent each message waiting in `companion.tell.for_copilot`, oldest first.
    pub(super) copilot_askers: VecDeque<super::companion_rights::CopilotAsk>,
    pub(super) approved_once: Option<(String, super::copilot_card::YesFrom)>,
    pub(super) synced_tell_turns: HashSet<u64>,
    /// Priority-ordered, coalescing queue of received OSC messages, refusals, and MIDI state.
    pub(super) osc_waiting: super::osc_queue::OscQueue,
    /// How many times a command copied the whole show to undo it later (companion only).
    show_copies: u64,
    next_tonight_id: u64,
    next_seq: u64,
}

impl CommandBus {
    /// Recent audit records (most recent last).
    #[must_use]
    pub fn recent_audit(&self) -> &VecDeque<AuditEntry> {
        &self.audit
    }

    /// How many times a command has copied the whole show so the companion's change can be
    /// undone tonight. Only a command the companion sends makes a copy.
    #[must_use]
    pub fn show_copies(&self) -> u64 {
        self.show_copies
    }

    /// OSC messages received and waiting for a later frame.
    #[must_use]
    pub fn osc_waiting(&self) -> usize {
        self.osc_waiting.len()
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

/// When something may be done while the show is live, and what to say when it may not. This is
/// the one rule for every way in.
#[derive(Debug, Clone, Copy)]
struct LiveRule {
    policy: LivePolicy,
    refusal: Option<&'static str>,
}

impl LiveRule {
    /// A person at the show-mode screen can do it too.
    const ALLOWED: Self = Self {
        policy: LivePolicy::Allowed,
        refusal: None,
    };
    const SURFACES: Self = Self::refused("Leave show mode to change the surfaces.");
    const MAPPING: Self = Self::refused("Leave show mode to change the room mapping.");
    const ANOTHER: Self = Self::refused("Leave show mode to open or start another show.");
    const MUSIC: Self = Self::refused("Leave show mode to change the music or the made show.");

    const fn refused(why: &'static str) -> Self {
        Self {
            policy: LivePolicy::RefusedLive,
            refusal: Some(why),
        }
    }

    /// The rule of a command.
    fn of(meta: &CommandMeta) -> Self {
        Self {
            policy: meta.live_policy,
            refusal: meta.live_refusal,
        }
    }

    /// Why it may not be done now, in show mode; `wall_free` is
    /// [`Editor::wall_can_be_borrowed`].
    fn refuses(self, wall_free: bool) -> Option<&'static str> {
        match self.policy {
            LivePolicy::Allowed => None,
            LivePolicy::AllowedWhenWallFree if wall_free => None,
            LivePolicy::AllowedWhenWallFree => Some(
                self.refusal
                    .unwrap_or("Show is running; wait for it to finish or leave show mode."),
            ),
            LivePolicy::RefusedLive => Some(
                self.refusal
                    .unwrap_or("Leave show mode to run this command."),
            ),
        }
    }
}

/// The rule of putting a pattern up on `projector`, or of taking it down (`clear`): which pattern
/// makes no difference to when one may go up, and taking one down is always allowed (the rule
/// of `SetOverlay` with none).
fn pattern_rule(projector: &str, clear: bool) -> LiveRule {
    LiveRule::of(
        &Command::SetOverlay {
            output: projector.to_string(),
            overlay: (!clear).then_some(Overlay::Grid),
        }
        .meta(),
    )
}

/// The rule of each action (`lumap --lab`). Exhaustive over every `Action` variant with no
/// catch-all, so a new action has to say which rule it keeps. One that a [`Command`] also does
/// keeps that command's, and never has a rule of its own here.
fn lab_rule(action: &Action) -> LiveRule {
    let like = |command: Command| LiveRule::of(&command.meta());
    match action {
        Action::Go { cue } => like(Command::GoCue { id: cue.clone() }),
        Action::StopShow => like(Command::StopShow),
        Action::StoreCue { name, fade } => like(Command::StoreCue {
            name: name.clone(),
            fade_seconds: *fade,
        }),
        Action::GoLive => like(Command::GoLive),
        Action::LeaveLive => like(Command::LeaveLive),
        Action::Identify => like(Command::Identify),
        Action::Undo => like(Command::Undo),
        Action::Redo => like(Command::Redo),
        Action::Save { .. } => like(Command::Save),
        Action::AddSurface { projector, .. } => like(Command::AddSurface {
            output: projector.clone(),
        }),
        Action::MapRoom { projector, .. } => like(Command::MapRoom {
            projector: projector.clone(),
            leave_out: Vec::new(),
        }),
        Action::RenameSurface { surface, name } => like(Command::RenameSurface {
            old: surface.clone(),
            new: name.clone(),
        }),
        Action::ApplyLook { look, surface } => like(Command::ApplyLook {
            look: look.clone(),
            surface: surface.clone(),
        }),
        Action::Overlay { projector, overlay } => {
            pattern_rule(projector, matches!(overlay.as_deref(), None | Some("off" | "")))
        }
        Action::ShowPattern { projector, pattern } => {
            pattern_rule(projector, matches!(pattern, Pattern::Clear))
        }
        Action::OpenWindow { projector } => like(Command::OpenWindow {
            output: projector.clone(),
        }),
        Action::CloseWindow { projector } => like(Command::CloseWindow {
            output: projector.clone(),
        }),
        Action::AlignCheck { .. } => like(Command::AlignCheck),
        Action::ScanCloser { .. } | Action::ScanControl { .. } => like(Command::ScanAll),
        Action::Game {
            builtin: Some(game),
            ..
        } => like(game.command()),
        Action::Game { .. }
        | Action::Step { .. }
        | Action::Select { .. }
        | Action::Wait { .. }
        | Action::Pace { .. }
        | Action::Param { .. }
        | Action::Seek { .. }
        | Action::Recording { .. }
        | Action::FollowCamera { .. }
        | Action::Ambient { .. }
        | Action::AmbientPut { .. }
        | Action::AmbientRemove { .. }
        | Action::AmbientClear
        | Action::Notice { .. }
        | Action::AmbientKeepWall
        | Action::AddSource { .. }
        | Action::SetContent { .. }
        // Refuses by itself, with the reason, while a show runs.
        | Action::RoomEdge { .. }
        | Action::SaveMapping { .. }
        | Action::ExportMapping { .. }
        | Action::DeleteMapping { .. }
        | Action::Lamp { .. }
        | Action::Notify { .. }
        | Action::Rule { .. }
        | Action::Companion { .. }
        | Action::Camera { device: None, .. } => LiveRule::ALLOWED,
        Action::Camera { .. } => LiveRule::refused("Leave show mode to choose another camera."),
        Action::CameraRotation { .. } => {
            LiveRule::refused("Leave show mode to turn the camera's picture.")
        }
        Action::ApplyMapping { .. } | Action::ImportMapping { .. } => LiveRule::MAPPING,
        Action::Open { .. } | Action::Demo | Action::New { .. } => LiveRule::ANOTHER,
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
        | Action::Delete { .. }
        | Action::Duplicate { .. }
        | Action::Lock { .. }
        | Action::Align { .. }
        | Action::Curve { .. }
        | Action::Mask { .. }
        | Action::IllusionViewpoint { .. } => LiveRule::SURFACES,
        Action::AddSongs { .. } | Action::MakeShow { .. } | Action::ClearShow => LiveRule::MUSIC,
    }
}

/// Why an action of the lab is refused while the show is live, or `None` when it may go on: the
/// rule of the command that does the same, or its own when no command does.
#[must_use]
pub fn refused_lab_action_live(action: &Action, wall_free: bool) -> Option<&'static str> {
    lab_rule(action).refuses(wall_free)
}

/// Appends up to three nearest known names to an unknown-name refusal.
fn did_you_mean(needle: &str, candidates: &[&str]) -> String {
    let near = lumap_control::lab::nearest_names(needle, candidates, 3);
    if near.is_empty() {
        String::new()
    } else {
        format!(" Did you mean {}?", near.join(", "))
    }
}

impl Editor {
    /// Centralized typed command funnel enforcing authorization scopes, live Show Mode safety,
    /// hardware optical busy guards, dry-run checks, audit logging, and event broadcast.
    ///
    /// Uses fail-closed default [`lumap_core::recording_consent::ActorContext`] (network OSC,
    /// guest phone link). Transports that know the sender's origin or role call
    /// [`Self::dispatch_with_context`].
    #[allow(clippy::needless_pass_by_value)]
    pub fn dispatch(&mut self, env: CommandEnvelope, now: f64) -> Result<CommandOutcome, String> {
        self.dispatch_with_context(
            env,
            lumap_core::recording_consent::ActorContext::default(),
            now,
        )
    }

    /// Like [`Self::dispatch`], carrying transport context (phone link role, OSC origin) for
    /// permission gates such as recording consent.
    #[allow(clippy::needless_pass_by_value)]
    pub fn dispatch_with_context(
        &mut self,
        env: CommandEnvelope,
        ctx: lumap_core::recording_consent::ActorContext,
        now: f64,
    ) -> Result<CommandOutcome, String> {
        let meta = env.command.meta();
        if !self.scope_allows(&env, &meta) {
            let msg = format!(
                "{} is not authorized to invoke {}",
                env.actor.label(),
                meta.id
            );
            self.bus.record(&env, &meta, false, Some(msg.clone()));
            return Err(msg);
        }
        if self.show_mode {
            let refused = LiveRule::of(&meta).refuses(self.wall_can_be_borrowed());
            if let Some(why) = refused {
                let msg = why.to_string();
                self.bus.record(&env, &meta, false, Some(msg.clone()));
                return Err(msg);
            }
        }
        // A Set up tool is no scan: what starts takes it off.
        let scanning = self.scan_pattern.is_some() && !self.tool_stage_active();
        if meta.risk == Risk::HardwareOptical && scanning {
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
        if env.actor == Actor::Rule {
            if let Some(msg) = self.quiet_refuses_rule_command(&env.command) {
                self.bus.record(&env, &meta, false, Some(msg.clone()));
                return Err(msg);
            }
        }
        if let Some(why) = self.command_precheck(&env.command) {
            self.bus.record(&env, &meta, false, Some(why.clone()));
            return Err(why);
        }
        if let Err(why) = self.check_companion_dispatch_rights(&env, meta.id, &meta.says, now) {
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

        // Only the companion's changes are kept to undo tonight, so only its commands pay for a
        // copy of the whole show: OSC, MIDI and the rest run many times a second.
        let before = matches!(env.actor, Actor::Companion(_)).then(|| self.companion_before());
        let was = self.value_sent(&env);
        let outcome = self.execute_command(&env, &meta, ctx, now);
        match &outcome {
            Ok(out) => {
                if let Some(before) = before {
                    self.record_companion_dispatch_tonight(
                        &env,
                        &meta.says,
                        out.message.as_deref(),
                        before,
                    );
                }
                self.bus.record(&env, &meta, true, out.message.clone());
                if env.actor != Actor::Rule {
                    if meta.risk != Risk::ReadOnly {
                        self.note_live_touch();
                        self.note_person(&env, was.as_ref());
                    }
                    self.invalidate_rule_holds_for_command(&env.command);
                    if by_hand {
                        self.take_over(&format!("{} by {}", meta.id, env.actor.label()));
                    }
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
        ctx: lumap_core::recording_consent::ActorContext,
        now: f64,
    ) -> Result<CommandOutcome, String> {
        let mut changed = true;
        let mut message = None;
        match env.command.clone() {
            Command::SetParam { address, value } => {
                let addr = ParamAddress::parse(&address).map_err(|e| e.to_string())?;
                // The lab edits the show as its other actions do, with an undo step: a value of
                // the show is an edit while edits are allowed, whatever it belongs to.
                let edits = env.actor == Actor::Lab
                    && !self.show_mode
                    && self.project.get_param(&addr).is_some();
                let by_controller = matches!(
                    env.actor,
                    Actor::Osc
                        | Actor::Midi
                        | Actor::PhoneRemote
                        | Actor::Rule
                        | Actor::Mcp
                        | Actor::Assistant
                ) || self.show_mode
                    || super::control::is_never_an_edit(&address);
                if by_controller && !edits {
                    let asker =
                        lumap_core::recording_consent::RecordingAsker::from_actor(env.actor, ctx);
                    changed = self.handle_control_as(
                        &ParamPatch {
                            address: addr,
                            value,
                        },
                        asker,
                        now,
                    );
                    if !changed {
                        return Err(self.refusal_for(&address, "Refused"));
                    }
                } else {
                    if !self.set_param(&address, value) {
                        return Err(self.refusal_for(&address, "Unknown parameter"));
                    }
                    self.commit();
                }
            }
            Command::GoCue { id: Some(id) } => {
                if !self.cue_go_id(&id, now) {
                    let names: Vec<&str> = self
                        .project
                        .cues
                        .iter()
                        .flat_map(|c| [c.id.as_str(), c.name.as_str()])
                        .collect();
                    return Err(format!("No cue {id}{}", did_you_mean(&id, &names)));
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
                message = Some(self.store_cue(&name, fade_seconds));
            }
            Command::ToggleBlackout => changed = self.toggle_blackout(now),
            Command::Identify => {
                self.identify(Instant::now());
            }
            Command::SetWallHeld { held } => self.set_wall_held(held),
            Command::PushToWall => self.push_to_wall(),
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
                self.open_room_game(lumap_core::arcade::GameKind::RoomBreaker);
            }
            Command::StopRoomBreaker => {
                self.stop_builtin_game();
            }
            Command::PlayRoomGame { game } => {
                if !self.open_room_game_named(&game) {
                    return Err(format!("there is no built-in game called \"{game}\""));
                }
            }
            Command::ToggleGameMode { enabled } => {
                (changed, message) = self.game_mode_command(enabled, env.actor);
            }
            Command::SetCompanionEnabled { enabled } => {
                changed = self.apply_companion_command(CompanionCommand::SetEnabled(enabled));
            }
            Command::CompanionMove {
                x,
                y,
                surface,
                size,
                instant,
            } => {
                let (mx, my, target_surface) = if let Some(ref raw) = surface {
                    if raw.trim().eq_ignore_ascii_case("home") {
                        let [hx, hy] = self.project.companion.home;
                        (Some(hx), Some(hy), None)
                    } else if self.project.surface(raw).is_some() {
                        (None, None, Some(raw.clone()))
                    } else {
                        let surfaces = lumap_core::companion::places::room_surfaces(&self.project);
                        let resolved = lumap_core::companion::places::resolve_place(&surfaces, raw)
                            .map_err(|u| u.message)?;
                        (None, None, Some(resolved))
                    }
                } else if x.is_none() && y.is_none() && size.is_none() {
                    let [hx, hy] = self.project.companion.home;
                    (Some(hx), Some(hy), None)
                } else {
                    (x, y, None)
                };
                if !self.apply_companion_command(CompanionCommand::Move {
                    x: mx,
                    y: my,
                    surface: target_surface,
                    size,
                    instant,
                }) {
                    return Err("Could not move the companion there.".into());
                }
            }
            Command::CompanionMood { mood } => {
                changed = self.apply_companion_command(CompanionCommand::SetMood(mood));
            }
            Command::CompanionLookAt { target } => {
                if let Some(phrase) = target {
                    let ray = self.point_companion_at(&phrase).map_err(|u| u.message)?;
                    message = Some(format!("Looking at {}.", ray.target_label));
                } else {
                    if let (Some(proj), Some(pos)) =
                        (self.companion_projector(), self.companion.camera_person)
                    {
                        self.point_companion_to(&proj, pos, "you");
                    }
                    changed = self.apply_companion_command(CompanionCommand::SetMood(
                        CompanionMood::Listening,
                    ));
                }
            }
            Command::CompanionQuiet { minutes, quiet } => {
                if quiet == Some(false) || minutes == Some(0) {
                    self.companion.tell.quiet_until = None;
                    self.companion.tell.focus_mode = false;
                    self.call_companion_back();
                    message = Some("Awake and listening.".into());
                } else {
                    let mins = minutes.unwrap_or(60);
                    let secs = f64::from(mins) * 60.0;
                    self.hush_companion(
                        secs,
                        lumap_core::companion::manners::HushSource::TypedText,
                    );
                    self.companion.tell.quiet_until =
                        Some(Instant::now() + std::time::Duration::from_secs(u64::from(mins) * 60));
                    message = Some(format!("Quiet for {mins} minutes."));
                }
            }
            Command::CompanionCard {
                title,
                body,
                bullets,
                progress,
                clear,
            } => {
                changed = self.apply_companion_command(CompanionCommand::Card {
                    title,
                    body,
                    bullets,
                    progress,
                    clear,
                });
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
                    let names: Vec<&str> = self
                        .project
                        .surfaces
                        .iter()
                        .map(|s| s.id.as_str())
                        .collect();
                    return Err(format!("No surface {id:?}{}", did_you_mean(&id, &names)));
                }
                self.selection = Selection::Surface { id, mask: None };
                self.extra_selected.clear();
                changed = false;
            }
            Command::AddSurface { output } => {
                message = Some(self.add_surface_named(&output, None, None, true)?);
            }
            Command::MapRoom {
                projector: only,
                leave_out: out,
            } => message = Some(crate::scan::map_room::command(self, only.as_deref(), &out)?),
            Command::RenameSurface { old, new } => {
                message = Some(self.rename_surface_live(&old, &new, true)?);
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
                let found = looks::find(&look).ok_or_else(|| {
                    let names: Vec<&str> = looks::LOOKS.iter().map(|l| l.name).collect();
                    format!("Unknown look {look:?}{}", did_you_mean(&look, &names))
                })?;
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
                let Some(now) = self.project.output(&output).map(|o| o.overlay) else {
                    return Err(format!("Could not set overlay on {output}"));
                };
                if now != overlay && !self.set_overlay(&output, overlay) {
                    // A show locks edits. Taking a pattern down is not an edit of the show: it
                    // gives the wall back to it, so it is done all the same, with no undo step.
                    match (overlay, self.project.output_mut(&output)) {
                        (None, Some(o)) => o.overlay = None,
                        _ => return Err(format!("Could not set overlay on {output}")),
                    }
                }
            }
            Command::OpenWindow { output } => {
                if self.project.output(&output).is_none() {
                    let names: Vec<&str> =
                        self.project.outputs.iter().map(|o| o.id.as_str()).collect();
                    return Err(format!(
                        "Unknown output {output:?}{}",
                        did_you_mean(&output, &names)
                    ));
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
            cmd @ (Command::ToggleProjectors
            | Command::Save
            | Command::RescanDisplays
            | Command::ScanAll
            | Command::AlignCheck
            | Command::ApplyRoomEffect { .. }) => {
                use lumap_core::shell_deferral::{resolve_shell_command, ShellCommand};
                let shell = match cmd {
                    Command::ToggleProjectors => ShellCommand::ToggleProjectors,
                    Command::Save => ShellCommand::Save,
                    Command::RescanDisplays => ShellCommand::RescanDisplays,
                    Command::ScanAll => ShellCommand::ScanAll,
                    Command::AlignCheck => ShellCommand::AlignCheck,
                    Command::ApplyRoomEffect { .. } => ShellCommand::ApplyRoomEffect,
                    _ => return Err("Cannot run this command from here.".into()),
                };
                let reply = resolve_shell_command(shell, self.show_mode, false, false);
                return Err(reply.message);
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
#[path = "command_bus_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "command_bus_tests_tonight.rs"]
mod tonight_tests;
