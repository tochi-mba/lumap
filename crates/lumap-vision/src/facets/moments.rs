//! Sums over readings from which the best plane through them, and how badly any plane misses
//! them, come without looking at the readings again. Sums of two groups add up.
use super::readings::relief;
use lumap_core::geom::{Mat3, Vec2};

/// Weighted sums over readings.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Moments {
    w: f64,
    x: f64,
    y: f64,
    k: f64,
    xx: f64,
    xy: f64,
    yy: f64,
    xk: f64,
    yk: f64,
    kk: f64,
    /// Weighted sum of relief per projector pixel.
    step: f64,
    /// How many independent readings they are worth.
    pub worth: f64,
    /// How many readings were added.
    pub count: u32,
}

impl Moments {
    pub fn add(&mut self, spot: Vec2, k: f64, weight: f64, worth: f64, step: f64) {
        let (x, y, w) = (spot.x, spot.y, weight);
        self.w += w;
        self.x += w * x;
        self.y += w * y;
        self.k += w * k;
        self.xx += w * x * x;
        self.xy += w * x * y;
        self.yy += w * y * y;
        self.xk += w * x * k;
        self.yk += w * y * k;
        self.kk += w * k * k;
        self.step += w * step;
        self.worth += worth;
        self.count += 1;
    }

    pub fn join(&mut self, o: &Self) {
        self.w += o.w;
        self.x += o.x;
        self.y += o.y;
        self.k += o.k;
        self.xx += o.xx;
        self.xy += o.xy;
        self.yy += o.yy;
        self.xk += o.xk;
        self.yk += o.yk;
        self.kk += o.kk;
        self.step += o.step;
        self.worth += o.worth;
        self.count += o.count;
    }

    pub fn joined(mut self, o: &Self) -> Self {
        self.join(o);
        self
    }

    /// The best plane, `None` for readings on one line or too few.
    pub fn plane(&self) -> Option<[f64; 3]> {
        if self.count < 3 || self.w <= 0.0 {
            return None;
        }
        // About their middle, so that nothing is lost between large numbers.
        let (x, y, k) = (self.x / self.w, self.y / self.w, self.k / self.w);
        let (xx, xy, yy) = (
            self.xx / self.w - x * x,
            self.xy / self.w - x * y,
            self.yy / self.w - y * y,
        );
        let (xk, yk) = (self.xk / self.w - x * k, self.yk / self.w - y * k);
        let det = xx * yy - xy * xy;
        let size = xx + yy;
        if !det.is_finite() || det <= 1e-9 * size * size {
            return None;
        }
        let (a, b) = ((xk * yy - yk * xy) / det, (yk * xx - xk * xy) / det);
        Some([a, b, k - a * x - b * y])
    }

    /// The squares of how far each reading is off `plane`, in its own spreads, added up.
    pub fn miss(&self, [a, b, c]: [f64; 3]) -> f64 {
        let cross = a * self.xk + b * self.yk + c * self.k;
        let own = a * a * self.xx
            + 2.0 * a * b * self.xy
            + b * b * self.yy
            + 2.0 * c * (a * self.x + b * self.y)
            + c * c * self.w;
        (self.kk - 2.0 * cross + own).max(0.0)
    }

    /// [`Self::miss`] for one reading of them: about 1 is as good as they were read.
    pub fn typical(&self, plane: [f64; 3]) -> f64 {
        self.miss(plane) / self.worth.max(1e-9)
    }

    /// Their middle.
    pub fn middle(&self) -> Vec2 {
        Vec2::new(self.x, self.y) * (1.0 / self.w.max(1e-300))
    }

    /// How far their middle is off `plane`, in relief.
    pub fn off(&self, plane: [f64; 3]) -> f64 {
        self.k / self.w.max(1e-300) - relief(plane, self.middle())
    }

    /// One spread of a reading here, in relief.
    pub fn spread(&self) -> f64 {
        (self.worth / self.w.max(1e-300)).sqrt()
    }

    /// How much relief one projector pixel is here.
    pub fn step(&self) -> f64 {
        self.step / self.w.max(1e-300)
    }

    /// How unsure the best plane's relief is at a place: nine numbers `C`, the square of one
    /// spread there being `X C X`.
    pub fn doubt(&self) -> Option<Mat3> {
        let most = self.w.max(1e-300);
        let own = Mat3([
            self.xx / most,
            self.xy / most,
            self.x / most,
            self.xy / most,
            self.yy / most,
            self.y / most,
            self.x / most,
            self.y / most,
            1.0,
        ]);
        let inverse = own.inverse()?;
        Some(Mat3(inverse.0.map(|v| v / most)))
    }
}

/// One spread of a plane's relief at `spot`, from its [`Moments::doubt`].
pub(super) fn doubt_at(doubt: &Mat3, spot: Vec2) -> f64 {
    let x = [spot.x, spot.y, 1.0];
    let mut sum = 0.0;
    for (r, a) in x.iter().enumerate() {
        for (c, b) in x.iter().enumerate() {
            sum += a * b * doubt.at(r, c);
        }
    }
    sum.max(0.0).sqrt()
}
