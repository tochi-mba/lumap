//! Runtime engine for the standardized AI Companion (`lumap.companion.v1`).
//!
//! Manages spatial legibility (`SafeMap` from scan focus blur + cast-shadow attenuation + mapped
//! surfaces + user dead zones), smooth movement, camera person tracking, speech bubbles with
//! optional OS text-to-speech, and Drop-in SDK export.

use super::Editor;
use crate::editor::vision::Seen;
use lumap_core::companion::{
    build_companion_sdk, CompanionCard, CompanionCommand, CompanionConfig, CompanionEvent,
    CompanionEventKind, CompanionMood, DeadZone, DeadZoneReason, FollowCameraMode, PlacementResult,
    SafeMap, SafeSpot, SpeechBubble, COMPANION_SOURCE_ID, PROTOCOL_VERSION,
};
use lumap_core::params::ParamValue;
use lumap_sources::companion::{CompanionFrameSource, CompanionRenderState};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const MAX_COMPANION_EVENTS: usize = 64;

/// Transient runtime state held on [`Editor`] for the active AI Companion.
#[derive(Debug)]
pub struct CompanionRuntime {
    /// Current rendered `[x, y]` center in normalised projector coordinates (`0..1`).
    pub position: [f32; 2],
    /// Smoothed destination `[x, y]`.
    pub target: [f32; 2],
    /// Current screen `[width, height]`.
    pub screen_size: [f32; 2],
    /// Current emotional expression.
    pub mood: CompanionMood,
    /// Ephemeral speech bubble.
    pub speech: Option<SpeechBubble>,
    /// Optional structured info card.
    pub card: Option<CompanionCard>,
    /// Last resolution result (whether clamped, reason, legibility, surface).
    pub last_placement: PlacementResult,
    /// Spatial legibility & dead-zone map for the active projector.
    pub safe_map: Option<SafeMap>,
    /// Recommended clean spots across mapped surfaces.
    pub safe_spots: Vec<SafeSpot>,
    /// Camera-tracked person/hand position in normalised projector coordinates, if seen.
    pub camera_person: Option<[f32; 2]>,
    /// Suppresses camera auto-follow briefly right after an explicit `move` command.
    pub manual_override_until: Option<Instant>,
    /// Last animation frame timestamp.
    pub last_tick: Option<Instant>,
    /// Shared render state read by [`CompanionFrameSource`].
    pub shared: Arc<Mutex<CompanionRenderState>>,
    /// Whether `COMPANION_SOURCE_ID` has been inserted into `Editor::sources`.
    pub bound: bool,
    /// Visualize blur, shadow, and user dead zones on the editor canvas.
    pub show_dead_zones: bool,
    /// When true, dragging on empty canvas space creates a new companion dead zone.
    pub draw_dead_zone: bool,
    /// In-progress normalized `[x, y]` start corner when drawing a dead zone on canvas.
    pub dead_zone_drag_start: Option<[f32; 2]>,
    /// Projector + scan pointer + config/surface layout hash to invalidate `safe_map` only when needed.
    map_stamp: Option<(String, usize, u64)>,
    /// Last exported SDK directory.
    pub last_sdk_export: Option<PathBuf>,
    /// Show the collapsible live AI vision preview inside the Companion card.
    pub show_ai_view_preview: bool,
    /// Last time the remote `view.png` buffer was rendered.
    pub last_view_png_at: Option<Instant>,
    /// Latest encoded PNG bytes for `GET /api/companion/view.png`.
    pub cached_remote_view_png: Option<Vec<u8>>,
    /// Rolling buffer of reactive companion events for `GET /api/companion/events`.
    pub events: VecDeque<CompanionEvent>,
    /// Next monotonic sequence number assigned to emitted companion events.
    pub next_event_seq: u64,
    /// Tracks whether a person/hand was seen on the previous tick to edge-trigger events.
    pub prev_person_seen: bool,
    /// Timestamp of last user/API/camera activity for `idle_sleep_seconds`.
    pub last_activity_at: Option<Instant>,
    /// True while a background worker thread is rendering/encoding `/api/companion/view.png`.
    pub(super) view_worker_busy: Arc<std::sync::atomic::AtomicBool>,
    /// Cached `/api/companion/zones` JSON value, invalidated when safe-map or config changes.
    zones_json_cache: Option<Value>,
    /// Cached `/api/companion/events` JSON value keyed by `next_event_seq`.
    events_json_cache: Option<(u64, Value)>,
}

impl Default for CompanionRuntime {
    fn default() -> Self {
        Self {
            position: [0.5, 0.45],
            target: [0.5, 0.45],
            screen_size: [0.24, 0.24],
            mood: CompanionMood::Neutral,
            speech: None,
            card: None,
            last_placement: PlacementResult::default(),
            safe_map: None,
            safe_spots: Vec::new(),
            camera_person: None,
            manual_override_until: None,
            last_tick: None,
            shared: Arc::new(Mutex::new(CompanionRenderState::default())),
            bound: false,
            show_dead_zones: true,
            draw_dead_zone: false,
            dead_zone_drag_start: None,
            map_stamp: None,
            last_sdk_export: None,
            show_ai_view_preview: false,
            last_view_png_at: None,
            cached_remote_view_png: None,
            events: VecDeque::new(),
            next_event_seq: 1,
            prev_person_seen: false,
            last_activity_at: None,
            view_worker_busy: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            zones_json_cache: None,
            events_json_cache: None,
        }
    }
}

impl Editor {
    /// Target projector id for the AI Companion (`""` chooses the first enabled output).
    #[must_use]
    pub fn companion_projector(&self) -> Option<String> {
        let chosen = self.project.companion.projector.trim();
        if !chosen.is_empty() && self.project.output(chosen).is_some() {
            return Some(chosen.to_string());
        }
        self.project
            .outputs
            .iter()
            .find(|o| o.enabled)
            .or_else(|| self.project.outputs.first())
            .map(|o| o.id.clone())
    }

    /// True when the companion should composite onto `output`.
    #[must_use]
    pub fn companion_active_on(&self, output: &str) -> bool {
        self.stage_state().companion_status == super::stage::CompanionStatus::Active
            && self.companion_projector().as_deref() == Some(output)
    }

    /// Registers [`COMPANION_SOURCE_ID`] in `self.sources` when enabled.
    pub fn sync_companion_source(&mut self) {
        if !self.project.companion.enabled {
            self.companion.bound = false;
            self.sources.remove(COMPANION_SOURCE_ID);
            return;
        }
        if !self.companion.bound || !self.sources.contains(COMPANION_SOURCE_ID) {
            self.sources.insert(
                COMPANION_SOURCE_ID.into(),
                Box::new(CompanionFrameSource::new(Arc::clone(
                    &self.companion.shared,
                ))),
            );
            self.companion.bound = true;
        }
    }

    /// Normalised `[x, y, w, h]` bounds of visible mapped surfaces on `out_id`.
    #[must_use]
    pub fn companion_surface_rects(&self, out_id: &str) -> Vec<(String, [f32; 4])> {
        self.project
            .surfaces_for_output(out_id)
            .into_iter()
            .filter(|s| s.visible)
            .map(|s| {
                let rect = surface_norm_rect(s).unwrap_or([0.0, 0.0, 1.0, 1.0]);
                (s.id.clone(), rect)
            })
            .collect()
    }

    /// Rebuilds the spatial legibility [`SafeMap`] from the active projector's scan optics, mapped
    /// surface bounding rects, scanned clutter features, and user dead zones.
    pub fn rebuild_companion_safe_map(&mut self) {
        let Some(out_id) = self.companion_projector() else {
            self.companion.safe_map = None;
            self.companion.safe_spots.clear();
            return;
        };
        let surfaces = self.companion_surface_rects(&out_id);

        let scan = self.scans.get(&out_id);
        let optics = scan.as_ref().map(|s| s.room_optics());
        let clutter_rects: Vec<[f32; 4]> = scan
            .as_ref()
            .map(|s| {
                s.features
                    .iter()
                    .filter(|f| f.keep_dark)
                    .filter_map(|f| norm_outline_rect(&f.outline))
                    .collect()
            })
            .unwrap_or_default();
        let map = match &optics {
            Some(opt) => SafeMap::build_with_clutter(
                &self.project.companion,
                &surfaces,
                if self.scans.get(&out_id).is_some_and(|s| s.sharp.width > 0) {
                    Some((opt.blur.width, opt.blur.height, &opt.blur.px))
                } else {
                    None
                },
                Some((opt.blur.width, opt.blur.height, &opt.light)),
                &clutter_rects,
            ),
            None => SafeMap::build_with_clutter(
                &self.project.companion,
                &surfaces,
                None,
                None,
                &clutter_rects,
            ),
        };
        let size = [
            self.project.companion.screen_size[0].clamp(0.08, 0.65),
            self.project.companion.screen_size[1].clamp(0.08, 0.65),
        ];
        self.companion.screen_size = size;
        self.companion.safe_spots = map.safe_spots(size, 6);
        self.companion.safe_map = Some(map);
        let cfg_hash = self.companion_map_hash(&surfaces);
        self.companion.map_stamp = Some((
            out_id,
            scan.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize),
            cfg_hash,
        ));
        self.companion.zones_json_cache = None;
    }

    fn companion_map_hash(&self, surfaces: &[(String, [f32; 4])]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let c = &self.project.companion;
        for (id, r) in surfaces {
            id.hash(&mut h);
            for v in r {
                v.to_bits().hash(&mut h);
            }
        }
        for z in &c.dead_zones {
            (z.id.as_str(), z.reason as u8).hash(&mut h);
            for v in z.rect {
                v.to_bits().hash(&mut h);
            }
        }
        c.allowed_surfaces.hash(&mut h);
        c.blocked_surfaces.hash(&mut h);
        (
            c.screen_size[0].to_bits(),
            c.screen_size[1].to_bits(),
            c.max_blur_px.to_bits(),
            c.min_light.to_bits(),
            c.stay_on_mapped_surfaces,
            c.auto_avoid_clutter,
        )
            .hash(&mut h);
        h.finish()
    }

    /// Cached `/api/companion/zones` JSON snapshot, rebuilt only after companion/safe-map changes.
    pub(super) fn cached_companion_zones_json(&mut self) -> Value {
        if let Some(cached) = &self.companion.zones_json_cache {
            return cached.clone();
        }
        let v = super::companion_view::companion_zones_json(self);
        self.companion.zones_json_cache = Some(v.clone());
        v
    }

    /// Cached `/api/companion/events` full-feed JSON snapshot keyed by `next_event_seq`.
    pub(super) fn cached_companion_events_json(&mut self) -> Value {
        let seq = self.companion.next_event_seq;
        if let Some((cached_seq, cached)) = &self.companion.events_json_cache {
            if *cached_seq == seq {
                return cached.clone();
            }
        }
        let v = self.companion_events_json(0);
        self.companion.events_json_cache = Some((seq, v.clone()));
        v
    }

    /// Updates persisted `[companion]` settings (live-safe so both UI and API can configure dead
    /// zones and avatars without leaving Show Mode).
    pub fn companion_settings(&mut self, f: impl FnOnce(&mut CompanionConfig)) -> bool {
        self.companion_settings_live(true, f)
    }

    /// Updates `[companion]` settings, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`].
    pub fn companion_settings_live(
        &mut self,
        commit: bool,
        f: impl FnOnce(&mut CompanionConfig),
    ) -> bool {
        if self.show_mode && !self.wall_can_be_borrowed() {
            return false;
        }
        let before = self.project.companion.clone();
        let mut after = before.clone();
        f(&mut after);
        after.screen_size[0] = clean_f32(after.screen_size[0], 0.08, 0.65, 0.24);
        after.screen_size[1] = clean_f32(after.screen_size[1], 0.08, 0.65, 0.24);
        after.max_blur_px = clean_f32(after.max_blur_px, 2.0, 64.0, 12.0);
        after.min_light = clean_f32(after.min_light, 0.05, 0.90, 0.35);
        after.move_speed = clean_f32(after.move_speed, 0.2, 6.0, 1.6);
        after.home[0] = clean_f32(after.home[0], 0.05, 0.95, 0.5);
        after.home[1] = clean_f32(after.home[1], 0.05, 0.95, 0.45);
        after.idle_sleep_seconds = clean_f32(after.idle_sleep_seconds, 0.0, 3600.0, 0.0);
        if after == before {
            if commit {
                self.history.commit();
            }
            return false;
        }
        self.history.push_named(
            &mut self.project,
            "Edit companion settings",
            Box::new(super::companion_view::SetCompanion { before, after }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        self.companion.map_stamp = None;
        self.companion.zones_json_cache = None;
        self.remote_dirty = true;
        if (!self.project.companion.enabled || !self.project.companion.vision.enabled)
            && self.remote.is_some()
        {
            if let Some(r) = &self.remote {
                r.publish_companion_view(None);
            }
        }
        self.sync_companion_source();
        self.rebuild_companion_safe_map();
        if let Some(map) = &self.companion.safe_map {
            let res = map.resolve(self.companion.target, self.companion.screen_size);
            self.companion.target = res.position;
            self.companion.last_placement = res;
        }
        self.push_companion_render_state(self.sources.time());
        if self.show_mode && commit {
            self.autosave_now();
        }
        true
    }

    /// Blocks a mapped surface's rectangle as a user dead zone.
    pub fn companion_block_surface(&mut self, surface_id: &str, reason: DeadZoneReason) -> bool {
        let Some(rect) = self.project.surface(surface_id).and_then(surface_norm_rect) else {
            return false;
        };
        let label = format!("Block {surface_id}");
        self.companion_settings(|c| {
            let id = c.fresh_dead_zone_id(surface_id);
            c.dead_zones.push(DeadZone {
                id,
                label,
                rect,
                reason,
            });
        })
    }

    /// Records a reactive event in `companion.events` for polling by `/api/companion/events`.
    pub fn push_companion_event(
        &mut self,
        kind: CompanionEventKind,
        message: impl Into<String>,
        position: Option<[f32; 2]>,
        data: Option<Value>,
    ) {
        let seq = self.companion.next_event_seq;
        self.companion.next_event_seq = seq.saturating_add(1);
        self.companion.events.push_back(CompanionEvent {
            seq,
            kind,
            at_s: self.sources.time(),
            message: message.into(),
            position,
            data,
        });
        while self.companion.events.len() > MAX_COMPANION_EVENTS {
            self.companion.events.pop_front();
        }
    }

    /// JSON feed returned by `/api/companion/events` and `/lab/companion/events.json`.
    #[must_use]
    pub fn companion_events_json(&self, since: u64) -> Value {
        let events: Vec<&CompanionEvent> = self
            .companion
            .events
            .iter()
            .filter(|e| e.seq > since)
            .collect();
        json!({
            "protocol": PROTOCOL_VERSION,
            "latest_seq": self.companion.next_event_seq.saturating_sub(1),
            "events": events,
        })
    }

    /// Executes a normalized [`CompanionCommand`]. Returns `true` when valid/applied.
    pub fn apply_companion_command(&mut self, cmd: CompanionCommand) -> bool {
        let now_secs = self.sources.time();
        self.companion.last_activity_at = Some(Instant::now());
        self.remote_dirty = true;
        match cmd {
            CompanionCommand::SetEnabled(on) => {
                self.companion_settings(|c| c.enabled = on);
                if on {
                    self.exit_game_mode_for_content("AI Companion");
                    let home = self.project.companion.home;
                    self.move_companion_to(home, true);
                }
            }
            CompanionCommand::SetAvatar(path) => {
                let p = path.trim().to_string();
                self.companion_settings(|c| c.avatar_path = p);
            }
            CompanionCommand::SetAvatarRig(rig) => {
                self.companion_settings(|c| c.avatar_rig = rig);
            }
            CompanionCommand::SetMood(mood) => {
                self.companion.mood = mood;
            }
            CompanionCommand::Move {
                x,
                y,
                surface,
                size,
                instant,
            } => {
                if let Some(sz) = size {
                    self.companion_settings(|c| c.screen_size = sz);
                }
                let desired = if let Some(ref sid) = surface {
                    if let Some(spot) = self
                        .companion
                        .safe_spots
                        .iter()
                        .find(|s| s.surface.as_deref() == Some(sid.as_str()))
                    {
                        [spot.x, spot.y]
                    } else if let Some(rect) = self.project.surface(sid).and_then(surface_norm_rect)
                    {
                        [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5]
                    } else {
                        return false;
                    }
                } else {
                    [
                        x.unwrap_or(self.companion.target[0]),
                        y.unwrap_or(self.companion.target[1]),
                    ]
                };
                self.move_companion_to(desired, instant);
                self.companion.manual_override_until =
                    Some(Instant::now() + Duration::from_secs(6));
            }
            CompanionCommand::Say {
                text,
                mood,
                duration,
                speak,
            } => {
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() {
                    self.companion.speech = None;
                    if let Some(m) = mood {
                        self.companion.mood = m;
                    }
                } else {
                    let words = trimmed.split_whitespace().count().max(2) as f64;
                    let secs = duration.unwrap_or((1.8 + words * 0.42).clamp(2.8, 16.0));
                    let voice = speak.unwrap_or(self.project.companion.speak_audio);
                    self.companion.speech = Some(SpeechBubble {
                        text: trimmed.clone(),
                        speaking: voice,
                        started_at: now_secs,
                        expires_at: now_secs + secs,
                    });
                    self.companion.mood = mood.unwrap_or(CompanionMood::Speaking);
                    if voice {
                        speak_text_async(&trimmed);
                    }
                }
            }
            CompanionCommand::Card {
                title,
                body,
                bullets,
                progress,
                clear,
            } => {
                if clear {
                    self.companion.card = None;
                } else {
                    self.companion.card = Some(CompanionCard {
                        title,
                        body,
                        bullets,
                        progress,
                    });
                }
            }
            CompanionCommand::AddDeadZone {
                label,
                rect,
                reason,
            } => {
                self.companion_settings(|c| {
                    let id = c.fresh_dead_zone_id(&label);
                    c.dead_zones.push(DeadZone {
                        id,
                        label,
                        rect: [
                            rect[0].clamp(0.0, 1.0),
                            rect[1].clamp(0.0, 1.0),
                            rect[2].clamp(0.01, 1.0),
                            rect[3].clamp(0.01, 1.0),
                        ],
                        reason,
                    });
                });
            }
            CompanionCommand::RemoveDeadZone(id) => {
                self.companion_settings(|c| c.dead_zones.retain(|z| z.id != id));
            }
            CompanionCommand::ClearDeadZones => {
                self.companion_settings(|c| c.dead_zones.clear());
            }
            CompanionCommand::SetVision(patch) => {
                self.companion_settings(|c| c.vision.apply_patch(&patch));
                self.push_companion_event(
                    CompanionEventKind::VisionChanged,
                    "Companion vision settings updated",
                    Some(self.companion.position),
                    serde_json::to_value(&self.project.companion.vision).ok(),
                );
            }
            CompanionCommand::SetSurfacePolicy {
                allow,
                block,
                clear,
            } => {
                self.companion_settings(|c| {
                    if clear {
                        c.allowed_surfaces.clear();
                        c.blocked_surfaces.clear();
                    }
                    if let Some(a) = allow {
                        c.allowed_surfaces = a;
                    }
                    if let Some(b) = block {
                        c.blocked_surfaces = b;
                    }
                });
            }
        }
        self.push_companion_render_state(now_secs);
        true
    }

    /// Moves target toward `desired`, clamping out of blurry/shadowed/blocked dead zones.
    pub fn move_companion_to(&mut self, desired: [f32; 2], instant: bool) {
        if self.companion.safe_map.is_none() {
            self.rebuild_companion_safe_map();
        }
        let res = match &self.companion.safe_map {
            Some(map) => map.resolve(desired, self.companion.screen_size),
            None => PlacementResult {
                position: [desired[0].clamp(0.1, 0.9), desired[1].clamp(0.1, 0.9)],
                clamped: false,
                blocked_by: None,
                legibility: 1.0,
                surface: None,
            },
        };
        let moved_enough = (self.companion.last_placement.position[0] - res.position[0]).abs()
            > 0.002
            || (self.companion.last_placement.position[1] - res.position[1]).abs() > 0.002
            || !self.companion.last_placement.clamped;
        self.companion.target = res.position;
        if instant {
            self.companion.position = res.position;
        }
        if res.clamped && moved_enough {
            let reason = res.blocked_by.map_or("dead zone", DeadZoneReason::label);
            self.push_companion_event(
                CompanionEventKind::PlacementClamped,
                format!("Clamped placement out of {reason}"),
                Some(res.position),
                Some(json!({ "desired": desired, "blocked_by": res.blocked_by })),
            );
        }
        self.companion.last_placement = res;
    }

    /// Handles OSC messages under `/companion/...`.
    pub(super) fn companion_osc_control(&mut self, rest: &[&str], value: &ParamValue) -> bool {
        match rest {
            ["enabled"] => value
                .as_bool()
                .is_some_and(|on| self.apply_companion_command(CompanionCommand::SetEnabled(on))),
            ["x"] => value.as_f64().filter(|v| v.is_finite()).is_some_and(|x| {
                self.apply_companion_command(CompanionCommand::Move {
                    x: Some(x as f32),
                    y: None,
                    surface: None,
                    size: None,
                    instant: false,
                })
            }),
            ["y"] => value.as_f64().filter(|v| v.is_finite()).is_some_and(|y| {
                self.apply_companion_command(CompanionCommand::Move {
                    x: None,
                    y: Some(y as f32),
                    surface: None,
                    size: None,
                    instant: false,
                })
            }),
            ["say"] => match value {
                ParamValue::Text(t) => self.apply_companion_command(CompanionCommand::Say {
                    text: t.clone(),
                    mood: None,
                    duration: None,
                    speak: None,
                }),
                _ => false,
            },
            ["mood"] => match value {
                ParamValue::Text(m) => CompanionMood::parse(m).is_some_and(|mood| {
                    self.apply_companion_command(CompanionCommand::SetMood(mood))
                }),
                _ => false,
            },
            ["surface"] => match value {
                ParamValue::Text(s) => self.apply_companion_command(CompanionCommand::Move {
                    x: None,
                    y: None,
                    surface: Some(s.clone()),
                    size: None,
                    instant: false,
                }),
                _ => false,
            },
            _ => false,
        }
    }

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
        scan: Option<&crate::editor::scan::ScanData>,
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

    fn push_companion_render_state(&self, now_secs: f64) {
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

fn surface_norm_rect(surface: &lumap_core::project::Surface) -> Option<[f32; 4]> {
    norm_outline_rect(&surface.warp.points())
}

fn clean_f32(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

use super::companion_view::speak_text_async;
