//! A thing on the Shelf: what `shelf/<id>/thing.toml` says, and everything that has to be true
//! before it is listed. The form is described for people in `docs/developers/shelf.md`.

use crate::site_docs::{is_date, picture};
use anyhow::{bail, Context as _};
use lumap_core::crypto::sha256_hex;
use lumap_core::project::Project;
use std::collections::BTreeMap;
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

/// What a thing may use while it runs: as `thing.toml` has it, and in words. The network is not
/// here: a thing that asks for it is refused for now (todo/shelf-what-keeps-it-safe-and-honest.md).
pub const USES: &[(&str, &str)] = &[
    ("camera", "The camera"),
    ("microphone", "The microphone"),
    ("time", "The time"),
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
/// The heaviest still and film, in bytes (80 KB and 1.5 MB). Reused by `shelf_film` so both
/// checks agree with the film maker (`crates/lumap-session/examples/shelf_film/film.rs`).
pub const MAX_POSTER: usize = 80_000;
pub const MAX_CLIP: usize = 1_500_000;
/// The heaviest download file per thing: 10 MB.
pub(super) const MAX_FILE: usize = 10 * 1024 * 1024;
/// The heaviest combined Shelf (posters, clips and download files): 256 MB.
pub(super) const MAX_SHELF_TOTAL: usize = 256 * 1024 * 1024;
/// The largest `thing.toml` read before parsing: 256 KB.
const MAX_THING_TOML: usize = 256 * 1024;
/// The longest name and line, so that a card stays a card: about one and three lines on a phone.
const MAX_NAME: usize = 40;
const MAX_LINE: usize = 120;
/// The longest `about`: three plain sentences.
const MAX_ABOUT: usize = 400;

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
    /// What it is, in two or three plain sentences.
    pub about: String,
    /// What the still picture shows, for somebody who cannot see it.
    pub alt: String,
    /// Some of [`NEEDS`]; empty when a projector is enough.
    pub needs: Vec<String>,
    /// For each of [`Self::needs`], what happens without it.
    #[serde(default)]
    pub without: BTreeMap<String, String>,
    /// Some of [`USES`]; empty when it uses none of them.
    pub uses: Vec<String>,
    /// What it does with what it needs and uses, a line each.
    #[serde(default)]
    pub does: Vec<String>,
    /// The settings a person can change after adding it.
    #[serde(default)]
    pub settings: Vec<String>,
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
    /// What is new in this version. Has to be there from version 2 on.
    #[serde(default)]
    pub changed: String,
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
    /// Whether it does not move, so that a still says it all and there is no film. Said, never
    /// guessed: a film that is only missing is a mistake.
    #[serde(default)]
    pub still: bool,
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
    /// The film; empty when the thing is [`Thing::still`].
    pub clip: Vec<u8>,
}

/// All that `thing.toml` keeps of a thing that was taken down.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RemovedToml {
    name: String,
    removed: String,
    why: String,
}

/// A thing that was taken down. Its page stays, and says so.
#[derive(Debug)]
pub struct Removed {
    /// The name of its folder.
    pub id: String,
    /// The name it had.
    pub name: String,
    /// The day it was taken down, `2026-12-22`.
    pub on: String,
    /// Why, in one plain line.
    pub why: String,
}

/// What `shelf/` holds.
#[derive(Debug)]
pub struct Shelf {
    /// The things that passed, newest first.
    pub things: Vec<Listed>,
    /// The things that were taken down.
    pub removed: Vec<Removed>,
    /// What is wrong with the rest.
    pub problems: Vec<String>,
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

/// Invisible direction and zero-width format characters that can reorder or hide text.
/// Keeps U+200C (ZWNJ, used by Persian/Indic scripts) and U+200D (ZWJ, used inside emoji).
const fn is_hidden_mark(c: char) -> bool {
    matches!(
        c,
        '\u{061C}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// What is wrong with `text`, which has to be one line of at most `most` letters.
fn wrong_line(key: &str, text: &str, most: usize) -> Option<String> {
    if text.trim().is_empty() || text.chars().any(char::is_control) {
        return Some(format!("{key} is not one line of words"));
    }
    if let Some(c) = text.chars().find(|&c| is_hidden_mark(c)) {
        return Some(format!(
            "{key} holds a hidden character, U+{:04X}; take it out",
            c as u32
        ));
    }
    (text.chars().count() > most).then(|| format!("{key} is longer than {most} letters"))
}

/// Everything wrong with what only the thing's own page says.
fn wrong_page_words(thing: &Thing) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.extend(wrong_line("about", &thing.about, MAX_ABOUT));
    for line in &thing.does {
        out.extend(wrong_line("does", line, MAX_LINE));
    }
    for name in &thing.settings {
        out.extend(wrong_line("settings", name, MAX_NAME));
    }
    for used in &thing.uses {
        if !USES.iter().any(|(key, _)| key == used) {
            let known: Vec<&str> = USES.iter().map(|(key, _)| *key).collect();
            out.push(format!("uses {used:?} is not one of {}", known.join(", ")));
        }
    }
    let says = |list: &[String]| list.iter().any(|key| key == "camera");
    if says(&thing.needs) && !says(&thing.uses) {
        out.push("needs the camera, and uses does not say so".to_string());
    }
    for need in &thing.needs {
        match thing.without.get(need) {
            Some(text) => out.extend(wrong_line(&format!("without.{need}"), text, MAX_LINE)),
            None => out.push(format!("without does not say what happens without {need}")),
        }
    }
    for key in thing
        .without
        .keys()
        .filter(|key| !thing.needs.contains(*key))
    {
        out.push(format!("without {key:?} is not in needs"));
    }
    if thing.version > 1 || !thing.changed.is_empty() {
        out.extend(wrong_line("changed", &thing.changed, MAX_LINE));
    }
    out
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
        out.extend(wrong_line(key, text, most));
    }
    for word in &thing.words {
        if let Some(why) = wrong_line("words", word, MAX_NAME) {
            if why.contains("hidden character") {
                out.push(why);
            } else {
                out.push(format!(
                    "words {word:?} is not one line of at most {MAX_NAME} letters"
                ));
            }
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
    (bytes.len() > MAX_POSTER).then(|| format!("{POSTER} is over {} KB", MAX_POSTER / 1000))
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
    (bytes.len() > MAX_CLIP).then(|| format!("{CLIP} is over {} KB", MAX_CLIP / 1000))
}

/// What is wrong with the file a person gets. Only a show can be opened from here; what is in a
/// file of another kind is for `check-thing` (todo/shelf-what-keeps-it-safe-and-honest.md).
fn wrong_file(thing: &Thing, bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let sum = sha256_hex(bytes);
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

/// Reads a regular, non-symlink, non-empty file of at most `max_bytes` bytes without loading an
/// oversized file into memory.
fn read_regular_bounded(
    path: &Path,
    label: &str,
    max_bytes: usize,
    unit_limit_msg: impl FnOnce() -> String,
) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Err(format!("{label} is missing or empty"));
    };
    if meta.file_type().is_symlink() {
        return Err(format!(
            "{label} is a symbolic link, which the Shelf refuses"
        ));
    }
    if !meta.is_file() {
        return Err(format!("{label} is not a plain file"));
    }
    if meta.len() == 0 {
        return Err(format!("{label} is missing or empty"));
    }
    if meta.len() > max_bytes as u64 {
        return Err(unit_limit_msg());
    }
    let file = std::fs::File::open(path).map_err(|e| format!("{label} cannot be read: {e}"))?;
    let mut bytes = Vec::new();
    file.take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{label} cannot be read: {e}"))?;
    if bytes.len() > max_bytes {
        return Err(unit_limit_msg());
    }
    if bytes.is_empty() {
        return Err(format!("{label} is missing or empty"));
    }
    Ok(bytes)
}

/// Returns a problem message when the combined Shelf size exceeds `limit`.
pub(super) fn check_total_size(total: usize, limit: usize) -> Option<String> {
    (total > limit).then(|| format!("shelf/: total size is over {} MB", limit / (1024 * 1024)))
}

/// Total bytes of posters, clips, and download files across `things`, saturating on overflow.
pub(super) fn total_size_bytes(things: &[Listed]) -> usize {
    things.iter().fold(0usize, |acc, listed| {
        acc.saturating_add(listed.poster.len())
            .saturating_add(listed.clip.len())
            .saturating_add(listed.size)
    })
}

/// Reads the thing in `folder` from its already-read `thing.toml` text. None when something is
/// wrong, which is then in `problems`.
fn read(
    folder: &Path,
    id: &str,
    text: &str,
    lumap: &str,
    problems: &mut Vec<String>,
) -> Option<Listed> {
    let mut wrong = Vec::new();
    let thing = toml::from_str::<Thing>(text).map_err(|e| e.to_string());
    let listed = match thing {
        Err(why) => {
            wrong.push(why.trim().to_string());
            None
        }
        Ok(thing) => {
            wrong.extend(wrong_words(id, &thing, lumap));
            wrong.extend(wrong_page_words(&thing));
            let mut get = |name: &str, max_bytes: usize, unit: &str, divisor: usize| {
                read_regular_bounded(&folder.join(name), name, max_bytes, || {
                    format!("{name} is over {} {unit}", max_bytes / divisor)
                })
                .unwrap_or_else(|why| {
                    wrong.push(why);
                    Vec::new()
                })
            };
            let poster = get(POSTER, MAX_POSTER, "KB", 1000);
            let clip = if thing.still {
                Vec::new()
            } else {
                get(CLIP, MAX_CLIP, "KB", 1000)
            };
            // A name that is a way out of the folder is never opened; it is reported above.
            let file = if is_file_name(&thing.file) {
                get(&thing.file, MAX_FILE, "MB", 1024 * 1024)
            } else {
                Vec::new()
            };
            if thing.still {
                if let Ok(meta) = std::fs::symlink_metadata(folder.join(CLIP)) {
                    if meta.file_type().is_symlink() {
                        wrong.push(format!(
                            "{CLIP} is a symbolic link, which the Shelf refuses"
                        ));
                    } else {
                        wrong.push(format!("still says there is no film, and {CLIP} is there"));
                    }
                }
            }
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

/// Reads the `thing.toml` of a thing that was taken down. None when something is wrong, which is
/// then in `problems`.
fn read_removed(text: &str, id: &str, problems: &mut Vec<String>) -> Option<Removed> {
    let mut wrong: Vec<String> = Vec::new();
    if !is_id(id) {
        wrong.push("the folder's name is not lower-case words joined by -".to_string());
    }
    let gone = match toml::from_str::<RemovedToml>(text) {
        Err(why) => {
            wrong.push(why.to_string().trim().to_string());
            None
        }
        Ok(said) => {
            wrong.extend(wrong_line("name", &said.name, MAX_NAME));
            wrong.extend(wrong_line("why", &said.why, MAX_LINE));
            if !is_date(&said.removed) {
                wrong.push(format!(
                    "removed {:?} is not a date like 2026-12-22",
                    said.removed
                ));
            }
            Some(Removed {
                id: id.to_string(),
                name: said.name,
                on: said.removed,
                why: said.why,
            })
        }
    };
    let passed = wrong.is_empty();
    problems.extend(
        wrong
            .into_iter()
            .map(|why| format!("shelf/{id}/thing.toml: {why}")),
    );
    gone.filter(|_| passed)
}

/// Everything under `root/shelf`. No folder is an empty Shelf.
///
/// # Errors
///
/// When the folder is there and cannot be listed.
pub fn all(root: &Path, lumap: &str) -> anyhow::Result<Shelf> {
    let shelf = root.join("shelf");
    if std::fs::symlink_metadata(&shelf).is_ok_and(|meta| meta.file_type().is_symlink()) {
        bail!("shelf/ is a symbolic link, which the Shelf refuses");
    }
    let mut ids = Vec::new();
    if shelf.is_dir() {
        for entry in std::fs::read_dir(&shelf).context("reading shelf/")? {
            ids.push(entry?.file_name().to_string_lossy().into_owned());
        }
    }
    ids.sort();
    let mut problems = Vec::new();
    let mut things: Vec<Listed> = Vec::new();
    let mut removed = Vec::new();
    for id in &ids {
        let folder = shelf.join(id);
        if std::fs::symlink_metadata(&folder).is_ok_and(|meta| meta.file_type().is_symlink()) {
            problems.push(format!(
                "shelf/{id}: is a symbolic link, which the Shelf refuses"
            ));
            continue;
        }
        let toml_path = folder.join("thing.toml");
        match std::fs::symlink_metadata(&toml_path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                problems.push(format!(
                    "shelf/{id}/thing.toml: is a symbolic link, which the Shelf refuses"
                ));
                continue;
            }
            Ok(meta) if !meta.is_file() => {
                problems.push(format!("shelf/{id}/thing.toml: is not a plain file"));
                continue;
            }
            Ok(meta) if meta.len() > MAX_THING_TOML as u64 => {
                problems.push(format!(
                    "shelf/{id}/thing.toml: is over {} KB",
                    MAX_THING_TOML / 1024
                ));
                continue;
            }
            _ => {}
        }
        let text = match std::fs::read_to_string(&toml_path) {
            Ok(text) => text,
            Err(e) => {
                problems.push(format!("shelf/{id}/thing.toml: cannot be read: {e}"));
                continue;
            }
        };
        if toml::from_str::<toml::Table>(&text).is_ok_and(|t| t.contains_key("removed")) {
            removed.extend(read_removed(&text, id, &mut problems));
        } else {
            things.extend(read(&folder, id, &text, lumap, &mut problems));
        }
    }
    problems.extend(check_total_size(total_size_bytes(&things), MAX_SHELF_TOTAL));
    // Stable, so things of one day stay in the order of their ids.
    things.sort_by(|a, b| b.thing.added.cmp(&a.thing.added));
    Ok(Shelf {
        things,
        removed,
        problems,
    })
}

/// A thing's id is a folder of the site, so it can never be a way out of `site/shelf/`.
#[cfg(test)]
#[test]
fn an_id_is_never_a_path() {
    for id in ["lanterns", "paper-lanterns-2", "3d"] {
        assert!(is_id(id), "{id}");
    }
    for id in [
        "",
        ".",
        "..",
        "../up",
        "a/b",
        "/etc",
        "a\\b",
        "c:",
        "a..b",
        "a--b",
        "-a",
        "a-",
        "A",
        "a b",
        "index.html",
        "\u{e9}",
    ] {
        assert!(!is_id(id), "{id}");
    }
}
