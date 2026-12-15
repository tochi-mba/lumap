//! One Markdown page to the HTML that goes inside a docs page.
//!
//! Heading ids are made the way github.com makes them, so a link to a heading works in both
//! places. Nothing in a page reaches the HTML unescaped but the few tags in [`TAGS`].

use pulldown_cmark::{
    CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd, TextMergeWithOffset,
};
use std::fmt::Write as _;
use std::ops::Range;

/// Raw HTML a page may hold: a fold, and what Markdown has no mark for. Anything else is
/// reported, so a forgotten backtick round `<id>` does not vanish from the page.
pub const TAGS: &[&str] = &[
    "<details>",
    "</details>",
    "<summary>",
    "</summary>",
    "<br>",
    "<sub>",
    "</sub>",
    "<sup>",
    "</sup>",
];

/// What a heading ends with to carry the "Studio only" tag.
const STUDIO: &str = " (Studio only)";

/// The words that start a callout, with its class.
const CALLOUTS: &[(&str, &str)] = &[
    ("Note:", "note"),
    ("Tip:", "tip"),
    ("Warning:", "warning"),
    ("Studio only:", "studio"),
];

/// One heading of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 to 6.
    pub level: u8,
    /// Its id on the page.
    pub id: String,
    /// Its text, without marks and without the "(Studio only)" ending.
    pub text: String,
    /// Whether it ends in "(Studio only)".
    pub studio: bool,
}

/// A picture, ready to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Its address from the page.
    pub src: String,
    /// Pixels across and down.
    pub size: (u32, u32),
}

/// Turns the addresses in a page into those of the website.
pub trait Resolve {
    /// The address for a link to `href`.
    fn link(&mut self, href: &str) -> Result<String, String>;
    /// The picture at `src`.
    fn picture(&mut self, src: &str) -> Result<Picture, String>;
    /// The glossary entry of the term that a link to `href` with these words explains, if it
    /// explains one.
    fn entry(&self, href: &str, words: &str) -> Option<String>;
}

/// A link the page gets from the list of terms: see [`super::links`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermLink {
    /// Where it opens: which event of the page, and how far into its text.
    pub open: (usize, usize),
    /// Where it closes.
    pub close: (usize, usize),
    /// Its address from the page.
    pub href: String,
    /// The term's id in the glossary.
    pub id: String,
}

/// The text under one heading, for the search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    /// Which of the page's headings; 0 is the title.
    pub heading: usize,
    /// The plain text under it.
    pub text: String,
}

/// A page's body.
#[derive(Debug, Default)]
pub struct Body {
    /// HTML, starting with the `h1`.
    pub html: String,
    /// What the search reads.
    pub passages: Vec<Passage>,
    /// What is wrong with the page, each with its line.
    pub problems: Vec<(usize, String)>,
}

/// `text` made safe between tags and inside a double-quoted attribute.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// A heading's id, as github.com makes it: lower case, letters, digits, `-` and `_` kept,
/// spaces to `-`, the rest dropped.
pub fn slug(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// Whether text in backticks is a key or a chord: `Ctrl+K`, `Space`, `F10`, `Alt+[`, `1-5`. A
/// digit by itself is more often a value than a key, so it stays code.
pub fn is_key(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "Ctrl",
        "Shift",
        "Alt",
        "Cmd",
        "Space",
        "Esc",
        "Escape",
        "Tab",
        "Enter",
        "Delete",
        "Backspace",
        "Home",
        "End",
        "Arrows",
        "Up",
        "Down",
        "Left",
        "Right",
        "PageUp",
        "PageDown",
    ];
    let one = |part: &str| {
        let mut chars = part.chars();
        let single = match (chars.next(), chars.next()) {
            (Some(c), None) => c.is_ascii_uppercase() || "[]?,".contains(c),
            _ => false,
        };
        let function = part
            .strip_prefix('F')
            .and_then(|n| n.parse::<u8>().ok())
            .is_some_and(|n| (1..=24).contains(&n));
        single || function || matches!(part, "1-5" | "1\u{2013}5") || WORDS.contains(&part)
    };
    let parts: Vec<&str> = text.split('+').collect();
    let (last, modifiers) = parts.split_last().unwrap_or((&"", &[]));
    modifiers
        .iter()
        .all(|m| matches!(*m, "Ctrl" | "Shift" | "Alt" | "Cmd"))
        && (one(last) || (!modifiers.is_empty() && last.len() == 1 && last.is_ascii()))
}

/// The words of the link that opens at event `at`, when they are nothing but text.
fn link_words(events: &[(Event<'_>, Range<usize>)], at: usize) -> String {
    match (events.get(at + 1), events.get(at + 2)) {
        (Some((Event::Text(words), _)), Some((Event::End(TagEnd::Link), _))) => words.to_string(),
        _ => String::new(),
    }
}

/// A page as the parser reads it: each event and where it stands.
pub fn events(text: &str) -> Vec<(Event<'_>, Range<usize>)> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    TextMergeWithOffset::new(Parser::new_ext(text, options).into_offset_iter()).collect()
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count() + 1
}

/// The headings of a page, in order, with ids unique on it.
pub fn headings(text: &str) -> Vec<Heading> {
    let mut out = Vec::new();
    let mut open: Option<(u8, String)> = None;
    for (event, _) in events(text) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                open = Some((level_number(level), String::new()));
            }
            Event::Text(t) | Event::Code(t) => {
                if let Some((_, words)) = &mut open {
                    words.push_str(&t);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                let Some((level, full)) = open.take() else {
                    continue;
                };
                let base = slug(&full);
                let mut id = base.clone();
                let mut again = 0;
                while out.iter().any(|h: &Heading| h.id == id) {
                    again += 1;
                    id = format!("{base}-{again}");
                }
                out.push(Heading {
                    level,
                    id,
                    studio: full.ends_with(STUDIO),
                    text: full.strip_suffix(STUDIO).unwrap_or(&full).to_string(),
                });
            }
            _ => {}
        }
    }
    out
}

/// 1 to 6.
pub fn level_number(level: HeadingLevel) -> u8 {
    level as u8
}

/// Raw HTML from a page: comments dropped, [`TAGS`] kept, the rest refused.
fn safe_html(raw: &str) -> Result<String, String> {
    let mut text = raw.to_string();
    while let Some(start) = text.find("<!--") {
        let end = text[start..]
            .find("-->")
            .map_or(text.len(), |e| start + e + 3);
        text.replace_range(start..end, "");
    }
    let mut out = String::new();
    let mut rest = text.trim();
    while let Some(open) = rest.find('<') {
        out.push_str(&escape(&rest[..open]));
        let close = rest[open..].find('>').map_or(rest.len(), |c| open + c + 1);
        let tag = &rest[open..close];
        if !TAGS.contains(&tag) {
            return Err(format!(
                "the HTML {tag} is not one a page may hold; put it in backticks if it is text"
            ));
        }
        out.push_str(tag);
        rest = &rest[close..];
    }
    out.push_str(&escape(rest));
    Ok(out)
}

/// The callout a paragraph at `events[at]` begins, if any.
fn callout(events: &[(Event<'_>, Range<usize>)], at: usize) -> Option<&'static str> {
    match (events.get(at + 1), events.get(at + 2)) {
        (Some((Event::Start(Tag::Strong), _)), Some((Event::Text(t), _))) => CALLOUTS
            .iter()
            .find(|(word, _)| *word == t.as_ref())
            .map(|(_, class)| *class),
        _ => None,
    }
}

/// The start of a link to where a word is explained.
fn term_tag(href: &str, id: &str) -> String {
    format!(
        "<a class=\"term\" data-term=\"{}\" href=\"{}\">",
        escape(id),
        escape(href)
    )
}

struct Writer<'a> {
    text: &'a str,
    body: Body,
    headings: Vec<Heading>,
    /// How many headings have been written.
    written: usize,
    in_heading: bool,
    in_table_head: bool,
    /// What closes each open block quote, and whether it is a callout.
    quotes: Vec<bool>,
    /// Whether the open paragraph is a callout of its own.
    paragraph_callout: bool,
    /// The fenced code being read: language and text so far.
    code: Option<(String, String)>,
    /// The raw HTML block being read.
    raw: Option<String>,
    terms: &'a [TermLink],
}

/// Renders a page. `headings` are its own, from [`headings`]; `terms` are the links it gets from
/// the list of terms, in its order.
pub fn render(
    text: &str,
    headings: &[Heading],
    terms: &[TermLink],
    resolve: &mut dyn Resolve,
) -> Body {
    let events = events(text);
    let mut w = Writer {
        text,
        body: Body::default(),
        headings: headings.to_vec(),
        written: 0,
        in_heading: false,
        in_table_head: false,
        quotes: Vec::new(),
        paragraph_callout: false,
        code: None,
        raw: None,
        terms,
    };
    let mut at = 0;
    while at < events.len() {
        let (event, range) = &events[at];
        if let Event::Start(Tag::Image { dest_url, .. }) = event {
            let mut alt = String::new();
            while !matches!(events[at].0, Event::End(TagEnd::Image)) {
                if let Event::Text(t) | Event::Code(t) = &events[at].0 {
                    alt.push_str(t);
                }
                at += 1;
            }
            w.picture(dest_url, &alt, range.start, resolve);
        } else {
            w.event(&events, at, resolve);
        }
        at += 1;
    }
    if w.body.html.matches("<details>").count() != w.body.html.matches("</details>").count() {
        w.body
            .problems
            .push((1, "a <details> is not closed".into()));
    }
    w.body
}

impl Writer<'_> {
    fn problem(&mut self, offset: usize, why: String) {
        self.body.problems.push((line_of(self.text, offset), why));
    }

    fn push(&mut self, html: &str) {
        self.body.html.push_str(html);
    }

    /// Adds to the text the search reads under the current heading.
    fn say(&mut self, words: &str) {
        if self.in_heading || self.written == 0 {
            return;
        }
        let heading = self.written - 1;
        if self.body.passages.last().map(|p| p.heading) != Some(heading) {
            self.body.passages.push(Passage {
                heading,
                text: String::new(),
            });
        }
        if let Some(p) = self.body.passages.last_mut() {
            p.text.push_str(words);
        }
    }

    fn picture(&mut self, src: &str, alt: &str, offset: usize, resolve: &mut dyn Resolve) {
        if alt.trim().is_empty() {
            self.problem(offset, format!("the picture {src} has no alt text"));
        }
        match resolve.picture(src) {
            Ok(p) => {
                let html = format!(
                    "<img src=\"{}\" alt=\"{}\" width=\"{}\" height=\"{}\" loading=\"lazy\">",
                    escape(&p.src),
                    escape(alt),
                    p.size.0,
                    p.size.1
                );
                self.push(&html);
            }
            Err(why) => self.problem(offset, why),
        }
    }

    fn event(
        &mut self,
        events: &[(Event<'_>, Range<usize>)],
        at: usize,
        resolve: &mut dyn Resolve,
    ) {
        let (event, range) = &events[at];
        match event {
            Event::Start(tag) => self.start(tag, events, at, resolve),
            Event::End(tag) => self.end(*tag, range.start),
            Event::Text(t) => {
                if let Some((_, code)) = &mut self.code {
                    code.push_str(t);
                } else {
                    let studio = self.in_heading
                        && self.headings.get(self.written).is_some_and(|h| h.studio);
                    let shown = if studio {
                        t.strip_suffix(STUDIO).unwrap_or(t)
                    } else {
                        t
                    };
                    self.words(shown, at);
                    self.say(t);
                }
            }
            Event::Code(t) => {
                let html = if is_key(t) {
                    format!("<kbd>{}</kbd>", escape(t))
                } else {
                    format!("<code>{}</code>", escape(t))
                };
                self.push(&html);
                self.say(t);
            }
            Event::SoftBreak => {
                self.push("\n");
                self.say(" ");
            }
            Event::HardBreak => {
                self.push("<br>\n");
                self.say(" ");
            }
            Event::Rule => self.push("<hr>\n"),
            Event::Html(t) | Event::InlineHtml(t) => {
                if let Some(raw) = &mut self.raw {
                    raw.push_str(t);
                } else {
                    self.html(t, range.start);
                }
            }
            _ => self.problem(
                range.start,
                "this Markdown is not one the site knows".into(),
            ),
        }
    }

    /// The text of the event at `at`, with the links to terms that open or close in it.
    fn words(&mut self, text: &str, at: usize) {
        let mut done = 0;
        for link in self.terms {
            if link.open.0 == at {
                self.push(&escape(&text[done..link.open.1]));
                done = link.open.1;
                self.push(&term_tag(&link.href, &link.id));
            }
            if link.close.0 == at {
                self.push(&escape(&text[done..link.close.1]));
                done = link.close.1;
                self.push("</a>");
            }
        }
        self.push(&escape(&text[done..]));
    }

    fn html(&mut self, raw: &str, offset: usize) {
        match safe_html(raw) {
            Ok(html) => self.push(&html),
            Err(why) => self.problem(offset, why),
        }
    }

    fn start(
        &mut self,
        tag: &Tag<'_>,
        events: &[(Event<'_>, Range<usize>)],
        at: usize,
        resolve: &mut dyn Resolve,
    ) {
        match tag {
            Tag::Paragraph => {
                let in_callout = self.quotes.last() == Some(&true);
                if let Some(class) = callout(events, at).filter(|_| !in_callout) {
                    self.paragraph_callout = true;
                    self.push(&format!(
                        "<div class=\"callout callout-{class}\" role=\"note\">"
                    ));
                }
                self.push("<p>");
            }
            Tag::Heading { level, .. } => {
                self.in_heading = true;
                let id = self
                    .headings
                    .get(self.written)
                    .map(|h| h.id.clone())
                    .unwrap_or_default();
                self.push(&format!("<h{} id=\"{id}\">", level_number(*level)));
            }
            Tag::BlockQuote(_) => {
                let class = match events.get(at + 1) {
                    Some((Event::Start(Tag::Paragraph), _)) => callout(events, at + 1),
                    _ => None,
                };
                self.quotes.push(class.is_some());
                match class {
                    Some(class) => self.push(&format!(
                        "<div class=\"callout callout-{class}\" role=\"note\">\n"
                    )),
                    None => self.push("<blockquote>\n"),
                }
            }
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(l) => l.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language, String::new()));
            }
            Tag::HtmlBlock => self.raw = Some(String::new()),
            Tag::List(None) => self.push("<ul>\n"),
            Tag::List(Some(1)) => self.push("<ol>\n"),
            Tag::List(Some(first)) => self.push(&format!("<ol start=\"{first}\">\n")),
            Tag::Item => self.push("<li>"),
            Tag::Table(_) => {
                let under = self
                    .written
                    .checked_sub(1)
                    .and_then(|i| self.headings.get(i))
                    .map(|h| escape(&h.text))
                    .unwrap_or_default();
                self.push(&format!(
                    "<div class=\"table-wrap\" tabindex=\"0\" role=\"group\" aria-label=\"Table: {under}\"><table class=\"api-table\">\n"
                ));
            }
            Tag::TableHead => {
                self.in_table_head = true;
                self.push("<thead><tr>");
            }
            Tag::TableRow => self.push("<tr>"),
            Tag::TableCell if self.in_table_head => self.push("<th scope=\"col\">"),
            Tag::TableCell => self.push("<td>"),
            Tag::Emphasis => self.push("<em>"),
            Tag::Strong => self.push("<strong>"),
            Tag::Strikethrough => self.push("<del>"),
            Tag::Link { dest_url, .. } => match resolve.link(dest_url) {
                Ok(to) => match resolve.entry(dest_url, &link_words(events, at)) {
                    Some(id) => self.push(&term_tag(&to, &id)),
                    None => self.push(&format!("<a href=\"{}\">", escape(&to))),
                },
                Err(why) => {
                    self.problem(events[at].1.start, why);
                    self.push("<a>");
                }
            },
            _ => self.problem(
                events[at].1.start,
                "this Markdown is not one the site knows".into(),
            ),
        }
    }

    fn end(&mut self, tag: TagEnd, offset: usize) {
        match tag {
            TagEnd::Paragraph => {
                self.push("</p>\n");
                if std::mem::take(&mut self.paragraph_callout) {
                    self.push("</div>\n");
                }
                self.say(" ");
            }
            TagEnd::Heading(level) => self.end_heading(level_number(level)),
            TagEnd::BlockQuote(_) => {
                let closer = if self.quotes.pop() == Some(true) {
                    "</div>\n"
                } else {
                    "</blockquote>\n"
                };
                self.push(closer);
            }
            TagEnd::CodeBlock => self.end_code(),
            TagEnd::HtmlBlock => {
                if let Some(raw) = self.raw.take() {
                    self.html(&raw, offset);
                    self.push("\n");
                }
            }
            TagEnd::List(true) => self.push("</ol>\n"),
            TagEnd::List(false) => self.push("</ul>\n"),
            TagEnd::Item => {
                self.push("</li>\n");
                self.say(" ");
            }
            TagEnd::Table => self.push("</tbody></table></div>\n"),
            TagEnd::TableHead => {
                self.in_table_head = false;
                self.push("</tr></thead>\n<tbody>\n");
            }
            TagEnd::TableRow => self.push("</tr>\n"),
            TagEnd::TableCell => {
                let closer = if self.in_table_head { "</th>" } else { "</td>" };
                self.push(closer);
                self.say(" ");
            }
            TagEnd::Emphasis => self.push("</em>"),
            TagEnd::Strong => self.push("</strong>"),
            TagEnd::Strikethrough => self.push("</del>"),
            TagEnd::Link => self.push("</a>"),
            _ => {}
        }
    }

    fn end_heading(&mut self, level: u8) {
        self.in_heading = false;
        if let Some(h) = self.headings.get(self.written).cloned() {
            if h.studio {
                self.push(" <span class=\"studio-tag\">Studio only</span>");
            }
            if level == 2 || level == 3 {
                let _ = write!(
                    self.body.html,
                    " <a class=\"heading-link\" href=\"#{}\" aria-label=\"Link to: {}\"><span aria-hidden=\"true\">#</span></a>",
                    h.id,
                    escape(&h.text)
                );
            }
        }
        self.written += 1;
        self.push(&format!("</h{level}>\n"));
    }

    fn end_code(&mut self) {
        let Some((language, code)) = self.code.take() else {
            return;
        };
        let code = code.trim_end();
        let class = language
            .split([' ', ','])
            .next()
            .filter(|l| !l.is_empty())
            .map(|l| format!(" class=\"language-{}\"", escape(l)))
            .unwrap_or_default();
        let html = format!(
            "<div class=\"code-block\"><button class=\"copy-button\" type=\"button\" data-copy=\"{}\">Copy</button><pre tabindex=\"0\"><code{class}>{}</code></pre></div>\n",
            escape(code).replace('\n', "&#10;"),
            escape(code)
        );
        self.push(&html);
        self.say(code);
        self.say(" ");
    }
}
