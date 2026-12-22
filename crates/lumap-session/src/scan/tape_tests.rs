//! What is kept of a scan is told, refused and deleted in words, and no copy of a scan takes its
//! photos along.

#![allow(clippy::unwrap_used)]

use super::super::tape_writer::{Disk, Writer};
use super::*;
use crate::state::Editor;
use lumap_core::project::demo_project;
use std::sync::Arc;

/// A scan folder at `scan` with a white and a black photo kept.
fn plant(scan: &Path) {
    std::fs::create_dir_all(scan).unwrap();
    std::fs::write(scan.join("scan.toml"), "a scan").unwrap();
    let head = Head::new("left", (64, 36), "cam");
    let root = scan.parent().unwrap().to_path_buf();
    let mut writer = Writer::start(scan.to_path_buf(), root, head, Disk::default());
    let pixels = Arc::new(Rgba::from_fn(8, 4, |x, y| [x as u8, y as u8, 3, 255]));
    let mut read = Vec::new();
    for pattern in [PatternFrame::White, PatternFrame::Black] {
        let photo = Photo {
            file: String::new(),
            pattern: word(pattern),
            round: 1,
            light: 255,
            shown_ms: 400,
            frames: 3,
            moved: [0.25, 0.0],
            after: false,
            auto: vec!["gain".into()],
            settings: BTreeMap::from([("focus".into(), 30), ("gain".into(), 2)]),
        };
        read.push(writer.photo(&pixels, photo));
    }
    let end = End {
        photos: 0,
        taken: 1_700_000_000,
        careful: false,
        merged: false,
        read,
    };
    assert!(writer.finish(end));
}

fn list(scan: &Path) -> PathBuf {
    list_in(&scan.join(FOLDER))
}

#[test]
fn what_is_kept_reads_back_as_it_was_written() {
    let dir = tempfile::tempdir().unwrap();
    let scan = dir.path().join("left");
    plant(&scan);
    let tape = Tape::open(&scan).unwrap();
    assert_eq!(tape.photos.len(), 2);
    assert_eq!(tape.photos[1].pattern, "black");
    let [across, down] = tape.photos[1].moved;
    assert!((across - 0.25).abs() < 1e-6 && down.abs() < 1e-6);
    assert_eq!(tape.photos[1].settings["focus"], 30);
    assert_eq!(tape.photos[1].auto, ["gain"]);
    assert_eq!(tape.end.read, ["001.png", "002.png"]);
    let kept = kept_in(&scan).unwrap();
    assert_eq!((kept.photos, kept.trouble.clone()), (2, None));
    assert!(kept.size().starts_with("2 photos, "), "{}", kept.size());
}

#[test]
fn photos_that_cannot_be_read_say_why() {
    let dir = tempfile::tempdir().unwrap();
    let scan = dir.path().join("left");
    let why = |scan: &Path| kept_in(scan).and_then(|k| k.trouble);
    assert_eq!(kept_in(&scan), None);
    assert_eq!(Tape::open(&scan).unwrap_err(), NONE);
    plant(&scan);
    let whole = std::fs::read_to_string(list(&scan)).unwrap();

    // Cut off between two photos, and in the middle of one.
    let end = whole.find(END).unwrap();
    for at in [end, end - 20] {
        std::fs::write(list(&scan), &whole[..at]).unwrap();
        assert_eq!(why(&scan).as_deref(), Some(CUT_OFF));
    }
    std::fs::write(list(&scan), whole.replace("version = 1", "version = 9")).unwrap();
    assert_eq!(why(&scan).as_deref(), Some(NEWER));
    // A name that leads elsewhere is no photo.
    std::fs::write(list(&scan), whole.replace("001.png", "../001.png")).unwrap();
    assert_eq!(why(&scan).as_deref(), Some(DAMAGED));
    std::fs::write(list(&scan), &whole).unwrap();
    assert_eq!(why(&scan), None);
    std::fs::remove_file(scan.join(FOLDER).join("002.png")).unwrap();
    assert_eq!(why(&scan).as_deref(), Some(DAMAGED));
    std::fs::remove_file(list(&scan)).unwrap();
    assert_eq!(why(&scan).as_deref(), Some(CUT_OFF));
}

#[test]
fn no_copy_of_a_scan_carries_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    let scan = dir.path().join("gala.scan").join("left");
    plant(&scan);
    let out = dir.path().join("room").join("left");
    assert!(crate::mappings::copy_scan_dir(&scan, &out).unwrap());
    assert!(out.join("scan.toml").is_file());
    assert!(!out.join(FOLDER).exists());
    assert!(scan.join(FOLDER).is_dir());
}

#[test]
fn an_exported_room_has_no_photos_nor_a_show_it_is_put_in() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("gala.lumap.toml");
    plant(&dir.path().join("gala.scan").join("left"));
    let mut project = demo_project();
    project.outputs[0].scan = Some("gala.scan/left".into());
    let room = dir.path().join("out").join("room.lumap-map.toml");
    std::fs::create_dir_all(room.parent().unwrap()).unwrap();
    crate::mappings::export_to(&project, Some(&show), &room, "Room", "", true).unwrap();
    let mut found = 0;
    let mut dirs = vec![room.parent().unwrap().to_path_buf()];
    while let Some(dir) = dirs.pop() {
        found += usize::from(dir.join("scan.toml").is_file());
        assert_ne!(name_of(&dir), FOLDER);
        dirs.extend(folders_in(&dir));
    }
    assert_eq!(found, 1, "the scan itself is exported");
}

#[test]
fn the_first_save_moves_the_photos_and_save_as_leaves_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut e = Editor::new(demo_project(), None);
    let waiting = e.scan_root().join("left");
    plant(&waiting);
    let full = waiting.to_string_lossy().into_owned();
    e.edit(|p| p.outputs[0].scan = Some(full));
    let show = dir.path().join("gala.lumap.toml");
    e.save_as(&show).unwrap();
    let home = dir.path().join("gala.scan").join("left");
    assert!(Tape::open(&home).is_ok());
    assert!(!waiting.join(FOLDER).exists(), "a second copy was left");
    assert!(!e.status.contains(STAY), "{}", e.status);

    e.save_as(&dir.path().join("tour").join("night.lumap.toml"))
        .unwrap();
    let copy = dir.path().join("tour").join("night.scan").join("left");
    assert!(copy.join("scan.toml").is_file());
    assert!(!copy.join(FOLDER).exists());
    assert!(Tape::open(&home).is_ok());
    assert!(e.status.contains(STAY), "{}", e.status);
    // Saving again has nothing more to say about them.
    e.save().unwrap();
    assert!(!e.status.contains(STAY), "{}", e.status);
}

#[test]
fn deleting_takes_every_photo_of_the_projector_and_no_scan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("gala.scan");
    let removed = root.join(unused::REMOVED).join("1700000000-left");
    let mine = [
        root.join("left"),
        root.join("left.take-2"),
        removed.join("left.take-1"),
    ];
    let other = root.join("left-2");
    for scan in mine.iter().chain([&other]) {
        plant(scan);
    }
    assert!(delete(&root, Some(&mine[1]), "left").unwrap() > 0);
    for scan in &mine {
        assert!(!scan.join(FOLDER).exists(), "{}", scan.display());
        assert!(scan.join("scan.toml").is_file());
    }
    assert!(
        Tape::open(&other).is_ok(),
        "another projector's photos went"
    );
    assert_eq!(delete(&root, Some(&mine[1]), "left"), Ok(0));
}

#[test]
fn the_shelf_learns_what_is_kept_and_forgets_it_when_told() {
    let dir = tempfile::tempdir().unwrap();
    let scan = dir.path().join("gala.scan").join("left");
    plant(&scan);
    let mut project = demo_project();
    project.outputs[0].scan = Some("gala.scan/left".into());
    let at = scan_of(&project, dir.path(), "left").unwrap();
    let mut shelf = Shelf::default();
    assert!(shelf.look(&project, dir.path()));
    assert!(crate::camera::fakes::eventually(
        || !shelf.look(&project, dir.path())
    ));
    assert_eq!(shelf.of(&at).unwrap().photos, 2);
    shelf.forget();
    assert_eq!(shelf.of(&at), None);
}
