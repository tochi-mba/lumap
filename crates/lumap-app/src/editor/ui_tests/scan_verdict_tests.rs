//! A finished scan says on top of its results whether it is good enough, in a word and a
//! sentence, and the bright button follows the word.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::scan::verdict_ui::ANYWAY;
use crate::editor::scan::verdict::Checked;
use crate::editor::scan::{beam_wall, RepeatReason, ScanData};
use lumap_core::project::Placement;
use lumap_vision::find::{Suggestion, SuggestionKind};

const DESIGN: &str = "See them in Design";
const AGAIN: &str = "Scan again";

/// A scan of `left` that read the share `upto` of the wall it lights.
fn wall(dir: &std::path::Path, upto: f64) -> ScanData {
    let mut scan = beam_wall(dir.join("scan-left"), 0, None);
    scan.stats.mean_contrast = 120.0;
    scan.found.clear();
    let (width, last) = (scan.corr.cam_w as usize, 40.0 + 640.0 * upto);
    for (i, p) in scan.corr.proj.iter_mut().enumerate() {
        if (i % width) as f64 >= last {
            *p = [f32::NAN; 2];
        }
    }
    scan
}

/// The results of `scan`, whose last white and black differed from the first for `closing`.
fn finished(scan: ScanData, closing: Option<RepeatReason>) -> Harness<'static, LumapApp> {
    let mut show = demo_project();
    show.surfaces.clear();
    let mut h = harness(Editor::new(show, None));
    h.state_mut().editor.edit(|p| {
        p.outputs[0].placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    });
    let actions = crate::editor::panels::Actions {
        scan: Some((crate::editor::scan::Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut()
        .run_scan_action(&actions, std::time::Instant::now());
    h.run_steps(2);
    let folder = scan.folder.to_string_lossy().into_owned();
    let app = h.state_mut();
    app.editor.edit(|p| p.outputs[0].scan = Some(folder));
    app.editor.scans.put(scan);
    let session = app.scan.as_mut().unwrap();
    session.check_for_test(Checked {
        projector: "left".into(),
        closing,
        suspects: Vec::new(),
        unchecked: false,
        placed: Some((0.5, 1.0)),
    });
    session.set_done_for_test();
    settle(&mut h);
    h
}

/// Whether the button `label` is filled with the accent.
fn bright(h: &mut Harness<'static, LumapApp>, label: &str) -> bool {
    fn filled(shape: &egui::Shape, at: egui::Pos2) -> bool {
        match shape {
            egui::Shape::Vec(all) => all.iter().any(|s| filled(s, at)),
            egui::Shape::Rect(r) => r.fill == crate::theme::SIGNAL && r.rect.contains(at),
            _ => false,
        }
    }
    h.get_by_label(label).scroll_to_me();
    h.run_steps(26);
    let at = h.get_by_label(label).rect().center();
    h.output().shapes.iter().any(|s| filled(&s.shape, at))
}

#[test]
fn a_good_scan_says_so_and_goes_on_to_design() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = finished(wall(dir.path(), 1.0), None);
    assert!(h
        .query_by_label("Good. lumap read 100% of the lit wall.")
        .is_some());
    assert!(h.query_by_label(AGAIN).is_none());
    assert!(bright(&mut h, DESIGN));

    // The numbers behind it are in the fold.
    click(&mut h, "Scan details");
    h.run_steps(20);
    for number in [
        "Lit wall read: 100%",
        "Projector's light: 120 of 255 levels",
        "Placed to within 0.5 px across and 1.0 px down",
    ] {
        assert!(h.query_by_label(number).is_some(), "{number}");
    }
}

#[test]
fn a_usable_scan_names_what_is_weak_and_offers_both_ways_on() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = finished(wall(dir.path(), 0.7), None);
    assert!(h
        .query_by_label_contains("Usable. lumap read 70% of the lit wall")
        .is_some());
    assert!(h.query_by_label(DESIGN).is_some());
    assert!(!bright(&mut h, AGAIN));
}

#[test]
fn a_scan_that_read_little_asks_to_be_done_again_or_used_anyway() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = finished(wall(dir.path(), 0.3), None);
    assert!(h
        .query_by_label_contains("Scan again. Only 30% of the lit wall was read.")
        .is_some());
    assert!(bright(&mut h, AGAIN));
    assert!(!bright(&mut h, ANYWAY));
    assert!(h.query_by_label(DESIGN).is_none());

    click(&mut h, ANYWAY);
    assert!(!h.state().panels.scan_sheet);
    assert_eq!(
        h.state().panels.workspace,
        crate::editor::panels::shell::Workspace::Design
    );
}

#[test]
fn a_camera_that_moved_is_said_and_one_press_scans_again() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = finished(wall(dir.path(), 1.0), Some(RepeatReason::CameraMoved));
    assert!(h
        .query_by_label("Scan again. The camera moved during the scan. Stand it on something firm.")
        .is_some());
    assert!(bright(&mut h, AGAIN));
    click(&mut h, AGAIN);
    let session = h.state().scan.as_ref().unwrap();
    assert!(session.checked("left").is_none(), "a new scan runs");
}

#[test]
fn one_button_is_bright_whatever_the_verdict_with_a_surface_on_offer() {
    let _settings = settings_guard();
    for (upto, word) in [(1.0, "Good. "), (0.7, "Usable. "), (0.3, "Scan again. ")] {
        let dir = tempfile::tempdir().unwrap();
        let mut scan = wall(dir.path(), upto);
        let corners = [(60.0, 60.0), (160.0, 60.0), (160.0, 260.0), (60.0, 260.0)];
        scan.found = vec![Suggestion {
            kind: SuggestionKind::Quad,
            points: corners.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
            score: 0.9,
            label: "Door".into(),
        }];
        scan.stretch = vec![Some(1.0)];
        let mut h = finished(scan, None);
        assert!(h.query_by_label_contains(word).is_some(), "{word}");
        assert!(h.query_by_label("Use this one").is_some(), "{word}");
        // The last three are the ones that advice on another look can offer.
        let main: Vec<&str> = [
            "Use this one",
            DESIGN,
            AGAIN,
            ANYWAY,
            "Take that look",
            "Scan once more",
            "Set the corners by hand",
        ]
        .into_iter()
        .filter(|label| h.query_by_label(label).is_some())
        .collect();
        let lit: Vec<&str> = main.into_iter().filter(|l| bright(&mut h, l)).collect();
        assert_eq!(lit.len(), 1, "{word}{lit:?}");
    }
}
