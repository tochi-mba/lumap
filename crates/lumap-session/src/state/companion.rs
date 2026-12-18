//! Runtime engine for the standardized AI Companion (`lumap.companion.v1`).
//!
//! Manages spatial legibility (`SafeMap` from scan focus blur + cast-shadow attenuation + mapped
//! surfaces + user dead zones), smooth movement, camera person tracking, speech bubbles with
//! optional OS text-to-speech, and Drop-in SDK export.

use super::companion_runtime::{clean_f32, surface_norm_rect};
use super::Editor;
use lumap_core::companion::{
    CompanionCard, CompanionCommand, CompanionConfig, CompanionEvent, CompanionEventKind,
    CompanionMood, CompanionTurn, DeadZone, DeadZoneReason, PlacementResult, SafeMap, SafeSpot,
    SpeechBubble, SurfaceShape, TurnEffects, TurnState, COMPANION_BUBBLE_SOURCE_ID,
    COMPANION_SOURCE_ID, PROTOCOL_VERSION,
};
use lumap_core::params::ParamValue;
use lumap_sources::companion::{
    adaptive_font_size_for_bubble, page_durations, speech_pages_for, CompanionBubbleSource,
    CompanionFrameSource, CompanionRenderState,
};
use lumap_sources::voice::{VoicePlayer, VoiceTick};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_COMPANION_EVENTS: usize = 64;
const MAX_PRESENCE_EVENTS: usize = 32;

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
    pub(super) pages: Vec<String>,
    pub(super) page_durations: Vec<f64>,
    /// Clock-driven turn state machine (`Heard`, `Thinking`, `Doing`, `Speaking`, `AskedYou`).
    pub turn: TurnState,
    /// Latest effects evaluated from [`Self::turn`].
    pub turn_effects: TurnEffects,
    /// Latest monotonic clock seen by `tick_companion`, used when external triggers start a turn.
    pub turn_clock: f64,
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
    /// Projector + scan pointer + config/surface layout hash to invalidate `safe_map` only when needed.
    pub(super) map_stamp: Option<(String, usize, u64)>,
    /// Last exported SDK directory.
    pub last_sdk_export: Option<PathBuf>,
    /// Last time the remote `view.png` buffer was rendered.
    pub last_view_png_at: Option<Instant>,
    /// Latest encoded PNG bytes for `GET /api/companion/view.png`.
    pub cached_remote_view_png: Option<Vec<u8>>,
    /// Rolling buffer of non-presence companion events for `GET /api/companion/events`.
    pub events: VecDeque<CompanionEvent>,
    /// Separate rolling buffer for presence enter/leave events so flickering readings never evict messages.
    pub presence_events: VecDeque<CompanionEvent>,
    /// Next monotonic sequence number assigned to emitted companion events.
    pub next_event_seq: u64,
    /// Debounced person-in-room state after 1 s enter / 4 s leave settling.
    pub person_settled: bool,
    /// Pending transition `(target_seen, since_secs)` while settling.
    pub person_pending_since: Option<(bool, f64)>,
    /// Latest normalised `[x, y]` person position seen by the camera.
    pub last_person_pos: Option<[f32; 2]>,
    /// True immediately while a person or shadow stands in front of the companion's face.
    pub face_dimmed: bool,
    /// Face light multiplier (`f32::to_bits`, `1.0` normal, `0.15` dimmed).
    pub face_light: Arc<std::sync::atomic::AtomicU32>,
    /// Sharp, clear-headroom scanned ledge perches for the active projector.
    pub perches: Vec<lumap_core::companion::perch::LedgePerch>,
    /// Ledges struck out after the owner dragged the companion off them.
    pub rejected_perches: Vec<lumap_core::companion::perch::LedgePerch>,
    /// Ledge perch the companion is currently resting on, if any.
    pub active_perch: Option<lumap_core::companion::perch::LedgePerch>,
    /// Intermediate hop waypoints to clear picture frames / jump between ledges.
    pub hop_waypoints: VecDeque<[f32; 2]>,
    /// Active 2 s pointing ray from the companion's hand to a target on the wall.
    pub pointing_ray: Arc<Mutex<Option<super::ambient_presence::PointingRay>>>,
    /// Currently active zone names for spatial memory pin wake/dimming.
    pub active_pin_zones: Vec<String>,
    /// Last explicit unix timestamp passed to `tick_memory_pins`, if any.
    pub last_pin_tick_unix: Option<u64>,
    /// Pin timer ids whose due notification has already been emitted.
    pub notified_pin_timers: std::collections::HashSet<String>,
    /// Live render state handles for active spatial memory pins keyed by pin id.
    pub pin_shared:
        std::collections::HashMap<String, Arc<Mutex<lumap_sources::widget::MemoryPinRender>>>,
    /// Timestamp of last user/API/camera activity for `idle_sleep_seconds`.
    pub last_activity_at: Option<Instant>,
    /// True while a background worker thread is rendering/encoding `/api/companion/view.png`.
    pub(super) view_worker_busy: Arc<std::sync::atomic::AtomicBool>,
    /// Cached `/api/companion/zones` JSON value, invalidated when safe-map or config changes.
    pub(super) zones_json_cache: Option<Value>,
    /// Cached `/api/companion/events` JSON value keyed by `next_event_seq`.
    events_json_cache: Option<(u64, Value)>,
    /// The *Tell the companion* box: its draft, who answers, what waits for the Co-Pilot.
    pub tell: super::companion_tell::CompanionTell,
    /// Single safe speech player + 20 ms mouth-openness follower.
    pub voice: VoicePlayer,
    /// Latest per-frame voice state (mouth openness, playback progress, completion).
    pub voice_tick: VoiceTick,
}

impl Default for CompanionRuntime {
    fn default() -> Self {
        let voice = if cfg!(test) {
            VoicePlayer::disabled()
        } else {
            VoicePlayer::system(
                std::env::temp_dir().join(format!("lumap-companion-voice-{}", std::process::id())),
            )
        };
        Self {
            position: [0.5, 0.45],
            target: [0.5, 0.45],
            screen_size: [0.24, 0.24],
            mood: CompanionMood::Neutral,
            speech: None,
            pages: Vec::new(),
            page_durations: Vec::new(),
            turn: TurnState::default(),
            turn_effects: TurnState::default().tick(0.0),
            turn_clock: 0.0,
            card: None,
            last_placement: PlacementResult::default(),
            safe_map: None,
            safe_spots: Vec::new(),
            camera_person: None,
            manual_override_until: None,
            last_tick: None,
            shared: Arc::new(Mutex::new(CompanionRenderState::default())),
            bound: false,
            map_stamp: None,
            last_sdk_export: None,
            last_view_png_at: None,
            cached_remote_view_png: None,
            events: VecDeque::new(),
            presence_events: VecDeque::new(),
            next_event_seq: 1,
            person_settled: false,
            person_pending_since: None,
            last_person_pos: None,
            face_dimmed: false,
            face_light: Arc::new(std::sync::atomic::AtomicU32::new(1.0_f32.to_bits())),
            perches: Vec::new(),
            rejected_perches: Vec::new(),
            active_perch: None,
            hop_waypoints: VecDeque::new(),
            pointing_ray: Arc::new(Mutex::new(None)),
            active_pin_zones: Vec::new(),
            last_pin_tick_unix: None,
            notified_pin_timers: std::collections::HashSet::new(),
            pin_shared: std::collections::HashMap::new(),
            last_activity_at: None,
            view_worker_busy: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            zones_json_cache: None,
            events_json_cache: None,
            tell: super::companion_tell::CompanionTell::default(),
            voice,
            voice_tick: VoiceTick::default(),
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

    /// Registers [`COMPANION_SOURCE_ID`] and [`COMPANION_BUBBLE_SOURCE_ID`] when enabled.
    pub fn sync_companion_source(&mut self) {
        if !self.project.companion.enabled {
            self.companion.bound = false;
            self.sources.remove(COMPANION_SOURCE_ID);
            self.sources.remove(COMPANION_BUBBLE_SOURCE_ID);
            return;
        }
        if !self.companion.bound
            || !self.sources.contains(COMPANION_SOURCE_ID)
            || !self.sources.contains(COMPANION_BUBBLE_SOURCE_ID)
        {
            self.sources.insert(
                COMPANION_SOURCE_ID.into(),
                Box::new(super::ambient_presence::CompanionFaceOverlaySource::new(
                    CompanionFrameSource::new(Arc::clone(&self.companion.shared)),
                    Arc::clone(&self.companion.face_light),
                    Arc::clone(&self.companion.pointing_ray),
                )),
            );
            self.sources.insert(
                COMPANION_BUBBLE_SOURCE_ID.into(),
                Box::new(super::ambient_presence::CompanionBubbleOverlaySource::new(
                    CompanionBubbleSource::new(Arc::clone(&self.companion.shared)),
                    Arc::clone(&self.companion.pointing_ray),
                )),
            );
            self.companion.bound = true;
        }
    }

    /// Computes where the separate wide speech bubble sits on `output`, falling back to a larger
    /// mapped surface when the face stands on a narrow surface, or `None` when speech-only is safer.
    #[must_use]
    pub fn companion_bubble_rect(&self, output: &str) -> Option<[f32; 4]> {
        if self.companion.speech.is_none()
            && !self.companion.turn_effects.show_dots
            && self.companion.turn_effects.bubble_text.is_none()
            && self.companion.tell.waiting.is_none()
        {
            if let Some(ray) = self.active_pointing_ray(self.companion.turn_clock) {
                if ray.projector == output {
                    return Some(ray.bounding_rect());
                }
            }
        }
        let out = self.project.output(output);
        let w = out.map_or(1920.0, |o| o.width.max(1) as f32);
        let h = out.map_or(1080.0, |o| o.height.max(1) as f32);
        let bw = (self.companion.screen_size[0] * 1.9).clamp(0.44, 0.84);
        let bh = (bw * (w / h) * (280.0 / 960.0)).clamp(0.11, 0.30);

        let surfaces = self.companion_surface_rects(output);
        if self.project.companion.stay_on_mapped_surfaces && !surfaces.is_empty() {
            let cur_rect = self
                .companion
                .last_placement
                .surface
                .as_deref()
                .and_then(|sid| surfaces.iter().find(|(id, _)| id == sid))
                .map(|(_, r)| *r);
            if cur_rect.is_some_and(|r| r[2] < 0.30 || r[3] < 0.12) {
                let [px, py] = self.companion.position;
                let stats = self
                    .companion
                    .safe_map
                    .as_ref()
                    .map(|m| m.surface_stats(&self.project.companion, &surfaces));
                let fallback = surfaces
                    .iter()
                    .filter(|(sid, r)| {
                        r[2] >= 0.32
                            && r[3] >= 0.12
                            && stats.as_ref().is_none_or(|st| {
                                st.iter()
                                    .find(|s| &s.surface == sid)
                                    .is_some_and(|s| s.allowed && s.clear_cells > 0)
                            })
                    })
                    .min_by(|(_, a), (_, b)| {
                        let da = (a[0] + a[2] * 0.5 - px).hypot(a[1] + a[3] * 0.5 - py);
                        let db = (b[0] + b[2] * 0.5 - px).hypot(b[1] + b[3] * 0.5 - py);
                        da.total_cmp(&db)
                    });
                if let Some((_, rect)) = fallback {
                    let rw = bw.min((rect[2] - 0.02).max(0.28));
                    let rh = bh.min((rect[3] - 0.02).max(0.10));
                    let rx = rect[0] + (rect[2] - rw) * 0.5;
                    let ry = rect[1] + (rect[3] - rh) * 0.5;
                    return Some([rx.clamp(0.02, 0.98 - rw), ry.clamp(0.02, 0.98 - rh), rw, rh]);
                }
                return None;
            }
        }

        let [cx, cy] = self.companion.position;
        let fh = self.companion.screen_size[1];
        let bx = (cx - bw * 0.5).clamp(0.03, (0.97 - bw).max(0.03));
        let above = cy - fh * 0.5 - bh - 0.02;
        let by = if above >= 0.02 {
            above
        } else {
            (cy + fh * 0.5 + 0.02).min(0.98 - bh)
        };
        Some([bx, by.max(0.02), bw, bh])
    }

    /// Speaks a short sentence or streaming fragment aloud when Companion voice is enabled.
    pub fn speak_companion_fragment(&mut self, text: &str) {
        if self.project.companion.enabled
            && self.project.companion.speak_audio
            && !self.project.blackout
            && !self.companion_voice_silenced(self.companion.turn_clock)
        {
            self.companion.voice.say_stream(text);
        }
    }

    /// Speaks a one-shot filler line aloud without overlapping active speech.
    pub(super) fn speak_companion_filler(&mut self, text: &str) {
        if self.project.companion.enabled
            && self.project.companion.speak_audio
            && !self.project.blackout
            && !self.companion_voice_silenced(self.companion.turn_clock)
        {
            self.companion.voice.say(text);
        }
    }

    /// Local scan blur radius (projector pixels) at normalised position `pos`, or `0.0` if unknown.
    #[must_use]
    pub(super) fn companion_blur_at(&self, pos: [f32; 2]) -> f32 {
        self.companion
            .safe_map
            .as_ref()
            .and_then(|m| {
                let idx = ((pos[1].clamp(0.0, 0.9999) * m.height as f32) as usize * m.width
                    + (pos[0].clamp(0.0, 0.9999) * m.width as f32) as usize)
                    .min(m.blur_px.len().saturating_sub(1));
                m.blur_px.get(idx).copied().flatten()
            })
            .unwrap_or(0.0)
    }

    fn scanned_companion_aspect(&self, out_id: &str) -> Option<f32> {
        let scan = self.scans.get(out_id)?;
        let pw = f64::from(scan.corr.proj_w.max(1));
        let ph = f64::from(scan.corr.proj_h.max(1));
        let cx = f64::from(self.companion.position[0]) * pw;
        let cy = f64::from(self.companion.position[1]) * ph;
        let d = (pw.min(ph) * 0.04).max(8.0);
        let a = scan.corr.sample(lumap_core::geom::Vec2::new(cx - d, cy))?;
        let b = scan.corr.sample(lumap_core::geom::Vec2::new(cx + d, cy))?;
        let c = scan.corr.sample(lumap_core::geom::Vec2::new(cx, cy - d))?;
        let e = scan.corr.sample(lumap_core::geom::Vec2::new(cx, cy + d))?;
        let dx = (b - a).length();
        let dy = (e - c).length();
        if dx <= 1e-3 || dy <= 1e-3 {
            return None;
        }
        Some(((dx / dy) as f32).clamp(0.75, 1.35))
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

    /// True outlines (quads and Bezier edges) of the visible mapped surfaces on `out_id`.
    #[must_use]
    pub fn companion_surface_shapes(&self, out_id: &str) -> Vec<SurfaceShape> {
        self.project
            .surfaces_for_output(out_id)
            .into_iter()
            .filter(|s| s.visible)
            .map(super::companion_runtime::surface_shape)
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
        let surfaces = self.companion_surface_shapes(&out_id);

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
        let proj_h = self
            .project
            .output(&out_id)
            .map_or(1080, |o| o.height.max(1));
        let effective_cfg = CompanionConfig {
            max_blur_px: SafeMap::blur_limit_for_output(&self.project.companion, proj_h),
            ..self.project.companion.clone()
        };
        let map = match &optics {
            Some(opt) => SafeMap::build_shapes(
                &effective_cfg,
                &surfaces,
                if self.scans.get(&out_id).is_some_and(|s| s.sharp.width > 0) {
                    Some((opt.blur.width, opt.blur.height, &opt.blur.px))
                } else {
                    None
                },
                Some((opt.blur.width, opt.blur.height, &opt.light)),
                &clutter_rects,
            ),
            None => SafeMap::build_shapes(&effective_cfg, &surfaces, None, None, &clutter_rects),
        };
        let w_req = self.project.companion.screen_size[0].clamp(0.08, 0.65);
        let mut size = [
            w_req,
            self.project.companion.screen_size[1].clamp(0.08, 0.65),
        ];
        if let Some(out) = self.project.output(&out_id) {
            let w = out.width.max(1) as f32;
            let h = out.height.max(1) as f32;
            let mut w_norm = w_req;
            let mut h_norm = w_norm * (w / h);
            if let Some(aspect) = self.scanned_companion_aspect(&out_id) {
                h_norm = (h_norm * aspect).clamp(0.08, 0.72);
            }
            if h_norm > 0.65 {
                w_norm *= 0.65 / h_norm;
                h_norm = 0.65;
            }
            size = [w_norm.clamp(0.08, 0.65), h_norm.clamp(0.08, 0.65)];
        }
        self.companion.screen_size = size;
        self.companion.safe_spots = map.safe_spots(size, 6);
        self.companion.safe_map = Some(map);
        let cfg_hash = self.companion_map_hash(&surfaces);
        self.companion.map_stamp = Some((
            out_id.clone(),
            scan.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize),
            cfg_hash,
        ));
        self.rebuild_companion_perches(&out_id);
        self.companion.zones_json_cache = None;
    }

    pub(super) fn companion_map_hash(&self, surfaces: &[SurfaceShape]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let c = &self.project.companion;
        if let Some(out) = self
            .companion_projector()
            .and_then(|id| self.project.output(&id))
        {
            (out.width, out.height).hash(&mut h);
        }
        for s in surfaces {
            s.id.hash(&mut h);
            for v in s.bounds.iter().chain(s.outline.iter().flatten()) {
                v.to_bits().hash(&mut h);
            }
        }
        for z in &c.dead_zones {
            (z.id.as_str(), z.reason as u8).hash(&mut h);
            for v in z.rect.iter().chain(z.outline.iter().flatten()) {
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
        if !self.project.companion.enabled || !self.project.companion.speak_audio {
            self.companion.voice.stop();
        }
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

    /// Blocks a mapped surface as a user dead zone: its true outline (a tilted quad's corners,
    /// points round a curved surface's edge) inside its bounding rectangle, so the bare wall
    /// round it stays usable.
    pub fn companion_block_surface(&mut self, surface_id: &str, reason: DeadZoneReason) -> bool {
        let Some(surface) = self.project.surface(surface_id) else {
            return false;
        };
        let Some(rect) = surface_norm_rect(surface) else {
            return false;
        };
        let shape = super::companion_runtime::surface_shape(surface);
        let (rect, outline) = if shape.outline.len() >= 3 {
            (shape.bounds, shape.outline)
        } else {
            (rect, Vec::new())
        };
        let label = format!("Block {surface_id}");
        self.companion_settings(|c| {
            let id = c.fresh_dead_zone_id(surface_id);
            c.dead_zones.push(DeadZone {
                id,
                label,
                rect,
                reason,
                outline,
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
        let ev = CompanionEvent {
            seq,
            kind,
            at_s: self.sources.time(),
            message: message.into(),
            position,
            data,
        };
        if matches!(
            kind,
            CompanionEventKind::PersonEntered | CompanionEventKind::PersonLeft
        ) {
            self.companion.presence_events.push_back(ev);
            while self.companion.presence_events.len() > MAX_PRESENCE_EVENTS {
                self.companion.presence_events.pop_front();
            }
        } else {
            self.companion.events.push_back(ev);
            while self.companion.events.len() > MAX_COMPANION_EVENTS {
                self.companion.events.pop_front();
            }
        }
    }

    /// JSON feed returned by `/api/companion/events` and `/lab/companion/events.json`.
    #[must_use]
    pub fn companion_events_json(&self, since: u64) -> Value {
        let mut events: Vec<&CompanionEvent> = self
            .companion
            .events
            .iter()
            .chain(self.companion.presence_events.iter())
            .filter(|e| e.seq > since)
            .collect();
        events.sort_by_key(|e| e.seq);
        json!({
            "protocol": PROTOCOL_VERSION,
            "latest_seq": self.companion.next_event_seq.saturating_sub(1),
            "events": events,
        })
    }

    /// Executes a normalized [`CompanionCommand`]. Returns `true` when valid/applied.
    #[allow(clippy::too_many_lines)]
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
                    self.companion.voice.warm_up();
                } else {
                    self.companion.voice.stop();
                    self.companion.speech = None;
                    self.companion.tell.clear_waiting();
                    self.companion.mood = self.companion.turn.finish();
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
                self.companion.tell.clear_waiting();
                self.companion.turn.set_base_mood(mood);
                self.companion.mood = mood;
                if self.companion.turn.turn == CompanionTurn::Idle {
                    self.companion.turn_effects =
                        self.companion.turn.tick(self.companion.turn_clock);
                }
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
                    let pos = [
                        x.unwrap_or(self.companion.target[0]),
                        y.unwrap_or(self.companion.target[1]),
                    ];
                    self.strike_perch_if_moved_off(pos);
                    pos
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
                self.companion.tell.clear_waiting();
                let trimmed = text.trim().to_string();
                let (proj_w, proj_h) = self
                    .companion_projector()
                    .as_deref()
                    .and_then(|id| self.project.output(id))
                    .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
                let bw = (self.companion.screen_size[0] * 1.9).clamp(0.44, 0.84);
                let blur_px = self.companion_blur_at(self.companion.position);
                let font_sz = adaptive_font_size_for_bubble(
                    proj_w,
                    proj_h,
                    bw,
                    blur_px,
                    self.project.companion.far_away,
                );
                self.companion.pages = speech_pages_for(&trimmed, font_sz);
                self.companion.page_durations = page_durations(&self.companion.pages);
                if trimmed.is_empty() {
                    self.companion.voice.stop();
                    self.companion.speech = None;
                    let restored = if let Some(m) = mood {
                        self.companion.turn.set_base_mood(m);
                        let _ = self.companion.turn.finish();
                        m
                    } else {
                        self.companion.turn.finish()
                    };
                    self.companion.mood = restored;
                } else {
                    let voice = speak.unwrap_or(self.project.companion.speak_audio)
                        && !self.project.blackout
                        && !self.companion_voice_silenced(now_secs);
                    self.companion.speech = Some(SpeechBubble {
                        text: trimmed.clone(),
                        speaking: voice,
                        started_at: now_secs,
                        expires_at: now_secs
                            + duration.unwrap_or_else(|| {
                                self.companion.page_durations.iter().sum::<f64>().max(1.5)
                            }),
                    });
                    match mood {
                        Some(CompanionMood::Alert) => {
                            self.companion
                                .turn
                                .ask_you(trimmed.clone(), now_secs + duration.unwrap_or(30.0));
                            self.companion.mood = CompanionMood::Alert;
                        }
                        Some(m) => {
                            self.companion.turn.start_speaking();
                            self.companion.mood = m;
                        }
                        None => {
                            self.companion.turn.start_speaking();
                            self.companion.mood = CompanionMood::Speaking;
                        }
                    }
                    if voice {
                        self.companion.voice.say(&trimmed);
                    }
                    if self.keep_personal_on_phone() {
                        let speaker = self.project.companion.name.clone();
                        let at_secs = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_secs());
                        self.route_companion_reply_to_phone(&speaker, &trimmed, at_secs);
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
                        outline: Vec::new(),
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
                legibility_known: false,
                surface: None,
            },
        };
        let moved_enough = (self.companion.last_placement.position[0] - res.position[0]).abs()
            > 0.002
            || (self.companion.last_placement.position[1] - res.position[1]).abs() > 0.002
            || !self.companion.last_placement.clamped;
        self.set_companion_hop_target(res.position, instant);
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
}

pub(crate) use super::companion_runtime::norm_outline_rect;
