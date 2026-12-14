//! Property tests of what the `lumap` binary reads from outside: the `--size` argument, the
//! settings file and setlist files. None may panic on any text, and what is written reads back.

#![allow(clippy::unwrap_used)]

use super::setlist::{load_setlist, save_setlist};
use crate::cli::parse_size;
use crate::settings::Settings;
use lumap_core::playlist::{Playlist, PlaylistEntry};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn a_size_never_panics_and_is_never_zero(text in "\\PC{0,40}") {
        if let Ok((w, h)) = parse_size(&text) {
            prop_assert!(w > 0 && h > 0);
        }
    }

    #[test]
    fn a_size_reads_back_whatever_its_spelling(
        w in 1u32..100_000,
        h in 1u32..100_000,
        big_x in any::<bool>(),
        spaced in any::<bool>(),
    ) {
        let x = if big_x { "X" } else { "x" };
        let text = if spaced { format!(" {w} {x} {h} ") } else { format!("{w}{x}{h}") };
        prop_assert_eq!(parse_size(&text), Ok((w, h)));
    }
}

proptest! {
    // These write files: fewer cases.
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn a_settings_file_of_any_text_never_panics(text in "\\PC{0,300}") {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, &text).unwrap();
        let _ = Settings::load_from(&path);
    }

    #[test]
    fn saved_settings_read_back_the_same(port in any::<u16>(), recent in prop::collection::vec("[a-z][a-z0-9_-]{0,12}", 0..5)) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let settings = Settings {
            osc_port: port,
            recent: recent.iter().map(|r| dir.path().join(format!("{r}.lumap.toml"))).collect(),
            ..Settings::default()
        };
        settings.save_to(&path).unwrap();
        prop_assert_eq!(Settings::load_from(&path).unwrap(), settings);
    }

    #[test]
    fn a_setlist_file_of_any_text_never_panics(text in "\\PC{0,300}") {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("any.lumap-setlist.toml");
        std::fs::write(&path, &text).unwrap();
        if let Ok(list) = load_setlist(&path) {
            prop_assert!(!list.name.trim().is_empty() || list.name == "any");
        }
    }

    #[test]
    fn a_saved_setlist_reads_back_its_name_and_shows(
        stem in "[a-z][a-z0-9_-]{0,15}",
        name in "[A-Za-z0-9 ]{0,20}",
        labels in prop::collection::vec("[A-Za-z ]{0,12}", 0..5),
    ) {
        let dir = tempfile::tempdir().unwrap();
        let playlist = Playlist {
            name: name.clone(),
            entries: labels
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    let mut entry = PlaylistEntry::new(format!("show-{i}.lumap.toml"));
                    entry.label.clone_from(label);
                    entry
                })
                .collect(),
            return_to_ambient: true,
        };
        let written = save_setlist(&playlist, &dir.path().join(&stem)).unwrap();
        let back = load_setlist(&written).unwrap();
        // A setlist without a name is called after its file.
        let expected = if name.trim().is_empty() { stem.clone() } else { name.clone() };
        prop_assert_eq!(back.name, expected);
        let back_labels: Vec<String> = back.entries.iter().map(|e| e.label.clone()).collect();
        prop_assert_eq!(back_labels, labels);
    }
}
