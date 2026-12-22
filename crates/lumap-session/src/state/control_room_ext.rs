//! Batch 6 `Editor` control routing & Phone Remote state hydration helpers.
//!
//! Kept in a dedicated module so `state/control.rs` stays compact and well below file-length
//! caps while wiring Nightstand Dock, Phone Camera Palette Sampler, Phones as Players,
//! Private Second Screen, Live Wall Sketchpad & Laser Ink, Spatial Soundboard, and Room
//! Shortcuts cleanly.

use super::companion_runtime::PhonePrivateKind;
use super::palette_sampler::RoomPaletteApply;
use super::player_seats::PhoneGamePacket;
use super::Editor;
use lumap_control::web::dock::{DockAction, DockState};
use lumap_control::web::roles::RemoteRole;
use lumap_control::web::second_screen::{PrivateInboxKind, PrivateInboxNote};
use lumap_control::web::sketchpad::{
    sketch_wire_value, SketchSurfaceInfo, SketchSurfaceItemPreview,
};
use lumap_control::web::soundboard::{
    RemoteSoundLoop, RemoteSoundPaletteItem, RemoteSoundboardState, RemoteSpeakerCapability,
    ShortcutRouteAction, SoundboardCommand,
};
use lumap_control::web::{RemoteCommand, RemoteGo, RemoteState};
use lumap_core::bedside_dock::PathLightConfig;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::params::ParamValue;
use lumap_core::rules::RuleAction;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Editor {
    /// Handles Batch 6 OSC/controller parameter addresses before the generic project patch path.
    pub(super) fn dispatch_batch6_control(
        &mut self,
        segs: &[&str],
        value: &ParamValue,
        now: f64,
    ) -> Option<bool> {
        match segs {
            ["game", "enabled"] => Some(self.game_enabled_control(value, false)),
            ["ambient", "path_light"] => {
                if value.as_bool() == Some(false) {
                    self.cancel_path_light(now);
                    Some(true)
                } else {
                    Some(self.trigger_path_light_action(&PathLightConfig::default(), now))
                }
            }
            ["ambient", "last_light", "wake"] => {
                let mins = value.as_f64().map(|m| m.round().clamp(0.0, 1439.0) as u32);
                match mins {
                    Some(m) => {
                        let h = (m / 60).min(23) as u8;
                        let min = (m % 60).min(59) as u8;
                        Some(self.set_dock_sunrise_wake(true, h, min))
                    }
                    None => Some(self.set_dock_sunrise_wake(false, 7, 0)),
                }
            }
            ["tool_stage", "button"] => {
                let back = matches!(
                    value,
                    ParamValue::Text(s) if s.trim().eq_ignore_ascii_case("back")
                );
                Some(back && self.exit_tool_stage())
            }
            _ => None,
        }
    }

    /// Executes Batch 6 `RemoteCommand` variants and flags `remote_dirty`.
    pub(super) fn run_batch6_remote_command(
        &mut self,
        command: RemoteCommand,
        now: f64,
    ) -> Result<bool, String> {
        let res = match command {
            RemoteCommand::CueExpect {
                back,
                expect,
                skips,
            } => self.run_expected_cue(back, &expect, skips, now),
            RemoteCommand::Dock(act) => Ok(self.run_dock_command(act, now)),
            RemoteCommand::RoomPalette(pal) => {
                let outcome = self.apply_room_palette(&RoomPaletteApply {
                    primary: pal.primary_rgb,
                    accent: pal.accent_rgb,
                    shadow: pal.shadow_rgb,
                    apply_lamp: pal.apply_lamp,
                    apply_edge: pal.apply_edge,
                    apply_ambient: pal.apply_ambient,
                });
                Ok(outcome.changed)
            }
            RemoteCommand::Sketch(act) => self.apply_sketch_route_action(&act, now).map(|()| true),
            RemoteCommand::Soundboard(cmd) => self.run_soundboard_command(cmd),
            RemoteCommand::Shortcut(act) => self.run_shortcut_command(act),
            RemoteCommand::GameJoin { seat_id, is_full } => {
                self.join_phone_seat(&seat_id, is_full, Instant::now(), now);
                Ok(true)
            }
            RemoteCommand::GameInput {
                steer,
                pointer_x,
                launch,
                restart,
                steer_y,
                pointer_y,
                seat_id,
                seq,
                heartbeat,
                is_full,
            } => {
                let pkt = PhoneGamePacket {
                    steer,
                    steer_y,
                    pointer_x,
                    pointer_y,
                    launch,
                    restart,
                    seq,
                    heartbeat,
                };
                let now_inst = Instant::now();
                if let Some(sid) = seat_id.as_deref().filter(|s| !s.trim().is_empty()) {
                    self.apply_phone_seat_input(sid, is_full, pkt, now_inst, now)
                } else {
                    let high = self.apply_phone_height(steer_y, pointer_y, now_inst);
                    Ok(
                        self.apply_phone_gamepad(steer, pointer_x, launch, restart, now_inst)
                            || high,
                    )
                }
            }
            RemoteCommand::SetKeepPersonalOnPhone(on) => Ok(self.set_keep_personal_on_phone(on)),
            RemoteCommand::ClearPrivateInbox => {
                self.clear_private_phone_inbox();
                Ok(true)
            }
            _ => return Ok(false),
        };
        if matches!(res, Ok(true)) {
            self.remote_dirty = true;
        }
        res
    }

    fn run_dock_command(&mut self, act: DockAction, now: f64) -> bool {
        match act {
            DockAction::WindDown(on) => self.set_night_mode(on),
            DockAction::MuteRoom(mute) => {
                let want_sound = !mute;
                if self.project.ambient.sound == want_sound {
                    false
                } else {
                    self.toggle_dock_mute_room()
                }
            }
            DockAction::PathLight {
                duration_secs,
                surfaces,
            } => {
                let cfg = PathLightConfig {
                    duration_secs,
                    surfaces,
                    ..PathLightConfig::default()
                };
                self.trigger_path_light_action(&cfg, now)
            }
            DockAction::Blackout(want) => {
                if self.project.blackout == want {
                    false
                } else {
                    self.toggle_blackout(now)
                }
            }
            DockAction::Dimmer(dim) => self.set_dock_dimmer(dim),
            DockAction::TapGuard(guard) => self.set_dock_tap_guard(guard),
            DockAction::SunriseWake {
                enabled,
                hour,
                minute,
            } => self.set_dock_sunrise_wake(enabled, hour, minute),
        }
    }

    fn run_soundboard_command(&mut self, cmd: SoundboardCommand) -> Result<bool, String> {
        match cmd {
            SoundboardCommand::PlaceLoop {
                clip_id,
                surface_id,
                uv,
                depth,
            } => {
                self.place_soundboard_loop(&clip_id, &surface_id, uv, depth)?;
                Ok(true)
            }
            SoundboardCommand::MoveLoop {
                id,
                surface_id,
                uv,
                depth,
            } => {
                self.move_soundboard_loop(&id, &surface_id, uv, depth)?;
                Ok(true)
            }
            SoundboardCommand::SetLoopVolume { id, volume } => {
                self.set_soundboard_loop_volume(&id, volume, true)?;
                Ok(true)
            }
            SoundboardCommand::SetLoopMuted { id, muted } => {
                self.set_soundboard_loop_muted(&id, muted)?;
                Ok(true)
            }
            SoundboardCommand::RemoveLoop { id } => Ok(self.remove_soundboard_loop(&id)),
            SoundboardCommand::PlaySfx {
                surface_id,
                uv,
                clip_id,
            } => Ok(self.play_soundboard_sfx(Some(&surface_id), Some(uv), &clip_id)),
        }
    }

    fn run_shortcut_command(&mut self, act: ShortcutRouteAction) -> Result<bool, String> {
        match act {
            ShortcutRouteAction::Trigger { id, secret } => self
                .trigger_room_shortcut(&id, &secret, now_unix_ms())
                .map(|out| !out.debounced)
                .map_err(|e| format!("{e:?}")),
            ShortcutRouteAction::Create {
                label,
                target,
                rate_limit_ms,
            } => {
                self.create_room_shortcut(&label, &target, rate_limit_ms)?;
                Ok(true)
            }
            ShortcutRouteAction::Revoke { id } => Ok(self.revoke_room_shortcut(&id)),
            ShortcutRouteAction::Regenerate { id } => {
                Ok(self.regenerate_room_shortcut_secret(&id).is_some())
            }
            ShortcutRouteAction::Delete { id } => Ok(self.delete_room_shortcut(&id)),
        }
    }

    /// Populates all Batch 6 state fields on [`RemoteState`] and [`RemoteGame`].
    pub(super) fn populate_batch6_remote_state(&self, state: &mut RemoteState, now: f64) {
        let dock = self.dock_snapshot(now);
        state.dock = Some(DockState {
            oled_dimmer: dock.oled_dimmer,
            accidental_tap_guard: dock.accidental_tap_guard,
            wind_down: dock.wind_down,
            wind_down_waiting: dock.wind_down_waiting,
            live_show: dock.live_show,
            muted: dock.muted,
            path_light_active: dock.path_light_active,
            path_light_remaining_secs: dock.path_light_remaining_secs,
            blackout: dock.blackout,
            sunrise_wake_enabled: dock.sunrise_wake_enabled,
            sunrise_wake_time: dock.sunrise_wake_time,
            sunrise_wake_hour: dock.sunrise_wake_hour,
        });

        self.populate_sketch_remote(state, now);
        self.populate_soundboard_remote(state);

        state.shortcuts = self.room_shortcuts();
        state.keep_personal_on_phone = self.keep_personal_on_phone();
        state.private_inbox = self
            .private_phone_inbox()
            .into_iter()
            .map(|n| PrivateInboxNote {
                id: n.id,
                seq: n.seq,
                kind: match n.kind {
                    PhonePrivateKind::Notification => PrivateInboxKind::Notification,
                    PhonePrivateKind::CompanionReply => PrivateInboxKind::CompanionReply,
                },
                topic: n.topic,
                title: n.title,
                body: n.body,
                at_secs: n.at_secs,
            })
            .collect();
        state.go = Some(RemoteGo {
            next: self.next_go(),
            back: self.cues.back_stop(&self.project.cues, now),
            running: state.transport.is_some()
                || self.cues.fade.is_some()
                || self.countdown.is_some(),
            countdown: self.countdown_seconds(now),
        });
        state.seat_map = self.phone_seat_map();
        if let Some(g) = state.game.as_mut() {
            g.pad_kind = self.active_pad_kind();
            g.seats = self.phone_seats_snapshot(now);
            g.crowd_count = self.phone_crowd_count();
            g.wifi_hint = self.phone_join_diagnostic(now);
        }
    }

    fn populate_sketch_remote(&self, state: &mut RemoteState, now: f64) {
        let sk_cfg = self.sketch_config();
        let active_laser = self.active_sketch_strokes(None, now);
        let sk_surfs: Vec<SketchSurfaceInfo> = self
            .project
            .surfaces
            .iter()
            .map(|s| {
                let items = state
                    .wall_items
                    .iter()
                    .filter(|w| w.surface_id == s.id)
                    .map(|w| SketchSurfaceItemPreview {
                        id: w.id.clone(),
                        label: w.label.clone(),
                        kind: format!("{:?}", w.kind).to_ascii_lowercase(),
                        zone: w.zone,
                    })
                    .collect();
                SketchSurfaceInfo {
                    id: s.id.clone(),
                    name: s.nicknames.first().cloned().unwrap_or_else(|| s.id.clone()),
                    aspect: self.surface_sketch_aspect(&s.id),
                    stroke_count: sk_cfg
                        .strokes
                        .iter()
                        .filter(|st| st.surface_id == s.id)
                        .count(),
                    items,
                }
            })
            .collect();
        state.sketch_config = Some(sk_cfg.clone());
        state.sketch = Some(sketch_wire_value(
            RemoteRole::Full,
            &sk_cfg,
            &sk_surfs,
            &active_laser,
            None,
        ));
    }

    fn populate_soundboard_remote(&self, state: &mut RemoteState) {
        let sp = self.soundboard_speaker_capability();
        let (loop_pal, sfx_pal) = self.soundboard_palette();
        state.soundboard = RemoteSoundboardState {
            speaker: RemoteSpeakerCapability {
                speaker_layout: sp.speaker_layout,
                channel_count: sp.channel_count,
                channel_labels: sp.channel_labels,
                banner: sp.banner,
            },
            loops: self
                .soundboard_loops()
                .into_iter()
                .map(|lp| RemoteSoundLoop {
                    id: lp.id,
                    clip_id: lp.clip_id,
                    label: lp.label,
                    surface_id: lp.surface_id,
                    uv: lp.uv,
                    depth: lp.depth,
                    volume: lp.volume,
                    muted: lp.muted,
                    place_round: lp.place.round,
                })
                .collect(),
            loop_palette: loop_pal
                .into_iter()
                .map(|i| RemoteSoundPaletteItem {
                    id: i.id,
                    label: i.label,
                    custom: i.custom,
                })
                .collect(),
            sfx_palette: sfx_pal
                .into_iter()
                .map(|i| RemoteSoundPaletteItem {
                    id: i.id,
                    label: i.label,
                    custom: i.custom,
                })
                .collect(),
        };
    }

    fn dispatch_person(&mut self, cmd: Command, now_s: f64) -> Result<(), String> {
        self.dispatch(CommandEnvelope::new(Actor::Person, cmd), now_s)
            .map(|_| ())
    }

    fn dispatch_menu_param(
        &mut self,
        address: String,
        value: ParamValue,
        now_s: f64,
    ) -> Result<(), String> {
        self.dispatch_person(Command::SetParam { address, value }, now_s)
    }

    /// Executes a [`RuleAction`] triggered by an interactive `WallButton`.
    pub fn execute_wall_rule_action(
        &mut self,
        action: &RuleAction,
        now_s: f64,
    ) -> Result<(), String> {
        match action {
            RuleAction::Rumble { spec } => {
                self.game_rumble_control(&ParamValue::Text(spec.clone()));
                Ok(())
            }
            RuleAction::LightbarFlash { rgb, blink, .. } => {
                let (rgb, blink) = self.lamp_flash_allowed(*rgb, *blink, false);
                let (on, off) = if blink { (22, 22) } else { (0, 0) };
                self.set_lightbar(rgb, on, off);
                Ok(())
            }
            RuleAction::LampMode { mode } => self.dispatch_person(
                Command::SetParam {
                    address: "/lightbar/mode".into(),
                    value: ParamValue::Text(mode.slug().to_string()),
                },
                now_s,
            ),
            RuleAction::CueGo { cue } => self.dispatch_person(
                Command::GoCue {
                    id: (!cue.trim().is_empty()).then(|| cue.trim().to_string()),
                },
                now_s,
            ),
            RuleAction::Ambient { on } => {
                self.dispatch_person(Command::ShowAmbient { on: *on }, now_s)
            }
            RuleAction::AmbientPreset { preset } => self.dispatch_person(
                Command::ApplyAtmosphere {
                    preset: preset.clone(),
                },
                now_s,
            ),
            RuleAction::Param { address, value } => {
                let set = Command::SetParam {
                    address: address.clone(),
                    value: value.clone(),
                };
                // Every press comes through here as `Actor::Person`, whoever made it.
                self.dispatch_as(
                    CommandEnvelope::new(Actor::Person, set),
                    lumap_core::recording::Asker::WallButton,
                    now_s,
                )
                .map(|_| ())
                .inspect_err(|why| self.status.clone_from(why))
            }
            RuleAction::Blackout { on } => {
                self.dispatch_menu_param("/show/blackout".into(), ParamValue::Bool(*on), now_s)
            }
            RuleAction::StylePack { pack } => self.dispatch_menu_param(
                "/ambient/style_pack".into(),
                ParamValue::Text(pack.name().into()),
                now_s,
            ),
            RuleAction::AmbientPieceVisible { piece, visible } => self.dispatch_menu_param(
                format!("/ambient/piece/{}/visible", piece.trim()),
                ParamValue::Bool(*visible),
                now_s,
            ),
            RuleAction::ShowSurface { surface, visible } => self.dispatch_menu_param(
                format!("/surface/{}/visible", surface.trim()),
                ParamValue::Bool(*visible),
                now_s,
            ),
            RuleAction::CallWebhook {
                target_id,
                service,
                payload_json,
            } => {
                let target =
                    self.target_for_call("A wall button", target_id, service, payload_json)?;
                let lan = self.project.smart_home.allow_non_lan;
                super::spatial_menu::enqueue_wall_webhook(
                    self.session_id,
                    target,
                    service.clone(),
                    payload_json.clone(),
                    lan,
                )
            }
            RuleAction::WallToast { text, .. } => {
                self.status = if text.trim().is_empty() {
                    "Wall button triggered".into()
                } else {
                    text.clone()
                };
                Ok(())
            }
            RuleAction::EffectMoment { effect } => self.dispatch_menu_param(
                super::big_moment::address_of(effect),
                ParamValue::Bool(true),
                now_s,
            ),
            RuleAction::FlashSurface { .. } | RuleAction::CreatureAct { .. } => Ok(()),
            RuleAction::PathLight { .. } => {
                self.trigger_path_light_from_rule(action, now_s);
                Ok(())
            }
        }
    }
}
