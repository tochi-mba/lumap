//! The reveal that plays after a scan, as the windows show it. Its frames are drawn by
//! [`lumap_session::scan::reveal`]; the projector windows lay them over the show, and the scan
//! sheet and the wall simulator show the very same ones. The outlines and the glowing edges of
//! the scan sheet's own results are drawn here too.

use eframe::egui::{self, Color32, Pos2, Rect};
pub use lumap_session::scan::reveal::{Picture, Reveal};
use lumap_vision::{Gray, Rgba};

/// The first `share` (0 to 1) of a closed outline, walked from its first point: the points to
/// draw as an open line. Empty for no share or no outline.
pub fn drawn(points: &[Pos2], share: f32) -> Vec<Pos2> {
    if points.len() < 2 || share <= 0.0 {
        return Vec::new();
    }
    let sides: Vec<(Pos2, Pos2)> = (0..points.len())
        .map(|i| (points[i], points[(i + 1) % points.len()]))
        .collect();
    let total: f32 = sides.iter().map(|(a, b)| a.distance(*b)).sum();
    let mut left = total * share.min(1.0);
    let mut out = vec![points[0]];
    for (a, b) in sides {
        let side = a.distance(b);
        if side <= left {
            out.push(b);
            left -= side;
        } else {
            if side > 0.0 {
                out.push(a + (b - a) * (left / side));
            }
            break;
        }
    }
    out
}

/// The room's edges as a soft white picture at most `across` wide, for tinting: each pixel as
/// opaque as the strongest edge under it.
pub fn glow(edges: &Gray, across: u32) -> Rgba {
    let step = edges.width.div_ceil(across.max(1)).max(1);
    let (w, h) = (edges.width.div_ceil(step), edges.height.div_ceil(step));
    Rgba::from_fn(w, h, |x, y| {
        let strongest = (0..step)
            .flat_map(|dy| (0..step).map(move |dx| (dx, dy)))
            .map(|(dx, dy)| edges.at(i64::from(x * step + dx), i64::from(y * step + dy)))
            .max()
            .unwrap_or(0);
        [255, 255, 255, strongest]
    })
}

/// Normalised projector coordinates `[0..=1, 0..=1]` if `loc` sits inside `projector`'s beam.
#[must_use]
pub fn controller_on_projector(
    loc: &lumap_core::game::ControllerLocation,
    projector: &str,
) -> Option<[f32; 2]> {
    if loc.projector.as_deref() != Some(projector) {
        return None;
    }
    let [px, py] = loc.projector_pos?;
    Some([(px as f32).clamp(0.0, 1.0), (py as f32).clamp(0.0, 1.0)])
}

/// Lays `picture` over `rect`. `cache` holds its texture and which moment that is of; `name`
/// tells one window's texture from another's.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    name: &str,
    picture: &Picture,
    cache: &mut Option<(f32, egui::TextureHandle)>,
) {
    let size = [picture.frame.width as usize, picture.frame.height as usize];
    if size.contains(&0) {
        return;
    }
    let fresh = matches!(cache, Some((t, _)) if t.to_bits() == picture.t.to_bits());
    if !fresh {
        let image = egui::ColorImage::from_rgba_premultiplied(size, &picture.frame.data);
        let options = egui::TextureOptions::LINEAR;
        match cache {
            Some((t, texture)) => {
                texture.set(image, options);
                *t = picture.t;
            }
            None => {
                let name = format!("scan-reveal:{name}");
                *cache = Some((picture.t, painter.ctx().load_texture(name, image, options)));
            }
        }
    }
    if let Some((_, texture)) = cache {
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(texture.id(), rect, uv, Color32::WHITE);
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_is_drawn_as_far_as_its_share() {
        let square = [
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 0.0),
            Pos2::new(10.0, 10.0),
            Pos2::new(0.0, 10.0),
        ];
        assert!(drawn(&square, 0.0).is_empty());
        assert!(drawn(&square[..1], 0.5).is_empty());
        // An eighth: half of the first side.
        assert_eq!(drawn(&square, 0.125), vec![square[0], Pos2::new(5.0, 0.0)]);
        // Half: two sides.
        assert_eq!(drawn(&square, 0.5)[..3], square[..3]);
        // All of it, and more than all of it, closes back on the first point.
        for share in [1.0, 4.0] {
            let all = drawn(&square, share);
            assert_eq!(all.len(), 5);
            assert_eq!(all[4], square[0]);
        }
        // Points on top of each other draw nothing odd.
        let dot = [Pos2::new(3.0, 3.0), Pos2::new(3.0, 3.0)];
        assert_eq!(drawn(&dot, 0.5).len(), 3);
    }

    #[test]
    fn a_lamp_is_on_the_picture_of_the_projector_it_was_located_in() {
        let mapped = lumap_core::game::ControllerLocation {
            camera_pos: [0.2, 0.5],
            projector: Some("main".into()),
            projector_pos: Some([0.72, 0.44]),
            stage_pos: [0.72, 0.44],
            surface_id: None,
            confidence: 0.9,
            by_hand: false,
        };
        assert_eq!(controller_on_projector(&mapped, "main"), Some([0.72, 0.44]));
        assert_eq!(controller_on_projector(&mapped, "other"), None);
        let cam_only = lumap_core::game::ControllerLocation {
            projector: None,
            projector_pos: None,
            ..mapped
        };
        assert_eq!(controller_on_projector(&cam_only, "main"), None);
    }

    #[test]
    fn a_frame_is_uploaded_once_and_the_next_one_reuses_its_texture() {
        let ctx = egui::Context::default();
        let mut cache = None;
        let mut picture = Picture {
            t: 1.0,
            frame: Rgba::from_fn(8, 4, |_, _| [10, 20, 30, 255]),
        };
        let painter = ctx.debug_painter();
        paint(
            &painter,
            Rect::EVERYTHING,
            "a",
            &Picture::default(),
            &mut cache,
        );
        assert!(cache.is_none(), "an empty frame is nothing to show");
        paint(&painter, Rect::EVERYTHING, "a", &picture, &mut cache);
        let first = cache.as_ref().unwrap().1.id();
        picture.t = 2.0;
        paint(&painter, Rect::EVERYTHING, "a", &picture, &mut cache);
        let (t, texture) = cache.as_ref().unwrap();
        assert_eq!((*t, texture.id()), (2.0, first));
    }
}
