//! Warp photographs between camera and projector views.
use crate::{
    correspondence::{Correspondence, ProjectorMap},
    Rgba,
};
/// Camera photograph resampled in projector pixels. The map's points have their pixel's middle
/// at `+0.5`, so the pixel a point lies in is found by leaving the fraction off: rounding
/// would take the next one right and down, and shift the whole photo.
pub fn projector_eye(map: &ProjectorMap, photo: &Rgba) -> Rgba {
    Rgba::from_fn(map.proj_w, map.proj_h, |x, y| {
        map.get(x, y).map_or([0; 4], |p| {
            let cx =
                p.x.floor()
                    .clamp(0.0, f64::from(photo.width.saturating_sub(1))) as u32;
            let cy =
                p.y.floor()
                    .clamp(0.0, f64::from(photo.height.saturating_sub(1))) as u32;
            photo.get(cx, cy)
        })
    })
}
/// Projector image resampled in camera pixels, the gaps in the camera's readings filled
/// ([`crate::gaps`]) so they do not come out black.
pub fn camera_eye(corr: &Correspondence, image: &Rgba) -> Rgba {
    let gaps = crate::gaps::fill(corr);
    Rgba::from_fn(corr.cam_w, corr.cam_h, |x, y| {
        corr.get(x, y)
            .or_else(|| gaps.get(x, y))
            .map_or([0; 4], |p| {
                image.get(
                    p.x.floor()
                        .clamp(0.0, f64::from(image.width.saturating_sub(1)))
                        as u32,
                    p.y.floor()
                        .clamp(0.0, f64::from(image.height.saturating_sub(1)))
                        as u32,
                )
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_lies_where_the_camera_saw_it() {
        let photo = Rgba::from_fn(16, 12, |x, y| [x as u8, y as u8, 0, 255]);
        // Every camera pixel sees the projector pixel of the same number, right in its middle.
        let corr = Correspondence {
            cam_w: 16,
            cam_h: 12,
            proj_w: 16,
            proj_h: 12,
            proj: (0..12 * 16)
                .map(|i| [(i % 16) as f32 + 0.5, (i / 16) as f32 + 0.5])
                .collect(),
            confidence: vec![255; 12 * 16],
            band: Vec::new(),
        };
        let map = corr.invert();
        let eye = projector_eye(&map, &photo);
        for y in 0..12 {
            for x in 0..16 {
                assert_eq!(eye.get(x, y), [x as u8, y as u8, 0, 255], "at {x} {y}");
            }
        }
    }
}
