//! The four steps' own panels. Each step lives in its own module; the shell decides which
//! one is on screen.

pub mod ambient;
pub mod ambient_inspectors;
mod ambient_sections;
pub mod ambient_widgets;
pub mod camera;
mod companion_canvas;
pub mod companion_ui;
mod companion_vision;
pub mod content;
mod content_drop;
mod content_features;
mod content_previews;
mod content_widgets;
pub mod controllers;
pub mod game;
pub mod gamepad_ui;
pub mod lamp_ui;
pub mod map;
mod map_actions;
mod map_inspector;
pub mod map_views;
pub mod now_playing;
pub mod playlist;
pub mod record;
pub mod room;
pub mod roomview;
mod rules_actions;
mod rules_pickers;
pub mod rules_ui;
pub mod setup;
mod setup_checks;
pub mod show;
pub mod soundtrack;
pub mod status;
pub mod turn;
pub mod watch;
