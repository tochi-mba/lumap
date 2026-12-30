//! Live Phone Wall Sketchpad session state, undoable persistence, multi-guest accent
//! assignment, Room3d physical aspect lookup, and soft spatial brush whisper / laser
//! shimmer audio anchored at each surface's `Place`.

use super::Editor;
use crate::scan::room3d::Room3d;
use lumap_control::web::sketchpad::SketchRouteAction;
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_core::room_sound::Place;
use lumap_core::sketchpad::{
    accent_color_for_client, aspect_for_surface, read_sketch_config, short_id, write_sketch_config,
    PhysicalSize, SketchBrush, SketchConfig, SketchStroke, LASER_INK_TTL_SECS,
};
use lumap_sources::audio::mixer::{PcmClip, CHANNELS, SAMPLE_RATE};
use lumap_vision::depth::StereoRoomCloud;
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex, OnceLock};

const MAX_RUNTIME_LASER_STROKES: usize = 128;
/// Most phones given a colour of their own on the sketchpad. Every phone that draws sends an
/// id of its own choosing; a party is a few dozen phones, so 256 is never reached by people.
/// Past it a new id is not remembered and draws in the colour every such phone shares.
pub const MAX_SKETCH_CLIENTS: usize = 256;

#[derive(Debug, Default)]
struct SketchRuntime {
    laser_strokes: Vec<SketchStroke>,
    client_slots: BTreeMap<String, usize>,
    next_slot: usize,
}

fn sketch_store() -> &'static Mutex<HashMap<u64, SketchRuntime>> {
    static STORE: OnceLock<Mutex<HashMap<u64, SketchRuntime>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = sketch_store().lock() {
        guard.remove(&session_id);
    }
}

fn with_sketch_rt<R>(session_id: u64, f: impl FnOnce(&SketchRuntime) -> R) -> R {
    let Ok(guard) = sketch_store().lock() else {
        return f(&SketchRuntime::default());
    };
    match guard.get(&session_id) {
        Some(rt) => f(rt),
        None => f(&SketchRuntime::default()),
    }
}

fn with_sketch_rt_mut<R>(session_id: u64, f: impl FnOnce(&mut SketchRuntime) -> R) -> R {
    let Ok(mut guard) = sketch_store().lock() else {
        let mut fallback = SketchRuntime::default();
        return f(&mut fallback);
    };
    f(guard.entry(session_id).or_default())
}

fn cloud_sample(cloud: &StereoRoomCloud, out_pt: Vec2) -> Option<[f64; 3]> {
    if cloud.width == 0 || cloud.height == 0 {
        return None;
    }
    let u = out_pt.x.clamp(0.0, 1.0);
    let v = out_pt.y.clamp(0.0, 1.0);
    let x = ((u * f64::from(cloud.width - 1)).round() as i64).clamp(0, i64::from(cloud.width - 1))
        as usize;
    let y = ((v * f64::from(cloud.height - 1)).round() as i64).clamp(0, i64::from(cloud.height - 1))
        as usize;
    cloud
        .points
        .get(y * (cloud.width as usize) + x)
        .copied()
        .flatten()
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn physical_size_from_cloud(surface: &Surface, cloud: &StereoRoomCloud) -> Option<PhysicalSize> {
    for inset in [0.02, 0.08] {
        let hi = 1.0 - inset;
        let tl = cloud_sample(cloud, surface.warp.uv_to_output(Vec2::new(inset, inset)));
        let tr = cloud_sample(cloud, surface.warp.uv_to_output(Vec2::new(hi, inset)));
        let br = cloud_sample(cloud, surface.warp.uv_to_output(Vec2::new(hi, hi)));
        let bl = cloud_sample(cloud, surface.warp.uv_to_output(Vec2::new(inset, hi)));
        if let (Some(tl), Some(tr), Some(br), Some(bl)) = (tl, tr, br, bl) {
            let scale = 1.0 / (1.0 - 2.0 * inset);
            let width = 0.5 * (dist3(tl, tr) + dist3(bl, br)) * scale;
            let height = 0.5 * (dist3(tl, bl) + dist3(tr, br)) * scale;
            let sz = PhysicalSize { width, height };
            if sz.aspect().is_some() {
                return Some(sz);
            }
        }
    }
    None
}

/// Synthesizes a gentle 48 kHz stereo brush whisper (`KeepSketch`/`Eraser`) or airy laser
/// shimmer (`LaserInk`) for spatial playback at the wall surface's `Place`.
#[must_use]
pub fn synthesize_sketch_sfx(brush: SketchBrush) -> PcmClip {
    let sr = SAMPLE_RATE as f32;
    let (dur_ms, f0, f1, amp, shimmer) = match brush {
        SketchBrush::LaserInk => (68.0_f32, 860.0_f32, 1280.0_f32, 0.16_f32, true),
        SketchBrush::KeepSketch => (56.0_f32, 340.0_f32, 460.0_f32, 0.14_f32, false),
        SketchBrush::Eraser => (50.0_f32, 280.0_f32, 190.0_f32, 0.12_f32, false),
    };
    let frames = ((dur_ms * 0.001 * sr).round() as usize).max(32);
    let attack = (0.008 * sr).max(1.0);
    let release = (0.032 * sr).max(1.0);
    let mut stereo = Vec::with_capacity(frames * CHANNELS);
    let mut phase = 0.0_f32;
    for i in 0..frames {
        let u = i as f32 / frames as f32;
        let freq = f0 + (f1 - f0) * u;
        phase = (phase + TAU * freq / sr) % TAU;
        let env_attack = (i as f32 / attack).clamp(0.0, 1.0);
        let env_release = (frames.saturating_sub(i) as f32 / release).clamp(0.0, 1.0);
        let sig = if shimmer {
            phase.sin() * 0.72 + (phase * 1.5).sin() * 0.28
        } else {
            phase.sin() * 0.8 + (phase * 2.0).sin() * 0.2
        };
        let sample = (sig * amp * env_attack * env_release).clamp(-0.95, 0.95);
        stereo.push(sample);
        stereo.push(sample);
    }
    PcmClip {
        samples: Arc::new(stereo),
    }
}

impl Editor {
    /// Returns the persisted sketchpad configuration and `KeepSketch` strokes from `Project::extra`.
    #[must_use]
    pub fn sketch_config(&self) -> SketchConfig {
        read_sketch_config(&self.project)
    }

    /// Assigns (or retrieves) a stable high-contrast accent RGB colour for `client_id`.
    #[must_use]
    pub fn register_sketch_client(&self, client_id: &str) -> [u8; 3] {
        let clean = short_id(client_id);
        let clean = clean.as_str();
        if clean.is_empty() {
            return accent_color_for_client("", 0);
        }
        with_sketch_rt_mut(self.session_id, |rt| {
            let slot = if let Some(&existing) = rt.client_slots.get(clean) {
                existing
            } else if rt.client_slots.len() >= MAX_SKETCH_CLIENTS {
                MAX_SKETCH_CLIENTS
            } else {
                let assigned = rt.next_slot;
                rt.next_slot = rt.next_slot.saturating_add(1);
                rt.client_slots.insert(clean.to_string(), assigned);
                assigned
            };
            accent_color_for_client(clean, slot)
        })
    }

    /// Looks up the accent colour assigned to `client_id` without allocating a new slot if absent.
    #[must_use]
    pub fn sketch_client_accent(&self, client_id: &str) -> [u8; 3] {
        let clean = short_id(client_id);
        let clean = clean.as_str();
        with_sketch_rt(self.session_id, |rt| {
            let slot = rt.client_slots.get(clean).copied().unwrap_or(0);
            accent_color_for_client(clean, slot)
        })
    }

    /// True when guest remotes are currently permitted to sketch on `surface_id`.
    #[must_use]
    pub fn guest_may_sketch(&self, surface_id: &str) -> bool {
        self.sketch_config().guest_may_sketch(surface_id)
    }

    /// Computes physical surface dimensions from calibrated `Room3d` scan data when available.
    #[must_use]
    pub fn surface_physical_size(&self, surface_id: &str) -> Option<PhysicalSize> {
        let surface = self.project.surface(surface_id)?;
        let scan = self.scans.get(&surface.output)?;
        match scan.room3d() {
            Room3d::Known(room) => physical_size_from_cloud(surface, &room.cloud),
            _ => None,
        }
    }

    /// Returns the physical width-over-height aspect ratio for `surface_id` (using calibrated
    /// `Room3d` dimensions when scanned, else warp edge ratios).
    #[must_use]
    pub fn surface_sketch_aspect(&self, surface_id: &str) -> f64 {
        let Some(surface) = self.project.surface(surface_id) else {
            return 16.0 / 9.0;
        };
        let output = self.project.output(&surface.output);
        let physical = self.surface_physical_size(surface_id);
        aspect_for_surface(surface, output, physical)
    }

    /// Returns all persistent `KeepSketch`/`Eraser` strokes plus non-expired `LaserInk`
    /// strokes at `now_s`, optionally filtered to `surface_id`.
    #[must_use]
    pub fn active_sketch_strokes(&self, surface_id: Option<&str>, now_s: f64) -> Vec<SketchStroke> {
        let cfg = self.sketch_config();
        let mut out: Vec<SketchStroke> = cfg
            .strokes
            .into_iter()
            .filter(|s| surface_id.is_none_or(|id| s.surface_id == id))
            .collect();
        with_sketch_rt(self.session_id, |rt| {
            for s in &rt.laser_strokes {
                if surface_id.is_none_or(|id| s.surface_id == id) && !s.is_expired(now_s) {
                    out.push(s.clone());
                }
            }
        });
        out
    }

    /// Plays the soft spatial brush whisper or laser shimmer anchored at `surface_id`'s
    /// stereo/surround `Place`, respecting Focus mode and Mute. Returns `true` when played.
    pub fn play_sketch_start_sfx(
        &mut self,
        surface_id: &str,
        uv: [f64; 2],
        brush: SketchBrush,
    ) -> bool {
        if !self.project.ambient.sound {
            return false;
        }
        if self.effective_audio_env().room_gain_scale(true) <= 1e-6 {
            return false;
        }
        let clip = synthesize_sketch_sfx(brush);
        self.play_surface_clip(Some(surface_id), Some(uv), &clip, 0.45, 0.0, true)
    }

    /// Resolves the spatial `Place` where a sketch stroke on `surface_id` at `uv` sounds.
    #[must_use]
    pub fn sketch_sound_place(&self, surface_id: &str, uv: [f64; 2]) -> Place {
        self.surface_place(Some(surface_id), Some(uv), 0.0).0
    }

    /// Saves a `LaserInk`, `KeepSketch`, or `Eraser` stroke onto a mapped surface.
    ///
    /// - `LaserInk` stays in ephemeral runtime memory (`~4.0 s` fade), creating zero undo
    ///   history and zero `.lumap.toml` dirty state.
    /// - `KeepSketch` and `Eraser` record an undoable edit in `Project::extra`.
    pub fn save_sketch_stroke(
        &mut self,
        mut stroke: SketchStroke,
        now_s: f64,
    ) -> Result<(), String> {
        if self.project.surface(&stroke.surface_id).is_none() {
            return Err(format!("Unknown surface {:?}.", stroke.surface_id));
        }
        if stroke.points.is_empty() {
            return Err("Sketch stroke has no points.".into());
        }
        if !stroke.client_id.trim().is_empty() {
            let _ = self.register_sketch_client(&stroke.client_id);
        }
        stroke.created_at_s = if now_s.is_finite() {
            now_s.max(0.0)
        } else {
            0.0
        };
        let clean = stroke.sanitised();
        let first_uv = clean.points.first().copied().unwrap_or([0.5, 0.5]);
        let surf_id = clean.surface_id.clone();
        let brush = clean.brush;

        if brush == SketchBrush::LaserInk {
            with_sketch_rt_mut(self.session_id, |rt| {
                rt.laser_strokes.retain(|s| {
                    now_s - s.created_at_s < LASER_INK_TTL_SECS && !s.is_expired(now_s)
                });
                rt.laser_strokes.push(clean);
                if rt.laser_strokes.len() > MAX_RUNTIME_LASER_STROKES {
                    let drop_n = rt.laser_strokes.len() - MAX_RUNTIME_LASER_STROKES;
                    rt.laser_strokes.drain(..drop_n);
                }
            });
            self.remote_dirty = true;
            let _ = self.play_sketch_start_sfx(&surf_id, first_uv, brush);
            return Ok(());
        }

        let applied = self.edit_named("Sketch on wall", move |p| {
            let mut cfg = read_sketch_config(p);
            cfg.push_stroke(&clean);
            write_sketch_config(p, &cfg);
        });
        if !applied {
            return Err("Cannot edit wall sketches while a locked show is running.".into());
        }
        self.remote_dirty = true;
        let _ = self.play_sketch_start_sfx(&surf_id, first_uv, brush);
        Ok(())
    }

    /// Undoes the most recent persistent `KeepSketch` or `Eraser` stroke on `surface_id`.
    pub fn undo_sketch_stroke(&mut self, surface_id: &str) -> Result<bool, String> {
        if self.project.surface(surface_id).is_none() {
            return Err(format!("Unknown surface {surface_id:?}."));
        }
        if self.sketch_config().wall_strokes(surface_id).is_empty() {
            return Ok(false);
        }
        let sid = surface_id.to_string();
        let applied = self.edit_named("Undo sketch stroke", move |p| {
            let mut cfg = read_sketch_config(p);
            cfg.undo_wall_stroke(&sid);
            write_sketch_config(p, &cfg);
        });
        if !applied {
            return Err("Cannot undo wall sketches while a locked show is running.".into());
        }
        self.remote_dirty = true;
        Ok(true)
    }

    /// Clears all persistent and ephemeral strokes on `surface_id` (undoable for kept ink).
    pub fn clear_wall_sketch(&mut self, surface_id: &str) -> Result<usize, String> {
        if self.project.surface(surface_id).is_none() {
            return Err(format!("Unknown surface {surface_id:?}."));
        }
        let laser_cleared = with_sketch_rt_mut(self.session_id, |rt| {
            let before = rt.laser_strokes.len();
            rt.laser_strokes.retain(|s| s.surface_id != surface_id);
            before - rt.laser_strokes.len()
        });
        let kept_count = self.sketch_config().wall_strokes(surface_id).len();
        if kept_count > 0 {
            let sid = surface_id.to_string();
            let applied = self.edit_named("Clear wall sketch", move |p| {
                let mut cfg = read_sketch_config(p);
                cfg.clear_wall(&sid);
                write_sketch_config(p, &cfg);
            });
            if !applied {
                return Err("Cannot clear wall sketches while a locked show is running.".into());
            }
        }
        self.remote_dirty = true;
        Ok(laser_cleared + kept_count)
    }

    /// Updates the host toggle permitting guests to sketch on walls (`allow_guest_sketch`).
    pub fn set_allow_guest_sketch(&mut self, allow: bool) -> bool {
        let ok = self.edit_named("Toggle guest sketching", move |p| {
            let mut cfg = read_sketch_config(p);
            cfg.allow_guest_sketch = allow;
            write_sketch_config(p, &cfg);
        });
        if ok {
            self.remote_dirty = true;
        }
        ok
    }

    /// Sets the optional surface whitelist for guest sketching (empty = all walls when allowed).
    pub fn set_sketch_allowed_surfaces(&mut self, surfaces: Vec<String>) -> bool {
        let ok = self.edit_named("Set guest sketch walls", move |p| {
            let mut cfg = read_sketch_config(p);
            cfg.allowed_surfaces = surfaces;
            write_sketch_config(p, &cfg);
        });
        if ok {
            self.remote_dirty = true;
        }
        ok
    }

    /// Executes a validated [`SketchRouteAction`] received from the Phone Remote API.
    pub fn apply_sketch_route_action(
        &mut self,
        action: &SketchRouteAction,
        now_s: f64,
    ) -> Result<(), String> {
        match action {
            SketchRouteAction::DrawStroke { stroke } => {
                self.save_sketch_stroke(stroke.clone(), now_s)
            }
            SketchRouteAction::UndoStroke { surface_id } => {
                self.undo_sketch_stroke(surface_id).map(|_| ())
            }
            SketchRouteAction::ClearWall { surface_id } => {
                self.clear_wall_sketch(surface_id).map(|_| ())
            }
            SketchRouteAction::SetGuestAccess {
                allow_guest_sketch,
                allowed_surfaces,
            } => {
                let surfaces = allowed_surfaces.clone();
                let ok = self.edit_named("Update guest sketch access", move |p| {
                    let mut cfg = read_sketch_config(p);
                    cfg.allow_guest_sketch = *allow_guest_sketch;
                    if let Some(list) = surfaces {
                        cfg.allowed_surfaces = list;
                    }
                    write_sketch_config(p, &cfg);
                });
                if ok {
                    self.remote_dirty = true;
                    Ok(())
                } else {
                    Err(
                        "Cannot change guest sketch settings while a locked show is running."
                            .into(),
                    )
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "sketch_role_tests.rs"]
mod role_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_core::sketchpad::{SketchThickness, PROJECTOR_PALETTE};

    #[test]
    fn keep_sketch_is_undoable_while_laser_ink_is_ephemeral() {
        let mut editor = Editor::new(demo_project(), None);
        let wall_id = editor.project.surfaces[0].id.clone();

        // Laser Ink adds zero undo history and leaves dirty = false.
        let laser = SketchStroke::new(
            "l1",
            &wall_id,
            SketchBrush::LaserInk,
            SketchThickness::Fine,
            PROJECTOR_PALETTE[0],
            vec![[0.2, 0.2], [0.8, 0.8]],
            "guest-1",
            0.0,
        );
        editor.save_sketch_stroke(laser, 10.0).unwrap();
        assert!(!editor.dirty);
        assert!(editor.sketch_config().strokes.is_empty());
        assert_eq!(editor.active_sketch_strokes(Some(&wall_id), 10.5).len(), 1);
        assert!(editor
            .active_sketch_strokes(Some(&wall_id), 14.1)
            .is_empty());

        // Keep Sketch records an undoable edit in Project::extra.
        let keep = SketchStroke::new(
            "k1",
            &wall_id,
            SketchBrush::KeepSketch,
            SketchThickness::Medium,
            PROJECTOR_PALETTE[1],
            vec![[0.3, 0.3], [0.7, 0.7]],
            "host",
            0.0,
        );
        editor.save_sketch_stroke(keep, 10.0).unwrap();
        assert!(editor.dirty);
        assert_eq!(editor.sketch_config().wall_strokes(&wall_id).len(), 1);
        assert!(editor.undo_sketch_stroke(&wall_id).unwrap());
        assert!(editor.sketch_config().wall_strokes(&wall_id).is_empty());
    }

    #[test]
    fn guest_permissions_and_distinct_client_accents_and_audio_gating() {
        let mut editor = Editor::new(demo_project(), None);
        let wall_a = editor.project.surfaces[0].id.clone();
        let wall_b = editor.project.surfaces[1].id.clone();

        assert!(!editor.guest_may_sketch(&wall_a));
        assert!(editor.set_allow_guest_sketch(true));
        assert!(editor.guest_may_sketch(&wall_a));
        assert!(editor.set_sketch_allowed_surfaces(vec![wall_a.clone()]));
        assert!(editor.guest_may_sketch(&wall_a));
        assert!(!editor.guest_may_sketch(&wall_b));

        let c1 = editor.register_sketch_client("phone-a");
        let c2 = editor.register_sketch_client("phone-b");
        assert_ne!(c1, c2);
        assert_eq!(editor.sketch_client_accent("phone-a"), c1);

        // Focus & Mute gate spatial SFX cleanly.
        editor.set_focus_enabled(true);
        assert!(!editor.play_sketch_start_sfx(&wall_a, [0.5, 0.5], SketchBrush::LaserInk));
        editor.set_focus_enabled(false);
        editor.project.ambient.sound = false;
        assert!(!editor.play_sketch_start_sfx(&wall_a, [0.5, 0.5], SketchBrush::KeepSketch));
    }

    #[test]
    fn a_guests_flood_of_strokes_with_new_ids_stops_growing_at_the_caps() {
        use lumap_control::web::roles::RemoteRole;
        use lumap_control::web::sketchpad::handle_sketch_json_route;
        use lumap_core::sketchpad::{MAX_POINTS_PER_STROKE, MAX_STROKES_PER_WALL};
        let mut editor = Editor::new(demo_project(), None);
        let wall = editor.project.surfaces[0].id.clone();
        assert!(editor.set_allow_guest_sketch(true));
        let cfg = editor.sketch_config();
        let huge = "z".repeat(5_000);
        let points: Vec<[f64; 2]> = (0..1_000)
            .map(|i| {
                let t = f64::from(i) / 999.0;
                [t, 0.5 + 0.4 * (t * 90.0).sin()]
            })
            .collect();
        // A guest sends kept strokes, each with an id and a client id of its own choosing.
        for i in 0..(MAX_SKETCH_CLIENTS + 40) {
            let body = serde_json::json!({
                "surface": wall,
                "brush": "keep_sketch",
                "id": format!("{huge}-{i}"),
                "client_id": format!("guest-{i}-{huge}"),
                "points": points,
            })
            .to_string();
            let (resp, act) = handle_sketch_json_route(
                RemoteRole::Guest,
                "POST",
                "/api/sketch/stroke",
                &body,
                &cfg,
                None,
            );
            assert_eq!(resp.status, 200);
            editor
                .apply_sketch_route_action(&act.unwrap(), f64::from(u32::try_from(i).unwrap()))
                .unwrap();
        }
        let kept = editor.sketch_config();
        let on_wall = kept.wall_strokes(&wall);
        assert_eq!(on_wall.len(), MAX_STROKES_PER_WALL);
        for s in &on_wall {
            assert!(s.points.len() <= MAX_POINTS_PER_STROKE);
            assert!(s.id.len() <= lumap_core::sketchpad::MAX_STROKE_ID_CHARS);
            assert!(s.client_id.len() <= lumap_core::sketchpad::MAX_STROKE_ID_CHARS);
        }
        let slots = with_sketch_rt(editor.session_id, |rt| rt.client_slots.len());
        assert_eq!(slots, MAX_SKETCH_CLIENTS, "colour slots stop at their cap");
        // A phone that came before the flood keeps its colour.
        let first = editor.sketch_client_accent(&format!("guest-0-{huge}"));
        assert_eq!(
            editor.register_sketch_client(&format!("guest-0-{huge}")),
            first
        );
        // The owner still draws.
        let owner = SketchStroke::new(
            "owner-1",
            &wall,
            SketchBrush::KeepSketch,
            SketchThickness::Medium,
            PROJECTOR_PALETTE[2],
            vec![[0.4, 0.4], [0.6, 0.6]],
            "owner",
            0.0,
        );
        editor.save_sketch_stroke(owner, 999.0).unwrap();
        assert_eq!(
            editor
                .sketch_config()
                .wall_strokes(&wall)
                .last()
                .unwrap()
                .id,
            "owner-1"
        );
    }
}
