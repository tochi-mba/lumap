//! Three-number plane fitting with optional parent beliefs, covariance propagation, and honest
//! doubt flags (`planes-with-three-numbers`).

pub mod fit;

pub use fit::{
    fit_plane_three_numbers, honest_plane_doubt, plane_cov, residual_px, Plane3, PlaneDoubt,
    PlaneFitResult, PlanePrior, PlaneReading,
};
