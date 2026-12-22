//! Camera calibration helpers: room vanishing directions from straight edges, how much of the
//! room a scan can know, and the focal length from a turn of the camera.

pub mod directions;
pub mod focal;
mod lines;
pub mod trust;
