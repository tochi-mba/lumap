//! A thing on the Shelf: what `shelf/<id>/thing.toml` says, and everything that has to be true
//! before it is listed. The form is described for people in `docs/developers/shelf.md`.

use super::sha256;
use crate::site_docs::{is_date, picture};
use anyhow::Context as _;
use lumap_core::project::Project;
use std::path::Path;

/// The kinds: as `thing.toml` has them, one of them, and several. The Library's words.
pub const KINDS: &[(&str, &str, &str)] = &[
    ("look", "Look", "Looks"),
    ("room-effect", "Room effect", "Room effects"),
    ("mask", "Mask", "Masks"),
    ("wall-app", "Wall app", "Wall apps"),
    ("game", "Game", "Games"),
    ("widget", "Widget", "Widgets"),
    ("tool", "Tool", "Tools"),
    ("light", "Light", "Lights"),
    ("companion", "Companion", "Companions"),
    ("media-treatment", "Media treatment", "Media treatments"),
    ("show", "Show", "Shows"),
];

/// What a thing may need beside a projector: as `thing.toml` has it, and in words.
pub const NEEDS: &[(&str, &str)] = &[
    ("camera", "a camera"),
    ("scan", "a scan of the room"),
    ("lamps", "lamps"),
    ("music", "music"),
];

/// The licences a thing may have: as `thing.toml` has it, in plain words, and where its text is.
/// Each is free to use and to pass on, which is all lumap may offer.
pub const LICENCES: &[(&str, &str, &str)] = &[
    (
        "CC0-1.0",
        "Anyone may use and change it",
        "https://creativecommons.org/publicdomain/zero/1.0/",
    ),
    (
        "CC-BY-4.0",
        "Anyone may use and change it and must name its maker",
        "https://creativecommons.org/licenses/by/4.0/",
    ),
    (
        "PolyForm-Noncommercial-1.0.0",
        "Anyone may use it, nobody may sell it",
        "https://polyformproject.org/licenses/noncommercial/1.0.0",
    ),
];

/// The still picture beside `thing.toml`.
pub const POSTER: &str = "poster.jpg";
/// The short film beside `thing.toml`.
pub const CLIP: &str = "clip.mp4";
/// Pixels across and down of every still, so the cards look made by one hand
/// (todo/shelf-films-made-the-same-way.md).
const POSTER_SIZE: (u32, u32) = (1280, 720);
/// The heaviest still and film, from the same to-do: GitHub Pages holds a site to 1 GB.
const MAX_POSTER: usize = 80 * 1024;
const MAX_CLIP: usize = 1536 * 1024;
/// The longest name and line, so that a card stays a card: about one and three lines on a phone.
const MAX_NAME: usize = 40;
const MAX_LINE: usize = 120;

/// `thing.toml`. What a visitor has to be told (what it needs, that it is heavy, that it flashes)
/// has no default: leaving it out is a mistake, not a "no".
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)]
pub struct Thing {
    /// Its name on the card.
    pub name: String,
    /// One of [`KINDS`].
    pub kind: String,
    /// What it is, in one plain line.
    pub line: String,
    /// What the still picture shows, for somebody who cannot see it.
    pub alt: String,
    /// Some of [`NEEDS`]; empty when a projector is enough.
    pub needs: Vec<String>,
    /// Whether a slow computer has to run it smaller.
    pub heavy: bool,
    /// Whether it flashes.
    pub flashes: bool,
    /// Who made it, as they typed it.
    pub made_by: String,
    /// One of [`LICENCES`].
    pub licence: String,
    /// 1, and one more each time the thing changes.
    pub version: u32,
    /// The oldest lumap it works in, `0.17.0`.
    pub needs_lumap: String,
    /// The day it was first listed, `2026-12-22`.
    pub added: String,
    /// The name of the file a person gets, beside `thing.toml`.
    pub file: String,
    /// The SHA-256 of that file.
    pub sha256: String,
    /// More words to find it by.
    #[serde(default)]
    pub words: Vec<String>,
    /// Whether lumap's own people picked it out.
    #[serde(default)]
    pub picked: bool,
    /// Whether others may open and remix it.
    #[serde(default)]
    pub remix: bool,
    /// How its still and film are made. The command that makes them reads and checks this; here
    /// it is only let through.
    #[serde(default)]
    #[allow(
        dead_code,
        reason = "the film maker (lumap-session's example shelf_film) reads it from the file itself"
    )]
    pub film: Option<toml::Table>,
}

/// A thing that passed, with what its folder holds.
#[derive(Debug)]
pub struct Listed {
    /// The name of its folder, which never changes.
    pub id: String,
    /// Its `thing.toml`.
    pub thing: Thing,
    /// The bytes of the file a person gets.
    pub size: usize,
    /// The still picture.
    pub poster: Vec<u8>,
    /// The film.
    pub clip: Vec<u8>,
}

impl Listed {
    /// The name of its file on the release: with the version, so an update never changes what an
    /// older page's checksum was for.
    pub fn asset(&self) -> String {
        let kind = self.thing.file.split_once('.').map_or("", |(_, k)| k);
        format!("{}-{}.{kind}", self.id, self.thing.version)
    }
}

/// `0.17.0` as numbers that compare.
fn version(text: &str) -> Option<[u32; 3]> {
    let parts: Option<Vec<u32>> = text.split('.').map(|p| p.parse().ok()).collect();
    parts?.try_into().ok()
}

/// Lower-case letters, digits and single `-` between them: it is in the thing's address.
fn is_id(id: &str) -> bool {
    id.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// A plain file name with an ending: no folder, nothing hidden, nothing the Shelf's own.
fn is_file_name(name: &str) -> bool {
    let plain = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b));
    let ending = name
        .split_once('.')
        .is_some_and(|(stem, kind)| !stem.is_empty() && !kind.is_empty());
    plain && ending && !["thing.toml", POSTER, CLIP].contains(&name)
}

/// Everything wrong with the words of `thing.toml`. `lumap` is the version of this lumap.
fn wrong_words(id: &str, thing: &Thing, lumap: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !is_id(id) {
        out.push("the folder's name is not lower-case words joined by -".to_string());
    }
    for (key, text, most) in [
        ("name", &thing.name, MAX_NAME),
        ("line", &thing.line, MAX_LINE),
        ("alt", &thing.alt, MAX_LINE),
        ("made_by", &thing.made_by, MAX_NAME),
    ] {
        if text.trim().is_empty() || text.contains('\n') {
            out.push(format!("{key} is not one line of words"));
        } else if text.chars().count() > most {
            out.push(format!("{key} is longer than {most} letters"));
        }
    }
    for word in &thing.words {
        if word.trim().is_empty() || word.contains('\n') || word.chars().count() > MAX_NAME {
            out.push(format!(
                "words {word:?} is not one line of at most {MAX_NAME} letters"
            ));
        }
    }
    if !KINDS.iter().any(|(key, ..)| *key == thing.kind) {
        let known: Vec<&str> = KINDS.iter().map(|(key, ..)| *key).collect();
        out.push(format!(
            "kind {:?} is not one of {}",
            thing.kind,
            known.join(", ")
        ));
    }
    for need in &thing.needs {
        if !NEEDS.iter().any(|(key, _)| key == need) {
            let known: Vec<&str> = NEEDS.iter().map(|(key, _)| *key).collect();
            out.push(format!("needs {need:?} is not one of {}", known.join(", ")));
        }
    }
    if !LICENCES.iter().any(|(key, ..)| *key == thing.licence) {
        let known: Vec<&str> = LICENCES.iter().map(|(key, ..)| *key).collect();
        out.push(format!(
            "licence {:?} is not one of {}",
            thing.licence,
            known.join(", ")
        ));
    }
    if thing.version == 0 {
        out.push("version starts at 1".to_string());
    }
    match (version(&thing.needs_lumap), version(lumap)) {
        (Some(needs), Some(this)) if needs > this => out.push(format!(
            "needs lumap {}, and the newest is {lumap}",
            thing.needs_lumap
        )),
        (None, _) => out.push(format!(
            "needs_lumap {:?} is not a version like 0.17.0",
            thing.needs_lumap
        )),
        _ => {}
    }
    if !is_date(&thing.added) {
        out.push(format!(
            "added {:?} is not a date like 2026-12-22",
            thing.added
        ));
    }
    if !is_file_name(&thing.file) {
        out.push(format!(
            "file {:?} is not a plain file name beside thing.toml",
            thing.file
        ));
    }
    out
}

/// What is wrong with the still picture.
fn wrong_poster(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(b"\xff\xd8") || picture::size(bytes) != Some(POSTER_SIZE) {
        let (wide, high) = POSTER_SIZE;
        return Some(format!("{POSTER} is not a JPEG of {wide} by {high}"));
    }
    (bytes.len() > MAX_POSTER).then(|| format!("{POSTER} is over {} KB", MAX_POSTER / 1024))
}

/// What is wrong with the film.
fn wrong_clip(bytes: &[u8]) -> Option<String> {
    if bytes.get(4..8) != Some(b"ftyp") {
        return Some(format!("{CLIP} is not an MP4 film"));
    }
    // A track says what it holds 12 bytes into its `hdlr` box: `vide`, or `soun`.
    if bytes
        .windows(16)
        .any(|w| w.starts_with(b"hdlr") && w.ends_with(b"soun"))
    {
        return Some(format!("{CLIP} has sound; a film on the Shelf has none"));
    }
    (bytes.len() > MAX_CLIP).then(|| format!("{CLIP} is over {} KB", MAX_CLIP / 1024))
}

/// What is wrong with the file a person gets. Only a show can be opened from here; what is in a
/// file of another kind is for `check-thing` (todo/shelf-what-keeps-it-safe-and-honest.md).
fn wrong_file(thing: &Thing, bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let sum = sha256::hex(bytes);
    if thing.sha256 != sum {
        out.push(format!(
            "sha256 does not fit {}, which has {sum}",
            thing.file
        ));
    }
    if thing.kind == "show" {
        if !thing.file.ends_with(".lumap.toml") {
            out.push(format!("{} is not a .lumap.toml show", thing.file));
        } else if let Err(why) = Project::from_toml(&String::from_utf8_lossy(bytes)) {
            out.push(format!("{} does not open in lumap: {why}", thing.file));
        }
    }
    out
}

/// Reads the thing in `folder`. None when something is wrong, which is then in `problems`.
fn read(folder: &Path, id: &str, lumap: &str, problems: &mut Vec<String>) -> Option<Listed> {
    let mut wrong = Vec::new();
    let thing = std::fs::read_to_string(folder.join("thing.toml"))
        .map_err(|e| format!("cannot be read: {e}"))
        .and_then(|text| toml::from_str::<Thing>(&text).map_err(|e| e.to_string()));
    let listed = match thing {
        Err(why) => {
            wrong.push(why.trim().to_string());
            None
        }
        Ok(thing) => {
            wrong.extend(wrong_words(id, &thing, lumap));
            let mut get = |name: &str| {
                let bytes = std::fs::read(folder.join(name))
                    .ok()
                    .filter(|b| !b.is_empty());
                if bytes.is_none() {
                    wrong.push(format!("{name} is missing or empty"));
                }
                bytes.unwrap_or_default()
            };
            let poster = get(POSTER);
            let clip = get(CLIP);
            // A name that is a way out of the folder is never opened; it is reported above.
            let file = if is_file_name(&thing.file) {
                get(&thing.file)
            } else {
                Vec::new()
            };
            if !poster.is_empty() {
                wrong.extend(wrong_poster(&poster));
            }
            if !clip.is_empty() {
                wrong.extend(wrong_clip(&clip));
            }
            if !file.is_empty() {
                wrong.extend(wrong_file(&thing, &file));
            }
            Some(Listed {
                id: id.to_string(),
                size: file.len(),
                thing,
                poster,
                clip,
            })
        }
    };
    let passed = wrong.is_empty();
    problems.extend(
        wrong
            .into_iter()
            .map(|why| format!("shelf/{id}/thing.toml: {why}")),
    );
    listed.filter(|_| passed)
}

/// Every thing under `root/shelf`, newest first, and what is wrong with those that did not pass.
/// No folder is an empty Shelf.
///
/// # Errors
///
/// When the folder is there and cannot be listed.
pub fn all(root: &Path, lumap: &str) -> anyhow::Result<(Vec<Listed>, Vec<String>)> {
    let shelf = root.join("shelf");
    let mut ids = Vec::new();
    if shelf.is_dir() {
        for entry in std::fs::read_dir(&shelf).context("reading shelf/")? {
            ids.push(entry?.file_name().to_string_lossy().into_owned());
        }
    }
    ids.sort();
    let mut problems = Vec::new();
    let mut things: Vec<Listed> = ids
        .iter()
        .filter_map(|id| read(&shelf.join(id), id, lumap, &mut problems))
        .collect();
    // Stable, so things of one day stay in the order of their ids.
    things.sort_by(|a, b| b.thing.added.cmp(&a.thing.added));
    Ok((things, problems))
}
