//! `lumap render` of a show with a dome or strip lights that only the running app draws.
#![allow(clippy::unwrap_used)]

use assert_cmd::Command;

/// A show as lumap saved it before: a dome (white) and strip lights (warm), each added over
/// the whole of an empty projector.
const OLD_SHOW: &str = r#"schema_version = 2

[[outputs]]
id = "wall"
width = 160
height = 90

[[sources]]
id = "dome"
kind = "solid"
color = [1.0, 1.0, 1.0, 1.0]

[[sources]]
id = "strip"
kind = "solid"
color = [1.0, 0.82, 0.58, 1.0]

[[surfaces]]
id = "over"
output = "wall"
source = "dome"
blend_mode = "add"

[[surfaces]]
id = "behind"
output = "wall"
source = "strip"
blend_mode = "add"

[snow_dome.dome]
object = "mug"

[hidden_strip_lights.strip]
target_surface = "shelf"
"#;

#[test]
fn a_dome_saved_white_renders_a_black_wall() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("old.lumap.toml");
    let out = dir.path().join("wall.png");
    std::fs::write(&show, OLD_SHOW).unwrap();
    Command::cargo_bin("lumap")
        .unwrap()
        .args(["render", show.to_str().unwrap(), "--software", "--out"])
        .arg(&out)
        .assert()
        .success();
    let wall = image::open(&out).unwrap().to_rgb8();
    assert_eq!(wall.dimensions(), (160, 90));
    assert!(wall.pixels().all(|p| p.0 == [0, 0, 0]), "the wall is black");
}
