//! Developer tasks: `cargo xtask ci` runs the same gate as the CI workflow, locally.
//!
//! Steps: file-length check (no source file over 1000 lines), fmt check, clippy (all targets, all features, warnings denied), rustdoc, the website checks and the Python and
//! JavaScript suites (`scripts.rs`), cargo-deny,
//! tests (nextest when installed, `cargo test` otherwise) and, when `cargo-llvm-cov` is
//! installed, the same measured coverage baseline CI enforces (see `coverage.rs`).

#![allow(clippy::print_stdout, clippy::print_stderr)]

use anyhow::{bail, Context};
use std::path::{Path, PathBuf};
use std::process::Command;

mod adrs;
mod coverage;
mod docs;
mod em_dashes;
mod licences;
mod prints;
mod scripts;
mod secrets;
mod shelf;
mod shelf_film;
mod site_docs;
mod uncalled;
mod unicode;

/// Longest a source file may be; longer ones get split into modules.
pub const MAX_FILE_LINES: usize = 1000;

/// Made from `docs/terms.json`: nobody edits them, and a glossary is one page.
const MADE_LONG: &[&str] = &[
    "docs/reference/glossary.md",
    "site/docs/reference/glossary.html",
];

/// Source files (Rust, WGSL, HTML, TOML, Markdown, YAML, JS, MJS, CSS, Python, PowerShell,
/// Inno, C#, JSON) under `dir` that exceed [`MAX_FILE_LINES`], as `path: lines`.
pub fn long_files(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
            let path = entry?.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if !matches!(
                    name,
                    "target" | "dist" | ".git" | "node_modules" | "lab-runs" | ".claude"
                ) {
                    stack.push(path);
                }
                continue;
            }
            let counted = matches!(
                path.extension().and_then(|e| e.to_str()),
                Some(
                    "rs" | "wgsl"
                        | "html"
                        | "toml"
                        | "md"
                        | "yml"
                        | "yaml"
                        | "js"
                        | "mjs"
                        | "css"
                        | "py"
                        | "ps1"
                        | "iss"
                        | "cs"
                        | "json"
                )
            ) && name != "Cargo.lock"
                && !MADE_LONG.iter().any(|made| path.ends_with(made));
            if counted {
                let lines = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading {}", path.display()))?
                    .lines()
                    .count();
                if lines > MAX_FILE_LINES {
                    out.push(format!("{}: {lines}", path.display()));
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

fn check_file_lengths() -> anyhow::Result<()> {
    println!("==> file lengths (max {MAX_FILE_LINES} lines)");
    let long = long_files(&root())?;
    if long.is_empty() {
        Ok(())
    } else {
        bail!("files over {MAX_FILE_LINES} lines: {}", long.join(", "))
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

fn run(step: &str, mut cmd: Command) -> anyhow::Result<()> {
    println!("==> {step}");
    let status = cmd
        .current_dir(root())
        .status()
        .with_context(|| format!("running {step}"))?;
    if !status.success() {
        bail!("{step} failed ({status})");
    }
    Ok(())
}

fn cargo(args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO"));
    c.args(args);
    c
}

fn has_subcommand(name: &str) -> bool {
    Command::new(env!("CARGO"))
        .args([name, "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
}

fn ci() -> anyhow::Result<()> {
    check_file_lengths()?;
    unicode::run(&root())?;
    em_dashes::run(&root())?;
    platforms(false)?;
    docs::run(&root())?;
    site_docs::run(&root(), false)?;
    shelf::run(&root(), false)?;
    run_platforms_isolation()?;
    prints::run(&root())?;
    secrets::run(&root())?;
    run("fmt", cargo(&["fmt", "--all", "--check"]))?;
    run(
        "clippy",
        cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ]),
    )?;
    run(
        "clippy (default features)",
        cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ]),
    )?;
    let mut doc = cargo(&["doc", "--workspace", "--no-deps", "--all-features"]);
    doc.env("RUSTDOCFLAGS", "-D warnings");
    run("doc", doc)?;
    site()?;
    if has_subcommand("deny") {
        run("deny", cargo(&["deny", "check"]))?;
    } else {
        println!("==> deny skipped (cargo-deny not installed; install with: cargo install cargo-deny --locked)");
    }
    if has_subcommand("nextest") {
        run(
            "test",
            cargo(&["nextest", "run", "--workspace", "--all-features"]),
        )?;
        run(
            "doctest",
            cargo(&["test", "--workspace", "--all-features", "--doc"]),
        )?;
    } else {
        run("test", cargo(&["test", "--workspace", "--all-features"]))?;
    }
    if has_subcommand("llvm-cov") {
        coverage()?;
    } else {
        println!("==> coverage skipped (cargo-llvm-cov not installed; install with: cargo install cargo-llvm-cov --locked)");
    }
    println!("==> all green");
    Ok(())
}

/// Runs cargo-llvm-cov and enforces the coverage floors in `coverage.rs`.
fn coverage() -> anyhow::Result<()> {
    println!("==> coverage");
    let output = Command::new(env!("CARGO"))
        .args([
            "llvm-cov",
            "--workspace",
            "--all-features",
            "--json",
            "--summary-only",
        ])
        .current_dir(root())
        .output()
        .context("running cargo llvm-cov")?;
    if !output.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        bail!("cargo llvm-cov failed");
    }
    coverage::check(&String::from_utf8_lossy(&output.stdout))
}

/// First of `names` that runs with `--version`, so `python3` on Linux and `python` on Windows
/// are both found.
fn tool(names: &[&str]) -> Option<String> {
    names
        .iter()
        .find(|name| {
            Command::new(name)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        })
        .map(ToString::to_string)
}

/// Checks the GitHub Pages site the way the Pages workflow does: the checker, its tests, and
/// the page script's tests, then the lab, assistant and phone remote suites (`scripts.rs`).
/// Python is required; Node is used when present.
fn site() -> anyhow::Result<()> {
    let python = tool(&["python3", "python"]).context("python is needed to check the site")?;
    let mut check = Command::new(&python);
    check.arg("scripts/check_site.py").current_dir(root());
    run("site check", check)?;
    let mut tests = Command::new(&python);
    tests
        .args([
            "-m",
            "unittest",
            "discover",
            "-s",
            "tests/site",
            "-p",
            "test_*.py",
        ])
        .current_dir(root());
    run("site checker tests", tests)?;
    todo_list(&python)?;
    scripts::python_suites(&python)?;
    if let Some(node) = tool(&["node"]) {
        let mut script = Command::new(&node);
        script
            .args([
                "--test",
                "--experimental-test-coverage",
                "--test-coverage-include=site/**",
                "--test-coverage-lines=100",
                "--test-coverage-branches=100",
                "--test-coverage-functions=100",
                // Node reads the pattern itself, on every system.
                "tests/site/*.test.mjs",
            ])
            .current_dir(root());
        run("site script tests", script)?;
        scripts::remote_page(&node)?;
    } else {
        println!("==> site script and remote page tests skipped (node not installed; install from https://nodejs.org/)");
    }
    Ok(())
}

/// The shared to-do list (`todo/`): every task file well formed, and the script's tests.
fn todo_list(python: &str) -> anyhow::Result<()> {
    let mut check = Command::new(python);
    check.args(["scripts/todo.py", "check"]).current_dir(root());
    run("todo list", check)?;
    let mut tryout = Command::new(python);
    tryout
        .args(["scripts/tryout.py", "check"])
        .current_dir(root());
    run("tryout list", tryout)?;
    let mut tests = Command::new(python);
    tests
        .args([
            "-m",
            "unittest",
            "discover",
            "-s",
            "tests/todo",
            "-p",
            "test_*.py",
        ])
        .current_dir(root());
    run("todo script tests", tests)
}

/// `docs/platforms.json`: what lumap does on each platform.
#[derive(Debug, serde::Deserialize)]
pub struct Platforms {
    /// Column order.
    pub platforms: Vec<String>,
    /// One row per capability.
    pub rows: Vec<PlatformRow>,
}

/// One capability and its state per platform.
#[derive(Debug, serde::Deserialize)]
pub struct PlatformRow {
    /// Short id.
    pub id: String,
    /// What it is.
    pub capability: String,
    /// `supported`, `planned` or `n/a` on Windows.
    pub windows: String,
    /// The same on macOS.
    pub macos: String,
    /// The same on Linux.
    pub linux: String,
    /// The test (a `fn` name) or file that proves a `supported` cell; empty when nothing is
    /// supported yet.
    pub test: String,
}

impl PlatformRow {
    fn cell(&self, platform: &str) -> &str {
        match platform {
            "windows" => &self.windows,
            "macos" => &self.macos,
            "linux" => &self.linux,
            _ => "",
        }
    }
}

/// Renders the Markdown table for the platforms file.
pub fn render_platforms(p: &Platforms) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(concat!(
        "# Platforms

",
        "What lumap does on each platform, generated from `docs/platforms.json` by ",
        "`cargo xtask platforms`; CI fails when this file is stale. A *supported* cell names the ",
        "test or file that proves it; *planned* is on the way; *n/a* does not apply there.

"
    ));
    let totals: Vec<String> = p
        .platforms
        .iter()
        .map(|pl| {
            let n = p.rows.iter().filter(|r| r.cell(pl) == "supported").count();
            format!("{pl}: {n} supported")
        })
        .collect();
    let _ = writeln!(
        out,
        "Totals: {}.
",
        totals.join(", ")
    );
    out.push_str(
        "| Capability | Windows | macOS | Linux | Proof |
|---|---|---|---|---|
",
    );
    for r in &p.rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | `{}` |",
            r.capability, r.windows, r.macos, r.linux, r.test
        );
    }
    out
}

/// Every problem with the platforms file: unknown states, a `supported` cell without proof, a
/// proof that is neither a `fn` in the tree nor a file.
pub fn check_platforms(
    p: &Platforms,
    fn_exists: impl Fn(&str) -> bool,
    file_exists: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut problems = Vec::new();
    for r in &p.rows {
        for pl in &p.platforms {
            let cell = r.cell(pl);
            if !matches!(cell, "supported" | "planned" | "n/a") {
                problems.push(format!(
                    "{}: {pl} is {cell:?}, not supported, planned or n/a",
                    r.id
                ));
            }
        }
        let supported = p.platforms.iter().any(|pl| r.cell(pl) == "supported");
        if supported && r.test.is_empty() {
            problems.push(format!("{}: supported somewhere but names no proof", r.id));
        }
        if !r.test.is_empty() && !fn_exists(&r.test) && !file_exists(&r.test) {
            problems.push(format!(
                "{}: proof {:?} is neither a test fn nor a file",
                r.id, r.test
            ));
        }
    }
    problems
}

fn load_platforms() -> anyhow::Result<Platforms> {
    let path = root().join("docs/platforms.json");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// Whether `source` defines a `#[test]` function named `name`.
pub fn test_fn_in_source(source: &str, name: &str) -> bool {
    let needle = format!("fn {name}(");
    let lines: Vec<&str> = source.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        let Some(pos) = line.find(&needle) else {
            continue;
        };
        let before = line[..pos].trim();
        if !before.is_empty() && before != "pub" && before != "async" && before != "pub async" {
            continue;
        }
        let mut back = idx;
        let mut attr_depth: usize = 0;
        while back > 0 {
            back -= 1;
            let trimmed = lines[back].trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            if attr_depth > 0 || trimmed.ends_with(']') {
                for ch in trimmed.chars().rev() {
                    match ch {
                        ']' | ')' => attr_depth += 1,
                        '[' | '(' => attr_depth = attr_depth.saturating_sub(1),
                        _ => {}
                    }
                }
                if trimmed.starts_with("#[")
                    && attr_depth == 0
                    && (trimmed == "#[test]"
                        || trimmed.starts_with("#[test(")
                        || trimmed.contains("::test]")
                        || trimmed.contains("::test("))
                {
                    return true;
                }
                continue;
            }
            break;
        }
    }
    false
}

/// Reads every `.rs` source file under `crates/` and `tests/` once so proof checks do not
/// re-walk the repository for every row of `docs/platforms.json`.
fn read_rs_tree(root: &Path) -> Vec<String> {
    let mut sources = Vec::new();
    let mut stack = vec![root.join("crates"), root.join("tests")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    sources.push(text);
                }
            }
        }
    }
    sources
}

/// `cargo xtask platforms`: writes docs/reference/platforms.md. `check-platforms`: verifies the json and
/// that the Markdown is current.
fn platforms(write: bool) -> anyhow::Result<()> {
    let p = load_platforms()?;
    let root = root();
    let sources = read_rs_tree(&root);
    let problems = check_platforms(
        &p,
        |name| sources.iter().any(|s| test_fn_in_source(s, name)),
        |f| root.join(f).exists(),
    );
    if !problems.is_empty() {
        bail!("docs/platforms.json: {}", problems.join("; "));
    }
    let md = render_platforms(&p);
    let path = root.join("docs/reference/platforms.md");
    let current = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    // The front matter (the date, the related pages) is a person's to set.
    let front = current
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n"))
        .map_or("", |end| &current[..end + "---\n\n---\n".len()]);
    let md = format!("{front}{md}");
    if write {
        std::fs::write(&path, &md).with_context(|| format!("writing {}", path.display()))?;
        println!("wrote {}", path.display());
    } else {
        if current != md {
            bail!("docs/reference/platforms.md is stale; run `cargo xtask platforms`");
        }
        println!("==> platforms table is current ({} rows)", p.rows.len());
    }
    Ok(())
}

/// Approved production path prefixes under `dir` where OS `cfg(...)` gates are allowed.
const APPROVED_PLATFORM_PREFIXES: &[&str] = &[
    "crates/lumap-sources/src/live_input/",
    "crates/lumap-render/src/gpu_context.rs",
    "crates/lumap-control/src/platform.rs",
];

fn is_test_only_rs(rel: &str) -> bool {
    rel.ends_with("_tests.rs")
        || rel.ends_with("/tests.rs")
        || rel.contains("/tests/")
        || rel.contains("/ui_tests/")
}

fn contains_os_cfg(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with("//")
        || trimmed == r#"#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]"#
    {
        return false;
    }
    let Some(pos) = trimmed
        .find("cfg(")
        .or_else(|| trimmed.find("cfg!("))
        .or_else(|| trimmed.find("cfg_attr("))
    else {
        return false;
    };
    let rest = &trimmed[pos..];
    rest.contains("windows") || rest.contains("unix") || rest.contains("target_os")
}

/// Scans non-test `.rs` files under `dir/crates` for `cfg(...windows|unix|target_os...)` outside
/// the approved platform boundaries (`lumap-sources::live_input`, `lumap-render::gpu`, and
/// `lumap-control::platform`). Returns violations formatted as `path:line: content`.
pub fn check_platforms_isolation(dir: &Path) -> anyhow::Result<Vec<String>> {
    let crates_dir = dir.join("crates");
    if !crates_dir.exists() {
        return Ok(Vec::new());
    }
    let mut violations = Vec::new();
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
            if is_test_only_rs(&rel)
                || APPROVED_PLATFORM_PREFIXES
                    .iter()
                    .any(|p| rel.starts_with(p))
            {
                continue;
            }
            let src = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            let mut in_cfg_test = false;
            let mut brace_depth: i32 = 0;
            let mut test_depth: i32 = 0;
            let mut pending_cfg_test = false;
            for (idx, line) in src.lines().enumerate() {
                let trimmed = line.trim();
                if in_cfg_test {
                    brace_depth += line.matches('{').count() as i32;
                    brace_depth -= line.matches('}').count() as i32;
                    if brace_depth < test_depth {
                        in_cfg_test = false;
                    }
                } else {
                    if trimmed.starts_with("#[cfg(test)]") {
                        pending_cfg_test = true;
                    } else if contains_os_cfg(line) {
                        violations.push(format!("{rel}:{}: {trimmed}", idx + 1));
                    }
                    brace_depth += line.matches('{').count() as i32;
                    if pending_cfg_test && line.contains('{') {
                        in_cfg_test = true;
                        pending_cfg_test = false;
                        test_depth = brace_depth - line.matches('}').count() as i32;
                    }
                    brace_depth -= line.matches('}').count() as i32;
                    if pending_cfg_test && line.ends_with(';') {
                        pending_cfg_test = false;
                    }
                    if in_cfg_test && brace_depth < test_depth {
                        in_cfg_test = false;
                    }
                }
            }
        }
    }
    violations.sort();
    Ok(violations)
}

fn run_platforms_isolation() -> anyhow::Result<()> {
    let bad = check_platforms_isolation(&root())?;
    if !bad.is_empty() {
        bail!("platform cfg outside approved modules:\n{}", bad.join("\n"));
    }
    println!("==> platform isolation ok");
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let task = std::env::args().nth(1).unwrap_or_default();
    match task.as_str() {
        "ci" => ci(),
        "file-lengths" => check_file_lengths(),
        "check-unicode" => unicode::run(&root()),
        "site" => site(),
        "platforms" => platforms(true),
        "check-platforms" => platforms(false),
        "check-docs" => docs::run(&root()),
        "reference" => run(
            "reference pages from the code",
            cargo(&[
                "run",
                "-q",
                "-p",
                "lumap-app",
                "--",
                "reference",
                "docs/reference",
            ]),
        ),
        "docs" => site_docs::run(&root(), true),
        "check-site-docs" => site_docs::run(&root(), false),
        "shelf" => shelf::run(&root(), true),
        "check-shelf" => shelf::run(&root(), false),
        "check-em-dashes" => em_dashes::run(&root()),
        "check-platforms-isolation" => run_platforms_isolation(),
        "check-prints" => prints::run(&root()),
        "check-secrets" => secrets::run(&root()),
        "check-uncalled" => uncalled::run(&root()),
        "icon" => run(
            "icon",
            cargo(&[
                "run",
                "-q",
                "-p",
                "lumap-app",
                "--",
                "icon",
                "assets/lumap.ico",
            ]),
        ),
        "shelf-film" => {
            let mut film = shelf_film::command();
            film.args(std::env::args().skip(2));
            run("shelf film", film)
        }
        "check-shelf-films" => shelf_film::check(&root()),
        "scan-bench" => {
            let mut bench = cargo(&[
                "run",
                "-q",
                "--release",
                "-p",
                "lumap-vision",
                "--example",
                "scan_bench",
                "--",
            ]);
            bench.args(std::env::args().skip(2));
            run("scan bench", bench)
        }
        "coverage" => coverage(),
        "check-coverage" => {
            let path = std::env::args()
                .nth(2)
                .context("usage: xtask check-coverage <llvm-cov.json>")?;
            let json = std::fs::read_to_string(&path).with_context(|| format!("reading {path}"))?;
            coverage::check(&json)
        }
        "licences" | "licenses" => {
            let arg2 = std::env::args().nth(2);
            let out = match arg2.as_deref() {
                Some("--out") => Some(PathBuf::from(
                    std::env::args()
                        .nth(3)
                        .context("usage: cargo xtask licences [--out PATH]")?,
                )),
                Some(path) => Some(PathBuf::from(path)),
                None => None,
            };
            licences::run(&root(), out.as_deref())
        }
        _ => bail!("usage: cargo xtask <ci|file-lengths|check-unicode|check-em-dashes|site|docs|reference|check-docs|check-site-docs|shelf|check-shelf|platforms|check-platforms|check-platforms-isolation|check-prints|check-secrets|check-uncalled|icon|licences|scan-bench|coverage|check-coverage FILE|shelf-film ID|check-shelf-films>"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn long_files_are_found_and_the_tree_is_within_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("short.rs"), "fn a() {}\n").unwrap();
        std::fs::write(dir.join("long.rs"), "//\n".repeat(MAX_FILE_LINES + 1)).unwrap();
        std::fs::write(dir.join("long.js"), "//\n".repeat(MAX_FILE_LINES + 1)).unwrap();
        std::fs::write(dir.join("long.py"), "#\n".repeat(MAX_FILE_LINES + 1)).unwrap();
        std::fs::write(dir.join("long.png"), "x\n".repeat(MAX_FILE_LINES + 1)).unwrap();
        std::fs::write(dir.join("target").join("gen.rs"), "x\n".repeat(2000)).unwrap();
        let found = long_files(dir).unwrap();
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found
            .iter()
            .any(|p| p.ends_with(&format!("long.js: {}", MAX_FILE_LINES + 1))));
        assert!(found
            .iter()
            .any(|p| p.ends_with(&format!("long.py: {}", MAX_FILE_LINES + 1))));
        assert!(found
            .iter()
            .any(|p| p.ends_with(&format!("long.rs: {}", MAX_FILE_LINES + 1))));
        assert_eq!(long_files(&root()).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn platform_isolation_catches_leaks_and_tree_is_clean() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        std::fs::create_dir_all(dir.join("crates/lumap-app/src")).unwrap();
        std::fs::create_dir_all(dir.join("crates/lumap-sources/src/live_input")).unwrap();
        std::fs::write(
            dir.join("crates/lumap-app/src/leak.rs"),
            "#[cfg(target_os = \"windows\")]\nfn bad() {}\nfn bad_macro() -> bool { cfg!(windows) }\n#[cfg(test)]\nmod tests {\n  #[cfg(unix)]\n  fn ok_in_test() {}\n}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("crates/lumap-sources/src/live_input/ok.rs"),
            "#[cfg(windows)]\nfn allowed() {}\n",
        )
        .unwrap();
        let bad = check_platforms_isolation(dir).unwrap();
        assert_eq!(bad.len(), 2, "{bad:?}");
        assert!(bad[0].starts_with("crates/lumap-app/src/leak.rs:1:"));
        assert!(bad[1].starts_with("crates/lumap-app/src/leak.rs:3:"));
        assert_eq!(
            check_platforms_isolation(&root()).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn test_fn_in_source_requires_test_attribute() {
        let helper = "pub fn helper() {}\n";
        assert!(!test_fn_in_source(helper, "helper"));
        let test = "#[test]\n#[ignore]\nfn my_test() {}\n";
        assert!(test_fn_in_source(test, "my_test"));
        let spaced = "#[test]\n// why\n\npub async fn asyncish_test() {}\n";
        assert!(test_fn_in_source(spaced, "asyncish_test"));
        let multiline_attr =
            "#[test]\n#[allow(\n    clippy::unwrap_used,\n    reason = \"fixture [ok]\"\n)]\nfn attr_test() {}\n";
        assert!(test_fn_in_source(multiline_attr, "attr_test"));
    }
}
