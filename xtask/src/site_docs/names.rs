//! Every name a reader can meet is explained, or is said to need no explanation.
//!
//! A name is a bold or italic phrase on a page, or a label on the app's screens. It is a term of
//! `docs/terms.json`, holds one, or stands in `docs/ordinary-names.txt` under the reason why it
//! needs no explanation. Keys, values and whole messages are known by their shape.

use super::links::mentions;
use super::markdown::{events, is_key};
use super::terms::{Term, PAGE};
use crate::docs::labels::{fold, markdown_emphasis, string_literals};
use anyhow::Context as _;
use pulldown_cmark::{Event, Tag, TagEnd};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The list of ordinary names, from the repository root.
pub const ORDINARY: &str = "docs/ordinary-names.txt";
/// A longer phrase is a message, which says itself what it means.
const MAX_NAME: usize = 7;
/// Where the app's labels are.
const SCREENS: &str = "crates/lumap-app/src/editor";
/// Where the names of looks, widgets, effects, games, roles and rules are.
const CORE: &str = "crates/lumap-core/src";
/// The files and folders of [`CORE`] that hold names a person sees.
const CORE_NAMES: &[&str] = &[
    "arcade/games",
    "companion/",
    "game/",
    "haptics/",
    "illusion",
    "light_bridge",
    "looks",
    "pet",
    "project/camera",
    "project/clockface",
    "project/device",
    "project/generators",
    "project/notice",
    "project/now_playing",
    "project/output",
    "project/widget",
    "rules/",
    "style_pack",
    "sun",
];

/// A name and the first place it was met, as `file:line` or `file`.
pub type Names = BTreeMap<String, (String, String)>;

/// A name as two people would both write it: no capitals, no leading `+`, no `...` or `:` after.
fn key(name: &str) -> String {
    let text = fold(name);
    let text = text.strip_prefix("+ ").unwrap_or(&text);
    text.trim_end_matches(['.', ',', ';', ':']).trim().into()
}

/// Whether a phrase is written like a name: a capital first, at most seven words, not a key and
/// not a sentence.
fn is_name(phrase: &str) -> bool {
    let text = phrase.trim();
    let bare = text.strip_prefix("+ ").unwrap_or(text);
    let sentence = bare.ends_with(['.', '?', '!', ':']) && !bare.ends_with("...");
    bare.starts_with(|c: char| c.is_uppercase())
        && bare.chars().filter(|c| c.is_alphabetic()).count() > 1
        && bare.split_whitespace().count() <= MAX_NAME
        && !sentence
        && !bare.contains(['{', '\\', '\n', '_', '`'])
        && !bare.contains("::")
        && !is_key(bare)
}

/// Adds the names in `phrase`, a menu path a step at a time.
fn add(names: &mut Names, phrase: &str, place: &str) {
    let phrase = phrase.replace('\u{2026}', "...");
    for part in phrase.replace(" > ", "\u{25b8}").split('\u{25b8}') {
        let part = part.trim().trim_end_matches([',', ';']);
        if is_name(part) {
            names
                .entry(key(part))
                .or_insert_with(|| (part.to_string(), place.to_string()));
        }
    }
}

/// The bold and italic names of a page. `file` is its path from the repository root.
pub fn on_page(names: &mut Names, file: &str, text: &str) {
    for phrase in markdown_emphasis(text) {
        add(names, &phrase.text, &format!("{file}:{}", phrase.line));
    }
}

/// The names among the string literals of a Rust file, without its tests.
pub fn in_code(names: &mut Names, file: &str, source: &str) {
    let code = source.split("#[cfg(test)]\nmod ").next().unwrap_or(source);
    let code = code
        .split("#[cfg(test)]\n#[allow(")
        .next()
        .unwrap_or_default();
    for text in string_literals(code) {
        add(names, &text, file);
    }
}

/// The names on the app's screens.
///
/// # Errors
///
/// When a source file cannot be read.
pub fn of_the_app(root: &Path) -> anyhow::Result<Names> {
    let mut names = Names::new();
    for (dir, only) in [(SCREENS, None), (CORE, Some(CORE_NAMES))] {
        if root.join(dir).is_dir() {
            for file in rust_files(&root.join(dir), "")? {
                let test = file.split('/').any(|p| p.contains("test"));
                let wanted = only.is_none_or(|o| o.iter().any(|o| file.starts_with(o)));
                if !test && wanted && !file.starts_with("lab/") {
                    let source = super::read(&root.join(dir).join(&file))?;
                    in_code(&mut names, &format!("{dir}/{file}"), &source);
                }
            }
        }
    }
    Ok(names)
}

/// Every `.rs` file under `dir`, as paths from it, sorted.
fn rust_files(dir: &Path, prefix: &str) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            out.extend(rust_files(&entry.path(), &format!("{name}/"))?);
        } else if Path::new(&name).extension().is_some_and(|e| e == "rs") {
            out.push(name);
        }
    }
    out.sort();
    Ok(out)
}

/// What is wrong with the names: one with no state, and an ordinary one that is gone, stands
/// twice, has no reason over it, or is a term.
pub fn problems(names: &Names, ordinary: &str, terms: &[Term]) -> Vec<String> {
    let known: BTreeSet<String> = terms
        .iter()
        .flat_map(Term::spellings)
        .flat_map(|s| [key(s), key(&format!("{s}s"))])
        .collect();
    let mut out = Vec::new();
    let mut listed = BTreeSet::new();
    let mut reason = false;
    for (at, line) in ordinary.lines().enumerate() {
        let line = line.trim();
        if line.starts_with('#') {
            reason = true;
        } else if !line.is_empty() {
            let name = key(line);
            let why = if !reason {
                "has no heading over it that says why it is ordinary"
            } else if known.contains(&name) {
                "is a term of docs/terms.json: delete it here"
            } else if !names.contains_key(&name) {
                "is on no page and no screen now: delete it here"
            } else if listed.contains(&name) {
                "stands here twice"
            } else {
                listed.insert(name);
                continue;
            };
            listed.insert(name);
            out.push(format!("{ORDINARY}:{}: {line:?} {why}", at + 1));
        }
    }
    for (name, (written, place)) in names {
        if !listed.contains(name) && !known.contains(name) && mentions(written, terms).is_empty() {
            out.push(format!(
                "{place}: nothing says what {written:?} is. Explain it on a page and add it to \
                 docs/terms.json, or, when it says itself what it does where it stands, add it to \
                 {ORDINARY}"
            ));
        }
    }
    out
}

/// The terms that no page uses but the glossary. `pages` are the texts of the others.
pub fn unused(terms: &[Term], pages: &[&str]) -> Vec<String> {
    let pages: Vec<String> = pages.iter().map(|p| fold(p)).collect();
    let used = |spelling: &str| {
        let spelling = fold(spelling);
        pages.iter().any(|page| {
            page.match_indices(&spelling).any(|(at, _)| {
                let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
                let after = &page[at + spelling.len()..];
                let after = ["es", "s"]
                    .iter()
                    .find_map(|s| after.strip_prefix(s))
                    .unwrap_or(after);
                edge(page[..at].chars().next_back()) && edge(after.chars().next())
            })
        })
    };
    terms
        .iter()
        .filter(|t| !t.spellings().any(used))
        .map(|t| {
            format!(
                "docs/terms.json: {:?} is on no page but the glossary: use the word on docs/{}, which explains it",
                t.name,
                t.target().0
            )
        })
        .collect()
}

/// The links of a page, from `docs/`, whose words are a term and that go to another page than the
/// one that explains it or its entry in the glossary.
pub fn astray(file: &str, text: &str, terms: &[Term]) -> Vec<String> {
    let mut out = Vec::new();
    let mut link: Option<(String, String, usize)> = None;
    for (event, at) in events(text) {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = Some((dest_url.to_string(), String::new(), at.start));
            }
            Event::Text(t) => {
                if let Some((_, words, _)) = &mut link {
                    words.push_str(&t);
                }
            }
            Event::End(TagEnd::Link) => {
                let Some((href, words, start)) = link.take() else {
                    continue;
                };
                let path = href.split('#').next().unwrap_or_default();
                let to = if path.is_empty() {
                    Some(file.to_string())
                } else {
                    super::join(file, path)
                };
                let found = mentions(&words, terms).into_iter().next();
                let Some((_, at)) = found.filter(|(range, _)| *range == (0..words.len())) else {
                    continue;
                };
                let (page, _) = terms[at].target();
                if !href.contains("://") && to.is_none_or(|to| to != page && to != PAGE) {
                    let line = text[..start].matches('\n').count() + 1;
                    out.push(format!(
                        "docs/{file}:{line}: the link {words:?} goes to {href}, and docs/{page} \
                         explains it: change the link's words or where it goes"
                    ));
                }
            }
            _ => {}
        }
    }
    out
}

/// Files that hold an em dash, as `file:line`. `text` is a file's contents.
pub fn em_dashes(file: &str, text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            ["\u{2014}", "&mdash;", "&#8212;"]
                .iter()
                .any(|d| line.contains(d))
        })
        .map(|(at, _)| format!("{file}:{}: an em dash: write a plain - instead", at + 1))
        .collect()
}

/// The em dashes in everything people read that is no code: the docs, the website, the to-do
/// list, the readme and the changelog.
///
/// # Errors
///
/// When a folder cannot be listed.
pub fn em_dashes_under(root: &Path) -> anyhow::Result<Vec<String>> {
    fn walk(root: &Path, at: &str, out: &mut Vec<String>) -> anyhow::Result<()> {
        let path = root.join(at);
        if path.is_dir() {
            let mut inside = Vec::new();
            for entry in std::fs::read_dir(&path).with_context(|| format!("reading {at}"))? {
                inside.push(entry?.file_name().to_string_lossy().into_owned());
            }
            inside.sort();
            for name in inside {
                walk(root, &format!("{at}/{name}"), out)?;
            }
        } else if let Ok(text) = std::fs::read_to_string(&path) {
            // A picture or a font is no text and has none.
            out.extend(em_dashes(at, &text));
        }
        Ok(())
    }
    let mut out = Vec::new();
    for at in ["README.md", "CHANGELOG.md", "docs", "site", "todo"] {
        walk(root, at, &mut out)?;
    }
    Ok(out)
}
