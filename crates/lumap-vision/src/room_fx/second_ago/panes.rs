//! The wall cut into pieces along the room's real edges: a door, its panels, each side of a
//! wardrobe, the wall between them. Every piece shows a time of its own.
//!
//! A piece grows from the middle of an open patch until it meets the next one, last of all
//! over the edges themselves, so a gap in an edge does not let two pieces run together. Worked
//! out once a scan.

use super::past::CELL;
use crate::room_fields::RoomFields;

/// The most pieces.
const MOST: usize = 250;
/// How flat a piece's time is, 0 (it runs on through the piece) to 1 (one time all over): a
/// narrow piece is one slice, the open wall runs on.
const FLAT: f32 = 0.85;
/// How much older the top and the bottom of the picture are than its middle, and what stands
/// off the wall than the wall, in seconds.
const TALL: f32 = 0.22;
const PROUD: f32 = 0.16;
/// The levels of the flood, a pixel each.
const LEVELS: usize = 48;
/// Not part of a piece yet.
const NONE: u8 = u8::MAX;

/// One piece of the wall.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pane {
    /// Its middle, in pixels.
    pub at: [f32; 2],
    /// How flat its time is, 0 to 1.
    pub flat: f32,
    /// How much older it is than the wall beside it at eye height, in seconds.
    pub own: f32,
}

/// A stretch of one column in one piece: from its first row up to its last, not included.
#[derive(Debug, Clone, Copy)]
pub(super) struct Run {
    pub from: u16,
    pub to: u16,
    pub pane: u8,
}

/// The pieces, and which is where.
#[derive(Debug, Clone)]
pub(super) struct Panes {
    pub list: Vec<Pane>,
    width: usize,
    cols: usize,
    /// Whose each pixel is.
    of: Vec<u8>,
    /// Whether a cell of [`CELL`] pixels lies in more than one.
    split: Vec<bool>,
    runs: Vec<Run>,
    /// Where each column's runs begin in `runs`, and one more.
    columns: Vec<u32>,
}

impl Panes {
    pub fn new(fields: &RoomFields) -> Self {
        let (w, h) = (fields.width as usize, fields.height as usize);
        let of = cut(fields, w, h);
        let list = describe(&of, fields, w, h);
        let (cols, rows) = (w.div_ceil(CELL), h.div_ceil(CELL));
        let mut split = vec![false; cols * rows];
        for (i, pane) in of.iter().enumerate() {
            let (x, y) = (i % w, i / w);
            let first = of[y / CELL * CELL * w + x / CELL * CELL];
            split[y / CELL * cols + x / CELL] |= *pane != first;
        }
        let mut runs: Vec<Run> = Vec::new();
        let mut columns = Vec::with_capacity(w + 1);
        for x in 0..w {
            columns.push(runs.len() as u32);
            let first = runs.len();
            for y in 0..h {
                let pane = of[y * w + x];
                match runs[first..].last_mut() {
                    Some(run) if run.pane == pane => run.to = y as u16 + 1,
                    _ => runs.push(Run {
                        from: y as u16,
                        to: y as u16 + 1,
                        pane,
                    }),
                }
            }
        }
        columns.push(runs.len() as u32);
        Self {
            list,
            width: w,
            cols,
            of,
            split,
            runs,
            columns,
        }
    }

    /// Which piece the pixel `(x, y)` is in.
    #[inline]
    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.of[y * self.width + x]
    }

    /// Whether the cell `(col, row)` lies in more than one piece.
    #[inline]
    pub fn is_split(&self, col: usize, row: usize) -> bool {
        self.split[row * self.cols + col]
    }

    /// The runs of column `x`, from the top down.
    pub fn runs(&self, x: usize) -> &[Run] {
        let at = |i: usize| self.columns.get(i).map_or(0, |v| *v as usize);
        self.runs.get(at(x)..at(x + 1)).unwrap_or_default()
    }
}

/// The piece of every pixel.
fn cut(fields: &RoomFields, w: usize, h: usize) -> Vec<u8> {
    let n = w * h;
    if fields.edge_dt.data.len() != n {
        return vec![0; n];
    }
    // As in a drawing of the room: far from an edge first, the edges last.
    let steps = fields.steps_proj.data.len() == n;
    let depth: Vec<u8> = (0..n)
        .map(|i| {
            if steps && fields.steps_proj.data[i] > 0.5 {
                0
            } else {
                fields.edge_dt.data[i].clamp(0.0, LEVELS as f32 - 1.0) as u8
            }
        })
        .collect();
    let mut open = (w.min(h) as f32 * 0.02).max(3.0);
    for _ in 0..4 {
        if let Some(of) = flood(&depth, open as u8, w, h) {
            return of;
        }
        open *= 1.6;
    }
    vec![0; n]
}

/// The four pixels beside `i`.
fn beside(i: usize, w: usize, n: usize) -> impl Iterator<Item = usize> {
    [
        (!i.is_multiple_of(w)).then(|| i - 1),
        (i % w + 1 < w).then_some(i + 1),
        (i >= w).then(|| i - w),
        (i + w < n).then_some(i + w),
    ]
    .into_iter()
    .flatten()
}

/// Lets every patch deeper than `open` grow until all is covered. `None` with more patches
/// than there may be; one piece with no patch at all.
fn flood(depth: &[u8], open: u8, w: usize, h: usize) -> Option<Vec<u8>> {
    let n = w * h;
    let mut of = vec![NONE; n];
    let mut levels: Vec<Vec<u32>> = vec![Vec::new(); LEVELS];
    let mut count = 0;
    let mut stack = Vec::new();
    for start in 0..n {
        if depth[start] <= open || of[start] != NONE {
            continue;
        }
        if count == MOST {
            return None;
        }
        of[start] = count as u8;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let mut rim = false;
            for j in beside(i, w, n) {
                if depth[j] <= open {
                    rim = true;
                } else if of[j] == NONE {
                    of[j] = count as u8;
                    stack.push(j);
                }
            }
            if rim {
                levels[usize::from(open)].push(i as u32);
            }
        }
        count += 1;
    }
    if count == 0 {
        return Some(vec![0; n]);
    }
    for level in (0..=usize::from(open)).rev() {
        let mut next = 0;
        while let Some(&i) = levels[level].get(next) {
            next += 1;
            let i = i as usize;
            for j in beside(i, w, n) {
                if of[j] == NONE {
                    of[j] = of[i];
                    levels[usize::from(depth[j]).min(level)].push(j as u32);
                }
            }
        }
    }
    Some(of)
}

/// What each piece of `of` is like.
fn describe(of: &[u8], fields: &RoomFields, w: usize, h: usize) -> Vec<Pane> {
    #[derive(Clone, Copy)]
    struct Sum {
        n: f32,
        x: f64,
        y: f64,
        proud: f64,
        from: usize,
        to: usize,
    }
    let count = of.iter().max().map_or(0, |m| usize::from(*m) + 1);
    let empty = Sum {
        n: 0.0,
        x: 0.0,
        y: 0.0,
        proud: 0.0,
        from: usize::MAX,
        to: 0,
    };
    let mut sums = vec![empty; count];
    let relief = fields.relief.data.len() == of.len();
    for (i, pane) in of.iter().enumerate() {
        let (x, s) = (i % w, &mut sums[usize::from(*pane)]);
        s.n += 1.0;
        s.x += x as f64 + 0.5;
        s.y += (i / w) as f64 + 0.5;
        s.proud += if relief {
            f64::from(fields.relief.data[i])
        } else {
            0.0
        };
        s.from = s.from.min(x);
        s.to = s.to.max(x + 1);
    }
    sums.iter()
        .map(|s| {
            let n = f64::from(s.n.max(1.0));
            let at = [(s.x / n) as f32, (s.y / n) as f32];
            let wide = s.to.saturating_sub(s.from) as f32 / w as f32;
            let flat = FLAT * (1.25 - wide / 0.42).clamp(0.0, 1.0);
            let aside = (at[1] / h as f32 - 0.55).abs();
            Pane {
                at,
                flat,
                own: flat * (TALL * aside + PROUD * (s.proud / n) as f32),
            }
        })
        .collect()
}
