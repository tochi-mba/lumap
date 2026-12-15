//! Two-camera 3D touch-vs-hover classification against calibrated surfaces.
//!
//! A single camera cannot tell a fingertip touching a box apart from a hand hovering 15 cm in
//! front of it along the same line of sight. Using two posed cameras, we triangulate the hand
//! point in 3D via [`crate::depth::triangulate_ray_pair`] and compare its perpendicular distance
//! to [`SurfacePlane3d`] so only genuine touches trigger cues.

use crate::depth::{triangulate_ray_pair, CameraPose};
use lumap_core::geom::Vec2;

/// Default maximum perpendicular surface distance (4 cm) treated as physical contact.
pub const DEFAULT_TOUCH_THRESHOLD_M: f64 = 0.04;

/// Planar surface in 3D room coordinates (meters).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfacePlane3d {
    /// Bottom-left corner `(u = 0, v = 0)` on the surface in world meters.
    pub origin: [f64; 3],
    /// Unit outward surface normal pointing into the room.
    pub normal: [f64; 3],
    /// Unit tangent axis along surface width (`u` in `0..=1`).
    pub u_axis: [f64; 3],
    /// Unit tangent axis along surface height (`v` in `0..=1`).
    pub v_axis: [f64; 3],
    /// Surface width in meters along `u_axis`.
    pub width_m: f64,
    /// Surface height in meters along `v_axis`.
    pub height_m: f64,
}

impl SurfacePlane3d {
    /// Project a 3D world point onto `(u_norm, v_norm, signed_distance_m)`.
    pub fn project(&self, p: [f64; 3]) -> (f64, f64, f64) {
        let d = [
            p[0] - self.origin[0],
            p[1] - self.origin[1],
            p[2] - self.origin[2],
        ];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let u = dot(d, self.u_axis) / self.width_m.max(1e-6);
        let v = dot(d, self.v_axis) / self.height_m.max(1e-6);
        let signed_dist = dot(d, self.normal);
        (u, v, signed_dist)
    }
}

/// Relationship between a triangulated hand/finger point and a mapped surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchState {
    /// Hand is outside the surface bounds or farther away than `hover_threshold_m`.
    Away,
    /// Hand sits over `(u, v)` within `hover_threshold_m` but does not touch.
    Hover {
        /// Normalized horizontal coordinate on the surface.
        u: f64,
        /// Normalized vertical coordinate on the surface.
        v: f64,
        /// Distance from the surface plane in meters.
        distance_m: f64,
    },
    /// Hand makes contact with `(u, v)` within `touch_threshold_m`.
    Touch {
        /// Normalized horizontal coordinate on the surface.
        u: f64,
        /// Normalized vertical coordinate on the surface.
        v: f64,
        /// Distance from the surface plane in meters.
        distance_m: f64,
    },
}

/// Triangulate a hand/fingertip seen in two cameras and classify touch vs hover on `surface`.
pub fn classify_two_view_hand_touch(
    cam_a: &CameraPose,
    tip_a: Vec2,
    cam_b: &CameraPose,
    tip_b: Vec2,
    surface: &SurfacePlane3d,
    touch_threshold_m: f64,
    hover_threshold_m: f64,
) -> Option<TouchState> {
    let (pt, _residual) = triangulate_ray_pair(
        cam_a.origin,
        cam_a.ray(tip_a),
        cam_b.origin,
        cam_b.ray(tip_b),
    )?;
    let (u, v, signed_dist) = surface.project(pt);
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return Some(TouchState::Away);
    }
    let dist = signed_dist.abs();
    if dist <= touch_threshold_m {
        Some(TouchState::Touch {
            u,
            v,
            distance_m: dist,
        })
    } else if dist <= hover_threshold_m {
        Some(TouchState::Hover {
            u,
            v,
            distance_m: dist,
        })
    } else {
        Some(TouchState::Away)
    }
}

/// Edge-triggered cue latch bound to a mapped 3D surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchCueTrigger {
    /// Target surface identifier.
    pub surface_id: String,
    /// Cue identifier triggered on touch-down.
    pub cue_id: String,
    /// Latched while the hand remains in contact to prevent repeat triggers while held.
    pub engaged: bool,
}

impl TouchCueTrigger {
    /// Update latch state from `state` and return `Some(&self.cue_id)` on rising touch edge.
    pub fn update(&mut self, state: TouchState) -> Option<&str> {
        match state {
            TouchState::Touch { .. } => {
                if self.engaged {
                    None
                } else {
                    self.engaged = true;
                    Some(&self.cue_id)
                }
            }
            TouchState::Hover { .. } | TouchState::Away => {
                self.engaged = false;
                None
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn cam_px(pose: &CameraPose, world: [f64; 3]) -> Vec2 {
        let d = [
            world[0] - pose.origin[0],
            world[1] - pose.origin[1],
            world[2] - pose.origin[2],
        ];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let x = dot(d, pose.right);
        let y = dot(d, pose.down);
        let z = dot(d, pose.forward);
        Vec2::new(pose.fx * (x / z) + pose.cx, pose.fy * (y / z) + pose.cy)
    }

    #[test]
    fn touching_box_triggers_cue_while_hovering_in_front_does_not() {
        let cam_a = CameraPose {
            origin: [0.0, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 800.0,
            fy: 800.0,
            cx: 320.0,
            cy: 240.0,
            lens: None,
        };
        let cam_b = CameraPose {
            origin: [0.9, 0.0, 0.2],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 800.0,
            fy: 800.0,
            cx: 320.0,
            cy: 240.0,
            lens: None,
        };
        // Box front face centered at x = [-0.25..0.25], y = [-0.25..0.25], z = 2.0.
        let box_face = SurfacePlane3d {
            origin: [-0.25, -0.25, 2.0],
            normal: [0.0, 0.0, -1.0],
            u_axis: [1.0, 0.0, 0.0],
            v_axis: [0.0, 1.0, 0.0],
            width_m: 0.5,
            height_m: 0.5,
        };

        let mut latch = TouchCueTrigger {
            surface_id: "box-1".to_string(),
            cue_id: "cue-spark".to_string(),
            engaged: false,
        };

        // Case 1: Hand hovers 15 cm in front of the box along camera A's line of sight `(0, 0, 1.85)`.
        let hover_world = [0.0, 0.0, 1.85];
        let hover_state = classify_two_view_hand_touch(
            &cam_a,
            cam_px(&cam_a, hover_world),
            &cam_b,
            cam_px(&cam_b, hover_world),
            &box_face,
            DEFAULT_TOUCH_THRESHOLD_M,
            0.30,
        )
        .unwrap();
        assert!(
            matches!(hover_state, TouchState::Hover { .. }),
            "{hover_state:?}"
        );
        assert_eq!(latch.update(hover_state), None);

        // Case 2: Hand touches the box surface at `(0, 0, 2.0)`.
        let touch_world = [0.0, 0.0, 2.0];
        let touch_state = classify_two_view_hand_touch(
            &cam_a,
            cam_px(&cam_a, touch_world),
            &cam_b,
            cam_px(&cam_b, touch_world),
            &box_face,
            DEFAULT_TOUCH_THRESHOLD_M,
            0.30,
        )
        .unwrap();
        assert!(
            matches!(touch_state, TouchState::Touch { .. }),
            "{touch_state:?}"
        );
        assert_eq!(latch.update(touch_state), Some("cue-spark"));
        // Sustained contact stays latched without double-firing.
        assert_eq!(latch.update(touch_state), None);
    }
}
