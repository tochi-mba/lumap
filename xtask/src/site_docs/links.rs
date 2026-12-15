//! The links a page gets by itself: the first mention of each term of `docs/terms.json` in a
//! section leads to the place that explains it. The Markdown stays as the writer wrote it.

use super::markdown::{events, level_number, Heading};
use super::terms::{How, Term};
use pulldown_cmark::{Event, Tag, TagEnd};
use std::collections::BTreeSet;
use std::ops::Range;

/// At most one link for so many words of a paragraph, a list item or a table row.
const WORDS_A_LINK: usize = 25;

/// A link to put into a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// Where it opens: which event of the page, and how far into its text.
    pub open: (usize, usize),
    /// Where it closes.
    pub close: (usize, usize),
    /// Which term of the list.
    pub term: usize,
}

/// What [`marks`] needs to know of the page it is given.
#[derive(Debug, Clone, Copy)]
pub struct PageOf<'a> {
    /// The page, from `docs/`.
    pub file: &'a str,
    /// Its headings.
    pub headings: &'a [Heading],
    /// The ids the terms have in the glossary, when the page is the glossary.
    pub entries: Option<&'a [String]>,
}

/// The text of one paragraph, list item or table row. What is no plain text (code, a link, the
/// edge of something bold) is one `\0` in it, so no term reaches across.
#[derive(Debug, Default)]
struct Block {
    text: String,
    /// Where each event's text starts in `text`: the start and the event.
    pieces: Vec<(usize, usize)>,
    /// The bold and italic phrases, and whether a link may go inside.
    phrases: Vec<(Range<usize>, bool)>,
}

impl Block {
    fn gap(&mut self) {
        self.text.push('\0');
    }

    /// The event and the place in its text of a place in the block.
    fn place(&self, at: usize) -> (usize, usize) {
        let piece = self
            .pieces
            .iter()
            .rev()
            .find(|(start, _)| *start <= at)
            .copied()
            .unwrap_or_default();
        (piece.1, at - piece.0)
    }

    /// Whether a link may stand at `range`: in plain text, or when it is the whole of a bold or
    /// italic phrase outside numbered steps. A longer phrase is a button's text or a message.
    fn free(&self, range: &Range<usize>) -> bool {
        self.phrases
            .iter()
            .filter(|(phrase, _)| phrase.start < range.end && range.start < phrase.end)
            .all(|(phrase, open)| {
                let before = &self.text[phrase.start..range.start.max(phrase.start)];
                let after = &self.text[range.end.min(phrase.end)..phrase.end];
                let edge = |text: &str| {
                    text.chars()
                        .all(|c| matches!(c, ' ' | '.' | ',' | ':' | '+' | '\0'))
                };
                *open && edge(before) && edge(after)
            })
    }
}

/// Whether `range` of `text` is whole words.
fn whole(text: &str, range: &Range<usize>) -> bool {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
    let mut before = text[..range.start].chars().rev();
    let mut after = text[range.end..].chars();
    let left = match before.next() {
        Some('.') => before.next().is_some_and(word),
        Some(c) => word(c),
        None => false,
    };
    let right = match after.next() {
        Some('.') => after.next().is_some_and(char::is_alphanumeric),
        Some(c) => word(c),
        None => false,
    };
    !left && !right
}

/// Every mention of a term in `text`, the longest first where two meet, in the text's order.
pub fn mentions(text: &str, terms: &[Term]) -> Vec<(Range<usize>, usize)> {
    let lower = text.to_ascii_lowercase();
    let mut found: Vec<(Range<usize>, usize)> = Vec::new();
    for (at, term) in terms.iter().enumerate() {
        let exact = match term.how {
            How::H => continue,
            How::N => true,
            How::W => false,
        };
        for spelling in term.spellings() {
            let (hay, needle) = if exact {
                (text, spelling.to_string())
            } else {
                (lower.as_str(), spelling.to_ascii_lowercase())
            };
            for (start, _) in hay.match_indices(&needle) {
                let end = start + needle.len();
                let plural = end + usize::from(text[end..].starts_with('s'));
                for end in [end, plural] {
                    if whole(text, &(start..end)) {
                        found.push((start..end, at));
                        break;
                    }
                }
            }
        }
    }
    found.sort_by_key(|(r, _)| (std::cmp::Reverse(r.len()), r.start));
    let mut kept: Vec<(Range<usize>, usize)> = Vec::new();
    for (range, term) in found {
        if kept
            .iter()
            .all(|(k, _)| range.end <= k.start || k.end <= range.start)
        {
            kept.push((range, term));
        }
    }
    kept.sort_by_key(|(r, _)| r.start);
    kept
}

/// The terms a page uses, for the glossary: each one named in its text, and an ordinary word only
/// where a writer linked it to its entry. `entries` are the ids of the entries.
pub fn used(text: &str, terms: &[Term], entries: &[String]) -> BTreeSet<usize> {
    let mut words = String::new();
    let mut out = BTreeSet::new();
    let mut code = false;
    for (event, _) in events(text) {
        match event {
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::End(TagEnd::CodeBlock) => code = false,
            Event::Text(t) if !code => words.push_str(&t),
            Event::SoftBreak => words.push(' '),
            Event::Start(Tag::Link { dest_url, .. }) => {
                let entry = dest_url.split_once("glossary.md#");
                out.extend(
                    entries
                        .iter()
                        .position(|e| entry.is_some_and(|(_, id)| e == id)),
                );
            }
            // Bold and links run on in a sentence; everything else ends it.
            Event::Start(Tag::Emphasis | Tag::Strong)
            | Event::End(TagEnd::Emphasis | TagEnd::Strong | TagEnd::Link) => {}
            _ => words.push('\0'),
        }
    }
    out.extend(mentions(&words, terms).into_iter().map(|(_, t)| t));
    out
}

/// The terms a writer linked by hand, for each section of the page in order.
fn by_hand(text: &str, terms: &[Term]) -> Vec<BTreeSet<usize>> {
    let mut out = vec![BTreeSet::new()];
    let mut link: Option<String> = None;
    for (event, _) in events(text) {
        match event {
            Event::Start(Tag::Heading { level, .. }) if level_number(level) <= 2 => {
                out.push(BTreeSet::new());
            }
            Event::Start(Tag::Link { .. }) => link = Some(String::new()),
            Event::Text(t) | Event::Code(t) => {
                if let Some(words) = &mut link {
                    words.push_str(&t);
                }
            }
            Event::SoftBreak => {
                if let Some(words) = &mut link {
                    words.push(' ');
                }
            }
            Event::End(TagEnd::Link) => {
                let words = link.take().unwrap_or_default();
                if let Some(section) = out.last_mut() {
                    section.extend(mentions(&words, terms).into_iter().map(|(_, t)| t));
                }
            }
            _ => {}
        }
    }
    out
}

/// Walks a page, a block at a time.
struct Walk<'a> {
    terms: &'a [Term],
    page: PageOf<'a>,
    block: Block,
    out: Vec<Mark>,
    /// The terms linked in the section so far.
    linked: BTreeSet<usize>,
    /// The headings the text is under: level and id.
    under: Vec<(u8, &'a str)>,
}

impl Walk<'_> {
    /// Whether the text being read is the place that explains `term`.
    fn explains(&self, at: usize, term: &Term) -> bool {
        let here = |id: &str| self.under.iter().any(|(_, u)| *u == id);
        if let Some(entry) = self.page.entries.and_then(|e| e.get(at)) {
            return here(entry);
        }
        let (file, heading) = term.target();
        file == self.page.file && heading.is_none_or(here)
    }

    /// Ends the block being read and links what it may.
    fn end_block(&mut self) {
        let block = std::mem::take(&mut self.block);
        let words = block.text.split([' ', '\0']).filter(|w| !w.is_empty());
        let budget = (words.count() / WORDS_A_LINK).max(1);
        let mut able: Vec<(Range<usize>, usize)> = Vec::new();
        for (range, at) in mentions(&block.text, self.terms) {
            if !self.linked.contains(&at)
                && !able.iter().any(|(_, t)| *t == at)
                && !self.explains(at, &self.terms[at])
                && block.free(&range)
            {
                able.push((range, at));
            }
        }
        // Names before words, then the order of the text.
        able.sort_by_key(|(_, at)| self.terms[*at].how != How::N);
        able.truncate(budget);
        able.sort_by_key(|(range, _)| range.start);
        for (range, term) in able {
            self.linked.insert(term);
            let last = block.place(range.end - 1);
            self.out.push(Mark {
                open: block.place(range.start),
                close: (last.0, last.1 + 1),
                term,
            });
        }
    }
}

/// The links a page gets, in its order.
pub fn marks(text: &str, page: PageOf<'_>, terms: &[Term]) -> Vec<Mark> {
    let mut sections = by_hand(text, terms).into_iter();
    let mut walk = Walk {
        terms,
        page,
        block: Block::default(),
        out: Vec::new(),
        linked: sections.next().unwrap_or_default(),
        under: Vec::new(),
    };
    let glossary = page.entries.is_some();
    if glossary {
        walk.linked.clear();
    }
    let mut headings = page.headings.iter();
    // The ordered and unordered lists the text is in.
    let mut lists: Vec<bool> = Vec::new();
    // Inside something that gets no links: a heading, a table's head, a link, a picture, code.
    let mut shut = 0_usize;
    let mut phrases: Vec<usize> = Vec::new();
    for (at, (event, _)) in events(text).into_iter().enumerate() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                walk.end_block();
                shut += 1;
                let level = level_number(level);
                walk.under.retain(|(l, _)| *l < level);
                if let Some(h) = headings.next() {
                    walk.under.push((level, &h.id));
                }
                if level <= 2 {
                    walk.linked = sections.next().unwrap_or_default();
                    if glossary {
                        walk.linked.clear();
                    }
                }
            }
            Event::Start(Tag::TableHead | Tag::CodeBlock(_) | Tag::HtmlBlock) => {
                walk.end_block();
                shut += 1;
            }
            Event::End(
                TagEnd::Heading(_) | TagEnd::TableHead | TagEnd::CodeBlock | TagEnd::HtmlBlock,
            ) => {
                walk.block = Block::default();
                shut -= 1;
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => {
                walk.block.gap();
                shut += 1;
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                shut -= 1;
                walk.block.gap();
            }
            Event::Start(Tag::List(first)) => {
                walk.end_block();
                lists.push(first.is_some());
            }
            Event::End(TagEnd::List(_)) => {
                walk.end_block();
                lists.pop();
            }
            Event::Start(Tag::Paragraph | Tag::Item | Tag::TableRow | Tag::BlockQuote(_))
            | Event::End(
                TagEnd::Paragraph | TagEnd::Item | TagEnd::TableRow | TagEnd::BlockQuote(_),
            ) => walk.end_block(),
            Event::Start(Tag::Emphasis | Tag::Strong) => {
                walk.block.gap();
                phrases.push(walk.block.text.len());
            }
            Event::End(TagEnd::Emphasis | TagEnd::Strong) => {
                let start = phrases.pop().unwrap_or_default();
                let phrase = start..walk.block.text.len();
                walk.block.phrases.push((phrase, !lists.contains(&true)));
                walk.block.gap();
            }
            Event::Text(t) if shut == 0 => {
                walk.block.pieces.push((walk.block.text.len(), at));
                walk.block.text.push_str(&t);
            }
            Event::SoftBreak => walk.block.text.push(' '),
            _ => walk.block.gap(),
        }
    }
    walk.end_block();
    walk.out
}
