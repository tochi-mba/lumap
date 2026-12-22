//! Batch 7 `Editor` control routing, trackpad/keyboard execution, screen privacy
//! redaction, auto-cover on desktop lock/sleep gap, Walk-the-Room, and Crowd state.

use super::cast::CastRequest;
use super::companion_tell::TellFrom;
use super::companion_view::redact_screens_in_scene;
use super::Editor;
use lumap_control::web::trackpad_keyboard::{
    cover_actor_for_role, uncover_actor_for_role, CouchAccessPolicy, TrackpadKeyboardCommand,
    ERR_YES_FROM_A_LINK,
};
use lumap_control::web::{RemoteCommand, RemoteScreenSummary, RemoteState};
use lumap_core::cast_rules::CastKind;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::rights::{may_say_yes, CompanionAsker};
use lumap_core::companion::turn::says_yes;
use lumap_core::couch_input::{CouchKeyName, KeyboardTarget, SanitizedKeyInput};
use lumap_core::params::ParamValue;
use lumap_core::project::{SourceKind, WidgetKind};
use lumap_core::screens_privacy::{CoverActor, CoverLockReason, UncoverActor};
use lumap_sources::live_input::input_inject::{
    DesktopSecurityState, InputInjector, KeyInjectOp, MouseButton, PointerInjectOp, SpecialKey,
};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn map_special_key(key: CouchKeyName) -> SpecialKey {
    match key {
        CouchKeyName::Enter => SpecialKey::Enter,
        CouchKeyName::Backspace => SpecialKey::Backspace,
        CouchKeyName::Tab => SpecialKey::Tab,
        CouchKeyName::Esc => SpecialKey::Esc,
        CouchKeyName::Space => SpecialKey::Space,
        CouchKeyName::Left => SpecialKey::Left,
        CouchKeyName::Right => SpecialKey::Right,
        CouchKeyName::Up => SpecialKey::Up,
        CouchKeyName::Down => SpecialKey::Down,
    }
}

impl Editor {
    /// Executes Batch 7 phone remote commands (`TrackpadKeyboard`, `RoomWalk`, `Crowd`).
    pub(super) fn run_batch7_remote_command(
        &mut self,
        cmd: RemoteCommand,
        now: f64,
    ) -> Result<bool, String> {
        let now_ms = now_unix_ms();
        match cmd {
            RemoteCommand::TrackpadKeyboard(tk) => {
                self.run_trackpad_keyboard_command(tk, now, now_ms)
            }
            RemoteCommand::Window(req) => self.run_window_request(req, None),
            RemoteCommand::RoomWalk(act) => self.apply_walk_action(act),
            RemoteCommand::Crowd(act) => self.handle_crowd_route_action(act, now_ms),
            _ => Ok(false),
        }
    }

    fn run_trackpad_keyboard_command(
        &mut self,
        cmd: TrackpadKeyboardCommand,
        now: f64,
        now_ms: u64,
    ) -> Result<bool, String> {
        match cmd {
            TrackpadKeyboardCommand::ScreenCover {
                cover,
                screen_id,
                role,
            } => {
                let changed = if cover {
                    let actor = cover_actor_for_role(role);
                    match screen_id.as_deref() {
                        Some(id) => self.cover_screens.cover_screen(id, now),
                        None => self.cover_screens.cover_all(actor, now),
                    }
                } else {
                    let actor = uncover_actor_for_role(role);
                    match screen_id.as_deref() {
                        Some(id) => self.cover_screens.uncover_screen(id, actor)?,
                        None => self.cover_screens.uncover_all(actor)?,
                    }
                };
                if changed {
                    self.invalidate_frame_scenes();
                }
                self.remote_dirty = true;
                Ok(changed)
            }
            TrackpadKeyboardCommand::SetRemoteScreenPreview(enabled) => {
                self.cover_screens
                    .set_show_screens_on_full_remote(true, enabled)?;
                self.remote_dirty = true;
                Ok(true)
            }
            TrackpadKeyboardCommand::Trackpad(pkt) => {
                if !self.couch_policy.allow_phone_pointer {
                    return Err(
                        "Turn on \"Let phones move the pointer\" on the computer first.".into(),
                    );
                }
                let step = self.trackpad_arbiter.apply_packet(&pkt, now_ms);
                if !step.accepted {
                    return Ok(false);
                }
                if step.release_prior_drag {
                    let _ = self
                        .input_injector
                        .inject_pointer(PointerInjectOp::ButtonUp(MouseButton::Left));
                }
                if let Some((dx, dy)) = step.move_delta {
                    self.input_injector
                        .inject_pointer(PointerInjectOp::MoveDelta { dx, dy })
                        .into_result()?;
                }
                if let Some((dx, dy)) = step.scroll_delta {
                    self.input_injector
                        .inject_pointer(PointerInjectOp::Scroll { dx, dy })
                        .into_result()?;
                }
                if let Some(down) = step.drag_change {
                    let op = if down {
                        PointerInjectOp::ButtonDown(MouseButton::Left)
                    } else {
                        PointerInjectOp::ButtonUp(MouseButton::Left)
                    };
                    self.input_injector.inject_pointer(op).into_result()?;
                }
                if step.tap_click {
                    self.input_injector
                        .inject_pointer(PointerInjectOp::Click(MouseButton::Left))
                        .into_result()?;
                }
                if step.right_click {
                    self.input_injector
                        .inject_pointer(PointerInjectOp::Click(MouseButton::Right))
                        .into_result()?;
                }
                if step.bring_to_wall {
                    self.bring_pointer_to_wall()?;
                }
                Ok(true)
            }
            TrackpadKeyboardCommand::Keyboard { input, .. } => {
                self.apply_couch_keyboard_input(input, now)
            }
        }
    }

    fn bring_pointer_to_wall(&self) -> Result<(), String> {
        let Some(mon) = self
            .screens
            .monitors
            .iter()
            .find(|m| m.x != 0 || m.y != 0)
            .or_else(|| self.screens.monitors.first())
        else {
            return Err("No display found to move the pointer onto.".into());
        };
        self.input_injector
            .inject_pointer(PointerInjectOp::BringToMonitor {
                x: mon.x,
                y: mon.y,
                width: mon.width,
                height: mon.height,
            })
            .into_result()
    }

    fn apply_couch_keyboard_input(
        &mut self,
        input: SanitizedKeyInput,
        now: f64,
    ) -> Result<bool, String> {
        match input.target {
            KeyboardTarget::ActiveWindow => {
                if !self.couch_policy.allow_remote_keyboard {
                    return Err("Turn on \"Allow remote keyboard\" on the computer first.".into());
                }
                if self.project.blackout {
                    return Err("Cannot type on the computer during blackout.".into());
                }
                if !input.text.is_empty() {
                    self.input_injector
                        .inject_key(KeyInjectOp::TypeText(input.text))
                        .into_result()?;
                }
                if let Some(key) = input.special_key {
                    self.input_injector
                        .inject_key(KeyInjectOp::SpecialKey(map_special_key(key)))
                        .into_result()?;
                }
                Ok(true)
            }
            KeyboardTarget::CastUrl { surface_id } => {
                let target_surface = surface_id
                    .filter(|s| self.project.surface(s).is_some())
                    .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()))
                    .ok_or_else(|| "No mapped wall surface available for casting.".to_string())?;
                let payload = input.detected_url.unwrap_or(input.text);
                if payload.trim().is_empty() {
                    return Err("Paste a http:// or https:// web link to cast.".into());
                }
                self.cast_onto_surface(CastRequest {
                    cast_id: Some(format!("couch-{now:.3}")),
                    kind: CastKind::Url,
                    surface_id: target_surface,
                    payload,
                    title: None,
                    policy_override: None,
                    now_s: now,
                })?;
                Ok(true)
            }
            KeyboardTarget::MemoryPin { surface_id } => {
                if input.text.trim().is_empty() {
                    return Err("Enter text for the memory pin.".into());
                }
                let surface = if self.project.surface(&surface_id).is_some() {
                    surface_id
                } else {
                    self.project
                        .surfaces
                        .first()
                        .map_or_else(|| surface_id, |s| s.id.clone())
                };
                let _ = self.add_memory_pin(&surface, [0.5, 0.5], &input.text, None, None, None)?;
                self.remote_dirty = true;
                Ok(true)
            }
            KeyboardTarget::MessageBoard { source_id } => {
                let board_id = source_id
                    .filter(|id| {
                        matches!(
                            self.project.source(id).map(|s| &s.kind),
                            Some(SourceKind::Widget(w)) if matches!(w.kind, WidgetKind::MessageBoard)
                        )
                    })
                    .or_else(|| {
                        self.project.sources.iter().find_map(|s| match &s.kind {
                            SourceKind::Widget(w) if matches!(w.kind, WidgetKind::MessageBoard) => {
                                Some(s.id.clone())
                            }
                            _ => None,
                        })
                    })
                    .ok_or_else(|| "No message board widget found in this show.".to_string())?;
                let address = format!("/source/{board_id}/text");
                self.dispatch(
                    CommandEnvelope::new(
                        Actor::PhoneRemote,
                        Command::SetParam {
                            address,
                            value: ParamValue::Text(input.text),
                        },
                    ),
                    now,
                )
                .map(|o| o.changed)
                .map_err(|e| e.clone())
            }
            KeyboardTarget::CompanionOneBox => {
                // The web remote says who typed (`RemoteCommand::Asked`, see
                // `run_asked_command`); words nobody is named for may be a program's.
                self.type_to_companion(&input.text, CompanionAsker::OutsideAi, None, now)
            }
        }
    }

    /// Words typed or pasted to the companion on the couch keyboard by `asker` (and which
    /// phone, `who`). A yes from someone who may not say yes approves nothing, and they are
    /// told so.
    pub(super) fn type_to_companion(
        &mut self,
        text: &str,
        asker: CompanionAsker,
        who: Option<&str>,
        now: f64,
    ) -> Result<bool, String> {
        if text.trim().is_empty() {
            return Err("Enter a message for Companion.".into());
        }
        if says_yes(text) && !may_say_yes(asker) {
            return Err(ERR_YES_FROM_A_LINK.into());
        }
        let _ = self.tell_companion_as(text, TellFrom::Phone, asker, who, now);
        self.remote_dirty = true;
        Ok(true)
    }

    /// Handles OSC `/screens/cover` (`1` covers every remote/osc actor, `0` refuses uncovering).
    pub fn handle_osc_screens_cover(
        &mut self,
        value: &ParamValue,
        now_secs: f64,
    ) -> Result<bool, String> {
        let cover = lumap_control::web::trackpad_keyboard::parse_osc_screens_cover(value)?;
        let changed = self.cover_screens.handle_osc_cover(cover, None, now_secs)?;
        if changed {
            self.invalidate_frame_scenes();
        }
        self.remote_dirty = true;
        Ok(changed)
    }

    /// *Noted* pressed on a phone whose note about last night's show reads `line`. A note that
    /// says something else by now stays: nobody has read that one.
    pub(super) fn last_night_noted(&mut self, line: &ParamValue) -> Result<bool, String> {
        let Some(note) = &self.stage.last_night else {
            return Ok(false);
        };
        if *line != ParamValue::Text(note.line()) {
            return Err("The note says something new. Read it, then press Noted.".into());
        }
        self.stage.last_night = None;
        self.remote_dirty = true;
        Ok(true)
    }

    /// Populates Batch 7 Phone Remote snapshot fields (`screens`, `couch_policy`, `auto_locked`, `game.crowd`).
    pub(super) fn populate_batch7_remote_state(&self, state: &mut RemoteState) {
        state.screens = self
            .project
            .sources
            .iter()
            .filter_map(|src| match &src.kind {
                SourceKind::Screen(sc) => Some(RemoteScreenSummary {
                    id: src.id.clone(),
                    name: sc.called.clone(),
                    covered: self.cover_screens.is_covered(&src.id),
                }),
                _ => None,
            })
            .collect();
        state.couch_policy = CouchAccessPolicy {
            allow_phone_pointer: self.couch_policy.allow_phone_pointer,
            allow_remote_keyboard: self.couch_policy.allow_remote_keyboard,
            blackout: self.project.blackout,
        };
        state.window = self.window_remote_state();
        state.last_night = self
            .stage
            .last_night
            .as_ref()
            .map(crate::resume_note::LastNightNote::line)
            .unwrap_or_default();
        state.auto_locked = self.cover_screens.auto_locked_reason.is_some();
        if let Some(game) = state.game.as_mut() {
            game.crowd = Some(self.remote_crowd_state(None, game.crowd_count));
        }
    }

    pub(super) fn build_remote_game_state(&self) -> Option<lumap_control::web::RemoteGame> {
        (self.project.game.enabled || self.builtin_game_active()).then(|| {
            if let Some(hud) = self.builtin_game_hud() {
                lumap_control::web::RemoteGame {
                    active: true,
                    builtin: true,
                    score: hud.score,
                    lives: hud.lives.min(u32::from(u8::MAX)) as u8,
                    wave: hud.wave,
                    waiting_launch: hud.waiting_launch,
                    game_over: hud.game_over,
                    difficulty: self.project.game.difficulty,
                    title: hud.game.title().into(),
                    line: hud.line(),
                    up_and_down: hud.game.goes_up_and_down(),
                    ..lumap_control::web::RemoteGame::default()
                }
            } else {
                lumap_control::web::RemoteGame {
                    active: true,
                    builtin: false,
                    difficulty: self.project.game.difficulty,
                    ..lumap_control::web::RemoteGame::default()
                }
            }
        })
    }

    /// Enables or disables phone trackpad control, releasing any held drag button immediately on off.
    pub fn set_allow_phone_pointer(&mut self, allow: bool) {
        self.couch_policy.allow_phone_pointer = allow;
        if !allow && self.trackpad_arbiter.is_dragging() {
            self.trackpad_arbiter.release_all();
            let _ = self
                .input_injector
                .inject_pointer(PointerInjectOp::ButtonUp(MouseButton::Left));
        }
        self.remote_dirty = true;
    }

    /// Steps trackpad 0.5 s drag-release timeout and workstation-lock / sleep-gap screen auto-cover.
    pub fn tick_couch_and_privacy(&mut self, now_secs: f64, now_ms: u64) {
        self.tick_window_remote(now_secs);
        self.couch_policy.blackout = self.project.blackout;
        if self.trackpad_arbiter.tick_timeout(now_ms) {
            let _ = self
                .input_injector
                .inject_pointer(PointerInjectOp::ButtonUp(MouseButton::Left));
        }
        let has_screen = self
            .project
            .sources
            .iter()
            .any(|s| matches!(s.kind, SourceKind::Screen(_)));
        let needs_lock_poll = has_screen
            || self.couch_policy.allow_phone_pointer
            || self.couch_policy.allow_remote_keyboard;
        let poll_due = needs_lock_poll
            && self
                .last_desktop_poll_secs
                .is_none_or(|prev| (now_secs - prev).abs() >= 0.25);
        let mut changed = false;
        if poll_due {
            self.last_desktop_poll_secs = Some(now_secs);
            let locked_or_secure = matches!(
                self.input_injector.desktop_state(),
                DesktopSecurityState::LockedOrSecureDesktop
            );
            changed = self.cover_screens.handle_desktop_locked_or_secure(
                locked_or_secure,
                CoverLockReason::WorkstationLocked,
                now_secs,
            );
        }
        if let Some(prev) = self.last_lock_check_secs {
            if self.cover_screens.check_sleep_gap(prev, now_secs) {
                changed = true;
            }
        }
        self.last_lock_check_secs = Some(now_secs);
        if changed {
            self.invalidate_frame_scenes();
            self.remote_dirty = true;
        }
    }

    /// Covers every screen from the desktop computer (also called by UI / keyboard shortcuts).
    pub fn computer_cover_all_screens(&mut self) -> bool {
        let changed = self
            .cover_screens
            .cover_all(CoverActor::Computer, self.sources.time());
        if changed {
            self.invalidate_frame_scenes();
            self.remote_dirty = true;
        }
        changed
    }

    /// Uncovers all screens from the desktop computer (clears any OS auto-lock).
    pub fn computer_uncover_all_screens(&mut self) -> bool {
        let changed = self
            .cover_screens
            .uncover_all(UncoverActor::Computer)
            .unwrap_or(false);
        if changed {
            self.invalidate_frame_scenes();
            self.remote_dirty = true;
        }
        changed
    }

    /// Applies [`redact_screens_in_scene`] using this session's `cover_screens` state.
    pub fn redact_scene_for_screens(
        &self,
        scene: &mut lumap_render::Scene,
        leaving_computer: bool,
        show_on_full_remote: bool,
    ) {
        redact_screens_in_scene(
            scene,
            |id| {
                matches!(
                    self.project.source(id).map(|s| &s.kind),
                    Some(SourceKind::Screen(_))
                )
            },
            |id| self.cover_screens.is_covered(id),
            |id| match self.project.source(id).map(|s| &s.kind) {
                Some(SourceKind::Screen(sc)) => sc.called.clone(),
                _ => "Screen".into(),
            },
            leaving_computer,
            show_on_full_remote,
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "keyboard_companion_tests.rs"]
mod keyboard_companion_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "last_night_phone_tests.rs"]
mod last_night_phone_tests;
