//! The squares a picture is kept in, so what has not changed is not painted again: which are
//! lit, which must be painted, which a held picture has fallen behind on.

/// Side of a tile, in pixels.
pub const TILE: u32 = 32;

/// A mark for each tile of a picture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tiles {
    cols: u32,
    rows: u32,
    on: Vec<bool>,
}

impl Tiles {
    /// No tile marked, for a picture `width` by `height` pixels.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let (cols, rows) = (width.div_ceil(TILE), height.div_ceil(TILE));
        Self {
            cols,
            rows,
            on: vec![false; (cols * rows) as usize],
        }
    }

    /// Marks none.
    pub fn clear(&mut self) {
        self.on.fill(false);
    }

    /// Marks all.
    pub fn fill(&mut self) {
        self.on.fill(true);
    }

    /// Whether any is marked.
    #[must_use]
    pub fn any(&self) -> bool {
        self.on.contains(&true)
    }

    /// How many are marked.
    #[must_use]
    pub fn count(&self) -> usize {
        self.on.iter().filter(|v| **v).count()
    }

    /// How many tiles there are.
    #[must_use]
    pub fn total(&self) -> usize {
        self.on.len()
    }

    /// Whether the tile in column `tx` of row `ty` is marked.
    #[inline]
    #[must_use]
    pub fn get(&self, tx: u32, ty: u32) -> bool {
        tx < self.cols && self.on[(ty * self.cols + tx) as usize]
    }

    /// Marks the tile in column `tx` of row `ty`.
    #[inline]
    pub fn set(&mut self, tx: u32, ty: u32) {
        if tx < self.cols && ty < self.rows {
            self.on[(ty * self.cols + tx) as usize] = true;
        }
    }

    /// The tiles that the pixels from `(x0, y0)` up to `(x1, y1)` fall in: the first and one
    /// past the last column, the first and one past the last row.
    #[must_use]
    pub fn span(&self, [x0, y0, x1, y1]: [u32; 4]) -> [u32; 4] {
        [
            (x0 / TILE).min(self.cols),
            (y0 / TILE).min(self.rows),
            x1.div_ceil(TILE).min(self.cols),
            y1.div_ceil(TILE).min(self.rows),
        ]
    }

    /// Marks every tile the pixels from `(x0, y0)` up to `(x1, y1)` fall in.
    pub fn mark(&mut self, pixels: [u32; 4]) {
        if pixels[0] >= pixels[2] || pixels[1] >= pixels[3] {
            return;
        }
        let [tx0, ty0, tx1, ty1] = self.span(pixels);
        for ty in ty0..ty1 {
            let row = (ty * self.cols) as usize;
            self.on[row + tx0 as usize..row + tx1.max(tx0) as usize].fill(true);
        }
    }

    /// Marks what `other` marks too.
    pub fn join(&mut self, other: &Self) {
        for (a, b) in self.on.iter_mut().zip(&other.on) {
            *a |= *b;
        }
    }

    /// Leaves only the marks `other` has too.
    pub fn keep(&mut self, other: &Self) {
        for (a, b) in self.on.iter_mut().zip(&other.on) {
            *a &= *b;
        }
    }

    /// The marked tiles, as column and row.
    pub fn marked(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let cols = self.cols.max(1) as usize;
        self.on
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(move |(i, _)| ((i % cols) as u32, (i / cols) as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_marked_by_the_pixels_that_fall_in_them() {
        let mut t = Tiles::new(100, 40);
        assert!(!t.any());
        t.mark([31, 0, 33, 1]);
        assert_eq!(t.marked().collect::<Vec<_>>(), vec![(0, 0), (1, 0)]);
        let mut u = Tiles::new(100, 40);
        u.mark([99, 39, 100, 40]);
        u.mark([5, 5, 5, 9]);
        assert_eq!(
            u.marked().collect::<Vec<_>>(),
            vec![(3, 1)],
            "nothing in nothing"
        );
        t.join(&u);
        assert_eq!(t.count(), 3);
        assert!(t.get(3, 1) && !t.get(2, 1) && !t.get(9, 0));
        t.clear();
        assert!(!t.any());
        t.fill();
        assert_eq!(t.count(), 8);
    }
}
