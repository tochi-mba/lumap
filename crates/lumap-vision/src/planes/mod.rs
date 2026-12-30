//! Three-number plane fitting with optional parent beliefs, covariance propagation, honest
//! doubt flags (`planes-with-three-numbers`), and joint multi-plane relation solving
//! (`one-solve-for-the-whole-room`).

pub mod fit;
pub mod relations;
pub mod solve;

pub use fit::{
    fit_plane_three_numbers, honest_plane_doubt, plane_cov, residual_px, Plane3, PlaneDoubt,
    PlaneFitResult, PlanePrior, PlaneReading,
};
pub use relations::{
    normal_angle_deg, plain_label, propose_relations, upright_error_deg, PlaneRelation,
    RelationConfig, RelationDecision, RelationKind, DEFAULT_ANGLE_SIGMA_DEG,
    DEFAULT_EQUAL_DEPTH_TOL, DEFAULT_MAX_LIGHT_MOVE_PX, DEFAULT_MAX_SCORE_RISE,
    DEFAULT_PROPOSE_EXTRA_DEG, DEFAULT_PROPOSE_SIGMA_MULT, DEFAULT_SAME_PLANE_TOL,
};
pub use solve::{
    solve_planes, CreaseConstraint, PlaneNode, PlaneSolveResult, CREASE_EDGE_SIGMA_PX,
    FINAL_ROUNDS, MAX_SOLVED_PLANES,
};
