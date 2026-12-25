//! A render-ready description of one output.

use crate::mask_raster::{
    fit_mask_budget, surface_mask_size, MASK_BUDGET_BYTES, MASK_DRAG_RESOLUTION,
};
pub use crate::mask_raster::{MaskRaster, MASK_RESOLUTION};
use crate::tile::FinishTile;
use lumap_core::blend::EdgeBlend;
use lumap_core::geom::Vec2;
use lumap_core::project::turns::Turn;
use lumap_core::project::{
    BlendMode, ColorAdjust, Crop, Overlay, PictureEdge, Project, SourceKind, Surface,
};
use lumap_core::warp::{Quad, Warp, WarpError, WarpKind, WarpMesh};
use lumap_sources::{Frame, SourceSet};
use std::sync::{Arc, OnceLock};

#[path = "night_filter.rs"]
pub mod night_filter;
#[path = "quiet_hold.rs"]
mod quiet_hold;

/// Default subdivision per Bezier patch.
pub const DEFAULT_MESH_DENSITY: u32 = 16;

/// Errors from building a scene.
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    /// The output id does not exist.
    #[error("unknown output {0:?}")]
    UnknownOutput(String),
    /// A warp could not be tessellated. A surface's own bad warp no longer fails the scene
    /// (that surface is left out); this is kept for the full-frame mesh.
    #[error("surface {0:?}: {1}")]
    Warp(String, WarpError),
}

/// One surface, ready to draw.
#[derive(Debug, Clone)]
pub struct SurfaceDraw {
    /// Surface id, for diagnostics.
    pub id: String,
    /// Tessellated warp; for a room view, the projector's share of the camera's picture.
    pub mesh: Arc<WarpMesh>,
    /// Source pixels.
    pub frame: Arc<Frame>,
    /// Source id, so a renderer can cache textures per source.
    pub source_id: String,
    /// Opacity in `[0,1]`.
    pub opacity: f64,
    /// Colour scale in `[0,1]`: the surface's level.
    pub level: f64,
    /// What each channel of the picture is multiplied by, as the picture is encoded and before
    /// it is decoded to light, so a half is the same half on an output that mixes in linear
    /// light. All 1 but for an ambient scene the night dims ([`Scene::lay_night_on_ambient`]).
    pub tint: [f64; 3],
    /// Compositing mode.
    pub blend_mode: BlendMode,
    /// Source crop.
    pub crop: Crop,
    /// In place of `crop`: the surface's (u, v, 1) to its source's (x w, y w, w), row by row,
    /// so a source quad is drawn in perspective.
    pub source_map: Option<[f64; 9]>,
    /// Where the picture ends inside `crop`, when it is shown whole with bars beside it
    /// ([`SurfaceDraw::bars_are_black`]). `None` for a picture that covers the surface.
    pub edge: Option<PictureEdge>,
    /// Mask coverage.
    pub mask: Arc<MaskRaster>,
}

/// Where light is kept off people in the projector's beam ("eye-safe beam dimming"): one
/// byte per pixel across the output, 0 lets the light through, 255 turns it off, and values
/// between dim it in proportion (a feathered edge). Applied last, after the post pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamRaster {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height` bytes, row by row.
    pub data: Vec<u8>,
}

impl BeamRaster {
    /// A raster `width` by `height` from its bytes, `None` when they do not fill it.
    #[must_use]
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && data.len() == width as usize * height as usize).then_some(
            Self {
                width,
                height,
                data,
            },
        )
    }

    /// How much light gets through at normalised `(x, y)`: 1 clear, 0 dimmed to black. The
    /// nearest pixel, as the GPU loads it.
    #[must_use]
    pub fn pass(&self, x: f64, y: f64) -> f64 {
        if self.width == 0 || self.height == 0 {
            return 1.0;
        }
        let ix = ((x * f64::from(self.width)).floor() as i64).clamp(0, i64::from(self.width) - 1);
        let iy = ((y * f64::from(self.height)).floor() as i64).clamp(0, i64::from(self.height) - 1);
        let v = self
            .data
            .get(iy as usize * self.width as usize + ix as usize)
            .copied()
            .unwrap_or(0);
        1.0 - f64::from(v) / 255.0
    }
}

/// Post-processing applied to the composited output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Post {
    /// Edge blend.
    pub blend: EdgeBlend,
    /// Colour adjustments.
    pub color: ColorAdjust,
    /// Master brightness.
    pub master: f64,
    /// Blackout.
    pub blackout: bool,
}

impl Post {
    /// The post pass of `output`: its blend and colour, the project's master and blackout,
    /// the night filter, and the sharpening held to the range both renderers draw.
    fn for_output(project: &Project, output: &lumap_core::project::Output) -> Self {
        let mut post = Post {
            blend: output.blend,
            color: output.color,
            master: project.master,
            blackout: project.blackout,
        };
        if project.night_mode.enabled {
            let clean = project.night_mode.sanitised();
            night_filter::apply_night_to_post(&mut post, clean.warmth, clean.max_luminance);
        }
        post.color.sharpen = post.sharpen();
        post
    }

    /// The sharpening both renderers apply: the colour's `sharpen` held to `0..=2`, and none
    /// for a number that is not finite. A project file can hold any number; live writes are
    /// already held to the same range.
    #[must_use]
    pub fn sharpen(&self) -> f64 {
        let amount = self.color.sharpen;
        if amount.is_finite() {
            amount.clamp(0.0, 2.0)
        } else {
            0.0
        }
    }

    /// Final multiplier and transfer applied to a composited colour at normalised `(x, y)`.
    ///
    /// Order: contrast, brightness, output gamma, edge blend, master, blackout. Both renderers
    /// implement exactly this sequence.
    pub fn apply(&self, rgb: [f64; 3], x: f64, y: f64) -> [f64; 3] {
        if self.blackout {
            return [0.0; 3];
        }
        let factor = self.blend.encoded_factor(x, y) * self.master.clamp(0.0, 1.0);
        let c = self.color;
        [0, 1, 2].map(|i| {
            let v = ((rgb[i] - 0.5) * c.contrast + 0.5).clamp(0.0, 1.0);
            let gain = if c.gain[i].is_finite() {
                c.gain[i].clamp(0.0, 2.0)
            } else {
                1.0
            };
            let v = (v * c.brightness * gain).clamp(0.0, 1.0);
            let v = if (c.gamma - 1.0).abs() < 1e-9 {
                v
            } else {
                v.powf(1.0 / c.gamma.max(1e-3))
            };
            (v * factor).clamp(0.0, 1.0)
        })
    }
}

/// Remembers rasterised masks, tessellated warps, `source_quad` homographies, and generated
/// overlays per surface/size so unchanged geometry costs nothing per frame.
#[derive(Debug, Default)]
pub struct MaskCache {
    entries: std::collections::HashMap<
        String,
        (Vec<lumap_core::mask::Mask>, (u32, u32), Arc<MaskRaster>),
    >,
    warps: std::collections::HashMap<String, (WarpKind, u32, Arc<WarpMesh>)>,
    source_maps: std::collections::HashMap<String, ([Vec2; 4], [f64; 9])>,
    overlays: std::collections::HashMap<(Overlay, u32, u32), Arc<Frame>>,
    /// Surfaces whose warp would not tessellate and that the log has been told of, so a bad
    /// corner held for a whole show is said once, and again after it has drawn in between.
    warp_failed: std::collections::HashSet<String>,
    dragging: bool,
}

impl MaskCache {
    /// Caps newly rasterised masks at [`MASK_DRAG_RESOLUTION`] while dragging a handle.
    pub fn set_dragging(&mut self, dragging: bool) {
        self.dragging = dragging;
    }

    /// True when interactive drag capping is active.
    #[must_use]
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Returns the overlay frame at `width × height`, generating it once.
    pub fn overlay(&mut self, kind: Overlay, width: u32, height: u32) -> Arc<Frame> {
        Arc::clone(
            self.overlays
                .entry((kind, width, height))
                .or_insert_with(|| Arc::new(lumap_sources::overlay::generate(kind, width, height))),
        )
    }

    /// Returns the raster for `masks` at [`MASK_RESOLUTION`], rasterising only when changed.
    pub fn get(&mut self, surface_id: &str, masks: &[lumap_core::mask::Mask]) -> Arc<MaskRaster> {
        self.get_sized(surface_id, masks, (MASK_RESOLUTION, MASK_RESOLUTION))
    }

    /// Returns the raster for `masks` at `target` `(width, height)` (capped during drag),
    /// rasterising only when the masks or effective size changed since last time.
    pub fn get_sized(
        &mut self,
        surface_id: &str,
        masks: &[lumap_core::mask::Mask],
        target: (u32, u32),
    ) -> Arc<MaskRaster> {
        if masks.is_empty() {
            self.entries.remove(surface_id);
            return MaskRaster::shared_unit_full();
        }
        let size = if self.dragging {
            (
                target.0.clamp(1, MASK_DRAG_RESOLUTION),
                target.1.clamp(1, MASK_DRAG_RESOLUTION),
            )
        } else {
            (target.0.max(1), target.1.max(1))
        };
        if let Some((cached_masks, cached_size, raster)) = self.entries.get(surface_id) {
            if *cached_size == size && cached_masks.as_slice() == masks {
                return Arc::clone(raster);
            }
        }
        let raster = Arc::new(MaskRaster::from_masks_sized(masks, size.0, size.1));
        self.entries.insert(
            surface_id.to_string(),
            (masks.to_vec(), size, Arc::clone(&raster)),
        );
        raster
    }

    /// Returns the tessellated mesh for `warp` at `density`, caching by surface id.
    pub fn warp(
        &mut self,
        surface_id: &str,
        warp: &WarpKind,
        density: u32,
    ) -> Result<Arc<WarpMesh>, WarpError> {
        if let Some((cached_warp, cached_density, mesh)) = self.warps.get(surface_id) {
            if cached_density == &density && cached_warp == warp {
                return Ok(Arc::clone(mesh));
            }
        }
        let mesh = Arc::new(warp.tessellate(density)?);
        self.warps.insert(
            surface_id.to_string(),
            (warp.clone(), density, Arc::clone(&mesh)),
        );
        Ok(mesh)
    }

    /// [`MaskCache::warp`] for a surface to be drawn: `None` when its shape cannot be warped,
    /// told to the log once until it has drawn again.
    fn surface_warp(
        &mut self,
        surface_id: &str,
        warp: &WarpKind,
        density: u32,
    ) -> Option<Arc<WarpMesh>> {
        match self.warp(surface_id, warp, density) {
            Ok(mesh) => {
                self.warp_failed.remove(surface_id);
                Some(mesh)
            }
            Err(e) => {
                if self.warp_failed.insert(surface_id.to_string()) {
                    log::warn!(
                        "surface {surface_id:?} is not drawn: its shape cannot be warped ({e})"
                    );
                }
                None
            }
        }
    }

    /// Returns the cached `unit_square_to(quad)` matrix for `surface_id`.
    pub fn source_map(&mut self, surface_id: &str, quad: [Vec2; 4]) -> Option<[f64; 9]> {
        if let Some((cached_quad, matrix)) = self.source_maps.get(surface_id) {
            if cached_quad == &quad {
                return Some(*matrix);
            }
        }
        let m = lumap_core::geom::Homography::unit_square_to(quad)
            .ok()?
            .matrix()
            .0;
        self.source_maps.insert(surface_id.to_string(), (quad, m));
        Some(m)
    }

    /// Shared unit-quad full-frame mesh used by overlays.
    pub fn full_frame_mesh(&self) -> Result<Arc<WarpMesh>, WarpError> {
        static FULL: OnceLock<Option<Arc<WarpMesh>>> = OnceLock::new();
        FULL.get_or_init(|| Quad::full_frame().tessellate(1).ok().map(Arc::new))
            .as_ref()
            .map(Arc::clone)
            .ok_or_else(|| {
                Quad::full_frame().tessellate(1).err().unwrap_or_else(|| {
                    WarpError::from(lumap_core::geom::HomographyError::Degenerate)
                })
            })
    }

    /// Prunes cached surface entries no longer matched by `keep`.
    pub fn retain_surfaces(&mut self, keep: impl Fn(&str) -> bool) {
        self.entries.retain(|id, _| keep(id));
        self.warps.retain(|id, _| keep(id));
        self.source_maps.retain(|id, _| keep(id));
    }

    /// Clears all cached masks, warps, homographies, and overlays.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.warps.clear();
        self.source_maps.clear();
        self.overlays.clear();
    }

    /// Number of surfaces remembered.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when nothing is cached.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Everything needed to render one output.
#[derive(Debug, Clone)]
pub struct Scene {
    /// Output id.
    pub output_id: String,
    /// Output pixel size.
    pub width: u32,
    /// Output pixel size.
    pub height: u32,
    /// Surfaces in draw order.
    pub draws: Vec<SurfaceDraw>,
    /// Post-processing.
    pub post: Post,
    /// Where a side camera sees somebody in the beam, dimmed after the post pass; `None`
    /// dims nothing.
    pub beam: Option<Arc<BeamRaster>>,
    /// The finishing tile, when this build was given one; `None` changes nothing.
    pub tile: Option<Arc<FinishTile>>,
}

/// Whether two optional pictures are the same one, by identity.
pub(crate) fn same_arc<T>(a: Option<&Arc<T>>, b: Option<&Arc<T>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

impl SurfaceDraw {
    /// What the bars beside a picture are. On a surface laid over others they are black and as
    /// see-through as the nearest edge of the picture: solid beside a photo, nothing beside a
    /// drawing with a clear background. On one that is mixed into them (Add, Screen, Multiply)
    /// they are clear, and what is behind shows as if the surface ended where the picture does.
    #[must_use]
    pub fn bars_are_black(&self) -> bool {
        self.blend_mode == BlendMode::Normal
    }

    /// True when drawing `self` and `other` gives the same pixels. Frames and masks are
    /// compared by identity: the same `Arc` is the same picture, and a new one is taken to be
    /// new.
    #[must_use]
    pub fn same_picture(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.frame, &other.frame)
            && self.opacity.to_bits() == other.opacity.to_bits()
            && self.level.to_bits() == other.level.to_bits()
            && self.tint.map(f64::to_bits) == other.tint.map(f64::to_bits)
            && self.blend_mode == other.blend_mode
            && self.crop == other.crop
            && self.source_map == other.source_map
            && self.edge == other.edge
            && (Arc::ptr_eq(&self.mask, &other.mask) || self.mask == other.mask)
            && self.id == other.id
            && self.source_id == other.source_id
            && (Arc::ptr_eq(&self.mesh, &other.mesh) || *self.mesh == *other.mesh)
    }
}

impl Scene {
    /// True when the surfaces of `self` and `other` composite to the same picture, whatever
    /// the post pass then does to it.
    #[must_use]
    pub fn same_draws(&self, other: &Self) -> bool {
        self.post.color.linear_light == other.post.color.linear_light
            && self.draws.len() == other.draws.len()
            && self
                .draws
                .iter()
                .zip(&other.draws)
                .all(|(a, b)| a.same_picture(b))
    }

    /// True when the post pass, the beam dimming and the tile of `self` and `other` are the same.
    #[must_use]
    pub fn same_finish(&self, other: &Self) -> bool {
        self.post == other.post
            && same_arc(self.beam.as_ref(), other.beam.as_ref())
            && same_arc(self.tile.as_ref(), other.tile.as_ref())
    }

    /// The final colour at normalised `(x, y)` of a composited `rgb`: the post pass, then the
    /// beam dimming, then the tile. Both renderers implement exactly this.
    #[must_use]
    pub fn finish(&self, rgb: [f64; 3], x: f64, y: f64) -> [f64; 3] {
        let mut c = self.post.apply(rgb, x, y);
        if let Some(beam) = &self.beam {
            let k = beam.pass(x, y);
            c = c.map(|v| (v * k).clamp(0.0, 1.0));
        }
        match &self.tile {
            Some(tile) => tile.over(c, x * f64::from(self.width), y * f64::from(self.height)),
            None => c,
        }
    }

    /// Builds the scene for `output_id`. Surfaces whose source has not produced a frame yet
    /// are skipped; invisible surfaces are skipped; a broken warp is an error.
    pub fn build(
        project: &Project,
        output_id: &str,
        sources: &SourceSet,
        mesh_density: u32,
    ) -> Result<Self, SceneError> {
        Self::build_cached(
            project,
            output_id,
            sources,
            mesh_density,
            &mut MaskCache::default(),
        )
    }

    /// Like [`Scene::build`], reusing rasterised masks from `cache`.
    pub fn build_cached(
        project: &Project,
        output_id: &str,
        sources: &SourceSet,
        mesh_density: u32,
        cache: &mut MaskCache,
    ) -> Result<Self, SceneError> {
        Self::build_with(project, output_id, sources, mesh_density, cache, true)
    }

    /// Like [`Scene::build_cached`]; `overlays = false` leaves calibration overlays out, as
    /// show mode does.
    pub fn build_with(
        project: &Project,
        output_id: &str,
        sources: &SourceSet,
        mesh_density: u32,
        cache: &mut MaskCache,
        overlays: bool,
    ) -> Result<Self, SceneError> {
        let output = project
            .output(output_id)
            .ok_or_else(|| SceneError::UnknownOutput(output_id.to_string()))?;
        let (width, height) = (output.width.max(1), output.height.max(1));
        let mut pending = Vec::new();
        let mut mask_sizes = Vec::new();
        let mut masked_slots = Vec::new();
        for s in project.surfaces_for_output(output_id) {
            if !s.visible || s.opacity <= 0.0 {
                continue;
            }
            // A room view shows its content through the projector's scan, not the surface's
            // corners: nothing until the scan is in.
            let room = match project.source(&s.source).map(|x| &x.kind) {
                Some(SourceKind::RoomView { content }) => match sources.room_mesh(output_id) {
                    Some(mesh) => Some((content.as_str(), Arc::clone(mesh))),
                    None => continue,
                },
                _ => None,
            };
            // Pictures that take turns are drawn as whichever is up.
            let shown = room.as_ref().map_or(s.source.as_str(), |r| r.0);
            let turn = project.turn_at(shown, sources.time());
            let Some(frame) = sources.frame(turn.now) else {
                continue;
            };
            // A surface whose shape cannot be warped is left out, not the whole output.
            let Some(mesh) = room
                .as_ref()
                .map(|r| Arc::clone(&r.1))
                .or_else(|| cache.surface_warp(&s.id, &s.warp, mesh_density))
            else {
                continue;
            };
            if !s.masks.is_empty() {
                let mut sz = surface_mask_size(&mesh, width, height);
                if cache.is_dragging() {
                    sz = (
                        sz.0.min(MASK_DRAG_RESOLUTION),
                        sz.1.min(MASK_DRAG_RESOLUTION),
                    );
                }
                masked_slots.push(pending.len());
                mask_sizes.push(sz);
            }
            let source_map = s.source_quad.and_then(|q| cache.source_map(&s.id, q));
            pending.push((s, mesh, frame, turn, source_map));
        }
        fit_mask_budget(&mut mask_sizes, MASK_BUDGET_BYTES);
        let mut slot_sizes = vec![(1, 1); pending.len()];
        for (&slot, &sz) in masked_slots.iter().zip(&mask_sizes) {
            slot_sizes[slot] = sz;
        }
        let mut draws = Vec::with_capacity(pending.len() + 1);
        for ((s, mesh, frame, turn, source_map), sz) in pending.into_iter().zip(slot_sizes) {
            let placed = project.placed(s, (width, height), (frame.width, frame.height));
            let mut draw = SurfaceDraw {
                id: s.id.clone(),
                mesh,
                frame: Arc::clone(frame),
                source_id: turn.now.to_string(),
                opacity: s.opacity.clamp(0.0, 1.0),
                level: s.level.clamp(0.0, 1.0),
                tint: [1.0; 3],
                blend_mode: s.blend_mode,
                crop: placed.crop,
                source_map,
                edge: placed.edge,
                mask: cache.get_sized(&s.id, &s.masks, sz),
            };
            let next = coming_in(project, sources, s, &turn, (width, height), &mut draw);
            draws.push(draw);
            draws.extend(next);
        }
        if let Some(kind) = output.overlay.filter(|_| overlays) {
            draws.push(SurfaceDraw {
                id: format!("overlay:{kind:?}"),
                mesh: cache
                    .full_frame_mesh()
                    .map_err(|e| SceneError::Warp("overlay".into(), e))?,
                frame: cache.overlay(kind, width, height),
                source_id: format!("overlay:{kind:?}:{width}x{height}"),
                opacity: 1.0,
                level: 1.0,
                tint: [1.0; 3],
                blend_mode: BlendMode::Normal,
                crop: Crop::default(),
                source_map: None,
                edge: None,
                mask: MaskRaster::shared_unit_full(),
            });
        }
        let post = Post::for_output(project, output);
        Ok(Self {
            output_id: output_id.to_string(),
            width,
            height,
            draws,
            post,
            beam: None,
            tile: crate::tile::current(),
        })
    }
}

/// The picture that is coming in over `draw` on surface `s`, whose pictures take turns, while
/// one changes into the next; `draw` goes down as it comes up.
fn coming_in(
    project: &Project,
    sources: &SourceSet,
    s: &Surface,
    turn: &Turn<'_>,
    output: (u32, u32),
    draw: &mut SurfaceDraw,
) -> Option<SurfaceDraw> {
    let next = turn.next.filter(|_| turn.change > 0.0)?;
    let frame = sources.frame(next)?;
    let placed = project.placed(s, output, (frame.width, frame.height));
    let over = SurfaceDraw {
        // Its own name, so a renderer keeps the two apart.
        id: format!("{}+next", s.id),
        frame: Arc::clone(frame),
        source_id: next.to_string(),
        opacity: draw.opacity * turn.change,
        crop: placed.crop,
        edge: placed.edge,
        ..draw.clone()
    };
    draw.opacity *= turn.hold(s.blend_mode == BlendMode::Normal);
    Some(over)
}

impl Scene {
    /// Puts a small dot in the bottom right corner, over everything else: the mark on the wall
    /// that a camera is on.
    pub fn add_dot(&mut self, cache: &mut MaskCache) {
        static DOT: OnceLock<Arc<Frame>> = OnceLock::new();
        let dot = DOT.get_or_init(|| {
            Arc::new(Frame::from_fn(32, 32, |x, y| {
                let off = (f64::from(x) - 15.5).hypot(f64::from(y) - 15.5);
                let alpha = ((15.5 - off).clamp(0.0, 1.0) * 255.0) as u8;
                [215, 255, 63, alpha]
            }))
        });
        // As round on any shape of picture: a fiftieth of its height, twice that from the edge.
        let tall = 0.02;
        let wide = tall * f64::from(self.height) / f64::from(self.width);
        let (right, bottom) = (1.0 - 2.0 * wide, 1.0 - 2.0 * tall);
        let quad = Quad {
            corners: [
                Vec2::new(right - wide, bottom - tall),
                Vec2::new(right, bottom - tall),
                Vec2::new(right, bottom),
                Vec2::new(right - wide, bottom),
            ],
        };
        let id = format!("camera-dot:{}x{}", self.width, self.height);
        let Ok(mesh) = cache.warp(&id, &WarpKind::Quad(quad), 1) else {
            return;
        };
        self.draws.push(SurfaceDraw {
            id: "camera-dot".into(),
            mesh,
            frame: Arc::clone(dot),
            source_id: "camera-dot".into(),
            opacity: 1.0,
            level: 1.0,
            tint: [1.0; 3],
            blend_mode: BlendMode::Normal,
            crop: Crop::default(),
            source_map: None,
            edge: None,
            mask: MaskRaster::shared_unit_full(),
        });
    }

    /// Lays a timed glow over surface `surface_id` (a rule's flash): `rgb` added over what the
    /// surface shows at `strength` (`0..=1`), inside the surface's own warp and masks, below
    /// any calibration overlay. It needs nothing from the surface's source, so a surface whose
    /// content has not started still lights. Nothing happens when the surface is not on this
    /// output or `strength` is not above zero.
    pub fn add_flash(
        &mut self,
        project: &Project,
        surface_id: &str,
        rgb: [u8; 3],
        strength: f64,
        mesh_density: u32,
        cache: &mut MaskCache,
    ) {
        if strength.is_nan() || strength <= 0.0 {
            return;
        }
        let Some(s) = project
            .surface(surface_id)
            .filter(|s| s.output == self.output_id)
        else {
            return;
        };
        let (mesh, mask) = match self.draws.iter().find(|d| d.id == s.id) {
            Some(d) => (Arc::clone(&d.mesh), Arc::clone(&d.mask)),
            None => match cache.warp(&s.id, &s.warp, mesh_density) {
                Ok(mesh) => {
                    let sz = surface_mask_size(&mesh, self.width, self.height);
                    (mesh, cache.get_sized(&s.id, &s.masks, sz))
                }
                Err(_) => return,
            },
        };
        let draw = SurfaceDraw {
            id: format!("flash:{}", s.id),
            mesh,
            frame: Arc::new(Frame::solid(2, 2, [rgb[0], rgb[1], rgb[2], 255])),
            source_id: format!("flash:{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]),
            opacity: strength.min(1.0),
            level: 1.0,
            tint: [1.0; 3],
            blend_mode: BlendMode::Add,
            crop: Crop::default(),
            source_map: None,
            edge: None,
            mask,
        };
        let at = self
            .draws
            .iter()
            .position(|d| d.id.starts_with("overlay:"))
            .unwrap_or(self.draws.len());
        self.draws.insert(at, draw);
    }

    /// Appends perspective-warped UV sketch overlays onto this scene, unless blacked out or asleep.
    pub fn add_sketch_overlays(
        &mut self,
        project: &Project,
        strokes: &[lumap_core::sketchpad::SketchStroke],
        now_s: f64,
        night_asleep: bool,
        mesh_density: u32,
        cache: &mut MaskCache,
    ) {
        crate::sketch_overlay::append_sketch_overlays(
            self,
            project,
            strokes,
            now_s,
            night_asleep,
            mesh_density,
            cache,
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "scene_warp_tests.rs"]
mod warp_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "scene_turns_tests.rs"]
mod turns_tests;

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::mask::Mask;
    use lumap_core::project::demo_project;
    use std::path::Path;

    fn demo_sources(p: &Project) -> SourceSet {
        let (mut s, errs) = SourceSet::open(p, Path::new("."));
        assert!(errs.is_empty());
        s.poll();
        s
    }

    #[test]
    fn overlays_are_appended_cached_and_skipped_in_show_mode() {
        let mut p = demo_project();
        p.outputs[0].overlay = Some(Overlay::Grid);
        let s = demo_sources(&p);
        let mut cache = MaskCache::default();
        let scene = Scene::build_cached(&p, "left", &s, 4, &mut cache).unwrap();
        let last = scene.draws.last().unwrap();
        assert_eq!(last.id, "overlay:Grid");
        assert_eq!(last.source_id, "overlay:Grid:1920x1080");
        assert_eq!((last.frame.width, last.frame.height), (1920, 1080));
        assert!(last.mask.is_full());
        let again = Scene::build_cached(&p, "left", &s, 4, &mut cache).unwrap();
        assert!(
            Arc::ptr_eq(&again.draws.last().unwrap().frame, &last.frame),
            "the overlay frame is generated once per size"
        );
        let show = Scene::build_with(&p, "left", &s, 4, &mut cache, false).unwrap();
        assert!(show.draws.iter().all(|d| !d.id.starts_with("overlay:")));
        p.outputs[0].overlay = None;
        let plain = Scene::build_cached(&p, "left", &s, 4, &mut cache).unwrap();
        assert_eq!(plain.draws.len(), show.draws.len());
    }

    #[test]
    fn a_flash_lights_the_target_surface_pixels_and_nothing_else() {
        let mut p = demo_project();
        for o in &mut p.outputs {
            o.width = 64;
            o.height = 36;
        }
        let s = demo_sources(&p);
        let mut cache = MaskCache::default();
        let plain = Scene::build_cached(&p, "right", &s, 4, &mut cache).unwrap();
        let before = crate::software::render(&plain);

        let mut lit = plain.clone();
        lit.add_flash(&p, "wall-right", [255, 0, 0], 1.0, 4, &mut cache);
        assert_eq!(lit.draws.len(), plain.draws.len() + 1);
        let flash = lit.draws.last().unwrap();
        assert_eq!(flash.id, "flash:wall-right");
        assert_eq!(flash.blend_mode, BlendMode::Add);
        assert_eq!(flash.source_id, "flash:ff0000");
        let after = crate::software::render(&lit);
        let reds = |img: &image::RgbaImage| img.pixels().filter(|px| px.0[0] == 255).count();
        assert!(
            reds(&after) > reds(&before) + 500,
            "the flash lights the surface: {} -> {}",
            reds(&before),
            reds(&after)
        );
        // Far from the blended edge, the surface is fully lit red.
        assert_eq!(after.get_pixel(48, 18).0[0], 255);
        for (a, b) in after.pixels().zip(before.pixels()) {
            assert!(a.0[0] >= b.0[0], "a flash only adds light");
            assert_eq!(a.0[1], b.0[1], "a red flash leaves green alone");
        }

        // Another output's surface, no strength, or an unknown surface: nothing changes.
        let mut same = plain.clone();
        same.add_flash(&p, "wall-left", [255, 0, 0], 1.0, 4, &mut cache);
        same.add_flash(&p, "wall-right", [255, 0, 0], 0.0, 4, &mut cache);
        same.add_flash(&p, "wall-right", [255, 0, 0], f64::NAN, 4, &mut cache);
        same.add_flash(&p, "ghost", [255, 0, 0], 1.0, 4, &mut cache);
        assert_eq!(same.draws.len(), plain.draws.len());
    }

    #[test]
    fn a_flash_draws_under_the_overlay_even_without_a_source_frame() {
        let mut p = demo_project();
        p.outputs[1].overlay = Some(Overlay::Grid);
        p.surfaces[1].source = "ghost".into();
        let s = demo_sources(&p);
        let mut cache = MaskCache::default();
        let mut scene = Scene::build_cached(&p, "right", &s, 4, &mut cache).unwrap();
        assert!(scene.draws.iter().all(|d| d.id != "wall-right"));
        scene.add_flash(&p, "wall-right", [0, 255, 0], 0.5, 4, &mut cache);
        let n = scene.draws.len();
        assert_eq!(scene.draws[n - 2].id, "flash:wall-right");
        assert!((scene.draws[n - 2].opacity - 0.5).abs() < 1e-9);
        assert!(scene.draws[n - 1].id.starts_with("overlay:"));
    }

    #[test]
    fn builds_demo_scene_in_draw_order() {
        let p = demo_project();
        let s = demo_sources(&p);
        let scene = Scene::build(&p, "right", &s, 4).unwrap();
        assert_eq!((scene.width, scene.height), (1920, 1080));
        assert_eq!(
            scene
                .draws
                .iter()
                .map(|d| d.id.as_str())
                .collect::<Vec<_>>(),
            ["wall-right", "logo"]
        );
        assert_eq!(scene.draws[1].blend_mode, BlendMode::Screen);
        assert!(!scene.draws[1].mask.is_full());
        assert!(scene.draws[0].mask.is_full());
        assert_eq!(scene.draws[0].source_id, "grid");
        assert!(matches!(
            Scene::build(&p, "nope", &s, 4),
            Err(SceneError::UnknownOutput(_))
        ));
    }

    #[test]
    fn skips_hidden_and_sourceless_surfaces_and_reports_bad_warps() {
        let mut p = demo_project();
        p.surfaces[1].visible = false;
        p.surfaces[2].source = "ghost".into();
        let s = demo_sources(&p);
        assert!(Scene::build(&p, "right", &s, 4).unwrap().draws.is_empty());
        p.surfaces[1].visible = true;
        p.surfaces[1].opacity = 0.0;
        assert!(Scene::build(&p, "right", &s, 4).unwrap().draws.is_empty());
        if let WarpKind::Quad(q) = &mut p.surfaces[0].warp {
            q.corners[1] = q.corners[0];
        }
        // A surface whose corners cannot be warped is left out; the projector still draws.
        let left = Scene::build(&p, "left", &s, 4).unwrap();
        assert!(left.draws.iter().all(|d| d.id != "wall-left"));
        p.outputs[0].width = 0;
        p.surfaces[0].warp = WarpKind::default();
        assert_eq!(Scene::build(&p, "left", &s, 4).unwrap().width, 1);
    }

    #[test]
    fn mask_cache_reuses_unchanged_masks() {
        let mut cache = MaskCache::default();
        assert!(cache.is_empty());
        let hole = Mask::hole(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(0.5, 0.0),
            Vec2::new(0.5, 1.0),
        ]);
        let a = cache.get("s", std::slice::from_ref(&hole));
        let b = cache.get("s", std::slice::from_ref(&hole));
        assert_eq!(a, b);
        assert_eq!(cache.len(), 1);
        let c = cache.get("s", &[]);
        assert!(c.is_full());
        assert!(cache.is_empty());
        let p = demo_project();
        let s = demo_sources(&p);
        let one = Scene::build(&p, "right", &s, 2).unwrap();
        let two = Scene::build_cached(&p, "right", &s, 2, &mut cache).unwrap();
        assert_eq!(one.draws[1].mask, two.draws[1].mask);
    }

    #[test]
    fn mask_raster_matches_coverage_and_samples_bilinearly() {
        let full = MaskRaster::full(4);
        assert!(full.is_full());
        assert_eq!(full.sample(0.3, 0.9), 1.0);
        let hole = Mask::hole(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(0.5, 0.0),
            Vec2::new(0.5, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        let r = MaskRaster::from_masks(std::slice::from_ref(&hole), 64);
        assert_eq!(r.sample(0.25, 0.5), 0.0);
        assert_eq!(r.sample(0.75, 0.5), 1.0);
        let edge = r.sample(0.5, 0.5);
        assert!(
            edge > 0.2 && edge < 0.8,
            "bilinear across the hard edge: {edge}"
        );
        assert_eq!(r.sample(-1.0, 2.0), 0.0, "clamped");
    }

    #[test]
    fn post_order_and_clamping() {
        let mut post = Post {
            blend: EdgeBlend::none(),
            color: ColorAdjust::default(),
            master: 1.0,
            blackout: false,
        };
        assert_eq!(post.apply([0.25, 0.5, 2.0], 0.5, 0.5), [0.25, 0.5, 1.0]);
        post.master = 0.5;
        assert_eq!(post.apply([1.0, 1.0, 1.0], 0.5, 0.5), [0.5, 0.5, 0.5]);
        post.master = 1.0;
        post.color.contrast = 2.0;
        assert_eq!(post.apply([0.25, 0.75, 0.5], 0.5, 0.5), [0.0, 1.0, 0.5]);
        post.color = ColorAdjust {
            brightness: 2.0,
            ..ColorAdjust::default()
        };
        assert_eq!(post.apply([0.25, 0.75, 0.5], 0.5, 0.5), [0.5, 1.0, 1.0]);
        post.color = ColorAdjust {
            gamma: 2.0,
            ..ColorAdjust::default()
        };
        assert!((post.apply([0.25, 0.0, 1.0], 0.5, 0.5)[0] - 0.5).abs() < 1e-12);
        post.color = ColorAdjust {
            gain: [1.0, 0.5, 0.25],
            ..ColorAdjust::default()
        };
        assert_eq!(post.apply([1.0, 1.0, 1.0], 0.5, 0.5), [1.0, 0.5, 0.25]);
        post.color = ColorAdjust::default();
        post.blend.right.width = 0.5;
        post.blend.gamma = 1.0;
        assert!((post.apply([1.0; 3], 0.75, 0.5)[0] - 0.5).abs() < 1e-12);
        post.blackout = true;
        assert_eq!(post.apply([1.0; 3], 0.5, 0.5), [0.0; 3]);
    }
}
