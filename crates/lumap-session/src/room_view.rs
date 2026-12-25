//! Designing on the room as the camera sees it, in the editor.
//!
//! A `room_view` source lays its content over the camera's picture of the room; each scanned
//! projector shows its share through its scan (`lumap_vision::room_view`). This keeps the
//! show's sources fed: each scanned output's mesh, rebuilt when its scan changes, and a picture
//! for every `room_edges` source once its projector's scan is in. [`lay_over_room`] puts a
//! piece of content over the whole room in one step.

use super::room::fields::fields_for;
use super::room::whole::{
    read_hidden_strip, surface_outline, HiddenStripSettings, StripColour, StripWhere,
};
use super::scan::ScanData;
use super::Editor;
use lumap_core::project::{BlendMode, CameraRole, Crop, Fit, Project, Source, SourceKind, Surface};
use lumap_core::warp::WarpKind;
use lumap_sources::room_edges::RoomEdgesSource;
use lumap_sources::{AudioPulse, Frame, FrameSource, StaticSource};
use lumap_vision::correspondence::ProjectorMap;
use lumap_vision::room_fields::{distance, Distance, Field};
use lumap_vision::{Gray, Rgba};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Picks the `AudienceView` auxiliary scan when present ("Looks right from here"), falling back
/// to the Main camera's map so whole-room content lines up perfectly from the audience camera spot.
#[must_use]
pub fn preferred_room_view(
    scan: &ScanData,
) -> (
    &ProjectorMap,
    lumap_vision::depth::Steps,
    u32,
    u32,
    Option<&str>,
) {
    let mut audience: Vec<(&String, &super::scan::multicam::AuxScanView)> = scan
        .views
        .iter()
        .filter(|(_, v)| v.role == CameraRole::AudienceView)
        .collect();
    audience.sort_by(|a, b| a.0.cmp(b.0));
    if let Some((id, aux)) = audience.into_iter().next() {
        return (
            &aux.map,
            lumap_vision::depth::steps(&aux.corr),
            aux.corr.cam_w,
            aux.corr.cam_h,
            Some(id.as_str()),
        );
    }
    (
        &scan.map,
        scan.steps.clone(),
        scan.corr.cam_w,
        scan.corr.cam_h,
        None,
    )
}

/// Resolves the preferred camera view for a room scan, honoring any linked `Project::viewpoints`
/// camera slot before falling back to [`preferred_room_view`].
#[must_use]
pub fn preferred_room_view_for<'a>(
    scan: &'a ScanData,
    viewpoints: &[lumap_core::illusion::IllusionViewpoint],
) -> (
    &'a ProjectorMap,
    lumap_vision::depth::Steps,
    u32,
    u32,
    Option<&'a str>,
) {
    for vp in viewpoints {
        if let Some(cam_id) = &vp.camera_id {
            if let Some((id, aux)) = scan.views.get_key_value(cam_id) {
                return (
                    &aux.map,
                    lumap_vision::depth::steps(&aux.corr),
                    aux.corr.cam_w,
                    aux.corr.cam_h,
                    Some(id.as_str()),
                );
            }
        }
    }
    preferred_room_view(scan)
}

/// Returns `(camera_id, white_photo)` for the active Audience camera view when present (used by the
/// editor preview and phone remote).
#[must_use]
pub fn audience_preview_photo(scan: &ScanData) -> Option<(&str, &Gray)> {
    let mut audience: Vec<(&String, &super::scan::multicam::AuxScanView)> = scan
        .views
        .iter()
        .filter(|(_, v)| v.role == CameraRole::AudienceView)
        .collect();
    audience.sort_by(|a, b| a.0.cmp(b.0));
    audience
        .into_iter()
        .next()
        .map(|(id, aux)| (id.as_str(), &aux.white))
}

/// A source handed to the editor's sources with a token: while the show's sources keep it,
/// the token's count says so.
struct Held {
    inner: Box<dyn FrameSource>,
    _alive: Arc<()>,
}

impl FrameSource for Held {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.inner.frame(t)
    }
    fn is_live(&self) -> bool {
        self.inner.is_live()
    }
    fn rests(&self) -> bool {
        self.inner.rests()
    }
    fn rest(&mut self, t: f64) {
        self.inner.rest(t);
    }
    fn set_playback(&mut self, playback: &lumap_core::project::Playback) {
        self.inner.set_playback(playback);
    }
    fn set_audio_pulse(&mut self, pulse: AudioPulse) {
        self.inner.set_audio_pulse(pulse);
    }
    fn set_hour(&mut self, hour: Option<lumap_sources::ShowHour>) {
        self.inner.set_hour(hour);
    }
    fn set_light_room(&mut self, room: lumap_sources::light_shapes::LightRoom) {
        self.inner.set_light_room(room);
    }
    fn configure(&mut self, kind: &SourceKind) {
        self.inner.configure(kind);
    }
    fn configure_project(&mut self, project: &Project) {
        self.inner.configure_project(project);
    }
}

/// Shared inputs handed to a live Hidden Strip Lights source each frame.
#[derive(Debug, Clone, PartialEq)]
pub struct StripInputs {
    /// Current user settings (`Where`, `Reach`, `Colour`, `Gap`, colours, audio).
    pub settings: HiddenStripSettings,
    /// Closed normalized `[0, 1]^2` outline of the target surface.
    pub outline: Vec<[f32; 2]>,
    /// Target projector resolution in pixels (`[w, h]`).
    pub output_size: (u32, u32),
    /// Frame buffer size `(w, h)` this source renders at.
    pub frame_size: (u32, u32),
    /// Optional `RoomFields::unreached_mask` at `frame_size`.
    pub unreached: Option<Arc<Field>>,
    /// Average RGB sampled from what the target surface is showing.
    pub sampled_rgb: [f32; 3],
}

/// Warm white LED strip RGB (`~2900 K`).
const WARM_WHITE_RGB: [f32; 3] = [1.0, 0.82, 0.58];

/// Average RGB colour of a frame (ignoring transparent pixels), falling back to warm white
/// when empty or completely black.
#[must_use]
pub fn average_frame_colour(frame: &Frame) -> [f32; 3] {
    let total_px = (frame.width as usize) * (frame.height as usize);
    if total_px == 0 || frame.rgba.len() < total_px * 4 {
        return WARM_WHITE_RGB;
    }
    let step = (total_px / 256).max(1);
    let (mut r, mut g, mut b, mut w) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for idx in (0..total_px).step_by(step) {
        let off = idx * 4;
        let a = f64::from(frame.rgba[off + 3]) / 255.0;
        if a > 0.01 {
            r += f64::from(frame.rgba[off]) / 255.0 * a;
            g += f64::from(frame.rgba[off + 1]) / 255.0 * a;
            b += f64::from(frame.rgba[off + 2]) / 255.0 * a;
            w += a;
        }
    }
    if w <= 0.0 {
        return WARM_WHITE_RGB;
    }
    let avg = [(r / w) as f32, (g / w) as f32, (b / w) as f32];
    if avg[0] + avg[1] + avg[2] < 0.01 {
        WARM_WHITE_RGB
    } else {
        avg
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn where_weight(mode: StripWhere, [gx, gy]: [f32; 2]) -> f32 {
    match mode {
        StripWhere::AllRound => 1.0,
        StripWhere::Under => smoothstep(-0.1, 0.35, gy),
        StripWhere::Above => smoothstep(-0.1, 0.35, -gy),
        StripWhere::Sides => smoothstep(0.15, 0.65, gx.abs()),
    }
}

/// Precomputed distance fields for a surface outline and its optional projector shadow.
#[derive(Clone)]
pub struct StripFields {
    frame_size: (u32, u32),
    surface_dt: Distance,
    effective_dt: Distance,
    extra_margin: Vec<f32>,
}

impl StripFields {
    /// Builds distance and shadow-compensation fields for `outline` at `frame_size`.
    #[must_use]
    pub fn build(
        frame_size: (u32, u32),
        outline: &[[f32; 2]],
        unreached: Option<&Field>,
        max_shadow_px: f32,
    ) -> Self {
        let (w, h) = (frame_size.0.max(2), frame_size.1.max(2));
        let surface_mask = Distance::polygon_mask(w, h, outline);
        let surface_dt = distance(&surface_mask);
        let (effective_dt, extra_margin) = if let Some(mask) = unreached {
            let combined = Distance::attach_shadow(&surface_mask, &surface_dt, mask, max_shadow_px);
            let combined_dt = distance(&combined);
            let extra = Distance::opposite_shadow_margin(
                &surface_dt,
                &combined_dt,
                &surface_mask,
                &combined,
            );
            (combined_dt, extra)
        } else {
            let len = (w as usize) * (h as usize);
            (surface_dt.clone(), vec![0.0; len])
        };
        Self {
            frame_size: (w, h),
            surface_dt,
            effective_dt,
            extra_margin,
        }
    }
}

/// Renders one frame of Hidden Strip Lights given precomputed `fields`, `inputs`, `pulse`, and `t`.
#[must_use]
pub fn render_hidden_strip_frame(
    fields: &StripFields,
    inputs: &StripInputs,
    pulse: AudioPulse,
    t: f64,
) -> Frame {
    let (w, h) = fields.frame_size;
    let sx = w as f32 / inputs.output_size.0.max(1) as f32;
    let sy = h as f32 / inputs.output_size.1.max(1) as f32;
    let px_scale = 0.5 * (sx + sy);
    let clean = inputs.settings.clone().sanitised();
    let gap = clean.gap_px * px_scale;
    let reach = clean.reach_px * px_scale;
    let (amp_swell, reach_swell) = if clean.audio_reactive {
        pulse.swell()
    } else {
        (1.0, 1.0)
    };
    let max_reach = reach * reach_swell;
    let n = (w as usize) * (h as usize);
    let mut rgba = vec![0u8; n * 4];
    for i in 0..n {
        let off = i * 4;
        rgba[off + 3] = 255;
        let d_surf = fields.surface_dt.dt.data[i];
        let d_eff = fields.effective_dt.dt.data[i];
        if d_surf <= 0.0 || d_eff <= 0.0 || d_surf >= max_reach {
            continue;
        }
        let margin = gap + fields.extra_margin[i];
        if d_eff <= margin {
            continue;
        }
        let start_from_surf = d_surf - (d_eff - margin);
        let span = max_reach - start_from_surf;
        if span <= 1e-4 {
            continue;
        }
        let u = ((d_eff - margin) / span).clamp(0.0, 1.0);
        if u >= 1.0 {
            continue;
        }
        let g = fields.effective_dt.grad.data[i];
        let dir_w = where_weight(clean.where_mode, g);
        if dir_w <= 0.0 {
            continue;
        }
        let falloff = (1.0 - u).powf(2.2);
        let intensity = (falloff * dir_w * amp_swell).clamp(0.0, 1.0);
        let rgb = match clean.colour_mode {
            StripColour::WarmWhite => WARM_WHITE_RGB,
            StripColour::TwoColours => {
                let angle = g[1].atan2(g[0]);
                let mix = 0.5 + 0.5 * (angle + t as f32 * 0.6).sin();
                [
                    clean.color_a[0] * (1.0 - mix) + clean.color_b[0] * mix,
                    clean.color_a[1] * (1.0 - mix) + clean.color_b[1] * mix,
                    clean.color_a[2] * (1.0 - mix) + clean.color_b[2] * mix,
                ]
            }
            StripColour::FromWhatItShows => inputs.sampled_rgb,
        };
        rgba[off] = (rgb[0].clamp(0.0, 1.0) * intensity * 255.0).round() as u8;
        rgba[off + 1] = (rgb[1].clamp(0.0, 1.0) * intensity * 255.0).round() as u8;
        rgba[off + 2] = (rgb[2].clamp(0.0, 1.0) * intensity * 255.0).round() as u8;
    }
    let img = Rgba {
        width: w,
        height: h,
        data: rgba,
    };
    Frame {
        width: img.width,
        height: img.height,
        rgba: img.data,
    }
}

type StripFieldsKey = (Vec<[f32; 2]>, (u32, u32), u32, usize);

/// Live [`FrameSource`] rendering Hidden Strip Lights behind a single mapped surface.
pub struct HiddenStripSource {
    shared: Arc<Mutex<StripInputs>>,
    last_inputs: Option<StripInputs>,
    last_fields_key: Option<StripFieldsKey>,
    fields: Option<StripFields>,
    pulse: AudioPulse,
    last_pulse: AudioPulse,
    last_t: Option<f64>,
    frame: Arc<Frame>,
}

impl HiddenStripSource {
    /// Creates a new Hidden Strip Lights source driven by `shared` inputs.
    #[must_use]
    pub fn new(shared: Arc<Mutex<StripInputs>>) -> Self {
        let initial = shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let (w, h) = (initial.frame_size.0.max(2), initial.frame_size.1.max(2));
        Self {
            shared,
            last_inputs: None,
            last_fields_key: None,
            fields: None,
            pulse: AudioPulse::QUIET,
            last_pulse: AudioPulse::QUIET,
            last_t: None,
            frame: Arc::new(Frame::solid(w, h, [0, 0, 0, 255])),
        }
    }

    fn ensure_rendered(&mut self, t: f64) {
        let inputs = self
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let animating = inputs.settings.colour_mode == StripColour::TwoColours;
        let t_moved = animating
            && self
                .last_t
                .is_none_or(|prev| (t - prev).abs() >= 1.0 / 30.0);
        let inputs_changed = self.last_inputs.as_ref() != Some(&inputs);
        let pulse_changed = inputs.settings.audio_reactive && self.pulse != self.last_pulse;
        if !inputs_changed && !t_moved && !pulse_changed && self.fields.is_some() {
            return;
        }
        let sx = inputs.frame_size.0.max(2) as f32 / inputs.output_size.0.max(1) as f32;
        let sy = inputs.frame_size.1.max(2) as f32 / inputs.output_size.1.max(1) as f32;
        let max_shadow_px = inputs.settings.reach_px * 0.5 * (sx + sy);
        let unreached_ptr = inputs
            .unreached
            .as_ref()
            .map_or(0usize, |u| Arc::as_ptr(u) as usize);
        let fields_key = (
            inputs.outline.clone(),
            inputs.frame_size,
            max_shadow_px.round() as u32,
            unreached_ptr,
        );
        if self.last_fields_key.as_ref() != Some(&fields_key) || self.fields.is_none() {
            self.fields = Some(StripFields::build(
                inputs.frame_size,
                &inputs.outline,
                inputs.unreached.as_deref(),
                max_shadow_px,
            ));
            self.last_fields_key = Some(fields_key);
        }
        if let Some(fields) = &self.fields {
            self.frame = Arc::new(render_hidden_strip_frame(fields, &inputs, self.pulse, t));
        }
        self.last_inputs = Some(inputs);
        self.last_pulse = self.pulse;
        self.last_t = Some(t);
    }
}

impl FrameSource for HiddenStripSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.ensure_rendered(t);
        Some(Arc::clone(&self.frame))
    }

    fn is_live(&self) -> bool {
        let inputs = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        inputs.settings.colour_mode != StripColour::WarmWhite
            || (inputs.settings.audio_reactive && !self.pulse.is_quiet())
    }

    fn rests(&self) -> bool {
        true
    }

    fn set_audio_pulse(&mut self, pulse: AudioPulse) {
        self.pulse = pulse.clamped();
    }
}

/// What has been handed to the editor's sources, so it is only done again when a scan or the
/// sources change.
#[derive(Default)]
pub struct RoomViews {
    /// The sources these were handed to.
    epoch: Option<u64>,
    /// By output: the scan its mesh was built from, and how many cells it drew and left out
    /// at depth steps.
    meshes: HashMap<String, (Arc<ScanData>, usize, usize)>,
    /// By room-edges source: the projector and scan its picture came from, and a token its
    /// live source holds, so a source the show's sources were gone through without touching
    /// is known to be still there.
    edges: HashMap<String, (String, Arc<ScanData>, Arc<()>)>,
    /// The edges found in each projector's scan.
    found: HashMap<String, (Arc<ScanData>, Arc<Gray>)>,
    /// Live Hidden Strip Lights sources, keyed by source id.
    strips: HashMap<String, (Arc<Mutex<StripInputs>>, Arc<()>)>,
}

impl RoomViews {
    /// Hands the editor's sources what its room views need now.
    pub fn sync(&mut self, editor: &mut Editor) {
        if self.epoch != Some(editor.sources_epoch) {
            self.meshes.clear();
            // A room-edges source that came through untouched still draws (it holds its
            // token) and keeps going; one that was opened again is attached anew below.
            self.edges
                .retain(|_, (_, _, alive)| Arc::strong_count(alive) > 1);
            self.strips
                .retain(|_, (_, alive)| Arc::strong_count(alive) > 1);
            self.epoch = Some(editor.sources_epoch);
        }
        let any_view = editor
            .project
            .sources
            .iter()
            .any(|s| matches!(s.kind, SourceKind::RoomView { .. }));
        let outputs: Vec<String> = editor
            .project
            .outputs
            .iter()
            .map(|o| o.id.clone())
            .collect();
        for output in &outputs {
            let scan = editor.scans.get(output).filter(|_| any_view);
            let current = self.meshes.get(output).map(|m| &m.0);
            match scan {
                Some(scan) if current.is_none_or(|c| !Arc::ptr_eq(c, &scan)) => {
                    let (map, steps, cw, ch, _) =
                        preferred_room_view_for(&scan, &editor.project.viewpoints);
                    let share = lumap_vision::room_view::mesh(map, &steps, cw, ch);
                    editor
                        .sources
                        .set_room_mesh(output, Some(Arc::new(share.mesh)));
                    self.meshes
                        .insert(output.clone(), (scan, share.cells, share.stepped));
                }
                Some(_) => {}
                None => {
                    if self.meshes.remove(output).is_some()
                        || editor.sources.room_mesh(output).is_some()
                    {
                        editor.sources.set_room_mesh(output, None);
                    }
                }
            }
        }
        self.meshes.retain(|o, _| outputs.contains(o));
        let wanted: Vec<(String, String, [f32; 4], f32)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::RoomEdges {
                    projector,
                    color,
                    speed,
                } => Some((s.id.clone(), projector.clone(), *color, *speed)),
                _ => None,
            })
            .collect();
        self.edges.retain(|id, _| wanted.iter().any(|w| &w.0 == id));
        for (id, projector, color, speed) in wanted {
            let scan = editor.scans.get(&projector);
            let had = self.edges.get(&id).is_some_and(|(p, s, _)| {
                *p == projector && scan.as_ref().is_some_and(|n| Arc::ptr_eq(s, n))
            });
            if had {
                continue;
            }
            let Some(scan) = scan else {
                if self.edges.remove(&id).is_some() {
                    editor.sources.insert(
                        id,
                        Box::new(StaticSource(Arc::new(Frame::solid(16, 16, [0, 0, 0, 0])))),
                    );
                }
                continue;
            };
            let lines = self.lines(&projector, &scan);
            let alive = Arc::new(());
            editor.sources.insert(
                id.clone(),
                Box::new(Held {
                    inner: Box::new(RoomEdgesSource::new(
                        lines.width,
                        lines.height,
                        &lines.data,
                        color,
                        speed,
                    )),
                    _alive: Arc::clone(&alive),
                }),
            );
            self.edges.insert(id, (projector, scan, alive));
        }
        self.found
            .retain(|p, _| self.edges.values().any(|(q, _, _)| q == p));
        self.sync_hidden_strips(editor);
    }

    fn sync_hidden_strips(&mut self, editor: &mut Editor) {
        let strip_ids: Vec<(String, HiddenStripSettings)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| {
                read_hidden_strip(&editor.project, &s.id).map(|cfg| (s.id.clone(), cfg))
            })
            .collect();
        self.strips
            .retain(|id, _| strip_ids.iter().any(|(sid, _)| sid == id));
        for (id, settings) in strip_ids {
            let Some(target) = editor.project.surface(&settings.target_surface) else {
                // Nothing to glow behind: the lights go out rather than stay where it was.
                if self.strips.remove(&id).is_some() {
                    let dark = Arc::new(Frame::solid(16, 16, [0; 4]));
                    editor.sources.insert(id, Box::new(StaticSource(dark)));
                }
                continue;
            };
            let output_id = target.output.clone();
            let outline = surface_outline(&target.warp);
            let output_size = editor
                .project
                .output(&output_id)
                .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
            let scan = editor.scans.get(&output_id);
            let frame_size = scan.as_ref().map_or((640, 360), |s| {
                ((s.corr.proj_w / 3).max(64), (s.corr.proj_h / 3).max(36))
            });
            let unreached = scan
                .as_ref()
                .map(|s| Arc::new(fields_for(s, frame_size).unreached_mask.clone()));
            let sampled_rgb = if settings.colour_mode == StripColour::FromWhatItShows {
                editor
                    .sources
                    .frame(&target.source)
                    .map_or(WARM_WHITE_RGB, |f| average_frame_colour(f))
            } else {
                WARM_WHITE_RGB
            };
            let next_inputs = StripInputs {
                settings,
                outline,
                output_size,
                frame_size,
                unreached,
                sampled_rgb,
            };
            if let Some((shared, _)) = self.strips.get(&id) {
                let mut guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
                if *guard != next_inputs {
                    *guard = next_inputs;
                }
            } else {
                let shared = Arc::new(Mutex::new(next_inputs));
                let alive = Arc::new(());
                editor.sources.insert(
                    id.clone(),
                    Box::new(Held {
                        inner: Box::new(HiddenStripSource::new(Arc::clone(&shared))),
                        _alive: Arc::clone(&alive),
                    }),
                );
                self.strips.insert(id, (shared, alive));
            }
        }
    }

    /// The edges in a projector's scan, found once per scan.
    fn lines(&mut self, projector: &str, scan: &Arc<ScanData>) -> Arc<Gray> {
        if let Some((s, g)) = self.found.get(projector) {
            if Arc::ptr_eq(s, scan) {
                return Arc::clone(g);
            }
        }
        // The dark photo alone shows next to nothing in a dark room: the lit photo's edges
        // and the room's depth steps count too.
        let g = Arc::new(lumap_vision::room_view::blended_edges(
            &scan.black,
            &scan.edges,
            &scan.corr,
            &scan.steps,
        ));
        self.found
            .insert(projector.to_string(), (Arc::clone(scan), Arc::clone(&g)));
        g
    }

    /// How many cells output `output`'s share of the room view draws and how many it leaves
    /// out at depth steps, once its scan is in.
    pub fn cells(&self, output: &str) -> Option<(usize, usize)> {
        self.meshes.get(output).map(|m| (m.1, m.2))
    }
}

/// The room view that shows `content` over the room now, if one does.
pub fn laid_over_room(editor: &Editor, content: &str) -> Option<String> {
    let view = editor
        .project
        .sources
        .iter()
        .find(|s| matches!(&s.kind, SourceKind::RoomView { content: c } if c == content))?;
    let shown = editor.project.surfaces.iter().any(|s| s.source == view.id);
    shown.then(|| view.id.clone())
}

/// Takes the room view of `content` off every projector, as one undo step. False when none was
/// on, and while the show runs.
pub fn take_off_room(editor: &mut Editor, content: &str) -> bool {
    let Some(view) = laid_over_room(editor, content) else {
        return false;
    };
    let done = editor.edit_named(format!("Take {content} off the room"), |p| {
        p.surfaces.retain(|s| s.source != view);
        if !p.source_in_use(&view) {
            p.sources.retain(|s| s.id != view);
        }
        p.prune_groups();
    });
    if done {
        editor.status = format!("{content} is off the room. Undo brings it back.");
    }
    done
}

/// Lays `content` over the whole room: a room view of it (the one the show has, or a new one)
/// and a surface showing it on every projector with a scan that has none yet. One undo step.
/// Returns the room view's id.
pub fn lay_over_room(editor: &mut Editor, content: &str) -> Result<String, String> {
    match editor.project.source(content).map(|s| &s.kind) {
        None => return Err(format!("there is no content called {content:?}")),
        Some(SourceKind::RoomView { .. }) => {
            return Err(format!("{content} is a room view already"));
        }
        Some(_) => {}
    }
    let scanned: Vec<String> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.scan.is_some())
        .map(|o| o.id.clone())
        .collect();
    if scanned.is_empty() {
        return Err("Scan the room in Rig first: a room view draws through the scans.".into());
    }
    let existing = editor
        .project
        .sources
        .iter()
        .find(|s| matches!(&s.kind, SourceKind::RoomView { content: c } if c == content))
        .map(|s| s.id.clone());
    let view = existing
        .clone()
        .unwrap_or_else(|| editor.fresh_id(&format!("room-{content}")));
    let mut surfaces = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for output in &scanned {
        let shown = editor
            .project
            .surfaces
            .iter()
            .any(|s| s.output == *output && s.source == view);
        if shown {
            continue;
        }
        let mut id = editor.fresh_id(&format!("{view}-{output}"));
        let mut n = 2;
        while taken.contains(&id) {
            id = editor.fresh_id(&format!("{view}-{output}-{n}"));
            n += 1;
        }
        taken.push(id.clone());
        surfaces.push((id, output.clone()));
    }
    if existing.is_some() && surfaces.is_empty() {
        return Ok(view);
    }
    let content = content.to_string();
    let new_view = view.clone();
    let added = surfaces.len();
    editor.edit(move |p| {
        if existing.is_none() {
            p.sources.push(Source {
                id: new_view.clone(),
                kind: SourceKind::RoomView { content },
            });
        }
        let top = p.surfaces.iter().map(|s| s.z).max().unwrap_or(0);
        for (k, (id, output)) in surfaces.into_iter().enumerate() {
            p.surfaces.push(Surface {
                id,
                output,
                source: new_view.clone(),
                z: top + 1 + k as i32,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: BlendMode::Normal,
                crop: Crop::default(),
                fit: Fit::default(),
                warp: WarpKind::default(),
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
    editor.reload_sources();
    editor.status = format!(
        "{view} laid over the room on {added} projector{}",
        if added == 1 { "" } else { "s" }
    );
    Ok(view)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    fn scanned_demo() -> Editor {
        let mut p = demo_project();
        p.outputs[0].scan = Some("demo.scan/left".into());
        p.outputs[1].scan = Some("demo.scan/right".into());
        Editor::new(p, None)
    }

    #[test]
    fn content_is_laid_over_every_scanned_projector_in_one_step() {
        let mut e = scanned_demo();
        let before = e.project.surfaces.len();
        let view = lay_over_room(&mut e, "grid").unwrap();
        assert_eq!(view, "room-grid");
        assert_eq!(
            e.project.source(&view).map(|s| &s.kind),
            Some(&SourceKind::RoomView {
                content: "grid".into()
            })
        );
        let on: Vec<&str> = e
            .project
            .surfaces
            .iter()
            .filter(|s| s.source == view)
            .map(|s| s.output.as_str())
            .collect();
        assert_eq!(on, ["left", "right"]);
        assert_eq!(e.project.surfaces.len(), before + 2);
        assert!(e.project.is_valid(), "{:?}", e.project.validate());
        assert!(e.project.source_in_use("grid"), "the room view shows it");
        // Again: nothing new.
        assert_eq!(lay_over_room(&mut e, "grid").unwrap(), view);
        assert_eq!(e.project.surfaces.len(), before + 2);
        // One undo takes it all away.
        e.undo();
        assert!(e.project.source(&view).is_none());
        assert_eq!(e.project.surfaces.len(), before);
    }

    #[test]
    fn a_room_view_needs_content_and_a_scan() {
        let mut e = scanned_demo();
        assert!(lay_over_room(&mut e, "nothing").is_err());
        let view = lay_over_room(&mut e, "grid").unwrap();
        assert!(
            lay_over_room(&mut e, &view).is_err(),
            "not a room view of a room view"
        );
        let mut plain = Editor::new(demo_project(), None);
        let err = lay_over_room(&mut plain, "grid").unwrap_err();
        assert!(err.contains("Scan the room"), "{err}");
    }

    #[test]
    fn without_scans_nothing_is_handed_over() {
        let mut e = scanned_demo();
        lay_over_room(&mut e, "grid").unwrap();
        e.add_source(SourceKind::RoomEdges {
            projector: "left".into(),
            color: [1.0; 4],
            speed: 1.0,
        });
        let mut views = RoomViews::default();
        views.sync(&mut e);
        assert!(e.sources.room_mesh("left").is_none());
        assert_eq!(views.cells("left"), None);
        assert_eq!(e.sources.frame("room-edges").map(|f| f.width), Some(16));
    }

    #[test]
    fn a_scan_gives_its_output_a_mesh_and_its_edges_a_picture_once() {
        let mut e = scanned_demo();
        lay_over_room(&mut e, "grid").unwrap();
        let edges = e.add_source(SourceKind::RoomEdges {
            projector: "left".into(),
            color: [1.0; 4],
            speed: 1.0,
        });
        e.scans.put(crate::scan::leaning_scan("left"));
        let mut views = RoomViews::default();
        views.sync(&mut e);
        let mesh = Arc::clone(e.sources.room_mesh("left").unwrap());
        assert!(mesh.is_well_formed() && !mesh.indices.is_empty());
        assert!(e.sources.room_mesh("right").is_none(), "no scan there");
        let (cells, stepped) = views.cells("left").unwrap();
        assert!(cells > 100, "{cells}");
        assert_eq!(stepped, 0, "a flat wall");
        e.sources.poll();
        assert_eq!(
            e.sources.frame(&edges).map(|f| (f.width, f.height)),
            Some((160, 90))
        );
        // Nothing changed: nothing is made again.
        views.sync(&mut e);
        assert!(Arc::ptr_eq(&mesh, e.sources.room_mesh("left").unwrap()));
        // An unrelated reload leaves the running edges source alone: its picture is still
        // the one it drew, not taken away by a new source put in its place.
        let drawn = Arc::clone(e.sources.frame(&edges).unwrap());
        e.reload_sources();
        views.sync(&mut e);
        let kept = e.sources.frame(&edges).unwrap();
        assert!(Arc::ptr_eq(&drawn, kept));
        // Incremental source reloads keep existing room meshes intact; clearing one re-feeds it.
        e.reload_sources();
        assert!(e.sources.room_mesh("left").is_some());
        e.sources.set_room_mesh("left", None);
        e.reload_sources();
        assert!(e.sources.room_mesh("left").is_none());
        views.sync(&mut e);
        assert!(e.sources.room_mesh("left").is_some());
        // Its projector changed to one without a scan: it goes back to nothing.
        e.edit_source(&edges, |k| {
            if let SourceKind::RoomEdges { projector, .. } = k {
                *projector = "right".into();
            }
        });
        views.sync(&mut e);
        e.sources.poll();
        assert_eq!(e.sources.frame(&edges).map(|f| f.width), Some(16));
        // No room view left: the mesh is taken back.
        e.edit(|p| {
            p.surfaces.retain(|s| !s.source.starts_with("room-grid"));
            p.sources.retain(|s| s.id != "room-grid");
        });
        views.sync(&mut e);
        assert!(e.sources.room_mesh("left").is_none());
    }

    #[test]
    fn audience_view_builds_anamorphic_room_mesh_from_audience_camera() {
        use super::super::scan::multicam::AuxScanView;
        use super::super::scan::ScanInfo;
        use lumap_vision::correspondence::Correspondence;

        let mut e = scanned_demo();
        lay_over_room(&mut e, "grid").unwrap();

        let mut scan = crate::scan::leaning_scan("left");
        let (pw, ph) = (scan.corr.proj_w, scan.corr.proj_h);
        // Audience camera sits off-axis: only the middle vertical slice maps straight, shifted +4 px.
        let (acw, ach) = (32u32, 24u32);
        let mut aproj = vec![[f32::NAN, f32::NAN]; (acw * ach) as usize];
        let aconf = vec![240u8; (acw * ach) as usize];
        for cy in 0..ach {
            for cx in 0..acw {
                let px = (f64::from(cx) / f64::from(acw)) * f64::from(pw);
                let py = (f64::from(cy) / f64::from(ach)) * f64::from(ph);
                aproj[(cy * acw + cx) as usize] = [px as f32, py as f32];
            }
        }
        let aux_corr = Correspondence {
            cam_w: acw,
            cam_h: ach,
            proj_w: pw,
            proj_h: ph,
            proj: aproj,
            confidence: aconf,
            band: Vec::new(),
        };
        let aux_map = aux_corr.invert();
        scan.views.insert(
            "sofa".into(),
            AuxScanView {
                camera_id: "sofa".into(),
                camera_name: "Sofa Camera".into(),
                role: CameraRole::AudienceView,
                corr: aux_corr,
                map: aux_map,
                white: Gray::from_fn(acw, ach, |x, _| (x * 6).min(255) as u8),
                black: Gray::from_fn(acw, ach, |_, _| 10),
                stats: ScanInfo {
                    camera: "Sofa Camera".into(),
                    ..scan.stats.clone()
                },
                lag_ms: 150,
            },
        );
        e.scans.put(scan);

        let loaded = e.scans.get("left").unwrap();
        let (_, _, vw, vh, picked) = preferred_room_view(&loaded);
        assert_eq!(picked, Some("sofa"));
        assert_eq!((vw, vh), (acw, ach));
        let (prev_id, prev_photo) = audience_preview_photo(&loaded).unwrap();
        assert_eq!(prev_id, "sofa");
        assert_eq!((prev_photo.width, prev_photo.height), (acw, ach));

        let mut views = RoomViews::default();
        views.sync(&mut e);
        let mesh = e.sources.room_mesh("left").unwrap();
        assert!(mesh.is_well_formed() && !mesh.indices.is_empty());

        // Render via software renderer to verify anamorphic whole-room output produces non-empty frame.
        e.sources.poll();
        let scene = lumap_render::scene::Scene::build(&e.project, "left", &e.sources, 2).unwrap();
        let rendered = lumap_render::software::render_at(&scene, 160, 90);
        assert!(rendered
            .as_raw()
            .chunks_exact(4)
            .any(|px| px[0] > 0 || px[1] > 0));
    }
}
