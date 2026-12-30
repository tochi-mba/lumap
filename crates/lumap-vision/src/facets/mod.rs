//! The faces of a room from a scan.
//!
//! - [`Planes`]: every flat face, from the readings alone, and [`Planes::carries`], which plane
//!   a place is on, also where the camera read nothing there.
//! - [`segment`] and [`segment_with_planes`]: patches of one colour on the photo.
mod bent;
mod border;
mod carry;
mod cells;
mod colour;
mod crossing;
mod grow;
pub mod joins;
mod moments;
mod planes;
#[cfg(test)]
mod planes_tests;
mod readings;
mod settle;
mod sides;

pub use carry::{Borrowed, Carried};
pub use colour::{
    fit_plane_pairs, segment, segment_with_planes, to_room_model, Facet, FacetPlane, FacetSettings,
};
pub use planes::{BentPart, CellLabel, Crossing, FlatFace, FlatPlane, Planes};

/// Planar homography fit measured from valid correspondences inside a facet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneFit {
    /// Row-major 3x3 homography mapping camera pixels to projector pixels.
    pub map: [f64; 9],
    /// RMS reprojection residual in projector pixels across plane inliers.
    pub error_px: f64,
    /// Number of valid correspondence readings inside the facet.
    pub readings: usize,
    /// Share (`0..=1`) of sampled readings fitting this plane.
    pub share_fitting: f64,
    /// Real planar fit quality (`0..=1`) combining inlier share and residual error.
    pub flat: f64,
}
