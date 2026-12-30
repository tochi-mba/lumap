//! CPU reference renderer.
//!
//! Everything is computed in `f64` per pixel with no shortcuts: perspective-correct texture
//! lookup, bilinear sampling, straight-alpha compositing with the four blend modes, then the
//! same post pass as the GPU. A picture shown whole on a surface of another shape
//! ([`SurfaceDraw::edge`]) is multiplied by how much picture there is at each point, and
//! what is left is a bar: black and as see-through as the picture's nearest edge, or
//! nothing on a surface that is mixed into others. An output that mixes in linear light
//! ([`ColorAdjust::linear_light`](lumap_core::project::ColorAdjust::linear_light)) has every
//! source colour decoded to light before it is blended, is added up without a ceiling, and is
//! encoded again after the sharpening, so the colour controls mean the same either way. It is the oracle: if the GPU disagrees with it, the GPU is wrong.

use crate::scene::{Scene, SurfaceDraw};
use crate::source_fit::{fit_source, MAX_SOURCE_SIDE};
use image::RgbaImage;
use lumap_core::geom::Vec2;
use lumap_core::project::BlendMode;

/// Renders a scene at its own output size.
pub fn render(scene: &Scene) -> RgbaImage {
    render_at(scene, scene.width, scene.height)
}

/// Renders a scene at an arbitrary size (previews, goldens).
pub fn render_at(scene: &Scene, width: u32, height: u32) -> RgbaImage {
    let (w, h) = (width.max(1), height.max(1));
    let mut buf = vec![[0.0f64; 3]; (w * h) as usize];
    let linear = scene.post.color.linear_light;
    for draw in &scene.draws {
        draw_surface(draw, &mut buf, w, h, linear);
    }
    let amount = scene.post.sharpen();
    if amount > 0.0 {
        buf = sharpen(&buf, w, h, amount);
    }
    if linear {
        for px in &mut buf {
            *px = px.map(from_light);
        }
    }
    let mut out = RgbaImage::new(w, h);
    for (i, px) in out.pixels_mut().enumerate() {
        let x = (i as u32 % w, i as u32 / w);
        let nx = (f64::from(x.0) + 0.5) / f64::from(w);
        let ny = (f64::from(x.1) + 0.5) / f64::from(h);
        let c = scene.finish(buf[i], nx, ny);
        *px = image::Rgba([to_u8(c[0]), to_u8(c[1]), to_u8(c[2]), 255]);
    }
    out
}

/// The unsharp mask both renderers apply before the colour adjustments: each pixel moves away
/// from the mean of its four neighbours (edges repeat) by `amount`, clamped to `0..=1`.
pub fn sharpen(buf: &[[f64; 3]], w: u32, h: u32, amount: f64) -> Vec<[f64; 3]> {
    let at = |x: i64, y: i64| {
        let x = x.clamp(0, i64::from(w) - 1) as usize;
        let y = y.clamp(0, i64::from(h) - 1) as usize;
        buf[y * w as usize + x]
    };
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (i64::from(x), i64::from(y))))
        .map(|(x, y)| {
            let c = at(x, y);
            let (l, r, u, d) = (at(x - 1, y), at(x + 1, y), at(x, y - 1), at(x, y + 1));
            let mut out = [0.0; 3];
            for k in 0..3 {
                let mean = (l[k] + r[k] + u[k] + d[k]) / 4.0;
                out[k] = (c[k] + amount * (c[k] - mean)).clamp(0.0, 1.0);
            }
            out
        })
        .collect()
}

fn to_u8(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The light of an sRGB-encoded channel, both `0..=1`.
#[must_use]
pub fn to_light(v: f64) -> f64 {
    lumap_core::color::srgb_to_linear(v)
}

/// An amount of light as an sRGB-encoded channel, held to `0..=1`.
#[must_use]
pub fn from_light(v: f64) -> f64 {
    lumap_core::color::linear_to_srgb(v)
}

/// Composites one premultiplied source colour onto a destination.
pub fn blend_pixel(mode: BlendMode, dst: [f64; 3], src_premul: [f64; 3], alpha: f64) -> [f64; 3] {
    blend_light(mode, dst, src_premul, alpha).map(|v| v.clamp(0.0, 1.0))
}

/// [`blend_pixel`] with no ceiling, as a composite of light adds up.
fn blend_light(mode: BlendMode, dst: [f64; 3], src_premul: [f64; 3], alpha: f64) -> [f64; 3] {
    let mut out = [0.0; 3];
    for c in 0..3 {
        let (d, s) = (dst[c], src_premul[c]);
        out[c] = match mode {
            BlendMode::Normal => s + d * (1.0 - alpha),
            BlendMode::Add => s + d,
            BlendMode::Multiply => d * (1.0 - alpha) + d * s,
            BlendMode::Screen => s + d * (1.0 - s),
        };
    }
    out
}

/// Pictures larger than 1080p (`> 1920` on the long side, such as phone photos up to 4096 px)
/// get full mipmaps so large photos do not shimmer when minified onto a small surface, while
/// HD frames and calibration patterns keep their crisp 1:1 texels.
pub(crate) const MIPMAP_MIN_SIDE: u32 = 1920;

struct TriTex {
    t: [[f64; 3]; 3],
    d_dx: [f64; 2],
    d_dy: [f64; 2],
}

struct MipPyramid {
    levels: Vec<(u32, u32, Vec<[f64; 4]>)>,
}

impl MipPyramid {
    fn from_frame(frame: &lumap_sources::Frame) -> Self {
        let (w, h) = (frame.width.max(1), frame.height.max(1));
        let mut base = Vec::with_capacity((w as usize) * (h as usize));
        for y in 0..h {
            for x in 0..w {
                let p = frame.pixel(i64::from(x), i64::from(y));
                base.push([
                    f64::from(p[0]) / 255.0,
                    f64::from(p[1]) / 255.0,
                    f64::from(p[2]) / 255.0,
                    f64::from(p[3]) / 255.0,
                ]);
            }
        }
        let count = 32 - w.max(h).leading_zeros();
        let mut levels = Vec::with_capacity(count as usize);
        levels.push((w, h, base));
        for _ in 1..count {
            let (pw, ph, prev) = &levels[levels.len() - 1];
            let (pw, ph) = (*pw, *ph);
            let (nw, nh) = ((pw / 2).max(1), (ph / 2).max(1));
            let mut next = Vec::with_capacity((nw as usize) * (nh as usize));
            for y in 0..nh {
                for x in 0..nw {
                    let mut sum = [0.0; 4];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (2 * x + dx).min(pw - 1);
                        let sy = (2 * y + dy).min(ph - 1);
                        let p = prev[(sy * pw + sx) as usize];
                        for k in 0..4 {
                            sum[k] += p[k] * 0.25;
                        }
                    }
                    next.push(sum);
                }
            }
            levels.push((nw, nh, next));
        }
        Self { levels }
    }

    fn bilinear(&self, level: usize, u: f64, v: f64) -> [f64; 4] {
        let (w, h, px) = &self.levels[level.min(self.levels.len() - 1)];
        let at = |x: i64, y: i64| {
            let x = x.clamp(0, i64::from(*w) - 1) as usize;
            let y = y.clamp(0, i64::from(*h) - 1) as usize;
            px[y * *w as usize + x]
        };
        let fx = u.clamp(0.0, 1.0) * f64::from(*w) - 0.5;
        let fy = v.clamp(0.0, 1.0) * f64::from(*h) - 0.5;
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (p00, p10) = (at(x0, y0), at(x0 + 1, y0));
        let (p01, p11) = (at(x0, y0 + 1), at(x0 + 1, y0 + 1));
        std::array::from_fn(|k| {
            let top = p00[k] * (1.0 - tx) + p10[k] * tx;
            let bottom = p01[k] * (1.0 - tx) + p11[k] * tx;
            top * (1.0 - ty) + bottom * ty
        })
    }

    fn sample(&self, u: f64, v: f64, lod: f64) -> [f64; 4] {
        let lod = lod.clamp(0.0, (self.levels.len() - 1) as f64);
        let lo = lod.floor();
        let t = lod - lo;
        let a = self.bilinear(lo as usize, u, v);
        if t <= 0.0 {
            return a;
        }
        let b = self.bilinear(lo as usize + 1, u, v);
        std::array::from_fn(|k| a[k] * (1.0 - t) + b[k] * t)
    }

    fn sample_tri(
        &self,
        draw: &SurfaceDraw,
        tex: &TriTex,
        interp: [f64; 3],
        src_uv: (f64, f64),
        read_uv: (f64, f64),
    ) -> [f64; 4] {
        let (tex_w, tex_h) = (f64::from(self.levels[0].0), f64::from(self.levels[0].1));
        let [uq, vq, q] = interp;
        let [t0, t1, t2] = tex.t;
        let step = |[dw0, dw1]: [f64; 2]| {
            let dw2 = -dw0 - dw1;
            let q1 = q + dw0 * t0[2] + dw1 * t1[2] + dw2 * t2[2];
            if q1.abs() < 1e-12 {
                return src_uv;
            }
            let u1 = (uq + dw0 * t0[0] + dw1 * t1[0] + dw2 * t2[0]) / q1;
            let v1 = (vq + dw0 * t0[1] + dw1 * t1[1] + dw2 * t2[1]) / q1;
            source_at(draw, u1, v1)
        };
        let (su_x, sv_x) = step(tex.d_dx);
        let (su_y, sv_y) = step(tex.d_dy);
        let dx = ((su_x - src_uv.0) * tex_w).hypot((sv_x - src_uv.1) * tex_h);
        let dy = ((su_y - src_uv.0) * tex_w).hypot((sv_y - src_uv.1) * tex_h);
        let rho = dx.max(dy);
        let lod = if rho > 1.0 { rho.log2() } else { 0.0 };
        self.sample(read_uv.0, read_uv.1, lod)
    }
}

fn draw_surface(draw: &SurfaceDraw, buf: &mut [[f64; 3]], w: u32, h: u32, linear: bool) {
    let m = &draw.mesh;
    if !crate::gpu_draw::drawable(m) {
        return;
    }
    // Shader-backed looks are drawn by the processor here so the oracle covers them at full size.
    let drawn_look = draw.look.map(|look| look.by_processor());
    let src_frame = drawn_look.as_ref().unwrap_or(&draw.frame);
    // A picture over the texture limit is drawn as the GPU holds it: halved until it fits.
    let fitted = fit_source(src_frame, MAX_SOURCE_SIDE);
    let frame = fitted.as_ref().unwrap_or(src_frame);
    let pyramid =
        (frame.width.max(frame.height) > MIPMAP_MIN_SIDE).then(|| MipPyramid::from_frame(frame));
    let to_px = |p: Vec2| Vec2::new(p.x * f64::from(w), p.y * f64::from(h));
    for tri in m.indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (p0, p1, p2) = (
            to_px(m.positions[i0]),
            to_px(m.positions[i1]),
            to_px(m.positions[i2]),
        );
        let (t0, t1, t2) = (m.texcoords[i0], m.texcoords[i1], m.texcoords[i2]);
        let area = (p1 - p0).cross(p2 - p0);
        if area.abs() < 1e-12 {
            continue;
        }
        let tri_tex = TriTex {
            t: [t0, t1, t2],
            d_dx: [(p1.y - p2.y) / area, (p2.y - p0.y) / area],
            d_dy: [(p2.x - p1.x) / area, (p0.x - p2.x) / area],
        };
        let min_x = p0.x.min(p1.x).min(p2.x).floor().max(0.0) as u32;
        let max_x = (p0.x.max(p1.x).max(p2.x).ceil() as i64).clamp(0, i64::from(w)) as u32;
        let min_y = p0.y.min(p1.y).min(p2.y).floor().max(0.0) as u32;
        let max_y = (p0.y.max(p1.y).max(p2.y).ceil() as i64).clamp(0, i64::from(h)) as u32;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let p = Vec2::new(f64::from(px) + 0.5, f64::from(py) + 0.5);
                // Evaluate all three edges directly from their endpoints rather than
                // `1.0 - w0 - w1`, so a shared edge agrees symmetrically on both triangles.
                let w0 = (p1 - p).cross(p2 - p) / area;
                let w1 = (p2 - p).cross(p0 - p) / area;
                let w2 = (p0 - p).cross(p1 - p) / area;
                if !covers(w0, p1, p2, area)
                    || !covers(w1, p2, p0, area)
                    || !covers(w2, p0, p1, area)
                {
                    continue;
                }
                let uq = w0 * t0[0] + w1 * t1[0] + w2 * t2[0];
                let vq = w0 * t0[1] + w1 * t1[1] + w2 * t2[1];
                let q = w0 * t0[2] + w1 * t1[2] + w2 * t2[2];
                if q.abs() < 1e-12 {
                    continue;
                }
                let (u, v) = ((uq / q).clamp(0.0, 1.0), (vq / q).clamp(0.0, 1.0));
                let mask = draw.mask.sample(u, v);
                let (su, sv) = source_at(draw, u, v);
                // How much picture is here, and where it is read: past its edge, at its edge.
                let (cover, (ru, rv)) = match &draw.edge {
                    Some(edge) => (
                        edge.cover(su, sv),
                        edge.nearest(su, sv, (frame.width, frame.height)),
                    ),
                    None => (1.0, (su, sv)),
                };
                let src = match &pyramid {
                    Some(pyr) => pyr.sample_tri(draw, &tri_tex, [uq, vq, q], (su, sv), (ru, rv)),
                    None => frame.sample_bilinear(ru, rv),
                };
                // The light is the picture's alone; a black bar covers as the picture's nearest
                // edge does, without giving any.
                let seen = src[3] * cover;
                let solid = if draw.bars_are_black() { src[3] } else { seen };
                let alpha = solid * draw.opacity * mask;
                if alpha <= 0.0 {
                    continue;
                }
                let lit = seen * draw.opacity * mask * draw.level;
                let src = [0, 1, 2].map(|k| src[k] * draw.tint[k]);
                let idx = (py * w + px) as usize;
                buf[idx] = if linear {
                    let premul = [0, 1, 2].map(|k| to_light(src[k]) * lit);
                    blend_light(draw.blend_mode, buf[idx], premul, alpha)
                } else {
                    let premul = [src[0] * lit, src[1] * lit, src[2] * lit];
                    blend_pixel(draw.blend_mode, buf[idx], premul, alpha)
                };
            }
        }
    }
}

/// Where in its source a point `(u, v)` of a surface comes from: through its source map, or
/// its crop.
fn source_at(draw: &SurfaceDraw, u: f64, v: f64) -> (f64, f64) {
    match draw.source_map {
        Some(m) => {
            let w = m[6] * u + m[7] * v + m[8];
            if w.abs() < 1e-12 {
                return (0.0, 0.0);
            }
            (
                (m[0] * u + m[1] * v + m[2]) / w,
                (m[3] * u + m[4] * v + m[5]) / w,
            )
        }
        None => (draw.crop.x + u * draw.crop.w, draw.crop.y + v * draw.crop.h),
    }
}

/// Top-left fill rule so that pixels on a shared edge are drawn exactly once.
fn covers(weight: f64, a: Vec2, b: Vec2, area: f64) -> bool {
    if weight > 0.0 {
        return true;
    }
    if weight < 0.0 {
        return false;
    }
    // Edge a→b, oriented so the triangle interior is on the consistent side.
    let e = if area > 0.0 { b - a } else { a - b };
    // In y-down space a "top" edge is horizontal going left; a "left" edge goes up.
    (e.y == 0.0 && e.x < 0.0) || e.y < 0.0
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn sharpening_keeps_flat_areas_and_steepens_edges() {
        let flat = vec![[0.4; 3]; 9];
        assert_eq!(sharpen(&flat, 3, 3, 1.0), flat);
        // A step from dark to light: the dark side dips, the light side lifts, within 0..1.
        let step: Vec<[f64; 3]> = (0..4).map(|x| [if x < 2 { 0.2 } else { 0.8 }; 3]).collect();
        let out = sharpen(&step, 4, 1, 1.0);
        assert!(out[1][0] < 0.2 && out[2][0] > 0.8, "{out:?}");
        assert_eq!(out[0][0], 0.2, "far from the edge nothing changes");
        let hard = sharpen(&step, 4, 1, 50.0);
        assert!(hard.iter().all(|c| (0.0..=1.0).contains(&c[0])));
    }
    use crate::scene::{MaskRaster, Post};
    use lumap_core::blend::EdgeBlend;
    use lumap_core::project::{ColorAdjust, Crop};
    use lumap_core::warp::{Quad, Warp};
    use lumap_sources::Frame;
    use std::sync::Arc;

    fn scene_with(draws: Vec<SurfaceDraw>) -> Scene {
        Scene {
            output_id: "o".into(),
            width: 16,
            height: 8,
            draws,
            post: Post {
                blend: EdgeBlend::none(),
                color: ColorAdjust::default(),
                master: 1.0,
                blackout: false,
            },
            beam: None,
            tile: None,
        }
    }

    fn draw(frame: Frame, quad: Quad, mode: BlendMode, opacity: f64) -> SurfaceDraw {
        SurfaceDraw {
            id: "s".into(),
            mesh: Arc::new(quad.tessellate(1).unwrap()),
            frame: Arc::new(frame),
            look: None,
            source_id: "f".into(),
            opacity,
            level: 1.0,
            tint: [1.0; 3],
            blend_mode: mode,
            crop: Crop::default(),
            source_map: None,
            edge: None,
            mask: Arc::new(MaskRaster::full(4)),
        }
    }

    #[test]
    fn sharpen_out_of_range_renders_as_the_gpu_holds_it() {
        // A soft edge, so neither 2 nor 5 pushes it to the ends of the range.
        let edge = Frame::from_fn(16, 8, |x, _| {
            let v = if x < 8 { 120 } else { 130 };
            [v, v, v, 255]
        });
        let at = |amount: f64| {
            let mut scene = scene_with(vec![draw(
                edge.clone(),
                Quad::full_frame(),
                BlendMode::Normal,
                1.0,
            )]);
            scene.post.color.sharpen = amount;
            render(&scene)
        };
        assert_ne!(at(2.0), at(0.0), "sharpening shows at this edge");
        let step: Vec<[f64; 3]> = (0..16)
            .map(|x| [f64::from(if x < 8 { 120u8 } else { 130 }) / 255.0; 3])
            .collect();
        assert_ne!(
            sharpen(&step, 16, 1, 5.0),
            sharpen(&step, 16, 1, 2.0),
            "unheld, 5 would differ from 2 at this edge"
        );
        assert_eq!(at(5.0), at(2.0), "more than 2 is drawn as 2");
        assert_eq!(at(-1.0), at(0.0), "less than 0 is none");
        assert_eq!(at(f64::NAN), at(0.0), "not a number is none");
    }

    #[test]
    fn empty_scene_is_black_and_sized() {
        let img = render(&scene_with(vec![]));
        assert_eq!(img.dimensions(), (16, 8));
        assert!(img.pixels().all(|p| p.0 == [0, 0, 0, 255]));
        assert_eq!(render_at(&scene_with(vec![]), 0, 0).dimensions(), (1, 1));
    }

    #[test]
    fn true_black_photo_stays_exact_zero_at_default_color() {
        let dark = Frame::from_fn(16, 8, |x, y| {
            if (6..10).contains(&x) && (2..6).contains(&y) {
                [12, 14, 18, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        for linear in [false, true] {
            let mut scene = scene_with(vec![draw(
                dark.clone(),
                Quad::full_frame(),
                BlendMode::Normal,
                1.0,
            )]);
            scene.post.color.linear_light = linear;
            let img = render(&scene);
            assert_eq!(img.get_pixel(0, 0).0, [0, 0, 0, 255], "linear={linear}");
            assert_eq!(img.get_pixel(15, 7).0, [0, 0, 0, 255], "linear={linear}");
            assert_eq!(img.get_pixel(8, 4).0, [12, 14, 18, 255], "linear={linear}");
        }
    }

    #[test]
    fn full_frame_quad_fills_every_pixel_once() {
        let d = draw(
            Frame::solid(2, 2, [100, 150, 200, 255]),
            Quad::full_frame(),
            BlendMode::Add,
            1.0,
        );
        let img = render(&scene_with(vec![d]));
        // With Add mode, a pixel drawn twice along the diagonal would be brighter.
        assert!(
            img.pixels().all(|p| p.0 == [100, 150, 200, 255]),
            "{:?}",
            img.get_pixel(8, 4)
        );
    }

    #[test]
    fn the_beam_dimming_turns_off_the_light_where_somebody_stands() {
        use crate::scene::BeamRaster;
        let white = || {
            draw(
                Frame::solid(1, 1, [255, 255, 255, 255]),
                Quad::full_frame(),
                BlendMode::Normal,
                1.0,
            )
        };
        // Somebody in the left quarter of the beam, a feathered edge beside them.
        let mut scene = scene_with(vec![white()]);
        let mask: Vec<u8> = (0..8 * 16)
            .map(|i| match i % 16 {
                0..=3 => 255,
                4 => 128,
                _ => 0,
            })
            .collect();
        scene.beam = Some(Arc::new(BeamRaster::new(16, 8, mask).unwrap()));
        let img = render(&scene);
        assert_eq!(img.get_pixel(2, 4).0, [0, 0, 0, 255]);
        assert_eq!(img.get_pixel(4, 4).0, [127, 127, 127, 255]);
        assert_eq!(img.get_pixel(10, 4).0, [255, 255, 255, 255]);
        // Any size of raster is read at its nearest pixel; a malformed one is refused.
        assert!(BeamRaster::new(4, 4, vec![0; 3]).is_none());
        assert!(BeamRaster::new(0, 4, Vec::new()).is_none());
        let half = BeamRaster::new(2, 1, vec![255, 0]).unwrap();
        assert!(half.pass(0.25, 0.5).abs() < 1e-12);
        assert!((half.pass(0.75, 0.5) - 1.0).abs() < 1e-12);
        assert!((half.pass(-1.0, 9.0)).abs() < 1e-12, "clamped to the edge");
        // No raster dims nothing.
        scene.beam = None;
        assert!(render(&scene).pixels().all(|p| p.0 == [255, 255, 255, 255]));
    }

    #[test]
    fn walk_area_caps_light_at_40_percent_and_joins_darker_with_beam_dimming() {
        use crate::scene::BeamRaster;
        let area = lumap_core::mask::WalkArea::new(
            "path",
            "Path to the sofa",
            "out",
            vec![
                Vec2::new(0.25, 0.25),
                Vec2::new(0.75, 0.25),
                Vec2::new(0.75, 0.75),
                Vec2::new(0.25, 0.75),
            ],
        );
        let walk = BeamRaster::from_walk_areas(16, 8, &[&area]).unwrap();
        assert!(walk.pass(0.5, 0.5) <= 0.40 + 1e-12);
        assert!((walk.pass(0.05, 0.05) - 1.0).abs() < 1e-12);
        let cam = BeamRaster::new(2, 1, vec![255, 0]).unwrap();
        let joined = cam.join_darker(&walk);
        assert!(joined.pass(0.25, 0.5).abs() < 1e-12, "camera dark wins");
        assert!(joined.pass(0.65, 0.5) <= 0.40 + 1e-12, "walk cap wins");
        assert!(
            (joined.pass(0.95, 0.5) - 1.0).abs() < 1e-12,
            "outside clear"
        );

        let white = draw(
            Frame::solid(1, 1, [255, 255, 255, 255]),
            Quad::full_frame(),
            BlendMode::Normal,
            1.0,
        );
        let mut scene = scene_with(vec![white]);
        scene.beam = Some(Arc::new(walk));
        let img = render(&scene);
        assert!(img.get_pixel(8, 4).0[0] <= 102);
        assert_eq!(img.get_pixel(1, 1).0[0], 255);
    }

    #[test]
    fn linear_light_adds_up_as_light_does() {
        for v in [0.0, 0.02, 0.2, 0.5, 1.0] {
            assert!((from_light(to_light(v)) - v).abs() < 1e-9, "{v}");
        }
        assert!((from_light(3.0) - 1.0).abs() < 1e-9);
        let flat = |v: u8, mode, opacity| {
            draw(
                Frame::solid(1, 1, [v, v, v, 255]),
                Quad::full_frame(),
                mode,
                opacity,
            )
        };
        let shown = |draws| {
            let mut scene = scene_with(draws);
            scene.post.color.linear_light = true;
            render(&scene).get_pixel(3, 3).0[0]
        };
        // One opaque layer is untouched; half of white is half its light, not half its code.
        assert_eq!(shown(vec![flat(90, BlendMode::Normal, 1.0)]), 90);
        assert_eq!(shown(vec![flat(255, BlendMode::Normal, 0.5)]), 188);
        // Two halves of the same picture are the picture: a crossfade does not dip.
        let half = |v| flat(v, BlendMode::Add, 0.5);
        assert_eq!(shown(vec![half(140), half(140)]), 140);
        // Added layers have no ceiling until the end: a half cover over two whites is white.
        let over = flat(0, BlendMode::Normal, 0.5);
        let white = || flat(255, BlendMode::Add, 1.0);
        assert_eq!(shown(vec![white(), white(), over]), 255);
    }

    #[test]
    fn half_quad_covers_left_half_only() {
        let q = Quad {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(0.5, 0.0),
                Vec2::new(0.5, 1.0),
                Vec2::new(0.0, 1.0),
            ],
        };
        let d = draw(
            Frame::solid(1, 1, [255, 255, 255, 255]),
            q,
            BlendMode::Normal,
            1.0,
        );
        let img = render(&scene_with(vec![d]));
        assert_eq!(img.get_pixel(7, 4).0, [255, 255, 255, 255]);
        assert_eq!(img.get_pixel(8, 4).0, [0, 0, 0, 255]);
    }

    #[test]
    fn a_mirrored_quad_draws_its_picture_back_to_front_on_every_pixel() {
        // Red on the left half of the picture, blue on the right.
        let halves = Frame::from_fn(16, 8, |x, _| {
            if x < 8 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        });
        let mirrored = Quad {
            corners: [
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 0.0),
                Vec2::new(0.0, 1.0),
                Vec2::new(1.0, 1.0),
            ],
        };
        let d = draw(halves, mirrored, BlendMode::Add, 1.0);
        let img = render(&scene_with(vec![d]));
        // Every pixel is drawn exactly once (Add would double a seam), blue now on the left.
        for (x, y, p) in img.enumerate_pixels() {
            let want = if x < 8 {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, 255]
            };
            assert_eq!(p.0, want, "({x}, {y})");
        }
    }

    #[test]
    fn blend_modes_and_opacity() {
        let d = [0.5, 0.5, 0.5];
        assert_eq!(
            blend_pixel(BlendMode::Normal, d, [0.5, 0.0, 0.0], 0.5),
            [0.75, 0.25, 0.25]
        );
        assert_eq!(
            blend_pixel(BlendMode::Add, d, [0.5, 0.0, 0.0], 0.5),
            [1.0, 0.5, 0.5]
        );
        assert_eq!(
            blend_pixel(BlendMode::Multiply, d, [0.5, 0.0, 0.0], 0.5),
            [0.5, 0.25, 0.25]
        );
        assert_eq!(
            blend_pixel(BlendMode::Screen, d, [0.5, 0.0, 0.0], 0.5),
            [0.75, 0.5, 0.5]
        );
        assert_eq!(
            blend_pixel(BlendMode::Add, [0.9; 3], [0.9; 3], 1.0),
            [1.0; 3],
            "clamped"
        );

        let base = draw(
            Frame::solid(1, 1, [128, 128, 128, 255]),
            Quad::full_frame(),
            BlendMode::Normal,
            1.0,
        );
        let over = draw(
            Frame::solid(1, 1, [255, 0, 0, 255]),
            Quad::full_frame(),
            BlendMode::Normal,
            0.5,
        );
        let img = render(&scene_with(vec![base.clone(), over]));
        let p = img.get_pixel(3, 3).0;
        assert!(
            (i32::from(p[0]) - 192).abs() <= 1 && (i32::from(p[1]) - 64).abs() <= 1,
            "{p:?}"
        );
        let zero = draw(
            Frame::solid(1, 1, [255, 0, 0, 0]),
            Quad::full_frame(),
            BlendMode::Normal,
            1.0,
        );
        let img = render(&scene_with(vec![base, zero]));
        assert_eq!(
            img.get_pixel(3, 3).0,
            [128, 128, 128, 255],
            "zero alpha source changes nothing"
        );
    }

    #[test]
    fn perspective_correct_sampling_of_a_trapezoid() {
        // Texture: left half black, right half white. Map it to a trapezoid whose right edge is
        // squashed; the u=0.5 boundary must land on the homography's image of x=0.5, not the
        // screen-space midpoint.
        let frame = Frame::from_fn(64, 4, |x, _| {
            if x < 32 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        let q = Quad {
            corners: [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.4),
                Vec2::new(1.0, 0.6),
                Vec2::new(0.0, 1.0),
            ],
        };
        let h = q.homography().unwrap();
        let boundary = h.map(Vec2::new(0.5, 0.5)).unwrap().x;
        let d = draw(frame, q, BlendMode::Normal, 1.0);
        let mut scene = scene_with(vec![d]);
        scene.width = 200;
        scene.height = 100;
        let img = render(&scene);
        let row: Vec<u8> = (0..200).map(|x| img.get_pixel(x, 50).0[0]).collect();
        let first_white = row.iter().position(|&v| v > 127).unwrap();
        let expected = (boundary * 200.0).round() as usize;
        assert!(
            (first_white as i64 - expected as i64).abs() <= 1,
            "boundary at {first_white}, expected {expected}"
        );
        assert_ne!(
            expected, 100,
            "the test is only meaningful when perspective moves the boundary"
        );
    }

    #[test]
    fn crop_and_mask_apply() {
        let frame = Frame::from_fn(4, 1, |x, _| [x as u8 * 60, 0, 0, 255]);
        let mut d = draw(frame, Quad::full_frame(), BlendMode::Normal, 1.0);
        d.crop = Crop {
            x: 0.5,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        };
        let img = render(&scene_with(vec![d.clone()]));
        // Cropped source starts half way: pixel 0 samples between texels 1 (60) and 2 (120).
        let left = img.get_pixel(0, 0).0[0];
        assert!(
            left > 80 && left < 120,
            "crop starts half way through the source: {left}"
        );
        assert_eq!(
            img.get_pixel(15, 0).0[0],
            180,
            "crop ends at the last texel"
        );
        let mut m = MaskRaster::full(2);
        m.data = vec![0, 255, 0, 255];
        d.mask = Arc::new(m);
        let img = render(&scene_with(vec![d]));
        assert_eq!(img.get_pixel(0, 0).0[0], 0, "masked out on the left");
        assert!(img.get_pixel(15, 7).0[0] > 100, "visible on the right");
    }

    #[test]
    fn degenerate_triangles_are_skipped() {
        let mut d = draw(
            Frame::solid(1, 1, [255; 4]),
            Quad::full_frame(),
            BlendMode::Normal,
            1.0,
        );
        // Collapse the first triangle (0,1,2): its half of the output stays black.
        let m = Arc::make_mut(&mut d.mesh);
        m.positions[1] = m.positions[0];
        let img = render(&scene_with(vec![d.clone()]));
        assert_eq!(
            img.get_pixel(12, 1).0,
            [0, 0, 0, 255],
            "upper-right half is unfilled"
        );
        assert_eq!(
            img.get_pixel(2, 6).0,
            [255, 255, 255, 255],
            "lower-left half still draws"
        );
        // Zero projective weight on the remaining triangle skips its pixels too.
        for i in [0, 2, 3] {
            Arc::make_mut(&mut d.mesh).texcoords[i][2] = 0.0;
        }
        let img = render(&scene_with(vec![d]));
        assert_eq!(img.get_pixel(2, 6).0, [0, 0, 0, 255]);
    }

    #[test]
    fn fill_rule_edges() {
        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(1.0, 0.0);
        assert!(covers(0.1, a, b, 1.0));
        assert!(!covers(-0.1, a, b, 1.0));
        // Horizontal edge going left is a top edge for positive area.
        assert!(covers(0.0, b, a, 1.0));
        assert!(!covers(0.0, a, b, 1.0));
        // Negative area flips orientation.
        assert!(covers(0.0, a, b, -1.0));
        let up = Vec2::new(0.0, -1.0);
        assert!(covers(0.0, a, up, 1.0), "left edge");
    }

    #[test]
    fn large_minified_picture_averages_mipmaps_and_matches_gpu() {
        let big = Frame::from_fn(2048, 2048, |x, y| {
            let v = if ((x + y) & 1) == 0 { 240 } else { 20 };
            [v, v, v, 255]
        });
        let d = draw(big, Quad::full_frame(), BlendMode::Normal, 1.0);
        let mut scene = scene_with(vec![d]);
        scene.width = 64;
        scene.height = 64;
        let soft = render(&scene);
        // Without mipmaps a 1px checkerboard at 32x minification aliases to extremes; mipmaps
        // average every pixel cleanly near the midpoint (130).
        let center = soft.get_pixel(32, 32).0[0];
        assert!(
            (120..=140).contains(&center),
            "expected averaged mipmap sample near 130, got {center}"
        );
        if let Some(ctx) = crate::gpu::GpuContext::headless_for_test("software mipmap parity") {
            let mut gpu = crate::gpu::GpuRenderer::new(ctx.device, ctx.queue);
            let actual = gpu.render_to_image(&scene, 64, 64).unwrap();
            let diff =
                crate::compare::diff(&soft, &actual, crate::compare::Thresholds::GPU.tolerance)
                    .unwrap();
            assert!(
                crate::compare::Thresholds::GPU.accepts(&diff),
                "GPU/software mipmap mismatch: {diff:?}"
            );
        }
    }

    #[test]
    fn shared_edge_additive_white_surfaces_have_no_gap_or_double_light() {
        let half_white = Frame::solid(8, 8, [128, 128, 128, 255]);
        // Test both an exact vertical seam (x = 0.5) and a tilted diagonal seam.
        for (top_x, bot_x) in [(0.5_f64, 0.5_f64), (0.48_f64, 0.52_f64)] {
            let shared_top = Vec2::new(top_x, 0.0);
            let shared_bot = Vec2::new(bot_x, 1.0);
            let left = Quad {
                corners: [
                    Vec2::new(0.0, 0.0),
                    shared_top,
                    shared_bot,
                    Vec2::new(0.0, 1.0),
                ],
            };
            let right = Quad {
                corners: [
                    shared_top,
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 1.0),
                    shared_bot,
                ],
            };
            let mut scene = scene_with(vec![
                draw(half_white.clone(), left, BlendMode::Add, 1.0),
                draw(half_white.clone(), right, BlendMode::Add, 1.0),
            ]);
            scene.width = 64;
            scene.height = 64;
            let img = render(&scene);
            for y in 1..63u32 {
                for x in 1..63u32 {
                    let px = img.get_pixel(x, y).0;
                    assert_eq!(
                        px[0], 128,
                        "seam ({top_x}, {bot_x}) gap or double-light at ({x}, {y}): {px:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn malformed_mesh_is_skipped_without_panicking() {
        let mut bad = draw(
            Frame::solid(4, 4, [255, 0, 0, 255]),
            Quad::full_frame(),
            BlendMode::Normal,
            1.0,
        );
        let mut mesh = (*bad.mesh).clone();
        mesh.indices.push(999);
        bad.mesh = Arc::new(mesh);
        let scene = scene_with(vec![bad]);
        let img = render(&scene);
        assert!(img.pixels().all(|p| p.0 == [0, 0, 0, 255]));
    }
}
