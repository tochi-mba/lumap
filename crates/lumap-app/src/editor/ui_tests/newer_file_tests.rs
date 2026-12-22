//! A show a newer lumap made is not saved over without a question, and a copy loses nothing.

use super::*;
use crate::editor::panels::newer_file::{COPY, LOSE, TITLE};
use crate::editor::panels::FakeDialogs;

/// The demo show with a setting of a surface that this lumap does not know, open and edited.
fn opened(dir: &std::path::Path) -> (Harness<'static, LumapApp>, PathBuf, String) {
    let path = dir.join("newer.lumap.toml");
    let mut doc: toml::Table = toml::from_str(&demo_project().to_toml().unwrap()).unwrap();
    doc.get_mut("surfaces")
        .and_then(|s| s.get_mut(0))
        .and_then(toml::Value::as_table_mut)
        .unwrap()
        .insert("glow_ring".into(), toml::Value::Float(0.4));
    let text = toml::to_string(&doc).unwrap();
    std::fs::write(&path, &text).unwrap();
    let mut h = harness(Editor::open(&path).unwrap());
    h.state_mut().editor.edit(|p| p.name = "Friday".into());
    settle(&mut h);
    (h, path, text)
}

#[test]
fn saving_a_newer_show_asks_and_cancel_changes_nothing() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let (mut h, path, text) = opened(dir.path());
    h.state_mut().save();
    settle(&mut h);
    assert!(h.query_by_label(TITLE).is_some());
    click(&mut h, "Cancel");
    settle(&mut h);
    assert!(h.query_by_label(TITLE).is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    assert!(h.state().editor.dirty);
    // Agreed to, it is saved without the part.
    h.state_mut().save();
    settle(&mut h);
    click(&mut h, LOSE);
    settle(&mut h);
    assert!(!h.state().editor.dirty);
    assert!(!std::fs::read_to_string(&path)
        .unwrap()
        .contains("glow_ring"));
}

#[test]
fn a_copy_of_a_newer_show_leaves_the_first_file_whole() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let (mut h, path, text) = opened(dir.path());
    let copy = dir.path().join("newer copy.lumap.toml");
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        save: Some(copy.clone()),
        ..FakeDialogs::default()
    });
    h.state_mut().save();
    settle(&mut h);
    click(&mut h, COPY);
    settle(&mut h);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    assert_eq!(h.state().editor.path.as_ref(), Some(&copy));
    assert!(!h.state().editor.dirty && copy.is_file());
}

#[test]
fn during_a_show_nothing_asks_and_a_copy_is_made_beside_it() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let (mut h, path, text) = opened(dir.path());
    h.state_mut().settings.recent = vec![path.clone()];
    h.state_mut().editor.enter_show_mode();
    h.state_mut().save();
    settle(&mut h);
    assert!(h.query_by_label(TITLE).is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    let now = h.state().editor.path.clone().unwrap();
    assert!(now != path && now.starts_with(dir.path()), "{now:?}");
}

#[test]
fn the_question_about_a_newer_show_holds_the_keys_and_escape_cancels_it() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let (mut h, path, text) = opened(dir.path());
    h.state_mut().save();
    settle(&mut h);
    super::sheet_keys_tests::holds_the_keys_and_closes_on_escape(&mut h, TITLE);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    assert!(h.state().editor.dirty, "Escape saved nothing");
}
