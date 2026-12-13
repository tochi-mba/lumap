//! Pure pixel liveness checks: detecting blank frames, loading spinners/signs, and dead camera feeds.

/// Side of the cells the picture is judged in, in pixels.
const CELL: u32 = 16;
/// Step between the pixels sampled inside a cell.
const STEP: u32 = 4;
/// A cell whose samples differ by no more than this is flat.
const FLAT: u8 = 3;
/// A flat cell no brighter than this is dead: nothing of the room shows in it.
const DARK: u8 = 24;

/// Liveliness below which a picture is blank: a placeholder, a covered lens, or a camera that
/// sees nothing lit. A loading spinner or a paused-camera icon lights well under this share.
pub const BLANK: f64 = 0.03;

/// The share of an RGBA picture that shows something: cells that are neither flat nor dark.
/// Around 0 for a placeholder screen or a covered lens; a lit wall counts wherever it is lit,
/// even where the camera clips it to plain white.
pub fn liveliness(width: u32, height: u32, rgba: &[u8]) -> f64 {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return 0.0;
    }
    let luma = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        ((u32::from(rgba[i]) * 54 + u32::from(rgba[i + 1]) * 183 + u32::from(rgba[i + 2]) * 19)
            >> 8) as u8
    };
    let (mut cells, mut alive) = (0u32, 0u32);
    for cy in (0..height).step_by(CELL as usize) {
        for cx in (0..width).step_by(CELL as usize) {
            let (mut lo, mut hi) = (u8::MAX, u8::MIN);
            for y in (cy..(cy + CELL).min(height)).step_by(STEP as usize) {
                for x in (cx..(cx + CELL).min(width)).step_by(STEP as usize) {
                    let l = luma(x as usize, y as usize);
                    lo = lo.min(l);
                    hi = hi.max(l);
                }
            }
            cells += 1;
            if hi > DARK || hi - lo > FLAT {
                alive += 1;
            }
        }
    }
    f64::from(alive) / f64::from(cells.max(1))
}

/// True when the picture is a placeholder or shows nothing lit.
pub fn is_blank(width: u32, height: u32, rgba: &[u8]) -> bool {
    liveliness(width, height, rgba) < BLANK
}

/// True when no camera is behind the picture: it is black through and through, or black but for
/// a small drawing with hard edges (a loading spinner, the crossed-out phone of a paused
/// camera). A phone streamed as a webcam sends these once its camera has stopped (too hot,
/// taken by another app, put away), and can go on sending them until the stream is opened
/// afresh. A dark room is not this: a sensor grains its picture, and whatever is lit glows
/// into the dark around it.
pub fn is_dead(width: u32, height: u32, rgba: &[u8]) -> bool {
    drawing(width, height, rgba).is_some()
}

/// True when the picture is a sign and not a room: black through and through but for a drawing
/// that is plainly there (a loading spinner, a padlock, a crossed-out phone).
pub fn is_sign(width: u32, height: u32, rgba: &[u8]) -> bool {
    drawing(width, height, rgba).is_some_and(|(lit, samples)| lit > samples / 500)
}

/// For a dead picture (see [`is_dead`]): how many of its samples are lit, and how many samples
/// there are. `None` for a picture with a room in it.
fn drawing(width: u32, height: u32, rgba: &[u8]) -> Option<(usize, usize)> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return Some((0, 0));
    }
    let samples = h.div_ceil(STEP as usize) * w.div_ceil(STEP as usize);
    let (drawn_most, dim_most) = (samples as f64 * BLANK, samples / 500);
    let (mut drawn, mut dim) = (0usize, 0usize);
    for y in (0..h).step_by(STEP as usize) {
        for x in (0..w).step_by(STEP as usize) {
            let i = (y * w + x) * 4;
            let v = rgba[i].max(rgba[i + 1]).max(rgba[i + 2]);
            if v > 1 {
                drawn += 1;
                dim += usize::from(v <= DARK);
                if drawn as f64 > drawn_most || dim > dim_most {
                    return None;
                }
            }
        }
    }
    Some((drawn - dim, samples))
}
