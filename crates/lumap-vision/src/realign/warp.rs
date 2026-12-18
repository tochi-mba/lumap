//! Homography warping of scan correspondence maps and unified room models.

use super::sample_corr_bilinear;
use crate::{
    correspondence::{Correspondence, ProjectorMap},
    room_model::{RoomLine, RoomModel},
};
use lumap_core::geom::{Homography, Mat3, Vec2};

/// Warps a [`Correspondence`] map by `cam_move` and `proj_move`.
pub fn warp_correspondence(
    corr: &Correspondence,
    cam_move: &Homography,
    proj_move: &Homography,
) -> Correspondence {
    let n = corr.cam_w as usize * corr.cam_h as usize;
    let (mut proj, mut confidence) = (vec![[f32::NAN; 2]; n], vec![0u8; n]);
    let mut band = if corr.band.is_empty() {
        Vec::new()
    } else {
        vec![0u8; n]
    };
    for y in 0..corr.cam_h {
        for x in 0..corr.cam_w {
            let idx = y as usize * corr.cam_w as usize + x as usize;
            let Some(cs) = cam_move.unmap(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)) else {
                continue;
            };
            let Some(pn) = sample_corr_bilinear(corr, cs).and_then(|p| proj_move.map(p)) else {
                continue;
            };
            if pn.is_finite()
                && pn.x >= 0.0
                && pn.y >= 0.0
                && pn.x < f64::from(corr.proj_w)
                && pn.y < f64::from(corr.proj_h)
            {
                proj[idx] = [pn.x as f32, pn.y as f32];
                let sx = (cs.x.floor() as i64).clamp(0, i64::from(corr.cam_w) - 1) as usize;
                let sy = (cs.y.floor() as i64).clamp(0, i64::from(corr.cam_h) - 1) as usize;
                let src = sy * corr.cam_w as usize + sx;
                confidence[idx] = corr.confidence.get(src).copied().unwrap_or(200);
                if !band.is_empty() {
                    band[idx] = corr.band(src);
                }
            }
        }
    }
    Correspondence {
        cam_w: corr.cam_w,
        cam_h: corr.cam_h,
        proj_w: corr.proj_w,
        proj_h: corr.proj_h,
        proj,
        confidence,
        band,
    }
}

/// Warps a [`ProjectorMap`] by `cam_move` and `proj_move`.
pub fn warp_projector_map(
    map: &ProjectorMap,
    cam_move: &Homography,
    proj_move: &Homography,
) -> ProjectorMap {
    let n = map.proj_w as usize * map.proj_h as usize;
    let mut cam = vec![[f32::NAN; 2]; n];
    let mut filled = if map.filled.is_empty() {
        Vec::new()
    } else {
        vec![false; n]
    };
    let mut guessed = if map.guessed.is_empty() {
        Vec::new()
    } else {
        vec![false; n]
    };
    for y in 0..map.proj_h {
        for x in 0..map.proj_w {
            let idx = y as usize * map.proj_w as usize + x as usize;
            let Some(po) = proj_move.unmap(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))
            else {
                continue;
            };
            if po.x < 0.0
                || po.y < 0.0
                || po.x >= f64::from(map.proj_w)
                || po.y >= f64::from(map.proj_h)
            {
                continue;
            }
            let Some(cn) = map.sample(po).and_then(|c| cam_move.map(c)) else {
                continue;
            };
            if cn.is_finite() {
                cam[idx] = [cn.x as f32, cn.y as f32];
                let (sx, sy) = (
                    (po.x.floor() as u32).min(map.proj_w - 1),
                    (po.y.floor() as u32).min(map.proj_h - 1),
                );
                if !filled.is_empty() {
                    filled[idx] = map.is_filled(sx, sy);
                }
                if !guessed.is_empty() {
                    guessed[idx] = map.is_guessed(sx, sy);
                }
            }
        }
    }
    ProjectorMap {
        proj_w: map.proj_w,
        proj_h: map.proj_h,
        cam,
        filled,
        guessed,
    }
}

/// Transforms a [`RoomModel`] by `cam_move` and `proj_move`, validating invariants before returning.
pub fn warp_room_model(
    model: &RoomModel,
    cam_move: &Homography,
    proj_move: &Homography,
) -> Result<RoomModel, String> {
    let mut out = model.clone();
    for plane in &mut out.plane {
        if let Ok(old_h) = Homography::from_matrix(Mat3(plane.map)) {
            let next = proj_move
                .matrix()
                .mul(old_h.matrix())
                .mul(cam_move.inverse_matrix())
                .normalised();
            if next.0.iter().all(|v| v.is_finite()) {
                plane.map = next.0;
            }
        }
    }
    let h_inv = proj_move.inverse_matrix().0;
    for line in &mut out.line {
        let (s, c) = line.angle.sin_cos();
        let (l0, l1, l2) = (c, s, -line.offset);
        let a = h_inv[0] * l0 + h_inv[3] * l1 + h_inv[6] * l2;
        let b = h_inv[1] * l0 + h_inv[4] * l1 + h_inv[7] * l2;
        let d = h_inv[2] * l0 + h_inv[5] * l1 + h_inv[8] * l2;
        let len = a.hypot(b);
        if !len.is_finite() || len < 1e-12 {
            return Err(format!(
                "line '{}' became degenerate under realignment",
                line.id
            ));
        }
        (line.angle, line.offset) = RoomLine::canonical((b / len).atan2(a / len), -d / len);
    }
    let map_xy = |p: [f64; 2], id: &str| {
        proj_move
            .map(Vec2::new(p[0], p[1]))
            .map(|m| [m.x, m.y])
            .ok_or_else(|| format!("face '{id}' mapped to infinity"))
    };
    for face in &mut out.face {
        for c in &mut face.frame {
            *c = map_xy(*c, &face.id)?;
        }
        if let Some(curve) = &mut face.curve {
            curve.center = map_xy(curve.center, &face.id)?;
            for pt in &mut curve.control_points {
                *pt = map_xy(*pt, &face.id)?;
            }
        }
    }
    out.validate().map_err(|errs| errs.join("; "))?;
    Ok(out)
}
