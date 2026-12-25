//! The lattice of value noise over one box, hashed once for a whole frame.

use super::{hash, noise_with};

/// The lattice of [`super::value_noise`] over one box, hashed once for a whole frame: a generator
/// that asks for noise at every pixel pays for a few dozen hashes instead of eight a pixel,
/// and gets exactly the same values (a point outside the box is hashed as before).
pub(super) struct Lattice {
    from: (i64, i64, i64),
    size: (i64, i64),
    corners: Vec<f64>,
}

impl Lattice {
    /// The lattice under every point with `x` and `y` in the given ranges and depth `z`.
    pub(super) fn over(x: (f64, f64), y: (f64, f64), z: f64) -> Self {
        let from = (x.0.floor() as i64, y.0.floor() as i64, z.floor() as i64);
        let size = (
            x.1.floor() as i64 - from.0 + 2,
            y.1.floor() as i64 - from.1 + 2,
        );
        let mut corners = Vec::with_capacity((size.0 * size.1 * 2).max(0) as usize);
        for dz in 0..2 {
            for dy in 0..size.1 {
                for dx in 0..size.0 {
                    corners.push(hash(from.0 + dx, from.1 + dy, from.2 + dz));
                }
            }
        }
        Self {
            from,
            size,
            corners,
        }
    }

    pub(super) fn noise(&self, x: f64, y: f64, z: f64) -> f64 {
        let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
        let (dx, dy, dz) = (
            xi as i64 - self.from.0,
            yi as i64 - self.from.1,
            zi as i64 - self.from.2,
        );
        if dx >= 0 && dx + 1 < self.size.0 && dy >= 0 && dy + 1 < self.size.1 && dz == 0 {
            let (fx, fy, fz) = (x - xi, y - yi, z - zi);
            let sx = fx * fx * (3.0 - 2.0 * fx);
            let sy = fy * fy * (3.0 - 2.0 * fy);
            let sz = fz * fz * (3.0 - 2.0 * fz);
            let w = self.size.0 as usize;
            let plane = (self.size.0 * self.size.1) as usize;
            let i00 = dy as usize * w + dx as usize;
            let i01 = i00 + w;
            let c = &self.corners;
            let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
            let x0 = lerp(
                lerp(c[i00], c[i00 + 1], sx),
                lerp(c[i01], c[i01 + 1], sx),
                sy,
            );
            let x1 = lerp(
                lerp(c[plane + i00], c[plane + i00 + 1], sx),
                lerp(c[plane + i01], c[plane + i01 + 1], sx),
                sy,
            );
            lerp(x0, x1, sz)
        } else {
            noise_with(x, y, z, |cx, cy, cz| {
                let (dx, dy, dz) = (cx - self.from.0, cy - self.from.1, cz - self.from.2);
                if (0..self.size.0).contains(&dx)
                    && (0..self.size.1).contains(&dy)
                    && (0..2).contains(&dz)
                {
                    self.corners[((dz * self.size.1 + dy) * self.size.0 + dx) as usize]
                } else {
                    hash(cx, cy, cz)
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::value_noise;
    use super::*;

    #[test]
    fn a_lattice_gives_exactly_the_noise_it_stands_for() {
        let field = Lattice::over((0.0, 5.0), (1.3, 3.8), 2.7);
        for i in 0..200 {
            let (x, y) = (f64::from(i) * 0.031, 1.3 + f64::from(i % 17) * 0.15);
            assert_eq!(
                field.noise(x, y, 2.7).to_bits(),
                value_noise(x, y, 2.7).to_bits()
            );
        }
        // Outside its box it hashes as before.
        assert_eq!(
            field.noise(-3.2, 9.5, 7.1).to_bits(),
            value_noise(-3.2, 9.5, 7.1).to_bits()
        );
    }
}
