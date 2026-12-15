//! The part of `cargo xtask check-docs` that reads the words on the screen: a string a person
//! reads says "1 cue" or "2 cues" (`lumap_core::words::count`), never "cue(s)", and holds no run
//! of spaces, which is what is left where a long line was joined badly.

use super::labels::string_literals;
use anyhow::Context;
use std::path::Path;

/// A run of spaces this long inside a sentence is a mistake; shorter ones line up columns.
const RUN: usize = 4;

/// Whether `text` counts with "(s)" after a word.
fn counts_badly(text: &str) -> bool {
    text.match_indices("(s)").any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphabetic)
    })
}

/// Whether `text` has a run of spaces between two words.
fn has_a_gap(text: &str) -> bool {
    !text.contains('\n') && text.trim().contains(&" ".repeat(RUN))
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
    for text in string_literals(shown) {
        let wrong = if counts_badly(&text) {
            "counts with \"(s)\"; use lumap_core::words::count"
        } else if has_a_gap(&text) {
            "has a run of spaces inside"
        } else {
            continue;
        };
        let start: String = text.chars().take(60).collect();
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

/// Whether a file or a folder of this name holds tests.
fn is_for_tests(name: &str) -> bool {
    matches!(name, "target" | "tests" | "ui_tests" | "tests.rs") || name.ends_with("_tests.rs")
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
    fn the_screen_readers_crate_may_not_leave() {
        assert_eq!(
            screen_reader("[[package]]\nname = \"accesskit_winit\"\n"),
            None
        );
        assert!(screen_reader("[[package]]\nname = \"accesskit\"\n").is_some());
    }

    #[test]
    fn units_columns_indents_and_tests_are_left_alone() {
        let source = "let a = \"Gap (s)\";\nlet b = \"LIVES   P1\";\nlet c = \"    indented\";\nlet d = \"a\\n        b\";\n#[cfg(test)]\n#[allow(x)]\nmod tests {\nconst T: &str = \"cue(s)\"; }\n";
        assert_eq!(problems("a.rs", source), Vec::<String>::new());
    }
}
