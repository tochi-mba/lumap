//! `lumap validate` says where a show is wrong, and the shows people copy are current.
#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;

/// `lumap validate` on a file that holds `text`: its exit code, what it printed and what it
/// printed as an error, with the file's folder taken out.
fn validate(text: &str) -> (Option<i32>, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("broken.lumap.toml");
    std::fs::write(&path, text).unwrap();
    let ran = Command::cargo_bin("lumap")
        .unwrap()
        .env("RUST_LOG", "warn")
        .args(["validate", path.to_str().unwrap()])
        .output()
        .unwrap();
    let said = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes).replace(path.to_str().unwrap(), "broken.lumap.toml")
    };
    (ran.status.code(), said(&ran.stdout), said(&ran.stderr))
}

#[test]
fn a_file_that_is_not_toml_is_told_by_line_and_column() {
    let (code, _, err) = validate("schema_version = 2\nname = \"wall\"\nmaster = = 1.0\n");
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("error: broken.lumap.toml:3:10: "), "{err}");
}

#[test]
fn a_value_of_the_wrong_type_is_told_by_line_column_and_field() {
    let (code, _, err) = validate(
        "schema_version = 2\n\n[[outputs]]\nid = \"wall\"\nwidth = \"wide\"\nheight = 720\n",
    );
    assert_eq!(code, Some(2), "{err}");
    let said =
        "error: broken.lumap.toml:5:9: invalid type: string, expected u32, in `outputs.width`";
    assert!(err.contains(said), "{err}");
}

/// Columns are counted in letters, as an editor counts them, not in bytes.
#[test]
fn a_column_after_letters_of_more_than_one_byte_is_the_one_an_editor_shows() {
    let (_, _, err) = validate("schema_version = 2\nname = \"\u{e9}\u{e9}\" x\n");
    assert!(err.contains("error: broken.lumap.toml:2:13: "), "{err}");
}

/// The older form fails before it is brought up to date, where another field is what is missing.
#[test]
fn an_older_file_is_never_given_the_place_of_another_fault() {
    let (code, _, err) = validate("[[outputs]]\nid = \"wall\"\nsize = [640, \"tall\"]\n");
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("error: broken.lumap.toml: "), "{err}");
    assert!(err.contains("`outputs.height`"), "{err}");
    // The first projector is whole in the older form, though it has no `width` either.
    let (_, _, err) = validate(
        "[[outputs]]\nid = \"a\"\nsize = [640, 480]\n\n[[outputs]]\nid = \"b\"\nheight = 480\n",
    );
    let said = "error: broken.lumap.toml: missing field `width`, in `outputs`";
    assert!(err.contains(said), "{err}");
}

/// Notepad on Windows puts a mark nobody sees before the first letter.
#[test]
fn a_mark_before_the_first_letter_is_not_counted() {
    let (_, _, err) = validate("\u{feff}name = = \"wall\"\n");
    assert!(err.contains("error: broken.lumap.toml:1:8: "), "{err}");
}

#[test]
fn what_is_wrong_in_a_file_that_reads_names_the_file() {
    let (code, out, _) = validate(
        "schema_version = 2\ngo_guard = 8.0\n[[surfaces]]\nid = \"s\"\noutput = \"ghost\"\nsource = \"ghost\"\n",
    );
    assert_eq!(code, Some(1), "{out}");
    let error = "broken.lumap.toml: error: surface \"s\" references unknown output \"ghost\"";
    assert!(out.contains(error), "{out}");
    let warning = "broken.lumap.toml: warning: The GO guard was 8";
    assert!(out.contains(warning), "{out}");
}

/// The place is said, never the line: it can hold a smart home's access token.
#[test]
fn a_token_on_the_broken_line_is_not_printed() {
    let (code, out, err) = validate(
        "schema_version = 2\n\n[[smart_home.targets]]\nid = \"ha\"\nbearer_token = \"SECRET-TOKEN\n",
    );
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("error: broken.lumap.toml:5:"), "{err}");
    assert!(!out.contains("SECRET") && !err.contains("SECRET"), "{err}");
}

/// A token can stand where another kind of value belongs, or without its quotes.
#[test]
fn a_value_that_does_not_fit_is_not_printed() {
    let target = "schema_version = 2\n[[smart_home.targets]]\nid = \"ha\"\nurl = \"x\"\n";
    let shows = [
        "schema_version = \"SECRET-91\"\n".to_string(),
        "schema_version = 2\nmaster = \"SECRET-91, expected `SECRET-91`\"\n".to_string(),
        "schema_version = 2\n[[sources]]\nid = \"a\"\nkind = \"SECRET-91\"\n".to_string(),
        format!("{target}bearer_token = 9191919191\n"),
        format!("{target}bearer_token = 91919191919191919191919191\n"),
        format!("{target}is_home_assistant = \"SECRET-91\"\n"),
    ];
    for show in shows {
        let (code, out, err) = validate(&show);
        assert_eq!(code, Some(2), "{show}{err}");
        let said = err.lines().find(|l| l.starts_with("error: ")).unwrap();
        assert!(said.len() > "error: broken.lumap.toml: ".len(), "{said}");
        for told in [&out, &err] {
            assert!(
                !told.contains("SECRET") && !told.contains("91919191"),
                "{told}"
            );
        }
    }
}

/// The shows a person copies from are in the schema lumap writes, so none looks out of date.
#[test]
fn the_guide_and_the_examples_say_the_schema_version_lumap_writes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let now = format!("schema_version = {}", lumap_core::project::SCHEMA_VERSION);
    let mut shows = vec![
        root.join("README.md"),
        root.join("docs/reference/project-file.md"),
    ];
    for entry in std::fs::read_dir(root.join("examples")).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().ends_with(".lumap.toml") {
            Command::cargo_bin("lumap")
                .unwrap()
                .args(["validate", path.to_str().unwrap()])
                .assert()
                .success()
                .stdout(predicate::str::contains("0 errors"));
            shows.push(path);
        }
    }
    assert!(shows.len() > 2, "no example was found");
    for path in shows {
        let text = std::fs::read_to_string(&path).unwrap();
        let said: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("schema_version = "))
            .collect();
        assert_eq!(said, [now.as_str()], "{}", path.display());
    }
}
