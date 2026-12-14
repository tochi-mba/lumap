//! The part of `cargo xtask check-docs` that reads names off the screen: every interface name a
//! document puts in *italic* or **bold** must be a string the code has, and the keyboard tables
//! must list exactly the keys of the app's own cheat sheet.
//!
//! A label is looked for in the string literals of every `.rs` file under `crates/`. A literal
//! with `{...}` placeholders (`format!("Open {out} window")`) matches any text in their place,
//! and an emphasised phrase with `...` or `…` in it (a quoted message cut short) matches any text
//! there. Case is ignored, so "*Now playing, atelier*" matches `"Now playing, {}"`. A menu path
//! (`*Menu > Settings… > Updates*`) is looked up one part at a time.
//!
//! Prose emphasis that is not a label (a look's name stressed in a sentence, a word in italics)
//! goes in [`PROSE`], which is kept short: when a phrase is wrong, fix the document.

/// Emphasised phrases that are prose, not interface names. Keep it short: most emphasis that is
/// not on screen should not be emphasised.
pub const PROSE: &[&str] = &[
    // Names that are not lumap's: a product, another app's setting, a card title on the site.
    "Xbox controllers",
    "Clear Flags",
    "SafeMap",
    "Automations & APIs",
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
fn cooked(chars: &[char], start: usize) -> (String, usize) {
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
fn skip_char_literal(chars: &[char], i: usize) -> usize {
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
/// fenced blocks, links' targets and HTML comments.
#[must_use]
pub fn markdown_emphasis(text: &str) -> Vec<Emphasis> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (idx, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let plain = without_code_spans(line);
        let body = plain.trim_start();
        let body = body
            .strip_prefix("- ")
            .or_else(|| body.strip_prefix("* "))
            .or_else(|| {
                let digits = body.chars().take_while(char::is_ascii_digit).count();
                (digits > 0)
                    .then(|| body[digits..].strip_prefix(". "))
                    .flatten()
            })
            .unwrap_or(body);
        for phrase in delimited(&plain, "**")
            .into_iter()
            .chain(single_star(&plain))
        {
            let lead = body.starts_with(&format!("**{phrase}**"));
            out.push(Emphasis {
                line: idx + 1,
                text: phrase,
                lead,
            });
        }
    }
    out
}

/// A line with its `code spans` blanked (so a `*` inside one is not emphasis).
fn without_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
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

/// The phrases between pairs of `mark` on a line.
fn delimited(line: &str, mark: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find(mark) {
        let after = &rest[open + mark.len()..];
        let Some(close) = after.find(mark) else {
            break;
        };
        out.push(after[..close].to_string());
        rest = &after[close + mark.len()..];
    }
    out
}

/// The phrases between single `*` (not part of `**`, not a list bullet, not `x * y`).
fn single_star(line: &str) -> Vec<String> {
    let stripped = line.replace("**", "\u{0}\u{0}");
    let body = stripped.trim_start();
    let body = body.strip_prefix("* ").unwrap_or(body);
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('*') {
        let after = &rest[open + 1..];
        if after.starts_with(' ') {
            rest = after;
            continue;
        }
        let Some(close) = after.find('*') else {
            break;
        };
        let phrase = &after[..close];
        if !phrase.ends_with(' ') && !phrase.is_empty() {
            out.push(phrase.replace('\u{0}', ""));
        }
        rest = &after[close + 1..];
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
                strings.plain.push_str(&fold(&lit));
                strings.plain.push('\u{1}');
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
        wanted.iter().all(|w| self.plain.contains(w.as_str()))
            || (wanted.len() == 1
                && self
                    .templates
                    .iter()
                    .any(|t| template_matches(t, &wanted[0])))
    }
}

/// Whether `text` can be what a literal with fixed `pieces` prints: every piece is in it, in
/// order. Pieces with fewer than four letters between them say too little to match on.
fn template_matches(pieces: &[String], text: &str) -> bool {
    let fixed: Vec<&str> = pieces
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    let letters: usize = fixed
        .iter()
        .map(|p| p.chars().filter(|c| c.is_alphabetic()).count())
        .sum();
    if letters < 4 {
        return false;
    }
    let mut at = 0;
    for piece in fixed {
        let Some(found) = text[at..].find(piece) else {
            // A label may quote only the start of a message: what is left of it is a
            // placeholder's value and then the start of this piece.
            let left = &text[at..];
            return at > 0
                && left.char_indices().any(|(k, _)| {
                    let rest = left[k..].trim_start();
                    !rest.is_empty() && piece.starts_with(rest)
                });
        };
        at += found + piece.len();
    }
    true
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

/// A phrase with every `<placeholder>` written as `...`, which matches anything.
fn placeholders_to_dots(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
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
            if !looks_like_label(part)
                || PROSE.iter().any(|p| fold(p) == fold(part))
                || strings.has(part)
            {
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

/// One key of the app's cheat sheet (`SHORTCUTS` in `panels/widgets.rs`), folded for comparing.
#[must_use]
pub fn fold_key(key: &str) -> String {
    key.replace(['–', '—'], "-")
        .replace('×', "x")
        .replace('`', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The keys of `const SHORTCUTS` in Rust source: the first string of every `("key", "what")`
/// pair inside it.
#[must_use]
pub fn shortcut_keys(source: &str) -> Vec<String> {
    let Some(start) = source.find("SHORTCUTS: &[") else {
        return Vec::new();
    };
    let body = &source[start..];
    let body = &body[..body.find("\n];").unwrap_or(body.len())];
    let literals = string_literals(body);
    // Group names stand alone; pairs are a key then a description. A group is a literal
    // followed by a line that opens `&[`.
    let mut keys = Vec::new();
    let lines: Vec<&str> = body.lines().collect();
    let mut groups = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if lines
            .get(i + 1)
            .is_some_and(|n| n.trim_start().starts_with("&["))
        {
            groups.extend(string_literals(line));
        }
    }
    let mut rest: Vec<String> = literals
        .into_iter()
        .filter(|l| !groups.contains(l))
        .collect();
    while rest.len() >= 2 {
        keys.push(fold_key(&rest.remove(0)));
        rest.remove(0);
    }
    keys
}

/// The first cell of every row of the Markdown tables between `heading` and the next `## `
/// heading, or of the HTML table after `heading`.
#[must_use]
pub fn key_cells(text: &str, heading: &str, html: bool) -> Vec<(usize, String)> {
    let Some(start) = text.find(heading) else {
        return Vec::new();
    };
    let base = text[..start].matches('\n').count();
    let section = &text[start..];
    let mut out = Vec::new();
    if html {
        let end = section.find("</table>").unwrap_or(section.len());
        for (i, line) in section[..end].lines().enumerate() {
            let Some(cell) = line.trim().strip_prefix("<tr><td>") else {
                continue;
            };
            let cell = &cell[..cell.find("</td>").unwrap_or(cell.len())];
            out.push((base + i + 1, fold_key(&super::strip_tags(cell))));
        }
    } else {
        let end = section[heading.len()..]
            .find("\n## ")
            .map_or(section.len(), |e| e + heading.len());
        for (i, line) in section[..end].lines().enumerate() {
            let Some(row) = line.trim().strip_prefix('|') else {
                continue;
            };
            let cell = row.split('|').next().unwrap_or("").trim();
            if cell == "Key" || cell.chars().all(|c| c == '-' || c == ':') {
                continue;
            }
            out.push((base + i + 1, fold_key(cell)));
        }
    }
    out
}

/// Keys the app has that a document's table leaves out, and keys the table has that the app
/// does not.
#[must_use]
pub fn shortcut_drift(file: &str, cells: &[(usize, String)], keys: &[String]) -> Vec<String> {
    let mut problems: Vec<String> = keys
        .iter()
        .filter(|k| !cells.iter().any(|(_, c)| c == *k))
        .map(|k| {
            format!("{file}: the keyboard table leaves out `{k}` (SHORTCUTS in panels/widgets.rs)")
        })
        .collect();
    problems.extend(
        cells
            .iter()
            .filter(|(_, c)| !keys.contains(c))
            .map(|(line, c)| format!("{file}:{line}: the keyboard table lists `{c}`, which the app's SHORTCUTS do not have")),
    );
    problems
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "docs_labels_tests.rs"]
mod tests;
