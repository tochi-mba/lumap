//! The part of `cargo xtask check-docs` that reads the words on the screen: a string a person
//! reads says "1 cue" or "2 cues" (`lumap_core::words::count`), never "cue(s)", and holds no run
//! of spaces, which is what is left where a long line was joined badly.

use anyhow::Context;
use std::path::Path;

/// A run of spaces this long inside a sentence is always a mistake.
const RUN: usize = 4;
/// Three spaces between prose words is a mistake; uppercase scoreboard columns may use three.
const PROSE_RUN: usize = 3;

struct Literal {
    text: String,
    raw: bool,
    raw_newline_gap: bool,
}

/// Scans Rust `source` for string literals while tracking raw strings and unescaped multi-line
/// indentation gaps (where a trailing `\` was forgotten before a newline).
fn scanned_literals(source: &str) -> Vec<Literal> {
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
                let (mut j, mut hashes) = (i + 1, 0);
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
                while j < chars.len()
                    && !(chars[j] == '"' && (0..hashes).all(|h| chars.get(j + 1 + h) == Some(&'#')))
                {
                    j += 1;
                }
                out.push(Literal {
                    text: chars[start..j.min(chars.len())].iter().collect(),
                    raw: true,
                    raw_newline_gap: false,
                });
                i = j + 1 + hashes;
            }
            '"' => {
                let (lit, end) = cooked_literal(&chars, i + 1);
                out.push(lit);
                i = end + 1;
            }
            '\'' => i = skip_char_literal(&chars, i),
            _ => i += 1,
        }
    }
    out
}

fn cooked_literal(chars: &[char], start: usize) -> (Literal, usize) {
    let mut text = String::new();
    let mut raw_newline_gap = false;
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
                'u' if chars.get(j + 1) == Some(&'{') => {
                    if let Some(close) = chars[j + 2..]
                        .iter()
                        .position(|c| *c == '}')
                        .map(|p| j + 2 + p)
                    {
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
            if chars[j] == '\n' {
                let before_spaces = text.chars().rev().take_while(|c| *c == ' ').count();
                let after_spaces = chars[j + 1..].iter().take_while(|c| **c == ' ').count();
                let has_more = chars.get(j + 1 + after_spaces).is_some_and(|c| *c != '"');
                if (after_spaces >= PROSE_RUN && has_more) || before_spaces >= PROSE_RUN {
                    raw_newline_gap = true;
                }
            }
            text.push(chars[j]);
        }
        j += 1;
    }
    (
        Literal {
            text,
            raw: false,
            raw_newline_gap,
        },
        j,
    )
}

fn skip_char_literal(chars: &[char], i: usize) -> usize {
    match (chars.get(i + 1), chars.get(i + 2)) {
        (Some('\\'), _) => {
            let mut j = i + 2;
            while j < chars.len() && chars[j] != '\'' {
                j += 1;
            }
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

/// Whether `text` counts with "(s)" after a word.
fn counts_badly(text: &str) -> bool {
    text.match_indices("(s)").any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphabetic)
    })
}

/// True when `line` contains no ASCII lowercase letters outside `{...}` placeholders (HUD columns).
fn is_upper_columns(line: &str) -> bool {
    let mut depth = 0usize;
    for c in line.chars() {
        match c {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 && c.is_ascii_lowercase() => return false,
            _ => {}
        }
    }
    true
}

/// Whether `lit` has a run of spaces between two words, including unescaped multi-line indents.
fn has_a_gap(lit: &Literal) -> bool {
    if lit.raw && lit.text.contains('\n') {
        return false;
    }
    if lit.raw_newline_gap {
        return true;
    }
    let four = " ".repeat(RUN);
    let three = " ".repeat(PROSE_RUN);
    lit.text.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.contains(&four) || (trimmed.contains(&three) && !is_upper_columns(trimmed))
    })
}

/// Where the test module at the end of `source` starts, or its end.
fn tests_start(source: &str) -> usize {
    const TEST: &str = "#[cfg(test)]\n";
    source
        .match_indices(TEST)
        .find(|(at, _)| {
            source[at + TEST.len()..]
                .lines()
                .find(|line| !line.starts_with("#["))
                .is_some_and(|line| line.starts_with("mod ") && line.ends_with('{'))
        })
        .map_or(source.len(), |(at, _)| at)
}

/// What is wrong with the strings of one source file, as `file: ...`. A test module at the end
/// of the file is not read.
#[must_use]
pub fn problems(file: &str, source: &str) -> Vec<String> {
    let shown = &source[..tests_start(source)];
    let mut problems = Vec::new();
    for lit in scanned_literals(shown) {
        let wrong = if counts_badly(&lit.text) {
            "counts with \"(s)\"; use lumap_core::words::count"
        } else if has_a_gap(&lit) {
            "has a run of spaces inside"
        } else {
            continue;
        };
        let start: String = lit.text.chars().take(60).collect();
        problems.push(format!("{file}: the text \"{start}\" {wrong}"));
    }
    problems
}

/// The crate that hands the names of the controls to Windows' screen reader (and the Mac's and
/// Linux's) has to be in `lock`, the text of `Cargo.lock`: without it every name is still there
/// for the tests, and nobody can hear one.
#[must_use]
pub fn screen_reader(lock: &str) -> Option<String> {
    (!lock.contains("name = \"accesskit_winit\"")).then(|| {
        "Cargo.lock: accesskit_winit is gone, so screen readers get nothing; eframe needs its \
         \"accesskit\" feature"
            .to_string()
    })
}

/// The `eframe` workspace dependency must keep its `"clipboard"` feature enabled, otherwise
/// `egui-winit` compiles without OS clipboard support and every *Copy* button (and pasting text
/// into lumap) silently stays inside the process.
#[must_use]
pub fn clipboard_feature(workspace_toml: &str) -> Option<String> {
    let mut in_deps = false;
    let mut collecting_eframe = false;
    let mut eframe_buf = String::new();
    for raw in workspace_toml.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_deps = line == "[workspace.dependencies]";
            collecting_eframe = false;
            continue;
        }
        if !in_deps {
            continue;
        }
        if !collecting_eframe {
            if let Some(rest) = line.strip_prefix("eframe") {
                if rest.starts_with('=') || rest.starts_with(' ') || rest.starts_with('\t') {
                    collecting_eframe = true;
                    eframe_buf.push_str(line);
                }
            }
        } else {
            eframe_buf.push(' ');
            eframe_buf.push_str(line);
        }
        if collecting_eframe && eframe_buf.contains('}') {
            break;
        }
    }
    let has_clipboard = eframe_buf
        .split_once("features")
        .and_then(|(_, after)| after.split_once('['))
        .and_then(|(_, inside)| inside.split_once(']'))
        .is_some_and(|(items, _)| {
            items
                .split(',')
                .map(|item| item.trim().trim_matches(|c| c == '"' || c == '\''))
                .any(|item| item == "clipboard")
        });
    (!has_clipboard).then(|| {
        "Cargo.toml: eframe is missing its \"clipboard\" feature, so Copy buttons and pasting do \
         not reach the computer's clipboard"
            .to_string()
    })
}

/// Whether a file or a folder of this name holds tests.
fn is_for_tests(name: &str) -> bool {
    let is_rs = Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"));
    matches!(name, "target" | "tests" | "ui_tests" | "tests.rs")
        || name.ends_with("_tests.rs")
        || (name.starts_with("tests_") && is_rs)
}

/// [`problems`] of every source file under `dir`.
///
/// # Errors
///
/// When a folder or a file cannot be read.
pub fn check(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        if name.as_deref().is_none_or(is_for_tests) {
            continue;
        }
        if path.is_dir() {
            found.extend(check(&path)?);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            found.extend(problems(
                &path.display().to_string(),
                &text.replace('\r', ""),
            ));
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lazy_plural_and_a_bad_join_are_found() {
        let source = "let a = \"2 cue(s) kept\";\nlet b = \"They come      back.\";\n// \"x(s)\"\n";
        let found = problems("a.rs", source);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].contains("words::count"), "{found:?}");
        assert!(found[1].contains("run of spaces"), "{found:?}");
    }

    #[test]
    fn multiline_indent_joins_and_three_space_prose_gaps_are_found() {
        let source = concat!(
            "let unescaped = \"they come\n                  back when it ends\";\n",
            "let three = \"They come   back.\";\n",
            "let multi_inline = \"First line.\\nThey come   back.\";\n",
            "let upper_four = \"LIVES    P1\";\n",
        );
        let found = problems("a.rs", source);
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(
            found.iter().all(|p| p.contains("run of spaces")),
            "{found:?}"
        );
    }

    #[test]
    fn the_screen_readers_crate_may_not_leave() {
        assert_eq!(
            screen_reader("[[package]]\nname = \"accesskit_winit\"\n"),
            None
        );
        assert!(screen_reader("[[package]]\nname = \"accesskit\"\n").is_some());
    }

    #[test]
    fn eframe_clipboard_feature_must_stay_enabled() {
        let ok = "[workspace.dependencies]\neframe = { version = \"0.37\", default-features = false, features = [\"accesskit\", \"clipboard\", \"wgpu\"] }\n";
        assert_eq!(clipboard_feature(ok), None);

        let multiline = "[workspace.dependencies]\neframe = {\n  version = \"0.37\",\n  features = [\n    \"accesskit\",\n    \"clipboard\",\n  ],\n}\n";
        assert_eq!(clipboard_feature(multiline), None);

        let missing = "[workspace.dependencies]\neframe = { version = \"0.37\", default-features = false, features = [\"accesskit\", \"default_fonts\", \"wgpu\", \"x11\", \"wayland\"] }\n";
        assert!(clipboard_feature(missing).is_some());

        let commented = "[workspace.dependencies]\neframe = { version = \"0.37\", features = [\"accesskit\"] } # \"clipboard\"\n";
        assert!(clipboard_feature(commented).is_some());

        let other_crate = "[workspace.dependencies]\nother = { features = [\"clipboard\"] }\neframe = { version = \"0.37\", features = [\"accesskit\"] }\n";
        assert!(clipboard_feature(other_crate).is_some());

        let wrong_section =
            "[dependencies]\neframe = { version = \"0.37\", features = [\"clipboard\"] }\n";
        assert!(clipboard_feature(wrong_section).is_some());
    }

    #[test]
    fn units_columns_indents_and_tests_are_left_alone() {
        let source = concat!(
            "let a = \"Gap (s)\";\n",
            "let b = \"LIVES   P1\";\n",
            "let hud = \"SCORE {a}   STREAK {}   {clock}\";\n",
            "let c = \"    indented\";\n",
            "let d = \"a\\n        b\";\n",
            "let help = \"Example:\\n  {example}\\n      {what}\";\n",
            "let code = r#\"\nfn main() {\n    let x = 1;\n}\"#;\n",
            "#[cfg(test)]\n#[allow(x)]\nmod tests {\nconst T: &str = \"cue(s)\"; }\n",
        );
        assert_eq!(problems("a.rs", source), Vec::<String>::new());
    }
}
