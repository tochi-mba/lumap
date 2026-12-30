//! Headless session state, project editing, calibration, automation, and updater logic for lumap.

#![forbid(unsafe_code)]

pub mod assistant;
pub mod assistant_anthropic;
pub mod assistant_bus;
pub mod assistant_companion;
pub mod assistant_day;
pub mod assistant_errors;
pub mod assistant_eval;
pub mod assistant_loop;
pub mod assistant_native;
pub mod assistant_notes;
pub mod assistant_prices;
pub mod assistant_request_size;
pub mod assistant_tools;
pub mod assistant_undo;
pub mod atomic_write;
pub mod autosave;
pub mod beam;
pub mod borrow_ring;
pub mod brought_media;
pub mod camera;
pub mod consents;
pub mod disk_writer;
pub mod displays;
pub mod eyes;
pub mod film_camera;
pub mod film_try;
pub mod first_light;
pub mod fit_surfaces;
pub mod flight;
pub mod folders;
pub mod follow;
pub mod hand_look;
pub mod hand_point;
pub mod hand_shutter;
pub mod hand_sight;
pub mod hand_watch;
pub mod helpers;
pub mod kinect_settings;
pub mod lab;
pub mod last_light_room;
pub mod levels;
pub mod mappings;
pub mod missed;
pub mod outline_surface;
pub mod pace;
pub mod pack;
pub mod party;
pub mod plain_words;
pub mod pulse;
pub mod recover;
pub mod resume;
pub mod resume_note;
pub mod room;
pub mod room_ear;
pub mod room_lights;
pub mod room_river;
pub mod room_scan;
#[cfg(any(test, feature = "test-sandbox"))]
pub mod room_stage;
pub mod room_view;
pub mod scan;
pub mod settings;
pub mod sighting;
pub mod sleep_hours;
pub mod square;
pub mod stage_kit;
pub mod startup_plan;
pub mod state;
pub mod this_computer;
pub mod update;
pub mod versions;
pub mod vision;
pub mod vision_people;
pub mod watchdog;

pub use displays::MonitorInfo;
pub use helpers::{
    apply_ffmpeg_path, monitor_at, physical_to_points, scene_for, scene_for_companion,
    screen_scene_for,
};
pub use lumap_sources::{ambient_sound, game_sfx, jukebox, recorder as record, showmaker};
pub use lumap_vision::walkaround;
pub use resume::{resume, Resumed};
pub use state::{AlignOp, Editor, Pending, Selection};
