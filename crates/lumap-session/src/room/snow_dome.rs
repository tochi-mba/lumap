//! Live runtime, placement helpers, and frame source for Dome over Your Mug.
//!
//! Each dome targets one mapped surface (`object` outline + optional pins and scan edges),
//! renders a thin glass dome with drifting highlights, a wall-side-only wooden foot (unless the
//! surface is known to be matte), and seasonal particles (`By the hour`, `Snow`, `Gold`,
//! `Petals`, `Ash`) that stay inside the dome, occlude behind the object, light up in front,
//! drift along the object's top edge, and erupt into swirl on controller shake, musical bar,
//! periodic auto-stir, UI button, rule action, or hand pass-through.

use super::whole::surface_outline;
use super::{source_size, LiveSignals};
use crate::scan::ScanData;
use crate::vision::Shared as VisionShared;
use crate::Editor;
use lumap_core::project::{BlendMode, Crop, Fit, Project, Source, SourceKind, Surface};
use lumap_core::snow_dome::{read_snow_dome, remove_snow_dome, write_snow_dome, SnowDomeSettings};
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::{Frame, FrameSource};
use lumap_vision::physics::snow_dome::{DomeGeometry, SnowDomeSim};
use lumap_vision::{Gray, Rgba};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// Finds the Dome over Your Mug source and settings attached to `surface_id` (whether
/// `surface_id` is the target object surface or the dome's own full-frame surface).
#[must_use]
pub fn snow_dome_for_surface(
    project: &Project,
    surface_id: &str,
) -> Option<(String, SnowDomeSettings)> {
    if let Some(surf) = project.surface(surface_id) {
        if let Some(cfg) = read_snow_dome(project, &surf.source) {
            return Some((surf.source.clone(), cfg));
        }
    }
    for s in &project.sources {
        if let Some(cfg) = read_snow_dome(project, &s.id) {
            if cfg.object == surface_id && project.surfaces.iter().any(|sf| sf.source == s.id) {
                return Some((s.id.clone(), cfg));
            }
        }
    }
    None
}

/// Attaches a full-frame Dome over Your Mug source around `target_surface` without overwriting
/// `target_surface`'s own content, as one undo step. Returns the dome source id.
pub fn apply_snow_dome(editor: &mut Editor, target_surface: &str) -> Option<String> {
    let resolved_target = {
        let surf = editor.project.surface(target_surface)?;
        if let Some(cfg) = read_snow_dome(&editor.project, &surf.source) {
            cfg.object
        } else {
            target_surface.to_string()
        }
    };
    let output = editor.project.surface(&resolved_target)?.output.clone();
    editor.project.output(&output)?;
    let existing = snow_dome_for_surface(&editor.project, &resolved_target);
    let mut created_id = String::new();
    let label = format!("Dome over {resolved_target}");
    let done = editor.edit_named(label, |p| {
        let source_id = if let Some((id, _)) = &existing {
            id.clone()
        } else {
            let id = p.fresh_id("dome-over-your-mug");
            p.sources.push(Source {
                id: id.clone(),
                kind: SourceKind::Solid {
                    color: [1.0, 1.0, 1.0, 1.0],
                },
            });
            write_snow_dome(
                p,
                &id,
                SnowDomeSettings {
                    object: resolved_target.clone(),
                    ..SnowDomeSettings::default()
                },
            );
            id
        };
        created_id.clone_from(&source_id);
        let full = WarpKind::Quad(Quad::full_frame());
        if let Some(sf) = p.surfaces.iter_mut().find(|s| s.source == source_id) {
            sf.output.clone_from(&output);
            sf.visible = true;
            sf.opacity = 1.0;
            sf.blend_mode = BlendMode::Add;
            sf.warp = full;
        } else {
            let z = p
                .surface(&resolved_target)
                .map_or(0, |s| s.z)
                .saturating_add(1);
            let sf_id = p.fresh_id("snow-dome");
            p.surfaces.push(Surface {
                id: sf_id,
                output,
                source: source_id,
                z,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: BlendMode::Add,
                crop: Crop::default(),
                fit: Fit::default(),
                warp: full,
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
        }
    });
    if !done || created_id.is_empty() {
        return None;
    }
    editor.reload_sources();
    editor.status = format!("Dome over Your Mug added over {resolved_target}.");
    Some(created_id)
}

/// Takes Dome over Your Mug off `target_surface` as one undo step.
pub fn take_off_snow_dome(editor: &mut Editor, target_surface: &str) -> bool {
    let Some((source_id, cfg)) = snow_dome_for_surface(&editor.project, target_surface) else {
        return false;
    };
    let done = editor.edit_named(format!("Take dome off {}", cfg.object), |p| {
        p.surfaces.retain(|s| s.source != source_id);
        if !p.source_in_use(&source_id) {
            p.sources.retain(|s| s.id != source_id);
            remove_snow_dome(p, &source_id);
        }
        p.prune_groups();
    });
    if done {
        editor.reload_sources();
        editor.status = format!("Dome taken off {}.", cfg.object);
    }
    done
}

/// Shared inputs handed to a live [`SnowDomeSource`] each frame.
#[derive(Clone)]
struct DomeInputs {
    settings: SnowDomeSettings,
    outline: Vec<[f32; 2]>,
    pins: Vec<(String, [f32; 2])>,
    frame_size: (u32, u32),
    scan_edges: Option<Arc<Gray>>,
    hour_24: f64,
    pad_shakes: u32,
    beat_pulse: f32,
    bar_energy: f32,
    hand_norm: Option<[f64; 2]>,
    shadow_hit: bool,
}

type GeomKey = (
    Vec<[f32; 2]>,
    Vec<(String, [f32; 2])>,
    u32,
    (u32, u32),
    usize,
);

/// Live [`FrameSource`] simulating and rendering one Dome over Your Mug.
pub struct SnowDomeSource {
    shared: Arc<Mutex<DomeInputs>>,
    sim: Option<SnowDomeSim>,
    last_geom_key: Option<GeomKey>,
    last_pad_shakes: u32,
    last_shake_nonce: u64,
    last_hand: Option<[f64; 2]>,
    last_shadow_hit: bool,
    last_bar_at: f64,
    last_t: Option<f64>,
    rgba_buf: Rgba,
    frame: Arc<Frame>,
}

impl SnowDomeSource {
    fn new(shared: Arc<Mutex<DomeInputs>>) -> Self {
        let initial = shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let (w, h) = (initial.frame_size.0.max(16), initial.frame_size.1.max(16));
        Self {
            last_pad_shakes: initial.pad_shakes,
            last_shake_nonce: initial.settings.shake_nonce,
            shared,
            sim: None,
            last_geom_key: None,
            last_hand: None,
            last_shadow_hit: false,
            last_bar_at: -10.0,
            last_t: None,
            rgba_buf: Rgba::new(w, h),
            frame: Arc::new(Frame::solid(w, h, [0, 0, 0, 0])),
        }
    }

    fn ensure_rendered(&mut self, t: f64) {
        let inputs = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let kind = inputs.settings.falls.resolve(inputs.hour_24);
        let edges_ptr = inputs
            .scan_edges
            .as_ref()
            .map_or(0usize, |e| Arc::as_ptr(e) as usize);
        let geom_key = (
            inputs.outline.clone(),
            inputs.pins.clone(),
            (inputs.settings.dome_scale * 1000.0).round() as u32,
            inputs.frame_size,
            edges_ptr,
        );

        if self.last_geom_key.as_ref() != Some(&geom_key) || self.sim.is_none() {
            let pin_refs: Vec<(&str, [f32; 2])> =
                inputs.pins.iter().map(|(n, p)| (n.as_str(), *p)).collect();
            let geom = DomeGeometry::build(
                inputs.frame_size.0,
                inputs.frame_size.1,
                &inputs.outline,
                inputs.settings.dome_scale,
                &pin_refs,
                inputs.scan_edges.as_deref(),
            );
            match &mut self.sim {
                Some(sim) => sim.set_geometry(geom),
                None => {
                    self.sim = Some(SnowDomeSim::new(
                        geom,
                        kind,
                        inputs.settings.matte_surface,
                        0xD03E_5A01,
                    ));
                }
            }
            self.last_geom_key = Some(geom_key);
        }

        let Some(sim) = &mut self.sim else {
            return;
        };
        sim.set_appearance(kind, inputs.settings.matte_surface);

        // Controller accelerometer shake.
        if inputs.settings.shake_with_controller && inputs.pad_shakes != self.last_pad_shakes {
            self.last_pad_shakes = inputs.pad_shakes;
            sim.shake();
        } else if !inputs.settings.shake_with_controller {
            self.last_pad_shakes = inputs.pad_shakes;
        }

        // UI button or rule action (`/source/<id>/shake`).
        if inputs.settings.shake_nonce != self.last_shake_nonce {
            self.last_shake_nonce = inputs.settings.shake_nonce;
            sim.shake();
        }

        // Hand passing through the dome.
        if let Some(h) = inputs.hand_norm {
            let px = h[0] * f64::from(inputs.frame_size.0);
            let py = h[1] * f64::from(inputs.frame_size.1);
            let speed = self.last_hand.map_or(0.5, |prev| {
                let dx = (h[0] - prev[0]) * f64::from(inputs.frame_size.0);
                let dy = (h[1] - prev[1]) * f64::from(inputs.frame_size.1);
                ((dx * dx + dy * dy).sqrt() / 16.0).clamp(0.4, 1.0)
            });
            sim.disturb_at(px, py, speed);
        }
        self.last_hand = inputs.hand_norm;

        if inputs.shadow_hit && !self.last_shadow_hit {
            sim.shake();
        }
        self.last_shadow_hit = inputs.shadow_hit;

        // Soft stir on musical bars.
        if inputs.beat_pulse >= 0.75 && inputs.bar_energy >= 0.25 && (t - self.last_bar_at) >= 1.8 {
            sim.soft_stir(0.55);
            self.last_bar_at = t;
        }

        let dt = match self.last_t {
            None => 1.0 / 30.0,
            Some(prev) if t > prev => (t - prev).clamp(0.0, 0.2),
            Some(_) => 0.0,
        };
        if dt > 0.0 {
            sim.step(dt);
        }
        self.last_t = Some(t);
        sim.render(&mut self.rgba_buf, [1.0; 4]);
        self.frame = Arc::new(Frame {
            width: self.rgba_buf.width,
            height: self.rgba_buf.height,
            rgba: self.rgba_buf.data.clone(),
        });
    }
}

impl FrameSource for SnowDomeSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.ensure_rendered(t);
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

struct HeldDome {
    inner: SnowDomeSource,
    _alive: Arc<()>,
}

impl FrameSource for HeldDome {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.inner.frame(t)
    }

    fn is_live(&self) -> bool {
        self.inner.is_live()
    }

    fn rests(&self) -> bool {
        self.inner.rests()
    }
}

/// Manages live [`SnowDomeSource`] instances inside [`super::Runtime`].
#[derive(Default)]
pub struct SnowDomes {
    epoch: Option<u64>,
    active: HashMap<String, (Arc<Mutex<DomeInputs>>, Arc<()>)>,
    scan_edges: HashMap<String, (Arc<ScanData>, Arc<Gray>)>,
}

impl SnowDomes {
    /// Syncs all configured Dome over Your Mug sources with the show, controller shake state,
    /// musical bars, hand cursors, and local time.
    pub fn sync(
        &mut self,
        editor: &mut Editor,
        vision: Option<&Arc<VisionShared>>,
        signals: &LiveSignals,
        _now: Instant,
    ) {
        if self.epoch != Some(editor.sources_epoch) {
            self.active
                .retain(|_, (_, alive)| Arc::strong_count(alive) > 1);
            self.epoch = Some(editor.sources_epoch);
        }

        let domes: Vec<(String, SnowDomeSettings)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| read_snow_dome(&editor.project, &s.id).map(|cfg| (s.id.clone(), cfg)))
            .collect();
        self.active
            .retain(|id, _| domes.iter().any(|(sid, _)| sid == id));

        let hour_24 = editor.preview_hour.unwrap_or_else(|| editor.local_hour());
        let pad_shakes = editor.game.pads.motion.shakes;

        for (id, settings) in domes {
            let Some(target) = editor.project.surface(&settings.object).cloned() else {
                continue;
            };
            let output_id = target.output.clone();
            let outline = surface_outline(&target.warp);
            let pins: Vec<(String, [f32; 2])> = target
                .pins
                .iter()
                .map(|p| (p.name.clone(), [p.at.x as f32, p.at.y as f32]))
                .collect();
            let scan = editor.scans.get(&output_id);
            let frame_size = source_size(scan.as_ref());
            let scan_edges = scan.as_ref().map(|s| self.edges_for(&output_id, s));

            let hand_norm = editor
                .hand_cursor
                .get(&output_id)
                .map(|(p, _)| [p.x, p.y])
                .or_else(|| {
                    signals
                        .sim_pointer
                        .filter(|(_, light)| !*light)
                        .map(|([u, v], _)| [f64::from(u), f64::from(v)])
                });
            let shadow_hit = vision_shadow_hits_object(vision, scan.as_ref(), &outline);

            let next_inputs = DomeInputs {
                settings,
                outline,
                pins,
                frame_size,
                scan_edges,
                hour_24,
                pad_shakes,
                beat_pulse: signals.beat_pulse,
                bar_energy: signals.bar_energy,
                hand_norm,
                shadow_hit,
            };

            if let Some((shared, _)) = self.active.get(&id) {
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = next_inputs;
            } else {
                let shared = Arc::new(Mutex::new(next_inputs));
                let alive = Arc::new(());
                editor.sources.insert(
                    id.clone(),
                    Box::new(HeldDome {
                        inner: SnowDomeSource::new(Arc::clone(&shared)),
                        _alive: Arc::clone(&alive),
                    }),
                );
                self.active.insert(id, (shared, alive));
            }
        }
    }

    fn edges_for(&mut self, projector: &str, scan: &Arc<ScanData>) -> Arc<Gray> {
        if let Some((cached_scan, cached_edges)) = self.scan_edges.get(projector) {
            if Arc::ptr_eq(cached_scan, scan) {
                return Arc::clone(cached_edges);
            }
        }
        let edges = Arc::new(scan.edges.clone());
        self.scan_edges.insert(
            projector.to_string(),
            (Arc::clone(scan), Arc::clone(&edges)),
        );
        edges
    }
}

fn vision_shadow_hits_object(
    vision: Option<&Arc<VisionShared>>,
    scan: Option<&Arc<ScanData>>,
    outline: &[[f32; 2]],
) -> bool {
    let (Some(vis), Some(sc)) = (vision, scan) else {
        return false;
    };
    let seen = vis.seen.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(mask) = seen.shadows.get(&sc.projector) else {
        return false;
    };
    if mask.width == 0 || mask.height == 0 || outline.is_empty() {
        return false;
    }
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (1.0f32, 0.0f32, 1.0f32, 0.0f32);
    for p in outline {
        min_x = min_x.min(p[0]);
        max_x = max_x.max(p[0]);
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
    }
    let x0 =
        ((min_x * mask.width as f32).floor() as i64).clamp(0, i64::from(mask.width) - 1) as u32;
    let x1 = ((max_x * mask.width as f32).ceil() as i64).clamp(0, i64::from(mask.width) - 1) as u32;
    let y0 =
        ((min_y * mask.height as f32).floor() as i64).clamp(0, i64::from(mask.height) - 1) as u32;
    let y1 =
        ((max_y * mask.height as f32).ceil() as i64).clamp(0, i64::from(mask.height) - 1) as u32;
    for y in (y0..=y1).step_by(3) {
        for x in (x0..=x1).step_by(3) {
            if mask.get(x, y) >= 128 {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::Runtime;
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{
        ControllerDevice, ControllerKey, GamepadSource, GamepadState,
    };
    use std::time::Duration;

    fn motion_pad(g: f32) -> ControllerDevice {
        ControllerDevice {
            key: ControllerKey::Mac([9, 8, 7, 6, 5, 4]),
            slot: 0,
            rumble_slot: None,
            light: None,
            state: GamepadState {
                connected: true,
                source: GamepadSource::SonyHid,
                motion: true,
                accel: [0.0, g, 0.0],
                ..GamepadState::default()
            },
        }
    }

    #[test]
    fn apply_and_take_off_work_with_mapped_outline_alone_and_undo_cleanly() {
        let mut editor = Editor::new(demo_project(), None);
        let before = editor.project.clone();
        let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
        assert!(snow_dome_for_surface(&editor.project, "logo").is_some());
        let mut rt = Runtime::default();
        rt.sync(&mut editor, None);
        editor.sources.poll_now();
        let frame = editor.sources.frame(&dome_id).unwrap();
        assert_eq!((frame.width, frame.height), (640, 360));
        assert!(frame.rgba.chunks_exact(4).any(|p| p[3] > 0));

        assert!(take_off_snow_dome(&mut editor, "logo"));
        assert!(snow_dome_for_surface(&editor.project, "logo").is_none());
        assert!(editor.undo());
        assert!(snow_dome_for_surface(&editor.project, "logo").is_some());
        assert!(editor.undo());
        assert_eq!(editor.project, before);
    }

    #[test]
    fn controller_shake_throws_dome_particles_up_within_tenth_of_a_second() {
        let mut editor = Editor::new(demo_project(), None);
        let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
        let mut rt = Runtime::default();

        // Let particles settle for 6 seconds.
        let mut t = 0.0;
        for _ in 0..180 {
            rt.sync(&mut editor, None);
            t += 1.0 / 30.0;
            editor.sources.poll_at(t);
        }
        let before = editor.sources.frame(&dome_id).unwrap().clone();
        let bottom_lit_before = before.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(bottom_lit_before > 0);

        // Shake the motion controller via PadMotion + ShakeDetector.
        let t0 = Instant::now();
        for i in 0..50u64 {
            let g = if i % 10 < 5 { 2.5 } else { 0.5 };
            editor.set_pads_at(&[motion_pad(g)], t0 + Duration::from_millis(i * 10));
        }
        assert_eq!(editor.game.pads.motion.shakes, 1);

        // Sync and advance <= 0.1 s (three 30 Hz frames = 100 ms).
        let mut upper_lit_before = 0usize;
        for y in 0..(before.height / 3) {
            for x in 0..before.width {
                let off = (y as usize * before.width as usize + x as usize) * 4;
                if before.rgba[off + 3] > 40 {
                    upper_lit_before += 1;
                }
            }
        }
        for _ in 0..3 {
            rt.sync(&mut editor, None);
            t += 1.0 / 30.0;
            editor.sources.poll_at(t);
        }
        let after = editor.sources.frame(&dome_id).unwrap();
        let mut upper_lit_after = 0usize;
        for y in 0..(after.height / 3) {
            for x in 0..after.width {
                let off = (y as usize * after.width as usize + x as usize) * 4;
                if after.rgba[off + 3] > 40 {
                    upper_lit_after += 1;
                }
            }
        }
        assert_ne!(before.rgba, after.rgba);
        assert!(
            upper_lit_after >= upper_lit_before,
            "t={t} upper_before={upper_lit_before} upper_after={upper_lit_after}"
        );
    }

    #[test]
    fn hand_passing_through_and_rule_param_shake_trigger_dome() {
        let mut editor = Editor::new(demo_project(), None);
        let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
        let mut rt = Runtime::default();
        let mut t = 0.0;
        for _ in 0..30 {
            rt.sync(&mut editor, None);
            t += 1.0 / 30.0;
            editor.sources.poll_at(t);
        }
        let f0 = editor.sources.frame(&dome_id).unwrap().clone();

        // Hand cursor passes through the centre of the logo surface.
        editor
            .hand_cursor
            .insert("left".into(), (Vec2::new(0.5, 0.5), false));
        rt.sync(&mut editor, None);
        t += 1.0 / 30.0;
        editor.sources.poll_at(t);
        let f1 = editor.sources.frame(&dome_id).unwrap();
        assert_ne!(f0.rgba, f1.rgba);

        // Rule/parameter shake `/source/<id>/shake`.
        editor
            .project
            .apply_patch(&lumap_core::params::ParamPatch {
                address: lumap_core::params::ParamAddress::parse(&format!(
                    "/source/{dome_id}/shake"
                ))
                .unwrap(),
                value: lumap_core::params::ParamValue::Bool(true),
            })
            .unwrap();
        assert_eq!(
            read_snow_dome(&editor.project, &dome_id)
                .unwrap()
                .shake_nonce,
            1
        );
    }

    #[test]
    #[ignore = "generates visual proof PNG into Downloads/lumap visuals"]
    fn generate_dome_over_your_mug_visual_preview() {
        use lumap_core::snow_dome::DomeParticleKind;
        let (pw, ph) = (480u32, 320u32);
        // Mug polygon on a shelf ledge at y = 0.78.
        let mug = vec![[0.39, 0.50], [0.61, 0.52], [0.60, 0.78], [0.40, 0.78]];
        let geom = DomeGeometry::build(pw, ph, &mug, 1.6, &[], None);
        let mut sim = SnowDomeSim::new(geom.clone(), DomeParticleKind::Snow, false, 2026);

        // Settle for 7 seconds for "Before shake" (rim drift + ledge snow + wall-side foot).
        for _ in 0..210 {
            sim.step(1.0 / 30.0);
        }
        let mut before_rgba = Rgba::default();
        sim.render(&mut before_rgba, [1.0; 4]);

        // Shake and advance 2 frames (66 ms <= 0.1 s) for "Right after shake (<= 0.1 s)".
        sim.shake();
        for _ in 0..2 {
            sim.step(1.0 / 30.0);
        }
        let mut after_rgba = Rgba::default();
        sim.render(&mut after_rgba, [1.0; 4]);

        // Composite both panels side-by-side over a warm dark room wall + ceramic mug + shelf backdrop.
        let gap = 16u32;
        let out_w = pw * 2 + gap;
        let mut img = image::RgbaImage::new(out_w, ph);
        let paint_panel = |img: &mut image::RgbaImage, ox: u32, overlay: &Rgba| {
            for y in 0..ph {
                for x in 0..pw {
                    let fx = f64::from(x) + 0.5;
                    let fy = f64::from(y) + 0.5;
                    let (mut br, mut bg, mut bb) = if fy > geom.base_y {
                        // Shelf surface below ledge
                        (26.0, 20.0, 16.0)
                    } else {
                        // Dark room wall with subtle vignette
                        let v = 1.0
                            - 0.35
                                * ((fx / f64::from(pw) - 0.5).powi(2)
                                    + (fy / f64::from(ph) - 0.5).powi(2));
                        (18.0 * v, 21.0 * v, 28.0 * v)
                    };
                    if geom.is_object(fx, fy) {
                        // Real ceramic mug silhouette + subtle rim highlight
                        let shade =
                            0.75 + 0.35 * (1.0 - ((fx - geom.cx) / (geom.rx * 0.5)).abs()).max(0.0);
                        (br, bg, bb) = (56.0 * shade, 48.0 * shade, 44.0 * shade);
                    }
                    let idx = (y as usize * pw as usize + x as usize) * 4;
                    let sr = f64::from(overlay.data[idx]);
                    let sg = f64::from(overlay.data[idx + 1]);
                    let sb = f64::from(overlay.data[idx + 2]);
                    let sa = f64::from(overlay.data[idx + 3]) / 255.0;
                    let r = (br + sr * sa).min(255.0).round() as u8;
                    let g = (bg + sg * sa).min(255.0).round() as u8;
                    let b = (bb + sb * sa).min(255.0).round() as u8;
                    img.put_pixel(ox + x, y, image::Rgba([r, g, b, 255]));
                }
            }
        };
        paint_panel(&mut img, 0, &before_rgba);
        paint_panel(&mut img, pw + gap, &after_rgba);
        for y in 0..ph {
            for x in pw..(pw + gap) {
                img.put_pixel(x, y, image::Rgba([10, 12, 16, 255]));
            }
        }
        // LUMAP_VISUAL_OUT, or Downloads/lumap visuals in the home folder of whoever runs it.
        let path = std::env::var_os("LUMAP_VISUAL_OUT")
            .map_or_else(
                || {
                    std::env::var_os("USERPROFILE")
                        .or_else(|| std::env::var_os("HOME"))
                        .map_or_else(std::env::temp_dir, std::path::PathBuf::from)
                        .join("Downloads")
                        .join("lumap visuals")
                },
                std::path::PathBuf::from,
            )
            .join("room-parts")
            .join("dome_over_your_mug.png");
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        img.save(&path).unwrap();
    }
}
