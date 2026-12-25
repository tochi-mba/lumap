//! `lumap migrate` on a show that holds what belongs to one computer.
#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn migrate_leaves_the_token_out_and_says_the_old_file_still_holds_it() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.lumap.toml");
    let show = |token: &str| {
        format!(
            "schema_version = 2\nname = \"old\"\n\n[[smart_home.targets]]\nid = \"ha\"\n\
             name = \"Home\"\nurl = \"http://homeassistant.local:8123\"\n\
             bearer_token = {token}\nis_home_assistant = true\n"
        )
    };
    std::fs::write(&old, show("\"SECRET-TOKEN\"")).unwrap();
    let out = dir.path().join("new.lumap.toml");
    Command::cargo_bin("lumap")
        .unwrap()
        .args(["migrate", old.to_str().unwrap()])
        .args(["--out", out.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("token").and(predicate::str::contains("SECRET").not()));
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("homeassistant.local") && !text.contains("SECRET-TOKEN"));
    // A file that is not TOML just there is told by its line, never by its words.
    std::fs::write(&old, show("\"SECRET-TOKEN")).unwrap();
    Command::cargo_bin("lumap")
        .unwrap()
        .args(["migrate", old.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("line 8").and(predicate::str::contains("SECRET").not()));
}

/// A show that holds a token, a home address and a safety list.
const HOLDS_ALL: &str = r#"
schema_version = 2
name = "old"

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "red"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]

[[surfaces]]
id = "s"
output = "o"
source = "red"

[[smart_home.targets]]
id = "ha"
name = "Home"
url = "http://smith.example.org:8123"
bearer_token = "SECRET-TOKEN"
is_home_assistant = true

[focus]
safety_sources = ["Smoke alarm"]
"#;

/// `args` are refused, `old` is as it was and nothing private is printed.
fn refused(args: &[&str], old: &std::path::Path) {
    let private = predicate::str::contains("SECRET").or(predicate::str::contains("smith"));
    Command::cargo_bin("lumap")
        .unwrap()
        .args(args)
        .assert()
        .failure()
        .stderr(
            predicate::str::contains("--out")
                .and(predicate::str::contains("access token"))
                .and(predicate::str::contains("safety alert sources"))
                .and(private.not()),
        );
    assert_eq!(std::fs::read_to_string(old).unwrap(), HOLDS_ALL);
}

#[test]
fn migrate_never_writes_over_a_show_that_holds_the_only_token() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.lumap.toml");
    std::fs::write(&old, HOLDS_ALL).unwrap();
    let path = old.to_str().unwrap();
    refused(&["migrate", path], &old);
    // The same file by another way of writing it.
    let same = dir.path().join(".").join("old.lumap.toml");
    refused(&["migrate", path, "--out", same.to_str().unwrap()], &old);
}

#[test]
fn import_mapping_never_writes_over_a_show_that_holds_the_only_token() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.lumap.toml");
    std::fs::write(&old, HOLDS_ALL).unwrap();
    let path = old.to_str().unwrap();
    let map = dir.path().join("spot.lumap-map.toml");
    let map = map.to_str().unwrap();
    let lumap = || Command::cargo_bin("lumap").unwrap();
    lumap()
        .args(["export-mapping", path, "--out", map, "--no-scans"])
        .assert()
        .success();
    refused(&["import-mapping", path, map], &old);
    let new = dir.path().join("new.lumap.toml");
    lumap()
        .args(["import-mapping", path, map])
        .args(["--out", new.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("access token"));
    let text = std::fs::read_to_string(&new).unwrap();
    for gone in ["SECRET", "smith", "Smoke alarm"] {
        assert!(!text.contains(gone), "{gone}");
    }
    assert_eq!(std::fs::read_to_string(&old).unwrap(), HOLDS_ALL);
}

#[test]
fn broken_show_prints_no_secret_in_line_wrong_kind_or_bare_number() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("broken.lumap.toml");
    let cases = [
        (
            "schema_version = 2\nname = \"x\"\nsecret = \"MARKER-LINE\n",
            "MARKER-LINE",
        ),
        (
            "schema_version = 2\nname = \"x\"\nsecret_token = \"MARKER-SHORT\n",
            "MARKER-SHORT",
        ),
        (
            "schema_version = 2\nname = \"x\"\n\n[[smart_home.targets]]\nid = \"ha\"\nname = \"Home\"\nurl = \"http://homeassistant.local:8123\"\nbearer_token = 123456789\n",
            "123456789",
        ),
        (
            "schema_version = \"MARKER-KIND\"\nname = \"x\"\n",
            "MARKER-KIND",
        ),
        (
            "schema_version = 2\nname = \"x\"\nfoo = 99999999999999999999999999999\n",
            "99999999999999999999999999999",
        ),
    ];
    for (toml_text, marker) in cases {
        std::fs::write(&show, toml_text).unwrap();
        for sub in ["validate", "migrate", "render"] {
            let mut cmd = Command::cargo_bin("lumap").unwrap();
            cmd.args([sub, show.to_str().unwrap()]);
            if sub == "render" {
                cmd.args(["--out", dir.path().join("out.png").to_str().unwrap()]);
            }
            let out = cmd.output().unwrap();
            assert!(!out.status.success(), "{sub} should fail for {marker}");
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            assert!(
                !combined.contains(marker),
                "{sub} leaked marker {marker:?} in:\n{combined}"
            );
        }
    }
}
