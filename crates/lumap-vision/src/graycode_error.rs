//! The decoder's side of an honest error on every reading: what each axis of a reading tells
//! about its error while it is read, then a pass over the whole picture for what one pixel
//! cannot see (the tile's model floor, neighbours that agree). The rules are in
//! [`crate::reading_error`].

use super::softread::{BlurProfile, PairObs, Refined};
use crate::reading_error::{
    ReadingError, FLAG_ALONE, FLAG_MIXED, FLAG_RIVAL, FLAG_WEAK_BIT, KIND_BAND, KIND_EDGE,
    KIND_FIT, WRONG_PX, WRONG_SIGMAS,
};
use crate::Rgba;

/// Half the step of the central difference for the slope of the expected stripe value.
const SLOPE_H: f32 = 0.5;
/// A fit's remainder over its degrees of freedom, over the middle one of its tile's fits (or
/// over one, when the tile fits better than the noise), widens its error only above this: with
/// six to ten pairs a clean fit passes it about one time in twenty.
const CHI_GATE: f64 = 2.0;
/// A pair's sum-rule miss beyond this many of its own sigmas widens its noise.
const SUM_RULE_SIGMAS: f32 = 3.0;
/// Quantization scale for per-frame pixel noise maps (`u8` holds `0..=31.875` levels in `1/8` steps).
pub(super) const NOISE_QUANT: f32 = 8.0;
/// Minimum per-photo sensor noise floor (levels), including 8-bit rounding.
pub(super) const FRAME_NOISE_FLOOR: f32 = 0.5;

/// Encodes a per-pixel noise standard deviation (sensor levels) into a single `u8`.
#[must_use]
pub fn encode_noise(sigma: f32) -> u8 {
    let s = if sigma.is_finite() {
        sigma.max(FRAME_NOISE_FLOOR)
    } else {
        FRAME_NOISE_FLOOR
    };
    (s * NOISE_QUANT).round().clamp(0.0, 255.0) as u8
}

/// Decodes a quantized per-pixel noise byte back to sensor levels, floored at `0.5`.
#[must_use]
pub(super) fn decode_noise(code: u8) -> f32 {
    (f32::from(code) / NOISE_QUANT).max(FRAME_NOISE_FLOOR)
}
/// Camera pixels each side of a reading in the plane its neighbours give (a 7 x 7 window).
const PLANE_RADIUS: i64 = 3;
/// Neighbours a plane needs.
const PLANE_MIN: usize = 12;
/// Every this many camera pixels across and down a reading is checked against its plane.
const PLANE_STRIDE: u32 = 3;
/// Checked readings a tile needs before its own floor is used (the whole picture's otherwise).
const TILE_MIN: usize = 12;
/// The share of a Gaussian within one sigma: what a sigma promises, and so the share of a
/// tile's checked readings the floor puts within one sigma.
const WITHIN_ONE: f64 = 0.6827;
/// A chance of being wrong at or above this sets its reason flag.
const FLAG_AT: f64 = 0.01;
/// The chance a reading no neighbour agrees with is wrong [guess, tested on the bench].
const ALONE_WRONG: f64 = 0.5;
/// Neighbours a reading needs before "none agrees" means anything.
const ALONE_MIN: usize = 3;
/// A neighbour agrees when it lies within this many projector pixels, plus 1.5 camera pixels'
/// worth of the local slope.
const AGREE_PX: f32 = 3.0;

/// Computes `(pair_var, softread_weight)` for pixel `pixel` at pair `(slot, slot + 1)`, reading
/// per-photo measured noise when present (divided by exposure gain) and falling back to scalar
/// `scalar_noise`. `softread_weight = 2.0 / pair_var` keeps `Refined::far` calibrated with
/// `softread`'s per-photo `1 / sigma^2` convention (`chi2 = sum(w o^2) * (c_peak^2 - c^2) / 2`).
#[allow(clippy::too_many_arguments)]
pub(super) fn pair_var_weight(
    frame_noise: &[Option<crate::Gray>],
    gains: &[f32],
    slot: usize,
    pixel: usize,
    scalar_noise: f32,
    pa: f32,
    pb: f32,
    white_plus_black: f32,
) -> (f32, f32) {
    let photo_sigma = |k: usize| -> f32 {
        let g = gains.get(k).copied().unwrap_or(1.0).max(1e-3);
        frame_noise
            .get(k)
            .and_then(Option::as_ref)
            .and_then(|m| m.data.get(pixel).copied())
            .map_or_else(
                || scalar_noise.max(FRAME_NOISE_FLOOR),
                |q| (decode_noise(q) / g).max(FRAME_NOISE_FLOOR),
            )
    };
    let na = photo_sigma(slot);
    let nb = photo_sigma(slot + 1);
    let base = na * na + nb * nb;
    let sum_sigma = (2.0 * base).sqrt();
    let miss = ((pa + pb) - white_plus_black).abs();
    let excess = (miss - SUM_RULE_SIGMAS * sum_sigma).max(0.0);
    let pair_var = (base + excess * excess).max(0.5);
    (pair_var, 2.0 / pair_var)
}

/// What one axis of one reading brings to its error.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AxisError {
    /// Variance before the tile's widening and floor, projector px squared: the fit's Fisher
    /// error from the noise alone, or the spread over a band or beside an edge.
    var: f32,
    /// A fit's remainder over its degrees of freedom (`0` for a band or an edge).
    reduced: f32,
    /// `KIND_FIT`, `KIND_BAND` or `KIND_EDGE`; `0` for no reading.
    kind: u8,
    /// Chance a far-moving bit was flipped.
    p_bits: f32,
    /// The fit's chance that the true place is elsewhere in its window.
    p_peak: f32,
}

/// One axis of one reading, as the decoder has it.
pub(super) struct AxisInput<'a> {
    /// The tile's expected stripe values.
    pub profile: &'a BlurProfile,
    /// Every pair of the axis (weight `0` where clipped).
    pub pairs: &'a [PairObs],
    /// Each pair's variance ([`pair_variance`]), in the order of `pairs`.
    pub vars: &'a [f32],
    /// The fit, when the greys placed the reading.
    pub refined: Option<Refined>,
    /// The final coordinate.
    pub coord: f32,
    /// The rough decode's lowest unread bit.
    pub unknown: u32,
    /// Whether the rough decode read it on a stripe edge.
    pub on_edge: bool,
    /// Projector pixels one camera pixel spans along this axis (the tile's).
    pub slope: f32,
    /// Projector extent along this axis.
    pub axis_size: u32,
    /// The direct light at this pixel (the swing when there is no fit).
    pub direct: f32,
}

/// What one axis of a reading says about its error.
pub(super) fn axis_error(inp: &AxisInput<'_>) -> AxisError {
    let s = f64::from(inp.slope.max(0.0));
    let usable =
        |p: &PairObs| p.obs.is_finite() && (1u64 << p.bit.min(31)) < u64::from(inp.axis_size);
    let (mut var, mut swing, kind, p_peak, reduced) = match inp.refined {
        Some(r) => {
            let (mut wmm, mut wom, mut woo, mut wss, mut wms, mut n) =
                (0.0, 0.0, 0.0, 0.0, 0.0, 0usize);
            // Read between the profile's quarter-pixel samples: the coordinate lies between
            // them, and on a sharp stripe the nearest sample's value misses the pair by many
            // times its noise, a remainder that is the table's and not the reading's.
            let at = |bit: u32, p: f32| inp.profile.eval_between(bit, p);
            for (p, &v) in inp.pairs.iter().zip(inp.vars) {
                if p.weight <= 0.0 || !usable(p) || v <= 0.0 {
                    continue;
                }
                let w = 1.0 / f64::from(v);
                let m = f64::from(at(p.bit, inp.coord));
                let up = at(p.bit, inp.coord + SLOPE_H);
                let down = at(p.bit, inp.coord - SLOPE_H);
                let slope = f64::from(up - down) / f64::from(2.0 * SLOPE_H);
                let o = f64::from(p.obs);
                wmm += w * m * m;
                wom += w * o * m;
                woo += w * o * o;
                wss += w * slope * slope;
                wms += w * m * slope;
                n += 1;
            }
            let a = if wmm > 1e-9 { wom / wmm } else { 0.0 };
            // The swing is fitted too: what it shares with a shift is not information on the
            // place (the Schur complement of the two-parameter Fisher matrix).
            let shared = if wmm > 1e-9 { wms * wms / wmm } else { 0.0 };
            let info = a * a * (wss - shared).max(0.0);
            let chi2 = (woo - a * wom).max(0.0);
            let reduced = if n > 2 { chi2 / (n - 2) as f64 } else { 0.0 };
            if info > 1e-12 {
                (1.0 / info, a.abs(), KIND_FIT, f64::from(r.far), reduced)
            } else {
                // The greys say nothing about the place at the peak, so it is known only to
                // the window the fit had to land in: the rough band (or edge) widened by half a
                // band and a pixel each side (`agreement_bounds`), spread evenly.
                let w = f64::from(1u32 << inp.unknown.min(20));
                let h = 1.5 * w + 1.0 + 0.5 * s;
                (h * h / 3.0, a.abs(), KIND_BAND, f64::from(r.far), 0.0)
            }
        }
        None if inp.on_edge => (edge_variance(inp.unknown, s), 0.0, KIND_EDGE, 0.0, 0.0),
        None => (band_variance(inp.unknown, s), 0.0, KIND_BAND, 0.0, 0.0),
    };
    if swing <= 0.0 {
        swing = f64::from(inp.direct.max(0.0));
    }
    var = var.max(1e-6);
    let sigma = var.sqrt();
    let reach = (WRONG_SIGMAS * sigma).max(WRONG_PX);
    let coord = f64::from(inp.coord);
    // Places inside a fit's search window are weighed by the fit itself (`Refined::far`).
    let seen = inp.refined.map_or(0.0, |r| f64::from(r.window));
    let mut right = 1.0f64;
    for (p, &v) in inp.pairs.iter().zip(inp.vars) {
        if p.bit < inp.unknown || !usable(p) || v <= 0.0 {
            continue;
        }
        // Flipping Gray bit `b` mirrors the reading about the bit's edge in its block.
        let t = f64::from(1u32 << p.bit.min(30));
        let edge = (coord / (2.0 * t)).floor() * 2.0 * t + t;
        let jump = 2.0 * (coord - edge).abs();
        if jump <= reach || jump <= seen {
            continue;
        }
        let mu = swing * f64::from(inp.profile.eval_between(p.bit, inp.coord).abs());
        let x = 2.0 * f64::from(p.obs.abs()) * mu / f64::from(v);
        right *= 1.0 - 1.0 / (1.0 + x.min(700.0).exp());
    }
    AxisError {
        var: var as f32,
        reduced: reduced as f32,
        kind,
        p_bits: (1.0 - right) as f32,
        p_peak: p_peak as f32,
    }
}

/// A reading spread evenly over a band `2^unknown` wide, seen by a camera pixel `s` across.
/// Not a Gaussian: nearly every such reading lies within `sqrt(3)` of this sigma.
fn band_variance(unknown: u32, s: f64) -> f64 {
    let w = f64::from(1u32 << unknown.min(20));
    (w * w + s * s) / 12.0
}

/// A reading put on a stripe edge: the coarse bit was too close to call and every finer bit
/// down to `unknown` read off, and in reflected Gray code bit `j` reads off only within `2^j`
/// of that edge, so the true place lies within `h = max(2^unknown, s / 2)` of it, spread no
/// worse than evenly: `h^2 / 3`. (It was `max(1, s^2 / 12)`: a floor of one pixel, nearly twice
/// the spread of the widest place the bits allow on a sharp scan.)
fn edge_variance(unknown: u32, s: f64) -> f64 {
    let h = f64::from(1u32 << unknown.min(20)).max(0.5 * s);
    h * h / 3.0
}

/// Every reading's axes while the decoder reads, then the whole-picture pass.
pub(super) struct Work {
    w: u32,
    h: u32,
    axes: Vec<[AxisError; 2]>,
}

impl Work {
    pub(super) fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            axes: vec![[AxisError::default(); 2]; w as usize * h as usize],
        }
    }

    pub(super) fn set(&mut self, i: usize, axis: usize, e: AxisError) {
        if let Some(a) = self.axes.get_mut(i) {
            a[axis.min(1)] = e;
        }
    }

    /// The error layer: one [`ReadingError::encode`] per camera pixel of `proj` (zeros where
    /// there is no reading). `slopes` are the tiles' camera-pixel widths across and down.
    pub(super) fn finish(&self, proj: &[[f32; 2]], slopes: (&[f32], &[f32])) -> Rgba {
        let (w, h) = (self.w, self.h);
        let tile = crate::focus::BLUR_TILE;
        let cols = w.div_ceil(tile);
        let tile_of = |x: u32, y: u32| ((y / tile) * cols + x / tile) as usize;
        let vars = [0, 1].map(|axis| self.widened(axis, cols));
        let floors = [0, 1].map(|axis| self.floors(proj, axis, cols, &vars[axis]));
        let mut out = Rgba::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let [ex, ey] = self.axes[i];
                if ex.kind == 0 || ey.kind == 0 || !proj[i][0].is_finite() {
                    continue;
                }
                let t = tile_of(x, y);
                let sigma = [0, 1].map(|axis| {
                    let floor = floors[axis].get(t).copied().unwrap_or(0.0);
                    (vars[axis][i] + floor).sqrt()
                });
                let slope = [slopes.0, slopes.1]
                    .map(|s| s.get(t).copied().unwrap_or(1.0))
                    .into_iter()
                    .fold(1.0f32, f32::max);
                let alone = self.alone(proj, x, y, slope);
                let p_bits = 1.0 - (1.0 - f64::from(ex.p_bits)) * (1.0 - f64::from(ey.p_bits));
                let p_peak = 1.0 - (1.0 - f64::from(ex.p_peak)) * (1.0 - f64::from(ey.p_peak));
                let p_alone = if alone { ALONE_WRONG } else { 0.0 };
                let wrong = 1.0 - (1.0 - p_bits) * (1.0 - p_peak) * (1.0 - p_alone);
                let kind = if sigma[0] >= sigma[1] {
                    ex.kind
                } else {
                    ey.kind
                };
                let mut reason = kind;
                if ex.kind != ey.kind {
                    reason |= FLAG_MIXED;
                }
                for (p, flag) in [
                    (p_bits, FLAG_WEAK_BIT),
                    (p_peak, FLAG_RIVAL),
                    (p_alone, FLAG_ALONE),
                ] {
                    if p >= FLAG_AT {
                        reason |= flag;
                    }
                }
                let e = ReadingError {
                    sigma,
                    wrong,
                    reason,
                };
                out.set(x, y, e.encode());
            }
        }
        out
    }

    /// Whether at least [`ALONE_MIN`] neighbours have a reading and none of them agrees.
    fn alone(&self, proj: &[[f32; 2]], x: u32, y: u32, slope: f32) -> bool {
        let p = proj[(y * self.w + x) as usize];
        let reach = AGREE_PX + 1.5 * slope;
        let (mut seen, mut agree) = (0usize, false);
        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                let (nx, ny) = (i64::from(x) + dx, i64::from(y) + dy);
                if (dx, dy) == (0, 0)
                    || nx < 0
                    || ny < 0
                    || nx >= i64::from(self.w)
                    || ny >= i64::from(self.h)
                {
                    continue;
                }
                let q = proj[(ny as u32 * self.w + nx as u32) as usize];
                if !q[0].is_finite() || !q[1].is_finite() {
                    continue;
                }
                seen += 1;
                agree |= (q[0] - p[0]).abs() <= reach && (q[1] - p[1]).abs() <= reach;
            }
        }
        seen >= ALONE_MIN && !agree
    }

    /// Each reading's variance on one axis before the floor: a fit's Fisher error, widened by
    /// its remainder only where that stands over [`CHI_GATE`] times the middle remainder of its
    /// tile's fits. A remainder every fit of the tile shares comes from the model (a blur or a
    /// camera pixel's width between the decoder's levels): it is mostly a misfit of shape, which
    /// moves no reading, and the part that does move readings is what the tile's floor measures,
    /// so widening by it too counted it twice (the bench's twelve rooms came out two to five
    /// times over-stated with it).
    /// A pixel misfitting well beyond its neighbours (a bounce, a seam) is its own trouble and
    /// keeps the widening.
    fn widened(&self, axis: usize, cols: u32) -> Vec<f64> {
        let tile = crate::focus::BLUR_TILE;
        let n_tiles = cols as usize * self.h.div_ceil(tile) as usize;
        let tile_of = |i: usize| {
            let (x, y) = (i as u32 % self.w, i as u32 / self.w);
            ((y / tile) * cols + x / tile) as usize
        };
        let mut per_tile: Vec<Vec<f64>> = vec![Vec::new(); n_tiles];
        for (i, a) in self.axes.iter().enumerate() {
            let e = a[axis];
            if e.kind == KIND_FIT {
                if let Some(v) = per_tile.get_mut(tile_of(i)) {
                    v.push(f64::from(e.reduced));
                }
            }
        }
        let typical: Vec<f64> = per_tile.iter_mut().map(|v| median(v).max(1.0)).collect();
        self.axes
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let e = a[axis];
                let mut var = f64::from(e.var);
                if e.kind == KIND_FIT {
                    let over =
                        f64::from(e.reduced) / typical.get(tile_of(i)).copied().unwrap_or(1.0);
                    if over > CHI_GATE {
                        var *= over;
                    }
                }
                var
            })
            .collect()
    }

    /// Each tile's model floor (a variance, projector px squared) for one axis: how far fitted
    /// readings stray from a plane through their fitted neighbours, beyond what their own
    /// variances (`vars`, before the floor) and the plane's error explain. A tile with too few
    /// checked readings takes the whole picture's.
    fn floors(&self, proj: &[[f32; 2]], axis: usize, cols: u32, vars: &[f64]) -> Vec<f64> {
        let (w, h) = (self.w, self.h);
        let tile = crate::focus::BLUR_TILE;
        let n_tiles = cols as usize * h.div_ceil(tile) as usize;
        let fitted = |x: i64, y: i64| -> Option<(f64, f64)> {
            if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) {
                return None;
            }
            let i = (y as u32 * w + x as u32) as usize;
            let e = self.axes[i][axis];
            let v = proj[i][axis];
            (e.kind == KIND_FIT && v.is_finite()).then(|| (f64::from(v), vars[i]))
        };
        let mut per_tile: Vec<Vec<Checked>> = vec![Vec::new(); n_tiles];
        let mut all = Vec::new();
        for y in (0..h).step_by(PLANE_STRIDE as usize) {
            for x in (0..w).step_by(PLANE_STRIDE as usize) {
                let Some((v0, var0)) = fitted(i64::from(x), i64::from(y)) else {
                    continue;
                };
                let mut nb = Vec::with_capacity(48);
                for dy in -PLANE_RADIUS..=PLANE_RADIUS {
                    for dx in -PLANE_RADIUS..=PLANE_RADIUS {
                        if (dx, dy) == (0, 0) {
                            continue;
                        }
                        if let Some((v, var)) = fitted(i64::from(x) + dx, i64::from(y) + dy) {
                            nb.push((dx as f64, dy as f64, v - v0, var));
                        }
                    }
                }
                if nb.len() < PLANE_MIN {
                    continue;
                }
                let Some(plane) = plane_at_origin(&nb) else {
                    continue;
                };
                let c = Checked {
                    r2: plane.at * plane.at,
                    var: var0 + plane.var,
                    per_floor: 1.0 + plane.per_floor,
                };
                let t = ((y / tile) * cols + x / tile) as usize;
                if let Some(s) = per_tile.get_mut(t) {
                    s.push(c);
                }
                all.push(c);
            }
        }
        let whole = if all.len() >= TILE_MIN {
            shared_floor(&all)
        } else {
            0.0
        };
        per_tile
            .iter()
            .map(|s| {
                if s.len() >= TILE_MIN {
                    shared_floor(s)
                } else {
                    whole
                }
            })
            .collect()
    }
}

/// One reading checked against the plane through its neighbours: its squared distance from the
/// plane, the variance that distance has without a floor (the reading's own and the plane's),
/// and how many times a shared floor `f` it carries (once for the reading, `sum(c^2)` for the
/// plane): `r2` is expected to spread like `var + per_floor * f`.
#[derive(Debug, Clone, Copy)]
struct Checked {
    r2: f64,
    var: f64,
    per_floor: f64,
}

/// The variance `f` every reading of a set shares beyond its own: the one that puts
/// [`WITHIN_ONE`] of the readings within one sigma of their plane (`r2 <= var + per_floor * f`),
/// `0` when they stray no more than their own variances say.
///
/// It once brought the median of `r2 / (var + f)` to that of a squared standard normal value
/// (0.455). That is the same thing for a Gaussian error, but the part of the error the floor
/// stands for is not Gaussian: it is the model's misfit (a blur or a camera pixel's width
/// between the decoder's levels, the peak's interpolation between quarter-pixel steps), which
/// moves a reading by an amount that repeats with its place along the stripes and is bounded,
/// spread more like an even band than a bell. An even spread's median is 0.87 of its sigma, not
/// 0.674, so matching the median stated it about a quarter too large: the bench's sharp and
/// blurred rooms had 74 to 78 % of their floored readings within one sigma instead of 68 %.
/// Matching the share within one sigma asks of the floor exactly what a sigma promises, for any
/// shape of misfit. (Before that it was `median(r2) / 0.455 - median(var)`, which in a tile half
/// dark and half bright can subtract one population's variance from the other's residuals.)
fn shared_floor(samples: &[Checked]) -> f64 {
    let mut q = Vec::with_capacity(samples.len());
    let mut within = |f: f64| {
        q.clear();
        q.extend(
            samples
                .iter()
                .map(|c| c.r2 / (c.var + c.per_floor * f).max(1e-12)),
        );
        quantile(&mut q, WITHIN_ONE)
    };
    if within(0.0) <= 1.0 {
        return 0.0;
    }
    // At `hi` every ratio is at most `r2 / hi <= 1` (`per_floor >= 1`), so the share is met.
    let mut lo = 0.0;
    let mut hi = samples.iter().map(|c| c.r2).fold(0.0, f64::max);
    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        if within(mid) > 1.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The least-squares plane through neighbours `(dx, dy, v, var)` (`v` relative to the centre
/// reading), at the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PlaneAtCentre {
    /// The plane's value at the origin: the centre's leave-one-out residual, negated.
    at: f64,
    /// That value's variance from its neighbours' own: `sum(c_j^2 var_j)`, with `c_j` the weight
    /// neighbour `j` has in it.
    var: f64,
    /// `sum(c_j^2)`: how many times a floor every reading shares enters that variance.
    per_floor: f64,
}

/// [`PlaneAtCentre`] for `pts`, `None` when they do not fix a plane. The plane's own error was
/// once taken as `1 / n` of the centre's variance; a sharp reading's neighbours can be many
/// times less sure than it (their variance swings with their place along the stripes), and the
/// plane's error then counted as the floor's.
fn plane_at_origin(pts: &[(f64, f64, f64, f64)]) -> Option<PlaneAtCentre> {
    let mut m = [[0.0f64; 3]; 3];
    for &(dx, dy, _, _) in pts {
        let row = [1.0, dx, dy];
        for a in 0..3 {
            for b in 0..3 {
                m[a][b] += row[a] * row[b];
            }
        }
    }
    let d = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if d.abs() < 1e-9 {
        return None;
    }
    // The first row of `m^-1` (cofactors over the determinant): a neighbour's weight at the
    // origin is that row times `(1, dx, dy)`.
    let inv = [
        (m[1][1] * m[2][2] - m[1][2] * m[2][1]) / d,
        -(m[0][1] * m[2][2] - m[0][2] * m[2][1]) / d,
        (m[0][1] * m[1][2] - m[0][2] * m[1][1]) / d,
    ];
    let mut plane = PlaneAtCentre {
        at: 0.0,
        var: 0.0,
        per_floor: 0.0,
    };
    for &(dx, dy, v, var) in pts {
        let c = inv[0] + inv[1] * dx + inv[2] * dy;
        plane.at += c * v;
        plane.var += c * c * var;
        plane.per_floor += c * c;
    }
    Some(plane)
}

/// The `q` quantile of `v` (`v` is reordered), `0` when it is empty.
fn quantile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let k = ((v.len() - 1) as f64 * q).round() as usize;
    let (_, &mut m, _) = v.select_nth_unstable_by(k.min(v.len() - 1), f64::total_cmp);
    m
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mid = v.len() / 2;
    let (_, &mut m, _) = v.select_nth_unstable_by(mid, f64::total_cmp);
    m
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// A misfit spread evenly over `-a..a` (what a bounded, stripe-periodic misfit looks like)
    /// gets the floor that puts 68.3 % of readings within one sigma: `sigma = 0.683 a`. The
    /// median rule this replaced gave `0.5 a / 0.674 = 0.742 a`, 74 % within.
    #[test]
    fn an_even_misfit_gets_a_floor_that_keeps_68_percent_within_one_sigma() {
        let a = 0.01;
        let n = 2001i32;
        let samples: Vec<Checked> = (0..n)
            .map(|i| {
                let u = a * (2.0 * f64::from(i) / f64::from(n - 1) - 1.0);
                Checked {
                    r2: u * u,
                    var: 0.0,
                    per_floor: 1.0,
                }
            })
            .collect();
        let sigma = shared_floor(&samples).sqrt();
        assert!((sigma / a - 0.6827).abs() < 0.005, "sigma {sigma}");
        let within = samples.iter().filter(|c| c.r2 <= sigma * sigma).count();
        let share = within as f64 / f64::from(n);
        assert!((share - 0.6827).abs() < 0.01, "{share}");
        // The plane's share of the floor is taken out: the same spread with every residual
        // carrying the floor twice gets half of it.
        let twice: Vec<Checked> = samples
            .iter()
            .map(|c| Checked {
                per_floor: 2.0,
                ..*c
            })
            .collect();
        let half = shared_floor(&twice);
        assert!((half / (sigma * sigma) - 0.5).abs() < 0.01, "{half}");
        // Readings that stray no more than their own variances say need no floor.
        let calm: Vec<Checked> = samples
            .iter()
            .map(|c| Checked { var: a * a, ..*c })
            .collect();
        assert_eq!(shared_floor(&calm), 0.0);
    }

    /// The plane through a reading's neighbours: exact on a plane, and its error comes from the
    /// neighbours' own variances, not from the centre's.
    #[test]
    fn the_plane_s_error_comes_from_its_neighbours() {
        let mut pts = Vec::new();
        for dy in -3i32..=3 {
            for dx in -3i32..=3 {
                if (dx, dy) != (0, 0) {
                    let (x, y) = (f64::from(dx), f64::from(dy));
                    pts.push((x, y, 0.25 + 0.5 * x - 0.125 * y, 0.01));
                }
            }
        }
        let p = plane_at_origin(&pts).unwrap();
        assert!((p.at - 0.25).abs() < 1e-12, "{}", p.at);
        // A full symmetric window weighs every neighbour `1 / 48` at the centre.
        assert!((p.per_floor - 1.0 / 48.0).abs() < 1e-12, "{}", p.per_floor);
        assert!((p.var - 0.01 / 48.0).abs() < 1e-12, "{}", p.var);
        // Neighbours far less sure than the centre make the plane less sure too.
        for q in &mut pts {
            q.3 = 1.0;
        }
        let loose = plane_at_origin(&pts).unwrap();
        assert!((loose.var - 1.0 / 48.0).abs() < 1e-12, "{}", loose.var);
        // One row of neighbours does not fix a plane.
        let row: Vec<_> = (1..=12).map(|i| (f64::from(i), 0.0, 0.0, 1.0)).collect();
        assert_eq!(plane_at_origin(&row), None);
    }
}
