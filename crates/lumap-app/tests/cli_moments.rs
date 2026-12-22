//! `lumap render --cue` and `--at`, and where `lumap validate` says a file goes wrong, run as a
//! real subprocess.

#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::{Path, PathBuf};

fn lumap() -> Command {
    let mut c = Command::cargo_bin("lumap").unwrap();
    c.env("RUST_LOG", "warn");
    c
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

/// A white wall that the first cue leaves lit for ten seconds; the second fades it out over
/// four and waits for GO before the third lights it again.
const TWO_LOOKS: &str = r#"
schema_version = 2

[[sources]]
id = "white"
kind = "solid"
color = [1.0, 1.0, 1.0, 1.0]

[[outputs]]
id = "main"
width = 64
height = 36

[[surfaces]]
id = "wall"
output = "main"
source = "white"

[[cues]]
id = "open"
name = "Opening"
follow_seconds = 10.0
[cues.values]
"/surface/wall/opacity" = 1.0

[[cues]]
id = "dim"
name = "Dim"
fade_seconds = 4.0
[cues.values]
"/surface/wall/opacity" = 0.0

[[cues]]
id = "again"
[cues.values]
"/surface/wall/opacity" = 1.0
"#;

/// `lumap render SHOW --software` with `more`, writing `out`.
fn render(show: &Path, out: &Path, more: &[&str]) -> Command {
    let mut c = lumap();
    c.args(["render", show.to_str().unwrap(), "--software"])
        .args(["--out", out.to_str().unwrap()])
        .args(more);
    c
}

/// The pixel of the picture at `x` across, half way down.
fn pixel(picture: &Path, x: u32) -> [u8; 3] {
    let picture = image::open(picture).unwrap().to_rgb8();
    picture.get_pixel(x, picture.height() / 2).0
}

#[test]
fn render_draws_the_cue_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let show = write(dir.path(), "show.lumap.toml", TWO_LOOKS);
    let out = dir.path().join("cue.png");
    // By its number, its id and its name.
    for (cue, lit) in [("1", true), ("2", false), ("dim", false), ("again", true)] {
        render(&show, &out, &["--cue", cue]).assert().success();
        let [red, ..] = pixel(&out, 32);
        assert_eq!(red > 250, lit, "cue {cue}: {red}");
        assert_eq!(red < 5, !lit, "cue {cue}: {red}");
    }
    render(&show, &out, &["--cue", "Dim"]).assert().success();
    assert!(pixel(&out, 32)[0] < 5);
}

#[test]
fn render_says_which_cues_there_are_and_takes_one_moment() {
    let dir = tempfile::tempdir().unwrap();
    let show = write(dir.path(), "show.lumap.toml", TWO_LOOKS);
    let out = dir.path().join("none.png");
    render(&show, &out, &["--cue", "9"])
        .assert()
        .code(2)
        .stderr(
            predicate::str::contains("there is no cue \"9\"")
                .and(predicate::str::contains("1 (Opening), 2 (Dim), 3 (again)")),
        );
    render(&show, &out, &["--cue", "1", "--at", "3"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be used with"));
    render(&show, &out, &["--at", "soon"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("expected seconds"));
    assert!(!out.exists(), "nothing was drawn");
}

#[test]
fn render_draws_the_second_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let show = write(dir.path(), "show.lumap.toml", TWO_LOOKS);
    let out = dir.path().join("at.png");
    render(&show, &out, &["--at", "5"])
        .assert()
        .success()
        .stderr(predicate::str::contains("waits for GO").not());
    assert!(pixel(&out, 32)[0] > 250, "the first cue is up");
    render(&show, &out, &["--at", "12"]).assert().success();
    let [red, ..] = pixel(&out, 32);
    assert!((20..=235).contains(&red), "half way down its fade: {red}");
    render(&show, &out, &["--at", "60"])
        .assert()
        .success()
        .stderr(predicate::str::contains("waits for GO at cue 2 (Dim)"));
    assert!(pixel(&out, 32)[0] < 5, "nobody presses GO in a render");
}

#[test]
fn render_moves_the_looks_on_to_the_second_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let show = write(
        dir.path(),
        "hues.lumap.toml",
        "schema_version = 2\n\
         [[sources]]\nid = \"hues\"\nkind = \"generator\"\npattern = \"color_cycle\"\n\
         [[outputs]]\nid = \"main\"\nwidth = 64\nheight = 36\n\
         [[surfaces]]\nid = \"wall\"\noutput = \"main\"\nsource = \"hues\"\n",
    );
    let out = dir.path().join("hues.png");
    render(&show, &out, &["--at", "0"]).assert().success();
    let [red, _, blue] = pixel(&out, 1);
    assert!(red > 200 && blue < 60, "it starts red: {red} {blue}");
    // Its hues go round once in ten seconds, so half way round after five.
    render(&show, &out, &["--at", "5"]).assert().success();
    let [red, _, blue] = pixel(&out, 1);
    assert!(red < 60 && blue > 200, "then cyan: {red} {blue}");
}

/// `lumap validate` of `text`: what it says on stderr, after the exit code 2 it must end with.
fn refused(text: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "broken.lumap.toml", text);
    let ended = lumap()
        .args(["validate", path.to_str().unwrap()])
        .assert()
        .code(2);
    String::from_utf8_lossy(&ended.get_output().stderr).into_owned()
}

const WRONG_VALUE: &str = "schema_version = 2\n\n[[surfaces]]\nid = \"wall\"\noutput = \"o\"\n\
                           source = \"s\"\nopacity = \"high\"\n";

#[test]
fn validate_says_the_line_and_column_that_stop_a_file() {
    // No value after the equals sign.
    let said = refused("schema_version = 2\nname =\n");
    assert!(said.contains("broken.lumap.toml:2:"), "{said}");
    let said = refused(WRONG_VALUE);
    assert!(
        said.contains("broken.lumap.toml:7:11: surfaces.opacity must be a number, not string"),
        "{said}"
    );
    assert!(!said.contains("high"), "the value is not quoted: {said}");
}

#[test]
fn validate_json_prints_one_object_for_each_thing_found() {
    let dir = tempfile::tempdir().unwrap();
    let found = |name: &str, text: &str, code: i32| -> Vec<serde_json::Value> {
        let path = write(dir.path(), name, text);
        let ended = lumap()
            .args(["validate", path.to_str().unwrap(), "--json"])
            .assert()
            .code(code);
        String::from_utf8_lossy(&ended.get_output().stdout)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    };
    let stopped = found("value.lumap.toml", WRONG_VALUE, 2);
    assert_eq!(stopped.len(), 1, "{stopped:?}");
    assert_eq!(stopped[0]["severity"], "error");
    assert_eq!(stopped[0]["line"], 7);
    assert_eq!(stopped[0]["column"], 11);
    assert_eq!(stopped[0]["field"], "surfaces.opacity");
    // It opens, but a surface names a projector and content that are not there.
    let ghosts = found(
        "ghosts.lumap.toml",
        "schema_version = 2\n[[surfaces]]\nid = \"s\"\noutput = \"ghost\"\nsource = \"ghost\"\n",
        1,
    );
    let errors = ghosts.iter().filter(|f| f["severity"] == "error").count();
    assert_eq!(errors, 2, "{ghosts:?}");
    assert!(ghosts.iter().all(|f| f["line"].is_null()), "{ghosts:?}");
    assert_eq!(found("sound.lumap.toml", TWO_LOOKS, 0).len(), 0);
}
