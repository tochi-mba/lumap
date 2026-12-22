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
}
