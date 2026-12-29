//! Subprocess tests for `validate --json`, `render --cue` / `--at`, and conflict errors.

#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;

fn lumap() -> Command {
    let mut c = Command::cargo_bin("lumap").unwrap();
    c.env("RUST_LOG", "warn");
    c
}

fn demo(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("demo.lumap.toml");
    lumap()
        .args(["new", path.to_str().unwrap()])
        .assert()
        .success();
    path
}

#[test]
fn validate_json_prints_one_object_per_line_and_sets_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let valid = demo(dir.path());
    lumap()
        .args(["validate", valid.to_str().unwrap(), "--json"])
        .assert()
        .success();

    let broken = dir.path().join("broken.lumap.toml");
    std::fs::write(
        &broken,
        "schema_version = 2\n[[surfaces]]\nid = \"s\"\noutput = \"ghost\"\nsource = \"ghost\"\n",
    )
    .unwrap();
    let out = lumap()
        .args(["validate", broken.to_str().unwrap(), "--json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        3,
        "expected one JSON object per fault or warning: {text}"
    );
    let mut errors = 0usize;
    let mut warnings = 0usize;
    for line in lines {
        let obj: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(obj["message"].as_str().is_some_and(|m| !m.is_empty()));
        match obj["error"].as_bool() {
            Some(true) => errors += 1,
            Some(false) => warnings += 1,
            None => panic!("expected boolean `error` field: {line}"),
        }
    }
    assert_eq!(errors, 2, "{text}");
    assert_eq!(warnings, 1, "{text}");

    let syntax = dir.path().join("syntax.lumap.toml");
    std::fs::write(&syntax, "schema_version = 2\nname = \"unterminated\n").unwrap();
    let syn_out = lumap()
        .args(["validate", syntax.to_str().unwrap(), "--json"])
        .assert()
        .code(1)
        .get_output()
        .stdout
        .clone();
    let syn_text = String::from_utf8(syn_out).unwrap();
    let obj: serde_json::Value = serde_json::from_str(syn_text.trim()).unwrap();
    assert_eq!(obj["error"], true);
    assert!(obj["line"].as_u64().is_some());
    assert!(obj["column"].as_u64().is_some());
}

#[test]
fn render_cue_and_at_validate_conflicts_and_render_frames() {
    let dir = tempfile::tempdir().unwrap();
    let path = demo(dir.path());
    lumap()
        .args([
            "render",
            path.to_str().unwrap(),
            "--cue",
            "1",
            "--at",
            "2.0",
            "--software",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("Choose either --cue or --at"));

    lumap()
        .args([
            "render",
            path.to_str().unwrap(),
            "--cue",
            "1",
            "--ambient",
            "--software",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--ambient"));

    let with_cues = dir.path().join("cues.lumap.toml");
    let mut text: String = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .filter(|line| line.trim() != "cues = []")
        .collect::<Vec<_>>()
        .join("\n");
    text.push_str(
        "\n[[cues]]\nid = \"c1\"\nname = \"Opening\"\nfade_seconds = 0.0\n\
         [[cues]]\nid = \"c2\"\nname = \"Finale\"\nfade_seconds = 0.0\n",
    );
    std::fs::write(&with_cues, text).unwrap();

    lumap()
        .args([
            "render",
            with_cues.to_str().unwrap(),
            "--cue",
            "99",
            "--software",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("1 (Opening), 2 (Finale)"));

    let out_dir = dir.path().join("frames");
    lumap()
        .args([
            "render",
            with_cues.to_str().unwrap(),
            "--cue",
            "2",
            "--software",
            "--out",
            out_dir.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert!(out_dir.join("left.png").is_file());

    let at_dir = dir.path().join("at_frames");
    lumap()
        .args([
            "render",
            with_cues.to_str().unwrap(),
            "--at",
            "0.0",
            "--software",
            "--out",
            at_dir.to_str().unwrap(),
        ])
        .assert()
        .success();
    assert!(at_dir.join("left.png").is_file());
}
