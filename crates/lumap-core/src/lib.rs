//! Pure, GPU-free foundations of the lumap projection mapper.
//!
//! Everything here is deterministic and runs on any platform, which is what lets the
//! geometry, blending and project format be tested exhaustively without a window or a GPU.
//! The crate is organised bottom-up:
//!
//! - [`geom`]: vectors, 3×3 matrices and homographies.
//! - [`warp`]: corner-pin quads and bicubic Bezier meshes that tessellate to [`warp::WarpMesh`].
//! - [`blend`]: soft-edge blending curves for overlapping projectors.
//! - [`mask`]: feathered polygon masks.
//! - [`params`]: typed parameter addresses shared by the editor, OSC and tests.
//! - [`cues`]: stored looks, the crossfade engine between them and lists that run themselves.
//! - [`timeline`]: changing one cue of such a list while the others keep their times.
//! - [`soundtrack`]: the songs a show plays along its cue list, and when each one sounds.
//! - [`autoshow`]: a whole show made from the surfaces and, when there is music, its bars.
//! - [`beatmap`]: what was heard in the songs, kept so the show can be made again.
//! - [`made`]: the one saved form of a look, effect, mask, game or Wall app somebody made.
//! - [`camlearn`]: teaching the camera which zone or sign of the hand drives a parameter.
//! - [`camview`]: the camera's picture cropped, turned and flipped upright.
//! - [`midimap`]: MIDI messages mapped onto parameter addresses.
//! - [`library`]: what is on the Library's shelves, and which kind each thing is.
//! - [`mapping`]: reusable projector placements, surface warps, masks and scans ("room spots").
//! - [`project`]: the versioned, plain-text project file.
//! - [`room_clock`]: what time it is in the room, and every minute that has passed, once.
//! - [`terms`]: the one list of named things (`docs/terms.json`) every screen explains from.
//! - [`undo`]: command history with drag coalescing.

#![forbid(unsafe_code)]

pub mod ambient;
pub mod ambient_snapshots;
pub mod arcade;
pub mod arrow_nudge;
pub mod autoshow;
pub mod beatmap;
pub mod bedside_dock;
pub mod behind_door;
pub mod blend;
pub mod borrow_colour;
pub mod bumped_pieces;
pub mod cam_blackout;
pub mod camera_ask_first;
pub mod camera_backoff;
pub mod camera_gap_night;
pub mod camera_off_restart;
pub mod camera_recording_truth;
pub mod camera_speed;
pub mod camera_startup_role;
pub mod camlearn;
pub mod cammap;
pub mod camview;
pub mod cast_cleanup;
pub mod cast_rules;
pub mod change_part_keep;
pub mod cli_speech;
pub mod clock_aside;
pub mod clock_hour_moment;
pub mod color;
pub mod command;
pub mod companion;
pub mod companion_ears;
pub mod companion_hush;
pub mod companion_kit;
pub mod companion_maker;
pub mod companion_talk_choice;
pub mod companion_view_consent;
pub mod copilot_memory;
pub mod couch_input;
pub mod creature_roads;
pub mod crypto;
pub mod cues;
pub mod cues_fast_edit;
pub mod curve_shape_keep;
pub mod cut_plan;
pub mod danger_palette;
pub mod endless_canvas;
pub mod error_next_step;
pub mod everyone_colour;
pub mod feed;
pub mod filmed_show;
pub mod first_light_back;
pub mod flight;
pub mod focus;
pub mod focus_duration;
pub mod follower;
pub mod friends_guard;
pub mod fx_library_items;
pub mod game;
pub mod game_auto_hands;
pub mod game_family_safety;
pub mod game_hold_shape;
pub mod game_join_screen;
pub mod game_kit_starter;
pub mod game_launcher;
pub mod game_port_consent;
pub mod game_restart_hold;
pub mod game_warp;
pub mod geom;
pub mod glass_ball;
pub mod haptics;
pub mod illusion;
pub mod inset;
pub mod lamps;
pub mod last_light;
pub mod levels;
pub mod library;
pub mod light_bridge;
pub mod lock_guard;
pub mod looks;
pub mod made;
pub mod make_by_saying;
pub mod mapping;
pub mod mask;
pub mod memory_pins;
pub mod mic_status;
pub mod midimap;
pub mod missing_content_mark;
pub mod night;
pub mod notice_manners;
pub mod optics;
pub mod own_app;
pub mod pad_pointer;
pub mod params;
pub mod pet;
pub mod pet_life;
pub mod piece_audio;
pub mod playlist;
pub mod presence;
pub mod private_parts;
pub mod project;
pub mod quick_pair;
pub mod quiet;
pub mod recording_consent;
pub mod room_clock;
pub mod room_show;
pub mod room_sound;
pub mod rules;
pub mod screens_privacy;
pub mod serde_util;
pub mod shell_deferral;
pub mod shortcuts;
pub mod show_clock;
pub mod sighting_display;
pub mod sketchpad;
pub mod slow_looks;
pub mod smart_home;
pub mod snap_release;
pub mod snow_dome;
pub mod song_parts;
pub mod soundtrack;
pub mod spatial_grab;
pub mod spatial_menu;
pub mod stand_in;
pub mod story_pack;
pub mod story_show;
pub mod style_pack;
pub mod sun;
pub mod surface_part;
pub mod terms;
pub mod tile_remix;
pub mod timeline;
pub mod undo;
pub mod wake_dimmed;
pub mod warp;
pub mod web_page;
pub mod widget_controls;
pub mod widget_file_consent;
pub mod words;

pub use geom::{Homography, Mat3, Vec2};
pub use mapping::Mapping;
pub use project::Project;
