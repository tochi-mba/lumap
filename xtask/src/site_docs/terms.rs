//! `docs/terms.json`: every word the app or the docs use in a way of their own, with what it
//! means. The glossary (`docs/reference/glossary.md`) is made from it, and so are the links from
//! a word in a page to the place that explains it.

use super::markdown::{headings, Heading};
use super::nav::{Entry, Nav};
use serde::Deserialize;
use std::fmt::Write as _;

/// The page made from the list, from `docs/`.
pub const PAGE: &str = "reference/glossary.md";
/// What a sentence may hold: more is an article, not a preview.
const MAX_WORDS: usize = 45;
/// How many pages an entry names before it folds the rest away.
const MAX_USED: usize = 6;
/// What opens the list of the pages that use a term. The search stops reading an entry there.
pub const USED_ON: &str = "Used on:";

/// How a mention of a term in a page is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum How {
    /// A name: only with these capitals (Light Bridge, GO, Mote).
    N,
    /// A word: any capitals (cue, Cue, cues).
    W,
    /// An ordinary word too (window, look): only a writer links it, by hand, to the glossary.
    H,
}

/// One term.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    /// The term, as the glossary heads it.
    pub name: String,
    /// Other spellings a page may use for it.
    pub also: Vec<String>,
    /// How a mention is known.
    pub how: How,
    /// Where it is explained: a page from `docs/`, with `#heading` when it is one part of it.
    pub goes_to: String,
    /// The glossary's section.
    pub group: String,
    /// What it means, in a sentence or two.
    pub says: String,
    /// Spellings no page uses but a person may type into the search.
    #[serde(default)]
    pub search: Vec<String>,
}

impl Term {
    /// The term's name and its other spellings.
    pub fn spellings(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.also.iter().map(String::as_str))
    }

    /// Every way a person may type it.
    pub fn typed(&self) -> impl Iterator<Item = &str> {
        self.spellings()
            .chain(self.search.iter().map(String::as_str))
    }

    /// The page that explains it, from `docs/`, and the heading on it.
    pub fn target(&self) -> (&str, Option<&str>) {
        self.goes_to
            .split_once('#')
            .map_or((self.goes_to.as_str(), None), |(page, id)| (page, Some(id)))
    }
}

/// Two spellings a reader would take for one: capitals and a plural make no difference.
fn alike(spelling: &str) -> String {
    let lower = spelling.to_lowercase();
    lower.strip_suffix('s').map(str::to_string).unwrap_or(lower)
}

/// The list as it is in the file.
///
/// # Errors
///
/// When it does not parse.
pub fn read(text: &str) -> serde_json::Result<Vec<Term>> {
    serde_json::from_str(text)
}

/// The glossary's Markdown: the start of the page as it is on disk, which a person writes, then
/// an entry for each term.
///
/// `used` has the pages that use each term, in the order of the manifest: they close its entry.
pub fn glossary(on_disk: &str, terms: &[Term], nav: &Nav, used: &[Vec<&Entry>]) -> String {
    let head = on_disk.split("\n## ").next().unwrap_or_default().trim_end();
    let mut out = format!("{head}\n");
    let mut group = "";
    for (at, term) in terms.iter().enumerate() {
        if term.group != group {
            group = &term.group;
            let _ = write!(out, "\n## {group}\n");
        }
        let _ = write!(out, "\n### {}\n\n{}\n", term.name, term.says);
        let also: Vec<&str> = term
            .also
            .iter()
            .filter(|a| !a.eq_ignore_ascii_case(&term.name))
            .map(String::as_str)
            .collect();
        if !also.is_empty() {
            let _ = write!(out, "\nAlso: {}.\n", also.join(", "));
        }
        let (page, heading) = term.target();
        let hash = heading.map(|h| format!("#{h}")).unwrap_or_default();
        let (name, address) = if page == PAGE {
            let name = terms.iter().find(|t| {
                heading.is_some_and(|h| h.trim_end_matches("-1") == super::markdown::slug(&t.name))
            });
            (name.map_or("", |t| t.name.as_str()), String::new())
        } else {
            (
                nav.page(page).map_or(page, |p| p.title.as_str()),
                super::relative(PAGE, page),
            )
        };
        let _ = write!(out, "\nMore about it: [{name}]({address}{hash}).\n");
        let links: Vec<String> = used
            .get(at)
            .into_iter()
            .flatten()
            // The page that explains it has just been named.
            .filter(|entry| entry.file != page)
            .map(|entry| format!("[{}]({})", entry.title, super::relative(PAGE, &entry.file)))
            .collect();
        let (first, more) = links.split_at(links.len().min(MAX_USED));
        if !first.is_empty() {
            let _ = write!(out, "\n{USED_ON} {}.\n", first.join(", "));
        }
        if !more.is_empty() {
            let (n, more) = (more.len(), more.join(", "));
            let _ = write!(
                out,
                "\n<details>\n<summary>and {n} more</summary>\n\n{more}.\n\n</details>\n"
            );
        }
    }
    out
}

/// The list for the box that opens over a word: the id of each term's glossary entry, with its
/// name and what it means.
///
/// # Errors
///
/// When it cannot be written as JSON, which no text does.
pub fn file(terms: &[Term], ids: &[String]) -> serde_json::Result<String> {
    let lines = terms
        .iter()
        .zip(ids)
        .map(|(t, id)| {
            Ok(format!(
                "{}:{}",
                serde_json::to_string(id)?,
                serde_json::to_string(&(&t.name, &t.says))?
            ))
        })
        .collect::<serde_json::Result<Vec<_>>>()?;
    Ok(format!("{{\n{}\n}}\n", lines.join(",\n")))
}

/// The id of each term's entry in the glossary, in the list's order.
pub fn ids(glossary: &str) -> Vec<String> {
    headings(glossary)
        .into_iter()
        .filter(|h| h.level == 3)
        .map(|h| h.id)
        .collect()
}

/// What is wrong with the list. `page` gives the headings of a page of the website.
pub fn problems<'a>(terms: &[Term], page: impl Fn(&str) -> Option<&'a [Heading]>) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |term: &Term, why: String| {
        out.push(format!("docs/terms.json: {:?} {why}", term.name));
    };
    for (at, term) in terms.iter().enumerate() {
        let (file, heading) = term.target();
        match page(file) {
            None => say(
                term,
                format!("goes to {file}, which is not a page of docs/nav.json"),
            ),
            Some(known) => {
                if let Some(id) = heading.filter(|id| !known.iter().any(|h| h.id == *id)) {
                    say(term, format!("goes to #{id}, which docs/{file} does not have: name the heading that explains it"));
                }
            }
        }
        let words = term.says.split_whitespace().count();
        if words < 3 {
            say(
                term,
                "has no sentence: say in plain words what it is".into(),
            );
        } else if words > MAX_WORDS {
            say(
                term,
                format!("says {words} words; {MAX_WORDS} at most fit in its box"),
            );
        }
        for other in terms.iter().filter(|t| *t != term) {
            let taken = |s: &&String| other.spellings().any(|t| alike(t) == alike(s));
            if let Some(typed) = term.search.iter().find(taken) {
                say(
                    term,
                    format!(
                        "is found by {typed:?}, which is {:?} already: leave it out",
                        other.name
                    ),
                );
            }
        }
        for other in &terms[..at] {
            // A name with capitals may stand beside an ordinary word: PIN and pin.
            let pair = matches!((term.how, other.how), (How::N, How::H) | (How::H, How::N));
            for mine in term.spellings() {
                if let Some(theirs) = other.spellings().find(|t| alike(t) == alike(mine)) {
                    if !pair || mine == theirs {
                        say(
                            term,
                            format!(
                                "is spelled {mine:?}, which {:?} has too: one word, one meaning",
                                other.name
                            ),
                        );
                    }
                }
            }
        }
    }
    out
}
