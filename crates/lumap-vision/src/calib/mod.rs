//! Camera calibration helpers: room vanishing directions from straight edges, and how much of
//! the room a scan can know.

pub mod directions;
pub mod focal;
mod lines;
pub mod polish;
pub mod size;
pub mod trust;
pub mod upgrade;
