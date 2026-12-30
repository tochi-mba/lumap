//! Dense camera/projector correspondence maps produced by structured light.
use lumap_core::geom::Vec2;
use std::collections::HashMap;
/// A projector boundary that is outside the camera image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Left boundary.
    Left,
    /// Right boundary.
    Right,
    /// Top boundary.
    Top,
    /// Bottom boundary.
    Bottom,
}
/// The pixel the point `p` lies in, `None` outside a picture of `width` by `height`.
///
/// A picture's first pixel covers 0 to 1 and has its middle at 0.5, and so do the points of
/// [`Correspondence`] and [`ProjectorMap`]. The pixel a point lies in is therefore its floor;
/// rounding reads the next pixel for every point past a middle.
#[must_use]
pub fn pixel_at(p: Vec2, width: u32, height: u32) -> Option<(u32, u32)> {
    let inside = p.x >= 0.0 && p.y >= 0.0 && p.x < f64::from(width) && p.y < f64::from(height);
    inside.then(|| (p.x.floor() as u32, p.y.floor() as u32))
}
/// [`pixel_at`] for a point that may lie just outside: the pixel of the picture nearest to it.
/// An empty picture has none; ask only of one that holds pixels.
#[must_use]
pub fn pixel_near(p: Vec2, width: u32, height: u32) -> (u32, u32) {
    let last = |side: u32| f64::from(side.max(1) - 1);
    (
        p.x.floor().clamp(0.0, last(width)) as u32,
        p.y.floor().clamp(0.0, last(height)) as u32,
    )
}
/// Projector coordinates for every camera pixel.
#[derive(Debug, Clone)]
pub struct Correspondence {
    /// Camera image width in pixels.
    pub cam_w: u32,
    /// Camera image height in pixels.
    pub cam_h: u32,
    /// Projector image width in pixels.
    pub proj_w: u32,
    /// Projector image height in pixels.
    pub proj_h: u32,
    /// Mapped `[px, py]` projector pixel per camera pixel (`NaN` when invalid).
    pub proj: Vec<[f32; 2]>,
    /// Confidence in `0..=255` per camera pixel.
    pub confidence: Vec<u8>,
    /// For every camera pixel, how many of its finest stripe pairs went unread: its reading
    /// is the middle of a band `2^band` projector pixels wide. Empty when every reading is
    /// exact (maps made by hand, old scans).
    pub band: Vec<u8>,
}
impl Correspondence {
    /// Maximum camera pixels allowed to share a single rounded projector pixel before dropping.
    pub const MAX_SHARED: usize = 30;

    /// Width in projector pixels of a reading with `band` unread finest stripes (`2^band`).
    pub fn band_width(band: u8) -> f64 {
        f64::from(1u32 << band.min(20))
    }

    /// Standard deviation in projector pixels for a reading with `band` (`width / sqrt(12)`, floored at `1.0`).
    pub fn band_sigma(band: u8) -> f64 {
        (Self::band_width(band) / 12.0_f64.sqrt()).max(1.0)
    }

    /// Inverse-variance fit weight `1 / sigma_p^2` from `band`.
    pub fn band_weight(band: u8) -> f64 {
        let s = Self::band_sigma(band);
        1.0 / (s * s)
    }

    /// RANSAC inlier tolerance in projector pixels (`band_width / 2 + 2`).
    pub fn band_tolerance(band: u8) -> f64 {
        0.5 * Self::band_width(band) + 2.0
    }

    /// Drops readings where more than [`Self::MAX_SHARED`] camera pixels map to the exact same
    /// rounded projector pixel (typically coarse-band piles from dim areas).
    #[must_use]
    pub fn clean(&self) -> Self {
        let mut counts: HashMap<(i64, i64), usize> = HashMap::new();
        for p in &self.proj {
            if p[0].is_finite() && p[1].is_finite() {
                let key = (
                    f64::from(p[0]).round() as i64,
                    f64::from(p[1]).round() as i64,
                );
                *counts.entry(key).or_insert(0) += 1;
            }
        }
        let mut proj = self.proj.clone();
        let mut confidence = self.confidence.clone();
        for (i, p) in proj.iter_mut().enumerate() {
            if p[0].is_finite() && p[1].is_finite() {
                let key = (
                    f64::from(p[0]).round() as i64,
                    f64::from(p[1]).round() as i64,
                );
                if counts.get(&key).copied().unwrap_or(0) > Self::MAX_SHARED {
                    *p = [f32::NAN; 2];
                    if let Some(c) = confidence.get_mut(i) {
                        *c = 0;
                    }
                }
            }
        }
        Self {
            cam_w: self.cam_w,
            cam_h: self.cam_h,
            proj_w: self.proj_w,
            proj_h: self.proj_h,
            proj,
            confidence,
            band: self.band.clone(),
        }
    }

    /// How many finest stripe pairs camera pixel `i` did not read (0: it is exact).
    pub fn band(&self, i: usize) -> u8 {
        self.band.get(i).copied().unwrap_or(0)
    }
    /// Sets camera pixel `i`'s band.
    pub fn set_band(&mut self, i: usize, band: u8) {
        if self.band.len() != self.proj.len() {
            if band == 0 {
                return;
            }
            self.band = vec![0; self.proj.len()];
        }
        if let Some(b) = self.band.get_mut(i) {
            *b = band;
        }
    }
    /// Reads a valid camera pixel.
    pub fn get(&self, x: u32, y: u32) -> Option<Vec2> {
        if x >= self.cam_w || y >= self.cam_h {
            return None;
        }
        let p = self.proj[y as usize * self.cam_w as usize + x as usize];
        (p[0].is_finite() && p[1].is_finite()).then(|| Vec2::new(f64::from(p[0]), f64::from(p[1])))
    }
    /// Bilinearly samples the map at camera coordinates (pixel centres at `+0.5`), falling back
    /// to the containing pixel at borders, missing neighbours, or depth discontinuities.
    pub fn sample(&self, p: Vec2) -> Option<Vec2> {
        let scale = (f64::from(self.proj_w) / f64::from(self.cam_w.max(1)))
            .max(f64::from(self.proj_h) / f64::from(self.cam_h.max(1)))
            .max(1.0);
        bilinear_sample(self.cam_w, self.cam_h, p, 8.0 * scale, |x, y| {
            self.get(x, y)
        })
    }
    /// Whether a camera pixel's reading matches its neighbourhood: a stripe misread near a
    /// boundary lands far from where the pixels around it do, and would paint a stray band.
    /// Within a 5x5 window, the median of the other readings must lie within `OUTLIER` projector
    /// pixels (scaled by how many projector pixels one camera pixel spans). Pixels with too few
    /// readings around them are kept.
    pub fn agrees(&self, x: u32, y: u32, p: Vec2) -> bool {
        let mut xs = [0.0_f64; 24];
        let mut ys = [0.0_f64; 24];
        let mut count = 0usize;
        for dy in -2i64..=2 {
            for dx in -2i64..=2 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                if nx < 0 || ny < 0 {
                    continue;
                }
                if let Some(q) = self.get(nx as u32, ny as u32) {
                    xs[count] = q.x;
                    ys[count] = q.y;
                    count += 1;
                }
            }
        }
        if count < 6 {
            return true;
        }
        let mid = count / 2;
        let (_, &mut mx, _) = xs[..count].select_nth_unstable_by(mid, f64::total_cmp);
        let (_, &mut my, _) = ys[..count].select_nth_unstable_by(mid, f64::total_cmp);
        let scale = (f64::from(self.proj_w) / f64::from(self.cam_w))
            .max(f64::from(self.proj_h) / f64::from(self.cam_h))
            .max(1.0);
        let limit = OUTLIER * scale;
        (p.x - mx).abs() <= limit && (p.y - my).abs() <= limit
    }

    /// Builds the inverse map by splatting camera samples and filling holes. The camera's gaps
    /// are filled first ([`crate::gaps`]), and a filled camera pixel counts only for projector
    /// pixels no reading reaches; the holes left are bridged in projector pixels. What no
    /// reading backs is marked filled in the map.
    pub fn invert(&self) -> ProjectorMap {
        let (pw, ph) = (self.proj_w as usize, self.proj_h as usize);
        let gaps = crate::gaps::fill(self);
        // Every readable camera pixel that agrees with its neighbours, and every filled one:
        // (projector pixel, camera position, rank). The rank is a reading's band, or `FILLED`.
        let mut samples: Vec<(usize, [f64; 2], u8)> = Vec::new();
        // The best rank each projector pixel has.
        let mut finest = vec![u8::MAX; pw * ph];
        for y in 0..self.cam_h {
            for x in 0..self.cam_w {
                let i = y as usize * self.cam_w as usize + x as usize;
                let (p, rank) = if let Some(p) = self.get(x, y) {
                    if !self.agrees(x, y, p) {
                        continue;
                    }
                    (p, self.band(i).min(FILLED - 1))
                } else if let Some(p) = gaps.get(x, y) {
                    (p, FILLED)
                } else {
                    continue;
                };
                let (px, py) = (p.x.floor() as i64, p.y.floor() as i64);
                if px >= 0 && py >= 0 && (px as usize) < pw && (py as usize) < ph {
                    let at = py as usize * pw + px as usize;
                    finest[at] = finest[at].min(rank);
                    samples.push((at, [f64::from(x) + 0.5, f64::from(y) + 0.5], rank));
                }
            }
        }
        // A camera pixel that read only the coarse stripes lands on the middle of its band:
        // thousands of them can pile onto one projector pixel. Where finer readings of that
        // pixel exist, the coarse ones are left out; where none do, they are all it has. A
        // filled camera pixel gives way the same way, to any reading at all.
        let samples: Vec<(usize, [f64; 2], u8)> = samples
            .into_iter()
            .filter(|(at, _, rank)| *rank == finest[*at])
            .collect();
        // Light bounced off nearby walls decodes to projector pixels too, from far across the
        // camera's picture. Within each block of projector pixels, keep only the samples close
        // to the block's median camera position.
        let (bw, bh) = (pw.div_ceil(BLOCK), ph.div_ceil(BLOCK));
        let block = |at: usize| ((at / pw) / BLOCK) * bw + (at % pw) / BLOCK;
        let mut per_block: Vec<(Vec<f64>, Vec<f64>)> = vec![(Vec::new(), Vec::new()); bw * bh];
        for (at, c, _) in &samples {
            let b = &mut per_block[block(*at)];
            b.0.push(c[0]);
            b.1.push(c[1]);
        }
        let medians: Vec<Option<[f64; 2]>> = per_block
            .into_iter()
            .map(|(mut xs, mut ys)| {
                if xs.is_empty() {
                    return None;
                }
                xs.sort_by(f64::total_cmp);
                ys.sort_by(f64::total_cmp);
                Some([xs[xs.len() / 2], ys[ys.len() / 2]])
            })
            .collect();
        // A block spans this many camera pixels, give or take: samples further than a few
        // blocks' worth from the median came from somewhere else.
        let span = (BLOCK as f64 * f64::from(self.cam_w) / f64::from(self.proj_w))
            .max(BLOCK as f64 * f64::from(self.cam_h) / f64::from(self.proj_h));
        let reach = CONSENSUS * span.max(1.0);
        let mut sum = vec![[0.0f64; 3]; pw * ph];
        // The projector pixels a reading lands on, and those any sample at all lands on (a
        // camera gap filled between readings included).
        let mut read = vec![false; pw * ph];
        let mut sampled = vec![false; pw * ph];
        for (at, c, rank) in samples {
            let Some(m) = medians[block(at)] else {
                continue;
            };
            if (c[0] - m[0]).abs() > reach || (c[1] - m[1]).abs() > reach {
                continue;
            }
            read[at] |= rank < FILLED;
            sampled[at] = true;
            let s = &mut sum[at];
            s[0] += c[0];
            s[1] += c[1];
            s[2] += 1.0;
        }
        let cam = push_pull(&sum, pw, ph);
        let filled = unbacked(&cam, &read, pw, ph, span);
        let guessed = unbacked(&cam, &sampled, pw, ph, span);
        ProjectorMap {
            proj_w: self.proj_w,
            proj_h: self.proj_h,
            cam,
            filled,
            guessed,
        }
    }
    /// Encodes the map for an RGBA16 PNG.
    pub fn to_rgba16(&self) -> Vec<u16> {
        self.proj
            .iter()
            .zip(&self.confidence)
            .enumerate()
            .flat_map(|(i, (p, &c))| {
                let band = self.band(i);
                if p[0].is_finite() {
                    [
                        ((p[0] / self.proj_w as f32) * 65535.0).clamp(0.0, 65535.0) as u16,
                        ((p[1] / self.proj_h as f32) * 65535.0).clamp(0.0, 65535.0) as u16,
                        u16::from(c) * 257,
                        // The alpha keeps the band: 65535 for an exact reading.
                        65535 - u16::from(band),
                    ]
                } else {
                    [0, 0, 0, 0]
                }
            })
            .collect()
    }
    /// Decodes an RGBA16 map.
    pub fn from_rgba16(
        cam_w: u32,
        cam_h: u32,
        proj_w: u32,
        proj_h: u32,
        data: &[u16],
    ) -> Option<Self> {
        if data.len() != cam_w as usize * cam_h as usize * 4 {
            return None;
        }
        let mut proj = Vec::with_capacity(data.len() / 4);
        let mut confidence = Vec::with_capacity(data.len() / 4);
        let mut band = vec![0u8; data.len() / 4];
        for (i, p) in data.chunks_exact(4).enumerate() {
            if p[3] == 0 {
                proj.push([f32::NAN; 2]);
                confidence.push(0);
            } else {
                band[i] = u8::try_from(65535 - p[3]).unwrap_or(u8::MAX);
                proj.push([
                    f32::from(p[0]) * proj_w as f32 / 65535.0,
                    f32::from(p[1]) * proj_h as f32 / 65535.0,
                ]);
                confidence.push((p[2] / 257) as u8);
            }
        }
        Some(Self {
            cam_w,
            cam_h,
            proj_w,
            proj_h,
            proj,
            confidence,
            band: if band.iter().any(|b| *b > 0) {
                band
            } else {
                Vec::new()
            },
        })
    }
    /// Removes isolated decode outliers without smoothing across depth steps or box corners.
    pub fn median_filter(&mut self) {
        const STEP_DIST_SQ: f32 = 16.0;
        const MIN_SAME_SIDE: usize = 2;
        if self.cam_w < 3 || self.cam_h < 3 {
            return;
        }
        let old = self.proj.clone();
        for y in 1..self.cam_h - 1 {
            for x in 1..self.cam_w - 1 {
                let i = y as usize * self.cam_w as usize + x as usize;
                let cur = old[i];
                if !cur[0].is_finite() {
                    continue;
                }
                let mut xs = [0.0_f32; 9];
                let mut ys = [0.0_f32; 9];
                let mut count = 0usize;
                let mut same_side = 0usize;
                for yy in y - 1..=y + 1 {
                    for xx in x - 1..=x + 1 {
                        let p = old[yy as usize * self.cam_w as usize + xx as usize];
                        if p[0].is_finite() {
                            xs[count] = p[0];
                            ys[count] = p[1];
                            count += 1;
                            if (xx != x || yy != y)
                                && (p[0] - cur[0]).powi(2) + (p[1] - cur[1]).powi(2) <= STEP_DIST_SQ
                            {
                                same_side += 1;
                            }
                        }
                    }
                }
                // Readings supported by neighbours on the same side sit on a real surface,
                // step edge, or outer projector border and must not be eroded or smeared.
                if same_side >= MIN_SAME_SIDE {
                    continue;
                }
                if count < 3 {
                    self.proj[i] = [f32::NAN; 2];
                    self.confidence[i] = 0;
                    continue;
                }
                let mid = count / 2;
                let (_, &mut mx, _) = xs[..count].select_nth_unstable_by(mid, f32::total_cmp);
                let (_, &mut my, _) = ys[..count].select_nth_unstable_by(mid, f32::total_cmp);
                let m = [mx, my];
                let dx = cur[0] - m[0];
                let dy = cur[1] - m[1];
                if dx * dx + dy * dy > STEP_DIST_SQ {
                    self.proj[i] = m;
                    self.confidence[i] /= 2;
                }
            }
        }
    }
}
/// Camera coordinates for every projector pixel.
#[derive(Debug, Clone)]
pub struct ProjectorMap {
    /// Projector image width in pixels.
    pub proj_w: u32,
    /// Projector image height in pixels.
    pub proj_h: u32,
    /// Mapped `[cx, cy]` camera pixel per projector pixel (`NaN` when unseen).
    pub cam: Vec<[f32; 2]>,
    /// For every projector pixel, whether its value was filled in rather than read: no
    /// camera reading lands on it or close by. Empty when every value is a reading.
    pub filled: Vec<bool>,
    /// For every projector pixel, whether its value is a guess: the camera never saw where it
    /// lands (wall hidden behind something, the projector's own shadow), so neither a reading
    /// nor a gap the camera saw filled between readings backs it, only the bridging of holes.
    /// A subset of [`Self::filled`]; empty when nothing is guessed.
    pub guessed: Vec<bool>,
}
impl ProjectorMap {
    /// Whether projector pixel `(x, y)`'s value was filled in rather than read.
    pub fn is_filled(&self, x: u32, y: u32) -> bool {
        x < self.proj_w
            && y < self.proj_h
            && self
                .filled
                .get(y as usize * self.proj_w as usize + x as usize)
                .copied()
                .unwrap_or(false)
    }
    /// Whether projector pixel `(x, y)`'s value is a guess the camera never saw (see
    /// [`Self::guessed`]).
    pub fn is_guessed(&self, x: u32, y: u32) -> bool {
        x < self.proj_w
            && y < self.proj_h
            && self
                .guessed
                .get(y as usize * self.proj_w as usize + x as usize)
                .copied()
                .unwrap_or(false)
    }
    /// Reads projector pixel `(x, y)` where the camera read it, not where it was filled in: what
    /// a fit to the room stands on.
    pub fn reading(&self, x: u32, y: u32) -> Option<Vec2> {
        self.get(x, y).filter(|_| !self.is_filled(x, y))
    }
    /// Bilinearly samples at projector coordinates using readings only (see [`Self::reading`]),
    /// falling back to the containing pixel at borders, filled neighbours, or jumps.
    pub fn sample_reading(&self, p: Vec2) -> Option<Vec2> {
        bilinear_sample(self.proj_w, self.proj_h, p, 8.0, |x, y| self.reading(x, y))
    }
    /// The share of the projector pixels with a value that were filled in.
    pub fn filled_fraction(&self) -> f64 {
        let seen = self.cam.iter().filter(|p| p[0].is_finite()).count();
        if seen == 0 {
            return 0.0;
        }
        let filled = self
            .cam
            .iter()
            .zip(&self.filled)
            .filter(|(p, f)| **f && p[0].is_finite())
            .count();
        filled as f64 / seen as f64
    }
    /// Reads a valid projector pixel.
    pub fn get(&self, x: u32, y: u32) -> Option<Vec2> {
        if x >= self.proj_w || y >= self.proj_h {
            return None;
        }
        let p = self.cam[y as usize * self.proj_w as usize + x as usize];
        (p[0].is_finite() && p[1].is_finite()).then(|| Vec2::new(f64::from(p[0]), f64::from(p[1])))
    }
    /// Bilinearly samples at projector coordinates (pixel centres at `+0.5`), falling back to
    /// the containing pixel at borders, missing neighbours, or jumps.
    pub fn sample(&self, p: Vec2) -> Option<Vec2> {
        bilinear_sample(self.proj_w, self.proj_h, p, 8.0, |x, y| self.get(x, y))
    }
    /// Fraction of projector pixels visible to the camera.
    pub fn coverage(&self) -> f64 {
        if self.cam.is_empty() {
            0.0
        } else {
            self.cam.iter().filter(|p| p[0].is_finite()).count() as f64 / self.cam.len() as f64
        }
    }
    /// Bounding footprint in camera pixels.
    pub fn footprint(&self) -> Vec<Vec2> {
        let v: Vec<_> = self.cam.iter().filter(|p| p[0].is_finite()).collect();
        if v.is_empty() {
            return Vec::new();
        }
        let minx = v.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
        let maxx = v.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
        let miny = v.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
        let maxy = v.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
        vec![
            Vec2::new(minx.into(), miny.into()),
            Vec2::new(maxx.into(), miny.into()),
            Vec2::new(maxx.into(), maxy.into()),
            Vec2::new(minx.into(), maxy.into()),
        ]
    }
    /// Projector edges the camera misses a real stretch of (more than a twentieth), the edge
    /// missing the most first. A stray unread pixel at a corner is not a cut-off edge.
    pub fn cut_off_edges(&self, cam_w: u32, cam_h: u32) -> Vec<Edge> {
        let outside = |p: Option<Vec2>| {
            p.is_none_or(|q| {
                q.x < 0.0 || q.y < 0.0 || q.x >= f64::from(cam_w) || q.y >= f64::from(cam_h)
            })
        };
        let (right, bottom) = (self.proj_w.saturating_sub(1), self.proj_h.saturating_sub(1));
        let column = |x: u32| {
            let missing = (0..self.proj_h)
                .filter(|&y| outside(self.get(x, y)))
                .count();
            missing as f64 / f64::from(self.proj_h.max(1))
        };
        let row = |y: u32| {
            let missing = (0..self.proj_w)
                .filter(|&x| outside(self.get(x, y)))
                .count();
            missing as f64 / f64::from(self.proj_w.max(1))
        };
        let mut missing = [
            (Edge::Left, column(0)),
            (Edge::Right, column(right)),
            (Edge::Top, row(0)),
            (Edge::Bottom, row(bottom)),
        ];
        missing.sort_by(|a, b| b.1.total_cmp(&a.1));
        missing
            .into_iter()
            .filter(|(_, share)| *share > CUT_OFF)
            .map(|(e, _)| e)
            .collect()
    }
}

/// Bilinearly samples a grid of pixel centres at `(x + 0.5, y + 0.5)` with discontinuity guard
/// `max_jump`, falling back to the containing pixel at edges, missing neighbours, or jumps.
fn bilinear_sample(
    w: u32,
    h: u32,
    p: Vec2,
    max_jump: f64,
    get: impl Fn(u32, u32) -> Option<Vec2>,
) -> Option<Vec2> {
    if !p.is_finite() || w == 0 || h == 0 {
        return None;
    }
    let nearest = |q: Vec2| {
        get(
            q.x.floor().clamp(0.0, f64::from(w - 1)) as u32,
            q.y.floor().clamp(0.0, f64::from(h - 1)) as u32,
        )
    };
    if w < 2 || h < 2 {
        return nearest(p);
    }
    let (fx, fy) = (p.x - 0.5, p.y - 0.5);
    let (mw, mh) = (f64::from(w - 1), f64::from(h - 1));
    if fx < 0.0 || fy < 0.0 || fx >= mw || fy >= mh {
        return nearest(p);
    }
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (Some(a), Some(b), Some(c), Some(d)) = (
        get(x0, y0),
        get(x0 + 1, y0),
        get(x0, y0 + 1),
        get(x0 + 1, y0 + 1),
    ) else {
        return nearest(p);
    };
    if a.distance(b).max(a.distance(c)).max(a.distance(d)) > max_jump {
        return nearest(p);
    }
    let (tx, ty) = (fx - f64::from(x0), fy - f64::from(y0));
    Some(a.lerp(b, tx).lerp(c.lerp(d, tx), ty))
}

/// The share of a projector edge the camera must miss for the edge to count as cut off.
const CUT_OFF: f64 = 0.05;

/// The rank of a filled camera pixel among the readings that land on a projector pixel: below
/// none of them.
const FILLED: u8 = u8::MAX - 1;

/// Which projector pixels' values (`cam`) no reading backs: none lands on them (`read`) or
/// within the spacing the readings usually have. `span` is how many camera pixels a block
/// spans, to bound that spacing. Empty when every value is backed.
fn unbacked(cam: &[[f32; 2]], read: &[bool], w: usize, h: usize, span: f64) -> Vec<bool> {
    let seen = cam.iter().filter(|p| p[0].is_finite()).count();
    let landed = read.iter().filter(|r| **r).count();
    if landed == 0 {
        return vec![true; cam.len()];
    }
    // A camera coarser than the projector leaves its readings a few projector pixels apart:
    // the pixels between them are read, not filled.
    let apart = (seen as f64 / landed as f64).sqrt();
    let most = 4.0 * BLOCK as f64 / span.max(1.0) + 2.0;
    let reach = (1.5 * apart).ceil().min(most) as u32 + 1;
    let near = crate::gaps::steps_to(read, w, h);
    let filled: Vec<bool> = cam
        .iter()
        .zip(near)
        .map(|(p, d)| p[0].is_finite() && d > reach)
        .collect();
    if filled.iter().any(|f| *f) {
        filled
    } else {
        Vec::new()
    }
}

/// Side, in projector pixels, of the blocks the projection's outline is judged in: a camera that
/// sees the projector at a third of its resolution leaves samples a few pixels apart, and stripes
/// it cannot resolve snap them further, so the outline is decided at this coarser scale.
const BLOCK: usize = 16;

/// How many blocks across an unreadable gap inside the projection may be.
const SPAN: i64 = 10;

/// How many blocks' span (in camera pixels) a sample may sit from its block's median camera
/// position before it counts as stray light.
const CONSENSUS: f64 = 2.0;

/// How far, in camera pixels' worth of projector pixels, a reading may sit from its neighbours'
/// median before it counts as a misread.
const OUTLIER: f64 = 6.0;

/// The coarser level's value at a finer pixel: bilinear between the four nearest coarse
/// pixels, so a filled gap is a smooth ramp rather than steps; unfilled ones are left out.
fn upsample(coarse: &[[f64; 2]], w: usize, h: usize, x: usize, y: usize) -> [f64; 2] {
    let fx = (f64::midpoint(x as f64, 0.5) - 0.5).clamp(0.0, (w - 1) as f64);
    let fy = (f64::midpoint(y as f64, 0.5) - 0.5).clamp(0.0, (h - 1) as f64);
    let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
    let mut acc = [0.0; 2];
    let mut weight = 0.0;
    for (cx, cy, wgt) in [
        (x0, y0, (1.0 - tx) * (1.0 - ty)),
        (x1, y0, tx * (1.0 - ty)),
        (x0, y1, (1.0 - tx) * ty),
        (x1, y1, tx * ty),
    ] {
        let v = coarse[cy * w + cx];
        if wgt > 0.0 && v[0].is_finite() {
            acc[0] += v[0] * wgt;
            acc[1] += v[1] * wgt;
            weight += wgt;
        }
    }
    if weight > 0.0 {
        [acc[0] / weight, acc[1] / weight]
    } else {
        coarse[(y / 2).min(h - 1) * w + (x / 2).min(w - 1)]
    }
}

/// Fills the gaps between scattered samples (`[sum x, sum y, count]` per pixel) with a push-pull
/// pyramid, inside the projection only: a pixel is filled when its block, or most of the blocks
/// around it, holds a sample. Unseen pixels stay NaN.
fn push_pull(sum: &[[f64; 3]], w: usize, h: usize) -> Vec<[f32; 2]> {
    // Push: average down to 1x1.
    let mut levels: Vec<(usize, usize, Vec<[f64; 3]>)> = vec![(w, h, sum.to_vec())];
    while let Some((lw, lh, data)) = levels.last() {
        if *lw <= 1 && *lh <= 1 {
            break;
        }
        let (nw, nh) = (lw.div_ceil(2), lh.div_ceil(2));
        let mut next = vec![[0.0; 3]; nw * nh];
        for y in 0..*lh {
            for x in 0..*lw {
                let s = data[y * lw + x];
                let n = &mut next[(y / 2) * nw + x / 2];
                n[0] += s[0];
                n[1] += s[1];
                n[2] += s[2];
            }
        }
        levels.push((nw, nh, next));
    }
    // Pull: each level fills its empty pixels from the (already filled) level above.
    let mut filled: Vec<[f64; 2]> = Vec::new();
    let (mut fw, mut fh) = (0usize, 0usize);
    for (lw, lh, data) in levels.iter().rev() {
        let mut out = vec![[f64::NAN; 2]; lw * lh];
        for y in 0..*lh {
            for x in 0..*lw {
                let s = data[y * lw + x];
                out[y * lw + x] = if s[2] > 0.0 {
                    [s[0] / s[2], s[1] / s[2]]
                } else if fw > 0 {
                    upsample(&filled, fw, fh, x, y)
                } else {
                    [f64::NAN; 2]
                };
            }
        }
        filled = out;
        fw = *lw;
        fh = *lh;
    }
    // Inside: blocks that hold samples, closed so a few empty blocks inside count too.
    let (bw, bh) = (w.div_ceil(BLOCK), h.div_ceil(BLOCK));
    let mut has = vec![false; bw * bh];
    for y in 0..h {
        for x in 0..w {
            if sum[y * w + x][2] > 0.0 {
                has[(y / BLOCK) * bw + x / BLOCK] = true;
            }
        }
    }
    // A block is inside when it holds samples, or when blocks holding samples lie on both sides
    // of it (above and below, or left and right) within `SPAN` blocks: a strip the camera could
    // not read is inside, the dark beyond the projection's edge is not.
    let at = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && (x as usize) < bw
            && (y as usize) < bh
            && has[y as usize * bw + x as usize]
    };
    let side =
        |bx: i64, by: i64, dx: i64, dy: i64| (1..=SPAN).any(|k| at(bx + dx * k, by + dy * k));
    let inside: Vec<bool> = (0..bh)
        .flat_map(|by| (0..bw).map(move |bx| (bx, by)))
        .map(|(bx, by)| {
            let (x, y) = (bx as i64, by as i64);
            at(x, y)
                || (side(x, y, 0, -1) && side(x, y, 0, 1))
                || (side(x, y, -1, 0) && side(x, y, 1, 0))
        })
        .collect();
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let v = filled[y * w + x];
            if inside[(y / BLOCK) * bw + x / BLOCK] && v[0].is_finite() {
                [v[0] as f32, v[1] as f32]
            } else {
                [f32::NAN; 2]
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "correspondence_tests.rs"]
mod tests;
