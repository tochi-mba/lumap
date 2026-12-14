//! Pictures of numbers: one value a pixel ([`Field`]) or one direction a pixel ([`VecField`]),
//! row-major with pixel centres at `x + 0.5, y + 0.5`, like the image buffers.

/// One number for every pixel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Field {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// One value per pixel, row by row.
    pub data: Vec<f32>,
}

/// One direction for every pixel: `[x, y]`, y down.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VecField {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// One vector per pixel, row by row.
    pub data: Vec<[f32; 2]>,
}

/// Where a continuous position falls between pixel centres: the pixel above and to the left,
/// and how far past its centre the position is, across and down (0 to 1). `None` for a
/// position that is not a number.
fn between(x: f32, y: f32) -> Option<(i64, i64, f32, f32)> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    Some((x0 as i64, y0 as i64, fx - x0, fy - y0))
}

/// One pass of a box blur along the lines of a picture: every element becomes the mean of
/// the `2 * radius + 1` elements round it on its line, the ends repeated. `lines` is how many
/// lines there are and how far apart they start, `along` how long a line is and how far apart
/// its elements are.
fn box_pass(
    src: &[f32],
    dst: &mut [f32],
    lines: (usize, usize),
    along: (usize, usize),
    radius: i64,
) {
    let (count, line_step) = lines;
    let (len, step) = along;
    let n = (2 * radius + 1) as f64;
    for line in 0..count {
        let base = line * line_step;
        let pick = |k: i64| f64::from(src[base + k.clamp(0, len as i64 - 1) as usize * step]);
        let mut sum: f64 = (-radius..=radius).map(pick).sum();
        for k in 0..len {
            dst[base + k * step] = (sum / n) as f32;
            let k = k as i64;
            sum += pick(k + radius + 1) - pick(k - radius);
        }
    }
}

impl Field {
    /// A field of zeros.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self::filled(width, height, 0.0)
    }

    /// A field that reads `value` everywhere.
    #[must_use]
    pub fn filled(width: u32, height: u32, value: f32) -> Self {
        Self {
            width,
            height,
            data: vec![value; width as usize * height as usize],
        }
    }

    /// A field whose every pixel is `f(x, y)`.
    #[must_use]
    pub fn from_fn(width: u32, height: u32, f: impl Fn(u32, u32) -> f32) -> Self {
        let mut data = Vec::with_capacity(width as usize * height as usize);
        for y in 0..height {
            for x in 0..width {
                data.push(f(x, y));
            }
        }
        Self {
            width,
            height,
            data,
        }
    }

    /// The value at `(x, y)`; panics outside the field.
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> f32 {
        self.data[y as usize * self.width as usize + x as usize]
    }

    /// The value at `(x, y)`, the nearest edge pixel's outside the field (0 for an empty one).
    #[must_use]
    pub fn at(&self, x: i64, y: i64) -> f32 {
        if self.width == 0 || self.height == 0 {
            return 0.0;
        }
        let x = x.clamp(0, i64::from(self.width) - 1) as u32;
        let y = y.clamp(0, i64::from(self.height) - 1) as u32;
        self.get(x, y)
    }

    /// The value at a continuous position, blended from the four pixels round it (edges
    /// repeated); 0 for a position that is not a number. What a particle reads where it is.
    #[must_use]
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        let Some((x0, y0, tx, ty)) = between(x, y) else {
            return 0.0;
        };
        let top = self.at(x0, y0) * (1.0 - tx) + self.at(x0 + 1, y0) * tx;
        let bottom = self.at(x0, y0 + 1) * (1.0 - tx) + self.at(x0 + 1, y0 + 1) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// The largest value in the field (0 for an empty one).
    #[must_use]
    pub fn max(&self) -> f32 {
        self.data.iter().copied().fold(0.0, f32::max)
    }

    /// This field with every pixel the mean of the square of `2 * radius + 1` pixels round
    /// it, the edges repeated: a box blur. Twice over it is as smooth as a tent.
    #[must_use]
    pub fn blurred(&self, radius: u32) -> Self {
        let (w, h) = (self.width as usize, self.height as usize);
        if radius == 0 || w == 0 || h == 0 || self.data.len() != w * h {
            return self.clone();
        }
        let mut rows = vec![0.0; w * h];
        box_pass(&self.data, &mut rows, (h, w), (w, 1), i64::from(radius));
        let mut out = vec![0.0; w * h];
        box_pass(&rows, &mut out, (w, 1), (h, w), i64::from(radius));
        Self {
            width: self.width,
            height: self.height,
            data: out,
        }
    }

    /// Which way the field rises at every pixel, and how steeply: a Sobel gradient scaled so
    /// that a field rising by `s` a pixel reads `s` (half that along the frame's rim, where
    /// the edge pixel stands in for the one past it).
    #[must_use]
    pub fn gradient(&self) -> VecField {
        let mut out = VecField::new(self.width, self.height);
        if self.data.len() != out.data.len() {
            return out;
        }
        let w = self.width as usize;
        for (i, g) in out.data.iter_mut().enumerate() {
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let a = |dx: i64, dy: i64| self.at(x + dx, y + dy);
            let gx = (a(1, -1) + 2.0 * a(1, 0) + a(1, 1)) - (a(-1, -1) + 2.0 * a(-1, 0) + a(-1, 1));
            let gy = (a(-1, 1) + 2.0 * a(0, 1) + a(1, 1)) - (a(-1, -1) + 2.0 * a(0, -1) + a(1, -1));
            *g = [gx / 8.0, gy / 8.0];
        }
        out
    }
}

impl VecField {
    /// A field of zero vectors.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![[0.0; 2]; width as usize * height as usize],
        }
    }

    /// The vector at `(x, y)`; panics outside the field.
    #[must_use]
    pub fn get(&self, x: u32, y: u32) -> [f32; 2] {
        self.data[y as usize * self.width as usize + x as usize]
    }

    /// The vector at `(x, y)`, the nearest edge pixel's outside the field (zero for an empty
    /// one).
    #[must_use]
    pub fn at(&self, x: i64, y: i64) -> [f32; 2] {
        if self.width == 0 || self.height == 0 {
            return [0.0; 2];
        }
        let x = x.clamp(0, i64::from(self.width) - 1) as u32;
        let y = y.clamp(0, i64::from(self.height) - 1) as u32;
        self.get(x, y)
    }

    /// The vector at a continuous position, blended from the four pixels round it (edges
    /// repeated); zero for a position that is not a number.
    #[must_use]
    pub fn sample(&self, x: f32, y: f32) -> [f32; 2] {
        let Some((x0, y0, tx, ty)) = between(x, y) else {
            return [0.0; 2];
        };
        let (a, b) = (self.at(x0, y0), self.at(x0 + 1, y0));
        let (c, d) = (self.at(x0, y0 + 1), self.at(x0 + 1, y0 + 1));
        std::array::from_fn(|k| {
            let top = a[k] * (1.0 - tx) + b[k] * tx;
            let bottom = c[k] * (1.0 - tx) + d[k] * tx;
            top * (1.0 - ty) + bottom * ty
        })
    }
}
