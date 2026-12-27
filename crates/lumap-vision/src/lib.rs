//! Computer vision for lumap: structured-light scans of the room, finding surfaces on the
//! wall, tracking lights, hands, motion and shadows, and the room effects drawn from them.
//! Pure and deterministic: no camera, no threads, no I/O; the app feeds images in.

#![forbid(unsafe_code)]

pub mod align;
pub mod ambient_lint;
pub mod calib;
pub mod careful;
pub mod carry_tags;
pub mod closeup;
pub mod correspondence;
pub mod cutout;
pub mod depth;
pub mod depth_input;
pub mod doubt;
pub mod drawn_walker;
pub mod expect;
pub mod exposure;
pub mod facets;
pub mod fake_hand;
pub mod fake_people;
pub mod features;
pub mod feed;
pub mod find;
pub mod focus;
pub mod follow;
pub mod framing;
pub mod gaps;
pub mod gestures;
pub mod glare;
pub mod graycode;
pub mod hand_lead;
mod hand_places;
pub mod hand_track;
#[cfg(feature = "hands")]
pub mod hands;
pub mod homography;
pub mod image;
pub mod in_the_light;
pub mod ir_detect;
pub mod lens;
pub mod letters;
pub mod many_eyes;
pub mod merge;
pub mod motion;
pub mod next_look;
pub mod next_place;
pub mod objects;
pub mod one_more_look;
pub mod outline;
pub mod overlap;
pub mod paint;
pub mod photo;
pub mod physics;
pub mod placed;
pub mod planes;
pub mod pointer;
pub mod proof_code;
pub mod proof_pass;
pub mod proven_score;
pub mod reach;
pub mod reading_error;
pub mod realign;
pub mod room_features;
pub mod room_fields;
pub mod room_fx;
pub mod room_model;
pub mod room_view;
pub mod scan_bench;
pub mod scan_verdict;
pub mod screen;
pub mod second_pass;
pub mod shadow;
pub mod shadow_moment;
pub mod shadowplay;
pub mod shift;
pub mod side;
pub mod side_snap;
pub mod sides;
pub mod sighting;
pub mod sign_guard;
pub mod snap;
pub mod spots;
pub mod square;
mod stereo_fit;
pub mod stereo_pose;
pub mod studio;
mod swipe;
pub mod tags;
pub mod testroom;
pub mod touch;
pub mod trace;
pub mod trouble;
pub mod unreached;
pub mod walkaround;
pub mod walkaround_sample;
pub mod wall_lint;
pub mod wand;

#[cfg(test)]
mod pixel_rule_tests;

pub use image::{Gray, Rgba};
