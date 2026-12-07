//! The wall as the projector sees it, as far as the stripes read so far place it. Every cell
//! of the camera's picture knows which band of the projector it lies in; painted there in its
//! own colour, the cells make the projector's-eye photo. Early on the bands are wide, so the
//! picture is a few bars of averaged colour; each stripe pair halves them, and the picture
//! sharpens the way a photograph develops.

use super::Preview;
use lumap_vision::Rgba;
use std::collections::HashMap;

/// Tiles are told apart down to this many halvings an axis: finer than the picture is drawn.
const FINEST: u32 = 8;

/// A tile's colours added up, and how many cells they came from.
type Tally = ([u32; 3], u32);

impl Preview {
    /// The picture so far, `width` pixels across and as tall as the projector's shape makes
    /// it. Transparent where nothing is placed yet.
    pub fn developed(&self, width: u32) -> Rgba {
        let (pw, ph) = self.size;
        let width = width.max(1);
        let height = (u64::from(width) * u64::from(ph) / u64::from(pw.max(1))).max(1) as u32;
        // A tile is a band across and a band down, each at the depth its cells have read.
        let mut tiles: HashMap<(u32, u32, u32, u32), Tally> = HashMap::new();
        for cell in &self.cells {
            if !cell.lit || cell.x.n + cell.y.n == 0 {
                continue;
            }
            let (kx, ky) = (cell.x.n.min(FINEST), cell.y.n.min(FINEST));
            let key = (kx, ky, cell.x.band_at(kx), cell.y.band_at(ky));
            let (sum, n) = tiles.entry(key).or_default();
            for (total, v) in sum.iter_mut().zip(cell.rgb) {
                *total += u32::from(v);
            }
            *n += 1;
        }
        // Coarse tiles first, so finer ones paint over them and gaps keep the coarser colour.
        let mut order: Vec<_> = tiles.into_iter().collect();
        order.sort_by_key(|&((kx, ky, bx, by), _)| (kx + ky, kx, by, bx));
        let mut out = Rgba::new(width, height);
        for ((kx, ky, bx, by), (sum, n)) in order {
            let (x0, x1) = extent(bx, kx, self.full.0, pw, width);
            let (y0, y1) = extent(by, ky, self.full.1, ph, height);
            let [r, g, b] = sum.map(|total| (total / n.max(1)) as u8);
            for y in y0..y1 {
                for x in x0..x1 {
                    out.set(x, y, [r, g, b, 255]);
                }
            }
        }
        out
    }
}

/// The pixels, from and up to, that band `band` of `2^k` covers in a picture `across` pixels
/// along an axis the projector has `size` pixels on and a full code reads in `full` stripes.
fn extent(band: u32, k: u32, full: u32, size: u32, across: u32) -> (u32, u32) {
    let shift = full.saturating_sub(k).min(31);
    let size = u64::from(size.max(1));
    let from = (u64::from(band) << shift).min(size);
    let to = ((u64::from(band) + 1) << shift).min(size);
    let across = u64::from(across);
    (
        (from * across / size) as u32,
        (to * across).div_ceil(size) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::extent;

    #[test]
    fn bands_map_onto_the_picture_and_stop_at_the_projectors_edge() {
        // 1080 rows read in 11 stripes: the code runs to 2048, the picture stops at 1080.
        assert_eq!(extent(0, 1, 11, 1080, 180), (0, 171));
        assert_eq!(extent(1, 1, 11, 1080, 180), (170, 180));
        // A band wholly beyond the projector covers nothing.
        assert_eq!(extent(3, 2, 11, 1080, 180), (180, 180));
        // Before any stripe, the one band is the whole picture.
        assert_eq!(extent(0, 0, 11, 1920, 320), (0, 320));
        assert_eq!(extent(5, 3, 11, 1920, 320), (213, 256));
    }
}
