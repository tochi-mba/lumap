//! `cargo xtask check-docs`: what the documents say, checked against what the code is.
//!
//! Two kinds of drift are caught. A count the documents state ("57 looks", "five tabs", "8
//! clock faces") is compared with the code's own list, and a default the documents name (the
//! update mode, the power thresholds) with the code's default; the command list in the README
//! and on the site with the CLI's subcommands. And every fenced `toml` block in `README.md`,
//! `docs/*.md` and `site/*.html` is read as a lumap project and validated, so a pasted project
//! cannot rot.
//!
//! A block that is deliberately a fragment (a few `[[sources]]` lifted out of a project) is
//! marked with the line [`FRAGMENT`] (an HTML comment, invisible when rendered) on the line
//! straight before its fence (or, on the site, before its `<div class="code-block">`), and is
//! skipped. On the site a project block is a `<code class="language-toml">`; a `<pre><code>`
//! that looks like a project without that class is reported, so it cannot escape the check.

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

/// Every count in `text` that disagrees with a rule, as `file:line: ...`. Up to two words may
/// sit between the number and the noun ("seven view-independent optical illusions").
#[must_use]
pub fn stale_counts(file: &str, text: &str, rules: &[CountRule]) -> Vec<String> {
    let mut problems = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = plain(file, raw);
        let lower = line.to_ascii_lowercase();
        let tokens = words(&line);
        for (i, token) in tokens.iter().enumerate() {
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

/// `CamelCase` to `kebab-case`, the way clap names a subcommand.
#[must_use]
pub fn kebab(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The `lumap <command>` words in a block of example command lines (flags, files and the bare
/// `lumap` followed by a column of spaces and its description are not commands).
#[must_use]
pub fn commands_in(block: &str) -> Vec<String> {
    block
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("lumap ")?;
            if rest.starts_with(' ') {
                return None;
            }
            let word = rest.split_whitespace().next()?;
            let is_command = word.starts_with(|c: char| c.is_ascii_lowercase())
                && word.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                && !word.contains('.');
            is_command.then(|| word.to_string())
        })
        .collect()
}

/// Commands the CLI has that `block` does not show, and commands `block` shows that the CLI
/// does not have.
#[must_use]
pub fn command_drift(file: &str, block: &str, commands: &[String]) -> Vec<String> {
    let shown = commands_in(block);
    let mut problems: Vec<String> = commands
        .iter()
        .filter(|c| !shown.contains(c))
        .map(|c| format!("{file}: the command list leaves out `lumap {c}`"))
        .collect();
    let mut unknown: Vec<&String> = shown.iter().filter(|s| !commands.contains(s)).collect();
    unknown.dedup();
    problems.extend(unknown.into_iter().map(|s| {
        format!("{file}: the command list shows `lumap {s}`, which the CLI does not have")
    }));
    problems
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

fn read(root: &Path, rel: &str) -> anyhow::Result<String> {
    let path = root.join(rel);
    std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
}

/// Documents under `docs/` that are not read: the changelog archive is history, and
/// `platforms.md` is generated from `docs/platforms.json` (`check-platforms` keeps it current).
const SKIPPED: &[&str] = &["changelog-archive.md", "platforms.md"];

/// The documents to read: the README, the top-level `docs/*.md` but [`SKIPPED`], the site's
/// pages and the portfolio card, as repository-relative paths.
fn documents(root: &Path) -> anyhow::Result<Vec<String>> {
    let mut out = vec![
        "README.md".to_string(),
        ".portfolio/project.json".to_string(),
    ];
    for (dir, ext) in [("docs", "md"), ("site", "html")] {
        let mut names: Vec<String> = std::fs::read_dir(root.join(dir))
            .with_context(|| format!("reading {dir}"))?
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| {
                Path::new(n).extension().is_some_and(|e| e == ext) && !SKIPPED.contains(&n.as_str())
            })
            .collect();
        names.sort();
        out.extend(names.into_iter().map(|n| format!("{dir}/{n}")));
    }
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

/// The CLI's subcommands, from `enum Command` in the app's `main.rs`.
fn cli_commands(root: &Path) -> anyhow::Result<Vec<String>> {
    let main = read(root, "crates/lumap-app/src/main.rs")?;
    let commands: Vec<String> = enum_variants(&main, "Command")
        .iter()
        .map(|v| kebab(v))
        .collect();
    anyhow::ensure!(
        !commands.is_empty(),
        "no `enum Command` in lumap-app's main.rs"
    );
    Ok(commands)
}

/// The text of the README's `## Use` command block.
fn readme_commands(readme: &str) -> String {
    let Some(start) = readme.find("\n## Use") else {
        return String::new();
    };
    let rest = &readme[start..];
    let Some(open) = rest.find("```text\n") else {
        return String::new();
    };
    let body = &rest[open + "```text\n".len()..];
    body[..body.find("```").unwrap_or(body.len())].to_string()
}

/// The text of the first code block of the site's `#reference` section.
fn site_commands(page: &str) -> String {
    let Some(start) = page.find("id=\"reference\"") else {
        return String::new();
    };
    let rest = &page[start..];
    let Some(open) = rest.find("<pre><code>") else {
        return String::new();
    };
    let body = &rest[open + "<pre><code>".len()..];
    decode_entities(&body[..body.find("</code>").unwrap_or(body.len())])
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

/// Every drift between the documents under `root` and its code.
///
/// # Errors
///
/// When a document or a source file the facts come from cannot be read, or the code no longer
/// has a list this check reads.
pub fn check(root: &Path) -> anyhow::Result<Vec<String>> {
    let rules = count_rules(root)?;
    let commands = cli_commands(root)?;
    let defaults = default_facts(root)?;
    let mut problems = Vec::new();
    for file in documents(root)? {
        let text = read(root, &file)?;
        problems.extend(stale_counts(&file, &text, &rules));
        problems.extend(update_default_drift(
            &file,
            &text,
            &defaults.update_labels,
            &defaults.update_default,
            file == "docs/manual.md",
        ));
        problems.extend(percent_default_drift(&file, &text, &defaults.power));
        if is_ext(&file, "md") || is_ext(&file, "html") {
            problems.extend(snippet_problems(&file, &text));
        }
    }
    let readme = read(root, "README.md")?;
    problems.extend(command_drift(
        "README.md",
        &readme_commands(&readme),
        &commands,
    ));
    let site = read(root, "site/docs.html")?;
    problems.extend(command_drift(
        "site/docs.html",
        &site_commands(&site),
        &commands,
    ));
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
mod tests {
    use super::*;

    fn looks_rule(actual: usize) -> CountRule {
        rule("looks", &["looks", "built-in looks"], actual, &[])
    }

    #[test]
    fn numbers_are_read_in_digits_and_words() {
        assert_eq!(number_value("57"), Some(57));
        assert_eq!(number_value("Seven"), Some(7));
        assert_eq!(number_value("thirty-three"), Some(33));
        assert_eq!(number_value("forty"), Some(40));
        assert_eq!(number_value("thirty-twelve"), None);
        assert_eq!(number_value("looks"), None);
        assert_eq!(number_value(""), None);
    }

    #[test]
    fn words_split_a_number_off_a_hyphenated_noun() {
        assert_eq!(
            words("a 5-tab Phone Remote"),
            ["a", "5", "tab", "phone", "remote"]
        );
        assert_eq!(
            words("thirty-three built-in looks."),
            ["thirty-three", "built-in", "looks"]
        );
    }

    #[test]
    fn a_stale_count_is_reported_with_its_file_and_line() {
        let text = "intro\nlumap has 45 looks and more\n**57 built-in looks**\n";
        let found = stale_counts("README.md", text, &[looks_rule(57)]);
        assert_eq!(found, ["README.md:2: says 45 looks, the code has 57"]);
    }

    #[test]
    fn counts_in_words_with_words_between_and_inside_tags_are_read() {
        let rules = [rule("optical illusions", &["optical illusions"], 7, &[])];
        let text = "seven view-independent optical illusions\n<strong>8</strong> optical illusions";
        let found = stale_counts("site/index.html", text, &rules);
        assert_eq!(
            found,
            ["site/index.html:2: says 8 optical illusions, the code has 7"]
        );
    }

    #[test]
    fn a_rule_with_context_reads_only_lines_that_have_it() {
        let rules = [rule("remote tabs", &["tab", "tabs"], 5, &["remote"])];
        let text = "the inspector has 4 tabs\nthe 4-tab phone remote\n";
        let found = stale_counts("README.md", text, &rules);
        assert_eq!(found, ["README.md:2: says 4 remote tabs, the code has 5"]);
    }

    #[test]
    fn only_fillers_may_sit_between_the_number_and_the_noun() {
        let text = "2 projectors, 3 looks
**4 Show.** Arrange looks
03 Ambient, Looks
";
        let found = stale_counts("x.md", text, &[looks_rule(57)]);
        assert_eq!(found, ["x.md:1: says 3 looks, the code has 57"]);
    }

    #[test]
    fn markdown_toml_blocks_carry_their_heading_and_skip_fragments() {
        let text = "# Top\n## Project file\n\n```toml\nname = \"a\"\n```\n\n<!-- check-docs: fragment -->\n```toml\n[[sources]]\n```\n```text\nx\n```\n";
        let blocks = markdown_toml_blocks(text);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].heading, "Project file");
        assert_eq!(blocks[0].line, 5);
        assert_eq!(blocks[0].body, "name = \"a\"");
    }

    #[test]
    fn html_toml_blocks_are_found_and_unmarked_projects_reported() {
        let text = "<h3>Minimal &amp; small</h3>\n<pre><code class=\"language-toml\">name = &quot;a&quot;</code></pre>\n<h3>Other</h3>\n<pre><code>schema_version = 2\n[[outputs]]</code></pre>\n<pre><code>lumap looks</code></pre>";
        let (blocks, unmarked) = html_toml_blocks(text);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].heading, "Minimal & small");
        assert_eq!(blocks[0].body, "name = \"a\"");
        assert_eq!(unmarked.len(), 1, "{unmarked:?}");
        assert!(unmarked[0].contains("\"Other\""), "{unmarked:?}");
    }

    #[test]
    fn html_fragments_are_skipped() {
        let text = "<!-- check-docs: fragment -->\n<pre><code class=\"language-toml\">[[sources]]</code></pre>";
        assert!(html_toml_blocks(text).0.is_empty());
    }

    #[test]
    fn a_broken_snippet_is_reported_with_its_heading() {
        let bad = Block {
            line: 3,
            heading: "Minimal".into(),
            body: "schema_version = 2\n[[surfaces]]\nid = \"s\"\noutput = \"nowhere\"\nsource = \"nothing\"\nwarp = { kind = \"quad\", corners = [{ x = 0.0, y = 0.0 }, { x = 1.0, y = 0.0 }, { x = 1.0, y = 1.0 }, { x = 0.0, y = 1.0 }] }".into(),
        };
        let why = project_problem(&bad).unwrap();
        assert!(why.starts_with("fails validation"), "{why}");
        let unreadable = Block {
            line: 1,
            heading: "x".into(),
            body: "this is not toml = = =".into(),
        };
        assert!(project_problem(&unreadable)
            .unwrap()
            .starts_with("does not read"));
        let problems = snippet_problems(
            "site/docs.html",
            "<h3>Minimal</h3><pre><code class=\"language-toml\">x = = 1</code></pre>",
        );
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0].starts_with("site/docs.html:1 (under \"Minimal\")"),
            "{problems:?}"
        );
    }

    #[test]
    fn the_demo_project_is_a_valid_snippet() {
        let text = lumap_core::project::demo_project().to_toml().unwrap();
        let block = Block {
            line: 1,
            heading: "demo".into(),
            body: text,
        };
        assert_eq!(project_problem(&block), None);
    }

    #[test]
    fn enum_variants_and_defaults_are_read_from_source() {
        let src = "pub enum Mode {\n    /// Say.\n    Notify,\n    #[default]\n    Download,\n    Off,\n    Tuple(u8),\n    Named {\n        x: u8,\n    },\n}\n";
        assert_eq!(
            enum_variants(src, "Mode"),
            ["Notify", "Download", "Off", "Tuple", "Named"]
        );
        assert_eq!(default_variant(src, "Mode").as_deref(), Some("Download"));
        assert!(enum_variants(src, "Missing").is_empty());
        assert_eq!(kebab("CropRecording"), "crop-recording");
        assert_eq!(kebab("Looks"), "looks");
    }

    #[test]
    fn command_lists_are_compared_both_ways() {
        let commands = vec![
            "show".to_string(),
            "looks".to_string(),
            "mcp-companion".to_string(),
        ];
        let block = "lumap                     open\nlumap show.lumap.toml     open a project\nlumap show [x]\nlumap looks\nlumap gone --x\nlumap --lab\n";
        assert_eq!(commands_in(block), ["show", "looks", "gone"]);
        let drift = command_drift("README.md", block, &commands);
        assert_eq!(
            drift,
            [
                "README.md: the command list leaves out `lumap mcp-companion`",
                "README.md: the command list shows `lumap gone`, which the CLI does not have",
            ]
        );
    }

    #[test]
    fn labels_and_default_numbers_are_read_from_source() {
        let panel = "match m {\n    Mode::Notify => \"Notify only\",\n    Mode::Download => \"Download automatically\",\n}\nui.selectable_value(&mut m, Mode::Notify, \"x\");\n";
        assert_eq!(
            match_labels(panel, "Mode::"),
            [
                ("Notify".to_string(), "Notify only".to_string()),
                ("Download".to_string(), "Download automatically".to_string()),
            ]
        );
        let settings = "impl Default for PowerSettings {\n    fn default() -> Self {\n        Self {\n            mode: PowerMode::Auto,\n            low_battery_percent: 25,\n        }\n    }\n}\n";
        assert_eq!(
            default_numbers(settings, "impl Default for PowerSettings"),
            [("low_battery_percent".to_string(), 25)]
        );
    }

    #[test]
    fn a_wrong_update_default_is_reported() {
        let labels = vec![
            "Notify only".to_string(),
            "Download automatically".to_string(),
        ];
        let text = "*Notify only* (the default) shows a line\n";
        let found = update_default_drift(
            "docs/manual.md",
            text,
            &labels,
            "Download automatically",
            true,
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("docs/manual.md:1:"));
        let good = "*Download automatically* (the default) fetches it\n";
        assert!(
            update_default_drift("m.md", good, &labels, "Download automatically", true).is_empty()
        );
        assert!(
            update_default_drift("m.md", "nothing", &labels, "Download automatically", false)
                .is_empty()
        );
    }

    #[test]
    fn percent_defaults_belong_to_the_nearest_keyword() {
        let keyed = [("laptop", 25), ("lightbar", 25)];
        let text = "below the laptop threshold (default `25 %`), the lightbar dims (default 35%)\nno keyword (default 10 %)\n";
        let found = percent_default_drift("docs/manual.md", text, &keyed);
        assert_eq!(
            found,
            ["docs/manual.md:1: says the lightbar default is 35 %, the code has 25 %"]
        );
    }
}
