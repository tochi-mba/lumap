//! Geometry-based room-agreement tests for [`super::merge_projector_views`] and
//! [`super::evaluate_second_camera_addition`].

use super::*;
use crate::agreement_check::{AgreementVerdict, MOVED_MESSAGE};
use std::f64::consts::TAU;

type V3 = [f64; 3];

fn add3(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub3(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale3(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot3(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(a: V3) -> V3 {
    let l = dot3(a, a).sqrt().max(1e-12);
    scale3(a, 1.0 / l)
}

fn rotate_around(v: V3, axis: V3, angle: f64) -> V3 {
    let (s, c) = angle.sin_cos();
    let k_cross = cross3(axis, v);
    let k_dot = dot3(axis, v);
    add3(
        add3(scale3(v, c), scale3(k_cross, s)),
        scale3(axis, k_dot * (1.0 - c)),
    )
}

#[derive(Clone, Copy)]
struct Pinhole {
    eye: V3,
    right: V3,
    up: V3,
    fwd: V3,
    focal: f64,
    w: u32,
    h: u32,
}

impl Pinhole {
    fn look_at(eye: V3, target: V3, focal: f64, w: u32, h: u32) -> Self {
        let fwd = norm3(sub3(target, eye));
        let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
        let up = cross3(fwd, right);
        Self {
            eye,
            right,
            up,
            fwd,
            focal,
            w,
            h,
        }
    }

    fn project(&self, p: V3) -> Option<(f64, f64)> {
        let d = sub3(p, self.eye);
        let z = dot3(d, self.fwd);
        if z <= 0.1 {
            return None;
        }
        let u = f64::from(self.w) * 0.5 + self.focal * dot3(d, self.right) / z;
        let v = f64::from(self.h) * 0.5 + self.focal * dot3(d, self.up) / z;
        if u < 0.0 || v < 0.0 || u >= f64::from(self.w) || v >= f64::from(self.h) {
            return None;
        }
        Some((u, v))
    }

    fn ray(&self, u: f64, v: f64) -> V3 {
        let dx = (u - f64::from(self.w) * 0.5) / self.focal;
        let dy = (v - f64::from(self.h) * 0.5) / self.focal;
        norm3(add3(
            add3(scale3(self.right, dx), scale3(self.up, dy)),
            self.fwd,
        ))
    }
}

fn flat_wall_corr(cam: Pinhole, proj: Pinhole, wall_z: f64, mirror: bool) -> Correspondence {
    let n = (cam.w * cam.h) as usize;
    let mut out = vec![[f32::NAN, f32::NAN]; n];
    let mut conf = vec![0u8; n];
    for cy in 0..cam.h {
        for cx in 0..cam.w {
            let d = cam.ray(f64::from(cx), f64::from(cy));
            if d[2] <= 0.05 {
                continue;
            }
            let t = (wall_z - cam.eye[2]) / d[2];
            if t <= 0.1 {
                continue;
            }
            let hit = add3(cam.eye, scale3(d, t));
            let Some((mut pu, pv)) = proj.project(hit) else {
                continue;
            };
            if mirror && (16..22).contains(&cx) && (18..24).contains(&cy) {
                pu += 6.0;
            }
            let idx = (cy * cam.w + cx) as usize;
            out[idx] = [pu as f32, pv as f32];
            conf[idx] = 220;
        }
    }
    Correspondence {
        cam_w: cam.w,
        cam_h: cam.h,
        proj_w: proj.w,
        proj_h: proj.h,
        proj: out,
        confidence: conf,
        band: Vec::new(),
    }
}

/// Depth map for a room with four distinct planes (three boxes plus back wall).
fn box_room_z(px: u32, py: u32, w: u32, h: u32) -> f64 {
    let left = px < w / 2;
    let top = py < h / 2;
    match (left, top) {
        (true, true) => 1.6,
        (false, true) => 2.4,
        (true, false) => 3.6,
        (false, false) => 5.2,
    }
}

/// Generates 1:1 shared correspondences for a realistic 1280x720 room with four box/wall depths
/// (projector 1.2 m behind the cameras) with an optional projector nudge `(axis, angle)`.
fn box_room_shared(
    nudge_axis: Option<(V3, f64)>,
) -> (Correspondence, Correspondence, Vec<SharedPair>) {
    let (w, h) = (1280u32, 720u32);
    let proj = Pinhole::look_at([0.0, 0.0, -1.2], [0.0, 0.0, 3.0], 1800.0, w, h);
    let cam_a = Pinhole::look_at([-0.45, -0.12, 0.0], [0.0, 0.0, 3.0], 1100.0, w, h);
    let cam_b = Pinhole::look_at([0.45, 0.12, 0.0], [0.0, 0.0, 3.0], 1100.0, w, h);

    let mut shared = Vec::new();
    for gy in 0..12u32 {
        for gx in 0..16u32 {
            let px = 220 + gx * 56;
            let py = 140 + gy * 40;
            let z = box_room_z(px, py, w, h);
            let r1 = proj.ray(f64::from(px), f64::from(py));
            let t1 = (z - proj.eye[2]) / r1[2].max(1e-6);
            let hit1 = add3(proj.eye, scale3(r1, t1));
            let hit2 = match nudge_axis {
                Some((axis, angle)) => {
                    let r2 = rotate_around(r1, axis, angle);
                    let t2 = (z - proj.eye[2]) / r2[2].max(1e-6);
                    add3(proj.eye, scale3(r2, t2))
                }
                None => hit1,
            };
            if let (Some((ax, ay)), Some((bx, by))) = (cam_a.project(hit1), cam_b.project(hit2)) {
                shared.push(SharedPair {
                    proj_xy: (px, py),
                    obs: SharedObservation {
                        cam_a: Vec2::new(ax.round(), ay.round()),
                        cam_b: Vec2::new(bx.round(), by.round()),
                        mirror_hint: false,
                    },
                });
            }
        }
    }
    let stub = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: Vec::new(),
        confidence: Vec::new(),
        band: Vec::new(),
    };
    (stub.clone(), stub, shared)
}

#[test]
fn two_agreeing_looks_from_30_degrees_apart_mark_under_5_percent_unsure() {
    let (w, h) = (64u32, 48u32);
    let proj = Pinhole::look_at([0.0, 0.0, 0.0], [0.0, 0.0, 3.0], 80.0, w, h);
    let cam_a = Pinhole::look_at([-0.8, 0.0, 0.0], [0.0, 0.0, 3.0], 70.0, w, h);
    let cam_b = Pinhole::look_at([0.8, 0.0, 0.0], [0.0, 0.0, 3.0], 70.0, w, h);
    let main_corr = flat_wall_corr(cam_a, proj, 3.0, false);
    let side_corr = flat_wall_corr(cam_b, proj, 3.0, false);
    let white = Gray::from_fn(w, h, |_, _| 200);
    let black = Gray::from_fn(w, h, |_, _| 20);

    let merged = merge_projector_views(&[
        CameraViewInput {
            camera_id: "main",
            corr: &main_corr,
            white: &white,
            black: &black,
            unread: None,
        },
        CameraViewInput {
            camera_id: "side",
            corr: &side_corr,
            white: &white,
            black: &black,
            unread: None,
        },
    ]);

    let rep = &merged.pair_agreements[0].1;
    assert_eq!(rep.verdict, AgreementVerdict::Agreed, "{rep:?}");
    assert!(
        rep.unsure_share < 0.05,
        "unsure_share={} (expected < 0.05)",
        rep.unsure_share
    );
}

#[test]
fn mirror_patch_on_30_degree_wall_is_marked_unsure() {
    let (w, h) = (64u32, 48u32);
    let proj = Pinhole::look_at([0.0, 0.0, 0.0], [0.0, 0.0, 3.0], 80.0, w, h);
    let cam_a = Pinhole::look_at([-0.8, 0.0, 0.0], [0.0, 0.0, 3.0], 70.0, w, h);
    let cam_b = Pinhole::look_at([0.8, 0.0, 0.0], [0.0, 0.0, 3.0], 70.0, w, h);
    let main_corr = flat_wall_corr(cam_a, proj, 3.0, false);
    let side_corr = flat_wall_corr(cam_b, proj, 3.0, true);
    let white = Gray::from_fn(w, h, |_, _| 200);
    let black = Gray::from_fn(w, h, |_, _| 20);

    let merged = merge_projector_views(&[
        CameraViewInput {
            camera_id: "main",
            corr: &main_corr,
            white: &white,
            black: &black,
            unread: None,
        },
        CameraViewInput {
            camera_id: "side",
            corr: &side_corr,
            white: &white,
            black: &black,
            unread: None,
        },
    ]);

    let rep = &merged.pair_agreements[0].1;
    assert_eq!(rep.verdict, AgreementVerdict::Agreed, "{rep:?}");
    assert!(
        merged.contributions[1].unsure_pixels > 0,
        "mirror patch was not marked unsure"
    );
}

#[test]
fn projector_nudged_1_degree_in_room_with_boxes_is_refused_in_48_of_50() {
    // Baseline: unnudged 3D box room agrees cleanly.
    let (ok_a, ok_b, ok_shared) = box_room_shared(None);
    assert!(
        ok_shared.len() >= MIN_SHARED_POINTS,
        "len={}",
        ok_shared.len()
    );
    let ok_ag = check_room_agreement(&ok_a, &ok_b, &ok_shared);
    assert_eq!(ok_ag.verdict, AgreementVerdict::Agreed, "{ok_ag:?}");
    assert!(ok_ag.unsure_share < 0.05, "{ok_ag:?}");

    // Fifty 1-degree nudges sweeping full 360 degrees of pitch/yaw.
    let one_deg = 1.0_f64.to_radians();
    let mut refused = 0usize;
    for i in 0..50usize {
        let theta = (i as f64 / 50.0) * TAU;
        let axis = norm3([-theta.sin(), theta.cos(), 0.0]);
        let (a, b, shared) = box_room_shared(Some((axis, one_deg)));
        let ag = check_room_agreement(&a, &b, &shared);
        if ag.verdict == AgreementVerdict::Moved {
            assert_eq!(ag.headline, MOVED_MESSAGE);
            refused += 1;
        }
    }
    assert!(
        refused >= 48,
        "expected >= 48/50 refused for 1 deg projector nudge, got {refused}/50"
    );
}
