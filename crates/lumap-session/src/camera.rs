//! Headless camera hub re-exported from [`lumap_sources::camera_hub`] along with upright
//! orientation calibration and `lumap-vision` RGBA/median helpers.

pub use lumap_sources::camera_hub::*;

pub mod keep;
pub mod upright;

use lumap_sources::Frame;
use std::sync::Arc;

/// Converts a camera frame into the vision crate's RGBA buffer (one copy of the bytes).
pub fn to_rgba(frame: &Frame) -> lumap_vision::Rgba {
    lumap_vision::Rgba {
        width: frame.width,
        height: frame.height,
        data: frame.rgba.clone(),
    }
}

/// Converts a vision RGBA buffer into a frame.
pub fn to_frame(image: lumap_vision::Rgba) -> Frame {
    Frame {
        width: image.width,
        height: image.height,
        rgba: image.data,
    }
}

/// The per-pixel median of a few frames: steadier than any one webcam frame.
pub fn median(frames: &[Arc<Frame>]) -> Option<lumap_vision::Rgba> {
    let first = frames.first()?;
    let (w, h) = (first.width, first.height);
    if frames.iter().any(|f| f.width != w || f.height != h) {
        return Some(to_rgba(first));
    }
    let n = frames.len();
    let mut out = vec![0u8; first.rgba.len()];
    let mut values = Vec::with_capacity(n);
    for (i, o) in out.iter_mut().enumerate() {
        values.clear();
        values.extend(frames.iter().map(|f| f.rgba[i]));
        values.sort_unstable();
        *o = values[n / 2];
    }
    Some(lumap_vision::Rgba {
        width: w,
        height: h,
        data: out,
    })
}

/// The per-pixel median of a few frames together with its per-pixel luma noise map encoded via
/// [`lumap_vision::graycode::encode_frame_noise`]. Byte-identical repeated frames (from a codec
/// stall) are counted once so three equal frames never claim zero noise; the noise floor is
/// always at least `0.5` levels.
pub fn median_with_noise(
    frames: &[Arc<Frame>],
) -> Option<(lumap_vision::Rgba, lumap_vision::Gray)> {
    let first = frames.first()?;
    let (w, h) = (first.width, first.height);
    if frames.iter().any(|f| f.width != w || f.height != h) {
        let floor = lumap_vision::graycode::encode_frame_noise(0.5);
        return Some((
            to_rgba(first),
            lumap_vision::Gray::from_fn(w, h, |_, _| floor),
        ));
    }
    let rgba = median(frames)?;
    let mut distinct: Vec<&Arc<Frame>> = Vec::with_capacity(frames.len());
    for f in frames {
        if distinct.last().is_none_or(|prev| prev.rgba != f.rgba) {
            distinct.push(f);
        }
    }
    let n = distinct.len();
    let mut noise = lumap_vision::Gray::new(w, h);
    let mut vals = Vec::with_capacity(n);
    let mut devs = Vec::with_capacity(n);
    let luma = |px: &[u8]| -> f32 {
        f32::from((u16::from(px[0]) * 54 + u16::from(px[1]) * 183 + u16::from(px[2]) * 19) >> 8)
    };
    let sqrt_n = (n.max(1) as f32).sqrt();
    for p in 0..(w as usize * h as usize) {
        let sigma = if n < 2 {
            0.5
        } else {
            vals.clear();
            vals.extend(distinct.iter().map(|f| luma(&f.rgba[p * 4..p * 4 + 3])));
            vals.sort_by(f32::total_cmp);
            let med = vals[n / 2];
            devs.clear();
            devs.extend(vals.iter().map(|&v| (v - med).abs()));
            devs.sort_by(f32::total_cmp);
            (1.4826 * devs[n / 2] / sqrt_n).max(0.5)
        };
        noise.data[p] = lumap_vision::graycode::encode_frame_noise(sigma);
    }
    Some((rgba, noise))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_median_of_frames_drops_a_flash() {
        let f = |v: u8| Arc::new(Frame::solid(2, 1, [v, v, v, 255]));
        let m = median(&[f(10), f(250), f(12)]).unwrap();
        assert_eq!(&m.data[..4], &[12, 12, 12, 255]);
        assert!(median(&[]).is_none());
        let odd = median(&[f(1), Arc::new(Frame::solid(1, 1, [9, 9, 9, 255]))]).unwrap();
        assert_eq!(
            odd.width, 2,
            "mismatched sizes fall back to the first frame"
        );
        let back = to_frame(to_rgba(&f(7)));
        assert_eq!(back.width, 2);
    }

    #[test]
    fn median_with_noise_keeps_floor_on_equal_frames_and_measures_spread() {
        let f = |v: u8| Arc::new(Frame::solid(2, 1, [v, v, v, 255]));
        // Three byte-identical frames must NOT claim zero noise (floor >= 0.5 -> code >= 4).
        let (_, eq_noise) = median_with_noise(&[f(100), f(100), f(100)]).unwrap();
        let floor = lumap_vision::graycode::encode_frame_noise(0.5);
        assert!(eq_noise.data.iter().all(|&q| q >= floor && q > 0));
        // Distinct noisy frames produce strictly larger noise than the floor.
        let (_, noisy) = median_with_noise(&[f(80), f(100), f(120)]).unwrap();
        assert!(noisy.data[0] > floor, "got {}", noisy.data[0]);
    }
}
