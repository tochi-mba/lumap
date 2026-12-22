//! *Pack to send...* through the real Menu: it says what goes and what is missing before
//! anything is written, packs into a new folder in the one chosen, never over one that is
//! there, and leaves the open show alone.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::dialogs::pack::{CUT_SHORT, MENU_ITEM, PACK, SHOW, WITH_SCAN};
use std::path::Path;

/// A saved show in `dir`/home that plays a picture from `dir`/elsewhere, names a film that is
/// not there and has a scan.
fn open_show(dir: &Path) -> Harness<'static, LumapApp> {
    let (home, elsewhere) = (dir.join("home"), dir.join("elsewhere"));
    let scan = home.join("gala.scan").join("left");
    std::fs::create_dir_all(&scan).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(scan.join("scan.toml"), "a scan").unwrap();
    let photo = elsewhere.join("logo.png");
    image::RgbaImage::new(4, 4).save(&photo).unwrap();
    let mut project = demo_project();
    project.name = "Bedroom show".into();
    project.outputs[0].scan = Some("gala.scan/left".into());
    let media = |id: &str, kind| lumap_core::project::Source {
        id: id.into(),
        kind,
    };
    project.sources.push(media(
        "logo",
        SourceKind::Image {
            path: photo.to_string_lossy().into_owned(),
        },
    ));
    project.sources.push(media(
        "holiday",
        SourceKind::Video {
            path: "holiday.mp4".into(),
            playback: lumap_core::project::Playback::default(),
        },
    ));
    let show = home.join("gala.lumap.toml");
    project.save(&show).unwrap();
    harness(Editor::open(&show).unwrap())
}

/// Runs frames until `label` begins something on the screen: files are looked at and copied on
/// a thread.
fn wait_for(h: &mut Harness<'static, LumapApp>, label: &str) {
    for _ in 0..500 {
        h.step();
        if h.query_by_label_contains(label).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{label} never came");
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn the_menu_packs_the_show_after_saying_what_goes() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    // Something of the same name is there already: it stays as it is.
    std::fs::create_dir_all(out.join("gala pack")).unwrap();
    std::fs::write(out.join("gala pack").join("mine.txt"), "mine").unwrap();
    let mut h = open_show(dir.path());
    let before = h.state().editor.project.clone();

    menu(&mut h, "Menu", MENU_ITEM);
    wait_for(&mut h, "Bedroom show: 2 files, ");
    assert!(h
        .query_by_label_contains("holiday.mp4 (not found)")
        .is_some());
    assert_eq!(names(&out), ["gala pack"], "nothing is written yet");

    // Closing the file box without a choice packs nothing and keeps the window.
    fake(&mut h, |d| d.folder = None);
    click(&mut h, PACK);
    assert!(h.query_by_label(PACK).is_some());
    assert_eq!(names(&out), ["gala pack"]);

    fake(&mut h, |d| d.folder = Some(out.clone()));
    click(&mut h, PACK);
    wait_for(&mut h, "Packed to ");
    assert!(h.query_by_label(SHOW).is_some());
    assert_eq!(names(&out), ["gala pack", "gala pack (2)"]);
    assert_eq!(names(&out.join("gala pack")), ["mine.txt"]);
    let pack = out.join("gala pack (2)");
    assert_eq!(names(&pack), ["gala.lumap.toml", "media"], "no scan");
    assert_eq!(names(&pack.join("media")), ["logo.png"]);
    let app = h.state();
    assert_eq!(app.editor.project, before, "the open show is as it was");
    assert_eq!(
        app.editor.path.as_deref(),
        Some(dir.path().join("home/gala.lumap.toml").as_path())
    );
    assert!(!app.editor.dirty);
    click(&mut h, "Close");
    assert!(h.state().panels.pack.is_none());

    // The pack opens from another place with the first picture's folder gone.
    std::fs::remove_dir_all(dir.path().join("elsewhere")).unwrap();
    let moved = dir.path().join("other computer");
    std::fs::rename(&pack, &moved).unwrap();
    let sent = Editor::open(&moved.join("gala.lumap.toml")).unwrap();
    let logo = sent.project.source("logo").unwrap().kind.path().unwrap();
    assert!(lumap_sources::resolve(logo, &sent.base_dir()).is_file());
}

#[test]
fn the_scan_goes_when_its_tick_is_on_and_a_show_going_live_closes_the_window() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let mut h = open_show(dir.path());
    menu(&mut h, "Menu", MENU_ITEM);
    wait_for(&mut h, "Bedroom show: 2 files, ");
    click(&mut h, &format!("{WITH_SCAN} (1 KB)"));
    assert!(h
        .query_by_label_contains("Bedroom show: 3 files, ")
        .is_some());
    fake(&mut h, |d| d.folder = Some(out.clone()));
    click(&mut h, PACK);
    wait_for(&mut h, "Packed to ");
    let scan = out.join("gala pack/gala.scan/left/scan.toml");
    assert_eq!(std::fs::read_to_string(scan).unwrap(), "a scan");
    click(&mut h, "Close");

    menu(&mut h, "Menu", MENU_ITEM);
    wait_for(&mut h, "Bedroom show: 2 files, ");
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h.state().panels.pack.is_none());
    assert_ne!(
        h.state().editor.status,
        CUT_SHORT,
        "nothing was being packed"
    );
    assert_eq!(names(&out), ["gala pack"]);
}
