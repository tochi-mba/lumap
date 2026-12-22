//! The Shelf's films, made through the same door as `cargo xtask shelf-film`: its size, length,
//! number of pictures, weight, and how often it flashes.

#![cfg(feature = "test-sandbox")]
#![allow(clippy::unwrap_used, clippy::print_stderr)]

#[path = "../examples/shelf_film/film.rs"]
mod film;
#[path = "../examples/shelf_film/flash.rs"]
mod flash;
#[path = "../examples/shelf_film/wall.rs"]
mod wall;

use lumap_sources::record::{Codec, Ffmpeg};
use lumap_sources::video::{probe, Tools};
use lumap_sources::Frame;
use std::process::Command;
use wall::Picture;

/// Runs the command with `args`, and gives the lines it said.
fn run(args: &[&str]) -> anyhow::Result<Vec<String>> {
    let mut said = Vec::new();
    film::run(args.iter().map(|a| (*a).to_string()), &mut |line| {
        said.push(line);
    })?;
    Ok(said)
}

/// The real tools, or `None` where a missing `ffmpeg` is allowed. Films are made with x264,
/// which the LGPL ffmpeg lumap ships (and CI's Windows job tests with) does not have.
fn tools() -> Option<Tools> {
    let tools = Tools::from_env();
    if !tools.available() {
        assert!(
            std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
            "LUMAP_REQUIRE_FFMPEG set but ffmpeg is missing"
        );
        eprintln!("skipping: ffmpeg not available");
        return None;
    }
    if Ffmpeg::new(tools.clone()).codec() != Ok(Codec::X264) {
        eprintln!("skipping: this ffmpeg has no libx264");
        return None;
    }
    Some(tools)
}

#[test]
fn a_two_second_film_of_a_room_effect_is_the_size_length_and_weight_it_should_be() {
    let Some(tools) = tools() else { return };
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("my-lights");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("thing.toml"),
        "name = \"My lights\"\nversion = \"1.2\"\n\n[film]\neffect = \"fireflies\"\nfrom = 1\n",
    )
    .unwrap();
    let shelf = dir.path().to_str().unwrap();
    let said = run(&["my-lights", "--shelf", shelf, "--seconds", "2"]).unwrap();
    assert_eq!(said.len(), 1, "{said:?}");

    let clip = home.join("clip.mp4");
    let info = probe(&tools, &clip).unwrap();
    assert_eq!((info.width, info.height), film::SIZE);
    // Counted by decoding it, not read from its label.
    let counted = Command::new(&tools.ffprobe)
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args(["-show_entries", "stream=nb_read_frames,duration"])
        .args(["-of", "default=noprint_wrappers=1"])
        .arg(&clip)
        .output()
        .unwrap();
    let counted = String::from_utf8_lossy(&counted.stdout).to_string();
    assert!(counted.contains("nb_read_frames=60"), "{counted}");
    assert!(counted.contains("duration=2.000"), "{counted}");
    let weight = |file: &str| std::fs::metadata(home.join(file)).unwrap().len() as usize;
    assert!(weight("clip.mp4") <= film::CLIP_MOST);
    assert!(weight("poster.jpg") <= film::POSTER_MOST);
    let still = image::open(home.join("poster.jpg")).unwrap();
    assert_eq!((still.width(), still.height()), film::SIZE);

    let note = std::fs::read_to_string(home.join("film.json")).unwrap();
    let note: serde_json::Value = serde_json::from_str(&note).unwrap();
    assert_eq!(note["version"], "1.2");
    assert_eq!(note["frames"], 60);
    assert_eq!(note["flashes"], false, "{note}");
}

#[test]
fn what_cannot_be_filmed_is_refused_by_name_and_leaves_no_film() {
    let dir = tempfile::tempdir().unwrap();
    let shelf = dir.path().to_str().unwrap();
    let home = dir.path().join("glow");
    std::fs::create_dir_all(&home).unwrap();
    for (words, why) in [
        ("[film]\neffect = \"fireflies\"\n", "no version"),
        (
            "version = \"1\"\n[film]\neffect = \"nothing_like_it\"\n",
            "nothing_like_it",
        ),
        (
            "version = \"1\"\n[film]\neffect = \"fireflies\"\nlook = \"Plasma\"\n",
            "keep one",
        ),
        (
            "version = \"1\"\n[film]\nlook = \"Plasma\"\nseconds = 60\n",
            "6 to 12",
        ),
        ("version = \"1\"\n", "nothing built in"),
    ] {
        std::fs::write(home.join("thing.toml"), words).unwrap();
        let said = run(&["--all", "--shelf", shelf]).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
        assert!(!home.join("film.json").exists());
        assert!(!home.join("clip.mp4").exists());
    }
    // One that is not on the Shelf needs to be told where its film goes.
    let said = run(&["fireflies", "--shelf", shelf]).unwrap_err();
    assert!(said.to_string().contains("--out"), "{said}");
    // A name is a name, never a way out of the folder.
    assert!(run(&["../glow", "--shelf", shelf]).is_err());
}

/// A film of `count` pictures all one grey, `level` of picture `i` out of 255.
fn greys(count: usize, level: impl Fn(usize) -> u8) -> Vec<Vec<f64>> {
    (0..count)
        .map(|i| {
            let v = level(i);
            flash::places(&Picture::of(&Frame::solid(32, 32, [v, v, v, 255])))
        })
        .collect()
}

#[test]
fn flashes_are_counted_as_the_built_in_looks_are_and_across_the_loop() {
    assert_eq!(flash::a_second(&greys(60, |_| 200), 30), 0);
    // Lit three pictures, dark three: five times a second.
    let fast = flash::a_second(&greys(60, |i| if i % 6 < 3 { 255 } else { 0 }), 30);
    assert!(fast > 3, "{fast}");
    let slow = flash::a_second(&greys(60, |i| if i % 30 < 15 { 255 } else { 0 }), 30);
    assert!((1..=3).contains(&slow), "{slow}");
    // Dark at its start and lit at its end: one flash, that only the loop shows.
    let turned = flash::a_second(&greys(60, |i| if i < 10 { 0 } else { 255 }), 30);
    assert_eq!(turned, 1);
}

#[test]
fn the_projector_lights_its_wall_and_the_person_shades_it() {
    let room = wall::Room::new(160, 90);
    let show = |v: u8| Picture::of(&Frame::solid(16, 9, [v, v, v, 255]));
    let light = |f: &Frame| f.rgba.iter().map(|v| u64::from(*v)).sum::<u64>();
    let (dark, lit) = (
        room.picture(&show(0), 0.0, 8.0),
        room.picture(&show(255), 0.0, 8.0),
    );
    // The middle of the wall takes the light; the door, off to the left, takes none.
    assert!(lit.pixel(80, 40)[0] > dark.pixel(80, 40)[0] + 100);
    assert_eq!(lit.pixel(8, 50), dark.pixel(8, 50));
    // Out of sight at both ends, so the film loops; in the light half way.
    let last = room.picture(&show(255), 8.0, 8.0);
    assert!(
        last == lit,
        "somebody is in the picture as the film turns round"
    );
    assert!(light(&room.picture(&show(255), 4.0, 8.0)) < light(&lit));
}

#[test]
fn a_built_in_look_is_filmed_where_out_says() {
    if tools().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("films");
    let said = run(&["plasma", "--seconds", "1", "--out", out.to_str().unwrap()]).unwrap();
    assert!(said[0].contains("plasma"), "{said:?}");
    let made = |file: &str| out.join("plasma").join(file).is_file();
    assert!(made("clip.mp4") && made("poster.jpg") && made("film.json"));
}
