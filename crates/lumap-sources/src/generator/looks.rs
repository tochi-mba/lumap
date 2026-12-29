//! The second batch of generators: the ones the built-in looks are made of. Edge effects for
//! mapped boxes and frames, facade effects and party (water, fire and sky are in `nature`).
//! Every one is a pure function of `t` on a canvas of any shape so the oracle can test it, and
//! keeps its per-frame setup (blocks, windows, the cube) outside the per-pixel closure with no
//! allocation inside it. What a look does not light is true black: a projector throws nothing
//! there, so the wall keeps its own colour and a neighbouring surface is not washed out.

use super::canvas::{cover, off_line, smoothstep, Canvas};
use super::{hash, hsv_to_rgb, value_noise};
use crate::Frame;
use lumap_core::project::{GeneratorKind, DISCO_BEATS_PER_SECOND};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::sync::Arc;

/// Maximum board dimension for `Blocks` so stack memory stays bounded on extreme aspect ratios.
const MAX_BOARD: usize = 24;
/// How many pieces land before the stack fades away and starts again.
const BLOCKS_LANDING: u32 = 17;

/// Seven classic four-block falling pieces `(dx, dy)` in local coordinates.
const PIECES: [[(i32, i32); 4]; 7] = [
    [(0, 0), (1, 0), (2, 0), (3, 0)], // I
    [(0, 0), (1, 0), (0, 1), (1, 1)], // O
    [(0, 0), (1, 0), (2, 0), (1, 1)], // T
    [(1, 0), (2, 0), (0, 1), (1, 1)], // S
    [(0, 0), (1, 0), (1, 1), (2, 1)], // Z
    [(0, 0), (0, 1), (1, 1), (2, 1)], // J
    [(2, 0), (0, 1), (1, 1), (2, 1)], // L
];

/// Cell counts that scale with canvas shape (like `architectural::bauhaus`) so bricks, windows,
/// and blocks stay about the same physical size on a door and on a wide wall.
fn grid_size(base_cols: f64, base_rows: f64, c: Canvas) -> (usize, usize) {
    (
        (base_cols * c.ax).round().max(2.0) as usize,
        (base_rows * c.ay).round().max(2.0) as usize,
    )
}

/// Rotated piece cells normalized to `(0, 0)`, plus piece width and height.
fn rotated_piece(kind: usize, rot: usize) -> ([(usize, usize); 4], usize, usize) {
    let raw = PIECES[kind % PIECES.len()].map(|(x, y)| match rot % 4 {
        1 => (-y, x),
        2 => (-x, -y),
        3 => (y, -x),
        _ => (x, y),
    });
    let min_x = raw.iter().map(|p| p.0).min().unwrap_or(0);
    let min_y = raw.iter().map(|p| p.1).min().unwrap_or(0);
    let cells = raw.map(|(x, y)| ((x - min_x) as usize, (y - min_y) as usize));
    let w = cells.iter().map(|p| p.0 + 1).max().unwrap_or(1);
    let h = cells.iter().map(|p| p.1 + 1).max().unwrap_or(1);
    (cells, w, h)
}

/// Smooth transition after one or more rows clear on the immediately preceding step.
#[derive(Debug, Clone, PartialEq)]
struct ClearAnim {
    pre_cells: [[u8; MAX_BOARD]; MAX_BOARD],
    cleared_mask: u32,
    fall: f64,
}

/// The tetromino stack at one moment (`cells[row_from_bottom][col]`, `0` empty, `1..=7` piece).
/// Active piece cells, resting column, current top row from the top of the board, shade, and
/// landing highlight boost (`0.16` while falling, fading smoothly to `0` at touchdown).
type FallingPiece = ([(usize, usize); 4], usize, f64, u8, f64);

#[derive(Debug, Clone, PartialEq)]
struct Stack {
    cols: usize,
    rows: usize,
    cells: [[u8; MAX_BOARD]; MAX_BOARD],
    falling: Option<FallingPiece>,
    /// Active row-clear transition for the slot that just landed, if any rows cleared.
    clear_anim: Option<ClearAnim>,
    /// Total complete lines cleared so far in this cycle.
    lines_cleared: usize,
    /// Overall brightness (`1` while growing, fading to `0` before restarting).
    gain: f64,
}

impl Stack {
    fn empty(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: [[0; MAX_BOARD]; MAX_BOARD],
            falling: None,
            clear_anim: None,
            lines_cleared: 0,
            gain: 1.0,
        }
    }

    fn fits(&self, piece: &[(usize, usize); 4], col: usize, bottom: usize) -> bool {
        piece.iter().all(|&(dx, dy)| {
            let (cx, ry) = (col + dx, bottom + dy);
            cx < self.cols && ry < self.rows && self.cells[ry][cx] == 0
        })
    }

    fn land_row(&self, piece: &[(usize, usize); 4], col: usize, h: usize) -> Option<usize> {
        let top_start = self.rows.checked_sub(h)?;
        if !self.fits(piece, col, top_start) {
            return None;
        }
        let mut bottom = top_start;
        while bottom > 0 && self.fits(piece, col, bottom - 1) {
            bottom -= 1;
        }
        Some(bottom)
    }

    fn best_drop(&self, kind: usize, nth: u32) -> Option<([(usize, usize); 4], usize, usize)> {
        let base_rot = (hash(i64::from(nth), 3, 11) * 4.0) as usize;
        let mut best: Option<(i32, [(usize, usize); 4], usize, usize)> = None;
        for r_off in 0..4 {
            let (piece, pw, ph) = rotated_piece(kind, base_rot + r_off);
            let max_col = self.cols.saturating_sub(pw);
            let start = (hash(i64::from(nth), r_off as i64, 5) * (max_col + 1) as f64) as usize;
            for step in 0..=max_col {
                let col = (start + step) % (max_col + 1);
                let Some(bottom) = self.land_row(&piece, col, ph) else {
                    continue;
                };
                // Lower score is better: reward completing full rows and staying low.
                let mut completed = 0i32;
                for &(_, dy) in &piece {
                    let row = bottom + dy;
                    let added = piece.iter().filter(|&&(_, pdy)| pdy == dy).count();
                    let had = self.cells[row][..self.cols]
                        .iter()
                        .filter(|&&c| c != 0)
                        .count();
                    if had + added == self.cols {
                        completed += 1;
                    }
                }
                let score = (bottom as i32) * 4 - completed * 40 + (ph as i32) * 2;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, piece, col, bottom));
                }
            }
        }
        best.map(|(_, piece, col, bottom)| (piece, col, bottom))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn clear_full_lines(&mut self) -> Option<usize> {
        let mut last = None;
        let mut row = 0;
        while row < self.rows {
            if self.cells[row][..self.cols].iter().all(|&c| c != 0) {
                last = Some(row);
                for up in row..self.rows - 1 {
                    self.cells[up] = self.cells[up + 1];
                }
                self.cells[self.rows - 1] = [0; MAX_BOARD];
                self.lines_cleared += 1;
            } else {
                row += 1;
            }
        }
        last
    }

    /// Clears complete lines and, if the wall fill exceeds `max_filled`, the fullest row,
    /// returning a bitmask of the cleared original row indices.
    fn clear_rows_tracking(&mut self, max_filled: usize) -> u32 {
        let mut orig: [usize; MAX_BOARD] = std::array::from_fn(|i| i);
        let mut mask = 0u32;
        let mut row = 0;
        while row < self.rows {
            if self.cells[row][..self.cols].iter().all(|&c| c != 0) {
                mask |= 1u32 << orig[row];
                for up in row..self.rows - 1 {
                    self.cells[up] = self.cells[up + 1];
                    orig[up] = orig[up + 1];
                }
                self.cells[self.rows - 1] = [0; MAX_BOARD];
                self.lines_cleared += 1;
            } else {
                row += 1;
            }
        }
        if self.filled() > max_filled {
            if let Some((full_row, _)) = self.cells[..self.rows]
                .iter()
                .enumerate()
                .max_by_key(|(_, r)| r[..self.cols].iter().filter(|&&c| c != 0).count())
            {
                mask |= 1u32 << orig[full_row];
                for up in full_row..self.rows - 1 {
                    self.cells[up] = self.cells[up + 1];
                    orig[up] = orig[up + 1];
                }
                self.cells[self.rows - 1] = [0; MAX_BOARD];
                self.lines_cleared += 1;
            }
        }
        mask
    }

    fn filled(&self) -> usize {
        self.cells[..self.rows]
            .iter()
            .map(|r| r[..self.cols].iter().filter(|&&c| c != 0).count())
            .sum()
    }
}

/// The tetromino stack at time `t` on a `cols` by `rows` board. A piece lands every second;
/// complete rows clear with a smooth fade and drop; after 17 steps the stack fades to black before
/// restarting at `t = 17.0` (exact 20 s loop). Three pieces are placed at `t = 0`.
fn stack_at_size(t: f64, cols: usize, rows: usize) -> Stack {
    let (cols, rows) = (cols.clamp(4, MAX_BOARD), rows.clamp(4, MAX_BOARD));
    let cycle = (t + 3.0).rem_euclid(20.0);
    let slot = cycle.floor() as u32;
    let fall = cycle - cycle.floor();
    let mut stack = Stack::empty(cols, rows);
    let max_filled = (cols * rows * 32) / 100;
    let limit = slot.min(BLOCKS_LANDING);
    for nth in 0..limit {
        let kind = (hash(i64::from(nth), 1, 3) * PIECES.len() as f64) as usize;
        if let Some((piece, col, bottom)) = stack.best_drop(kind, nth) {
            for &(dx, dy) in &piece {
                stack.cells[bottom + dy][col + dx] = (kind % 7) as u8 + 1;
            }
            let pre_cells = (nth + 1 == limit && slot <= BLOCKS_LANDING).then_some(stack.cells);
            let mask = stack.clear_rows_tracking(max_filled);
            if let Some(pre) = pre_cells.filter(|_| mask != 0) {
                stack.clear_anim = Some(ClearAnim {
                    pre_cells: pre,
                    cleared_mask: mask,
                    fall,
                });
            }
        }
    }
    if slot < BLOCKS_LANDING {
        let kind = (hash(i64::from(slot), 1, 3) * PIECES.len() as f64) as usize;
        if let Some((piece, col, bottom)) = stack.best_drop(kind, slot) {
            let ph = piece.iter().map(|p| p.1 + 1).max().unwrap_or(1);
            let rest_top = (rows.saturating_sub(bottom + ph)) as f64;
            let start_top = -(ph as f64);
            let cur_top = start_top + (rest_top - start_top) * fall;
            let boost = 0.16 * (1.0 - smoothstep(0.85, 1.0, fall));
            stack.falling = Some((piece, col, cur_top, (kind % 7) as u8 + 1, boost));
        }
    }
    stack.gain = 1.0 - smoothstep(17.5, 19.75, cycle);
    stack
}

fn render_bricks(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (cols, rows) = grid_size(4.0, 8.0, c);
    let (fc, fr) = (cols as f64, rows as f64);
    let wide = c.w as usize;
    let mut height = c.layer();
    for y in 0..c.h {
        let (_, v) = c.uv(0, y);
        let gv = v * fr;
        let row = gv.floor();
        let fv = gv - row;
        let ri = row as i64;
        let offset = if ri % 2 == 0 { 0.0 } else { 0.5 / fc };
        let tall = cover((fv - 0.1).min(1.0 - fv) / fr, c.dv);
        let vy = smoothstep(0.10, 0.24, fv) * smoothstep(1.0, 0.86, fv);
        let row_idx = y as usize * wide;
        for x in 0..c.w {
            let (u, _) = c.uv(x, y);
            let gu = (u + offset) * fc;
            let col = gu.floor();
            let fu = gu - col;
            let edge = cover((fu - 0.05).min(1.0 - fu) / fc, c.du) * tall;
            if edge <= 0.0 {
                height[row_idx + x as usize] = 0.0;
                continue;
            }
            let vx = smoothstep(0.05, 0.16, fu) * smoothstep(1.0, 0.89, fu);
            let grain = (gu * 19.0).sin() * (gv * 27.0).cos() * 0.002;
            let tilt = (hash(col as i64, ri, 17) - 0.5) * 0.006;
            height[row_idx + x as usize] = (0.032 + tilt + grain) * vx * vy;
        }
    }
    let shaded = Arc::new(super::helpers::relief(&c, &height));
    super::scratch::give_layer(Arc::new(height));
    let lit = Arc::clone(&shaded);
    let frame = c.shade(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let gv = v * fr;
        let row = gv.floor();
        let fv = gv - row;
        let ri = row as i64;
        let offset = if ri % 2 == 0 { 0.0 } else { 0.5 / fc };
        let gu = (u + offset) * fc;
        let col = gu.floor();
        let fu = gu - col;
        let brick = cover((fu - 0.05).min(1.0 - fu) / fc, c.du)
            * cover((fv - 0.1).min(1.0 - fv) / fr, c.dv);
        if brick <= 0.0 {
            return 0.0;
        }
        let breathe = (t * 1.3 - (col + row * 0.5) * 0.6).sin().mul_add(0.35, 0.6);
        (breathe * lit[y as usize * wide + x as usize] * brick).clamp(0.0, 1.0)
    });
    super::scratch::give_layer(shaded);
    frame
}

fn render_windows(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (cols, rows) = grid_size(6.0, 5.0, c);
    let (fc, fr) = (cols as f64, rows as f64);
    let lit: Vec<f64> = (0..cols * rows)
        .map(|idx| {
            let col = (idx % cols) as i64;
            let row = (idx / cols) as i64;
            let clock = t * 0.25 + hash(col, row, 7) * 10.0;
            let lvl = value_noise(col as f64 * 3.1, row as f64 * 2.7, clock);
            ((lvl - 0.45) / 0.2).clamp(0.0, 1.0)
        })
        .collect();
    c.shade(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (gu, gv) = (u * fc, v * fr);
        let (col, row) = ((gu as usize).min(cols - 1), (gv as usize).min(rows - 1));
        let (fu, fv) = (gu - col as f64, gv - row as f64);
        let pane = cover((fu - 0.15).min(0.85 - fu) / fc, c.du)
            * cover((fv - 0.15).min(0.85 - fv) / fr, c.dv);
        if pane <= 0.0 {
            return 0.0;
        }
        let room_lit = lit[row * cols + col];
        if room_lit <= 0.0 {
            return 0.0;
        }
        let (ci, ri) = (col as i64, row as i64);
        let pu = ((fu - 0.15) / 0.70).clamp(0.0, 1.0);
        let pv = ((fv - 0.15) / 0.70).clamp(0.0, 1.0);
        let glass = 0.85 + 0.15 * (fv * PI).sin();
        let mut curtain = 1.0;
        if hash(ci, ri, 13) < 0.70 {
            let drape_w = 0.18 + 0.09 * hash(ci, ri, 23) + 0.06 * (pv * PI).sin();
            let left = smoothstep(drape_w + 0.04, drape_w - 0.03, pu);
            let right = if hash(ci, ri, 29) < 0.75 {
                smoothstep(1.0 - drape_w - 0.04, 1.0 - drape_w + 0.03, pu)
            } else {
                0.0
            };
            curtain = 1.0 - left.max(right) * (0.56 + 0.14 * (pu * 24.0).sin());
        }
        let mut person = 1.0;
        if hash(ci, ri, 19) < 0.45 {
            let phase = hash(ci, ri, 31) * TAU;
            let px0 = 0.38 + 0.24 * hash(ci, ri, 37) + 0.025 * (t * 0.45 + phase).sin();
            let head = ((pu - px0) / 0.105).hypot((pv - 0.54) / 0.125);
            let torso = ((pu - px0) / 0.24).hypot((pv - 0.88) / 0.22);
            let body =
                (1.0 - smoothstep(0.88, 1.08, head)).max(1.0 - smoothstep(0.88, 1.08, torso));
            person = 1.0 - 0.84 * body;
        }
        room_lit * glass * curtain * person * pane
    })
}

fn render_blocks(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (raw_c, raw_r) = grid_size(10.0, 10.0, c);
    let cols = raw_c.min(MAX_BOARD);
    let rows = raw_r.min(MAX_BOARD);
    let stack = stack_at_size(t, cols, rows);
    let (fc, fr) = (cols as f64, rows as f64);
    let clear_state = stack
        .clear_anim
        .as_ref()
        .filter(|a| a.fall < 0.60)
        .map(|a| {
            let drop_t = smoothstep(0.20, 0.58, a.fall);
            let fade = 1.0 - smoothstep(0.05, 0.35, a.fall);
            let glint = if a.fall < 0.35 {
                (PI * (a.fall / 0.35)).sin() * 0.25
            } else {
                0.0
            };
            let mut shifts = [None; MAX_BOARD];
            let mut cleared_below = 0.0;
            for (r, slot) in shifts.iter_mut().enumerate().take(rows) {
                if (a.cleared_mask >> r) & 1 != 0 {
                    cleared_below += 1.0;
                } else {
                    *slot = Some(cleared_below * drop_t);
                }
            }
            (a.pre_cells, shifts, fade, glint)
        });
    c.shade(color, move |x, y| {
        if stack.gain <= 0.0 {
            return 0.0;
        }
        let (u, v) = c.uv(x, y);
        let (gu, gv) = (u * fc, v * fr);
        let col = (gu as usize).min(cols - 1);
        let down = (gv as usize).min(rows - 1);
        let (fu, fv) = (gu - col as f64, gv - down as f64);
        let wide = cover((fu - 0.08).min(1.0 - fu) / fc, c.du);
        if wide <= 0.0 {
            return 0.0;
        }
        let row = rows - 1 - down;
        let mut lum = 0.0_f64;
        if let Some((pre_cells, shifts, fade, glint)) = clear_state {
            for (orig_r, (row_cells, shift)) in pre_cells.iter().zip(shifts).enumerate().take(rows)
            {
                let cell = row_cells[col];
                if cell == 0 {
                    continue;
                }
                let shade = 0.56 + 0.06 * f64::from(cell - 1);
                if let Some(shift) = shift {
                    let cell_top = (rows - 1) as f64 - (orig_r as f64 - shift);
                    let into = gv - cell_top;
                    if (-0.1..=1.1).contains(&into) {
                        let tall = cover((into - 0.08).min(1.0 - into) / fr, c.dv);
                        lum = lum.max(shade * stack.gain * tall);
                    }
                } else if fade > 0.0 {
                    let into = gv - (rows - 1 - orig_r) as f64;
                    if (-0.1..=1.1).contains(&into) {
                        let tall = cover((into - 0.08).min(1.0 - into) / fr, c.dv);
                        lum = lum.max((shade * fade + glint) * stack.gain * tall);
                    }
                }
            }
        } else {
            let cell = stack.cells[row][col];
            if cell != 0 {
                let shade = 0.56 + 0.06 * f64::from(cell - 1);
                let tall = cover((fv - 0.08).min(1.0 - fv) / fr, c.dv);
                lum = shade * stack.gain * tall;
            }
        }
        if let Some((piece, pcol, top, shade_id, boost)) = stack.falling {
            let ph = piece.iter().map(|p| p.1 + 1).max().unwrap_or(1);
            for &(dx, dy) in &piece {
                if pcol + dx == col {
                    let cell_top = top + (ph - 1 - dy) as f64;
                    let into = gv - cell_top;
                    if (-0.1..=1.1).contains(&into) {
                        let b = 0.56 + 0.06 * f64::from(shade_id - 1) + boost;
                        lum = lum.max(b * cover((into - 0.08).min(1.0 - into) / fr, c.dv));
                    }
                }
            }
        }
        lum * wide
    })
}

/// How bright a scanning bar at `pos` makes the point `coord` along its sweep: the bar, and the
/// trail fading out behind it. Nothing ahead of it.
fn sweep(coord: f64, pos: f64) -> f64 {
    let bar = (1.0 - (coord - pos).abs() / 0.06).clamp(0.0, 1.0).powi(2);
    let trail = if coord < pos {
        (1.0 - (pos - coord) / 0.35).clamp(0.0, 1.0) * 0.25
    } else {
        0.0
    };
    bar + trail
}

/// The twelve edges of a cube turning with time, as pairs of points in the square measure.
fn cube_edges(t: f64) -> [((f64, f64), (f64, f64)); 12] {
    const CORNERS: [[f64; 3]; 8] = [
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ];
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let (a, b) = (t * 0.7, t * 0.45);
    let (sa, ca, sb, cb) = (a.sin(), a.cos(), b.sin(), b.cos());
    // Rotated and seen in perspective. No corner is ever as much as 0.4 from the middle, so
    // the edges of the picture stay black.
    let project = |p: [f64; 3]| {
        let (x1, z1) = (p[0] * ca - p[2] * sa, p[0] * sa + p[2] * ca);
        let (y2, z2) = (p[1] * cb - z1 * sb, p[1] * sb + z1 * cb);
        let d = 3.2 + z2;
        (0.62 * x1 / d, 0.62 * y2 / d)
    };
    EDGES.map(|(i, j)| (project(CORNERS[i]), project(CORNERS[j])))
}

/// Extracts `(Option<hue_shift>, brightness)` from a tint color so multi-hue looks stay colourful
/// even when given a single-hue default tint (while still dimming faithfully for audio/blackout).
fn color_anchor(color: [f32; 4]) -> (Option<f64>, [f32; 4]) {
    let r = f64::from(color[0].clamp(0.0, 1.0));
    let g = f64::from(color[1].clamp(0.0, 1.0));
    let b = f64::from(color[2].clamp(0.0, 1.0));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta < 1e-4 {
        None
    } else if (max - r).abs() < 1e-6 {
        Some(((g - b) / delta).rem_euclid(6.0) / 6.0)
    } else if (max - g).abs() < 1e-6 {
        Some(((b - r) / delta + 2.0) / 6.0)
    } else {
        Some(((r - g) / delta + 4.0) / 6.0)
    };
    let gate = |ch: f64| (max * smoothstep(0.0, 0.05, ch)) as f32;
    (hue, [gate(r), gate(g), gate(b), color[3]])
}

/// Exact signed distance to a true upright heart: bottom point at `(0, 0)`, sharp top cleft at
/// `(0, 1)`, and two semicircular upper lobes centred at `(+-0.25, 0.75)`.
fn sd_heart(px: f64, py: f64) -> f64 {
    let x = px.abs();
    if py + x > 1.0 {
        let dx = x - 0.25;
        let dy = py - 0.75;
        dx.hypot(dy) - 0.5 * FRAC_1_SQRT_2
    } else {
        let d1 = x * x + (py - 1.0).powi(2);
        let m = 0.5 * (x + py).max(0.0);
        let d2 = (x - m).powi(2) + (py - m).powi(2);
        d1.min(d2).sqrt() * (x - py).signum()
    }
}

/// Brightness of a crisp glowing heart outline from signed distance `d` and pixel width `edge_px`.
fn heart_outline(d: f64, edge_px: f64) -> f64 {
    let rim = 1.0 - smoothstep(0.0, 0.075 + 2.0 * edge_px, d.abs());
    let fill = if d < 0.0 {
        0.20 + 0.26 * smoothstep(-0.36, 0.0, d)
    } else {
        0.0
    };
    let halo = if d > 0.0 {
        (1.0 - d / 0.20).clamp(0.0, 1.0).powi(3) * 0.24
    } else {
        0.0
    };
    rim.max(fill).max(halo)
}

/// Five vivid disco floor hues; magenta and gold keep full red (`1.0`) for peak/beat checks.
const DISCO_PALETTE: [[f64; 3]; 5] = [
    [1.0, 0.14, 0.58],
    [0.10, 0.78, 1.0],
    [1.0, 0.74, 0.08],
    [0.16, 0.92, 0.42],
    [0.42, 0.24, 1.0],
];

/// Six jewel-toned stained-glass hues for the kaleidoscope facets.
const GLASS_HUES: [f64; 6] = [0.02, 0.11, 0.36, 0.52, 0.64, 0.84];

fn render_disco(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (hue_shift, tint) = color_anchor(color);
    let beats = t * DISCO_BEATS_PER_SECOND;
    let beat = beats.floor() as i64;
    let fade = 1.0 - beats.rem_euclid(1.0) * 0.5;
    c.paint(tint, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (gu, gv) = (u * 8.0, v * 8.0);
        let (col, row) = (gu.floor(), gv.floor());
        let (ci, ri) = (col as i64, row as i64);
        // Roughly half the tiles stay dark on each beat (black gaps between lit panels).
        if hash(ci, ri, beat) <= 0.50 {
            return [0.0, 0.0, 0.0];
        }
        let (fu, fv) = (gu - col, gv - row);
        let tile = cover((fu - 0.06).min(1.0 - fu) / 8.0, c.du)
            * cover((fv - 0.06).min(1.0 - fv) / 8.0, c.dv);
        if tile <= 0.0 {
            return [0.0, 0.0, 0.0];
        }
        let wave_idx = (ci + ri + beat * 2).rem_euclid(5) as usize;
        let base = hue_shift.map_or(DISCO_PALETTE[wave_idx], |shift| {
            let h = (shift + wave_idx as f64 / 5.0).rem_euclid(1.0);
            hsv_to_rgb(h, 0.92, 1.0)
        });
        let edge_dist = (fu - 0.5).abs().max((fv - 0.5).abs()) * 2.0;
        let panel = 0.86 + 0.14 * (1.0 - smoothstep(0.65, 1.0, edge_dist));
        let k = fade * tile * panel;
        [base[0] * k, base[1] * k, base[2] * k]
    })
}

fn render_kaleidoscope(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (hue_shift, tint) = color_anchor(color);
    let shift = hue_shift.unwrap_or(0.0);
    let wedge = TAU / 8.0;
    let half_wedge = wedge * 0.5;
    let radius = 0.48;
    let rings = 5.0;
    let seam_soft = (c.px * 10.5).max(0.015);
    c.paint(tint, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (dx, dy) = c.sq(u, v);
        let r = dx.hypot(dy);
        let outer = cover(radius - r, c.px);
        if outer <= 0.0 {
            return [0.0, 0.0, 0.0];
        }
        let mut angle = (dy.atan2(dx) - t * 0.22).rem_euclid(wedge);
        if angle > half_wedge {
            angle = wedge - angle;
        }
        let rf = r / radius * rings;
        let ring = rf.floor();
        let ri = ring as i64;
        let fr = rf - ring;
        let twist = if ri % 2 == 0 { t * 0.25 } else { -t * 0.20 };
        let af = angle / half_wedge * (ring + 1.0) + twist;
        let ai = af.floor() as i64;
        let fa = af - af.floor();
        let upper = i64::from(fa + fr > 1.0);
        let diag = (fa + fr - 1.0).abs() * FRAC_1_SQRT_2;
        let lead_d = fr.min(1.0 - fr).min(fa).min(1.0 - fa).min(diag);
        let glass = cover(lead_d - 0.075, seam_soft);
        if glass <= 0.0 {
            return [0.0, 0.0, 0.0];
        }
        let idx = (ri * 3 + ai * 2 + upper * 5).rem_euclid(6) as usize;
        let hue = (GLASS_HUES[idx] + shift + t * 0.025).rem_euclid(1.0);
        let bevel = 0.65 + 0.30 * (0.5 + 0.5 * ((fr - fa) * 2.8).sin());
        hsv_to_rgb(hue, 0.90, bevel * glass * outer)
    })
}

fn render_hearts(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    // Seven large heart outlines rising gently, swaying slightly, beating together:
    // readable from 3 m while leaving most of the wall true black.
    let beat = (t * 1.1 * TAU).sin().max(0.0).powi(6) * 0.09;
    let hearts: [(f64, f64, f64); 7] = std::array::from_fn(|i| {
        let k = i as i64;
        let size = 0.145 + hash(k, 41, 1) * 0.09;
        let rise = 0.05 + hash(k, 43, 2) * 0.04;
        let phase = hash(k, 47, 3);
        let y = 1.22 - (t * rise + phase * 1.48).rem_euclid(1.48);
        let x = 0.14 + 0.72 * ((i as f64 + 0.5) / 7.0) + 0.025 * (t * 0.65 + phase * TAU).sin();
        (x, y, size * (1.0 + beat))
    });
    c.shade(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let mut best: f64 = 0.0;
        for (cx, cy, size) in hearts {
            let hx = (u - cx) * c.ax / size;
            let hy = (cy - v) * c.ay / size + 0.52;
            if hx.abs() > 0.90 || !(-0.28..=1.38).contains(&hy) {
                continue;
            }
            let d = sd_heart(hx, hy);
            best = best.max(heart_outline(d, c.px / size));
        }
        best
    })
}

/// Renders one of the look generators, or `None` for a kind this module does not draw.
/// `color` tints each brightness value in `0..=1`.
// One short, self-contained arm per generator; splitting them up would only scatter them.
#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    if let Some(frame) = super::scenes::render(kind, t, c, color) {
        return Some(frame);
    }
    if let Some(frame) = super::illusions::render(kind, t, c, color) {
        return Some(frame);
    }
    if let Some(frame) = super::nature::render(kind, t, c, color) {
        return Some(frame);
    }
    let frame = match kind {
        GeneratorKind::EdgeChase => {
            let head = (t * 1.2).rem_euclid(4.0);
            // The head's leading edge is two pixels soft, not a step.
            let soft = 2.0 * c.du.max(c.dv);
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (top, bottom) = (v * c.ay, (1.0 - v) * c.ay);
                let (left, right) = (u * c.ax, (1.0 - u) * c.ax);
                let edge = top.min(bottom).min(left).min(right);
                let track = cover(0.06 - edge, c.px);
                if track <= 0.0 {
                    return 0.0;
                }
                // Position along the perimeter, 0..4, clockwise from the top-left corner: a
                // side each for the top, the right, the bottom and the left.
                let along = if top <= edge {
                    u
                } else if right <= edge {
                    1.0 + v
                } else if bottom <= edge {
                    3.0 - u
                } else {
                    4.0 - v
                };
                let behind = (head - along).rem_euclid(4.0);
                let tail = (1.0 - behind / 1.2).clamp(0.0, 1.0).powi(2);
                let lead = (1.0 - (4.0 - behind) / soft).clamp(0.0, 1.0);
                (0.08 + 0.92 * tail.max(lead)) * track
            })
        }
        GeneratorKind::Outline => {
            let width = 0.03 + 0.07 * (t * 1.5).sin().mul_add(0.5, 0.5);
            let soft = 0.015_f64.max(c.px);
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                ((width - c.border(u, v)) / soft).clamp(0.0, 1.0)
            })
        }
        GeneratorKind::Scan => {
            // A bar sweeps across, then one sweeps down: 4 s for the pair. Each carries on
            // past the far edge until its trail has left the picture and comes back in from
            // beyond the near edge, so nothing pops in or out and the loop has no seam.
            let turn = (t * 0.5).rem_euclid(2.0);
            let across = if turn < 1.5 { turn } else { turn - 2.0 };
            let down = if turn < 0.5 { turn + 1.0 } else { turn - 1.0 };
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                sweep(u, across).max(sweep(v, down))
            })
        }
        GeneratorKind::Bricks => render_bricks(t, c, color),
        GeneratorKind::Windows => render_windows(t, c, color),
        GeneratorKind::Blocks => render_blocks(t, c, color),
        GeneratorKind::Wireframe => {
            // A unit cube rotated and projected; drawn as distance to its twelve edges. It
            // keeps its shape whatever the picture's.
            let edges = cube_edges(t);
            let reach = 0.012_f64.max(1.5 * c.px);
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (px, py) = c.sq(u, v);
                let mut best = f64::MAX;
                for (a, b) in edges {
                    best = best.min(off_line(px, py, a, b));
                }
                (1.0 - best / reach).clamp(0.0, 1.0)
            })
        }
        GeneratorKind::Disco => render_disco(t, c, color),
        GeneratorKind::Kaleidoscope => render_kaleidoscope(t, c, color),
        GeneratorKind::Hearts => render_hearts(t, c, color),
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[path = "looks_tests.rs"]
mod tests;

/// Renders every look generator to `docs/images/looks/<kind>.png` at three moments side by
/// side, for the README, the website and tuning by eye. Ignored by default because it writes
/// into the repository: `cargo test -p lumap-sources -- --ignored render_look_previews`.
#[cfg(test)]
#[test]
#[ignore = "writes docs/images/looks; run on purpose after changing a generator"]
#[allow(clippy::unwrap_used)]
fn render_look_previews() {
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/images/looks");
    std::fs::create_dir_all(&out).unwrap();
    let size = 192u32;
    for kind in GeneratorKind::ALL {
        if kind.category() == lumap_core::project::GeneratorCategory::Classic {
            continue;
        }
        // Each preview in the colour of the first look that uses the generator.
        let color = lumap_core::looks::LOOKS
            .iter()
            .find(|l| l.kind == kind)
            .map_or([0.84, 1.0, 0.25, 1.0], |l| l.color);
        let shots: Vec<Frame> = [0.7, 2.3, 4.1]
            .iter()
            .map(|&t| super::render(kind, t, color, size))
            .collect();
        let mut img = image::RgbaImage::new(size * 3 + 8, size);
        for (i, f) in shots.iter().enumerate() {
            for y in 0..size {
                for x in 0..size {
                    let p = f.pixel(i64::from(x), i64::from(y));
                    img.put_pixel(x + i as u32 * (size + 4), y, image::Rgba(p));
                }
            }
        }
        // By the kind as the project file spells it ("edge_chase"), whatever it is called.
        let name = serde_json::to_value(kind).unwrap();
        let name = name.as_str().unwrap().replace('_', "-");
        img.save(out.join(format!("{name}.png"))).unwrap();
    }
}
