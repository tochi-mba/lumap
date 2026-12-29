//! The part of `cargo xtask check-docs` that reads names off the screen: every interface name a
//! document puts in *italic* or **bold** must be a string the code has. (The keyboard, OSC and
//! command line pages are written from the code, so they need no check here.)
//!
//! A label is looked for in the string literals of every `.rs` file under `crates/`. A literal
//! with `{...}` placeholders (`format!("Open {out} window")`) matches any text in their place,
//! and an emphasised phrase with `...` or `…` in it (a quoted message cut short) matches any text
//! there. Case is ignored, so "*Now playing, atelier*" matches `"Now playing, {}"`. A menu path
//! (`*Menu > Settings… > Updates*`) is looked up one part at a time.
//!
//! Prose emphasis that is not a label (a look's name stressed in a sentence, a word in italics)
//! goes in [`PROSE`], which is kept short: when a phrase is wrong, fix the document.

use std::collections::BTreeSet;

/// Emphasised phrases that are prose, not interface names. Keep it short: most emphasis that is
/// not on screen should not be emphasised.
pub const PROSE: &[&str] = &[
    // Names that are not lumap's: a product, another app's setting, a card title on the site.
    "Xbox controllers",
    "Clear Flags",
    "SafeMap",
    "API key",
    "Bitfocus Companion",
    "LLM",
    "USB tethering",
    "Automations & APIs",
    "KlakSpout",
    // A show named by the person who made it.
    "Living room, 22 December",
];

/// The longest phrase read as a label; longer emphasis is a sentence.
const MAX_LABEL: usize = 60;

/// An emphasised phrase of a document and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emphasis {
    /// 1-based line.
    pub line: usize,
    /// The phrase, as written (tags stripped and entities decoded on the site).
    pub text: String,
    /// Whether it is bold and opens its line or list item: a run-in heading
    /// ("**Which network.** ...", "**One undo step each**, named ..."), not a control. On the
    /// site, a `<strong>` that opens a table cell (it names the row).
    pub lead: bool,
}

/// The contents of every string literal in Rust `source`, with comments skipped and escapes
/// read (`\n`, `\"`, `\\`, `\u{..}`, and a `\` at the end of a line, which drops the newline
/// and the next line's leading spaces, as Rust does).
#[must_use]
pub fn string_literals(source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '/' if next == Some('/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if next == Some('*') => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            'r' if (next == Some('"') || next == Some('#'))
                && !chars[..i]
                    .last()
                    .is_some_and(|p| p.is_ascii_alphanumeric() || *p == '_') =>
            {
                let mut j = i + 1;
                let mut hashes = 0;
                while chars.get(j) == Some(&'#') {
                    hashes += 1;
                    j += 1;
                }
                if chars.get(j) != Some(&'"') {
                    i += 1;
                    continue;
                }
                j += 1;
                let start = j;
                loop {
                    if j >= chars.len() {
                        break;
                    }
                    if chars[j] == '"' && (0..hashes).all(|h| chars.get(j + 1 + h) == Some(&'#')) {
                        break;
                    }
                    j += 1;
                }
                out.push(chars[start..j.min(chars.len())].iter().collect());
                i = j + 1 + hashes;
            }
            '"' => {
                let (text, end) = cooked(&chars, i + 1);
                out.push(text);
                i = end + 1;
            }
            '\'' => i = skip_char_literal(&chars, i),
            _ => i += 1,
        }
    }
    out
}

/// A normal string literal starting at `start` (just after its `"`): its text and the index of
/// the closing `"`.
pub(crate) fn cooked(chars: &[char], start: usize) -> (String, usize) {
    let mut text = String::new();
    let mut j = start;
    while j < chars.len() && chars[j] != '"' {
        if chars[j] == '\\' && j + 1 < chars.len() {
            j += 1;
            match chars[j] {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                '\n' | '\r' => {
                    while j + 1 < chars.len() && chars[j + 1].is_whitespace() {
                        j += 1;
                    }
                }
                'u' => {
                    let close = chars[j..].iter().position(|c| *c == '}').map(|p| j + p);
                    if let Some(close) = close {
                        let hex: String = chars[j + 2..close].iter().collect();
                        if let Some(ch) =
                            u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                        {
                            text.push(ch);
                        }
                        j = close;
                    }
                }
                other => text.push(other),
            }
        } else {
            text.push(chars[j]);
        }
        j += 1;
    }
    (text, j)
}

/// Past a char literal (`'a'`, `'\''`, `'"'`) at `i`, or one past a lifetime's `'`.
pub(crate) fn skip_char_literal(chars: &[char], i: usize) -> usize {
    match (chars.get(i + 1), chars.get(i + 2)) {
        (Some('\\'), _) => {
            let mut j = i + 2;
            while j < chars.len() && chars[j] != '\'' {
                j += 1;
            }
            // `'\''`: the quote right after the backslash is the char, not the end.
            if j == i + 2 {
                j += 1;
                while j < chars.len() && chars[j] != '\'' {
                    j += 1;
                }
            }
            j + 1
        }
        (Some(_), Some('\'')) => i + 3,
        _ => i + 1,
    }
}

/// The *italic* and **bold** phrases of a Markdown document, outside code spans,
/// fenced blocks, links' targets and HTML comments. One that runs on over the end of a line is
/// read whole, and is on the line it begins on.
#[must_use]
pub fn markdown_emphasis(text: &str) -> Vec<Emphasis> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut block: Vec<&str> = Vec::new();
    let mut start = 1;
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let fence = trimmed.starts_with("```");
        let alone = trimmed.is_empty() || trimmed.starts_with(['#', '|', '>']) || fence || fenced;
        if alone || item_body(trimmed).is_some() {
            block_emphasis(&block, start, &mut out);
            block.clear();
        }
        fenced ^= fence;
        if fence || fenced {
            continue;
        }
        if block.is_empty() {
            start = idx + 1;
        }
        block.push(line);
        if alone {
            block_emphasis(&block, start, &mut out);
            block.clear();
        }
    }
    block_emphasis(&block, start, &mut out);
    out
}

/// The text of a list item (`- `, `* `, `1. `), when `line` begins one.
fn item_body(line: &str) -> Option<&str> {
    line.strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| {
            let digits = line.chars().take_while(char::is_ascii_digit).count();
            (digits > 0)
                .then(|| line[digits..].strip_prefix(". "))
                .flatten()
        })
}

/// The emphasis of one paragraph, list item, heading or table row, whose first line is `start`.
fn block_emphasis(lines: &[&str], start: usize, out: &mut Vec<Emphasis>) {
    let plain = without_code_spans(&lines.join("\n"));
    let body = plain.trim_start();
    let body = item_body(body).unwrap_or(body);
    let first = out.len();
    for (at, phrase) in delimited(&plain, "**")
        .into_iter()
        .chain(single_star(&plain))
    {
        out.push(Emphasis {
            line: start + plain[..at].matches('\n').count(),
            lead: body.starts_with(&format!("**{phrase}**")),
            text: phrase.lines().map(str::trim).collect::<Vec<_>>().join(" "),
        });
    }
    out[first..].sort_by_key(|e| e.line);
}

/// A line with its `code spans` blanked (so a `*` inside one is not emphasis).
fn without_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '\n' {
            out.push(c);
        } else if c == '`' {
            in_code = !in_code;
            out.push(' ');
        } else if in_code {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// The phrases between pairs of `mark` in a text, each with where it begins.
fn delimited(text: &str, mark: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find(mark) {
        let start = from + open + mark.len();
        let Some(len) = text[start..].find(mark) else {
            break;
        };
        out.push((start, text[start..start + len].to_string()));
        from = start + len + mark.len();
    }
    out
}

/// The phrases between single `*` (not part of `**`, not a list bullet, not `x * y`), each with
/// where it begins.
fn single_star(text: &str) -> Vec<(usize, String)> {
    // As long as `text`, so that places in one are places in the other.
    let text = text.replace("**", "\u{0}\u{0}");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('*') {
        let start = from + open + 1;
        if text[start..].starts_with([' ', '\n']) {
            from = start;
            continue;
        }
        let Some(len) = text[start..].find('*') else {
            break;
        };
        let phrase = &text[start..start + len];
        if !phrase.ends_with(' ') && !phrase.is_empty() {
            out.push((start, phrase.replace('\u{0}', "")));
        }
        from = start + len + 1;
    }
    out
}

/// The `<em>` and `<strong>` phrases of an HTML page, with tags stripped and entities decoded.
#[must_use]
pub fn html_emphasis(text: &str) -> Vec<Emphasis> {
    let mut out = Vec::new();
    for tag in ["em", "strong"] {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        let mut from = 0;
        while let Some(rel) = text[from..].find(&open) {
            let start = from + rel + open.len();
            let Some(end) = text[start..].find(&close).map(|e| start + e) else {
                break;
            };
            let inner = &text[start..end];
            if !inner.contains("<code") {
                // A `<td><strong>` heads a table row: it names the row, not a control.
                let lead = text[..start - open.len()].ends_with("<td>");
                out.push(Emphasis {
                    line: text[..start].matches('\n').count() + 1,
                    text: super::strip_tags(inner),
                    lead,
                });
            }
            from = end;
        }
    }
    out.sort_by_key(|e| e.line);
    out
}

/// Whether an emphasised phrase reads like an interface name: it starts with a capital letter,
/// is shorter than [`MAX_LABEL`], has no code in it and does not end a sentence with a colon.
#[must_use]
pub fn looks_like_label(phrase: &str) -> bool {
    let p = phrase.trim();
    p.chars().next().is_some_and(char::is_uppercase)
        && p.chars().count() < MAX_LABEL
        && !p.contains('`')
        && !p.ends_with(':')
        && !p.ends_with('?')
        && !p.contains('\n')
}

/// Lower case, typographic marks folded to ASCII (`…` to `...`, curly quotes to straight, the
/// non-breaking space to a space) and runs of spaces collapsed.
#[must_use]
pub fn fold(text: &str) -> String {
    let t = text
        .replace('…', "...")
        .replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
        .replace(['\u{a0}', '\n'], " ")
        .to_lowercase();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The fixed pieces of a literal between its `{...}` placeholders.
fn pieces(literal: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut depth = 0;
    let mut chars = literal.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                if let Some(s) = out.last_mut() {
                    s.push('{');
                }
            }
            '}' if depth == 0 && chars.peek() == Some(&'}') => {
                chars.next();
                if let Some(s) = out.last_mut() {
                    s.push('}');
                }
            }
            '{' => depth += 1,
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    out.push(String::new());
                }
            }
            _ if depth > 0 => {}
            _ => {
                if let Some(s) = out.last_mut() {
                    s.push(c);
                }
            }
        }
    }
    out
}

/// The code's strings, folded, ready to look labels up in.
#[derive(Debug, Default)]
pub struct Strings {
    /// Every literal without placeholders, folded, joined by a separator no label contains.
    plain: String,
    /// The same literals, each whole.
    literals: BTreeSet<String>,
    /// The literals with placeholders, as their folded fixed pieces.
    templates: Vec<Vec<String>>,
}

impl Strings {
    /// Collects the literals of every source given.
    #[must_use]
    pub fn new<'a>(sources: impl IntoIterator<Item = &'a str>) -> Self {
        let mut strings = Self::default();
        for source in sources {
            for lit in string_literals(source) {
                let parts = pieces(&lit);
                if parts.len() > 1 {
                    strings
                        .templates
                        .push(parts.iter().map(|p| fold(p)).collect());
                }
                strings.add_text(&lit);
                strings.literals.insert(fold(&lit));
            }
        }
        strings
    }

    /// Adds a whole text (a page or a script) to look labels up in.
    pub fn add_text(&mut self, text: &str) {
        self.plain.push_str(&fold(text));
        self.plain.push('\u{1}');
    }

    /// Whether the code has `label` (folded), allowing `...` in it to stand for any text.
    #[must_use]
    pub fn has(&self, label: &str) -> bool {
        let wanted: Vec<String> = fold(label)
            .split("...")
            .map(|s| s.trim_matches([' ', ',']).to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if wanted.is_empty() {
            return true;
        }
        // Most names are a whole literal: the set answers those without reading every string.
        wanted.iter().all(|w| self.is_literal(w) || self.says(w))
            || (wanted.len() == 1
                && self
                    .templates
                    .iter()
                    .any(|t| template_matches(t, &wanted[0], |v| self.is_literal(v))))
    }

    /// Whether `words` (folded) are the whole of a literal.
    fn is_literal(&self, words: &str) -> bool {
        self.literals.contains(words)
    }

    /// Whether a literal holds `words` (folded) as whole words: "Pin" is not in "Pinned here".
    fn says(&self, words: &str) -> bool {
        let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
        let starts = words.starts_with(char::is_alphanumeric);
        let ends = words.ends_with(char::is_alphanumeric);
        self.plain.match_indices(words).any(|(at, _)| {
            (!starts || edge(self.plain[..at].chars().next_back()))
                && (!ends || edge(self.plain[at + words.len()..].chars().next()))
        })
    }
}

/// Whether `text` can be what a literal with fixed `pieces` prints, whole or cut short at its end.
///
/// What the literal says itself has to carry the name, or `"{n} solids"` would vouch for
/// "Patterns & Solids" and `"Show {id}"` for "Show on wall". So it needs four letters, and one of:
/// half of the letters of `text`; eight letters of its own at the start; two fixed pieces, both in
/// `text` and a quarter of its letters (or `"The {} on {}"` would vouch for every longer name with
/// "on" in it); or values that are strings of the code themselves (`known`), as in `"{} guide"` for
/// "Design guide".
fn template_matches(pieces: &[String], text: &str, known: impl Fn(&str) -> bool) -> bool {
    let letters = |s: &str| s.chars().filter(|c| c.is_alphabetic()).count();
    let mut pieces: Vec<&str> = pieces.iter().map(|p| p.trim()).collect();
    // A name is looked up without the full stop after it.
    if let Some(last) = pieces.last_mut() {
        *last = last.trim_end_matches('.').trim_end();
    }
    let opens = pieces.first().is_some_and(|p| letters(p) > 0);
    let (mut at, mut said, mut met) = (0, 0, 0);
    let mut values = Vec::new();
    let mut cut = false;
    for (nth, piece) in pieces.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
        let Some(found) = text[at..].find(piece) else {
            if at == 0 {
                return false;
            }
            // A name may quote only the start of a message: what is left of it is a
            // placeholder's value and then the start of this piece.
            let left = &text[at..];
            let rest = left
                .char_indices()
                .map(|(k, _)| left[k..].trim_start())
                .find(|r| !r.is_empty() && piece.starts_with(r));
            let Some(rest) = rest else {
                return false;
            };
            said += letters(rest);
            cut = true;
            break;
        };
        if nth == 0 && found > 0 {
            return false;
        }
        values.push(text[at..at + found].trim());
        at += found + piece.len();
        said += letters(piece);
        met += 1;
    }
    values.push(text[at..].trim());
    values.retain(|v| !v.is_empty());
    let ends = cut || at == text.len() || pieces.last().is_some_and(|p| p.is_empty());
    if !ends || said < 4 {
        return false;
    }
    said * 2 >= letters(text)
        || (opens && said >= 8)
        || (met >= 2 && !cut && said * 4 >= letters(text))
        || (!cut && !values.is_empty() && values.into_iter().all(known))
}

/// A phrase with every `(` ... `)` that holds only spaces (a code span blanked out) removed.
fn blank_parens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        match after.find(')') {
            Some(close) if after[..close].trim().is_empty() => {
                out.push_str(rest[..open].trim_end());
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A phrase with every `<placeholder>` written as `...`, which matches anything. Markdown writes
/// one as `\<placeholder>`, so that it is not taken for HTML.
fn placeholders_to_dots(text: &str) -> String {
    let text = text.replace("\\<", "<");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str("...");
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// Whether a file or folder under `crates/` holds tests and what they stand on, by its name:
/// `tests`, `song_tests.rs` and `tests_v2.rs` do, `test_shot.rs` is a card of the app.
#[must_use]
pub fn is_for_tests(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    stem.split('_').any(|part| part == "tests") || stem.ends_with("_test") || stem == "testroom"
}

/// Rust `source` without the modules or functions of tests written in it, including indented
/// `#[cfg(test)]` items inside `impl` blocks. One in a file of its own (`mod tests;`) says
/// nothing here, and what comes after either is still read.
#[must_use]
pub fn without_tests(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();
        if trimmed != "#[cfg(test)]" {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let indent = line.len() - trimmed.len();
        // Skip additional attributes (including multi-line ones) until the item header.
        let mut attr_depth = 0isize;
        let item = lines.by_ref().find(|l| {
            let t = l.trim();
            if attr_depth > 0 {
                attr_depth += t.matches('(').count() as isize - t.matches(')').count() as isize;
                return false;
            }
            if t.starts_with("#[") {
                attr_depth += t.matches('(').count() as isize - t.matches(')').count() as isize;
                return false;
            }
            !t.is_empty() && !t.starts_with("//")
        });
        // Skip the body of a braced item (including multi-line signatures) until matching `}`.
        if let Some(head) = item {
            let t = head.trim_end();
            if t.ends_with(['{', '(']) {
                let mut saw_open = t.ends_with('{');
                let mut depth = i32::from(saw_open);
                for body_line in lines.by_ref() {
                    let bt = body_line.trim_start();
                    let bindent = body_line.len() - bt.len();
                    if !saw_open {
                        if body_line.trim_end().ends_with('{') {
                            saw_open = true;
                            depth = 1;
                        } else if body_line.trim_end().ends_with(';') {
                            break;
                        }
                        continue;
                    }
                    depth += bt.matches('{').count() as i32 - bt.matches('}').count() as i32;
                    if depth <= 0 || (bindent == indent && bt == "}") {
                        break;
                    }
                }
            }
        }
    }
    out
}

/// The heading of `docs/ordinary-names.txt` over the words that open a paragraph of a guide: they
/// need not be in the app, and must open one.
const RUN_IN: &str = "# opens a paragraph";

/// The bold phrases of a document that open a line or a list item.
#[must_use]
pub fn run_in_headings(text: &str) -> Vec<String> {
    markdown_emphasis(text)
        .into_iter()
        .filter(|e| e.lead)
        .map(|e| bare(&e.text))
        .collect()
}

/// Whether a phrase is one of [`PROSE`].
fn in_prose(phrase: &str) -> bool {
    PROSE.iter().any(|p| fold(p) == fold(phrase))
}

/// A name folded, without a leading `+` or punctuation after it.
fn bare(name: &str) -> String {
    let text = fold(name);
    let text = text.strip_prefix("+ ").unwrap_or(&text);
    text.trim_end_matches(['.', ',', ';', ':']).trim().into()
}

/// The entries of the list of ordinary names (`file`, with contents `list`) that excuse a name
/// nothing has: one that no string of the app says, unless it is in [`PROSE`], or stands under
/// [`RUN_IN`] and still opens a paragraph (`run_in`, from [`run_in_headings`]).
#[must_use]
pub fn stale_ordinary(file: &str, list: &str, strings: &Strings, run_in: &[String]) -> Vec<String> {
    let mut heading = "";
    let mut out = Vec::new();
    for (at, line) in list.lines().enumerate() {
        let line = line.trim();
        if line.starts_with('#') {
            heading = line;
        } else if !line.is_empty() {
            let why = if heading.starts_with(RUN_IN) {
                (!run_in.contains(&bare(line))).then_some("opens no paragraph of a guide now")
            } else {
                (!in_prose(line) && !strings.has(line.strip_prefix("+ ").unwrap_or(line)))
                    .then_some(
                    "is in no string in crates/: put the app's own words on the pages that name \
                     it, and delete it here",
                )
            };
            out.extend(why.map(|why| format!("{file}:{}: {line:?} {why}", at + 1)));
        }
    }
    out
}

/// Every emphasised label of a document that the code does not have, as `file:line: ...`.
#[must_use]
pub fn missing_labels(file: &str, text: &str, strings: &Strings) -> Vec<String> {
    let file_is_html = std::path::Path::new(file)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("html"));
    let found = if file_is_html {
        html_emphasis(text)
    } else {
        markdown_emphasis(text)
    };
    let mut problems = Vec::new();
    for e in found {
        let raw = e.text.trim();
        if e.lead {
            continue;
        }
        let text = placeholders_to_dots(&blank_parens(raw));
        for part in text
            .replace(" -> ", " > ")
            .replace(['→', '▸'], ">")
            .split(" > ")
            .flat_map(|p| p.split('>'))
        {
            let part = part.trim().trim_end_matches(['.', ',', ';']).trim();
            if !looks_like_label(part) || in_prose(part) || strings.has(part) {
                continue;
            }
            problems.push(format!(
                "{file}:{}: names \"{part}\", which is in no string in crates/ (renamed? or add it to PROSE in xtask/src/docs_labels.rs if it is not a label)",
                e.line
            ));
        }
    }
    problems
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "docs_labels_tests.rs"]
mod tests;
