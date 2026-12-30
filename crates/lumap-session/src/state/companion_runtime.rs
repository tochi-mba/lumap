//! Runtime tick, camera person tracking, speech bubbles, API JSON, and SDK export for AI Companion.

use super::notify::{with_manners, with_manners_mut};
use super::Editor;
use crate::vision::Seen;
use lumap_core::cammap::Gesture;
use lumap_core::companion::manners::TalkPolicy;
use lumap_core::companion::perch::{find_perches, plan_hop_path, LedgeCandidate};
use lumap_core::companion::places::Unclear;
use lumap_core::companion::{
    build_companion_sdk, CompanionEventKind, CompanionMood, CompanionTurn, FollowCameraMode,
    SafeMap, PROTOCOL_VERSION,
};
use lumap_core::geom::Vec2;
use lumap_core::presence::PresenceState;
use lumap_sources::companion::CompanionRenderState;
use lumap_vision::room_features::FeatureKind;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

#[path = "companion_runtime_life.rs"]
mod life;
use life::{life_with, life_with_mut};

/// Settling window before emitting `PersonEntered` (seconds).
pub const ENTER_SETTLE_SECS: f64 = 1.0;
/// Settling window before emitting `PersonLeft` (seconds).
pub const LEAVE_SETTLE_SECS: f64 = 4.0;

impl Editor {
    /// Shared spatial legibility map computed for the companion (reused by step-aside).
    #[must_use]
    pub fn shared_safe_map(&self) -> Option<&SafeMap> {
        self.companion.safe_map.as_ref()
    }

    /// True when speech bubbles are hidden because no mapped surface is wide enough to read comfortably.
    #[must_use]
    pub fn companion_bubble_suppressed(&self) -> bool {
        self.companion
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .suppress_bubble
    }

    /// Says once, on the status line, that the companion's voice no longer reaches the speakers.
    fn say_lost_voice(&mut self) {
        if let Some(why) = self.companion.voice.take_trouble() {
            self.problem(why);
        }
    }

    /// Advances companion animation, camera person tracking, speech expiry, and render sync.
    pub fn tick_companion(&mut self, now_inst: Instant, now_secs: f64, seen: Option<&Seen>) {
        self.companion.turn_clock = now_secs;
        // The camera view never starts on a yes that was not ticked.
        self.only_ticks_turn_on();
        // A withdrawn permission (an undo, the lab, a consent), or the end of the time a person's
        // ask gave the camera's picture, takes the picture down at once.
        self.withdraw_companion_view_unless_allowed(now_inst);
        self.expire_companion_ask(now_secs);
        self.tick_companion_open_hand_hush(now_secs, seen);
        self.tick_memory_pins_from_seen(seen);
        {
            let mut ray = self
                .companion
                .pointing_ray
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if ray.as_ref().is_some_and(|r| now_secs >= r.expires_at) {
                *ray = None;
            }
        }
        self.tick_companion_voice(now_secs);
        if !self.project.companion.enabled {
            self.companion.last_tick = Some(now_inst);
            return;
        }
        if matches!(self.companion.turn.turn, CompanionTurn::Idle)
            && self.companion.mood != CompanionMood::Sleepy
        {
            self.companion.turn.set_base_mood(self.companion.mood);
        }
        self.sync_companion_source();
        let out_id = self.companion_projector();
        let scan = out_id.as_deref().and_then(|id| self.scans.get(id));
        let depth_clutter = seen
            .filter(|s| s.depth.active)
            .map(|s| s.depth.person_clutter_rects())
            .unwrap_or_default();
        let expected_stamp = out_id.as_ref().map(|id| {
            let surfaces = self.companion_surface_shapes(id);
            let cfg_hash = self.companion_map_hash(&surfaces) ^ hash_clutter_rects(&depth_clutter);
            (
                id.clone(),
                scan.as_ref().map_or(0, |s| Arc::as_ptr(s) as usize),
                cfg_hash,
            )
        });
        if self.companion.safe_map.is_none() || self.companion.map_stamp != expected_stamp {
            if depth_clutter.is_empty() {
                self.rebuild_companion_safe_map();
            } else {
                self.rebuild_companion_safe_map_with_depth(&depth_clutter, expected_stamp);
            }
        }

        let hand_or_spot = self.tick_companion_camera(now_inst, now_secs, seen, scan.as_deref());
        life_with_mut(self.session_id, |l| l.hand_pos = hand_or_spot);

        let dt = self
            .companion
            .last_tick
            .map_or(1.0 / 60.0, |prev| {
                now_inst.saturating_duration_since(prev).as_secs_f32()
            })
            .clamp(0.0, 0.1);
        self.companion.last_tick = Some(now_inst);
        let step = (dt * self.project.companion.move_speed.max(0.2) * 4.5).clamp(0.0, 1.0);
        let goal = self
            .companion
            .hop_waypoints
            .front()
            .copied()
            .unwrap_or(self.companion.target);
        for (pos, g) in self.companion.position.iter_mut().zip(goal.iter()) {
            *pos += (*g - *pos) * step;
        }
        if let Some(wp) = self.companion.hop_waypoints.front().copied() {
            if (self.companion.position[0] - wp[0]).hypot(self.companion.position[1] - wp[1])
                < 0.015
            {
                self.companion.hop_waypoints.pop_front();
            }
        }

        let woken_by_speech = self.wake_companion_if_needed(now_secs);
        self.tick_companion_speech_and_idle(now_inst, now_secs, woken_by_speech);
        self.tick_companion_life(now_secs, out_id.as_deref());
        self.push_companion_render_state(now_secs);
    }

    /// Rebuilds candidate shelf/ledge perches for `out_id` and perches on the best one when idle.
    pub(super) fn rebuild_companion_perches(&mut self, out_id: &str) {
        let ledges: Vec<LedgeCandidate> = self
            .room_edges()
            .into_iter()
            .filter(|r| {
                r.projector == out_id
                    && !r.keep_dark
                    && r.sure
                    && matches!(r.kind, Some(FeatureKind::Ledge | FeatureKind::Lip))
            })
            .map(|r| LedgeCandidate {
                label: r.name,
                outline: r.quad.map(|p| [p.x, p.y]).to_vec(),
            })
            .collect();
        let perches = find_perches(
            &ledges,
            self.companion.safe_map.as_ref(),
            self.companion.screen_size,
            &self.companion.rejected_perches,
        );
        self.companion.perches = perches;
        if let Some(best) = self.companion.perches.first().cloned() {
            let still_valid = self
                .companion
                .active_perch
                .as_ref()
                .is_some_and(|cur| self.companion.perches.iter().any(|p| p.same_place(cur)));
            if !still_valid && self.project.companion.follow_camera == FollowCameraMode::Off {
                let stand = best.stand_center(self.companion.screen_size);
                self.companion.active_perch = Some(best);
                self.set_companion_hop_target(stand, false);
            }
        } else {
            self.companion.active_perch = None;
        }
    }

    /// Strikes out the active ledge perch if the owner manually moved the companion off it once.
    pub(super) fn strike_perch_if_moved_off(&mut self, dest: [f32; 2]) {
        let Some(cur) = self.companion.active_perch.take() else {
            return;
        };
        let stand = cur.stand_center(self.companion.screen_size);
        if (dest[0] - stand[0]).hypot(dest[1] - stand[1]) > 0.06 {
            if !self
                .companion
                .rejected_perches
                .iter()
                .any(|r| r.same_place(&cur))
            {
                self.companion.rejected_perches.push(cur);
            }
            if let Some(out_id) = self.companion_projector() {
                self.rebuild_companion_perches(&out_id);
            }
        } else {
            self.companion.active_perch = Some(cur);
        }
    }

    /// Sets destination `[x, y]` using hop waypoints around clutter/picture frames or across ledges.
    pub(super) fn set_companion_hop_target(&mut self, dest: [f32; 2], instant: bool) {
        self.companion.target = dest;
        if instant {
            self.companion.hop_waypoints.clear();
            self.companion.position = dest;
            return;
        }
        let path = plan_hop_path(
            self.companion.position,
            dest,
            &self.companion.perches,
            self.companion.safe_map.as_ref(),
            self.companion.screen_size,
        );
        self.companion.hop_waypoints = path.into_iter().collect();
    }

    fn tick_companion_camera(
        &mut self,
        now_inst: Instant,
        now_secs: f64,
        seen: Option<&Seen>,
        scan: Option<&crate::scan::ScanData>,
    ) -> Option<[f32; 2]> {
        let out_id = self.companion_projector();
        let (hand_pos, shadow_hit, presence_pos, spot_pos) =
            self.sample_person_signals(seen, scan, out_id.as_deref());
        let person_pos = hand_pos.or(shadow_hit.0).or(presence_pos).or(spot_pos);
        let person_seen = person_pos.is_some() || self.presence.seeing_someone;
        self.companion.camera_person = person_pos;
        if let Some(p) = person_pos {
            self.companion.last_person_pos = Some(p);
        }

        let in_front = shadow_hit.1
            || [hand_pos, person_pos].into_iter().flatten().any(|p| {
                (p[0] - self.companion.position[0]).abs() < self.companion.screen_size[0] * 0.48
                    && (p[1] - self.companion.position[1]).abs()
                        < self.companion.screen_size[1] * 0.48
            });
        self.companion.face_dimmed = in_front;
        let light: f32 = if in_front { 0.15 } else { 1.0 };
        self.companion
            .face_light
            .store(light.to_bits(), Ordering::Relaxed);

        self.settle_companion_presence(now_inst, now_secs, person_seen);

        let manual_active = self
            .companion
            .manual_override_until
            .is_some_and(|t| now_inst < t);
        if !manual_active {
            if let Some([ux, uy]) = person_pos {
                match self.project.companion.follow_camera {
                    FollowCameraMode::Off => {}
                    // Beside, never on: retired TowardUser resolves identically to BesideUser.
                    FollowCameraMode::TowardUser | FollowCameraMode::BesideUser => {
                        let gap = (self.companion.screen_size[0] * 0.5 + 0.14).max(0.22);
                        if let Some(map) = &self.companion.safe_map {
                            let right =
                                map.resolve([(ux + gap).min(0.95), uy], self.companion.screen_size);
                            let left =
                                map.resolve([(ux - gap).max(0.05), uy], self.companion.screen_size);
                            let rd = (right.position[0] - ux).hypot(right.position[1] - uy);
                            let ld = (left.position[0] - ux).hypot(left.position[1] - uy);
                            let pick = if rd >= gap * 0.65
                                && (right.legibility >= left.legibility || ld < gap * 0.65)
                            {
                                right
                            } else {
                                left
                            };
                            self.set_companion_hop_target(pick.position, false);
                            self.companion.last_placement = pick;
                        }
                    }
                }
            }
        }
        hand_pos.or(spot_pos)
    }

    #[allow(clippy::type_complexity)]
    fn sample_person_signals(
        &self,
        seen: Option<&Seen>,
        scan: Option<&crate::scan::ScanData>,
        out_id: Option<&str>,
    ) -> (
        Option<[f32; 2]>,
        (Option<[f32; 2]>, bool),
        Option<[f32; 2]>,
        Option<[f32; 2]>,
    ) {
        let (mut hand_pos, mut shadow_hit, mut presence_pos, mut spot_pos) =
            (None, (None, false), None, None);
        if let (Some(seen), Some(scan)) = (seen, scan) {
            if let Some(eye) = scan.eye(&seen.camera) {
                let to_norm = |pt: Vec2| {
                    eye.see(pt, seen.size)
                        .filter(|n| (0.0..=1.0).contains(&n.x) && (0.0..=1.0).contains(&n.y))
                        .map(|n| [n.x as f32, n.y as f32])
                };
                hand_pos = lumap_vision::pointer::main_hand(&seen.hands)
                    .map(lumap_vision::gestures::pinch_point)
                    .and_then(to_norm);
                if let Some(shadow) = out_id.and_then(|id| seen.shadows.get(id)) {
                    shadow_hit = analyze_shadow_mask(
                        shadow,
                        &eye,
                        seen.size,
                        self.companion.position,
                        self.companion.screen_size,
                    );
                }
                if self.presence.seeing_someone {
                    if let Some([ax, ay]) = self.presence.motion_at {
                        presence_pos = to_norm(Vec2::new(
                            ax * f64::from(seen.size.0.max(1)),
                            ay * f64::from(seen.size.1.max(1)),
                        ));
                    }
                }
                spot_pos = seen.spot.and_then(|(at, _)| to_norm(at));
            }
        }
        if presence_pos.is_none() && self.presence.seeing_someone {
            presence_pos = self
                .presence
                .motion_at
                .map(|[x, y]| [(x as f32).clamp(0.0, 1.0), (y as f32).clamp(0.0, 1.0)]);
        }
        // When the primary camera misses a hand or person, keep following the fused multi-camera
        // world so covering one camera does not drop companion tracking.
        let wall_shape = scan.map_or(9.0 / 16.0, |s| {
            f64::from(s.corr.proj_h) / f64::from(s.corr.proj_w.max(1))
        });
        let wall_w = crate::vision::clock::room::PICTURE_WIDTH_M;
        let wall_h = (wall_w * wall_shape).max(1e-6);
        let to_wall_norm = |p: Vec2| {
            [
                (p.x / wall_w).clamp(0.0, 1.0) as f32,
                (p.y / wall_h).clamp(0.0, 1.0) as f32,
            ]
        };
        if hand_pos.is_none() {
            hand_pos = self
                .hands()
                .iter()
                .find(|h| !h.count_only)
                .map(|h| to_wall_norm(h.drawn));
        }
        if presence_pos.is_none() {
            presence_pos = self
                .people()
                .iter()
                .find(|p| !p.count_only)
                .map(|p| to_wall_norm(p.drawn));
        }
        (hand_pos, shadow_hit, presence_pos, spot_pos)
    }

    fn settle_companion_presence(&mut self, now_inst: Instant, now_secs: f64, person_seen: bool) {
        if person_seen && self.project.companion.follow_camera != FollowCameraMode::Off {
            self.companion.last_activity_at = Some(now_inst);
        }
        if person_seen == self.companion.person_settled {
            self.companion.person_pending_since = None;
            return;
        }
        let required = if person_seen {
            ENTER_SETTLE_SECS
        } else {
            LEAVE_SETTLE_SECS
        };
        match self.companion.person_pending_since {
            Some((pending, since)) if pending == person_seen => {
                if (now_secs - since).max(0.0) >= required {
                    self.companion.person_settled = person_seen;
                    self.companion.person_pending_since = None;
                    if person_seen {
                        self.companion.last_activity_at = Some(now_inst);
                        let pos = self
                            .companion
                            .camera_person
                            .or(self.companion.last_person_pos);
                        self.push_companion_event(
                            CompanionEventKind::PersonEntered,
                            "Room tracking settled on a person in the room",
                            pos,
                            None,
                        );
                    } else {
                        self.push_companion_event(
                            CompanionEventKind::PersonLeft,
                            "Room tracking settled: nobody in the room",
                            None,
                            None,
                        );
                    }
                }
            }
            _ => self.companion.person_pending_since = Some((person_seen, now_secs)),
        }
    }

    fn tick_companion_speech_and_idle(
        &mut self,
        now_inst: Instant,
        now_secs: f64,
        spoken_to: bool,
    ) {
        let vt = self.companion.voice_tick;
        if let Some(mut sp) = self.companion.speech.take() {
            if vt.speaking && !sp.speaking {
                sp.speaking = true;
            }
            let is_asked = matches!(self.companion.turn.turn, CompanionTurn::AskedYou { .. });
            let voice_active = sp.speaking && vt.speaking;
            let voice_ended = sp.speaking && vt.finished;
            if is_asked {
                if voice_ended {
                    sp.speaking = false;
                }
                if now_secs <= sp.expires_at {
                    self.companion.speech = Some(sp);
                    self.companion.last_activity_at = Some(now_inst);
                }
            } else if !voice_active && (voice_ended || now_secs > sp.expires_at) {
                let text = sp.text;
                self.companion.mood = self.companion.turn.finish();
                self.push_companion_event(
                    CompanionEventKind::SpeechFinished,
                    "Companion finished speaking",
                    Some(self.companion.position),
                    Some(json!({ "text": text })),
                );
                self.companion.last_activity_at = Some(now_inst);
                life_with_mut(self.session_id, |l| {
                    l.last_activity_seen = self.companion.last_activity_at;
                    l.last_activity_secs = now_secs;
                });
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
            if self.companion.speech.is_none() && !self.companion_voice_silenced(now_secs) {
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
            || (!matches!(self.companion.turn.turn, CompanionTurn::Idle)
                && self.companion.speech.is_none())
        {
            self.companion.mood = fx.mood;
        }
        self.companion.turn_effects = fx;
        self.tick_companion_idle_sleep(now_inst, now_secs, spoken_to);
    }

    fn tick_companion_voice(&mut self, now_secs: f64) {
        if (self.project.blackout
            || !self.project.companion.enabled
            || !self.project.companion.speak_audio
            || self.companion_voice_silenced(now_secs))
            && self.companion.voice.is_speaking()
        {
            self.companion.voice.stop();
        }
        let voice_hidden = !self.project.companion.enabled
            || self.project.companion.hidden_until_called
            || with_manners(
                self.session_id,
                lumap_core::companion::manners::CompanionManners::is_hidden,
            );
        let voice_out = self.companion_projector();
        let voice_x =
            self.room_x_for_output_x(voice_out.as_deref(), f64::from(self.companion.position[0]));
        let (v_place, v_lp) = lumap_sources::voice::companion_voice_place(
            voice_x,
            0.0,
            voice_hidden,
            self.project.companion.spatial_voice,
        );
        self.companion.voice.set_place(v_place, v_lp);
        self.companion.voice_tick = self.companion.voice.tick();
        self.say_lost_voice();
        let duck = self.companion.voice.ducking();
        self.jukebox.set_voice_duck(duck);
        self.ambient_sound.set_voice_duck(duck);
    }

    fn tick_companion_idle_sleep(&mut self, now_inst: Instant, now_secs: f64, spoken_to: bool) {
        if !spoken_to
            && self.companion.speech.is_none()
            && matches!(self.companion.turn.turn, CompanionTurn::Idle)
            && self.companion.mood != CompanionMood::Sleepy
        {
            let person_seen =
                self.companion.camera_person.is_some() || self.presence.seeing_someone;
            let room_sleep = (self.project.ambient.presence.enabled
                && matches!(
                    self.presence_look().state,
                    PresenceState::Resting | PresenceState::Dark
                )
                && !person_seen)
                || self.night_status().asleep;
            let idle_sleep = self.project.companion.idle_sleep_seconds;
            let idle_due = idle_sleep > 0.0 && !person_seen && {
                let last = *self.companion.last_activity_at.get_or_insert(now_inst);
                let inst_el = now_inst.saturating_duration_since(last).as_secs_f32();
                let sec_el = life_with(self.session_id, |l| {
                    (now_secs - l.last_activity_secs).max(0.0) as f32
                });
                inst_el.max(sec_el) >= idle_sleep
            };
            if room_sleep || idle_due {
                self.companion.mood = CompanionMood::Sleepy;
                life_with_mut(self.session_id, |l| l.auto_asleep = true);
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
        let cfg = &self.project.companion;
        let fx = &self.companion.turn_effects;
        let life_look = self.life_render_look();
        let (active_page, page_index, page_count) = self.companion_active_bubble(now_secs);
        let (proj_size, blur_px, separate_bubble, suppress_bubble) = self.companion_bubble_layout();
        let mut accent = cfg.accent;
        if self.companion.face_dimmed {
            accent[0] *= 0.25;
            accent[1] *= 0.25;
            accent[2] *= 0.25;
        }
        let (hushed, hidden, nodding) = with_manners(self.session_id, |m| {
            (
                m.is_hushed(now_secs),
                m.is_hidden() || self.project.companion.hidden_until_called,
                m.is_nodding(now_secs),
            )
        });
        let keep_private = self.keep_personal_on_phone();
        let focus_active = self.is_focus_active();
        let wall_speech = if keep_private {
            if focus_active {
                None
            } else if active_page.is_some() || self.companion.card.is_some() {
                self.wall_private_badge()
                    .or_else(|| Some("1 private note on phone".into()))
            } else {
                self.wall_private_badge()
            }
        } else {
            (!hidden).then_some(active_page).flatten()
        };
        let silenced = hushed || hidden || keep_private || self.focus_should_mute_voice();
        let next = CompanionRenderState {
            name: cfg.name.clone(),
            avatar_path: cfg.avatar_path.clone(),
            avatar_rig: cfg.avatar_rig.clone(),
            style: cfg.avatar_style,
            accent,
            mood: self.companion.mood,
            speech: wall_speech.clone(),
            speaking: !silenced
                && self
                    .companion
                    .speech
                    .as_ref()
                    .is_some_and(|s| s.speaking && now_secs <= s.expires_at),
            card: (!hidden && !keep_private)
                .then(|| self.companion.card.clone())
                .flatten(),
            look_dir: life_look.look_dir,
            legibility: self.companion.last_placement.legibility,
            adaptive_text_scale: cfg.adaptive_text_scale,
            nod: fx.nod || nodding,
            eyes_up_away: fx.eyes_up_away,
            thinking_dots: !hidden
                && !keep_private
                && fx.show_dots
                && self.companion.speech.is_none()
                && fx.bubble_text.is_none(),
            proj_size,
            blur_px,
            far_away: cfg.far_away,
            page_index,
            page_count,
            bubble_width: (self.companion.screen_size[0] * 1.9).clamp(0.44, 0.84),
            separate_bubble,
            suppress_bubble: suppress_bubble || hidden || (keep_private && wall_speech.is_none()),
            mouth_open: (!silenced)
                .then_some(self.companion.voice_tick.mouth_open)
                .flatten(),
            motion_offset: life_look.motion_offset,
            warmth: life_look.warmth,
            blink: Some(life_look.blinking),
            beat_nod: life_look.beat_nod,
            posture: life_look.posture,
            calm: life_look.calm,
            film_playing: life_look.film_playing,
        };
        let mut guard = self
            .companion
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *guard != next {
            *guard = next;
        }
    }

    fn companion_bubble_layout(&self) -> ((u32, u32), f32, bool, bool) {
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
            && self.project.companion.stay_on_mapped_surfaces
            && out_id
                .as_deref()
                .is_some_and(|id| !self.companion_surface_rects(id).is_empty());
        (proj_size, blur_px, separate_bubble, suppress_bubble)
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
            "manners": with_manners(self.session_id, |m| json!({
                "talk_policy": m.talk_policy.slug(),
                "hushed": m.is_hushed(self.companion.turn_clock),
                "quiet_until": m.quiet_until_label(self.companion.turn_clock),
                "hidden": m.is_hidden() || self.project.companion.hidden_until_called,
                "focus_active": self.is_focus_active(),
            })),
            "turns": self.companion.tell.recent_turns(4),
            "question": self.bus.companion_ask.as_ref().map(|ask| json!({
                "id": ask.id,
                "text": ask.asks(),
            })),
            "listener_line": self.companion_listener_line(),
            "quiet": self.companion.tell.is_quiet(),
            "ambient_showing": self.ambient.showing(),
            "active_undo_count": self.companion.tell.active_undo_count(),
            "spatial_voice": cfg.spatial_voice,
            "keep_personal_on_phone": self.keep_personal_on_phone(),
            "private_badge": self.wall_private_badge(),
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

    pub(super) fn companion_voice_silenced(&self, now_secs: f64) -> bool {
        self.focus_should_mute_voice()
            || self.is_silent(lumap_core::quiet::RoomKind::Voice)
            || self.companion.tell.is_quiet()
            || self.companion.tell.focus_mode
            || self.project.companion.hidden_until_called
            || with_manners(self.session_id, |m| {
                m.is_hushed(now_secs) || m.is_hidden() || m.talk_policy == TalkPolicy::NeverSpeaks
            })
    }

    fn tick_companion_open_hand_hush(&mut self, now_secs: f64, seen: Option<&Seen>) {
        let open_palm = seen.is_some_and(|s| {
            s.gestures
                .iter()
                .any(|g| g.gesture == Gesture::OpenPalm && g.value >= 0.5)
        });
        let local_secs = self.local_secs_since_midnight();
        let triggered = with_manners_mut(self.session_id, |m| {
            m.update_open_hand(open_palm, now_secs, local_secs)
        });
        if triggered {
            self.silence_companion_now(now_secs);
        }
    }

    pub(super) fn silence_companion_now(&mut self, now_secs: f64) {
        self.companion.voice.stop();
        self.companion.speech = None;
        self.companion.tell.waiting = None;
        self.companion.tell.stop_requested = true;
        self.companion.mood = self.companion.turn.finish();
        self.companion.turn_effects = self.companion.turn.tick(now_secs);
        self.companion.turn_effects.nod = true;
        self.push_companion_render_state(now_secs);
        self.remote_dirty = true;
    }
}

#[path = "companion_runtime_kit.rs"]
mod kit;

pub use kit::mcp_kit_files;
pub(super) use kit::{analyze_shadow_mask, clean_f32, surface_norm_rect};
pub(crate) use kit::{norm_outline_rect, surface_shape};

#[path = "companion_runtime_inbox.rs"]
mod inbox;

pub(in crate::state) fn drop_session(session_id: u64) {
    life::drop_session(session_id);
    inbox::drop_session(session_id);
}
pub use inbox::{PhonePrivateKind, ReplyNote};

impl Editor {
    /// Unified room-ask entry point for natural phrases (`"keep away from the light switch"`,
    /// `"point at the shelf"`, `"pin grab keys on the door"`).
    pub fn companion_ask_room(&mut self, phrase: &str) -> Result<String, Unclear> {
        let lower = phrase.trim().to_ascii_lowercase();
        let avoid = [
            "keep away",
            "stay away",
            "keep clear",
            "don't cover",
            "dont cover",
            "do not cover",
            "keep off",
            "stay off",
        ];
        if avoid.iter().any(|p| lower.contains(p)) || lower.starts_with("avoid ") {
            let dz = self.companion_avoid_pin(phrase, None)?;
            return Ok(format!("Added dead zone: {}", dz.label));
        }
        if lower.starts_with("point ") || lower.starts_with("which one") {
            let ray = self.point_companion_at(phrase)?;
            return Ok(format!("Pointing at {}", ray.target_label));
        }
        if lower.starts_with("pin ") || lower.starts_with("remember ") {
            let placed = self.add_memory_pin_from_ask(phrase)?;
            return Ok(format!("Pinned \"{}\"", placed.pin.text));
        }
        Err(Unclear::plain(
            "Ask me to keep away from a pin, point at a place, or pin a note onto a surface.",
        ))
    }

    fn rebuild_companion_safe_map_with_depth(
        &mut self,
        depth_clutter: &[[f32; 4]],
        stamp: Option<(String, usize, u64)>,
    ) {
        let Some(out_id) = self.companion_projector() else {
            self.companion.safe_map = None;
            self.companion.safe_spots.clear();
            return;
        };
        let surfaces = self.companion_surface_shapes(&out_id);
        let scan = self.scans.get(&out_id);
        let optics = scan.as_ref().map(|s| s.room_optics());
        let mut clutter_rects: Vec<[f32; 4]> = scan
            .as_ref()
            .map(|s| {
                s.features
                    .iter()
                    .filter(|f| f.keep_dark)
                    .filter_map(|f| norm_outline_rect(&f.outline))
                    .collect()
            })
            .unwrap_or_default();
        clutter_rects.extend_from_slice(depth_clutter);
        let proj_h = self
            .project
            .output(&out_id)
            .map_or(1080, |o| o.height.max(1));
        let effective_cfg = lumap_core::companion::CompanionConfig {
            max_blur_px: SafeMap::blur_limit_for_output(&self.project.companion, proj_h),
            ..self.project.companion.clone()
        };
        let blur = optics.as_ref().and_then(|opt| {
            scan.as_ref().is_some_and(|s| s.sharp.width > 0).then_some((
                opt.blur.width,
                opt.blur.height,
                opt.blur.px.as_slice(),
            ))
        });
        let light = optics
            .as_ref()
            .map(|opt| (opt.blur.width, opt.blur.height, opt.light.as_slice()));
        let map = SafeMap::build_shapes(&effective_cfg, &surfaces, blur, light, &clutter_rects);
        let size = self.companion.screen_size;
        self.companion.safe_spots = map.safe_spots(size, 6);
        self.companion.safe_map = Some(map);
        self.companion.map_stamp = stamp;
        self.rebuild_companion_perches(&out_id);
        self.companion.zones_json_cache = None;
    }
}

fn hash_clutter_rects(rects: &[[f32; 4]]) -> u64 {
    use std::hash::{Hash, Hasher};
    if rects.is_empty() {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    rects.len().hash(&mut h);
    for r in rects {
        for v in r {
            v.to_bits().hash(&mut h);
        }
    }
    h.finish()
}
