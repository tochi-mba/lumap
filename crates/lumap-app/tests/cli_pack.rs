//! `lumap pack`: the packed show opens from another folder with everything it plays.

#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;

fn lumap() -> Command {
    Command::cargo_bin("lumap").unwrap()
}

/// A show in `dir`/home whose surface shows a red picture from `dir`/elsewhere. `more` is put
/// at its end.
fn show(dir: &Path, more: &str) -> String {
    let (home, elsewhere) = (dir.join("home"), dir.join("elsewhere"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    let photo = elsewhere.join("red.png");
    image::RgbImage::from_pixel(8, 8, image::Rgb([255, 0, 0]))
        .save(&photo)
        .unwrap();
    let file = home.join("gala.lumap.toml");
    let text = format!(
        "schema_version = 2\nname = \"Gala\"\n\n[[outputs]]\nid = \"o\"\nwidth = 64\nheight = 36\n\n\
         [[sources]]\nid = \"red\"\nkind = \"image\"\npath = '{}'\n\n\
         [[surfaces]]\nid = \"s\"\noutput = \"o\"\nsource = \"red\"\n{more}",
        photo.display()
    );
    std::fs::write(&file, text).unwrap();
    file.to_str().unwrap().to_string()
}

#[test]
fn a_packed_show_plays_from_another_folder() {
    let dir = tempfile::tempdir().unwrap();
    let file = show(dir.path(), "");
    let before = std::fs::read(&file).unwrap();
    let out = dir.path().join("pack");
    let to = out.to_str().unwrap();
    lumap()
        .args(["pack", &file, "--out", to])
        .assert()
        .success()
        .stdout(predicate::str::contains("Gala: 2 files, ").and(predicate::str::contains(to)));
    assert_eq!(std::fs::read(&file).unwrap(), before);

    // A second time over it: refused, and the pack is as it was.
    std::fs::write(out.join("mine.txt"), "mine").unwrap();
    lumap()
        .args(["pack", &file, "-o", to])
        .assert()
        .failure()
        .stderr(predicate::str::contains("something at"));
    assert!(out.join("mine.txt").is_file());

    // On the other computer nothing of this one is there.
    let other = tempfile::tempdir().unwrap();
    let sent = other.path().join("sent");
    for part in ["", "media"] {
        std::fs::create_dir_all(sent.join(part)).unwrap();
    }
    for part in ["gala.lumap.toml", "media/red.png"] {
        std::fs::copy(out.join(part), sent.join(part)).unwrap();
    }
    drop(dir);
    let sent = sent.join("gala.lumap.toml");
    let png = other.path().join("o.png");
    lumap()
        .args(["render", sent.to_str().unwrap(), "--software"])
        .args(["--out", png.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicate::str::contains("warning").not());
    let middle = *image::open(png).unwrap().to_rgb8().get_pixel(32, 18);
    assert!(middle[0] > 200 && middle[1] < 40, "{middle:?} is not red");
}

#[test]
fn a_missing_film_stops_the_pack_unless_it_may_be_missing() {
    let dir = tempfile::tempdir().unwrap();
    let film = "\n[[sources]]\nid = \"film\"\nkind = \"video\"\npath = \"holiday.mp4\"\n";
    let file = show(dir.path(), film);
    let out = dir.path().join("pack");
    let pack = |more: &[&str]| {
        lumap()
            .args(["pack", &file, "--out", out.to_str().unwrap()])
            .args(more)
            .assert()
    };
    pack(&[])
        .code(1)
        .stdout(predicate::str::contains("holiday.mp4 (not found)"));
    assert!(!out.exists());
    pack(&["--allow-missing"])
        .success()
        .stdout(predicate::str::contains("holiday.mp4 (not found)"));
    assert!(out.join("media/red.png").is_file());
}
