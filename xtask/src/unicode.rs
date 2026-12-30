//! Hidden Unicode, bidirectional control, stray BOM, and Tag character scanner.
//!
//! Defends rules files, source files, templates, and documentation against invisible prompt
//! injections and trojan-source reordering edits (e.g. `U+200B..=U+200F`, `U+202A..=U+202E`,
//! `U+2066..=U+2069`, mid-file `U+FEFF`, and `U+E0000..=U+E007F`).

use anyhow::{bail, Context};
use std::path::Path;

/// Whether `ch` is an invisible zero-width, bidirectional control, stray BOM, or Unicode Tag
/// character that can hide prompt injections or trojan-source edits in source or rules files.
pub fn is_suspicious_unicode(ch: char) -> bool {
    matches!(
        ch,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

/// Text files under `dir` containing suspicious invisible/bidirectional/Tag Unicode characters,
/// formatted as `path:line: U+XXXX`. A single leading UTF-8 BOM at byte offset 0 is allowed.
pub fn suspicious_unicode_files(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
            let path = entry?.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if !matches!(
                    name,
                    "target" | "dist" | ".git" | "node_modules" | "lab-runs" | "__pycache__"
                ) {
                    stack.push(path);
                }
                continue;
            }
            if name == "Cargo.lock" {
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str());
            let checked = matches!(
                ext,
                Some(
                    "rs" | "wgsl"
                        | "html"
                        | "css"
                        | "js"
                        | "mjs"
                        | "py"
                        | "toml"
                        | "json"
                        | "md"
                        | "yml"
                        | "yaml"
                        | "ps1"
                        | "iss"
                        | "cs"
                        | "txt"
                ) | None
            );
            if !checked {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&path) else {
                continue;
            };
            let text = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
            for (idx, line) in text.lines().enumerate() {
                for ch in line.chars() {
                    if is_suspicious_unicode(ch) {
                        out.push(format!(
                            "{}:{}: U+{:04X}",
                            path.display(),
                            idx + 1,
                            ch as u32
                        ));
                    }
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Checks `dir` for suspicious invisible Unicode characters and fails if any are found.
pub fn run(dir: &Path) -> anyhow::Result<()> {
    println!("==> hidden unicode / bidirectional control check");
    let hits = suspicious_unicode_files(dir)?;
    if hits.is_empty() {
        Ok(())
    } else {
        bail!("suspicious invisible Unicode found:\n{}", hits.join("\n"))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn suspicious_unicode_is_detected_and_the_tree_is_clean() {
        let dir = tempfile::tempdir().unwrap();
        let root_tmp = dir.path();
        std::fs::write(root_tmp.join("clean.md"), "hello world\n").unwrap();
        std::fs::write(root_tmp.join("bom.txt"), "\u{FEFF}leading bom is ok\n").unwrap();
        std::fs::write(root_tmp.join("zwsp.md"), "hi\u{200B}there\n").unwrap();
        std::fs::write(root_tmp.join("bidi.rs"), "let a = 1; // \u{202E}evil\n").unwrap();
        std::fs::write(root_tmp.join("tag.txt"), "x\u{E0001}y\n").unwrap();
        std::fs::write(root_tmp.join("midbom.txt"), "a\u{FEFF}b\n").unwrap();
        let hits = suspicious_unicode_files(root_tmp).unwrap();
        assert_eq!(hits.len(), 4, "{hits:?}");
        assert!(hits.iter().any(|h| h.contains("U+200B")));
        assert!(hits.iter().any(|h| h.contains("U+202E")));
        assert!(hits.iter().any(|h| h.contains("U+E0001")));
        assert!(hits.iter().any(|h| h.contains("U+FEFF")));

        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        assert_eq!(
            suspicious_unicode_files(&repo_root).unwrap(),
            Vec::<String>::new()
        );
    }
}
