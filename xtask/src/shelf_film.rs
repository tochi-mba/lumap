//! `cargo xtask shelf-film <id>...` films things of the Shelf (`shelf/<id>/`) on lumap's drawn
//! practice room, and `cargo xtask check-shelf-films` says which films are missing, too heavy
//! or older than the thing they show. The filming itself is
//! `crates/lumap-session/examples/shelf_film/`.

use crate::shelf::thing::{MAX_CLIP, MAX_POSTER};
use anyhow::{bail, Context};
use std::path::Path;
use std::process::Command;

/// The most a clip and a poster may weigh, in bytes: unified with `xtask/src/shelf/thing.rs`
/// and checked against `crates/lumap-session/examples/shelf_film/film.rs` by test.
const HEAVIEST: [(&str, u64); 2] = [
    ("clip.mp4", MAX_CLIP as u64),
    ("poster.jpg", MAX_POSTER as u64),
];

/// The film maker, waiting for its arguments. Folders are read from the repository's root.
pub fn command() -> Command {
    super::cargo(&[
        "run",
        "-q",
        "--release",
        "-p",
        "lumap-session",
        "--features",
        "test-sandbox",
        "--example",
        "shelf_film",
        "--",
    ])
}

/// What is wrong with the film in the thing's folder `home`, if anything.
fn wrong(home: &Path) -> anyhow::Result<Option<String>> {
    let thing: toml::Table = toml::from_str(&std::fs::read_to_string(home.join("thing.toml"))?)?;
    // A thing that was taken down keeps only its words, and one that does not move has a still and
    // no film (docs/developers/shelf.md).
    if thing.contains_key("removed") {
        return Ok(None);
    }
    let still = thing.get("still").and_then(toml::Value::as_bool) == Some(true);
    for (file, most) in HEAVIEST {
        if still && file == "clip.mp4" {
            continue;
        }
        match std::fs::metadata(home.join(file)) {
            Err(_) => return Ok(Some(format!("has no {file}"))),
            Ok(m) if m.len() > most => {
                return Ok(Some(format!("{file} is over {} KB", most / 1000)))
            }
            Ok(_) => {}
        }
    }
    if still {
        return Ok(None);
    }
    let Some(version) = thing.get("version") else {
        return Ok(Some("thing.toml has no version".into()));
    };
    let version = version
        .as_str()
        .map_or_else(|| version.to_string(), str::to_string);
    let Ok(note) = std::fs::read_to_string(home.join("film.json")) else {
        return Ok(Some("has no film.json".into()));
    };
    let note: serde_json::Value = serde_json::from_str(&note)?;
    let filmed = note["version"].as_str().unwrap_or("no version");
    if filmed != version {
        return Ok(Some(format!(
            "is version {version}, its film is of {filmed}"
        )));
    }
    // A shorter one was a try (`--seconds`), not the film.
    if !(6.0..=12.0).contains(&note["seconds"].as_f64().unwrap_or(0.0)) {
        return Ok(Some("its film is not 6 to 12 seconds".into()));
    }
    Ok(None)
}

/// Every thing in the folder `shelf` whose film is missing, too heavy or old, with why. None
/// when there is no Shelf yet.
pub fn stale(shelf: &Path) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    if !shelf.is_dir() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(shelf)? {
        let home = entry?.path();
        if home.join("thing.toml").is_file() {
            let name = home.file_name().unwrap_or_default().to_string_lossy();
            let found = wrong(&home).with_context(|| format!("checking {}", home.display()))?;
            out.extend(found.map(|why| format!("{name}: {why}")));
        }
    }
    out.sort();
    Ok(out)
}

/// Fails with [`stale`]'s list when there is anything on it.
pub fn check(root: &Path) -> anyhow::Result<()> {
    let bad = stale(&root.join("shelf"))?;
    if !bad.is_empty() {
        bail!(
            "films to make again with `cargo xtask shelf-film <id>`:\n{}",
            bad.join("\n")
        );
    }
    println!("==> shelf films ok");
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_film_that_is_missing_heavy_short_or_older_than_its_thing_is_named() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let home = root.join("shelf").join("glow");
        // No Shelf yet: nothing to complain of.
        assert_eq!(stale(&root.join("shelf")).unwrap(), Vec::<String>::new());
        std::fs::create_dir_all(&home).unwrap();
        let put = |file: &str, bytes: &[u8]| std::fs::write(home.join(file), bytes).unwrap();
        let said = || stale(&root.join("shelf")).unwrap().join("\n");
        put("thing.toml", b"name = \"Glow\"\nversion = 1\n");
        assert_eq!(said(), "glow: has no clip.mp4");
        put("clip.mp4", &vec![0u8; MAX_CLIP + 1]);
        assert_eq!(said(), "glow: clip.mp4 is over 1500 KB");
        put("clip.mp4", &vec![0u8; MAX_CLIP]);
        assert_eq!(said(), "glow: has no poster.jpg");
        put("poster.jpg", &vec![0u8; MAX_POSTER + 1]);
        assert_eq!(said(), "glow: poster.jpg is over 80 KB");
        put("poster.jpg", &vec![0u8; MAX_POSTER]);
        assert_eq!(said(), "glow: has no film.json");
        put("film.json", br#"{"version": "1", "seconds": 2.0}"#);
        assert_eq!(said(), "glow: its film is not 6 to 12 seconds");
        put("film.json", br#"{"version": "1", "seconds": 8.0}"#);
        assert_eq!(said(), "");
        assert!(check(root).is_ok());
        put("thing.toml", b"name = \"Glow\"\nversion = 2\n");
        assert_eq!(said(), "glow: is version 2, its film is of 1");
        assert!(check(root).is_err());
        put("film.json", br#"{"version": "2", "seconds": 8.0}"#);
        assert_eq!(said(), "");
    }

    /// The two that `cargo xtask check-shelf` lets have no film.
    #[test]
    fn a_thing_that_does_not_move_or_was_taken_down_needs_no_film() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let home = root.join("shelf").join("glow");
        std::fs::create_dir_all(&home).unwrap();
        let put = |file: &str, bytes: &[u8]| std::fs::write(home.join(file), bytes).unwrap();
        let said = || stale(&root.join("shelf")).unwrap().join("\n");
        put("thing.toml", b"version = 1\nstill = true\n");
        assert_eq!(said(), "glow: has no poster.jpg");
        put("poster.jpg", b"still");
        assert_eq!(said(), "");
        put("thing.toml", b"version = 1\nstill = false\n");
        assert_eq!(said(), "glow: has no clip.mp4");
        std::fs::remove_file(home.join("poster.jpg")).unwrap();
        put("thing.toml", b"name = \"Glow\"\nremoved = \"2026-12-22\"\n");
        assert_eq!(said(), "");
    }

    #[test]
    fn example_film_maker_limits_match_xtask_shelf_limits() {
        let src = std::fs::read_to_string(
            crate::root().join("crates/lumap-session/examples/shelf_film/film.rs"),
        )
        .unwrap();
        let parse_const = |name: &str| -> usize {
            let prefix = format!("const {name}: usize = ");
            let line = src
                .lines()
                .find(|l| l.contains(&prefix))
                .unwrap_or_else(|| panic!("missing {name} in film.rs"));
            let raw = line
                .split(&prefix)
                .nth(1)
                .unwrap()
                .trim_end_matches(';')
                .replace('_', "");
            raw.parse().unwrap()
        };
        assert_eq!(parse_const("POSTER_MOST"), MAX_POSTER);
        assert_eq!(parse_const("CLIP_MOST"), MAX_CLIP);
    }
}
