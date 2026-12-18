//! Runtime tick, camera person tracking, speech bubbles, API JSON, and SDK export for AI Companion.

use super::Editor;
use crate::vision::Seen;
use lumap_core::companion::{
    build_companion_sdk, CompanionEventKind, CompanionMood, FollowCameraMode, SafeMap,
    PROTOCOL_VERSION,
};
use lumap_sources::companion::CompanionRenderState;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::Instant;

impl Editor {
    /// True when speech bubbles are hidden because no mapped surface is wide enough to read comfortably.
    #[must_use]
    pub fn companion_bubble_suppressed(&self) -> bool {
        self.companion
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .suppress_bubble
    }

    /// Advances companion animation, camera person tracking, speech expiry, and render sync.
    pub fn tick_companion(&mut self, now_inst: Instant, now_secs: f64, seen: Option<&Seen>) {
        self.companion.turn_clock = now_secs;
        if self.project.blackout
            || !self.project.companion.enabled
            || !self.project.companion.speak_audio
        {
            self.companion.voice.stop();
        }
        self.companion.voice_tick = self.companion.voice.tick();
        let duck = self.companion.voice.ducking();
        self.jukebox.set_voice_duck(duck);
        self.ambient_sound.set_voice_duck(duck);
        if !self.project.companion.enabled {
            self.companion.last_tick = Some(now_inst);
            return;
        }
        if matches!(
            self.companion.turn.turn,
            lumap_core::companion::CompanionTurn::Idle
        ) && self.companion.mood != CompanionMood::Sleepy
        {
            self.companion.turn.set_base_mood(self.companion.mood);
        }
        self.sync_companion_source();
        let out_id = self.companion_projector();
        let scan = out_id.as_deref().and_then(|id| self.scans.get(id));
        let expected_stamp = out_id.as_ref().map(|id| {
            let surfaces = self.companion_surface_shapes(id);
            let cfg_hash = self.companion_map_hash(&surfaces);
            (
                id.clone(),
                scan.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize),
                cfg_hash,
            )
        });
        if self.companion.safe_map.is_none() || self.companion.map_stamp != expected_stamp {
            self.rebuild_companion_safe_map();
        }

        self.tick_companion_camera(now_inst, seen, scan.as_deref());

        let dt = self
            .companion
            .last_tick
            .map_or(1.0 / 60.0, |prev| {
                now_inst.saturating_duration_since(prev).as_secs_f32()
            })
            .clamp(0.0, 0.1);
        self.companion.last_tick = Some(now_inst);
        let step = (dt * self.project.companion.move_speed.max(0.2) * 4.5).clamp(0.0, 1.0);
        for k in 0..2 {
            self.companion.position[k] +=
                (self.companion.target[k] - self.companion.position[k]) * step;
        }

        self.tick_companion_speech_and_idle(now_inst, now_secs);
        self.push_companion_render_state(now_secs);
    }

    fn tick_companion_camera(
        &mut self,
        now_inst: Instant,
        seen: Option<&Seen>,
        scan: Option<&crate::scan::ScanData>,
    ) {
        self.companion.camera_person = None;
        if let (Some(seen), Some(scan)) = (seen, scan) {
            let at = seen
                .hands
                .first()
                .map(lumap_vision::gestures::pinch_point)
                .or_else(|| seen.spot.map(|(p, _)| p));
            let eye = scan.eye(&seen.camera);
            if let Some(n) = at.and_then(|at| eye?.see(at, seen.size)) {
                if (0.0..=1.0).contains(&n.x) && (0.0..=1.0).contains(&n.y) {
                    self.companion.camera_person = Some([n.x as f32, n.y as f32]);
                }
            }
        }

        let person_pos = self.companion.camera_person;
        let person_seen = person_pos.is_some();
        if person_seen != self.companion.prev_person_seen {
            self.companion.prev_person_seen = person_seen;
            if person_seen {
                self.companion.last_activity_at = Some(now_inst);
                self.push_companion_event(
                    CompanionEventKind::PersonEntered,
                    "Camera tracking detected a person or hand in the room",
                    person_pos,
                    None,
                );
            } else {
                self.push_companion_event(
                    CompanionEventKind::PersonLeft,
                    "Camera tracking no longer sees a person in the room",
                    None,
                    None,
                );
            }
        } else if person_seen && self.project.companion.follow_camera != FollowCameraMode::Off {
            self.companion.last_activity_at = Some(now_inst);
        }

        let manual_active = self
            .companion
            .manual_override_until
            .is_some_and(|t| now_inst < t);
        if !manual_active {
            if let Some([ux, uy]) = self.companion.camera_person {
                match self.project.companion.follow_camera {
                    FollowCameraMode::Off => {}
                    FollowCameraMode::TowardUser => self.move_companion_to([ux, uy], false),
                    FollowCameraMode::BesideUser => {
                        let offset = self.companion.screen_size[0] * 0.95;
                        if let Some(map) = &self.companion.safe_map {
                            let right = map
                                .resolve([(ux + offset).min(0.95), uy], self.companion.screen_size);
                            let left = map
                                .resolve([(ux - offset).max(0.05), uy], self.companion.screen_size);
                            let pick = if right.legibility >= left.legibility {
                                right
                            } else {
                                left
                            };
                            self.companion.target = pick.position;
                            self.companion.last_placement = pick;
                        }
                    }
                }
            }
        }
    }

    fn tick_companion_speech_and_idle(&mut self, now_inst: Instant, now_secs: f64) {
        let vt = self.companion.voice_tick;
        if let Some(mut sp) = self.companion.speech.take() {
            let voice_active = sp.speaking && vt.speaking;
            let voice_ended = sp.speaking && vt.finished;
            if !voice_active && (voice_ended || now_secs > sp.expires_at) {
                let text = sp.text;
                let restored = self.companion.turn.finish();
                if matches!(
                    self.companion.mood,
                    CompanionMood::Speaking | CompanionMood::Alert
                ) {
                    self.companion.mood = restored;
                }
                self.push_companion_event(
                    CompanionEventKind::SpeechFinished,
                    "Companion finished speaking",
                    Some(self.companion.position),
                    Some(json!({ "text": text })),
                );
                self.companion.last_activity_at = Some(now_inst);
            } else {
                if voice_active && now_secs > sp.expires_at {
                    sp.expires_at = now_secs + 0.25;
                }
                self.companion.speech = Some(sp);
                self.companion.last_activity_at = Some(now_inst);
            }
        }
        let fx = self.companion.turn.tick(now_secs);
        if let Some(filler) = fx.speak_filler {
            if self.companion.speech.is_none() {
                self.speak_companion_filler(filler);
            }
        }
        if let Some(sent) = self.companion.tell.waiting {
            let elapsed = now_inst.saturating_duration_since(sent).as_secs_f32();
            let nobody =
                self.companion.tell.last_sent_to == Some(super::companion_tell::Listener::Nobody);
            if elapsed >= 35.0 || (nobody && elapsed >= 4.0) || fx.expired {
                self.companion.tell.waiting = None;
                self.companion.mood = self.companion.turn.finish();
            } else if self.companion.speech.is_none() {
                self.companion.mood = if nobody || elapsed >= 30.0 {
                    CompanionMood::Alert
                } else {
                    fx.mood
                };
            }
            self.companion.turn_effects = fx;
            return;
        }
        if fx.expired
            || (!matches!(
                self.companion.turn.turn,
                lumap_core::companion::CompanionTurn::Idle
            ) && self.companion.speech.is_none())
        {
            self.companion.mood = fx.mood;
        }
        self.companion.turn_effects = fx;
        let idle_sleep = self.project.companion.idle_sleep_seconds;
        if idle_sleep > 0.0
            && self.companion.camera_person.is_none()
            && self.companion.speech.is_none()
            && self.companion.mood != CompanionMood::Sleepy
        {
            let last = *self.companion.last_activity_at.get_or_insert(now_inst);
            if now_inst.saturating_duration_since(last).as_secs_f32() >= idle_sleep {
                self.companion.mood = CompanionMood::Sleepy;
            }
        }
    }

    fn companion_active_bubble(&self, now_secs: f64) -> (Option<String>, usize, usize) {
        let fx = &self.companion.turn_effects;
        match &self.companion.speech {
            Some(s) if !self.companion.pages.is_empty() => {
                let vt = self.companion.voice_tick;
                let durs = &self.companion.page_durations;
                let idx = if let (true, true, Some(dur), Some(el)) =
                    (s.speaking, vt.speaking, vt.duration_secs, vt.elapsed_secs)
                {
                    if dur > 0.05 {
                        let frac = (el / dur).clamp(0.0, 0.999);
                        ((frac * self.companion.pages.len() as f64) as usize)
                            .min(self.companion.pages.len().saturating_sub(1))
                    } else {
                        0
                    }
                } else if durs.len() == self.companion.pages.len() {
                    let elapsed = (now_secs - s.started_at).max(0.0);
                    let mut acc = 0.0;
                    let mut chosen = durs.len().saturating_sub(1);
                    for (k, d) in durs.iter().enumerate() {
                        acc += *d;
                        if elapsed <= acc {
                            chosen = k;
                            break;
                        }
                    }
                    chosen
                } else {
                    let progress = ((now_secs - s.started_at)
                        / (s.expires_at - s.started_at).max(0.001))
                    .clamp(0.0, 1.0);
                    ((progress * self.companion.pages.len() as f64) as usize)
                        .min(self.companion.pages.len().saturating_sub(1))
                };
                let text = self.companion.pages.get(idx).unwrap_or(&s.text).clone();
                (Some(text), idx, self.companion.pages.len())
            }
            Some(s) => (Some(s.text.clone()), 0, 1),
            None => {
                let fallback = fx.bubble_text.clone().or_else(|| {
                    self.companion.tell.waiting.and_then(|_| {
                        (self.companion.mood == CompanionMood::Alert)
                            .then(|| "No reply yet".to_owned())
                    })
                });
                (fallback, 0, 1)
            }
        }
    }

    pub(super) fn push_companion_render_state(&self, now_secs: f64) {
        let mut guard = self
            .companion
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let cfg = &self.project.companion;
        let fx = &self.companion.turn_effects;
        let look = fx
            .gaze_target
            .or(self.companion.camera_person)
            .map_or([0.0, 0.0], |p| {
                [
                    ((p[0] - self.companion.position[0]) * 4.0).clamp(-1.0, 1.0),
                    ((p[1] - self.companion.position[1]) * 4.0).clamp(-1.0, 1.0),
                ]
            });
        let (active_page, page_index, page_count) = self.companion_active_bubble(now_secs);
        let out_id = self.companion_projector();
        let proj_size = out_id
            .as_deref()
            .and_then(|id| self.project.output(id))
            .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
        let blur_px = self.companion_blur_at(self.companion.position);
        let separate_bubble = out_id
            .as_deref()
            .is_some_and(|id| self.companion_bubble_rect(id).is_some());
        let suppress_bubble = !separate_bubble
            && cfg.stay_on_mapped_surfaces
            && out_id
                .as_deref()
                .is_some_and(|id| !self.companion_surface_rects(id).is_empty());
        let next = CompanionRenderState {
            name: cfg.name.clone(),
            avatar_path: cfg.avatar_path.clone(),
            avatar_rig: cfg.avatar_rig.clone(),
            style: cfg.avatar_style,
            accent: cfg.accent,
            mood: self.companion.mood,
            speech: active_page,
            speaking: self
                .companion
                .speech
                .as_ref()
                .is_some_and(|s| s.speaking && now_secs <= s.expires_at),
            card: self.companion.card.clone(),
            look_dir: look,
            legibility: self.companion.last_placement.legibility,
            adaptive_text_scale: cfg.adaptive_text_scale,
            nod: fx.nod,
            eyes_up_away: fx.eyes_up_away,
            thinking_dots: fx.show_dots
                && self.companion.speech.is_none()
                && fx.bubble_text.is_none(),
            proj_size,
            blur_px,
            far_away: cfg.far_away,
            page_index,
            page_count,
            bubble_width: (self.companion.screen_size[0] * 1.9).clamp(0.44, 0.84),
            separate_bubble,
            suppress_bubble,
            mouth_open: self.companion.voice_tick.mouth_open,
        };
        if *guard != next {
            *guard = next;
        }
    }

    /// Standardized `lumap.companion.v1` state JSON for `/api/companion` and `/lab/state`.
    #[must_use]
    pub fn companion_api_json(&self) -> Value {
        let cfg = &self.project.companion;
        let out_id = self.companion_projector();
        let surfaces: Vec<String> = out_id
            .as_deref()
            .map(|id| {
                self.project
                    .surfaces_for_output(id)
                    .into_iter()
                    .map(|s| s.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let counts = self
            .companion
            .safe_map
            .as_ref()
            .map_or((0, 0, 0), SafeMap::dead_zone_counts);
        json!({
            "protocol": PROTOCOL_VERSION,
            "enabled": cfg.enabled,
            "name": cfg.name,
            "projector": out_id,
            "avatar_path": cfg.avatar_path,
            "avatar_style": cfg.avatar_style,
            "mood": self.companion.mood.slug(),
            "position": self.companion.position,
            "target": self.companion.target,
            "size": self.companion.screen_size,
            "placement": self.companion.last_placement,
            "speech": self.companion.speech.as_ref().map(|s| json!({
                "text": s.text,
                "speaking": s.speaking,
            })),
            "card": self.companion.card,
            "camera_person": self.companion.camera_person,
            "follow_camera": cfg.follow_camera,
            "constraints": {
                "auto_avoid_blur": cfg.auto_avoid_blur,
                "max_blur_px": cfg.max_blur_px,
                "auto_avoid_shadows": cfg.auto_avoid_shadows,
                "min_light": cfg.min_light,
                "auto_avoid_clutter": cfg.auto_avoid_clutter,
                "stay_on_mapped_surfaces": cfg.stay_on_mapped_surfaces,
                "pause_during_show": cfg.pause_during_show,
                "idle_sleep_seconds": cfg.idle_sleep_seconds,
                "adaptive_text_scale": cfg.adaptive_text_scale,
            },
            "vision": cfg.vision,
            "surface_policy": {
                "allowed_surfaces": cfg.allowed_surfaces,
                "blocked_surfaces": cfg.blocked_surfaces,
            },
            "permissions": {
                "allow_camera_view": cfg.allow_camera_view,
                "allow_ai_vision_override": cfg.allow_ai_vision_override,
            },
            "view_endpoint": "/api/companion/view.png",
            "zones_endpoint": "/api/companion/zones",
            "events_endpoint": "/api/companion/events",
            "latest_event_seq": self.companion.next_event_seq.saturating_sub(1),
            "dead_zone_cells": {
                "too_blurry": counts.0,
                "shadow": counts.1,
                "user": counts.2,
            },
            "dead_zones": cfg.dead_zones,
            "surfaces": surfaces,
            "safe_spots": self.companion.safe_spots,
        })
    }

    /// Exports the drop-in Companion SDK (`companion_protocol.json`, Python + Node.js clients,
    /// README) into `dir`.
    pub fn export_companion_sdk(&mut self, dir: &Path) -> anyhow::Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let out_id = self.companion_projector();
        let surfaces: Vec<String> = out_id
            .as_deref()
            .map(|id| {
                self.project
                    .surfaces_for_output(id)
                    .into_iter()
                    .map(|s| s.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let api_base = self
            .remote_plain_base_url()
            .unwrap_or_else(|| "http://127.0.0.1:8080".into());
        let osc_port = self.osc.as_ref().map_or(9000, |s| s.local_addr().port());
        let files = build_companion_sdk(
            &self.project.companion,
            &api_base,
            osc_port,
            &self.companion.safe_spots,
            &surfaces,
        );
        for (name, contents) in files {
            std::fs::write(dir.join(name), contents)?;
        }
        for (name, contents) in mcp_kit_files(&api_base) {
            std::fs::write(dir.join(name), contents)?;
        }
        self.companion.last_sdk_export = Some(dir.to_path_buf());
        self.status = format!("exported AI Companion SDK to {}", dir.display());
        Ok(dir.to_path_buf())
    }
}

/// Stands in for the remote's token in exported files, which may be shared: the person pastes
/// their own from the companion studio.
pub const TOKEN_PLACEHOLDER: &str = "PASTE_YOUR_LUMAP_TOKEN";

/// The MCP half of the SDK export: every MCP tool with its input schema, worked avatar rigs, and
/// the Claude Desktop and Cursor set-up files (with `TOKEN_PLACEHOLDER` for the token).
#[must_use]
pub fn mcp_kit_files(api_base: &str) -> Vec<(&'static str, String)> {
    use lumap_control::mcp::McpProfile;
    use lumap_control::mcp_config::{client_config, McpClient};
    use lumap_core::companion::{AvatarRig, LayeredRig, SpriteSheetRig};
    let pretty = |v: &Value| serde_json::to_string_pretty(v).unwrap_or_else(|_| "{}".into());
    let rigs = json!({
        "protocol": PROTOCOL_VERSION,
        "how": "POST one as {\"rig\": ...} to /api/companion/avatar_rig, or call the MCP tool companion_avatar_rig.",
        "sprite_sheet": AvatarRig::SpriteSheet(SpriteSheetRig {
            path: "C:/faces/nova_sheet.png".into(),
            ..SpriteSheetRig::default()
        }),
        "layered": AvatarRig::Layered(LayeredRig {
            base_path: "C:/faces/nova_base.png".into(),
            eyes_open_path: "C:/faces/nova_eyes_open.png".into(),
            eyes_closed_path: "C:/faces/nova_eyes_closed.png".into(),
            mouth_closed_path: "C:/faces/nova_mouth_closed.png".into(),
            mouth_open_path: "C:/faces/nova_mouth_open.png".into(),
            ..LayeredRig::default()
        }),
    });
    let exe = std::env::current_exe()
        .ok()
        .map_or_else(|| "lumap".to_string(), |p| p.display().to_string());
    vec![
        (
            "mcp_tools.json",
            pretty(&json!({
                "protocol": PROTOCOL_VERSION,
                "endpoint": format!("{}/api/companion/mcp", api_base.trim_end_matches('/')),
                "tools": lumap_control::mcp::tool_definitions(),
            })),
        ),
        ("avatar_rig_examples.json", pretty(&rigs)),
        (
            "claude_desktop_config.json",
            client_config(
                McpClient::ClaudeDesktop,
                api_base,
                TOKEN_PLACEHOLDER,
                McpProfile::Companion,
                &exe,
            ),
        ),
        (
            "cursor_mcp.json",
            client_config(
                McpClient::Cursor,
                api_base,
                TOKEN_PLACEHOLDER,
                McpProfile::Companion,
                &exe,
            ),
        ),
    ]
}

pub(crate) fn norm_outline_rect(pts: &[lumap_core::geom::Vec2]) -> Option<[f32; 4]> {
    if pts.is_empty() {
        return None;
    }
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for p in pts {
        min_x = min_x.min(p.x as f32);
        min_y = min_y.min(p.y as f32);
        max_x = max_x.max(p.x as f32);
        max_y = max_y.max(p.y as f32);
    }
    Some([
        min_x.clamp(0.0, 1.0),
        min_y.clamp(0.0, 1.0),
        (max_x - min_x).clamp(0.02, 1.0),
        (max_y - min_y).clamp(0.02, 1.0),
    ])
}

pub(super) fn surface_norm_rect(surface: &lumap_core::project::Surface) -> Option<[f32; 4]> {
    norm_outline_rect(&surface.warp.points())
}

/// Points taken along each side of a Bezier surface for its outline.
const OUTLINE_STEPS: usize = 8;

/// A surface's true outline in normalised projector space: a quad's four corners, or points
/// round a Bezier mesh's edge, with its bounding rectangle.
pub(crate) fn surface_shape(
    surface: &lumap_core::project::Surface,
) -> lumap_core::companion::SurfaceShape {
    use lumap_core::geom::Vec2;
    use lumap_core::warp::WarpKind;
    let edge: Vec<Vec2> = match &surface.warp {
        WarpKind::Quad(q) => q.corners.to_vec(),
        WarpKind::Bezier(_) => {
            let n = OUTLINE_STEPS;
            let t = |i: usize| i as f64 / n as f64;
            let uvs = (0..n)
                .map(|i| Vec2::new(t(i), 0.0))
                .chain((0..n).map(|i| Vec2::new(1.0, t(i))))
                .chain((0..n).map(|i| Vec2::new(1.0 - t(i), 1.0)))
                .chain((0..n).map(|i| Vec2::new(0.0, 1.0 - t(i))));
            uvs.map(|uv| surface.warp.uv_to_output(uv)).collect()
        }
    };
    let finite: Vec<Vec2> = edge
        .into_iter()
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .collect();
    lumap_core::companion::SurfaceShape {
        id: surface.id.clone(),
        bounds: norm_outline_rect(&finite)
            .or_else(|| surface_norm_rect(surface))
            .unwrap_or([0.0, 0.0, 1.0, 1.0]),
        outline: finite.iter().map(|p| [p.x as f32, p.y as f32]).collect(),
    }
}

pub(super) fn clean_f32(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn blocking_a_diamond_surface_keeps_out_the_diamond_not_its_box() {
        use lumap_core::companion::{CellState, DeadZoneReason, SafeMap, SurfaceShape};
        use lumap_core::geom::Vec2;
        use lumap_core::warp::{Quad, WarpKind};
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let id = e.project.surfaces[0].id.clone();
        e.project.surfaces[0].warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.5, 0.0),
                Vec2::new(1.0, 0.5),
                Vec2::new(0.5, 1.0),
                Vec2::new(0.0, 0.5),
            ],
        });
        assert!(e.companion_block_surface(&id, DeadZoneReason::UserBlocked));
        let zone = e.project.companion.dead_zones.last().unwrap().clone();
        assert_eq!(zone.outline.len(), 4);
        assert!(zone.contains(0.5, 0.5));
        // Inside the diamond's box, outside the diamond: not blocked.
        assert!(!zone.contains(0.05, 0.05));
        let wall = SurfaceShape::rect("wall", [0.0, 0.0, 1.0, 1.0]);
        let map = SafeMap::build_shapes(&e.project.companion, &[wall], None, None, &[]);
        assert_eq!(map.cell_at(0.05, 0.05), CellState::Clear);
        assert_eq!(map.cell_at(0.5, 0.5), CellState::UserDeadZone);
    }

    #[test]
    fn mcp_kit_lists_every_tool_rigs_and_client_files_without_the_token() {
        let files = mcp_kit_files("http://192.168.1.5:8080/");
        let get = |name: &str| {
            files
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, c)| c.clone())
                .unwrap()
        };
        let tools: Value = serde_json::from_str(&get("mcp_tools.json")).unwrap();
        assert_eq!(
            tools["endpoint"],
            "http://192.168.1.5:8080/api/companion/mcp"
        );
        let names: Vec<&str> = tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        for wanted in [
            "companion_say",
            "companion_avatar_rig",
            "companion_dead_zones",
        ] {
            assert!(names.contains(&wanted), "{wanted} missing");
        }
        let rigs: Value = serde_json::from_str(&get("avatar_rig_examples.json")).unwrap();
        assert_eq!(rigs["sprite_sheet"]["kind"], "sprite_sheet");
        assert_eq!(rigs["layered"]["kind"], "layered");
        assert!(get("claude_desktop_config.json").contains(TOKEN_PLACEHOLDER));
        assert!(get("cursor_mcp.json").contains(&format!("token={TOKEN_PLACEHOLDER}")));
    }
}
