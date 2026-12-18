//! Session runtime, haptic cues, undoable drop commits, and preview state for room grab-and-snap.

use super::Editor;
use lumap_core::haptics::RumblePulse;
use lumap_core::spatial_grab::{
    GrabConfig, GrabEvent, GrabFrameInput, GrabInputMode, GrabPhase, GrabRuntime, GrabTarget,
    GrabTargetEntry, PadGrabInput, SnapCandidate,
};
use lumap_sources::live_input::gamepad::{apply_deadzone, GamepadButtons, GamepadState};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const STICK_HOP_THRESHOLD: f32 = 0.55;
const STICK_RELEASE_THRESHOLD: f32 = 0.25;
const STICK_REPEAT_SECS: f64 = 0.26;
const MAX_STORED_EVENTS: usize = 16;

/// Subtle controller vibration cue triggered by magnetic snap transitions and drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrabHapticCue {
    /// Subtle light tick when magnetic snap locks onto a different wall.
    LightTick,
    /// Soft thud when dropping an item onto a wall.
    SoftDropThud,
}

impl GrabHapticCue {
    const fn pulse(self) -> RumblePulse {
        match self {
            Self::LightTick => RumblePulse {
                left: 0.18,
                right: 0.42,
                duration_ms: 45,
                rate_hz: 0.0,
            },
            Self::SoftDropThud => RumblePulse {
                left: 0.45,
                right: 0.25,
                duration_ms: 85,
                rate_hz: 0.0,
            },
        }
    }
}

/// Calm wall-highlight & pointer preview state exposed for renderers and the phone remote.
#[derive(Debug, Clone, PartialEq)]
pub struct GrabPreview {
    /// Active item (`None` only when no label exists; always `Some` while acquiring/holding).
    pub target: Option<GrabTarget>,
    /// Human-friendly name of the item being acquired or moved.
    pub target_label: String,
    /// Surface id where the item started before this grab.
    pub origin_surface: String,
    /// Currently snapped destination surface (`None` when pointing off all walls).
    pub snapped_surface: Option<String>,
    /// True during hand-pinch dwell before the grab locks.
    pub acquiring: bool,
    /// Dwell progress (`0.0..=1.0`) while acquiring.
    pub acquire_fraction: f64,
    /// Normalised room pointer `[x, y]`, if driven by hand or gyro pointer.
    pub pointer: Option<[f64; 2]>,
    /// Input modality driving this grab.
    pub mode: Option<GrabInputMode>,
}

/// Live grab-and-snap status snapshot for UI pills and the phone remote.
#[derive(Debug, Clone, PartialEq)]
pub struct GrabSummary {
    /// Whether **"Grab & move in the room"** is enabled.
    pub enabled: bool,
    /// True when auto-paused because a live Cue show or wall game has the room.
    pub paused_for_show: bool,
    /// Plain-English status pill text (`Grab: Idle`, `Grab: Waiting on <wall>`, etc.).
    pub pill_text: String,
    /// Active state-machine phase.
    pub phase: GrabPhase,
    /// Human-friendly name of the item currently being acquired or held.
    pub target_label: Option<String>,
    /// Currently snapped destination wall, if any.
    pub snapped_surface: Option<String>,
    /// Number of mapped walls in the project.
    pub surface_count: usize,
    /// Number of movable follower slots and ambient pieces in the project.
    pub target_count: usize,
    /// True when at least one gyro-capable controller is connected.
    pub has_gyro_pad: bool,
}

#[derive(Debug, Clone, Default)]
struct PadEdgeTracker {
    prev_buttons: GamepadButtons,
    prev_stick_dir: Option<[i8; 2]>,
    last_stick_hop_s: Option<f64>,
}

impl PadEdgeTracker {
    fn sample(&mut self, state: GamepadState, deadzone_pct: u8, now: f64) -> PadGrabInput {
        if !state.connected {
            self.prev_buttons = GamepadButtons::default();
            self.prev_stick_dir = None;
            self.last_stick_hop_s = None;
            return PadGrabInput::default();
        }
        let b = state.buttons;
        let rising = |mask: u16| b.has(mask) && !self.prev_buttons.has(mask);
        let prev_item = rising(GamepadButtons::L1);
        let next_item = rising(GamepadButtons::R1);
        let confirm_drop = rising(GamepadButtons::SOUTH);
        let cancel = rising(GamepadButtons::EAST);

        let mut hop_dir = if rising(GamepadButtons::DPAD_LEFT) {
            Some([-1.0, 0.0])
        } else if rising(GamepadButtons::DPAD_RIGHT) {
            Some([1.0, 0.0])
        } else if rising(GamepadButtons::DPAD_UP) {
            Some([0.0, -1.0])
        } else if rising(GamepadButtons::DPAD_DOWN) {
            Some([0.0, 1.0])
        } else {
            None
        };
        self.prev_buttons = b;

        if hop_dir.is_none() {
            hop_dir = self.sample_stick(state, deadzone_pct, now);
        }

        PadGrabInput {
            prev_item,
            next_item,
            hop_dir,
            confirm_drop,
            cancel,
        }
    }

    fn sample_stick(
        &mut self,
        state: GamepadState,
        deadzone_pct: u8,
        now: f64,
    ) -> Option<[f64; 2]> {
        let dz = f32::from(deadzone_pct) / 100.0;
        let lx = apply_deadzone(state.left_x, dz);
        let ly = apply_deadzone(state.left_y, dz);
        if lx.hypot(ly) < STICK_RELEASE_THRESHOLD {
            self.prev_stick_dir = None;
            self.last_stick_hop_s = None;
            return None;
        }
        let quant = if lx.abs() >= STICK_HOP_THRESHOLD || ly.abs() >= STICK_HOP_THRESHOLD {
            if lx.abs() >= ly.abs() {
                [if lx > 0.0 { 1 } else { -1 }, 0]
            } else {
                // GamepadState::left_y is positive = up; screen/room coordinates have +y = down.
                [0, if ly > 0.0 { -1 } else { 1 }]
            }
        } else {
            return None;
        };

        let should_fire = match (self.prev_stick_dir, self.last_stick_hop_s) {
            (Some(prev), Some(last_t)) if prev == quant => now - last_t >= STICK_REPEAT_SECS,
            _ => true,
        };
        if should_fire {
            self.prev_stick_dir = Some(quant);
            self.last_stick_hop_s = Some(now);
            Some([f64::from(quant[0]), f64::from(quant[1])])
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Default)]
struct GrabSessionRuntime {
    runtime: GrabRuntime,
    last_tick_s: Option<f64>,
    pad_tracker: PadEdgeTracker,
    recent_events: Vec<GrabEvent>,
    recent_haptics: Vec<GrabHapticCue>,
}

fn grab_store() -> &'static Mutex<HashMap<u64, GrabSessionRuntime>> {
    static STORE: OnceLock<Mutex<HashMap<u64, GrabSessionRuntime>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_grab<R>(session_id: u64, f: impl FnOnce(&GrabSessionRuntime) -> R) -> R {
    let Ok(guard) = grab_store().lock() else {
        return f(&GrabSessionRuntime::default());
    };
    if let Some(rt) = guard.get(&session_id) {
        f(rt)
    } else {
        f(&GrabSessionRuntime::default())
    }
}

fn with_grab_mut<R>(session_id: u64, f: impl FnOnce(&mut GrabSessionRuntime) -> R) -> R {
    let Ok(mut guard) = grab_store().lock() else {
        let mut fallback = GrabSessionRuntime::default();
        return f(&mut fallback);
    };
    let rt = guard.entry(session_id).or_default();
    f(rt)
}

fn surface_output_bounds(surface: &lumap_core::project::Surface) -> [f64; 4] {
    let pts = surface.warp.points();
    if pts.is_empty() {
        return [0.0, 0.0, 1.0, 1.0];
    }
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in pts {
        if p.x.is_finite() && p.y.is_finite() {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return [0.0, 0.0, 1.0, 1.0];
    }
    let x = min_x.clamp(0.0, 1.0);
    let y = min_y.clamp(0.0, 1.0);
    let w = (max_x - min_x).clamp(0.02, 1.0 - x.min(0.98));
    let h = (max_y - min_y).clamp(0.02, 1.0 - y.min(0.98));
    [x, y, w, h]
}

fn output_to_room_rect(out_idx: usize, n_outputs: usize, local: [f64; 4]) -> [f64; 4] {
    #[allow(clippy::cast_precision_loss)]
    let denom = n_outputs.max(1) as f64;
    #[allow(clippy::cast_precision_loss)]
    let idx = out_idx as f64;
    [
        ((idx + local[0]) / denom).clamp(0.0, 1.0),
        local[1].clamp(0.0, 1.0),
        (local[2] / denom).clamp(0.01, 1.0),
        local[3].clamp(0.01, 1.0),
    ]
}

fn target_display_name(targets: &[GrabTargetEntry], target: &GrabTarget) -> String {
    targets
        .iter()
        .find(|t| &t.target == target)
        .map_or_else(|| target.id().to_string(), |t| t.label.clone())
}

impl Editor {
    /// Current sanitised grab-and-snap configuration.
    #[must_use]
    pub fn grab_config(&self) -> GrabConfig {
        self.project.followers.grab.sanitised()
    }

    /// Edits grab-and-snap configuration in one undoable step.
    pub fn edit_grab_config(&mut self, label: &str, f: impl FnOnce(&mut GrabConfig)) -> bool {
        self.edit_followers(label, |cfg| f(&mut cfg.grab))
    }

    /// Edits grab-and-snap configuration, coalescing slider drags until `commit`.
    pub fn edit_grab_config_live(&mut self, commit: bool, f: impl FnOnce(&mut GrabConfig)) -> bool {
        self.edit_followers_live(commit, |cfg| f(&mut cfg.grab))
    }

    /// Enables or disables **"Grab & move in the room"** (undoable).
    pub fn set_grab_enabled(&mut self, enabled: bool) -> bool {
        let label = if enabled {
            "Enable grab & move in the room"
        } else {
            "Disable grab & move in the room"
        };
        let changed = self.edit_grab_config(label, |g| g.enabled = enabled);
        if !enabled {
            let now = self.sources.time();
            let _ = self.tick_spatial_grab(now);
        }
        changed
    }

    /// Enables or disables one grab input modality (`Hand pinch`, `Controller gyro pointer`,
    /// or `Controller stick / buttons`).
    pub fn set_grab_input_mode(&mut self, mode: GrabInputMode, enabled: bool) -> bool {
        let label = match (mode, enabled) {
            (GrabInputMode::HandPinch, true) => "Enable hand pinch grab",
            (GrabInputMode::HandPinch, false) => "Disable hand pinch grab",
            (GrabInputMode::ControllerGyro, true) => "Enable controller gyro grab",
            (GrabInputMode::ControllerGyro, false) => "Disable controller gyro grab",
            (GrabInputMode::ControllerButtons, true) => "Enable controller button grab",
            (GrabInputMode::ControllerButtons, false) => "Disable controller button grab",
        };
        self.edit_grab_config(label, |g| match mode {
            GrabInputMode::HandPinch => g.hand_pinch = enabled,
            GrabInputMode::ControllerGyro => g.controller_gyro = enabled,
            GrabInputMode::ControllerButtons => g.controller_buttons = enabled,
        })
    }

    /// True while a live show, cue playback, or built-in wall game blocks grabbing.
    #[must_use]
    pub fn grab_blocked_by_show_or_game(&self) -> bool {
        self.show_mode
            || self.show_has_the_room()
            || self.builtin_game_active()
            || self.project.game.enabled
    }

    /// Candidate mapped walls scored by [`lumap_core::spatial_grab::solve_magnetic_snap`].
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn grab_candidates(&self) -> Vec<SnapCandidate> {
        let n_out = self.project.outputs.len().max(1);
        let companion_out = self.companion_projector();
        let safe_map = self.companion.safe_map.as_ref();
        let local_pairs: Vec<(String, [f32; 4])> = self
            .project
            .surfaces
            .iter()
            .map(|s| {
                let r = surface_output_bounds(s);
                (
                    s.id.clone(),
                    [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32],
                )
            })
            .collect();
        let stats = safe_map.map(|m| m.surface_stats(&self.project.companion, &local_pairs));

        self.project
            .surfaces
            .iter()
            .map(|s| {
                let out_idx = self
                    .project
                    .outputs
                    .iter()
                    .position(|o| o.id == s.output)
                    .unwrap_or(0);
                let rect = output_to_room_rect(out_idx, n_out, surface_output_bounds(s));
                let safe_score = stats
                    .as_ref()
                    .filter(|_| companion_out.as_deref() == Some(s.output.as_str()))
                    .and_then(|list| list.iter().find(|st| st.surface == s.id))
                    .map_or(1.0, |st| {
                        let total =
                            st.clear_cells + st.blur_cells + st.shadow_cells + st.blocked_cells;
                        if !st.allowed {
                            0.0
                        } else if total == 0 {
                            1.0
                        } else {
                            f64::from(st.legible_fraction).clamp(0.0, 1.0)
                        }
                    });
                SnapCandidate {
                    surface_id: s.id.clone(),
                    rect,
                    safe_score,
                }
            })
            .collect()
    }

    /// Movable followers and ambient pieces currently placed on mapped walls.
    #[must_use]
    pub fn grab_targets(&self) -> Vec<GrabTargetEntry> {
        let candidates = self.grab_candidates();
        let mut targets = Vec::new();

        for slot in &self.project.followers.slots {
            let Some(surf_id) = self
                .follower_current_surface(&slot.id)
                .filter(|sid| self.project.surface(sid).is_some())
            else {
                continue;
            };
            let label = if slot.name.trim().is_empty() {
                slot.id.clone()
            } else {
                slot.name.clone()
            };
            targets.push(GrabTargetEntry {
                target: GrabTarget::Follower(slot.id.clone()),
                label,
                surface_id: surf_id,
                bounds: None,
            });
        }

        for piece in &self.project.ambient.pieces {
            if !piece.visible || self.project.surface(&piece.surface).is_none() {
                continue;
            }
            let bounds = piece.zone.and_then(|z| {
                let surf = candidates.iter().find(|c| c.surface_id == piece.surface)?;
                Some([
                    surf.rect[0] + z.x.clamp(0.0, 1.0) * surf.rect[2],
                    surf.rect[1] + z.y.clamp(0.0, 1.0) * surf.rect[3],
                    (z.w.clamp(0.05, 1.0) * surf.rect[2]).max(0.02),
                    (z.h.clamp(0.05, 1.0) * surf.rect[3]).max(0.02),
                ])
            });
            targets.push(GrabTargetEntry {
                target: GrabTarget::AmbientPiece(piece.id.clone()),
                label: piece.id.clone(),
                surface_id: piece.surface.clone(),
                bounds,
            });
        }

        targets
    }

    /// Advances the room grab-and-snap state machine to `now` and commits drops or haptics.
    pub fn tick_spatial_grab(&mut self, now: f64) -> Vec<GrabEvent> {
        let cfg = self.grab_config();
        let blocked = self.grab_blocked_by_show_or_game();
        let candidates = self.grab_candidates();
        let targets = self.grab_targets();

        let hand = self.sample_hand_room_cursor();
        let gyro = self
            .controller_pointers()
            .into_iter()
            .next()
            .map(|v| (v.pos, v.trigger_down));
        let pad_state = self
            .game
            .pads
            .pads
            .iter()
            .find(|p| p.state.connected)
            .map_or(self.game.gamepad_state, |p| p.state);
        let deadzone_pct = self.project.game.stick_deadzone;

        let events = with_grab_mut(self.session_id, |rt| {
            let dt_ms = rt.last_tick_s.map_or(0, |prev| {
                let secs = (now - prev).clamp(0.0, 1.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let ms = (secs * 1000.0).round() as u32;
                ms
            });
            rt.last_tick_s = Some(now);
            let pad = rt.pad_tracker.sample(pad_state, deadzone_pct, now);
            let input = GrabFrameInput {
                dt_ms,
                blocked_by_show_or_game: blocked,
                hand,
                gyro,
                pad,
            };
            let evs = rt.runtime.step(&input, &cfg, &candidates, &targets);
            if !evs.is_empty() {
                for ev in &evs {
                    if rt.recent_events.len() >= MAX_STORED_EVENTS {
                        rt.recent_events.remove(0);
                    }
                    rt.recent_events.push(ev.clone());
                }
            }
            evs
        });

        for ev in &events {
            self.apply_grab_event(ev, &cfg);
        }
        if !events.is_empty() {
            self.invalidate_frame_scenes();
        }
        events
    }

    fn sample_hand_room_cursor(&self) -> Option<([f64; 2], bool)> {
        let mut entries: Vec<(&String, &(lumap_core::geom::Vec2, bool))> =
            self.hand_cursor.iter().collect();
        entries.sort_by(|a, b| a.0.cmp(b.0));
        let (out_id, (pos, pinch)) = entries.into_iter().next()?;
        if !pos.x.is_finite() || !pos.y.is_finite() {
            return None;
        }
        let n_out = self.project.outputs.len().max(1);
        let out_idx = self
            .project
            .outputs
            .iter()
            .position(|o| &o.id == out_id)
            .unwrap_or(0);
        #[allow(clippy::cast_precision_loss)]
        let room_x = ((out_idx as f64 + pos.x.clamp(0.0, 1.0)) / n_out as f64).clamp(0.0, 1.0);
        Some(([room_x, pos.y.clamp(0.0, 1.0)], *pinch))
    }

    fn apply_grab_event(&mut self, ev: &GrabEvent, cfg: &GrabConfig) {
        match ev {
            GrabEvent::Locked { origin_surface, .. } => {
                let _ = self.play_widget_event_sfx(
                    Some(origin_surface),
                    None,
                    lumap_core::spatial_grab::SpatialSoundEvent::Grab,
                );
            }
            GrabEvent::SnapChanged { to: Some(surf), .. } => {
                self.emit_grab_haptic(cfg, GrabHapticCue::LightTick);
                let _ = self.play_widget_event_sfx(
                    Some(surf),
                    None,
                    lumap_core::spatial_grab::SpatialSoundEvent::Snap,
                );
            }
            GrabEvent::Dropped {
                target,
                from_surface,
                to_surface,
                ..
            } => {
                self.emit_grab_haptic(cfg, GrabHapticCue::SoftDropThud);
                let _ = self.play_widget_event_sfx(
                    Some(to_surface),
                    None,
                    lumap_core::spatial_grab::SpatialSoundEvent::Drop,
                );
                match target {
                    GrabTarget::Follower(slot_id) => {
                        if self.pin_follower_slot(slot_id, Some(to_surface)) {
                            self.status = format!("Pinned {slot_id} on {to_surface}");
                        }
                    }
                    GrabTarget::AmbientPiece(piece_id) => {
                        if from_surface != to_surface {
                            let pid = piece_id.clone();
                            let dest = to_surface.clone();
                            if self.edit_ambient_named(
                                &format!("Move {piece_id} to {to_surface}"),
                                move |p| {
                                    if let Some(piece) =
                                        p.ambient.pieces.iter_mut().find(|x| x.id == pid)
                                    {
                                        piece.surface = dest;
                                    }
                                },
                            ) {
                                self.status = format!("Moved {piece_id} to {to_surface}");
                            }
                        }
                    }
                }
            }
            GrabEvent::Cancelled { origin_surface, .. } => {
                let _ = self.play_widget_event_sfx(
                    Some(origin_surface),
                    None,
                    lumap_core::spatial_grab::SpatialSoundEvent::Cancel,
                );
            }
            GrabEvent::SnapChanged { to: None, .. } => {}
        }
    }

    fn emit_grab_haptic(&mut self, cfg: &GrabConfig, cue: GrabHapticCue) {
        if !cfg.haptic_ticks {
            return;
        }
        with_grab_mut(self.session_id, |rt| {
            if rt.recent_haptics.len() >= MAX_STORED_EVENTS {
                rt.recent_haptics.remove(0);
            }
            rt.recent_haptics.push(cue);
        });
        self.trigger_rumble(cue.pulse());
    }

    /// Calm wall-highlight & pointer preview state for renderers and the phone remote.
    #[must_use]
    pub fn grab_preview_state(&self) -> Option<GrabPreview> {
        let targets = self.grab_targets();
        with_grab(self.session_id, |rt| match &rt.runtime.phase {
            GrabPhase::Acquiring(acq) => Some(GrabPreview {
                target: Some(acq.target.clone()),
                target_label: target_display_name(&targets, &acq.target),
                origin_surface: acq.surface_id.clone(),
                snapped_surface: Some(acq.surface_id.clone()),
                acquiring: true,
                acquire_fraction: acq.fraction,
                pointer: None,
                mode: Some(GrabInputMode::HandPinch),
            }),
            GrabPhase::Holding {
                target,
                origin_surface,
                snapped_surface,
                pointer,
                mode,
            } => Some(GrabPreview {
                target: Some(target.clone()),
                target_label: target_display_name(&targets, target),
                origin_surface: origin_surface.clone(),
                snapped_surface: snapped_surface.clone(),
                acquiring: false,
                acquire_fraction: 1.0,
                pointer: *pointer,
                mode: Some(*mode),
            }),
            GrabPhase::Idle | GrabPhase::PausedForShow => None,
        })
    }

    /// Live status summary for the Ambient card pill and phone remote.
    #[must_use]
    pub fn active_grab_summary(&self) -> GrabSummary {
        let cfg = self.grab_config();
        let blocked = self.grab_blocked_by_show_or_game();
        let surface_count = self.project.surfaces.len();
        let targets = self.grab_targets();
        let target_count = targets.len();
        let has_gyro_pad = self.has_gyro_pad();

        let phase = with_grab(self.session_id, |rt| rt.runtime.phase.clone());
        let (target_label, snapped_surface, pill_text) = if blocked {
            (None, None, "Grab: Paused during show".to_string())
        } else if !cfg.enabled {
            (None, None, "Grab: Idle".to_string())
        } else {
            match &phase {
                GrabPhase::PausedForShow => (None, None, "Grab: Paused during show".to_string()),
                GrabPhase::Acquiring(acq) => {
                    let lbl = target_display_name(&targets, &acq.target);
                    (
                        Some(lbl),
                        Some(acq.surface_id.clone()),
                        format!("Grab: Waiting on {}", acq.surface_id),
                    )
                }
                GrabPhase::Holding {
                    target,
                    snapped_surface,
                    ..
                } => {
                    let lbl = target_display_name(&targets, target);
                    let dest = snapped_surface.as_deref().unwrap_or("off wall");
                    (
                        Some(lbl.clone()),
                        snapped_surface.clone(),
                        format!("Grab: Moving {lbl} -> {dest}"),
                    )
                }
                GrabPhase::Idle => (None, None, "Grab: Idle".to_string()),
            }
        };

        GrabSummary {
            enabled: cfg.enabled,
            paused_for_show: blocked || matches!(phase, GrabPhase::PausedForShow),
            pill_text,
            phase,
            target_label,
            snapped_surface,
            surface_count,
            target_count,
            has_gyro_pad,
        }
    }

    /// Recent discrete grab events emitted on this session (oldest first).
    #[must_use]
    pub fn recent_grab_events(&self) -> Vec<GrabEvent> {
        with_grab(self.session_id, |rt| rt.recent_events.clone())
    }

    /// Recent controller haptic cues emitted by grab-and-snap on this session (oldest first).
    #[must_use]
    pub fn recent_grab_haptics(&self) -> Vec<GrabHapticCue> {
        with_grab(self.session_id, |rt| rt.recent_haptics.clone())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "spatial_grab_tests.rs"]
mod tests;
