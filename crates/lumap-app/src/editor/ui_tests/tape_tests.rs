//! Keeping a scan's photos through the real UI: the choice beside *Scan carefully* is off until
//! made and says what it means, the photos kept are listed with a button that reads the scan
//! again and one that deletes them once it has asked, and both are greyed with their reason when
//! they cannot work.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::confirm_delete;
use crate::editor::panels::scan::tape_ui::{Ask, DELETE, KEEP, PRIVATE, READ};
use egui_kittest::kittest::NodeT;
use lumap_session::scan::session::REREAD_IN_SHOW;
use lumap_session::scan::tape::{CUT_OFF, FOLDER};
use lumap_vision::graycode::{GrayCode, PatternFrame};
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

/// The projector and the camera of the drawn scan: each projector pixel is two of the camera's.
const PROJECTOR: (u32, u32) = (64, 36);

/// The word for `pattern` in the list of photos.
fn word(pattern: PatternFrame) -> String {
    match pattern {
        PatternFrame::White => "white".into(),
        PatternFrame::Black => "black".into(),
        PatternFrame::Bit {
            axis,
            bit,
            inverted,
        } => {
            let axis = format!("{axis:?}").to_lowercase();
            format!("{axis}{bit}{}", if inverted { "-inverted" } else { "" })
        }
    }
}

/// Puts a scan of `left` in `dir`'s show with every photo of it kept: a flat wall that fills the
/// camera's picture.
fn plant(dir: &Path) -> PathBuf {
    let scan = dir.join("gala.scan").join("left");
    let tape = scan.join(FOLDER);
    std::fs::create_dir_all(&tape).unwrap();
    std::fs::write(scan.join("scan.toml"), "a scan of an older lumap").unwrap();
    let (w, h) = PROJECTOR;
    let mut list = format!(
        "version = 1\nlumap = \"1.0.0\"\nprojector = \"left\"\nprojector_size = [{w}, {h}]\n\
         camera = \"cam\"\n"
    );
    let code = GrayCode::new(w, h);
    let mut read = Vec::new();
    for (i, pattern) in code.frames().iter().enumerate() {
        let lit = code.render(pattern);
        let photo = image::RgbImage::from_fn(w * 2, h * 2, |x, y| {
            image::Rgb([20 + lit.get(x / 2, y / 2) / 2; 3])
        });
        let file = format!("{:03}.png", i + 1);
        photo.save(tape.join(&file)).unwrap();
        write!(
            list,
            "\n[[photo]]\nfile = \"{file}\"\npattern = \"{}\"\nround = 1\nlight = 255\n\
             shown_ms = 400\nframes = 3\nmoved = [0.0, 0.0]\n",
            word(*pattern)
        )
        .unwrap();
        read.push(file);
    }
    write!(
        list,
        "\n[end]\nphotos = {}\ntaken = 1700000000\ncareful = false\nmerged = false\nread = {read:?}\n",
        read.len()
    )
    .unwrap();
    std::fs::write(tape.join("tape.toml"), list).unwrap();
    scan
}

/// `dir`'s show, whose `left` names the planted scan, open on the Rig.
fn on_rig(dir: &Path) -> Harness<'static, LumapApp> {
    let mut project = demo_project();
    let left = &mut project.outputs[0];
    (left.width, left.height) = PROJECTOR;
    left.scan = Some("gala.scan/left".into());
    let show = dir.join("gala.lumap.toml");
    project.save(&show).unwrap();
    let mut h = harness(Editor::open(&show).unwrap());
    workspace(&mut h, "Rig");
    h
}

/// Steps until `label` shows: what is kept is looked up on a thread.
fn wait_for(h: &mut Harness<'static, LumapApp>, label: &str) {
    for _ in 0..400 {
        if h.query_by_label(label).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    panic!("{label:?} never showed");
}

#[test]
fn keeping_photos_is_off_until_chosen_and_says_what_it_means() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Rig");
    assert!(!h.state().panels.tapes.keep, "off until chosen");
    assert!(h.query_by_label(PRIVATE).is_none());
    click(&mut h, KEEP);
    assert!(h.state().panels.tapes.keep);
    assert!(h.query_by_label(PRIVATE).is_some());
    // Nothing is kept yet, so there is nothing to read or delete.
    assert!(h.query_by_label_contains(READ).is_none());
    assert!(h.query_by_label_contains(DELETE).is_none());
    click(&mut h, KEEP);
    assert!(!h.state().panels.tapes.keep);
}

#[test]
fn kept_photos_are_read_again_with_nothing_on_the_wall() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    plant(dir.path());
    let mut h = on_rig(dir.path());
    let read = format!("{READ}: left");
    wait_for(&mut h, &read);
    click(&mut h, &read);
    assert!(h.state().panels.scan_sheet);
    assert!(h.state().scan_session().unwrap().rereading());
    for _ in 0..2000 {
        if h.state().scan_session().unwrap().finished() {
            break;
        }
        assert!(h.state().editor.scan_pattern.is_none());
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.run_steps(1);
    }
    let session = h.state().scan_session().unwrap();
    assert_eq!(
        session.phase(),
        &crate::editor::scan::Phase::Done,
        "{:?}",
        session.problems()
    );
    assert!(h.state().editor.reveal.is_none(), "it lit the wall");
}

#[test]
fn the_photos_are_deleted_only_after_a_question_and_the_scan_stays() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let scan = plant(dir.path());
    let mut h = on_rig(dir.path());
    let delete = format!("{DELETE}: left");
    wait_for(&mut h, &delete);
    click(&mut h, &delete);
    let question = "Delete the photos of left?";
    assert!(h.query_by_label(question).is_some());
    click(&mut h, confirm_delete::CANCEL);
    assert!(h.query_by_label(question).is_none());
    assert!(scan.join(FOLDER).join("tape.toml").is_file(), "kept");

    click(&mut h, &delete);
    click(&mut h, confirm_delete::DELETE);
    assert!(h.query_by_label(question).is_none());
    assert!(!scan.join(FOLDER).exists());
    assert!(scan.join("scan.toml").is_file());
    let status = &h.state().editor.status;
    assert!(status.contains("Its scan stays"), "{status}");
    assert!(h.query_by_label(&delete).is_none());
}

#[test]
fn photos_that_stop_part_way_say_so_and_can_only_be_deleted() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let list = plant(dir.path()).join(FOLDER).join("tape.toml");
    let whole = std::fs::read_to_string(&list).unwrap();
    std::fs::write(&list, &whole[..whole.find("[end]").unwrap()]).unwrap();
    let mut h = on_rig(dir.path());
    wait_for(&mut h, CUT_OFF);
    let read = format!("{READ}: left");
    assert!(h.get_by_label(&read).accesskit_node().is_disabled());
    let delete = format!("{DELETE}: left");
    assert!(!h.get_by_label(&delete).accesskit_node().is_disabled());
}

#[test]
fn in_a_live_show_the_photos_are_neither_read_nor_deleted() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let scan = plant(dir.path());
    let mut h = on_rig(dir.path());
    h.state_mut().editor.show_mode = true;
    let read = (Ask::Read("left".into()), REREAD_IN_SHOW);
    let delete = (Ask::Delete("left".into()), "not deleted during a show");
    for (ask, why) in [read, delete] {
        let actions = crate::editor::panels::Actions {
            tape: Some(ask),
            ..Default::default()
        };
        h.state_mut().panels.error = None;
        h.state_mut().run_scan_action(&actions, Instant::now());
        let said = h.state().panels.error.clone().unwrap();
        assert!(said.contains(why), "{said}");
        assert!(h.state().scan_session().is_none());
    }
    assert!(scan.join(FOLDER).join("tape.toml").is_file());
}
