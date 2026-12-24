//! What JPEG does to a photo: it writes each square of 8 by 8 pixels as waves and rounds how
//! strong each wave is, the fine ones most. Only the rounding is done here, never the file: it
//! is what changes the picture. The tables are the standard's own examples, scaled by the
//! quality number as libjpeg does.

use crate::Rgba;
use std::f64::consts::FRAC_1_SQRT_2;

type Block = [[f32; 8]; 8];

/// The cosine of 0 to 8 sixteenths of a half turn: written out, because `cos` differs in its
/// last digit between systems.
const WAVE: [f64; 9] = [
    1.0,
    0.980_785_280_403_230_4,
    0.923_879_532_511_286_7,
    0.831_469_612_302_545_2,
    FRAC_1_SQRT_2,
    0.555_570_233_019_602_2,
    0.382_683_432_365_089_8,
    0.195_090_322_016_128_27,
    0.0,
];

/// How coarsely each wave of the brightness is rounded at quality 50.
const LUMA: [[u32; 8]; 8] = [
    [16, 11, 10, 16, 24, 40, 51, 61],
    [12, 12, 14, 19, 26, 58, 60, 55],
    [14, 13, 16, 24, 40, 57, 69, 56],
    [14, 17, 22, 29, 51, 87, 80, 62],
    [18, 22, 37, 56, 68, 109, 103, 77],
    [24, 35, 55, 64, 81, 104, 113, 92],
    [49, 64, 78, 87, 103, 121, 120, 101],
    [72, 92, 95, 98, 112, 100, 103, 99],
];

/// The same for the two colour planes.
const CHROMA: [[u32; 8]; 8] = [
    [17, 18, 24, 47, 99, 99, 99, 99],
    [18, 21, 26, 66, 99, 99, 99, 99],
    [24, 26, 56, 99, 99, 99, 99, 99],
    [47, 66, 99, 99, 99, 99, 99, 99],
    [99; 8],
    [99; 8],
    [99; 8],
    [99; 8],
];

/// The waves, and how coarsely each is rounded.
struct Press {
    waves: Block,
    turned: Block,
    steps: Block,
}

impl Press {
    fn new(table: &[[u32; 8]; 8], quality: u32) -> Self {
        let quality = quality.clamp(1, 100);
        let scale = if quality < 50 {
            5000 / quality
        } else {
            200 - 2 * quality
        };
        let (mut waves, mut turned) = ([[0.0; 8]; 8], [[0.0; 8]; 8]);
        for i in 0..64 {
            let (k, n) = (i / 8, i % 8);
            // The angle in sixteenths of a half turn, folded into the first quarter.
            let turn = (2 * n + 1) * k % 32;
            let half = if turn > 16 { 32 - turn } else { turn };
            let wave = if half > 8 {
                -WAVE[16 - half]
            } else {
                WAVE[half]
            };
            let size = if k == 0 { 0.5 * FRAC_1_SQRT_2 } else { 0.5 };
            waves[k][n] = (size * wave) as f32;
            turned[n][k] = waves[k][n];
        }
        Self {
            waves,
            turned,
            steps: table.map(|row| row.map(|v| ((v * scale + 50) / 100).clamp(1, 255) as f32)),
        }
    }

    fn block(&self, block: &Block) -> Block {
        let mut strong = times(&times(&self.waves, block), &self.turned);
        for (row, steps) in strong.iter_mut().zip(&self.steps) {
            for (v, step) in row.iter_mut().zip(steps) {
                let count = *v / step;
                *v = (count + if count < 0.0 { -0.5 } else { 0.5 }) as i32 as f32 * step;
            }
        }
        times(&times(&self.turned, &strong), &self.waves)
    }

    /// Presses a plane of levels, `width` across. Squares that hang over its end repeat its
    /// last pixels, as an encoder does.
    fn plane(&self, levels: &mut [f32], width: usize) {
        let height = levels.len() / width.max(1);
        for top in (0..height).step_by(8) {
            for left in (0..width).step_by(8) {
                let mut block = [[0.0; 8]; 8];
                for (y, row) in block.iter_mut().enumerate() {
                    let from = (top + y).min(height - 1) * width;
                    for (x, v) in row.iter_mut().enumerate() {
                        *v = levels[from + (left + x).min(width - 1)] - 128.0;
                    }
                }
                let pressed = self.block(&block);
                for (y, row) in pressed.iter().enumerate().take(height - top) {
                    let from = (top + y) * width + left;
                    let end = (from + 8).min((top + y + 1) * width);
                    for (v, new) in levels[from..end].iter_mut().zip(row) {
                        *v = new + 128.0;
                    }
                }
            }
        }
    }
}

/// The product of two squares of numbers.
fn times(a: &Block, b: &Block) -> Block {
    let mut out = [[0.0; 8]; 8];
    for (row, from) in out.iter_mut().zip(a) {
        for (by, line) in from.iter().zip(b) {
            for (v, w) in row.iter_mut().zip(line) {
                *v += by * w;
            }
        }
    }
    out
}

fn level(v: f32) -> u8 {
    (v + 0.5).clamp(0.0, 255.0) as u8
}

/// Presses a grey picture `width` pixels across at `quality` (1 to 100).
pub(super) fn grey(levels: &mut [u8], width: usize, quality: u32) {
    let mut plane: Vec<f32> = levels.iter().map(|&v| f32::from(v)).collect();
    Press::new(&LUMA, quality).plane(&mut plane, width);
    for (v, new) in levels.iter_mut().zip(plane) {
        *v = level(new);
    }
}

/// Presses a colour picture: its brightness, and its colours at half the size, as phones and
/// webcams do.
pub(super) fn color(image: &mut Rgba, quality: u32) {
    let (w, h) = (image.width as usize, image.height as usize);
    if w == 0 || h == 0 {
        return;
    }
    let mut planes = [(); 3].map(|()| Vec::with_capacity(w * h));
    for px in image.data.chunks_exact(4) {
        let [r, g, b] = [px[0], px[1], px[2]].map(f32::from);
        planes[0].push(0.299 * r + 0.587 * g + 0.114 * b);
        planes[1].push(128.0 - 0.168_736 * r - 0.331_264 * g + 0.5 * b);
        planes[2].push(128.0 + 0.5 * r - 0.418_688 * g - 0.081_312 * b);
    }
    let [mut bright, blue, red] = planes;
    Press::new(&LUMA, quality).plane(&mut bright, w);
    let press = Press::new(&CHROMA, quality);
    let half = w.div_ceil(2);
    let [blue, red] = [blue, red].map(|full: Vec<f32>| {
        let mut small: Vec<f32> = (0..half * h.div_ceil(2))
            .map(|i| {
                let (x, y) = (2 * (i % half), 2 * (i / half));
                let (right, below) = ((x + 1).min(w - 1), (y + 1).min(h - 1) * w);
                (full[y * w + x] + full[y * w + right] + full[below + x] + full[below + right])
                    / 4.0
            })
            .collect();
        press.plane(&mut small, half);
        small
    });
    for (i, px) in image.data.chunks_exact_mut(4).enumerate() {
        let at = i / w / 2 * half + i % w / 2;
        let (y, cb, cr) = (bright[i], blue[at] - 128.0, red[at] - 128.0);
        px[0] = level(y + 1.402 * cr);
        px[1] = level(y - 0.344_136 * cb - 0.714_136 * cr);
        px[2] = level(y + 1.772 * cb);
    }
}
