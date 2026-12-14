//! The last setlist is remembered: saved on the Show playlist card, it opens again from there
//! and from LIVE LOCK's Setlist section without a dialog.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::setlist::OPEN_LAST;
use egui_kittest::kittest::NodeT;
use lumap_core::playlist::{PlaylistEntry, PlaylistRunner};

#[test]
fn the_last_setlist_opens_again_from_the_show_playlist_and_live_lock() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.last_setlist = None;
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        setlist_save: Some(dir.path().join("friday")),
        ..FakeDialogs::default()
    });
    workspace(&mut h, "Perform");
    settle(&mut h);
    // Nothing saved or opened yet: greyed out.
    assert!(h.get_by_label(OPEN_LAST).accesskit_node().is_disabled());

    h.state_mut().panels.playlist.playlist.name = "Friday".into();
    for name in ["first.lumap.toml", "second.lumap.toml"] {
        let path = dir.path().join(name).display().to_string();
        h.state_mut()
            .panels
            .playlist
            .playlist
            .add_entry(PlaylistEntry::new(path));
    }
    settle(&mut h);
    click(&mut h, "Save setlist");
    let file = dir.path().join("friday.lumap-setlist.toml");
    assert!(file.is_file(), "{}", h.state().editor.status);
    assert_eq!(
        h.state().settings.last_setlist.as_deref(),
        Some(file.as_path())
    );
    assert_eq!(
        crate::settings::Settings::load().last_setlist,
        Some(file.clone()),
        "kept in the settings file"
    );
    let saved = h.state().panels.playlist.playlist.clone();

    // Cleared, it comes back from the card.
    h.state_mut().panels.playlist = PlaylistRunner::default();
    settle(&mut h);
    assert!(!h.get_by_label(OPEN_LAST).accesskit_node().is_disabled());
    click(&mut h, OPEN_LAST);
    assert_eq!(h.state().panels.playlist.playlist, saved);

    // And from LIVE LOCK.
    h.state_mut().panels.playlist = PlaylistRunner::default();
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    assert!(h.query_by_label("LIVE LOCK").is_some());
    click(&mut h, OPEN_LAST);
    assert_eq!(h.state().panels.playlist.playlist, saved);
}
