//! `cargo xtask check-docs`: what the documents say, checked against what the code is.
//!
//! Two kinds of drift are caught. A count the documents state ("57 looks", "five tabs", "8
//! clock faces") is compared with the code's own list, and a default the documents name (the
//! update mode, the power thresholds) with the code's default. And every fenced `toml` block in `README.md`,
//! `docs/**/*.md` and `site/*.html` is read as a lumap project and validated, so a pasted project
//! cannot rot.
//!
//! A block that is deliberately a fragment (a few `[[sources]]` lifted out of a project) is
//! marked with the line [`FRAGMENT`] (an HTML comment, invisible when rendered) on the line
//! straight before its fence (or, on the site, before its `<div class="code-block">`), and is
//! skipped. On the site a project block is a `<code class="language-toml">`; a `<pre><code>`
//! that looks like a project without that class is reported, so it cannot escape the check.

#[path = "docs_labels.rs"]
pub mod labels;
#[path = "screen_words.rs"]
pub mod screen;
#[path = "docs_words.rs"]
pub mod wordlist;

use anyhow::Context;
use lumap_core::project::{
    widget::WidgetKind, ClockFace, GeneratorCategory, GeneratorKind, Project,
};
use std::path::Path;

/// The marker that skips the next `toml` block: it is a fragment, not a whole project.
pub const FRAGMENT: &str = "<!-- check-docs: fragment -->";

/// A count the documents may state, and the true number.
#[derive(Debug, Clone)]
pub struct CountRule {
    /// What is counted, for the report.
    pub what: &'static str,
    /// The words that follow the number (each a phrase; singular and plural both listed).
    pub nouns: &'static [&'static str],
    /// The number in the code.
    pub actual: usize,
    /// When set, only lines that contain one of these (lower case) are read for this rule.
    pub context: &'static [&'static str],
}

/// A fenced block pulled out of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// 1-based line of the block's first content line.
    pub line: usize,
    /// The heading the block sits under.
    pub heading: String,
    /// The block's text.
    pub body: String,
}

/// The value of a number written in digits or in words ("57", "seven", "thirty-three").
#[must_use]
pub fn number_value(word: &str) -> Option<usize> {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()) {
        return word.parse().ok();
    }
    let w = word.to_ascii_lowercase();
    if let Some(n) = ONES.iter().position(|o| *o == w) {
        return Some(n);
    }
    let (tens, ones) = w.split_once('-').unwrap_or((w.as_str(), ""));
    let t = TENS.iter().position(|x| *x == tens)?;
    let o = if ones.is_empty() {
        0
    } else {
        ONES.iter()
            .position(|x| *x == ones)
            .filter(|n| (1..10).contains(n))?
    };
    Some((t + 2) * 10 + o)
}

/// Lower-case words of a line, split on everything but letters, digits and hyphens; a
/// hyphenated token that starts with a number in digits ("5-tab") is split after it.
#[must_use]
pub fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in line
        .to_ascii_lowercase()
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
    {
        let token = raw.trim_matches('-');
        if token.is_empty() {
            continue;
        }
        match token.split_once('-') {
            Some((head, rest))
                if head.bytes().all(|b| b.is_ascii_digit()) && number_value(token).is_none() =>
            {
                out.push(head.to_string());
                out.extend(rest.split('-').map(ToString::to_string));
            }
            _ => out.push(token.to_string()),
        }
    }
    out
}

/// A line with its HTML tags taken out and the common entities decoded.
#[must_use]
pub fn strip_tags(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tag = false;
    for c in line.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out)
}

/// A document line as text: tags stripped on the site's pages, Markdown left as it is (a `<`
/// in Markdown is usually a placeholder such as `<id>`, not a tag).
fn plain(file: &str, raw: &str) -> String {
    if is_ext(file, "html") {
        strip_tags(raw)
    } else {
        raw.to_string()
    }
}

/// Whether `file` has the extension `ext` (any case).
fn is_ext(file: &str, ext: &str) -> bool {
    Path::new(file)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn decode_entities(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#10;", "\n")
        .replace("&amp;", "&")
}

/// Whether `line` is ordinary paragraph text that may wrap onto or from an adjacent line.
fn wraps_paragraph(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty()
        && !trimmed.starts_with('#')
        && !trimmed.starts_with('|')
        && !trimmed.starts_with("```")
}

/// Every count in `text` that disagrees with a rule, as `file:line: ...`. Up to two words may
/// sit between the number and the noun ("seven view-independent optical illusions"), including
/// across a single line wrap inside the same paragraph.
#[must_use]
pub fn stale_counts(file: &str, text: &str, rules: &[CountRule]) -> Vec<String> {
    let lines: Vec<String> = text.lines().map(|raw| plain(file, raw)).collect();
    let mut problems = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let mut lower = line.to_ascii_lowercase();
        let mut tokens = words(line);
        let cur_len = tokens.len();
        if wraps_paragraph(line) {
            if let Some(next) = lines.get(idx + 1).filter(|next| wraps_paragraph(next)) {
                let extra: Vec<String> = words(next).into_iter().take(4).collect();
                if !extra.is_empty() {
                    lower.push(' ');
                    lower.push_str(&extra.join(" "));
                    tokens.extend(extra);
                }
            }
        }
        for (i, token) in tokens.iter().enumerate().take(cur_len) {
            // "03" numbers a section; it counts nothing.
            if token.len() > 1 && token.starts_with('0') {
                continue;
            }
            let Some(n) = number_value(token) else {
                continue;
            };
            for rule in rules {
                if !rule.context.is_empty() && !rule.context.iter().any(|c| lower.contains(c)) {
                    continue;
                }
                if follows(&tokens, i + 1, rule.nouns) && n != rule.actual {
                    problems.push(format!(
                        "{file}:{}: says {n} {}, the code has {}",
                        idx + 1,
                        rule.what,
                        rule.actual
                    ));
                }
            }
        }
    }
    problems
}

/// Words that may sit between a number and what it counts ("seven view-independent optical
/// illusions"). Anything else between them means the number counts something else.
const FILLERS: &[&str] = &[
    "built-in",
    "view-independent",
    "optical",
    "art",
    "live",
    "ready-made",
    "procedural",
    "animated",
    "different",
];

/// Whether one of `nouns` starts at `start`, or after up to two [`FILLERS`], in `tokens`.
fn follows(tokens: &[String], start: usize, nouns: &[&str]) -> bool {
    nouns.iter().any(|noun| {
        let phrase: Vec<&str> = noun.split(' ').collect();
        (0..=2).any(|skip| {
            let at = start + skip;
            at + phrase.len() <= tokens.len()
                && phrase.iter().zip(&tokens[at..]).all(|(p, t)| *p == t)
                && tokens[start..at]
                    .iter()
                    .all(|t| FILLERS.contains(&t.as_str()))
        })
    })
}

/// The nearest Markdown heading above line `idx`.
fn md_heading(lines: &[&str], idx: usize) -> String {
    lines[..idx]
        .iter()
        .rev()
        .find(|l| l.starts_with('#'))
        .map_or_else(
            || "(top of the file)".into(),
            |l| l.trim_start_matches('#').trim().to_string(),
        )
}

/// Whether the nearest non-blank line before `idx` is the fragment marker.
fn marked_fragment(lines: &[&str], idx: usize) -> bool {
    lines[..idx]
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty())
        .is_some_and(|l| l.trim() == FRAGMENT)
}

/// Every fenced `toml` block of a Markdown file that is not marked as a fragment.
#[must_use]
pub fn markdown_toml_blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let fence = lines[i].trim_start();
        if !fence.starts_with("```") {
            i += 1;
            continue;
        }
        let is_toml = fence.trim_start_matches('`').trim() == "toml";
        let start = i;
        i += 1;
        while i < lines.len() && !lines[i].trim_start().starts_with("```") {
            i += 1;
        }
        if is_toml && !marked_fragment(&lines, start) {
            out.push(Block {
                line: start + 2,
                heading: md_heading(&lines, start),
                body: lines[start + 1..i.min(lines.len())].join("\n"),
            });
        }
        i += 1;
    }
    out
}

/// The text of the nearest `<h2>` or `<h3>` above byte `at` of an HTML page.
fn html_heading(text: &str, at: usize) -> String {
    let before = &text[..at];
    let pos = before
        .rfind("<h2")
        .into_iter()
        .chain(before.rfind("<h3"))
        .max();
    pos.map_or_else(
        || "(top of the page)".into(),
        |p| {
            let rest = &before[p..];
            let end = rest.find("</h").unwrap_or(rest.len());
            strip_tags(&rest[..end]).trim().to_string()
        },
    )
}

/// Every `<code class="language-toml">` block of an HTML page that is not marked as a
/// fragment, and, as problems, every `<pre><code>` that reads like a project without that
/// class.
#[must_use]
pub fn html_toml_blocks(text: &str) -> (Vec<Block>, Vec<String>) {
    const OPEN: &str = "<code class=\"language-toml\">";
    let mut blocks = Vec::new();
    let mut unmarked = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find("<code") {
        let at = from + rel;
        let open_end = text[at..].find('>').map_or(text.len(), |e| at + e + 1);
        let close = text[open_end..]
            .find("</code>")
            .map_or(text.len(), |e| open_end + e);
        let body = decode_entities(&text[open_end..close]);
        let line = text[..at].matches('\n').count() + 1;
        let heading = html_heading(text, at);
        let lines: Vec<&str> = text[..at].lines().collect();
        if text[at..].starts_with(OPEN) {
            if !marked_fragment(&lines, lines.len().saturating_sub(1)) {
                blocks.push(Block {
                    line,
                    heading,
                    body,
                });
            }
        } else if text[..at].ends_with("<pre>") && looks_like_project(&body) {
            unmarked.push(format!(
                "line {line} (under \"{heading}\"): a project in <pre><code> without class=\"language-toml\", so it is not checked"
            ));
        }
        from = close.max(at + 1);
    }
    (blocks, unmarked)
}

fn looks_like_project(body: &str) -> bool {
    body.lines().any(|l| {
        let l = l.trim();
        l.starts_with("schema_version") || l == "[[surfaces]]" || l == "[[outputs]]"
    })
}

/// Why a block is not a valid lumap project, or `None` when it reads and validates without
/// errors (warnings are allowed: a snippet need not be a finished show).
#[must_use]
pub fn project_problem(block: &Block) -> Option<String> {
    match Project::from_toml(&block.body) {
        Err(e) => Some(format!("does not read as a project: {e}")),
        Ok(project) if !project.extra.is_empty() => {
            let keys: Vec<&str> = project.extra.keys().map(String::as_str).collect();
            Some(format!("has keys lumap does not know: {}", keys.join(", ")))
        }
        Ok(project) => {
            let errors: Vec<String> = project
                .validate()
                .into_iter()
                .filter(|i| i.error)
                .map(|i| i.message)
                .collect();
            (!errors.is_empty()).then(|| format!("fails validation: {}", errors.join("; ")))
        }
    }
}

/// The variants of `enum <name>` in Rust source: lines at four spaces that start with an
/// upper-case letter.
#[must_use]
pub fn enum_variants(source: &str, name: &str) -> Vec<String> {
    let header = format!("enum {name} {{");
    let Some(start) = source.find(&header) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in source[start + header.len()..].lines() {
        if line.starts_with('}') {
            break;
        }
        let Some(rest) = line.strip_prefix("    ") else {
            continue;
        };
        if rest.starts_with(char::is_uppercase) {
            let name: String = rest
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            out.push(name);
        }
    }
    out
}

/// The variant of `enum <name>` marked `#[default]`.
#[must_use]
pub fn default_variant(source: &str, name: &str) -> Option<String> {
    let start = source.find(&format!("enum {name} {{"))?;
    let body = &source[start..];
    let body = &body[..body.find("\n}").unwrap_or(body.len())];
    let mut lines = body.lines().skip_while(|l| l.trim() != "#[default]");
    lines.next()?;
    lines
        .find(|l| !l.trim().is_empty() && !l.trim().starts_with("//"))
        .map(|l| {
            l.trim()
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect()
        })
}

/// `Mode::<Variant> => "<label>"` pairs from Rust source, first label per variant.
#[must_use]
pub fn match_labels(source: &str, prefix: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(prefix) else {
            continue;
        };
        let Some((variant, label)) = rest.split_once(" => \"") else {
            continue;
        };
        let Some(label) = label.split('"').next() else {
            continue;
        };
        if !out.iter().any(|(v, _)| v == variant) {
            out.push((variant.to_string(), label.to_string()));
        }
    }
    out
}

/// `field: <number>,` lines in the block that starts at `header` (up to its closing `}` at
/// column 0).
#[must_use]
pub fn default_numbers(source: &str, header: &str) -> Vec<(String, u64)> {
    let Some(start) = source.find(header) else {
        return Vec::new();
    };
    let body = &source[start..];
    let body = &body[..body.find("\n}").unwrap_or(body.len())];
    body.lines()
        .filter_map(|l| {
            let (field, value) = l.trim().trim_end_matches(',').split_once(": ")?;
            Some((field.to_string(), value.parse().ok()?))
        })
        .collect()
}

/// Lines that call a non-default update choice "the default", or none at all naming the true
/// one when `require` is set.
#[must_use]
pub fn update_default_drift(
    file: &str,
    text: &str,
    labels: &[String],
    default: &str,
    require: bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut found = false;
    for (idx, raw) in text.lines().enumerate() {
        let line = plain(file, raw);
        for label in labels {
            for (pos, _) in line.match_indices(label.as_str()) {
                let after = &line[pos + label.len()..];
                let after = after.trim_start_matches(['*', '_', '"', ')']).trim_start();
                if after.starts_with("(the default)") || after.starts_with("(default)") {
                    if label == default {
                        found = true;
                    } else {
                        problems.push(format!(
                            "{file}:{}: calls \"{label}\" the default update choice; it is \"{default}\"",
                            idx + 1
                        ));
                    }
                }
            }
        }
    }
    if require && !found {
        problems.push(format!(
            "{file}: does not say \"{default}\" (the default) for updates"
        ));
    }
    problems
}

/// Percent defaults ("default `25 %`") that disagree with the code. Each claim belongs to the
/// nearest keyword before it on the line; claims with no keyword are not read.
#[must_use]
pub fn percent_default_drift(file: &str, text: &str, keyed: &[(&str, u64)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = plain(file, raw).to_ascii_lowercase();
        for (pos, _) in line.match_indices("default") {
            let after: String = line[pos + "default".len()..]
                .chars()
                .take(12)
                .filter(|c| !matches!(c, '`' | ' ' | ':'))
                .collect();
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() || !after[digits.len()..].starts_with('%') {
                continue;
            }
            let Ok(value) = digits.parse::<u64>() else {
                continue;
            };
            let before = &line[..pos];
            let owner = keyed
                .iter()
                .filter_map(|(k, v)| before.rfind(k).map(|p| (p, *k, *v)))
                .max_by_key(|(p, _, _)| *p);
            if let Some((_, key, truth)) = owner {
                if value != truth {
                    problems.push(format!(
                        "{file}:{}: says the {key} default is {value} %, the code has {truth} %",
                        idx + 1
                    ));
                }
            }
        }
    }
    problems
}

/// Counts in the capability strings of `docs/platforms.json` that disagree with a rule, as
/// `docs/platforms.json, row <id>: ...`. The README's platform table is generated from these
/// strings, and `docs/reference/platforms.md` itself is skipped, so they are read here.
///
/// # Errors
///
/// When `json` is not a platforms file (no `rows` array of objects with a `capability`).
pub fn platform_counts(json: &str, rules: &[CountRule]) -> anyhow::Result<Vec<String>> {
    let value: serde_json::Value = serde_json::from_str(json).context("parsing platforms.json")?;
    let rows = value["rows"]
        .as_array()
        .context("docs/platforms.json has no `rows` array")?;
    let mut problems = Vec::new();
    for row in rows {
        let id = row["id"].as_str().unwrap_or("?");
        let capability = row["capability"]
            .as_str()
            .with_context(|| format!("docs/platforms.json row `{id}` has no capability"))?;
        let label = format!("docs/platforms.json, row `{id}`");
        for p in stale_counts(&label, capability, rules) {
            let rest = p
                .strip_prefix(&format!("{label}:1:"))
                .unwrap_or(&p)
                .to_string();
            problems.push(format!("{label}:{rest}"));
        }
    }
    Ok(problems)
}

fn read(root: &Path, rel: &str) -> anyhow::Result<String> {
    let path = root.join(rel);
    std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
}

/// Documents that are not read: the changelog archive and the plans are history, `platforms.md`
/// is generated from `docs/platforms.json` (`check-platforms` keeps it current), and
/// `site/docs.html` and `site/docs/` are made from the rest (`check-site-docs`).
const SKIPPED: &[&str] = &[
    "docs/changelog-archive.md",
    "docs/reference/platforms.md",
    "docs/plans/",
    "site/docs.html",
];

/// The documents to read: the README, every `docs/**/*.md` but [`SKIPPED`], the site's
/// hand-written pages and the portfolio card, as repository-relative paths.
fn documents(root: &Path) -> anyhow::Result<Vec<String>> {
    let mut out = vec![
        "README.md".to_string(),
        ".portfolio/project.json".to_string(),
    ];
    out.extend(
        crate::site_docs::markdown_files(&root.join("docs"))?
            .into_iter()
            .map(|f| format!("docs/{f}")),
    );
    let mut pages: Vec<String> = std::fs::read_dir(root.join("site"))
        .context("reading site")?
        .filter_map(Result::ok)
        .map(|e| format!("site/{}", e.file_name().to_string_lossy()))
        .filter(|n| is_ext(n, "html"))
        .collect();
    pages.sort();
    out.extend(pages);
    out.retain(|f| {
        !SKIPPED
            .iter()
            .any(|s| f == s || (s.ends_with('/') && f.starts_with(s)))
    });
    Ok(out)
}

/// The counts the documents may state, from the code.
fn count_rules(root: &Path) -> anyhow::Result<Vec<CountRule>> {
    let looks = lumap_core::looks::LOOKS;
    let illusions = looks
        .iter()
        .filter(|l| l.category() == GeneratorCategory::Illusions)
        .count();
    let sources = enum_variants(
        &read(root, "crates/lumap-core/src/project/source_def.rs")?,
        "SourceKind",
    )
    .len();
    let remote = read(root, "crates/lumap-control/assets/remote.html")?;
    let tabs = remote
        .lines()
        .filter(|l| l.contains("class=\"tab") && l.contains("data-tab="))
        .count();
    let packs = lumap_core::style_pack::StylePack::ALL.len();
    Ok(vec![
        rule("looks", &["looks", "built-in looks"], looks.len(), &[]),
        rule("optical illusions", &["optical illusions"], illusions, &[]),
        rule(
            "generator patterns",
            &["patterns in"],
            GeneratorKind::ALL.len(),
            &[],
        ),
        rule(
            "generator groups",
            &["groups"],
            GeneratorCategory::ALL.len(),
            &["pattern"],
        ),
        rule(
            "source kinds",
            &["source kinds", "kinds of source"],
            sources,
            &[],
        ),
        rule(
            "widget kinds",
            &["widget kinds", "widgets"],
            WidgetKind::ALL.len(),
            &[],
        ),
        rule("clock faces", &["clock faces"], ClockFace::ALL.len(), &[]),
        rule("style packs", &["style packs"], packs, &[]),
        rule(
            "remote tabs",
            &["tab", "tabs"],
            tabs,
            &["remote", "thumb bar"],
        ),
    ])
}

fn rule(
    what: &'static str,
    nouns: &'static [&'static str],
    actual: usize,
    context: &'static [&'static str],
) -> CountRule {
    CountRule {
        what,
        nouns,
        actual,
        context,
    }
}

/// Defaults the documents may name.
struct Defaults {
    /// Every label of the Settings window's update choice.
    update_labels: Vec<String>,
    /// The label of the default update choice.
    update_default: String,
    /// Power percentages by the keyword a document names them with.
    power: Vec<(&'static str, u64)>,
}

/// Defaults the documents may name: update choices and power percentages.
fn default_facts(root: &Path) -> anyhow::Result<Defaults> {
    let flow = read(root, "crates/lumap-session/src/update/flow.rs")?;
    let panel = read(root, "crates/lumap-app/src/editor/panels/settings.rs")?;
    let labels = match_labels(&panel, "Mode::");
    let variant = default_variant(&flow, "Mode").context("no #[default] update Mode")?;
    let default = labels
        .iter()
        .find(|(v, _)| *v == variant)
        .map(|(_, l)| l.clone())
        .context("the default update Mode has no label in the Settings window")?;
    let settings = read(root, "crates/lumap-session/src/settings.rs")?;
    let power = default_numbers(&settings, "impl Default for PowerSettings");
    let get = |field: &str| power.iter().find(|(f, _)| f == field).map(|(_, v)| *v);
    let mut keyed = Vec::new();
    for (key, field) in [
        ("laptop", "low_battery_percent"),
        ("lightbar", "controller_dim_percent"),
        ("ambient", "ambient_dim_percent"),
    ] {
        keyed.push((
            key,
            get(field).with_context(|| format!("no {field} default"))?,
        ));
    }
    Ok(Defaults {
        update_labels: labels.into_iter().map(|(_, l)| l).collect(),
        update_default: default,
        power: keyed,
    })
}

fn snippet_problems(file: &str, text: &str) -> Vec<String> {
    let (blocks, mut problems) = if is_ext(file, "html") {
        html_toml_blocks(text)
    } else {
        (markdown_toml_blocks(text), Vec::new())
    };
    for p in &mut problems {
        *p = format!("{file}: {p}");
    }
    for block in &blocks {
        if let Some(why) = project_problem(block) {
            problems.push(format!(
                "{file}:{} (under \"{}\"): the toml block {why}",
                block.line, block.heading
            ));
        }
    }
    problems
}

/// The writing guide: it quotes the forms the others may not use, and example labels.
const STYLE_GUIDE: &str = "docs/STYLE.md";

/// Every `.rs` file under `dir`, read, and the phone remote's page and scripts (`.html`, `.js`),
/// whose labels are in their text rather than in Rust string literals. Tests are left out: a name
/// that only a test still says is on no screen.
fn rust_sources(dir: &Path, out: &mut Vec<(bool, String)>) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name == "target" || labels::is_for_tests(&name) {
            continue;
        }
        if path.is_dir() {
            rust_sources(&path, out)?;
        } else if path
            .extension()
            .is_some_and(|e| e == "rs" || e == "html" || e == "js")
        {
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            let rust = path.extension().is_some_and(|e| e == "rs");
            let text = if rust {
                labels::without_tests(&text)
            } else {
                text
            };
            out.push((rust, text));
        }
    }
    Ok(())
}

/// The strings of the app and the phone remote, ready to look names up in.
fn app_strings(root: &Path) -> anyhow::Result<labels::Strings> {
    let mut sources = Vec::new();
    rust_sources(&root.join("crates"), &mut sources)?;
    let mut strings = labels::Strings::new(
        sources
            .iter()
            .filter(|(rust, _)| *rust)
            .map(|(_, text)| text.as_str()),
    );
    for (_, text) in sources.iter().filter(|(rust, _)| !*rust) {
        strings.add_text(text);
        // Two elements side by side are two texts.
        strings.add_text(&strip_tags(&text.replace('<', " <")));
    }
    Ok(strings)
}

/// Interface names the README and the user documents emphasise that the code does not have, and
/// the names `docs/ordinary-names.txt` excuses that the app no longer says.
fn label_problems(root: &Path, docs: &[String]) -> anyhow::Result<Vec<String>> {
    let strings = app_strings(root)?;
    let mut problems = Vec::new();
    let mut run_in = Vec::new();
    for file in docs {
        let guide = file.starts_with("docs/") && file != STYLE_GUIDE;
        if is_ext(file, "md") && (guide || file == "README.md") {
            let text = read(root, file)?;
            problems.extend(labels::missing_labels(file, &text, &strings));
            run_in.extend(labels::run_in_headings(&text));
        }
    }
    let ordinary = read(root, crate::site_docs::ORDINARY)?;
    problems.extend(labels::stale_ordinary(
        crate::site_docs::ORDINARY,
        &ordinary,
        &strings,
        &run_in,
    ));
    Ok(problems)
}

fn heading_slug(text: &str) -> String {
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

fn troubleshooting_anchors(root: &Path) -> anyhow::Result<Vec<String>> {
    let help = read(root, "crates/lumap-app/src/editor/help_topics.rs")?;
    let md = read(root, "docs/reference/troubleshooting.md")?;
    let mut ids = std::collections::BTreeSet::new();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut in_code = false;
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || !t.starts_with('#') {
            continue;
        }
        let hashes = t.bytes().take_while(|&b| b == b'#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let base = heading_slug(t[hashes..].trim().trim_end_matches(" (Studio only)"));
        let n = counts.entry(base.clone()).or_insert(0);
        ids.insert(if *n == 0 { base } else { format!("{base}-{n}") });
        *n += 1;
    }
    let Some(start) = help.find("pub(crate) const ERROR_TOPICS") else {
        return Ok(vec![
            "crates/lumap-app/src/editor/help_topics.rs: missing ERROR_TOPICS table".into(),
        ]);
    };
    let rest = &help[start..];
    let Some(end) = rest.find("];") else {
        return Ok(vec![
            "crates/lumap-app/src/editor/help_topics.rs: unterminated ERROR_TOPICS table".into(),
        ]);
    };
    let block = &rest[..end];
    let prefix = "\"reference/troubleshooting.md#";
    let mut problems = Vec::new();
    let mut checked = 0usize;
    let mut cursor = block;
    while let Some(pos) = cursor.find(prefix) {
        let after = &cursor[pos + prefix.len()..];
        let Some(quote) = after.find('"') else {
            break;
        };
        let anchor = &after[..quote];
        checked += 1;
        if !ids.contains(anchor) {
            problems.push(format!(
                "crates/lumap-app/src/editor/help_topics.rs: ERROR_TOPICS anchor #{anchor} missing in docs/reference/troubleshooting.md"
            ));
        }
        cursor = &after[quote + 1..];
    }
    if checked == 0 {
        problems.push(
            "crates/lumap-app/src/editor/help_topics.rs: ERROR_TOPICS has no troubleshooting anchors"
                .into(),
        );
    }
    Ok(problems)
}

/// Every drift between the documents under `root` and its code.
///
/// # Errors
///
/// When a document or a source file the facts come from cannot be read, or the code no longer
/// has a list this check reads.
pub fn check(root: &Path) -> anyhow::Result<Vec<String>> {
    let rules = count_rules(root)?;
    let defaults = default_facts(root)?;
    let mut problems = Vec::new();
    let docs = documents(root)?;
    problems.extend(label_problems(root, &docs)?);
    problems.extend(screen::check(&root.join("crates"))?);
    problems.extend(screen::screen_reader(&read(root, "Cargo.lock")?));
    problems.extend(screen::clipboard_feature(&read(root, "Cargo.toml")?));
    problems.extend(troubleshooting_anchors(root)?);
    for file in docs {
        let text = read(root, &file)?;
        problems.extend(stale_counts(&file, &text, &rules));
        problems.extend(update_default_drift(
            &file,
            &text,
            &defaults.update_labels,
            &defaults.update_default,
            file == "docs/get-started/files.md",
        ));
        problems.extend(percent_default_drift(&file, &text, &defaults.power));
        if is_ext(&file, "md") || is_ext(&file, "html") {
            problems.extend(snippet_problems(&file, &text));
            if file != STYLE_GUIDE {
                problems.extend(wordlist::banned_words(&file, &text));
            }
        }
    }
    problems.extend(platform_counts(
        &read(root, "docs/platforms.json")?,
        &rules,
    )?);
    problems.extend(crate::adrs::check(root)?);
    Ok(problems)
}

/// `cargo xtask check-docs`: prints every drift and fails when there is one.
///
/// # Errors
///
/// When the documents disagree with the code, or [`check`] cannot read what it needs.
pub fn run(root: &Path) -> anyhow::Result<()> {
    println!("==> docs against the code");
    let problems = check(root)?;
    if problems.is_empty() {
        println!("==> docs agree with the code");
        Ok(())
    } else {
        for p in &problems {
            eprintln!("  {p}");
        }
        anyhow::bail!(
            "{} place(s) where the docs disagree with the code",
            problems.len()
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "docs_tests.rs"]
mod tests;
