//! Rendering for lumap: one scene description, two renderers.
//!
//! [`scene`] turns a project output into a flat list of draws. [`software`] rasterises that
//! scene on the CPU in `f64`: slow, exact and platform-independent, so it is the oracle the
//! golden images are made from. [`gpu`] renders the same scene with wgpu for real-time output,
//! and the tests prove it matches the oracle within a tight tolerance. [`compare`] holds the
//! image-difference metrics those tests use. [`room`] reads the scans a room view draws
//! through, for `lumap render` and the tests. [`focus`] blurs a rendered preview the way the
//! projector's measured focus will: a preview for the editor, never part of the oracle.
//! [`limiter`] is the last step before a projector: no more than three flashes a second.

#![forbid(unsafe_code)]

pub mod compare;
pub mod focus;
pub mod gpu;
mod gpu_cache;
mod gpu_context;
mod gpu_draw;
pub mod gpu_read;
pub mod limiter;
pub mod mask_raster;
pub mod room;
pub mod scene;
pub mod sketch_overlay;
pub mod software;
pub mod source_fit;
pub mod tile;
pub mod wall_sim;

pub use image::RgbaImage;
pub use scene::{Scene, SceneError};
