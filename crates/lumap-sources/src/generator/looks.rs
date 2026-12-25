//! The second batch of generators: the ones the built-in looks are made of. Edge effects for
//! mapped boxes and frames, facade effects and party (water, fire and sky are in `nature`).
//! Every one is a pure function of `t` on a canvas of any shape so the oracle can test it, and
//! keeps its per-frame setup (blocks, windows, the cube) outside the per-pixel closure with no
//! allocation inside it. What a look does not light is true black: a projector throws nothing
//! there, so the wall keeps its own colour and a neighbouring surface is not washed out.

use super::canvas::{cover, off_line, smoothstep, Canvas};
use super::{hash, value_noise};
use crate::Frame;
use lumap_core::project::{GeneratorKind, DISCO_BEATS_PER_SECOND};
use std::f64::consts::{PI, TAU};

/// How many blocks wide the stack of blocks is, and how many high it can grow.
const BLOCK_CELLS: usize = 10;
/// How many blocks land before the stack fades away and starts again.
const BLOCKS_LANDING: u32 = 34;

/// The column block number `nth` of a stack falls into: the one its number picks, or the next
/// one along that still has room, so a block never lands above the top of the picture.
fn drop_column(nth: u32, heights: &[u32; BLOCK_CELLS]) -> usize {
    let first = ((hash(i64::from(nth), 1, 3) * BLOCK_CELLS as f64) as usize).min(BLOCK_CELLS - 1);
    (0..BLOCK_CELLS)
        .map(|step| (first + step) % BLOCK_CELLS)
        .find(|&col| (heights[col] as usize) < BLOCK_CELLS)
        .unwrap_or(first)
}

/// The stack of blocks at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stack {
    /// How many blocks stand in each column.
    heights: [u32; BLOCK_CELLS],
    /// The block that landed last: its column, its row from the bottom, and how much of the
    /// glint it landed with is left (1 as it lands, 0 half a second later).
    landed: Option<(usize, usize, f64)>,
    /// The block in the air: its column, and how many rows below the top of the picture its
    /// top edge is (-1 as it comes in from above).
    falling: Option<(usize, f64)>,
    /// How bright the standing blocks are: 1 while the stack grows, fading to 0 before it
    /// starts again.
    gain: f64,
}

/// The stack of blocks at time `t`. A block lands every half second; after thirty-four the
/// stack fades away and it starts again, 20 s in all. Six blocks are down at `t = 0`, so the
/// look is never an empty picture as it is switched on.
fn stack_at(t: f64) -> Stack {
    let cycle = (t * 2.0 + 6.0).rem_euclid(40.0);
    let slot = cycle.floor() as u32;
    let fall = cycle - cycle.floor();
    let mut heights = [0u32; BLOCK_CELLS];
    let mut landed = None;
    for nth in 0..slot.min(BLOCKS_LANDING) {
        let col = drop_column(nth, &heights);
        landed = Some((col, heights[col] as usize));
        heights[col] += 1;
    }
    let glint = if slot <= BLOCKS_LANDING {
        (1.0 - fall).powi(2)
    } else {
        0.0
    };
    let falling = (slot < BLOCKS_LANDING).then(|| {
        let col = drop_column(slot, &heights);
        // The row, counted from the top, where it comes to rest. It slides in from above the
        // picture and is exactly there as the half second ends.
        let rest = f64::from((BLOCK_CELLS as u32 - 1).saturating_sub(heights[col]));
        (col, (rest + 1.0) * fall - 1.0)
    });
    Stack {
        heights,
        landed: landed.map(|(col, row)| (col, row, glint)),
        falling,
        gain: 1.0 - smoothstep(35.0, 39.5, cycle),
    }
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
        GeneratorKind::Bricks => c.shade(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let gv = v * 8.0;
            let row = gv.floor();
            let offset = if row as i64 % 2 == 0 { 0.0 } else { 0.125 };
            let gu = (u + offset) * 4.0;
            let col = gu.floor();
            let (fu, fv) = (gu - col, gv - row);
            // Mortar down the left of every brick and along its top: black, and a pixel soft.
            let brick = cover((fu - 0.05).min(1.0 - fu) / 4.0, c.du)
                * cover((fv - 0.1).min(1.0 - fv) / 8.0, c.dv);
            let breathe = (t * 1.3 - (col + row * 0.5) * 0.6).sin().mul_add(0.35, 0.6);
            breathe * brick
        }),
        GeneratorKind::Windows => {
            let lit: [f64; 30] = std::array::from_fn(|idx| {
                let col = (idx % 6) as i64;
                let row = (idx / 6) as i64;
                let clock = t * 0.25 + hash(col, row, 7) * 10.0;
                let lvl = value_noise(col as f64 * 3.1, row as f64 * 2.7, clock);
                ((lvl - 0.45) / 0.2).clamp(0.0, 1.0)
            });
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (gu, gv) = (u * 6.0, v * 5.0);
                let (col, row) = ((gu as usize).min(5), (gv as usize).min(4));
                let (fu, fv) = (gu - col as f64, gv - row as f64);
                // The pane is the middle of its cell. The frame around it is black, and so is
                // a window nobody has lit.
                let pane = cover((fu - 0.15).min(0.85 - fu) / 6.0, c.du)
                    * cover((fv - 0.15).min(0.85 - fv) / 5.0, c.dv);
                let glass = 0.85 + 0.15 * (fv * PI).sin();
                lit[row * 6 + col] * glass * pane
            })
        }
        GeneratorKind::Blocks => {
            let stack = stack_at(t);
            let cells = BLOCK_CELLS as f64;
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (gu, gv) = (u * cells, v * cells);
                let col = (gu as usize).min(BLOCK_CELLS - 1);
                let down = (gv as usize).min(BLOCK_CELLS - 1);
                let (fu, fv) = (gu - col as f64, gv - down as f64);
                // Every block keeps a gap on its left and above it, so each reads as a block.
                let wide = cover((fu - 0.08).min(1.0 - fu) / cells, c.du);
                if wide <= 0.0 {
                    return 0.0;
                }
                let row = BLOCK_CELLS - 1 - down;
                let mut lum = 0.0;
                if row < stack.heights[col] as usize {
                    let shade = 0.55 + 0.45 * hash(col as i64, row as i64, 5);
                    let glint = match stack.landed {
                        Some((at_col, at_row, left)) if (at_col, at_row) == (col, row) => {
                            (1.0 - shade) * left
                        }
                        _ => 0.0,
                    };
                    let tall = cover((fv - 0.08).min(1.0 - fv) / cells, c.dv);
                    lum = (shade + glint) * stack.gain * tall;
                }
                if let Some((at_col, top)) = stack.falling {
                    if at_col == col {
                        let into = gv - top;
                        lum = lum.max(cover((into - 0.08).min(1.0 - into) / cells, c.dv));
                    }
                }
                lum * wide
            })
        }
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
        GeneratorKind::Disco => {
            let beats = t * DISCO_BEATS_PER_SECOND;
            let beat = beats.floor() as i64;
            let fade = 1.0 - beats.rem_euclid(1.0) * 0.5;
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (gu, gv) = (u * 8.0, v * 8.0);
                let (col, row) = (gu.floor(), gv.floor());
                // A tile that is off is black, like the gaps between them.
                if hash(col as i64, row as i64, beat) <= 0.55 {
                    return 0.0;
                }
                let (fu, fv) = (gu - col, gv - row);
                fade * cover((fu - 0.06).min(1.0 - fu) / 8.0, c.du)
                    * cover((fv - 0.06).min(1.0 - fv) / 8.0, c.dv)
            })
        }
        GeneratorKind::Kaleidoscope => c.shade(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let (dx, dy) = c.sq(u, v);
            let r = dx.hypot(dy);
            let wedge = TAU / 6.0;
            let mut angle = dy.atan2(dx).rem_euclid(wedge);
            if angle > wedge / 2.0 {
                angle = wedge - angle;
            }
            let (px, py) = (r * angle.cos(), r * angle.sin());
            let p = (px * 14.0 + t).sin()
                + (py * 11.0 - t * 1.4).sin()
                + ((px + py) * 9.0 + t * 0.6).sin();
            p.mul_add(1.0 / 6.0, 0.5).clamp(0.0, 1.0) * (1.0 - r).clamp(0.0, 1.0)
        }),
        GeneratorKind::Hearts => {
            // Fourteen hearts rising at their own pace, swaying a little, all beating together.
            // Each comes in from under the picture and leaves above it; between them the wall
            // is black.
            let beat = (t * 1.1 * TAU).sin().max(0.0).powi(6) * 0.12;
            let hearts: [(f64, f64, f64); 14] = std::array::from_fn(|i| {
                let k = i as i64;
                let size = 0.045 + hash(k, 41, 1) * 0.05;
                let rise = 0.06 + hash(k, 43, 2) * 0.08;
                let phase = hash(k, 47, 3);
                let y = 1.15 - (t * rise + phase * 1.35).rem_euclid(1.35);
                let x = 0.08 + 0.84 * hash(k, 53, 4) + 0.04 * (t * 0.7 + phase * TAU).sin();
                (x, y, size * (1.0 + beat))
            });
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let mut best: f64 = 0.0;
                for (cx, cy, size) in hearts {
                    // The heart curve (x^2 + y^2 - 1)^3 - x^2 y^3 <= 0, y pointing up.
                    let hx = (u - cx) * c.ax / size;
                    let hy = -(v - cy) * c.ay / size + 0.25;
                    if hx.abs() > 1.6 || hy.abs() > 1.8 {
                        continue;
                    }
                    let f = (hx * hx + hy * hy - 1.0).powi(3) - hx * hx * hy.powi(3);
                    // Brightest in its middle, and the glow around it falls away from the
                    // heart's own edge with no step between the two.
                    let glow = if f <= 0.0 {
                        0.75 + (-f / 0.4).min(1.0) * 0.25
                    } else {
                        (1.0 - f / 0.5).clamp(0.0, 1.0).powi(2) * 0.75
                    };
                    best = best.max(glow);
                }
                best
            })
        }
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn the_look_generators_render_and_the_first_batch_kinds_do_not() {
        for kind in GeneratorKind::ALL {
            let drawn = render(kind, 1.0, Canvas::new(24, 24), [1.0; 4]);
            // The looks that follow the music are drawn by modules of their own.
            let (c, quiet) = (Canvas::new(24, 24), crate::AudioPulse::QUIET);
            let elsewhere = super::super::architectural::render(kind, 1.0, c, [1.0; 4], quiet)
                .or_else(|| super::super::hearth::render(kind, 1.0, c, [1.0; 4], quiet))
                .or_else(|| super::super::seasonal::render(kind, 1.0, c, [1.0; 4], quiet))
                .or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))
                .is_some();
            assert_eq!(
                drawn.is_some(),
                kind.category() != lumap_core::project::GeneratorCategory::Classic && !elsewhere,
                "{kind:?}"
            );
            if let Some(f) = drawn {
                assert_eq!((f.width, f.height), (24, 24));
                assert!(
                    f.rgba.chunks_exact(4).any(|p| p[0] > 40),
                    "{kind:?} draws something"
                );
            }
        }
        // The edge chase lights the border and leaves the middle dark.
        let f = render(GeneratorKind::EdgeChase, 0.3, Canvas::new(64, 64), [1.0; 4]).unwrap();
        assert_eq!(f.pixel(32, 32), [0, 0, 0, 255]);
        assert!((0..64).any(|x| f.pixel(x, 1)[0] > 200));
    }

    #[test]
    fn the_chase_runs_right_round_the_frame() {
        // A lap takes 4 / 1.2 s, a side each. Just as the head passes the middle of each side
        // in turn, that middle is bright, the middle of the side before is in the fading tail
        // and the middle of the side ahead is still the dim track.
        let middles = [(32, 1), (62, 32), (32, 62), (1, 32)];
        for (side, &(x, y)) in middles.iter().enumerate() {
            let t = (side as f64 + 0.52) / 1.2;
            let f = render(GeneratorKind::EdgeChase, t, Canvas::new(64, 64), [1.0; 4]).unwrap();
            assert!(f.pixel(x, y)[0] > 230, "side {side}: {:?}", f.pixel(x, y));
            let (bx, by) = middles[(side + 3) % 4];
            let before = f.pixel(bx, by)[0];
            assert!((22..120).contains(&before), "side {side}: {before} behind");
            let (ax, ay) = middles[(side + 1) % 4];
            let ahead = f.pixel(ax, ay)[0];
            assert!((15..=21).contains(&ahead), "side {side}: {ahead} ahead");
        }
    }

    #[test]
    fn a_block_never_lands_above_the_picture() {
        // However the blocks fall, none is sent to a column that is full.
        let mut heights = [0u32; BLOCK_CELLS];
        for nth in 0..(BLOCK_CELLS * BLOCK_CELLS) as u32 {
            let col = drop_column(nth, &heights);
            assert!((heights[col] as usize) < BLOCK_CELLS, "block {nth}");
            heights[col] += 1;
        }
        assert_eq!(
            heights, [BLOCK_CELLS as u32; BLOCK_CELLS],
            "every cell filled"
        );
        // With nowhere left it still names a column.
        assert!(drop_column(0, &heights) < BLOCK_CELLS);
        // A full column passes its block to the next one with room, round the end.
        let mut only_first = [BLOCK_CELLS as u32; BLOCK_CELLS];
        only_first[0] = 3;
        for nth in 0..50 {
            assert_eq!(drop_column(nth, &only_first), 0);
        }
        // Through a whole run of the look the falling block is never above the row it comes
        // in from, and never below the floor.
        for i in 0..4000 {
            let stack = stack_at(f64::from(i) * 0.005);
            assert!(stack.heights.iter().all(|h| *h as usize <= BLOCK_CELLS));
            assert!((0.0..=1.0).contains(&stack.gain));
            if let Some((col, top)) = stack.falling {
                assert!(col < BLOCK_CELLS);
                assert!((-1.0..=9.0).contains(&top), "{top} at {i}");
            }
        }
    }

    #[test]
    fn the_stack_grows_a_block_at_a_time_then_fades_and_starts_again() {
        // Six blocks are down as the look starts.
        let start = stack_at(0.0);
        assert_eq!(start.heights.iter().sum::<u32>(), 6);
        assert_eq!(start.gain, 1.0);
        assert_eq!(
            start.landed.map(|l| l.2),
            Some(1.0),
            "the last one still glints"
        );
        assert_eq!(
            start.falling.map(|f| f.1),
            Some(-1.0),
            "the next is above the picture"
        );
        // Half a second on there is one more, and it is where the falling one was heading.
        let (falling_col, _) = stack_at(0.49).falling.unwrap();
        let next = stack_at(0.5);
        assert_eq!(next.heights.iter().sum::<u32>(), 7);
        assert_eq!(next.landed.map(|l| l.0), Some(falling_col));
        let top = stack_at(0.499_999).falling.unwrap().1;
        let rest = f64::from(9 - (next.heights[falling_col] - 1));
        assert!((top - rest).abs() < 1e-3, "{top} lands on row {rest}");
        // Thirty-four land (14 s on from the six), the last glint dies, and the stack fades.
        let full = stack_at(14.0);
        assert_eq!(full.heights.iter().sum::<u32>(), BLOCKS_LANDING);
        assert_eq!(full.falling, None);
        assert_eq!(full.gain, 1.0);
        assert_eq!(stack_at(14.6).landed.map(|l| l.2), Some(0.0));
        let fading = stack_at(15.5);
        assert!(fading.gain > 0.0 && fading.gain < 1.0, "{}", fading.gain);
        assert_eq!(stack_at(16.9).gain, 0.0, "gone before it starts again");
        // And at 17 s it starts again with nothing down and a block coming in from above.
        let again = stack_at(17.0);
        assert_eq!(again.heights, [0; BLOCK_CELLS]);
        assert_eq!(again.landed, None);
        assert_eq!(again.falling.map(|f| f.1), Some(-1.0));
        assert_eq!(stack_at(37.0), again, "every 20 s");
    }

    #[test]
    fn a_scan_leaves_and_comes_back_outside_the_picture() {
        // The bar and its trail reach 0.06 ahead and 0.35 behind.
        assert_eq!(sweep(0.5, 0.5), 1.0);
        assert_eq!(sweep(0.57, 0.5), 0.0, "nothing ahead of the bar");
        assert!(sweep(0.3, 0.5) > 0.0 && sweep(0.3, 0.5) < 0.25, "the trail");
        assert_eq!(sweep(0.1, 0.5), 0.0, "which ends");
        // Where each bar jumps back to the start it is outside the picture on both sides of
        // the jump: nothing of it or its trail is between 0 and 1.
        for coord in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert_eq!(sweep(coord, 1.5), 0.0);
            assert_eq!(sweep(coord, -0.5), 0.0);
        }
        // The picture just before each jump and the loop point, and just after it, are the
        // same picture.
        let c = Canvas::new(48, 48);
        for wrap in [1.0, 3.0, 4.0] {
            let before = render(GeneratorKind::Scan, wrap - 1e-7, c, [1.0; 4]).unwrap();
            let after = render(GeneratorKind::Scan, wrap + 1e-7, c, [1.0; 4]).unwrap();
            let apart = before
                .rgba
                .iter()
                .zip(&after.rgba)
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(apart <= Some(1), "{apart:?} apart at {wrap} s");
        }
    }

    #[test]
    fn a_wire_cube_stays_inside_the_picture() {
        for i in 0..600 {
            for (a, b) in cube_edges(f64::from(i) * 0.31) {
                assert!(a.0.hypot(a.1) < 0.4 && b.0.hypot(b.1) < 0.4, "{a:?} {b:?}");
            }
        }
    }
}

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
