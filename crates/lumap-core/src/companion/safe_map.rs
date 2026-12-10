//! Spatial legibility solver (`SafeMap`), surface zone statistics, and anchor spot finder.

use super::{CompanionConfig, DeadZoneReason, SAFE_GRID_H, SAFE_GRID_W};
use serde::{Deserialize, Serialize};

/// One spatial cell classification on the companion legibility grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellState {
    /// Legible, unblocked, sharp, and well-lit.
    Clear,
    /// Rejected automatically because scan focus blur exceeds `max_blur_px`.
    AutoBlur,
    /// Rejected automatically because beam transmission is below `min_light`.
    AutoShadow,
    /// Rejected automatically because a scanned keep-dark clutter zone covers it.
    AutoClutter,
    /// Outside mapped surfaces when `stay_on_mapped_surfaces` is true.
    Unmapped,
    /// Inside a user-defined [`super::DeadZone`] or blocked surface.
    UserDeadZone,
}

/// Per-surface spatial legibility & policy summary reported by `/api/companion/zones`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceZoneStats {
    /// Mapped surface identifier.
    pub surface: String,
    /// Count of clear, readable cells inside this surface.
    pub clear_cells: usize,
    /// Count of cells rejected as too blurry.
    pub blur_cells: usize,
    /// Count of cells rejected as shadowed.
    pub shadow_cells: usize,
    /// Count of cells inside user dead zones, blocked surfaces, or clutter regions.
    pub blocked_cells: usize,
    /// Share of surface cells that are clear (`0..=1`).
    pub legible_fraction: f32,
    /// Mean scanned blur radius (px) across sampled cells, if available.
    pub avg_blur_px: Option<f32>,
    /// Mean beam transmission (`0..=1`).
    pub avg_light: f32,
    /// Whether this surface is permitted by `allowed_surfaces` / `blocked_surfaces`.
    pub allowed: bool,
}

/// Recommended legible anchor spot computed by [`SafeMap::safe_spots`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafeSpot {
    /// Normalised center X (`0..1`).
    pub x: f32,
    /// Normalised center Y (`0..1`).
    pub y: f32,
    /// Mapped surface id at this spot, if any.
    pub surface: Option<String>,
    /// Scan blur radius in projector px, if known.
    pub blur_px: Option<f32>,
    /// Scan beam light transmission (`0..=1`).
    pub light: f32,
    /// Combined legibility score (`0..=1`).
    pub legibility: f32,
}

/// Outcome of resolving a requested companion position against [`SafeMap`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacementResult {
    /// Resulting safe `[x, y]` center.
    pub position: [f32; 2],
    /// True when the requested point had to be moved out of a dead/unreadable zone.
    pub clamped: bool,
    /// Why the original point was rejected, when `clamped` is true.
    pub blocked_by: Option<DeadZoneReason>,
    /// Legibility score at `position` (`0..=1`).
    pub legibility: f32,
    /// Surface id under `position`, if inside a mapped surface.
    pub surface: Option<String>,
}

impl Default for PlacementResult {
    fn default() -> Self {
        Self {
            position: [0.5, 0.45],
            clamped: false,
            blocked_by: None,
            legibility: 1.0,
            surface: None,
        }
    }
}

/// Coarse normalised spatial legibility grid combining user dead zones, mapped surfaces, scan
/// focus blur, cast-shadow transmission, and keep-dark clutter regions.
#[derive(Debug, Clone, PartialEq)]
pub struct SafeMap {
    /// Columns (`SAFE_GRID_W`).
    pub width: usize,
    /// Rows (`SAFE_GRID_H`).
    pub height: usize,
    /// Classification of each cell.
    pub cells: Vec<CellState>,
    /// Legibility score `0..=1` per cell (`0` for non-`Clear` cells).
    pub legibility: Vec<f32>,
    /// Scan blur radius (px) per cell when available.
    pub blur_px: Vec<Option<f32>>,
    /// Beam transmission (`0..=1`) per cell.
    pub light: Vec<f32>,
    /// Mapped surface id covering each cell, if any.
    pub surface_names: Vec<Option<String>>,
}

fn rect_contains(rect: [f32; 4], u: f32, v: f32) -> bool {
    rect[2] > 0.0
        && rect[3] > 0.0
        && u >= rect[0]
        && u <= rect[0] + rect[2]
        && v >= rect[1]
        && v <= rect[1] + rect[3]
}

fn sample_grid<T: Copy>(grid: Option<(u32, u32, &[T])>, u: f32, v: f32) -> Option<T> {
    let (gw, gh, data) = grid?;
    if gw == 0 || gh == 0 || data.is_empty() {
        return None;
    }
    let gx = ((u * gw as f32) as usize).min(gw as usize - 1);
    let gy = ((v * gh as f32) as usize).min(gh as usize - 1);
    data.get(gy * gw as usize + gx).copied()
}

impl SafeMap {
    /// Builds the spatial legibility map without clutter regions.
    #[must_use]
    pub fn build(
        config: &CompanionConfig,
        surfaces: &[(String, [f32; 4])],
        blur_grid: Option<(u32, u32, &[Option<f32>])>,
        light_grid: Option<(u32, u32, &[f32])>,
    ) -> Self {
        Self::build_with_clutter(config, surfaces, blur_grid, light_grid, &[])
    }

    /// Builds the spatial legibility map from `config`, mapped surface bounds `(id, [x, y, w, h])`,
    /// optional blur grid, optional light transmission grid, and keep-dark clutter rects.
    #[must_use]
    pub fn build_with_clutter(
        config: &CompanionConfig,
        surfaces: &[(String, [f32; 4])],
        blur_grid: Option<(u32, u32, &[Option<f32>])>,
        light_grid: Option<(u32, u32, &[f32])>,
        clutter_rects: &[[f32; 4]],
    ) -> Self {
        let (width, height) = (SAFE_GRID_W, SAFE_GRID_H);
        let len = width * height;
        let mut cells = Vec::with_capacity(len);
        let mut legibility = Vec::with_capacity(len);
        let mut blur_px = Vec::with_capacity(len);
        let mut light = Vec::with_capacity(len);
        let mut surface_names = Vec::with_capacity(len);

        for iy in 0..height {
            let v = (iy as f32 + 0.5) / height as f32;
            for ix in 0..width {
                let u = (ix as f32 + 0.5) / width as f32;
                let surface = surfaces
                    .iter()
                    .rev()
                    .find(|(_, r)| rect_contains(*r, u, v))
                    .map(|(id, _)| id.clone());
                let b = sample_grid(blur_grid, u, v)
                    .flatten()
                    .filter(|px| px.is_finite());
                let raw_blur_bad = sample_grid(blur_grid, u, v)
                    .flatten()
                    .is_some_and(|px| !px.is_finite());
                let l_raw = sample_grid(light_grid, u, v).unwrap_or(1.0);
                let l_bad = !l_raw.is_finite();
                let l = if l_bad { 0.0 } else { l_raw };

                let surface_allowed = surface.as_deref().is_none_or(|sid| {
                    let in_allow = config.allowed_surfaces.is_empty()
                        || config.allowed_surfaces.iter().any(|a| a == sid);
                    let in_block = config.blocked_surfaces.iter().any(|b| b == sid);
                    in_allow && !in_block
                });
                let in_user_zone = config.dead_zones.iter().any(|z| z.contains(u, v));
                let in_clutter = config.auto_avoid_clutter
                    && clutter_rects.iter().any(|r| rect_contains(*r, u, v));
                let state = if in_user_zone || !surface_allowed {
                    CellState::UserDeadZone
                } else if config.stay_on_mapped_surfaces
                    && !surfaces.is_empty()
                    && surface.is_none()
                {
                    CellState::Unmapped
                } else if config.auto_avoid_blur
                    && (raw_blur_bad || b.is_some_and(|px| px > config.max_blur_px))
                {
                    CellState::AutoBlur
                } else if config.auto_avoid_shadows && (l_bad || l < config.min_light) {
                    CellState::AutoShadow
                } else if in_clutter {
                    CellState::AutoClutter
                } else {
                    CellState::Clear
                };

                let score = if state == CellState::Clear {
                    let sharp = b.map_or(1.0, |px| {
                        (1.0 - px / (config.max_blur_px.max(4.0) * 1.5)).clamp(0.25, 1.0)
                    });
                    (sharp * l.clamp(0.0, 1.0)).clamp(0.05, 1.0)
                } else {
                    0.0
                };

                cells.push(state);
                legibility.push(score);
                blur_px.push(b);
                light.push(l);
                surface_names.push(surface);
            }
        }

        Self {
            width,
            height,
            cells,
            legibility,
            blur_px,
            light,
            surface_names,
        }
    }

    /// Cell counts `(auto_blur, auto_shadow, user_dead_zone)`.
    #[must_use]
    pub fn dead_zone_counts(&self) -> (usize, usize, usize) {
        let mut blur = 0usize;
        let mut shadow = 0usize;
        let mut user = 0usize;
        for c in &self.cells {
            match c {
                CellState::AutoBlur => blur += 1,
                CellState::AutoShadow => shadow += 1,
                CellState::UserDeadZone | CellState::AutoClutter => user += 1,
                CellState::Clear | CellState::Unmapped => {}
            }
        }
        (blur, shadow, user)
    }

    fn cell_index(&self, u: f32, v: f32) -> usize {
        let ix = ((u.clamp(0.0, 0.999_9) * self.width as f32) as usize).min(self.width - 1);
        let iy = ((v.clamp(0.0, 0.999_9) * self.height as f32) as usize).min(self.height - 1);
        iy * self.width + ix
    }

    fn evaluate_footprint(
        &self,
        cx: f32,
        cy: f32,
        size: [f32; 2],
    ) -> (Option<DeadZoneReason>, f32, Option<String>) {
        let cx = if cx.is_finite() { cx } else { 0.5 };
        let cy = if cy.is_finite() { cy } else { 0.5 };
        let sx = if size[0].is_finite() { size[0] } else { 0.24 };
        let sy = if size[1].is_finite() { size[1] } else { 0.24 };
        let hw = sx.clamp(0.04, 0.8) * 0.5;
        let hh = sy.clamp(0.04, 0.8) * 0.5;
        let x0 = ((cx - hw).clamp(0.0, 0.999_9) * self.width as f32) as usize;
        let x1 = ((cx + hw).clamp(0.0, 0.999_9) * self.width as f32) as usize;
        let y0 = ((cy - hh).clamp(0.0, 0.999_9) * self.height as f32) as usize;
        let y1 = ((cy + hh).clamp(0.0, 0.999_9) * self.height as f32) as usize;

        let mut blocked: Option<DeadZoneReason> = None;
        let mut total_leg = 0.0f32;
        let mut count = 0usize;
        for iy in y0.min(self.height - 1)..=y1.min(self.height - 1) {
            for ix in x0.min(self.width - 1)..=x1.min(self.width - 1) {
                let idx = iy * self.width + ix;
                count += 1;
                total_leg += self.legibility[idx];
                if blocked.is_none() && self.cells[idx] != CellState::Clear {
                    blocked = Some(match self.cells[idx] {
                        CellState::AutoBlur => DeadZoneReason::TooBlurry,
                        CellState::AutoShadow => DeadZoneReason::Shadow,
                        CellState::AutoClutter => DeadZoneReason::Clutter,
                        CellState::Unmapped => DeadZoneReason::Unmapped,
                        CellState::UserDeadZone | CellState::Clear => DeadZoneReason::UserBlocked,
                    });
                }
            }
        }
        let center = self.cell_index(cx, cy);
        let mean_leg = if count > 0 {
            total_leg / count as f32
        } else {
            self.legibility[center]
        };
        (blocked, mean_leg, self.surface_names[center].clone())
    }

    /// Resolves `desired` `[x, y]` for a screen of `screen_size`, clamping inside bounds and moving
    /// out of any blurry/shadowed/clutter/unmapped/user-blocked dead zones to the nearest legible spot.
    #[must_use]
    pub fn resolve(&self, desired: [f32; 2], screen_size: [f32; 2]) -> PlacementResult {
        let dx = if desired[0].is_finite() {
            desired[0]
        } else {
            0.5
        };
        let dy = if desired[1].is_finite() {
            desired[1]
        } else {
            0.5
        };
        let sx = if screen_size[0].is_finite() {
            screen_size[0]
        } else {
            0.24
        };
        let sy = if screen_size[1].is_finite() {
            screen_size[1]
        } else {
            0.24
        };
        let hw = sx.clamp(0.06, 0.8) * 0.5;
        let hh = sy.clamp(0.06, 0.8) * 0.5;
        let cx = dx.clamp(hw, 1.0 - hw);
        let cy = dy.clamp(hh, 1.0 - hh);
        let (blocked, leg, surf) = self.evaluate_footprint(cx, cy, [sx, sy]);
        if blocked.is_none() {
            return PlacementResult {
                position: [cx, cy],
                clamped: !desired[0].is_finite()
                    || !desired[1].is_finite()
                    || (cx - desired[0]).abs() > 1e-3
                    || (cy - desired[1]).abs() > 1e-3,
                blocked_by: None,
                legibility: leg,
                surface: surf,
            };
        }

        let mut best_full: Option<(f32, [f32; 2], f32, Option<String>)> = None;
        let mut best_cell: Option<(f32, [f32; 2], f32, Option<String>)> = None;

        for iy in 0..self.height {
            let v = ((iy as f32 + 0.5) / self.height as f32).clamp(hh, 1.0 - hh);
            for ix in 0..self.width {
                let idx = iy * self.width + ix;
                if self.cells[idx] != CellState::Clear {
                    continue;
                }
                let u = ((ix as f32 + 0.5) / self.width as f32).clamp(hw, 1.0 - hw);
                let dist = (u - cx).hypot(v - cy);
                let cell_cost = dist - self.legibility[idx] * 0.15;
                if best_cell.as_ref().is_none_or(|b| cell_cost < b.0) {
                    best_cell = Some((
                        cell_cost,
                        [u, v],
                        self.legibility[idx],
                        self.surface_names[idx].clone(),
                    ));
                }
                let (b, fl, fs) = self.evaluate_footprint(u, v, screen_size);
                if b.is_none() {
                    let full_cost = dist - fl * 0.18;
                    if best_full.as_ref().is_none_or(|b| full_cost < b.0) {
                        best_full = Some((full_cost, [u, v], fl, fs));
                    }
                }
            }
        }

        if let Some((_, pos, leg, surf)) = best_full.or(best_cell) {
            PlacementResult {
                position: pos,
                clamped: true,
                blocked_by: blocked,
                legibility: leg,
                surface: surf,
            }
        } else {
            PlacementResult {
                position: [cx, cy],
                clamped: true,
                blocked_by: blocked,
                legibility: leg,
                surface: surf,
            }
        }
    }

    /// Returns up to `limit` well-spaced legible anchor spots across distinct mapped surfaces.
    #[must_use]
    pub fn safe_spots(&self, screen_size: [f32; 2], limit: usize) -> Vec<SafeSpot> {
        if limit == 0 {
            return Vec::new();
        }
        let hw = screen_size[0].clamp(0.06, 0.8) * 0.5;
        let hh = screen_size[1].clamp(0.06, 0.8) * 0.5;
        let mut candidates = Vec::new();
        for iy in 0..self.height {
            let v = ((iy as f32 + 0.5) / self.height as f32).clamp(hh, 1.0 - hh);
            for ix in 0..self.width {
                let idx = iy * self.width + ix;
                if self.cells[idx] != CellState::Clear {
                    continue;
                }
                let u = ((ix as f32 + 0.5) / self.width as f32).clamp(hw, 1.0 - hw);
                let (b, fl, fs) = self.evaluate_footprint(u, v, screen_size);
                let score = if b.is_none() {
                    fl + 0.5
                } else {
                    self.legibility[idx]
                };
                candidates.push((
                    score,
                    SafeSpot {
                        x: u,
                        y: v,
                        surface: fs,
                        blur_px: self.blur_px[idx],
                        light: self.light[idx],
                        legibility: fl.max(self.legibility[idx]),
                    },
                ));
            }
        }
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        let min_sep = screen_size[0].max(screen_size[1]).max(0.14) * 0.9;
        let mut chosen: Vec<SafeSpot> = Vec::new();
        for (_, spot) in &candidates {
            if chosen.len() >= limit {
                break;
            }
            if let Some(s) = &spot.surface {
                if chosen.iter().all(|c| c.surface.as_ref() != Some(s)) {
                    chosen.push(spot.clone());
                }
            }
        }
        for (_, spot) in candidates {
            if chosen.len() >= limit {
                break;
            }
            if chosen
                .iter()
                .all(|c| (c.x - spot.x).hypot(c.y - spot.y) >= min_sep)
            {
                chosen.push(spot);
            }
        }
        chosen
    }

    /// Merges contiguous row runs of `kind` cells into compact normalised `[x, y, w, h]` rects.
    #[must_use]
    pub fn excluded_rects(&self, kind: CellState) -> Vec<[f32; 4]> {
        let mut rects = Vec::new();
        let fw = self.width.max(1) as f32;
        let fh = self.height.max(1) as f32;
        for iy in 0..self.height {
            let mut ix = 0usize;
            while ix < self.width {
                if self.cells[iy * self.width + ix] == kind {
                    let start = ix;
                    while ix < self.width && self.cells[iy * self.width + ix] == kind {
                        ix += 1;
                    }
                    rects.push([
                        start as f32 / fw,
                        iy as f32 / fh,
                        (ix - start) as f32 / fw,
                        1.0 / fh,
                    ]);
                } else {
                    ix += 1;
                }
            }
        }
        rects
    }

    /// Computes per-surface cell counts, blur/light averages, and policy allow flags.
    #[must_use]
    pub fn surface_stats(
        &self,
        config: &CompanionConfig,
        surfaces: &[(String, [f32; 4])],
    ) -> Vec<SurfaceZoneStats> {
        let mut stats = Vec::with_capacity(surfaces.len());
        for (id, _) in surfaces {
            let (mut clear, mut blur, mut shadow, mut blocked) = (0, 0, 0, 0);
            let (mut blur_sum, mut blur_n) = (0.0f32, 0usize);
            let mut light_sum = 0.0f32;
            for (idx, owner) in self.surface_names.iter().enumerate() {
                if owner.as_deref() != Some(id.as_str()) {
                    continue;
                }
                match self.cells[idx] {
                    CellState::Clear => clear += 1,
                    CellState::AutoBlur => blur += 1,
                    CellState::AutoShadow => shadow += 1,
                    CellState::AutoClutter | CellState::UserDeadZone | CellState::Unmapped => {
                        blocked += 1;
                    }
                }
                if let Some(px) = self.blur_px[idx] {
                    blur_sum += px;
                    blur_n += 1;
                }
                light_sum += self.light[idx];
            }
            let total = clear + blur + shadow + blocked;
            let in_allow = config.allowed_surfaces.is_empty()
                || config.allowed_surfaces.iter().any(|a| a == id);
            let in_block = config.blocked_surfaces.iter().any(|b| b == id);
            stats.push(SurfaceZoneStats {
                surface: id.clone(),
                clear_cells: clear,
                blur_cells: blur,
                shadow_cells: shadow,
                blocked_cells: blocked,
                legible_fraction: if total > 0 {
                    clear as f32 / total as f32
                } else {
                    0.0
                },
                avg_blur_px: (blur_n > 0).then(|| blur_sum / blur_n as f32),
                avg_light: if total > 0 {
                    light_sum / total as f32
                } else {
                    1.0
                },
                allowed: in_allow && !in_block,
            });
        }
        stats
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::DeadZone;
    use super::*;

    #[test]
    fn safe_map_blocks_blur_shadow_clutter_and_user_dead_zones() {
        let mut cfg = CompanionConfig {
            auto_avoid_blur: true,
            max_blur_px: 10.0,
            auto_avoid_shadows: true,
            min_light: 0.4,
            stay_on_mapped_surfaces: true,
            ..Default::default()
        };
        cfg.dead_zones.push(DeadZone {
            id: "window".into(),
            label: "Bedroom window".into(),
            rect: [0.0, 0.0, 0.25, 0.5],
            reason: DeadZoneReason::Window,
        });

        let surfaces = vec![("wall".into(), [0.0, 0.0, 1.0, 1.0])];
        let blur = vec![
            Some(2.0),
            Some(24.0),
            Some(2.0),
            Some(2.0),
            Some(2.0),
            Some(24.0),
            Some(2.0),
            Some(2.0),
        ];
        let light = vec![1.0, 1.0, 0.15, 1.0, 1.0, 1.0, 0.15, 1.0];

        let map = SafeMap::build(&cfg, &surfaces, Some((4, 2, &blur)), Some((4, 2, &light)));
        let (blur_cells, shadow_cells, user_cells) = map.dead_zone_counts();
        assert!(blur_cells > 0 && shadow_cells > 0 && user_cells > 0);

        let placed = map.resolve([0.37, 0.5], [0.16, 0.16]);
        assert!(placed.clamped);
        assert_eq!(placed.blocked_by, Some(DeadZoneReason::TooBlurry));
        assert!(
            placed.position[0] > 0.72,
            "clamped to sharp col 3: {placed:?}"
        );
        assert!(placed.legibility > 0.7);

        let spots = map.safe_spots([0.16, 0.16], 3);
        assert!(!spots.is_empty());
        assert!(spots[0].x > 0.72);
    }

    #[test]
    fn clutter_avoidance_blocks_cluttered_regions() {
        let cfg = CompanionConfig {
            auto_avoid_clutter: true,
            ..Default::default()
        };
        let clutter = [[0.0, 0.0, 0.5, 1.0]];
        let map = SafeMap::build_with_clutter(
            &cfg,
            &[("wall".into(), [0.0, 0.0, 1.0, 1.0])],
            None,
            None,
            &clutter,
        );
        let placed = map.resolve([0.2, 0.5], [0.16, 0.16]);
        assert!(placed.clamped);
        assert_eq!(placed.blocked_by, Some(DeadZoneReason::Clutter));
        assert!(placed.position[0] > 0.5);
    }
}
