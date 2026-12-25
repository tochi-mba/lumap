//! Outgoing Vision OSC addresses that lumap sends to a game (Game Mode, port 9001 at first).

use super::{command, Osc};

/// What lumap sends to a game (Vision OSC), on the port Game Mode names, 9001 at first.
pub const VISION_OSC: &[Osc] = &[
    command(
        "/lumap/zone/<id>",
        "Movement or presence in a camera zone",
        "0 to 1",
        "/lumap/zone/door 0.8",
    ),
    command(
        "/lumap/stage/point/0",
        "A light the camera sees, where it is on the stage, as in `stage.json`",
        "across and down the stage, strength, each 0 to 1, and 1 while it is seen (0 once when it is gone)",
        "/lumap/stage/point/0 0.42 0.61 0.9 1",
    ),
    command(
        "/lumap/stage/hand/<n>",
        "Tracked hand n (0 to 11), where it is on the stage, as in stage.json",
        "x, y (0 to 1), pinch (0 or 1), seen (1 while seen, 0 once when gone), depth z_m (0 if 2D), confidence (0 to 1)",
        "/lumap/stage/hand/0 0.42 0.61 0 1 0.0 0.95",
    ),
    command(
        "/lumap/stage/touch/<id>",
        "Somebody staying in a camera zone, sent as a touch at the middle of the stage (x and y are 0.5)",
        "x, y (0 to 1), depth_m_or_strength, touching (1 while touching, 0 once when released)",
        "/lumap/stage/touch/door 0.50 0.50 0.8 1",
    ),
    command(
        "/lumap/stage/viewer/0",
        "Planned, not sent yet: a viewer's eye position and head aim from a depth sensor",
        "x, y, z, yaw, pitch (radians), seen (1 while tracked, 0 once when lost)",
        "/lumap/stage/viewer/0 0.0 1.4 2.2 0.05 -0.10 1",
    ),
    command(
        "/lumap/stage/pointer/<n>",
        "Gyro controller pointer n (0 to 7) on the stage with trigger state and player lightbar colour",
        "x, y (0 to 1), aiming (1 or 0), trigger (1 or 0), r, g, b (0 to 1)",
        "/lumap/stage/pointer/0 0.50 0.45 1 1 0.91 0.44 0.17",
    ),
    command(
        "/lumap/stage/audio/beat",
        "The beat of the song that plays, when lumap has listened to that song",
        "1 on the beat, down to 0 in a quarter of a second",
        "/lumap/stage/audio/beat 0.8",
    ),
    command(
        "/lumap/stage/audio/energy",
        "How loud the show's songs or the ambient sound are now",
        "0 to 1",
        "/lumap/stage/audio/energy 0.6",
    ),
    command(
        "/lumap/stage/audio/bands",
        "How loud the low, middle and high notes are now",
        "low, middle, high, each 0 to 1",
        "/lumap/stage/audio/bands 0.8 0.5 0.3",
    ),
    command(
        "/lumap/player/<seat>/here",
        "A controller took that player's seat, or left it",
        "1 or 0",
        "/lumap/player/2/here 1",
    ),
    command(
        "/lumap/player/<seat>/colour",
        "That player's colour",
        "red, green, blue, each 0 to 1",
        "/lumap/player/1/colour 0.91 0.44 0.17",
    ),
    command(
        "/lumap/player/<seat>/move",
        "Their left stick, when it changes",
        "across and up, each -1 to 1",
        "/lumap/player/2/move 0.5 -1",
    ),
    command(
        "/lumap/player/<seat>/press",
        "Their Cross (A)",
        "1 or 0",
        "/lumap/player/2/press 1",
    ),
    command(
        "/lumap/hello",
        "Once a second; answer with `/game/hello` on lumap's own port",
        "1",
        "/lumap/hello 1",
    ),
    command(
        "/lumap/point/0",
        "The brightest moving spot the camera sees, such as a torch",
        "across and down the camera's picture, and strength, each 0 to 1",
        "/lumap/point/0 0.42 0.61 0.9",
    ),
    command(
        "/lumap/hand/<n>",
        "Tracked hand n (0 to 11) in the camera's picture; first 3 numbers match /lumap/hand/0",
        "x, y (0 to 1), pinch (0 or 1), seen (0 or 1), depth z_m (0 if 2D), confidence (0 to 1)",
        "/lumap/hand/0 0.42 0.61 1 1 0.0 0.95",
    ),
    command(
        "/lumap/stage/body/<id>/joint/<idx>",
        "Planned, not sent yet: a skeleton joint from a depth sensor such as a Kinect",
        "x, y, z_m, confidence (0 to 1)",
        "/lumap/stage/body/0/joint/11 0.52 0.44 1.85 1.0",
    ),
    command(
        "/lumap/gamepad/steer",
        "The phone game pad's stick",
        "-1 to 1",
        "/lumap/gamepad/steer -0.4",
    ),
    command(
        "/lumap/gamepad/pointer",
        "Where a finger is across the phone game pad",
        "0 to 1",
        "/lumap/gamepad/pointer 0.5",
    ),
    command(
        "/lumap/gamepad/launch",
        "The phone game pad's launch button",
        "1",
        "/lumap/gamepad/launch 1",
    ),
    command(
        "/lumap/gamepad/restart",
        "The phone game pad's restart button",
        "1",
        "/lumap/gamepad/restart 1",
    ),
];
