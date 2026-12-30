//! Live Glass Ball source and manager, mirroring [`super::super::snow_dome::SnowDomes`].

use super::super::fields::fields_for;
use super::super::solids;
use super::super::whole::surface_outline;
use super::super::LiveSignals;
use super::{glass_ball_trouble, ledge_bounds_from_solids, to_vision_settings};
use crate::scan::ScanData;
use crate::vision::Shared as VisionShared;
use crate::Editor;
use lumap_core::glass_ball::{read_glass_ball, GlassBallConfig};
use lumap_core::project::Project;
use lumap_sources::{Frame, FrameSource};
use lumap_vision::depth_glass_ball::{BallDrive, GlassBall, LedgeBounds};
use lumap_vision::room_fields::RoomFields;
use lumap_vision::{Gray, Rgba};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// Longer side of a Glass Ball's picture: half of a 1080p projector, matching Snow Dome.
const LONG_SIDE: u32 = 960;

/// What a Glass Ball is told every frame.
#[derive(Clone)]
struct BallInputs {
    config: GlassBallConfig,
    /// `None` when the paired surface is gone or on another projector: stay dark.
    active: bool,
    blackout: bool,
    size: (u32, u32),
    bounds: LedgeBounds,
    /// Scan photo in projector space (empty when no scan exists).
    room_photo: Option<Arc<Rgba>>,
    /// Scan room fields for keep-dark clutter masking.
    fields: Option<Arc<RoomFields>>,
    /// Live people/shadow mask for dimming over faces.
    people: Option<Arc<Gray>>,
    controller_tilt_x: f32,
    beat: f32,
    hand_blocking: bool,
    intensity: f32,
}

/// Live [`FrameSource`] drawing one Glass Ball.
pub struct GlassBallSource {
    shared: Arc<Mutex<BallInputs>>,
    ball: GlassBall,
    last_t: Option<f64>,
    canvas: Rgba,
    empty_photo: Rgba,
    frame: Arc<Frame>,
    dark: Arc<Frame>,
}

impl GlassBallSource {
    fn new(shared: Arc<Mutex<BallInputs>>) -> Self {
        let first = shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let dark = Arc::new(Frame::solid(16, 16, [0; 4]));
        let ball = GlassBall::new(first.bounds, to_vision_settings(&first.config));
        Self {
            shared,
            ball,
            last_t: None,
            canvas: Rgba::default(),
            empty_photo: Rgba::default(),
            frame: Arc::clone(&dark),
            dark,
        }
    }

    fn draw(&mut self, t: f64) {
        let now = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if now.blackout {
            self.ball.cut_black();
            self.last_t = Some(t);
            self.frame = Arc::clone(&self.dark);
            return;
        }
        self.ball.set_settings(to_vision_settings(&now.config));
        self.ball.set_bounds(now.bounds);
        self.ball.set_active(now.active);
        let dt = self
            .last_t
            .map_or(1.0 / 30.0, |was| (t - was).clamp(0.0, 0.2)) as f32;
        self.last_t = Some(t);
        self.ball.step(
            dt,
            BallDrive {
                controller_tilt_x: now.controller_tilt_x,
                beat: now.beat,
                hand_blocking: now.hand_blocking,
                intensity: now.intensity,
            },
        );
        if self.ball.is_dark() {
            self.frame = Arc::clone(&self.dark);
            return;
        }
        let (w, h) = (now.size.0.max(4), now.size.1.max(4));
        let len = (w as usize) * (h as usize) * 4;
        if self.canvas.width != w || self.canvas.height != h || self.canvas.data.len() != len {
            self.canvas.width = w;
            self.canvas.height = h;
            self.canvas.data.resize(len, 0);
        }
        let photo = now.room_photo.as_deref().unwrap_or(&self.empty_photo);
        let clutter = now.fields.as_ref().map(|f| f.clutter_keep.data.as_slice());
        let people = now.people.as_deref();
        self.ball
            .render(&mut self.canvas, photo, clutter, people, now.intensity);
        self.frame = Arc::new(Frame {
            width: self.canvas.width,
            height: self.canvas.height,
            rgba: self.canvas.data.clone(),
        });
    }
}

impl FrameSource for GlassBallSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.draw(t);
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        true
    }

    fn rests(&self) -> bool {
        true
    }
}

type ScanAssets = (usize, (u32, u32), LedgeBounds, Arc<Rgba>, Arc<RoomFields>);

/// Manages live Glass Ball sources owned by [`super::super::Runtime`].
#[derive(Default)]
pub struct GlassBalls {
    epoch: Option<u64>,
    active: HashMap<String, Arc<Mutex<BallInputs>>>,
    /// Cached `(scan_ptr, size, bounds, photo)` so we don't clone scan photos every frame.
    scan_cache: HashMap<String, ScanAssets>,
}

impl GlassBalls {
    /// Syncs every Glass Ball source in `editor.project` and inserts new live sources.
    pub fn sync(
        &mut self,
        editor: &mut Editor,
        vision: Option<&Arc<VisionShared>>,
        signals: &LiveSignals,
        _now: Instant,
    ) {
        if self.epoch != Some(editor.sources_epoch) {
            self.active
                .retain(|_, shared| Arc::strong_count(shared) > 1);
            self.epoch = Some(editor.sources_epoch);
        }
        let balls: Vec<(String, GlassBallConfig)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| read_glass_ball(&editor.project, &s.id).map(|cfg| (s.id.clone(), cfg)))
            .collect();
        self.active
            .retain(|id, _| balls.iter().any(|(bid, _)| bid == id));
        if balls.is_empty() {
            self.scan_cache.clear();
            return;
        }
        for (id, config) in balls {
            let inputs = self.build_inputs(editor, vision, signals, &id, config);
            if let Some(shared) = self.active.get(&id) {
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = inputs;
                continue;
            }
            let shared = Arc::new(Mutex::new(inputs));
            let source = GlassBallSource::new(Arc::clone(&shared));
            editor.sources.insert(id.clone(), Box::new(source));
            self.active.insert(id, shared);
        }
    }

    fn build_inputs(
        &mut self,
        editor: &Editor,
        vision: Option<&Arc<VisionShared>>,
        signals: &LiveSignals,
        id: &str,
        config: GlassBallConfig,
    ) -> BallInputs {
        let target = editor
            .project
            .surface(&config.surface)
            .filter(|_| glass_ball_trouble(&editor.project, id).is_none());
        let output = target.map_or("", |s| s.output.as_str());
        let size = picture_size(&editor.project, output);
        let fallback = target.map_or_else(
            || LedgeBounds::default_for_frame(size.0, size.1),
            |s| fallback_ledge_for_outline(&surface_outline(&s.warp), size),
        );
        let scan = editor.scans.get(output);
        let (bounds, room_photo, fields) = match scan.as_ref() {
            Some(scan) => {
                let (b, p, f) = self.cached_scan_assets(output, scan, size, fallback);
                (b, Some(p), Some(f))
            }
            None => (fallback, None, None),
        };
        let people = people_mask(vision, output);
        let hand_blocking = editor.hand_cursor.contains_key(output)
            || signals.sim_pointer.is_some_and(|(_, light)| !light);
        let controller_tilt_x = if config.tilt_with_controller {
            editor.remote_pad().tilt_x().unwrap_or(0.0)
        } else {
            0.0
        };
        BallInputs {
            config,
            active: target.is_some(),
            blackout: editor.project.blackout,
            size,
            bounds,
            room_photo,
            fields,
            people,
            controller_tilt_x,
            beat: signals.beat_pulse,
            hand_blocking,
            intensity: if editor.night_status().active {
                0.55
            } else {
                1.0
            },
        }
    }

    fn cached_scan_assets(
        &mut self,
        output: &str,
        scan: &Arc<ScanData>,
        size: (u32, u32),
        fallback: LedgeBounds,
    ) -> (LedgeBounds, Arc<Rgba>, Arc<RoomFields>) {
        let key = Arc::as_ptr(scan) as usize;
        if let Some((cached_key, cached_size, bounds, photo, fields)) = self.scan_cache.get(output)
        {
            if *cached_key == key && *cached_size == size {
                return (*bounds, Arc::clone(photo), Arc::clone(fields));
            }
        }
        let solid_mask = solids::structure(scan, size);
        let (bounds, _) = ledge_bounds_from_solids(&solid_mask, Some(fallback));
        let photo = Arc::new(scan.photo.clone());
        let fields = fields_for(scan, size);
        self.scan_cache.insert(
            output.to_string(),
            (key, size, bounds, Arc::clone(&photo), Arc::clone(&fields)),
        );
        (bounds, photo, fields)
    }
}

fn fallback_ledge_for_outline(outline: &[[f32; 2]], (w, h): (u32, u32)) -> LedgeBounds {
    if outline.is_empty() {
        return LedgeBounds::default_for_frame(w, h);
    }
    let wf = w.max(4) as f32;
    let hf = h.max(4) as f32;
    let min_x = outline.iter().map(|p| p[0]).fold(1.0_f32, f32::min);
    let max_x = outline.iter().map(|p| p[0]).fold(0.0_f32, f32::max);
    let max_y = outline.iter().map(|p| p[1]).fold(0.0_f32, f32::max);
    LedgeBounds {
        left_x: (min_x * wf).clamp(0.0, wf),
        right_x: (max_x * wf).clamp((min_x * wf + 8.0).min(wf), wf),
        surface_y: (max_y * hf).clamp(4.0, hf - 2.0),
    }
}

fn picture_size(project: &Project, output: &str) -> (u32, u32) {
    let (w, h) = project
        .output(output)
        .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
    let long = w.max(h);
    let to = long.min(LONG_SIDE);
    let side = |v: u32| (u64::from(v) * u64::from(to) / u64::from(long)).max(16) as u32;
    (side(w), side(h))
}

fn people_mask(vision: Option<&Arc<VisionShared>>, output: &str) -> Option<Arc<Gray>> {
    let vision = vision?;
    let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
    seen.shadows.get(output).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::glass_ball::apply_glass_ball;
    use lumap_core::project::demo_project;

    #[test]
    fn glass_balls_sync_attaches_live_frame_source_and_renders() {
        let mut editor = Editor::new(demo_project(), None);
        let id = apply_glass_ball(&mut editor, "logo")
            .unwrap_or_else(|| panic!("expected glass ball source id"));
        let mut balls = GlassBalls::default();
        balls.sync(&mut editor, None, &LiveSignals::default(), Instant::now());
        editor.sources.set_time(0.0);
        editor.poll_sources_now(false);
        let first = editor
            .sources
            .frame(&id)
            .unwrap_or_else(|| panic!("expected live glass ball frame"));
        assert!(first.rgba.chunks_exact(4).any(|p| p[3] > 0));
    }
}
