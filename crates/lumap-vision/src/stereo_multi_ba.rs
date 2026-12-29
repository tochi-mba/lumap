//! Schur-complement multi-view bundle adjustment, Huber weighting, stray rejection, and final
//! uncertainty validation for [`super::solve_many`].

use super::{
    invert_3x3, lens_of, proj_mul, project_px, MultiPose, MultiState, Track, HUBER, MAX_FAR_RATIO,
    MAX_FOCAL_UNSURE, MAX_MULTI_ERROR_PX, STRAY_FLOOR_PX,
};
use crate::depth::{add3, cross3, dot3, len3, norm3, scale3, sub3, CameraPose};
use crate::lens::LensDistortion;
use crate::stereo_fit::{median, mul, mul_v, solve, transpose, turn, Step, M3, PROJECTOR};
use crate::stereo_pose::{Eye, NotKnown};
use lumap_core::geom::Vec2;
use std::collections::HashMap;

pub(super) struct ActiveTrack {
    pub(super) p_norm: [f64; 2],
    pub(super) obs: Vec<(usize, Vec2, bool)>,
    pub(super) pt: [f64; 3],
}

pub(super) fn collect_active_tracks(
    tracks: &[Track],
    pts: &[Option<[f64; 3]>],
    poses: &[Option<Step>],
) -> Vec<ActiveTrack> {
    let mut out = Vec::new();
    for (t, pt) in tracks.iter().zip(pts) {
        let Some(pt) = *pt else { continue };
        let obs: Vec<(usize, Vec2, bool)> = t
            .obs
            .iter()
            .filter(|(vi, _)| poses.get(*vi).is_some_and(Option::is_some))
            .map(|&(vi, c)| (vi, c, true))
            .collect();
        if obs.len() >= 2 {
            out.push(ActiveTrack {
                p_norm: [t.p.x, t.p.y],
                obs,
                pt,
            });
        }
    }
    out
}

pub(super) fn huber_val(e: f64) -> f64 {
    let a = e.abs();
    if a < HUBER {
        a * a
    } else {
        2.0 * HUBER * a - HUBER * HUBER
    }
}

type PointCache = Vec<(M3, [f64; 3], Vec<(usize, [f64; 3])>)>;
type SchurData = (Vec<Vec<f64>>, Vec<f64>, PointCache);

pub(super) struct BundleProblem {
    eye: Eye,
    proj_half: f64,
    proj_scale: f64,
    slot_to_view: Vec<usize>,
    base_poses: Vec<Step>,
    base_proj: [[f64; 4]; 3],
    held_idx: usize,
    ref_slot: usize,
    fixed_slot: usize,
    across: ([f64; 3], [f64; 3]),
    param_offsets: Vec<usize>,
    proj_offset: usize,
    params: Vec<f64>,
    tracks: Vec<ActiveTrack>,
}

impl BundleProblem {
    pub(super) fn new(
        eye: &Eye,
        (proj_half, proj_mid, proj_scale): (f64, Vec2, f64),
        state: &MultiState,
        mut tracks: Vec<ActiveTrack>,
    ) -> Self {
        let slot_to_view: Vec<usize> = state
            .poses
            .iter()
            .enumerate()
            .filter_map(|(vi, s)| s.is_some().then_some(vi))
            .collect();
        let view_to_slot: HashMap<usize, usize> = slot_to_view
            .iter()
            .enumerate()
            .map(|(s, &vi)| (vi, s))
            .collect();
        let base_poses: Vec<Step> = slot_to_view
            .iter()
            .filter_map(|&vi| state.poses[vi])
            .collect();
        let fixed_slot = 0;
        let ref_slot = view_to_slot
            .get(&state.ref_view)
            .copied()
            .filter(|&s| s != fixed_slot)
            .unwrap_or(1);
        let ref_way = norm3(base_poses[ref_slot].way);
        let aside = if ref_way[0].abs() < 0.7 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let across_a = norm3(cross3(ref_way, aside));
        let across = (across_a, cross3(ref_way, across_a));
        let mut offset = 2usize;
        let mut param_offsets = vec![0usize; base_poses.len()];
        for (s, slot_off) in param_offsets.iter_mut().enumerate() {
            *slot_off = offset;
            if s != fixed_slot {
                offset += if s == ref_slot { 5 } else { 6 };
            }
        }
        let proj_offset = offset;
        let mut params = vec![0.0; proj_offset + PROJECTOR];
        params[0] = state.focal_px.ln();
        params[1] = state.k1;
        let flat: Vec<f64> = (0..9).map(|i| state.projector[i / 3][i % 3]).collect();
        let held_idx = (0..9)
            .max_by(|&i, &j| flat[i].abs().total_cmp(&flat[j].abs()))
            .unwrap_or(8);
        let raw_held = flat[held_idx];
        let denom = if raw_held.abs() < 1e-12 {
            1e-12_f64.copysign(raw_held)
        } else {
            raw_held
        };
        let k = 1.0 / denom;
        let base_proj = state.projector.map(|r| r.map(|v| v * k));
        for t in &mut tracks {
            t.p_norm = [
                (t.p_norm[0] - proj_mid.x) / proj_half,
                (t.p_norm[1] - proj_mid.y) / proj_half,
            ];
            for (vi, _, _) in &mut t.obs {
                if let Some(&slot) = view_to_slot.get(vi) {
                    *vi = slot;
                }
            }
        }
        Self {
            eye: *eye,
            proj_half,
            proj_scale,
            slot_to_view,
            base_poses,
            base_proj,
            held_idx,
            ref_slot,
            fixed_slot,
            across,
            param_offsets,
            proj_offset,
            params,
            tracks,
        }
    }

    fn decode_pose(&self, params: &[f64], slot: usize) -> Step {
        let base = self.base_poses[slot];
        if slot == self.fixed_slot {
            return base;
        }
        let o = self.param_offsets[slot];
        let r = mul(&turn([params[o], params[o + 1], params[o + 2]]), &base.turn);
        let way = if slot == self.ref_slot {
            let dir = norm3(base.way);
            let bend = add3(
                scale3(self.across.0, params[o + 3]),
                scale3(self.across.1, params[o + 4]),
            );
            scale3(norm3(add3(dir, bend)), len3(base.way))
        } else {
            add3(base.way, [params[o + 3], params[o + 4], params[o + 5]])
        };
        Step { turn: r, way }
    }

    fn decode_proj(&self, params: &[f64]) -> [[f64; 4]; 3] {
        let mut p = self.base_proj;
        let slice = &params[self.proj_offset..];
        let mut k = 0usize;
        for i in 0..9 {
            if i == self.held_idx {
                continue;
            }
            p[i / 3][i % 3] += slice[k];
            k += 1;
        }
        p[0][3] += slice[8];
        p[1][3] += slice[9];
        p[2][3] += slice[10];
        p
    }

    fn valid_params(&self, params: &[f64]) -> bool {
        let f = params[0].exp();
        f > 0.35 * self.eye.width() && f < 3.5 * self.eye.width() && params[1].abs() <= 0.7
    }

    fn all_residuals(&self, params: &[f64]) -> Option<Vec<f64>> {
        if !self.valid_params(params) {
            return None;
        }
        let f = params[0].exp();
        let lens = lens_of(&self.eye, params[1]);
        let mid = self.eye.middle();
        let poses: Vec<Step> = (0..self.base_poses.len())
            .map(|s| self.decode_pose(params, s))
            .collect();
        let pmat = self.decode_proj(params);
        let mut out = Vec::new();
        for t in &self.tracks {
            for &(slot, c, active) in &t.obs {
                if !active {
                    continue;
                }
                let q = project_px(&poses[slot], t.pt, f, mid, &lens)?;
                out.push(q.x - c.x);
                out.push(q.y - c.y);
            }
            let y = proj_mul(&pmat, t.pt);
            if y[2] <= 1e-6 {
                return None;
            }
            out.push((y[0] / y[2] - t.p_norm[0]) * self.proj_half * self.proj_scale);
            out.push((y[1] / y[2] - t.p_norm[1]) * self.proj_half * self.proj_scale);
        }
        Some(out)
    }

    fn total_cost(&self, res: &[f64], sigma: f64) -> f64 {
        res.iter().map(|r| huber_val(*r / sigma)).sum()
    }

    fn active_indices(&self, slot: usize) -> Vec<usize> {
        let mut idx = vec![0, 1];
        if slot == self.fixed_slot {
            return idx;
        }
        let o = self.param_offsets[slot];
        let count = if slot == self.ref_slot { 5 } else { 6 };
        idx.extend(o..o + count);
        idx
    }

    pub(super) fn run_pass(&mut self, max_iters: usize, min_sigma: f64) -> Option<(f64, f64)> {
        let np = self.params.len();
        let mut damp = 1e-3;
        let mut last_sigma = 0.0;
        let mut last_u = vec![vec![0.0; np]; np];
        for _ in 0..max_iters {
            let r = self.all_residuals(&self.params)?;
            let mut abs_r: Vec<f64> = r.iter().map(|v| v.abs()).collect();
            let sigma = (1.4826 * median(&mut abs_r)?).max(min_sigma);
            let was = self.total_cost(&r, sigma);
            let (u, g_c, point_cache) = self.build_schur(sigma)?;
            last_sigma = sigma;
            last_u.clone_from(&u);
            let mut improved = false;
            for _ in 0..7 {
                let mut damped = u.clone();
                for (i, row) in damped.iter_mut().enumerate() {
                    row[i] += damp * row[i] + 1e-9;
                }
                let Some(dx) = solve(&damped, &g_c) else {
                    damp *= 6.0;
                    continue;
                };
                let next_p: Vec<f64> = self.params.iter().zip(&dx).map(|(a, b)| a - b).collect();
                if !self.valid_params(&next_p) {
                    damp *= 6.0;
                    continue;
                }
                let saved_pts: Vec<[f64; 3]> = self.tracks.iter().map(|t| t.pt).collect();
                for (t, (v_inv, g_j, w_j)) in self.tracks.iter_mut().zip(&point_cache) {
                    let mut rhs = *g_j;
                    for (ci, w_row) in w_j {
                        for k in 0..3 {
                            rhs[k] += w_row[k] * (-dx[*ci]);
                        }
                    }
                    let d_pt = mul_v(v_inv, rhs);
                    t.pt = sub3(t.pt, d_pt);
                }
                if let Some(rn) = self.all_residuals(&next_p) {
                    let now = self.total_cost(&rn, sigma);
                    if now < was {
                        let rel = (was - now) / was.max(1e-12);
                        self.params = next_p;
                        damp = (damp * 0.25).max(1e-9);
                        improved = true;
                        if rel < 1e-6 {
                            let unsure = focal_unsure(&last_u, sigma);
                            return Some((sigma, unsure));
                        }
                        break;
                    }
                }
                for (t, pt) in self.tracks.iter_mut().zip(saved_pts) {
                    t.pt = pt;
                }
                damp *= 6.0;
            }
            if !improved {
                break;
            }
        }
        Some((last_sigma, focal_unsure(&last_u, last_sigma)))
    }

    fn build_schur(&self, sigma: f64) -> Option<SchurData> {
        let np = self.params.len();
        let mut u = vec![vec![0.0; np]; np];
        let mut g_c = vec![0.0; np];
        let mut cache = Vec::with_capacity(self.tracks.len());
        let f = self.params[0].exp();
        let lens = lens_of(&self.eye, self.params[1]);
        let mid = self.eye.middle();
        let poses: Vec<Step> = (0..self.base_poses.len())
            .map(|s| self.decode_pose(&self.params, s))
            .collect();
        let pmat = self.decode_proj(&self.params);
        let proj_idx: Vec<usize> = (self.proj_offset..np).collect();
        for t in &self.tracks {
            let mut v = [[0.0; 3]; 3];
            let mut g_j = [0.0; 3];
            let mut w_map: HashMap<usize, [f64; 3]> = HashMap::new();
            for &(slot, c, active) in &t.obs {
                if !active {
                    continue;
                }
                self.accum_cam_obs(
                    (slot, c, t.pt),
                    (&poses[slot], f, mid, &lens, sigma),
                    &mut u,
                    &mut g_c,
                    &mut v,
                    &mut g_j,
                    &mut w_map,
                )?;
            }
            self.accum_proj_obs(
                t,
                (&pmat, &proj_idx, sigma),
                &mut u,
                &mut g_c,
                &mut v,
                &mut g_j,
                &mut w_map,
            )?;
            for (k, row) in v.iter_mut().enumerate() {
                row[k] += 1e-6;
            }
            let v_inv = invert_3x3(&v)?;
            let w_vec: Vec<(usize, [f64; 3])> = w_map.into_iter().collect();
            for &(ca, wa) in &w_vec {
                let vwa = mul_v(&v_inv, wa);
                g_c[ca] -= dot3(vwa, g_j);
                for &(cb, wb) in &w_vec {
                    u[ca][cb] -= dot3(vwa, wb);
                }
            }
            cache.push((v_inv, g_j, w_vec));
        }
        Some((u, g_c, cache))
    }

    #[allow(clippy::too_many_arguments)]
    fn accum_cam_obs(
        &self,
        (slot, c, pt): (usize, Vec2, [f64; 3]),
        (pose, f, mid, lens, sigma): (&Step, f64, Vec2, &LensDistortion, f64),
        u: &mut [Vec<f64>],
        g_c: &mut [f64],
        v: &mut M3,
        g_j: &mut [f64; 3],
        w_map: &mut HashMap<usize, [f64; 3]>,
    ) -> Option<()> {
        let h = 1e-6;
        let q0 = project_px(pose, pt, f, mid, lens)?;
        let r = [q0.x - c.x, q0.y - c.y];
        let c_idx = self.active_indices(slot);
        let mut jc = Vec::with_capacity(c_idx.len());
        for ci in c_idx {
            let mut p_up = self.params.clone();
            let mut p_dn = self.params.clone();
            p_up[ci] += h;
            p_dn[ci] -= h;
            let qu = project_px(
                &self.decode_pose(&p_up, slot),
                pt,
                p_up[0].exp(),
                mid,
                &lens_of(&self.eye, p_up[1]),
            )?;
            let qd = project_px(
                &self.decode_pose(&p_dn, slot),
                pt,
                p_dn[0].exp(),
                mid,
                &lens_of(&self.eye, p_dn[1]),
            )?;
            jc.push((ci, [(qu.x - qd.x) / (2.0 * h), (qu.y - qd.y) / (2.0 * h)]));
        }
        let mut jx = [[0.0; 2]; 3];
        for axis in 0..3 {
            let (mut xu, mut xd) = (pt, pt);
            xu[axis] += h;
            xd[axis] -= h;
            let qu = project_px(pose, xu, f, mid, lens)?;
            let qd = project_px(pose, xd, f, mid, lens)?;
            jx[axis] = [(qu.x - qd.x) / (2.0 * h), (qu.y - qd.y) / (2.0 * h)];
        }
        accum_obs(&r, &jc, &jx, sigma, u, g_c, v, g_j, w_map);
        Some(())
    }

    #[allow(clippy::too_many_arguments)]
    fn accum_proj_obs(
        &self,
        t: &ActiveTrack,
        (pmat, proj_idx, sigma): (&[[f64; 4]; 3], &[usize], f64),
        u: &mut [Vec<f64>],
        g_c: &mut [f64],
        v: &mut M3,
        g_j: &mut [f64; 3],
        w_map: &mut HashMap<usize, [f64; 3]>,
    ) -> Option<()> {
        let h = 1e-6;
        let y0 = proj_mul(pmat, t.pt);
        if y0[2] <= 1e-6 {
            return None;
        }
        let scale = self.proj_half * self.proj_scale;
        let r = [
            (y0[0] / y0[2] - t.p_norm[0]) * scale,
            (y0[1] / y0[2] - t.p_norm[1]) * scale,
        ];
        let mut jc = Vec::with_capacity(proj_idx.len());
        for &ci in proj_idx {
            let mut p_up = self.params.clone();
            let mut p_dn = self.params.clone();
            p_up[ci] += h;
            p_dn[ci] -= h;
            let yu = proj_mul(&self.decode_proj(&p_up), t.pt);
            let yd = proj_mul(&self.decode_proj(&p_dn), t.pt);
            if yu[2].abs() <= 1e-6 || yd[2].abs() <= 1e-6 {
                return None;
            }
            jc.push((
                ci,
                [
                    ((yu[0] / yu[2]) - (yd[0] / yd[2])) * scale / (2.0 * h),
                    ((yu[1] / yu[2]) - (yd[1] / yd[2])) * scale / (2.0 * h),
                ],
            ));
        }
        let mut jx = [[0.0; 2]; 3];
        for axis in 0..3 {
            let (mut xu, mut xd) = (t.pt, t.pt);
            xu[axis] += h;
            xd[axis] -= h;
            let yu = proj_mul(pmat, xu);
            let yd = proj_mul(pmat, xd);
            if yu[2].abs() <= 1e-6 || yd[2].abs() <= 1e-6 {
                return None;
            }
            jx[axis] = [
                ((yu[0] / yu[2]) - (yd[0] / yd[2])) * scale / (2.0 * h),
                ((yu[1] / yu[2]) - (yd[1] / yd[2])) * scale / (2.0 * h),
            ];
        }
        accum_obs(&r, &jc, &jx, sigma, u, g_c, v, g_j, w_map);
        Some(())
    }

    pub(super) fn drop_strays(&mut self) -> (usize, usize) {
        let f = self.params[0].exp();
        let lens = lens_of(&self.eye, self.params[1]);
        let mid = self.eye.middle();
        let poses: Vec<Step> = (0..self.base_poses.len())
            .map(|s| self.decode_pose(&self.params, s))
            .collect();
        let mut errs = Vec::new();
        for t in &self.tracks {
            for &(slot, c, active) in &t.obs {
                if !active {
                    continue;
                }
                if let Some(q) = project_px(&poses[slot], t.pt, f, mid, &lens) {
                    errs.push(q.distance(c));
                }
            }
        }
        let sigma = median(&mut errs).map_or(1.0, |m| (1.4826 * m).max(0.15));
        let limit = STRAY_FLOOR_PX.max(4.0 * sigma);
        let mut kept = 0usize;
        let mut total = 0usize;
        for t in &mut self.tracks {
            for (slot, c, active) in &mut t.obs {
                total += 1;
                let ok = project_px(&poses[*slot], t.pt, f, mid, &lens)
                    .is_some_and(|q| q.distance(*c) <= limit);
                *active = ok;
                kept += usize::from(ok);
            }
        }
        self.tracks
            .retain(|t| t.obs.iter().filter(|(_, _, a)| *a).count() >= 2);
        (kept, total)
    }

    pub(super) fn valid_track_count(&self) -> usize {
        self.tracks.len()
    }
}

#[allow(clippy::too_many_arguments)]
fn accum_obs(
    r: &[f64; 2],
    jc: &[(usize, [f64; 2])],
    jx: &[[f64; 2]; 3],
    sigma: f64,
    u: &mut [Vec<f64>],
    g_c: &mut [f64],
    v: &mut M3,
    g_j: &mut [f64; 3],
    w_map: &mut HashMap<usize, [f64; 3]>,
) {
    let w = [
        (HUBER * sigma / r[0].abs().max(1e-12)).min(1.0),
        (HUBER * sigma / r[1].abs().max(1e-12)).min(1.0),
    ];
    for &(ca, ja) in jc {
        g_c[ca] += w[0] * ja[0] * r[0] + w[1] * ja[1] * r[1];
        for &(cb, jb) in jc {
            u[ca][cb] += w[0] * ja[0] * jb[0] + w[1] * ja[1] * jb[1];
        }
        let entry = w_map.entry(ca).or_insert([0.0; 3]);
        for k in 0..3 {
            entry[k] += w[0] * ja[0] * jx[k][0] + w[1] * ja[1] * jx[k][1];
        }
    }
    for a in 0..3 {
        g_j[a] += w[0] * jx[a][0] * r[0] + w[1] * jx[a][1] * r[1];
        for b in 0..3 {
            v[a][b] += w[0] * jx[a][0] * jx[b][0] + w[1] * jx[a][1] * jx[b][1];
        }
    }
}

fn focal_unsure(normal: &[Vec<f64>], sigma: f64) -> f64 {
    let n = normal.len();
    let d: Vec<f64> = (0..n).map(|i| normal[i][i].abs().sqrt() + 1e-30).collect();
    let mut m = normal.to_vec();
    for (i, row) in m.iter_mut().enumerate() {
        for (j, val) in row.iter_mut().enumerate() {
            *val /= d[i] * d[j];
        }
        row[i] += 1e-12;
    }
    let mut unit = vec![0.0; n];
    unit[0] = 1.0;
    solve(&m, &unit).map_or(f64::INFINITY, |v| sigma * v[0].max(0.0).sqrt() / d[0])
}

pub(super) fn validate_and_build(
    eye: &Eye,
    ba: &BundleProblem,
    sigma: f64,
    unsure_ln_f: f64,
    inlier_share: f64,
) -> Result<MultiPose, NotKnown> {
    let mut depths: Vec<f64> = ba.tracks.iter().map(|t| len3(t.pt)).collect();
    if median(&mut depths).is_none_or(|d| d > MAX_FAR_RATIO) {
        return Err(NotKnown::SameSpot);
    }
    if sigma > MAX_MULTI_ERROR_PX || !sigma.is_finite() {
        return Err(NotKnown::Disagree);
    }
    if unsure_ln_f > MAX_FOCAL_UNSURE || !unsure_ln_f.is_finite() {
        return Err(NotKnown::Unsure);
    }
    let f = ba.params[0].exp();
    let k1 = ba.params[1];
    let lens = lens_of(eye, k1);
    let mid = eye.middle();
    let up = |v: [f64; 3]| [v[0], -v[1], v[2]];
    let mut views = Vec::with_capacity(ba.slot_to_view.len());
    for slot in 0..ba.slot_to_view.len() {
        let step = ba.decode_pose(&ba.params, slot);
        let origin = scale3(mul_v(&transpose(&step.turn), step.way), -1.0);
        views.push(CameraPose {
            origin: up(origin),
            right: up(step.turn[0]),
            down: up(step.turn[1]),
            forward: up(step.turn[2]),
            fx: f,
            fy: f,
            cx: mid.x,
            cy: mid.y,
            lens: (!lens.is_identity()).then_some(lens),
        });
    }
    Ok(MultiPose {
        views,
        focal_px: f,
        k1,
        error_px: sigma,
        inlier_share,
        projector: ba.decode_proj(&ba.params),
    })
}
