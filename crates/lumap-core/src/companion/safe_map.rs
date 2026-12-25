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
    /// True when the wall has real scan sharpness data at `position` (`false` when unscanned).
    #[serde(default)]
    pub legibility_known: bool,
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
            legibility_known: false,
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
    /// Unique mapped surface names referenced by `surface_ids`.
    surface_table: Vec<String>,
    /// Mapped surface index into `surface_table` for each cell, if any.
    surface_ids: Vec<Option<u16>>,
    /// 2D prefix sums (`(width + 1) * (height + 1)`) of `legibility` for O(1) footprint scoring.
    prefix_leg: Vec<f64>,
    /// 2D prefix sums (`(width + 1) * (height + 1)`) of non-`Clear` cell counts.
    prefix_blocked: Vec<u32>,
}

/// A mapped surface as the legibility grid sees it: its id, its bounding `[x, y, w, h]`, and
/// its true outline (a corner-pin quad's four corners, or points round a Bezier mesh's edge),
/// all in normalised projector coordinates. With fewer than three outline points the bounding
/// rectangle stands in for the outline.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceShape {
    /// Mapped surface id.
    pub id: String,
    /// Bounding `[x, y, w, h]`.
    pub bounds: [f32; 4],
    /// Outline polygon, in order round the edge.
    pub outline: Vec<[f32; 2]>,
}

impl SurfaceShape {
    /// A surface known only by its bounding rectangle.
    #[must_use]
    pub fn rect(id: impl Into<String>, bounds: [f32; 4]) -> Self {
        Self {
            id: id.into(),
            bounds,
            outline: Vec::new(),
        }
    }

    /// True when the point `(u, v)` is on the surface: inside its outline, or inside its
    /// bounds when it has no outline.
    #[must_use]
    pub fn contains(&self, u: f32, v: f32) -> bool {
        if !rect_contains(self.bounds, u, v) {
            return false;
        }
        self.outline.len() < 3 || polygon_contains(&self.outline, u, v)
    }
}

/// Even-odd point-in-polygon test.
pub(crate) fn polygon_contains(poly: &[[f32; 2]], u: f32, v: f32) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let [xi, yi] = poly[i];
        let [xj, yj] = poly[j];
        if (yi > v) != (yj > v) && u < (xj - xi) * (v - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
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
        let shapes: Vec<SurfaceShape> = surfaces
            .iter()
            .map(|(id, r)| SurfaceShape::rect(id.clone(), *r))
            .collect();
        Self::build_shapes(config, &shapes, blur_grid, light_grid, clutter_rects)
    }

    /// Builds the spatial legibility map from the surfaces' true outlines (quads and Bezier
    /// edges, not their bounding boxes), so a tilted or curved surface does not lend the
    /// companion the bare wall round its corners.
    #[must_use]
    pub fn build_shapes(
        config: &CompanionConfig,
        surfaces: &[SurfaceShape],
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
        let mut surface_ids = Vec::with_capacity(len);
        let surface_table: Vec<String> = surfaces.iter().map(|s| s.id.clone()).collect();

        for iy in 0..height {
            let v = (iy as f32 + 0.5) / height as f32;
            for ix in 0..width {
                let u = (ix as f32 + 0.5) / width as f32;
                let surface_idx = surfaces
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, s)| s.contains(u, v))
                    .and_then(|(idx, _)| u16::try_from(idx).ok());
                let surface_str = surface_idx.map(|i| surface_table[usize::from(i)].as_str());
                let raw_blur = sample_grid(blur_grid, u, v).flatten();
                let b = raw_blur.filter(|px| px.is_finite());
                let raw_blur_bad = raw_blur.is_some_and(|px| !px.is_finite());
                let l_raw = sample_grid(light_grid, u, v).unwrap_or(1.0);
                let l_bad = !l_raw.is_finite();
                let l = if l_bad { 0.0 } else { l_raw };

                let surface_allowed = surface_str.is_none_or(|sid| {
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
                    && surface_idx.is_none()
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
                surface_ids.push(surface_idx);
            }
        }

        let sat_w = width + 1;
        let sat_len = sat_w * (height + 1);
        let mut prefix_leg = vec![0.0_f64; sat_len];
        let mut prefix_blocked = vec![0_u32; sat_len];
        for iy in 0..height {
            let mut row_leg = 0.0_f64;
            let mut row_blk = 0_u32;
            for ix in 0..width {
                let idx = iy * width + ix;
                row_leg += f64::from(legibility[idx]);
                if cells[idx] != CellState::Clear {
                    row_blk += 1;
                }
                let si = (iy + 1) * sat_w + (ix + 1);
                let up = iy * sat_w + (ix + 1);
                prefix_leg[si] = prefix_leg[up] + row_leg;
                prefix_blocked[si] = prefix_blocked[up] + row_blk;
            }
        }

        Self {
            width,
            height,
            cells,
            legibility,
            blur_px,
            light,
            surface_table,
            surface_ids,
            prefix_leg,
            prefix_blocked,
        }
    }

    /// Mapped surface id at cell index `idx`, if any.
    #[must_use]
    pub fn surface_name(&self, idx: usize) -> Option<&str> {
        self.surface_ids
            .get(idx)
            .copied()
            .flatten()
            .and_then(|id| self.surface_table.get(usize::from(id)))
            .map(String::as_str)
    }

    /// True when at least one cell on this map has real scanned focus-blur measurements.
    #[must_use]
    pub fn has_scan_blur(&self) -> bool {
        self.blur_px.iter().any(Option::is_some)
    }

    /// Real scan legibility (`0..=1`) at `(u, v)`, or `None` when the wall/cell is unscanned.
    #[must_use]
    pub fn legibility_at(&self, u: f32, v: f32) -> Option<f32> {
        if !self.has_scan_blur() {
            return None;
        }
        let u = if u.is_finite() { u } else { 0.5 };
        let v = if v.is_finite() { v } else { 0.5 };
        let idx = self.cell_index(u, v);
        self.blur_px[idx].map(|_| self.legibility[idx])
    }

    /// Minimum readable lowercase x-height in projector pixels for `(proj_w, proj_h)`,
    /// local scan blur `blur_px`, and viewer distance mode `far_away`.
    ///
    /// Guarantees `>= 12 px` on `1080p`+ displays and `>= 2.0 * blur_px`.
    #[must_use]
    pub fn adaptive_x_height_px(proj_h: u32, blur_px: f32, far_away: bool) -> f32 {
        let base = if proj_h >= 720 {
            (proj_h as f32 * (12.0 / 1080.0)).max(12.0)
        } else {
            12.0
        };
        let dist_scale = if far_away { 1.45 } else { 1.0 };
        (base * dist_scale).max(blur_px.max(0.0) * 2.0)
    }

    /// Dynamic maximum blur radius allowed for `config` given projector height `proj_h` when
    /// `adaptive_text_scale` is enabled.
    #[must_use]
    pub fn blur_limit_for_output(config: &CompanionConfig, proj_h: u32) -> f32 {
        if !config.adaptive_text_scale {
            return config.max_blur_px;
        }
        let target_x = Self::adaptive_x_height_px(proj_h, 0.0, config.far_away);
        // When `far_away` or high-res adaptive text is larger, legibility tolerates proportionally
        // softer focus up to `x_height * 0.5` (always bounded by explicit tighter `max_blur_px`
        // only above 12px default).
        let letter_limit = (target_x * 0.5).max(config.max_blur_px.min(12.0));
        config.max_blur_px.max(letter_limit)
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

    /// What the grid says about the projector point `(u, v)` (`0..1`).
    #[must_use]
    pub fn cell_at(&self, u: f32, v: f32) -> CellState {
        let u = if u.is_finite() { u } else { 0.5 };
        let v = if v.is_finite() { v } else { 0.5 };
        self.cells[self.cell_index(u, v)]
    }

    fn cell_index(&self, u: f32, v: f32) -> usize {
        let ix = ((u.clamp(0.0, 0.999_9) * self.width as f32) as usize).min(self.width - 1);
        let iy = ((v.clamp(0.0, 0.999_9) * self.height as f32) as usize).min(self.height - 1);
        iy * self.width + ix
    }

    fn footprint_summary(
        &self,
        cx: f32,
        cy: f32,
        size: [f32; 2],
        need_reason: bool,
    ) -> (Option<DeadZoneReason>, f32, Option<&str>) {
        let cx = if cx.is_finite() { cx } else { 0.5 };
        let cy = if cy.is_finite() { cy } else { 0.5 };
        let sx = if size[0].is_finite() { size[0] } else { 0.24 };
        let sy = if size[1].is_finite() { size[1] } else { 0.24 };
        let hw = sx.clamp(0.04, 0.8) * 0.5;
        let hh = sy.clamp(0.04, 0.8) * 0.5;
        let x0 = (((cx - hw).clamp(0.0, 0.999_9) * self.width as f32) as usize).min(self.width - 1);
        let x1 = (((cx + hw).clamp(0.0, 0.999_9) * self.width as f32) as usize).min(self.width - 1);
        let y0 =
            (((cy - hh).clamp(0.0, 0.999_9) * self.height as f32) as usize).min(self.height - 1);
        let y1 =
            (((cy + hh).clamp(0.0, 0.999_9) * self.height as f32) as usize).min(self.height - 1);

        let sat_w = self.width + 1;
        let (xa, xb) = (x0.min(x1), x0.max(x1) + 1);
        let (ya, yb) = (y0.min(y1), y0.max(y1) + 1);
        let count = (xb - xa) * (yb - ya);
        let sum_leg = (self.prefix_leg[yb * sat_w + xb] + self.prefix_leg[ya * sat_w + xa]
            - self.prefix_leg[ya * sat_w + xb]
            - self.prefix_leg[yb * sat_w + xa])
            .max(0.0);
        let blocked_count = (self.prefix_blocked[yb * sat_w + xb]
            + self.prefix_blocked[ya * sat_w + xa])
            .saturating_sub(
                self.prefix_blocked[ya * sat_w + xb] + self.prefix_blocked[yb * sat_w + xa],
            );

        let center = self.cell_index(cx, cy);
        let mean_leg = if count > 0 {
            (sum_leg / count as f64) as f32
        } else {
            self.legibility[center]
        };
        let blocked = if blocked_count == 0 {
            None
        } else if !need_reason {
            Some(DeadZoneReason::UserBlocked)
        } else {
            let mut found = None;
            'scan: for iy in ya..yb {
                for ix in xa..xb {
                    let idx = iy * self.width + ix;
                    if self.cells[idx] != CellState::Clear {
                        found = Some(match self.cells[idx] {
                            CellState::AutoBlur => DeadZoneReason::TooBlurry,
                            CellState::AutoShadow => DeadZoneReason::Shadow,
                            CellState::AutoClutter => DeadZoneReason::Clutter,
                            CellState::Unmapped => DeadZoneReason::Unmapped,
                            CellState::UserDeadZone | CellState::Clear => {
                                DeadZoneReason::UserBlocked
                            }
                        });
                        break 'scan;
                    }
                }
            }
            found
        };
        (blocked, mean_leg, self.surface_name(center))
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
        let (blocked, leg, surf) = self.footprint_summary(cx, cy, [sx, sy], true);
        if blocked.is_none() {
            return PlacementResult {
                position: [cx, cy],
                clamped: !desired[0].is_finite()
                    || !desired[1].is_finite()
                    || (cx - desired[0]).abs() > 1e-3
                    || (cy - desired[1]).abs() > 1e-3,
                blocked_by: None,
                legibility: leg,
                legibility_known: self.legibility_at(cx, cy).is_some(),
                surface: surf.map(str::to_string),
            };
        }

        let mut best_full: Option<(f32, [f32; 2], f32, usize)> = None;
        let mut best_cell: Option<(f32, [f32; 2], f32, usize)> = None;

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
                    best_cell = Some((cell_cost, [u, v], self.legibility[idx], idx));
                }
                let (b, fl, _) = self.footprint_summary(u, v, screen_size, false);
                if b.is_none() {
                    let full_cost = dist - fl * 0.18;
                    if best_full.as_ref().is_none_or(|b| full_cost < b.0) {
                        best_full = Some((full_cost, [u, v], fl, self.cell_index(u, v)));
                    }
                }
            }
        }

        if let Some((_, pos, leg, surf_idx)) = best_full.or(best_cell) {
            PlacementResult {
                position: pos,
                clamped: true,
                blocked_by: blocked,
                legibility: leg,
                legibility_known: self.legibility_at(pos[0], pos[1]).is_some(),
                surface: self.surface_name(surf_idx).map(str::to_string),
            }
        } else {
            PlacementResult {
                position: [cx, cy],
                clamped: true,
                blocked_by: blocked,
                legibility: leg,
                legibility_known: self.legibility_at(cx, cy).is_some(),
                surface: surf.map(str::to_string),
            }
        }
    }

    /// Returns up to `limit` well-spaced legible anchor spots across distinct mapped surfaces.
    #[must_use]
    pub fn safe_spots(&self, screen_size: [f32; 2], limit: usize) -> Vec<SafeSpot> {
        if limit == 0 {
            return Vec::new();
        }
        let hw = super::finite_or(screen_size[0], 0.24).clamp(0.06, 0.8) * 0.5;
        let hh = super::finite_or(screen_size[1], 0.24).clamp(0.06, 0.8) * 0.5;
        let mut candidates = Vec::new();
        for iy in 0..self.height {
            let v = ((iy as f32 + 0.5) / self.height as f32).clamp(hh, 1.0 - hh);
            for ix in 0..self.width {
                let idx = iy * self.width + ix;
                if self.cells[idx] != CellState::Clear {
                    continue;
                }
                let u = ((ix as f32 + 0.5) / self.width as f32).clamp(hw, 1.0 - hw);
                let (b, fl, fs) = self.footprint_summary(u, v, screen_size, false);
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
                        surface: fs.map(str::to_string),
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

    /// Computes per-surface cell counts, blur/light averages, and policy allow flags in one pass.
    #[must_use]
    pub fn surface_stats(
        &self,
        config: &CompanionConfig,
        surfaces: &[(String, [f32; 4])],
    ) -> Vec<SurfaceZoneStats> {
        #[derive(Default, Clone, Copy)]
        struct Acc {
            clear: usize,
            blur: usize,
            shadow: usize,
            blocked: usize,
            blur_sum: f32,
            blur_n: usize,
            light_sum: f32,
        }
        let mut accs = vec![Acc::default(); self.surface_table.len()];
        for (idx, sid) in self.surface_ids.iter().enumerate() {
            let Some(si) = sid.map(usize::from) else {
                continue;
            };
            let Some(acc) = accs.get_mut(si) else {
                continue;
            };
            match self.cells[idx] {
                CellState::Clear => acc.clear += 1,
                CellState::AutoBlur => acc.blur += 1,
                CellState::AutoShadow => acc.shadow += 1,
                CellState::AutoClutter | CellState::UserDeadZone | CellState::Unmapped => {
                    acc.blocked += 1;
                }
            }
            if let Some(px) = self.blur_px[idx] {
                acc.blur_sum += px;
                acc.blur_n += 1;
            }
            acc.light_sum += self.light[idx];
        }
        let mut stats = Vec::with_capacity(surfaces.len());
        for (id, _) in surfaces {
            let acc = self
                .surface_table
                .iter()
                .position(|name| name == id)
                .and_then(|si| accs.get(si))
                .copied()
                .unwrap_or_default();
            let total = acc.clear + acc.blur + acc.shadow + acc.blocked;
            let in_allow = config.allowed_surfaces.is_empty()
                || config.allowed_surfaces.iter().any(|a| a == id);
            let in_block = config.blocked_surfaces.iter().any(|b| b == id);
            stats.push(SurfaceZoneStats {
                surface: id.clone(),
                clear_cells: acc.clear,
                blur_cells: acc.blur,
                shadow_cells: acc.shadow,
                blocked_cells: acc.blocked,
                legible_fraction: if total > 0 {
                    acc.clear as f32 / total as f32
                } else {
                    0.0
                },
                avg_blur_px: (acc.blur_n > 0).then(|| acc.blur_sum / acc.blur_n as f32),
                avg_light: if total > 0 {
                    acc.light_sum / total as f32
                } else {
                    1.0
                },
                allowed: in_allow && !in_block,
            });
        }
        stats
    }

    /// Resolves a spatial memory pin near `desired` (`[x, y]` in `0..1`) with `pin_size`,
    /// staying on `target_surface` (when mapped and given) and nudging clear of blocked cells or
    /// extra `(label, [x, y], radius)` obstacles. Returns `(position, nudged, reason)`.
    #[must_use]
    pub fn resolve_pin(
        &self,
        desired: [f32; 2],
        pin_size: [f32; 2],
        target_surface: Option<&str>,
        obstacles: &[(&str, [f32; 2], f32)],
    ) -> ([f32; 2], bool, Option<String>) {
        let cx = if desired[0].is_finite() {
            desired[0]
        } else {
            0.5
        }
        .clamp(0.04, 0.96);
        let cy = if desired[1].is_finite() {
            desired[1]
        } else {
            0.5
        }
        .clamp(0.04, 0.96);
        let hw = super::finite_or(pin_size[0], 0.24).clamp(0.04, 0.5) * 0.5;
        let hh = super::finite_or(pin_size[1], 0.24).clamp(0.04, 0.5) * 0.5;
        let has_surf =
            target_surface.is_some_and(|sid| self.surface_table.iter().any(|s| s == sid));
        let hit = |u: f32, v: f32| -> Option<String> {
            for &(label, pos, rad) in obstacles {
                if (u - pos[0]).hypot(v - pos[1]) < rad + hw.min(hh) * 0.6 {
                    return Some(label.to_string());
                }
            }
            if has_surf && self.surface_name(self.cell_index(u, v)) != target_surface {
                return target_surface.map(|s| format!("Outside {s}"));
            }
            self.footprint_summary(u, v, pin_size, true)
                .0
                .map(|r| r.label().to_string())
        };
        let Some(why) = hit(cx, cy) else {
            return ([cx, cy], false, None);
        };
        let mut best_full: Option<(f32, [f32; 2])> = None;
        let mut best_cell: Option<(f32, [f32; 2])> = None;
        for iy in 0..self.height {
            let v = ((iy as f32 + 0.5) / self.height as f32).clamp(hh, 1.0 - hh);
            for ix in 0..self.width {
                let idx = iy * self.width + ix;
                if self.cells[idx] != CellState::Clear
                    || (has_surf && self.surface_name(idx) != target_surface)
                {
                    continue;
                }
                let u = ((ix as f32 + 0.5) / self.width as f32).clamp(hw, 1.0 - hw);
                if obstacles
                    .iter()
                    .any(|&(_, p, r)| (u - p[0]).hypot(v - p[1]) < r + hw.min(hh) * 0.6)
                {
                    continue;
                }
                let cost = (u - cx).hypot(v - cy) - self.legibility[idx] * 0.08;
                if best_cell.is_none_or(|b| cost < b.0) {
                    best_cell = Some((cost, [u, v]));
                }
                if self.footprint_summary(u, v, pin_size, false).0.is_none()
                    && best_full.is_none_or(|b| cost < b.0)
                {
                    best_full = Some((cost, [u, v]));
                }
            }
        }
        let pos = best_full.or(best_cell).map_or([cx, cy], |b| b.1);
        (pos, true, Some(why))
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
            rect: [0.0, 0.0, 0.25, 1.0],
            reason: DeadZoneReason::Window,
            outline: Vec::new(),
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
    fn surface_outlines_not_their_boxes_decide_what_is_mapped() {
        let cfg = CompanionConfig {
            stay_on_mapped_surfaces: true,
            ..Default::default()
        };
        // A diamond filling the frame: its bounding box is the whole frame, its corners are not.
        let diamond = SurfaceShape {
            id: "diamond".into(),
            bounds: [0.0, 0.0, 1.0, 1.0],
            outline: vec![[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5]],
        };
        assert!(diamond.contains(0.5, 0.5));
        assert!(!diamond.contains(0.05, 0.05));
        assert!(!diamond.contains(0.95, 0.95));
        // No outline: the box is the surface.
        assert!(SurfaceShape::rect("box", [0.0, 0.0, 1.0, 1.0]).contains(0.05, 0.05));

        let map = SafeMap::build_shapes(&cfg, &[diamond], None, None, &[]);
        let corner = map.cell_index(0.02, 0.02);
        let middle = map.cell_index(0.5, 0.5);
        assert_eq!(map.cells[corner], CellState::Unmapped);
        assert_eq!(map.cells[middle], CellState::Clear);
        assert_eq!(map.cell_at(0.02, 0.02), CellState::Unmapped);
        assert_eq!(map.cell_at(f32::NAN, 0.5), CellState::Clear);
        assert_eq!(map.surface_name(middle), Some("diamond"));
        assert_eq!(map.surface_name(corner), None);
        // Asked for the corner, the companion is moved onto the diamond.
        let placed = map.resolve([0.08, 0.08], [0.1, 0.1]);
        assert!(placed.clamped);
        assert_eq!(placed.surface.as_deref(), Some("diamond"));

        // The same surface known only by its box maps the corner too.
        let boxed = SafeMap::build(
            &cfg,
            &[("diamond".into(), [0.0, 0.0, 1.0, 1.0])],
            None,
            None,
        );
        assert_eq!(boxed.cells[corner], CellState::Clear);
    }

    #[test]
    fn an_outlined_dead_zone_blocks_its_outline_not_its_box() {
        let mut cfg = CompanionConfig::default();
        cfg.dead_zones.push(DeadZone {
            rect: [0.0, 0.0, 1.0, 1.0],
            outline: vec![[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5]],
            ..DeadZone::default()
        });
        let wall = [("wall".to_string(), [0.0, 0.0, 1.0, 1.0])];
        let map = SafeMap::build(&cfg, &wall, None, None);
        // Inside the box, outside the diamond: still usable.
        assert_eq!(map.cell_at(0.02, 0.02), CellState::Clear);
        assert_eq!(map.cell_at(0.98, 0.98), CellState::Clear);
        assert_eq!(map.cell_at(0.5, 0.5), CellState::UserDeadZone);
        // The same zone as a plain rectangle blocks the whole box.
        cfg.dead_zones[0].outline.clear();
        let boxed = SafeMap::build(&cfg, &wall, None, None);
        assert_eq!(boxed.cell_at(0.02, 0.02), CellState::UserDeadZone);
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

    #[test]
    fn unscanned_map_reports_none_for_legibility_at_and_adaptive_x_height_scales() {
        let map = SafeMap::build(&CompanionConfig::default(), &[], None, None);
        assert!(!map.has_scan_blur());
        assert_eq!(map.legibility_at(0.5, 0.5), None);
        assert!(!map.resolve([0.5, 0.5], [0.24, 0.24]).legibility_known);

        assert!(SafeMap::adaptive_x_height_px(1080, 0.0, false) >= 12.0);
        assert!(SafeMap::adaptive_x_height_px(1080, 10.0, false) >= 20.0);
        assert!(
            SafeMap::adaptive_x_height_px(1080, 0.0, true)
                > SafeMap::adaptive_x_height_px(1080, 0.0, false)
        );
        let cfg = CompanionConfig {
            adaptive_text_scale: false,
            max_blur_px: 7.0,
            ..Default::default()
        };
        assert!((SafeMap::blur_limit_for_output(&cfg, 1080) - 7.0).abs() < 1e-6);
        let adaptive_cfg = CompanionConfig {
            adaptive_text_scale: true,
            far_away: true,
            ..Default::default()
        };
        assert!(SafeMap::blur_limit_for_output(&adaptive_cfg, 1080) >= 12.0);
    }
}
