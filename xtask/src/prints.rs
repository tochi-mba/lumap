//! No stray printing: what lumap has to say goes through `log::` (and so into the run's log
//! files, the lab's ring and `lumap logs why`), never straight to the terminal.
//!
//! `println!`, `eprintln!`, `print!`, `eprint!` and `dbg!` are refused in the production code
//! of `crates/`, outside the files in [`ALLOWED`]: the command line, whose printing is its
//! output, and the log's own mirror to stderr. Test code may print.

use anyhow::{bail, Context};
use std::path::Path;

/// Files that print on purpose, and why.
pub const ALLOWED: &[(&str, &str)] = &[
    (
        "crates/lumap-app/src/cli_pack.rs",
        "the pack command prints its summary and destination",
    ),
    (
        "crates/lumap-session/examples/real_scan_room_fx.rs",
        "the room effects bench prints measurements and output paths",
    ),
    (
        "crates/lumap-app/src/cli.rs",
        "the headless commands: what they print is their output",
    ),
    (
        "crates/lumap-app/src/cli_assistant.rs",
        "the assistant commands: what they print is their output",
    ),
    (
        "crates/lumap-app/src/cli_logs.rs",
        "`lumap logs`: what it prints is its output",
    ),
    (
        "crates/lumap-app/src/cli_scans.rs",
        "`lumap scans`: what it prints is its output",
    ),
    (
        "crates/lumap-app/src/main.rs",
        "the error a failed command ends with, on stderr",
    ),
    (
        "crates/lumap-app/src/logging/queue.rs",
        "the log's own mirror to stderr",
    ),
    (
        "crates/lumap-app/build.rs",
        "a build script talks to cargo by printing",
    ),
    (
        "crates/lumap-session/examples/advice_bench.rs",
        "the scan advice bench: the JSON it prints is its output",
    ),
    (
        "crates/lumap-session/examples/christmas_sheet.rs",
        "the Christmas room contact sheet: the timings it prints are its output",
    ),
    (
        "crates/lumap-session/examples/dome_sheets.rs",
        "the dome contact sheets: what it prints is its output",
    ),
    (
        "crates/lumap-session/examples/planes/bench.rs",
        "the planes bench: the numbers it prints are its output",
    ),
    (
        "crates/lumap-session/examples/planes/main.rs",
        "the planes CLI example: what it prints is its output",
    ),
    (
        "crates/lumap-session/examples/room_fx_sheets/main.rs",
        "the room effects' contact sheets: what each took is its output",
    ),
    (
        "crates/lumap-session/examples/room_fx_sheets/timing.rs",
        "the room effects' contact sheets timing: what each took is its output",
    ),
    (
        "crates/lumap-session/examples/wonder_film.rs",
        "the room wonders film tool: what it prints is its output",
    ),
    (
        "crates/lumap-sources/examples/widget_sheet.rs",
        "the widget contact sheet tool: what it prints is its output",
    ),
    (
        "crates/lumap-vision/examples/decode_photos.rs",
        "the scan photo decoder tool: what it prints is its output",
    ),
    (
        "crates/lumap-vision/examples/hands_bench.rs",
        "the hands benchmark tool: the table it prints is its output",
    ),
    (
        "crates/lumap-session/examples/shelf_film/main.rs",
        "the Shelf's films: what it made is its output",
    ),
    (
        "crates/lumap-vision/examples/follow_bench.rs",
        "the hand-following bench: the numbers it prints are its output",
    ),
    (
        "crates/lumap-vision/examples/room_fx_bench.rs",
        "the room effects' bench: the numbers it prints are its output",
    ),
    (
        "crates/lumap-vision/examples/scan_bench.rs",
        "the scan bench: the table it prints is its output",
    ),
    (
        "crates/lumap-session/examples/keep_shadow_sheet.rs",
        "reports Keep shadow contact sheet results",
    ),
    (
        "crates/lumap-session/examples/reveal_sheets.rs",
        "reports scan reveal contact sheet results",
    ),
    (
        "crates/lumap-session/examples/river_sheet.rs",
        "reports river contact sheet timings",
    ),
    (
        "crates/lumap-session/examples/second_ago_sheet.rs",
        "reports the generated contact sheets and clips",
    ),
    (
        "crates/lumap-session/examples/stillness_sheet.rs",
        "reports stillness contact sheet timings",
    ),
    (
        "crates/lumap-sources/examples/pattern_sheet.rs",
        "reports the generated pattern sheets",
    ),
    (
        "crates/lumap-sources/examples/pet_sheet.rs",
        "reports the generated pet sheets",
    ),
    (
        "crates/lumap-sources/examples/sing_sheet.rs",
        "reports the generated singing-look sheets",
    ),
    (
        "crates/lumap-session/examples/surface_score/bench.rs",
        "the surface score command reports its measurements",
    ),
    (
        "crates/lumap-session/examples/surface_score/main.rs",
        "the surface score command reports its measurements",
    ),
    (
        "crates/lumap-session/examples/surface_score/steps.rs",
        "the surface score command reports its measurements",
    ),
];

const MACROS: [&str; 5] = ["println!", "eprintln!", "print!", "eprint!", "dbg!"];

/// True when `line` calls one of the printing macros (not in a comment, not as part of a
/// longer name such as `my_println!`).
fn prints(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or_default();
    MACROS.iter().any(|name| {
        code.match_indices(name).any(|(at, _)| {
            !code[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
    })
}

/// The lines of `src` that are not inside a `#[cfg(test)]` item, with their numbers from 1.
pub(crate) fn production_lines(src: &str) -> Vec<(usize, &str)> {
    let mut lines = Vec::new();
    let mut depth: i32 = 0;
    // The depth outside the test item under way, when there is one.
    let mut test_outside: Option<i32> = None;
    let mut pending = false;
    for (idx, line) in src.lines().enumerate() {
        let opens = line.matches('{').count() as i32;
        let closes = line.matches('}').count() as i32;
        if let Some(outside) = test_outside {
            depth += opens - closes;
            if depth <= outside {
                test_outside = None;
            }
            continue;
        }
        if line.trim().starts_with("#[cfg(test)]") {
            pending = true;
            continue;
        }
        if pending {
            if opens > 0 {
                pending = false;
                if depth + opens - closes > depth {
                    test_outside = Some(depth);
                }
                depth += opens - closes;
                continue;
            }
            if line.trim_end().ends_with(';') {
                pending = false;
                continue;
            }
            // Attributes and a signature that runs over several lines.
            continue;
        }
        depth += opens - closes;
        lines.push((idx + 1, line));
    }
    lines
}

/// Every printing macro in the production code under `dir/crates`, as `path:line: code`.
pub fn check(dir: &Path) -> anyhow::Result<Vec<String>> {
    let crates_dir = dir.join("crates");
    if !crates_dir.exists() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    let mut stack = vec![crates_dir];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
            let path = entry?.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let rel = path
                .strip_prefix(dir)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if crate::is_test_only_rs(&rel) || ALLOWED.iter().any(|(file, _)| *file == rel) {
                continue;
            }
            let src = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            for (number, line) in production_lines(&src) {
                if prints(line) {
                    found.push(format!("{rel}:{number}: {}", line.trim()));
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Fails when production code prints outside [`ALLOWED`].
pub fn run(dir: &Path) -> anyhow::Result<()> {
    let bad = check(dir)?;
    if !bad.is_empty() {
        bail!(
            "printing outside the command line: use `log::` (with an `event` from \
             lumap_core::flight when it is one), or add the file to ALLOWED in \
             xtask/src/prints.rs with the reason:\n{}",
            bad.join("\n")
        );
    }
    println!("==> no stray printing");
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn printing_macros_are_told_from_comments_and_longer_names() {
        assert!(prints("    eprintln!(\"x\");"));
        assert!(prints("let y = dbg!(x);"));
        assert!(prints("print!(\"{line}\")"));
        assert!(!prints("// println!(\"old\")"));
        assert!(!prints("let x = 1; // then eprintln!"));
        assert!(!prints("my_println!(\"x\");"));
        assert!(!prints("writeln!(out, \"x\")"));
        assert!(!prints("log::info!(\"printed\")"));
    }

    #[test]
    fn stray_printing_is_caught_and_tests_and_the_command_line_may_print() {
        let dir = std::env::temp_dir().join(format!("xtask-prints-{}", std::process::id()));
        let src = dir.join("crates/lumap-app/src");
        std::fs::create_dir_all(src.join("editor/ui_tests")).unwrap();
        std::fs::write(
            src.join("leak.rs"),
            "fn quiet() {}\nfn loud() {\n    eprintln!(\"oops\");\n}\n#[cfg(test)]\nmod tests {\n    \
             fn ok() {\n        println!(\"in a test\");\n    }\n}\nfn after() { println!(\"again\"); }\n\
             #[cfg(test)]\nuse std::fmt;\nfn last() { dbg!(1); }\n",
        )
        .unwrap();
        std::fs::write(src.join("cli.rs"), "fn out() { println!(\"wrote\"); }\n").unwrap();
        std::fs::write(
            src.join("editor/ui_tests/a.rs"),
            "fn t() { println!(\"x\"); }\n",
        )
        .unwrap();
        let bad = check(&dir).unwrap();
        assert_eq!(bad.len(), 3, "{bad:?}");
        assert!(
            bad[0].starts_with("crates/lumap-app/src/leak.rs:11:"),
            "{bad:?}"
        );
        assert!(
            bad[1].starts_with("crates/lumap-app/src/leak.rs:14:"),
            "{bad:?}"
        );
        assert!(
            bad[2].starts_with("crates/lumap-app/src/leak.rs:3:"),
            "{bad:?}"
        );
        assert!(run(&dir).is_err());
        assert!(check(&dir.join("nowhere")).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_tree_prints_only_where_it_is_allowed_and_every_allowed_file_exists() {
        assert_eq!(check(&crate::root()).unwrap(), Vec::<String>::new());
        for (file, why) in ALLOWED {
            assert!(crate::root().join(file).exists(), "{file}");
            assert!(!why.is_empty());
        }
    }
}
