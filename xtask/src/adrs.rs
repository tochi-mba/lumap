//! The decision records in `docs/adr/` keep one number each.
//!
//! A record is cited by its number ("ADR 0005"), so two records that share one leave every
//! such mention pointing at two documents. That happened twice while several changes were
//! written at once and each took the next free number it could see; this is the check that
//! makes the second one to arrive pick another.

use anyhow::Context;
use std::path::Path;

/// The number a record's file name starts with: `0007` in `0007-companion-rights.md`.
fn number_of(name: &str) -> Option<&str> {
    let (number, rest) = name.split_once('-')?;
    let named = rest
        .strip_suffix(".md")
        .is_some_and(|title| !title.is_empty());
    (number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit()) && named).then_some(number)
}

/// Problems with records in `docs/adr/`, given each file's name and its first line.
#[must_use]
pub fn problems(files: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for (name, first_line) in files {
        if name == "README.md" {
            continue;
        }
        let Some(number) = number_of(name) else {
            found.push(format!(
                "docs/adr/{name}: a record is named NNNN-short-title.md"
            ));
            continue;
        };
        if let Some((_, other)) = seen.iter().find(|(n, _)| *n == number) {
            found.push(format!(
                "docs/adr/{name}: {number} is already docs/adr/{other}; take the next free number"
            ));
        }
        seen.push((number, name));
        let heading = format!("# {number}: ");
        if !first_line.starts_with(&heading) {
            found.push(format!(
                "docs/adr/{name}: its first line should start `{heading}`, the number in its name"
            ));
        }
    }
    found
}

/// Reports every `NNNN-*.md` record file that is not indexed in `docs/adr/README.md`.
#[must_use]
pub fn unindexed(files: &[(String, String)], readme: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (name, _) in files {
        if number_of(name).is_some() && !readme.contains(name.as_str()) {
            found.push(format!(
                "docs/adr/{name}: not indexed in docs/adr/README.md"
            ));
        }
    }
    found
}

/// What is wrong with the records under `root/docs/adr`.
pub fn check(root: &Path) -> anyhow::Result<Vec<String>> {
    let dir = root.join("docs/adr");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    let mut readme = None;
    for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let first_line = text.lines().next().unwrap_or_default().to_owned();
        if name == "README.md" {
            readme = Some(text);
        }
        files.push((name, first_line));
    }
    files.sort();
    let mut found = problems(&files);
    if let Some(readme) = readme {
        found.extend(unindexed(&files, &readme));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &str, first_line: &str) -> (String, String) {
        (name.to_owned(), first_line.to_owned())
    }

    #[test]
    fn records_with_a_number_each_and_a_matching_heading_pass() {
        let files = [
            record("0001-straight-on.md", "# 0001: Straight on"),
            record("0002-wifi-camera.md", "# 0002: The Wi-Fi camera"),
            record("README.md", "# Architecture Decision Records"),
        ];
        assert!(problems(&files).is_empty());
    }

    #[test]
    fn the_second_record_to_take_a_number_is_named_with_the_one_that_has_it() {
        let files = [
            record("0005-flight-recorder.md", "# 0005: The flight recorder"),
            record("0005-looks.md", "# 0005: Looks"),
        ];
        let found = problems(&files);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("docs/adr/0005-looks.md: 0005 is already"));
        assert!(found[0].contains("docs/adr/0005-flight-recorder.md"));
    }

    #[test]
    fn a_heading_with_another_number_and_a_name_without_one_are_refused() {
        let files = [
            record("0003-dome.md", "# 0004: Dome"),
            record("0004-sync.md", "0004: Sync"),
            record("notes.md", "# Notes"),
            record("12-short.md", "# 12: Short"),
            record("0006-.md", "# 0006: "),
        ];
        let found = problems(&files);
        assert_eq!(found.len(), 5, "{found:?}");
        assert!(found[0].contains("0003-dome.md") && found[0].contains("`# 0003: `"));
        assert!(found[1].contains("0004-sync.md") && found[1].contains("`# 0004: `"));
        assert!(found[2].contains("notes.md") && found[2].contains("NNNN-short-title.md"));
        assert!(found[3].contains("12-short.md"));
        assert!(found[4].contains("0006-.md"));
    }

    #[test]
    fn unindexed_record_in_readme_is_reported() {
        let files = [
            record("0001-straight-on.md", "# 0001: Straight on"),
            record("0002-missing.md", "# 0002: Missing"),
            record("notes.md", "# Notes"),
            record("README.md", "# Architecture Decision Records"),
        ];
        let readme = "- [0001-straight-on.md](0001-straight-on.md): Straight on.\n";
        let found = unindexed(&files, readme);
        assert_eq!(
            found,
            vec!["docs/adr/0002-missing.md: not indexed in docs/adr/README.md"]
        );
    }
}
