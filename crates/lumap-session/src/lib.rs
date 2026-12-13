//! Headless session state, project editing, calibration, automation, and updater logic for lumap.

#![forbid(unsafe_code)]
// TODO(overhaul-p1-file-splits-lint-hygiene): split large modules and tighten lints cleanly.
#![allow(
    dead_code,
    unused_imports,
    unused_qualifications,
    clippy::pedantic,
    clippy::type_complexity,
    clippy::unwrap_used,
    missing_docs
)]

pub mod assistant;
pub mod assistant_loop;
pub mod assistant_tools;
pub mod autosave;
pub mod camera;
pub mod displays;
pub mod follow;
pub mod helpers;
pub mod lab;
pub mod levels;
pub mod mappings;
pub mod outline_surface;
pub mod pace;
pub mod recover;
pub mod resume;
pub mod room;
pub mod room_scan;
pub mod room_view;
pub mod scan;
pub mod settings;
pub mod square;
pub mod stage_kit;
pub mod startup_plan;
pub mod state;
pub mod update;
pub mod vision;
pub mod watchdog;

pub use displays::MonitorInfo;
pub use helpers::{
    apply_ffmpeg_path, monitor_at, physical_to_points, scene_for, scene_for_companion,
};
pub use lumap_sources::{ambient_sound, game_sfx, jukebox, recorder as record, showmaker};
pub use lumap_vision::walkaround;
pub use resume::{resume, Resumed};
pub use state::{AlignOp, Editor, Pending, Selection};
