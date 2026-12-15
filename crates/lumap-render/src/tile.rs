//! The finishing tile: an optional last step of the post pass, given to the build.
//!
//! `LUMAP_FINISH_TILE` holds it as text when lumap is compiled. Each cell of the tile scales the
//! blue of the pixels it covers a little up or a little down. A build that is given none, which
//! is every build from this repository alone, leaves pictures as the post pass made them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

/// How much each channel adds to the brightness of light (Rec. 709).
const SHARE: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// A square tile repeated across an output.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishTile {
    /// Cells along each side.
    pub cells: u32,
    /// Output pixels along each side of a cell.
    pub pitch: f64,
    /// The most a cell scales blue by: 0.02 is two parts in a hundred, up or down.
    pub strength: f64,
    /// The most a cell may change a pixel's brightness by, as blue's share times its scale.
    pub swing: f64,
    /// The most a cell moves blue by, of its whole range: what shows on a bright plain wall.
    pub step: f64,
    /// `cells * cells` bytes, row by row: 255 scales up, 0 down.
    pub data: Vec<u8>,
    /// The SHA-256, in hex, of the key that sets this tile aside.
    key: String,
}

impl FinishTile {
    /// Reads `1;cells;pitch;strength;swing;step;key;bits`, the bits in hex, four cells to a digit.
    /// `None` for anything else.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let mut parts = text.trim().split(';');
        if parts.next()? != "1" {
            return None;
        }
        let cells: u32 = parts.next()?.parse().ok()?;
        let mut number = || -> Option<f64> {
            let v: f64 = parts.next()?.parse().ok()?;
            (v.is_finite() && v > 0.0).then_some(v)
        };
        let (pitch, strength, swing, step) = (number()?, number()?, number()?, number()?);
        let key = parts.next()?.to_ascii_lowercase();
        let digits = parts.next()?;
        let wanted = cells as usize * cells as usize;
        if !(4..=1024).contains(&cells)
            || !wanted.is_multiple_of(4)
            || digits.len() != wanted / 4
            || strength > 0.5
            || parts.next().is_some()
        {
            return None;
        }
        let mut data = Vec::with_capacity(wanted);
        for digit in digits.chars() {
            let four = digit.to_digit(16)?;
            data.extend([8, 4, 2, 1].map(|bit| if four & bit == 0 { 0 } else { 255 }));
        }
        Some(Self {
            cells,
            pitch,
            strength,
            swing,
            step,
            data,
            key,
        })
    }

    /// `rgb` at output pixel `(px, py)` with the tile laid over it. The shader does the same.
    #[must_use]
    pub fn over(&self, rgb: [f64; 3], px: f64, py: f64) -> [f64; 3] {
        // Between the middles of four cells, with a soft step from one to the next.
        let (x, y) = (px / self.pitch - 0.5, py / self.pitch - 0.5);
        let soft = |v: f64| {
            let t = ((v - v.floor() - 0.25) / 0.5).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (sx, sy) = (soft(x), soft(y));
        let row =
            |y: f64| self.side(x.floor(), y) * (1.0 - sx) + self.side(x.floor() + 1.0, y) * sx;
        let side = row(y.floor()) * (1.0 - sy) + row(y.floor() + 1.0) * sy;
        // Blue hardly adds to the brightness of most colours. Where it does, scale it less.
        let light = [0, 1, 2].map(|i| rgb[i] * rgb[i] * SHARE[i]);
        let share = light[2] / light.iter().sum::<f64>().max(1e-6);
        let by = self.strength.min(self.swing / share.max(1e-6));
        let step = (rgb[2] * by).min(self.step);
        [rgb[0], rgb[1], (rgb[2] + side * step).clamp(0.0, 1.0)]
    }

    /// 1 where the cell in this column and row scales up, -1 where it scales down.
    fn side(&self, column: f64, row: f64) -> f64 {
        let wrap = |v: f64| (v as i64).rem_euclid(i64::from(self.cells)) as usize;
        let at = wrap(row) * self.cells as usize + wrap(column);
        if self.data.get(at).copied().unwrap_or(0) > 127 {
            1.0
        } else {
            -1.0
        }
    }
}

static ASIDE: AtomicBool = AtomicBool::new(false);

fn built_in() -> Option<&'static Arc<FinishTile>> {
    static TILE: OnceLock<Option<Arc<FinishTile>>> = OnceLock::new();
    TILE.get_or_init(|| {
        option_env!("LUMAP_FINISH_TILE")
            .and_then(FinishTile::from_text)
            .map(Arc::new)
    })
    .as_ref()
}

/// The tile this build was given, unless it has been set aside.
#[must_use]
pub fn current() -> Option<Arc<FinishTile>> {
    if ASIDE.load(Ordering::Relaxed) {
        return None;
    }
    built_in().cloned()
}

/// Sets the tile aside until lumap ends, when `digest` is the SHA-256 of its key in hex.
pub fn set_aside(digest: &str) {
    if built_in().is_some_and(|tile| tile.key.eq_ignore_ascii_case(digest)) {
        ASIDE.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn tile(bits: &str) -> Option<FinishTile> {
        FinishTile::from_text(&format!("1;4;8;0.02;0.0027;0.02;AB12;{bits}"))
    }

    #[test]
    fn a_tile_is_read_whole_or_not_at_all() {
        let t = tile("8421").unwrap();
        assert_eq!((t.cells, t.pitch, t.strength, t.step), (4, 8.0, 0.02, 0.02));
        assert_eq!(t.data[..4], [255, 0, 0, 0]);
        assert_eq!(t.data[12..], [0, 0, 0, 255]);
        assert_eq!(t.key, "ab12");
        for bad in ["", "842", "84211", "842x", "8421;more"] {
            assert!(tile(bad).is_none(), "{bad}");
        }
        for bad in [
            "",
            "2;4;8;0.02;0.0027;1;ab;8421",
            "1;3;8;0.02;0.0027;1;ab;842",
            "1;4;0;0.02;0.0027;1;ab;8421",
            "1;4;8;0.9;0.0027;1;ab;8421",
            "1;4;8;NaN;0.0027;1;ab;8421",
            "1;4;8;0.02",
        ] {
            assert!(FinishTile::from_text(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_cell_scales_blue_and_leaves_the_rest() {
        let t = tile("8421").unwrap();
        let grey = [0.5, 0.5, 0.5];
        let near = |got: [f64; 3], blue: f64| {
            assert_eq!(got[..2], grey[..2]);
            assert!((got[2] - blue).abs() < 1e-12, "{got:?}, wanted {blue}");
        };
        near(t.over(grey, 4.0, 4.0), 0.51);
        near(t.over(grey, 12.0, 4.0), 0.49);
        // Half way from one cell to the next, neither.
        near(t.over(grey, 8.0, 4.0), 0.5);
        // It repeats, to the left of the first cell too.
        assert_eq!(t.over(grey, 35.0, 36.0), t.over(grey, 3.0, 4.0));
        assert_eq!(t.over(grey, -1.0, 4.0), t.over(grey, 31.0, 4.0));
        assert_eq!(t.over([0.0; 3], 4.0, 4.0), [0.0; 3], "black stays black");
        assert_eq!(t.over([1.0; 3], 4.0, 4.0), [1.0; 3], "white stays in range");
        // Blue alone is all of the light, so it moves by the swing and no more.
        let blue = t.over([0.0, 0.0, 0.5], 4.0, 4.0);
        assert!((blue[2] - 0.5 * 1.0027).abs() < 1e-12, "{blue:?}");
        // Nor by more than the step, however bright it is.
        let small = FinishTile { step: 0.004, ..t };
        near(small.over(grey, 4.0, 4.0), 0.504);
    }

    #[test]
    fn a_build_without_a_tile_has_none() {
        if option_env!("LUMAP_FINISH_TILE").is_none_or(str::is_empty) {
            assert!(current().is_none());
            set_aside("ab12");
            assert!(!ASIDE.load(Ordering::Relaxed));
        }
    }
}
