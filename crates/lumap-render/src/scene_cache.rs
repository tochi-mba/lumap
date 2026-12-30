//! Per-surface cache of rasterised masks, tessellated warps, `source_quad` homographies,
//! and generated overlays used by [`crate::scene::Scene`].

use crate::mask_raster::{MaskRaster, MASK_DRAG_RESOLUTION, MASK_RESOLUTION};
use lumap_core::geom::Vec2;
use lumap_core::project::Overlay;
use lumap_core::warp::{Quad, Warp, WarpError, WarpKind, WarpMesh};
use lumap_sources::Frame;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// Remembers rasterised masks, tessellated warps, `source_quad` homographies, and generated
/// overlays per surface/size so unchanged geometry costs nothing per frame.
#[derive(Debug, Default)]
pub struct MaskCache {
    entries: HashMap<String, (Vec<lumap_core::mask::Mask>, (u32, u32), Arc<MaskRaster>)>,
    warps: HashMap<String, (WarpKind, u32, Arc<WarpMesh>)>,
    source_maps: HashMap<String, ([Vec2; 4], [f64; 9])>,
    overlays: HashMap<(Overlay, u32, u32), Arc<Frame>>,
    /// Surfaces whose warp would not tessellate and that the log has been told of, so a bad
    /// corner held for a whole show is said once, and again after it has drawn in between.
    pub(super) warp_failed: HashSet<String>,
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
    pub(crate) fn surface_warp(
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
        self.warp_failed.retain(|id| keep(id));
    }

    /// Clears all cached masks, warps, homographies, and overlays.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.warps.clear();
        self.source_maps.clear();
        self.overlays.clear();
        self.warp_failed.clear();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retain_and_clear_prune_warp_failed_entries() {
        let mut cache = MaskCache::default();
        cache.warp_failed.insert("keep".into());
        cache.warp_failed.insert("drop".into());
        cache.retain_surfaces(|id| id == "keep");
        assert!(cache.warp_failed.contains("keep"));
        assert!(!cache.warp_failed.contains("drop"));
        cache.clear();
        assert!(cache.warp_failed.is_empty());
    }
}
