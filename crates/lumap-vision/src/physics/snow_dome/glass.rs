//! Where a glass dome stands and what shape it is: a rounded bell of glass on a low wooden
//! foot, seen from a little above, round the outline of a real object.

use lumap_core::geom::Vec2;

/// The narrowest and widest a dome is, as a share of its object's width.
const SCALE: (f64, f64) = (1.2, 2.5);
/// How far the glass draws in toward its foot, as a share of its half width.
const TUCK: f64 = 0.13;
/// Sub-rows the object's outline is sampled at in each pixel row.
const SUB_ROWS: usize = 4;

/// The box of pixels a dome can light: nothing outside it is ever touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// Its first column.
    pub x: usize,
    /// Its first row.
    pub y: usize,
    /// Columns.
    pub w: usize,
    /// Rows.
    pub h: usize,
}

/// A glass dome round an object, in the pixels of the picture it is drawn in.
#[derive(Debug, Clone)]
pub struct DomeGeometry {
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// The middle of the dome, across.
    pub cx: f64,
    /// The row the object stands on. On a table that may be shiny nothing is lit below it.
    pub base_y: f64,
    /// Half the dome's width at its widest.
    pub rx: f64,
    /// The row of the middle of the dome's floor, which is seen as a flat ellipse.
    pub floor_y: f64,
    /// Half the depth of that ellipse on the picture.
    pub depth: f64,
    /// How tall the wooden foot is.
    pub foot_h: f64,
    /// From the floor to the top of the glass.
    pub tall: f64,
    /// How much of that the round cap takes; the sides below it are nearly upright.
    pub cap: f64,
    /// One pixel of a picture 360 high: what lines and flakes are measured in.
    pub unit: f64,
    /// How far the glass draws in at its foot (0 to [`TUCK`]).
    tuck: f64,
    /// `[min_x, max_x, min_y, max_y]` of the object.
    pub object: [f64; 4],
    /// The pixels the dome may light.
    pub bounds: Bounds,
    /// The object's own top edge in each column, where it has one.
    top_y: Vec<Option<f64>>,
    /// How much of each pixel of `bounds` the object covers, 0 to 1.
    pub(super) covered: Vec<f32>,
}

impl DomeGeometry {
    /// The dome for the object with `outline` (corners from 0 to 1 across and down) in a
    /// picture of `width` by `height`, `dome_scale` times as wide as the object (1.2 to 2.5).
    /// `pins` named `rim`, `top`, `foot`, `ledge`, `base` or `center` correct the outline.
    /// `matte` lets the foot come down in front of the ledge, for a table that does not shine.
    ///
    /// `None` when there is no object: fewer than three corners, or nothing of it in the
    /// picture. A dome over nothing is not drawn.
    #[must_use]
    pub fn build(
        width: u32,
        height: u32,
        outline: &[[f32; 2]],
        dome_scale: f32,
        pins: &[(&str, [f32; 2])],
        matte: bool,
    ) -> Option<Self> {
        let (w, h) = (width.max(16), height.max(16));
        let (fw, fh) = (f64::from(w), f64::from(h));
        let outline: Vec<Vec2> = outline
            .iter()
            .filter(|p| p[0].is_finite() && p[1].is_finite())
            .map(|p| Vec2::new(f64::from(p[0]) * fw, f64::from(p[1]) * fh))
            .collect();
        let object = object_bounds(&outline, pins, fw, fh)?;
        let [min_x, max_x, min_y, max_y] = object;
        let unit = (fw.min(fh) / 360.0).max(0.4);
        let scale = f64::from(if dome_scale.is_finite() {
            dome_scale
        } else {
            1.6
        })
        .clamp(SCALE.0, SCALE.1);
        let cx = pins
            .iter()
            .find(|(n, p)| n.trim().eq_ignore_ascii_case("center") && p[0].is_finite())
            .map_or(0.5 * (min_x + max_x), |(_, p)| {
                (f64::from(p[0]) * fw).clamp(min_x, max_x)
            });
        let half = (cx - min_x).max(max_x - cx);
        let rx = (half * scale).max(14.0 * unit);
        let base_y = max_y.min(fh - 2.0);
        let depth = (0.1 * rx).min(14.0 * unit).max(2.0);
        let foot_h = (0.085 * rx).clamp(3.0 * unit, 9.0 * unit);
        let front = if matte { 0.8 * foot_h } else { 0.0 };
        // The foot bows out a little further than the floor (see `draw::foot`).
        let floor_y = base_y - foot_h - 1.06 * depth - 0.5 + front;

        // Tall enough to clear the object's upper corners with sky above it, round enough to
        // read as a globe, and inside the picture when there is room.
        let over = (floor_y - min_y).max(8.0 * unit);
        let sky = over + (0.42 * over).max(0.42 * rx);
        let tall = sky
            .min((3.0 * rx).max(1.15 * over))
            .min((floor_y - 3.0).max(1.1 * over));
        let across = (half / rx).min(0.93);
        let corner = (1.0 - across * across).sqrt();
        let room = (tall - 1.05 * over) / (1.0 - corner).max(0.05);
        let cap = rx.min(0.92 * tall).min(room).max(0.12 * tall);

        let bounds = Bounds::around(
            [cx - rx * 1.12, cx + rx * 1.12],
            [
                floor_y - tall - 2.0 * unit,
                floor_y + depth + foot_h + 2.0 * unit,
            ],
            w,
            h,
        )?;
        Some(Self {
            width: w,
            height: h,
            cx,
            base_y,
            rx,
            floor_y,
            depth,
            foot_h,
            tall,
            cap,
            unit,
            tuck: TUCK.min((1.0 - across) * 0.6),
            object,
            covered: coverage(&outline, bounds),
            top_y: (0..w)
                .map(|x| top_edge(&outline, f64::from(x) + 0.5))
                .collect(),
            bounds,
        })
    }

    /// Half the width of the glass at `v` of its height (0 the floor, 1 the top), as a share
    /// of [`Self::rx`].
    #[must_use]
    pub fn half_width(&self, v: f64) -> f64 {
        let up = v * self.tall;
        let sides = self.tall - self.cap;
        if up >= sides {
            let k = ((up - sides) / self.cap).min(1.0);
            return (1.0 - k * k).max(0.0).sqrt();
        }
        let low = 1.0 - up.max(0.0) / sides.max(1e-6);
        1.0 - self.tuck * low * low
    }

    /// How high up (0 to 1) the glass is over a point `out` from the middle, as a share of
    /// [`Self::rx`].
    #[must_use]
    pub fn ceiling(&self, out: f64) -> f64 {
        let round = (1.0 - out * out).max(0.0).sqrt();
        (self.tall - self.cap * (1.0 - round)) / self.tall
    }

    /// Half the width of the floor in pixels.
    #[must_use]
    pub fn floor_half(&self) -> f64 {
        self.rx * self.half_width(0.0)
    }

    /// How deep inside the glass a point is, in pixels: 0 on its edge, less than 0 outside.
    #[must_use]
    pub fn inside(&self, x: f64, y: f64) -> f64 {
        let dx = x - self.cx;
        let up = self.floor_y - y;
        let sides = self.tall - self.cap;
        if up < 0.0 {
            return ellipse(dx, up, self.floor_half(), self.depth);
        }
        if up > sides {
            return ellipse(dx, up - sides, self.rx, self.cap);
        }
        let low = 1.0 - up / sides.max(1e-6);
        let lean = 2.0 * self.tuck * low * self.rx / sides.max(1e-6);
        (self.rx * self.half_width(up / self.tall) - dx.abs()) / (1.0 + lean * lean).sqrt()
    }

    /// True when a point is inside the glass.
    #[must_use]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        self.inside(x, y) >= -0.5
    }

    /// The object's own top edge in the column of `x`, where it has one.
    #[must_use]
    pub fn top_y_at(&self, x: f64) -> Option<f64> {
        if !(0.0..f64::from(self.width)).contains(&x) {
            return None;
        }
        self.top_y[x as usize]
    }

    /// True when a point is on the object.
    #[must_use]
    pub fn is_object(&self, x: f64, y: f64) -> bool {
        let b = self.bounds;
        let (Some(col), Some(row)) = (
            (x.floor() as i64)
                .checked_sub(b.x as i64)
                .filter(|c| (0..b.w as i64).contains(c)),
            (y.floor() as i64)
                .checked_sub(b.y as i64)
                .filter(|r| (0..b.h as i64).contains(r)),
        ) else {
            return false;
        };
        self.covered[row as usize * b.w + col as usize] > 0.5
    }

    /// Where a flake at `u` across, `z` toward you (each -1 to 1) and `v` up (0 to 1) is seen.
    #[must_use]
    pub fn seen_at(&self, u: f64, z: f64, v: f64) -> Vec2 {
        Vec2::new(
            self.cx + u * self.rx * (0.97 + 0.03 * z),
            self.floor_y + z * self.depth * 0.8 - v * self.tall,
        )
    }
}

impl Bounds {
    fn around(across: [f64; 2], down: [f64; 2], w: u32, h: u32) -> Option<Self> {
        let hold = |v: f64, most: u32| v.clamp(0.0, f64::from(most)) as usize;
        let (x0, x1) = (hold(across[0].floor(), w), hold(across[1].ceil(), w));
        let (y0, y1) = (hold(down[0].floor(), h), hold(down[1].ceil(), h));
        (x0 < x1 && y0 < y1).then_some(Self {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        })
    }
}

/// How far inside an ellipse of half axes `a` and `b` the point (`x`, `y`) is, near its edge.
fn ellipse(x: f64, y: f64, a: f64, b: f64) -> f64 {
    let (nx, ny) = (x / a, y / b);
    let r = nx.hypot(ny);
    if r < 1e-6 {
        return a.min(b);
    }
    let slope = (nx / a).hypot(ny / b) / r;
    (1.0 - r) / slope
}

/// The object's box after its pins, or nothing when it has no size or is out of the picture.
fn object_bounds(
    outline: &[Vec2],
    pins: &[(&str, [f32; 2])],
    fw: f64,
    fh: f64,
) -> Option<[f64; 4]> {
    if outline.len() < 3 {
        return None;
    }
    let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in outline {
        (min_x, max_x) = (min_x.min(p.x), max_x.max(p.x));
        (min_y, max_y) = (min_y.min(p.y), max_y.max(p.y));
    }
    for (name, at) in pins {
        let y = f64::from(at[1]) * fh;
        if !y.is_finite() {
            continue;
        }
        match name.trim().to_ascii_lowercase().as_str() {
            "rim" | "top" => min_y = min_y.min(y),
            "foot" | "ledge" | "base" => max_y = max_y.max(y),
            _ => {}
        }
    }
    (min_x, max_x) = (min_x.max(-fw), max_x.min(2.0 * fw));
    (min_y, max_y) = (min_y.max(-fh), max_y.min(2.0 * fh));
    let seen = max_x > 0.0 && min_x < fw && max_y > 0.0 && min_y < fh;
    (seen && max_x - min_x >= 2.0 && max_y - min_y >= 2.0).then_some([min_x, max_x, min_y, max_y])
}

/// How much of each pixel of `b` the shape covers, with soft edges.
fn coverage(outline: &[Vec2], b: Bounds) -> Vec<f32> {
    let mut out = vec![0.0f32; b.w * b.h];
    let share = 1.0 / SUB_ROWS as f32;
    let mut cuts: Vec<f64> = Vec::new();
    for (row, line) in out.chunks_exact_mut(b.w).enumerate() {
        for sub in 0..SUB_ROWS {
            let y = (b.y + row) as f64 + (sub as f64 + 0.5) / SUB_ROWS as f64;
            cuts.clear();
            for (i, p) in outline.iter().enumerate() {
                let q = outline[(i + 1) % outline.len()];
                if (p.y > y) != (q.y > y) {
                    cuts.push(p.x + (y - p.y) * (q.x - p.x) / (q.y - p.y) - b.x as f64);
                }
            }
            cuts.sort_by(f64::total_cmp);
            for pair in cuts.chunks_exact(2) {
                let (from, to) = (pair[0].max(0.0), pair[1].min(b.w as f64));
                if from >= to {
                    continue;
                }
                let last = (to.ceil() as usize).min(b.w);
                for (x, px) in line.iter_mut().enumerate().take(last).skip(from as usize) {
                    let part = (to.min(x as f64 + 1.0) - from.max(x as f64)).max(0.0);
                    *px += part as f32 * share;
                }
            }
        }
    }
    out
}

/// The highest point of the shape in the column of `x`.
fn top_edge(outline: &[Vec2], x: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        if x < x0 || x > x1 || x1 - x0 < 1e-9 {
            continue;
        }
        let y = a.y + (x - a.x) / (b.x - a.x) * (b.y - a.y);
        best = Some(best.map_or(y, |cur| cur.min(y)));
    }
    best
}
