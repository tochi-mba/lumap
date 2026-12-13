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
    /// Advances companion animation, camera person tracking, speech expiry, and render sync.
    pub fn tick_companion(&mut self, now_inst: Instant, now_secs: f64, seen: Option<&Seen>) {
        if !self.project.companion.enabled {
            self.companion.last_tick = Some(now_inst);
            return;
        }
        self.sync_companion_source();
        let out_id = self.companion_projector();
        let scan = out_id.as_deref().and_then(|id| self.scans.get(id));
        let expected_stamp = out_id.as_ref().map(|id| {
            let surfaces = self.companion_surface_rects(id);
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
            let (cw, ch) = (f64::from(seen.size.0), f64::from(seen.size.1));
            if cw > 0.0 && ch > 0.0 {
                let cam_pt = seen
                    .hands
                    .first()
                    .map(lumap_vision::gestures::pinch_point)
                    .or_else(|| seen.spot.map(|(p, _)| p));
                if let Some(pt) = cam_pt {
                    if let Some(proj_px) = scan.corr.sample(pt) {
                        let u = (proj_px.x / f64::from(scan.corr.proj_w.max(1))) as f32;
                        let v = (proj_px.y / f64::from(scan.corr.proj_h.max(1))) as f32;
                        if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                            self.companion.camera_person = Some([u, v]);
                        }
                    }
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
        if let Some(sp) = self.companion.speech.take() {
            if now_secs > sp.expires_at {
                let text = sp.text;
                if self.companion.mood == CompanionMood::Speaking {
                    self.companion.mood = CompanionMood::Neutral;
                }
                self.push_companion_event(
                    CompanionEventKind::SpeechFinished,
                    "Companion finished speaking",
                    Some(self.companion.position),
                    Some(json!({ "text": text })),
                );
                self.companion.last_activity_at = Some(now_inst);
            } else {
                self.companion.speech = Some(sp);
                self.companion.last_activity_at = Some(now_inst);
            }
        }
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

    pub(super) fn push_companion_render_state(&self, now_secs: f64) {
        let mut guard = self
            .companion
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let cfg = &self.project.companion;
        let look = self.companion.camera_person.map_or([0.0, 0.0], |p| {
            [
                ((p[0] - self.companion.position[0]) * 4.0).clamp(-1.0, 1.0),
                ((p[1] - self.companion.position[1]) * 4.0).clamp(-1.0, 1.0),
            ]
        });
        let next = CompanionRenderState {
            name: cfg.name.clone(),
            avatar_path: cfg.avatar_path.clone(),
            avatar_rig: cfg.avatar_rig.clone(),
            style: cfg.avatar_style,
            accent: cfg.accent,
            mood: self.companion.mood,
            speech: self.companion.speech.as_ref().map(|s| s.text.clone()),
            speaking: self
                .companion
                .speech
                .as_ref()
                .is_some_and(|s| s.speaking && now_secs <= s.expires_at),
            card: self.companion.card.clone(),
            look_dir: look,
            legibility: self.companion.last_placement.legibility,
            adaptive_text_scale: cfg.adaptive_text_scale,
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
            .remote_url()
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
        self.companion.last_sdk_export = Some(dir.to_path_buf());
        self.status = format!("exported AI Companion SDK to {}", dir.display());
        Ok(dir.to_path_buf())
    }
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

pub(super) fn clean_f32(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}
