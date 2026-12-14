//! The tests that are not Rust and not the website's own: the lab CLI and Companion SDK
//! clients (`tests/lab`), the lumap-assistant package (`python/lumap-assistant/tests`) and the
//! phone remote's page script on its fake DOM (`tests/remote/*.test.mjs`). `cargo xtask site`
//! runs them beside the site checks, and CI's Website job runs the same commands.

use crate::{root, run};
use std::path::Path;
use std::process::Command;

/// The Python suites: the lab CLI and SDK clients, then lumap-assistant and its `--version`.
pub fn python_suites(python: &str) -> anyhow::Result<()> {
    let mut lab = Command::new(python);
    lab.args([
        "-m",
        "unittest",
        "discover",
        "-s",
        "tests/lab",
        "-p",
        "test_*.py",
    ])
    .current_dir(root());
    run("lab CLI and SDK client tests", lab)?;
    let package = root().join("python/lumap-assistant");
    let mut assistant = Command::new(python);
    assistant
        .args([
            "-m",
            "unittest",
            "discover",
            "-s",
            "python/lumap-assistant/tests",
            "-p",
            "test_*.py",
        ])
        .env("PYTHONPATH", &package)
        .current_dir(root());
    run("lumap-assistant tests", assistant)?;
    let mut version = Command::new(python);
    version
        .args(["-m", "lumap_assistant", "--version"])
        .env("PYTHONPATH", &package)
        .current_dir(root());
    run("lumap-assistant runs", version)
}

/// Every `*.test.mjs` directly in `dir`, as paths relative to the workspace root with forward
/// slashes, sorted. Helpers beside them (`harness.mjs`) are not tests.
pub fn node_tests(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let is_test = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".test.mjs"));
        if is_test && path.is_file() {
            let rel = path.strip_prefix(root()).unwrap_or(&path);
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    out.sort();
    Ok(out)
}

/// The phone remote's page tests (`node --test tests/remote/*.test.mjs`).
pub fn remote_page(node: &str) -> anyhow::Result<()> {
    let tests = node_tests(&root().join("tests/remote"))?;
    anyhow::ensure!(!tests.is_empty(), "no tests in tests/remote");
    let mut cmd = Command::new(node);
    cmd.arg("--test").args(&tests).current_dir(root());
    run("phone remote page tests", cmd)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_remote_page_tests_are_found_and_the_harness_is_not_one() {
        let found = node_tests(&root().join("tests/remote")).unwrap();
        assert!(found.contains(&"tests/remote/remote.test.mjs".to_string()));
        assert!(found.contains(&"tests/remote/remote-ask.test.mjs".to_string()));
        assert!(found.iter().all(|t| t.ends_with(".test.mjs")), "{found:?}");
    }
}
