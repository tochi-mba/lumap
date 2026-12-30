//! Repository-wide check forbidding literal em-dash (`U+2014`) characters.
//!
//! Keeps docs, UI copy, scripts, and source comments pure ASCII-friendly (`-` or `--`).

use anyhow::{bail, Context};
use std::path::Path;

/// The forbidden Unicode em-dash code point, written as an escape so this file stays clean.
pub const EM_DASH: char = '\u{2014}';
/// HTML named and numeric em-dash entities, split so this file stays clean.
const EM_DASH_NAMED: (&str, &str) = ("&m", "dash;");
const EM_DASH_NUMERIC: (&str, &str) = ("&#82", "12;");

/// Returns `true` when `line` contains a literal em-dash or an HTML em-dash entity.
#[must_use]
pub fn line_has_em_dash(line: &str) -> bool {
    let named = format!("{}{}", EM_DASH_NAMED.0, EM_DASH_NAMED.1);
    let numeric = format!("{}{}", EM_DASH_NUMERIC.0, EM_DASH_NUMERIC.1);
    line.contains(EM_DASH) || line.contains(&named) || line.contains(&numeric)
}

const SKIP_DIRS: &[&str] = &[
    "target",
    ".git",
    "node_modules",
    "lab-runs",
    ".claude",
    "dist",
    "models",
];

const SKIP_PREFIXES: &[&str] = &["assets/fonts/"];

const TEXT_EXTENSIONS: &[&str] = &[
    "rs",
    "wgsl",
    "html",
    "toml",
    "md",
    "yml",
    "yaml",
    "js",
    "mjs",
    "css",
    "py",
    "ps1",
    "iss",
    "json",
    "txt",
    "sh",
    "cs",
    "gd",
    "h",
    "cpp",
    "svg",
    "webmanifest",
];

fn is_checked_file(path: &Path, rel: &str) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == "Cargo.lock" || SKIP_PREFIXES.iter().any(|p| rel.starts_with(p)) {
        return false;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| TEXT_EXTENSIONS.contains(&ext))
}

/// Scans text files under `dir` for literal em-dash characters and returns `path:line: content`.
pub fn em_dash_violations(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut violations = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
            let path = entry?.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if !SKIP_DIRS.contains(&name) && !name.starts_with("target-") {
                    stack.push(path);
                }
                continue;
            }
            let rel = path
                .strip_prefix(dir)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if !is_checked_file(&path, &rel) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            for (idx, line) in text.lines().enumerate() {
                if line_has_em_dash(line) {
                    violations.push(format!("{rel}:{}: {}", idx + 1, line.trim()));
                }
            }
        }
    }
    violations.sort();
    Ok(violations)
}

/// Runs the em-dash check on `dir`, failing with every matching file and line when found.
pub fn run(dir: &Path) -> anyhow::Result<()> {
    println!("==> no em-dashes (U+2014)");
    let found = em_dash_violations(dir)?;
    if found.is_empty() {
        Ok(())
    } else {
        bail!(
            "{} line(s) contain an em-dash (use '-' or '--'):\n  {}",
            found.len(),
            found.join("\n  ")
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn catches_em_dashes_skips_ignored_dirs_and_binaries() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
        let named = format!("{}{}", EM_DASH_NAMED.0, EM_DASH_NAMED.1);
        let numeric = format!("{}{}", EM_DASH_NUMERIC.0, EM_DASH_NUMERIC.1);
        std::fs::write(
            dir.join("src/a.rs"),
            format!("// clean line\nlet s = \"a {EM_DASH} b\";\n// {named}\n// {numeric}\n"),
        )
        .unwrap();
        std::fs::write(dir.join("target/ignored.rs"), format!("// {EM_DASH}\n")).unwrap();
        std::fs::write(
            dir.join("assets/fonts/lic.txt"),
            format!("font {EM_DASH} text\n"),
        )
        .unwrap();
        std::fs::write(dir.join("src/pic.png"), format!("{EM_DASH}\n")).unwrap();

        let found = em_dash_violations(dir).unwrap();
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].starts_with("src/a.rs:2:"), "{found:?}");
        assert!(found[1].starts_with("src/a.rs:3:"), "{found:?}");
        assert!(found[2].starts_with("src/a.rs:4:"), "{found:?}");
    }

    #[test]
    fn repository_has_no_em_dashes() {
        let found = em_dash_violations(&crate::root()).unwrap();
        assert!(found.is_empty(), "em-dashes found:\n{}", found.join("\n"));
    }
}
