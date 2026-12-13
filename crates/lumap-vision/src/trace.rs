//! Animated comet light following connected room-edge chains.
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;
/// Linked edge chains in projector pixels.
pub struct Trace {
    w: u32,
    h: u32,
    chains: Vec<Vec<Vec2>>,
}
impl Trace {
    /// Links 8-connected edge pixels in `O(K)` and drops tiny fragments.
    pub fn new(edges: &Gray) -> Self {
        let w = edges.width as usize;
        let h = edges.height as usize;
        let mut seen = vec![false; edges.data.len()];
        let mut grid_slot = vec![u32::MAX; edges.data.len()];
        let mut chains = Vec::new();
        let mut stack = Vec::new();
        for start in 0..edges.data.len() {
            if seen[start] || edges.data[start] == 0 {
                continue;
            }
            stack.push(start);
            seen[start] = true;
            let mut component: Vec<(usize, Vec2)> = Vec::new();
            while let Some(i) = stack.pop() {
                let (x, y) = (i % w, i / w);
                component.push((i, Vec2::new(x as f64 + 0.5, y as f64 + 0.5)));
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                        if xx >= 0 && yy >= 0 && xx < w as i64 && yy < h as i64 {
                            let j = yy as usize * w + xx as usize;
                            if !seen[j] && edges.data[j] > 0 {
                                seen[j] = true;
                                stack.push(j);
                            }
                        }
                    }
                }
            }
            if component.len() >= 20 {
                for (pos, &(px_idx, _)) in component.iter().enumerate() {
                    grid_slot[px_idx] = pos as u32;
                }
                let (first_idx, first_pt) = component.swap_remove(0);
                grid_slot[first_idx] = u32::MAX;
                if let Some(&(moved_idx, _)) = component.first() {
                    grid_slot[moved_idx] = 0;
                }
                let mut ordered = Vec::with_capacity(component.len() + 1);
                ordered.push(first_pt);
                let mut last_px = first_idx;
                while !component.is_empty() {
                    let last = *ordered.last().unwrap_or(&Vec2::ZERO);
                    let (lx, ly) = ((last_px % w) as i64, (last_px / w) as i64);
                    let mut best_local: Option<(usize, f64)> = None;
                    for dy in -2_i64..=2 {
                        let yy = ly + dy;
                        if yy < 0 || yy >= h as i64 {
                            continue;
                        }
                        for dx in -2_i64..=2 {
                            let xx = lx + dx;
                            if xx < 0 || xx >= w as i64 {
                                continue;
                            }
                            let j = yy as usize * w + xx as usize;
                            let slot = grid_slot[j];
                            if slot != u32::MAX {
                                let d2 = (dx * dx + dy * dy) as f64;
                                if d2 <= 4.0 && best_local.is_none_or(|(_, bd)| d2 < bd) {
                                    best_local = Some((slot as usize, d2));
                                }
                            }
                        }
                    }
                    let next_pos = if let Some((slot, _)) = best_local {
                        slot
                    } else {
                        component
                            .iter()
                            .enumerate()
                            .min_by(|(_, (_, a)), (_, (_, b))| {
                                a.distance(last).total_cmp(&b.distance(last))
                            })
                            .map_or(0, |(idx, _)| idx)
                    };
                    let (chosen_idx, chosen_pt) = component.swap_remove(next_pos);
                    grid_slot[chosen_idx] = u32::MAX;
                    if let Some(&(swapped_idx, _)) = component.get(next_pos) {
                        grid_slot[swapped_idx] = next_pos as u32;
                    }
                    last_px = chosen_idx;
                    ordered.push(chosen_pt);
                }
                chains.push(ordered);
            }
        }
        Self {
            w: edges.width,
            h: edges.height,
            chains,
        }
    }
    /// Draws a faint edge base plus staggered comet pulses.
    pub fn render(&self, out: &mut Rgba, color: [f32; 4], speed: f32, t: f64) {
        out.clear_resize(self.w, self.h);
        let rgb = color.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
        for (ci, chain) in self.chains.iter().enumerate() {
            let n = chain.len().max(1);
            let head =
                ((t * f64::from(speed) * 70.0 + ci as f64 * 37.0).rem_euclid(n as f64)) as usize;
            for (i, p) in chain.iter().enumerate() {
                let tail = (head + n - i) % n;
                let alpha = if tail < 28 {
                    (1.0 - tail as f64 / 28.0) * f64::from(rgb[3])
                } else {
                    0.1 * f64::from(rgb[3])
                };
                let x = p.x as u32;
                let y = p.y as u32;
                if x < self.w && y < self.h {
                    out.set(x, y, [rgb[0], rgb[1], rgb[2], alpha as u8]);
                }
            }
        }
    }
    /// Number of connected chains.
    pub fn chains(&self) -> usize {
        self.chains.len()
    }
}
