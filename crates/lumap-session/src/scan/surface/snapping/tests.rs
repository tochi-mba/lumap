#![allow(clippy::unwrap_used)]
use super::*;
use crate::state::Editor;
use lumap_core::project::demo_project;
use lumap_core::warp::Quad;
use lumap_vision::Gray;

const FACE: [u32; 4] = [40, 22, 120, 67];

/// The demo with a pale rectangle on its first projector's wall and `wall-left` drawn round
/// it, `inside` camera pixels too small on every side.
fn drawn(inside: u32) -> Editor {
    let mut editor = Editor::new(demo_project(), None);
    let output = editor.project.surface("wall-left").unwrap().output.clone();
    let mut scan = crate::scan::leaning_scan(&output);
    let [x0, y0, x1, y1] = FACE;
    scan.white = Gray::from_fn(scan.white.width, scan.white.height, |x, y| {
        if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
            230
        } else {
            20
        }
    });
    let at = |x: u32, y: u32| {
        let p = scan.corr.get(x, y).unwrap();
        Vec2::new(
            p.x / f64::from(scan.map.proj_w),
            p.y / f64::from(scan.map.proj_h),
        )
    };
    let i = inside;
    let corners = [
        at(x0 + i, y0 + i),
        at(x1 - i, y0 + i),
        at(x1 - i, y1 - i),
        at(x0 + i, y1 - i),
    ];
    let surface = editor.project.surface_mut("wall-left").unwrap();
    surface.warp = WarpKind::Quad(Quad { corners });
    surface.locked = false;
    editor.scans.put(scan);
    editor
}

fn warp(editor: &Editor) -> WarpKind {
    editor.project.surface("wall-left").unwrap().warp.clone()
}

#[test]
fn one_press_moves_the_sides_says_so_and_one_undo_takes_it_back() {
    let mut editor = drawn(3);
    let (before, steps) = (warp(&editor), editor.history.undo_len());
    let snap = editor.snap_surface_to_edges("wall-left", None).unwrap();
    assert_eq!(snap.moved(), 4, "{snap:?}");
    assert_eq!(
        editor.status,
        "wall-left: Moved all 4 sides. Undo puts it back."
    );
    assert_ne!(warp(&editor), before);
    assert_eq!(editor.history.undo_len(), steps + 1);

    // A second press is good news, moves nothing and makes no undo step.
    let there = warp(&editor);
    editor.snap_surface_to_edges("wall-left", None).unwrap();
    assert_eq!(editor.status, "wall-left: Already on the edges.");
    assert_eq!(warp(&editor), there);
    assert_eq!(editor.history.undo_len(), steps + 1);

    assert!(editor.undo());
    assert_eq!(warp(&editor), before);
}

#[test]
fn a_press_is_foreseen_without_a_change_and_told_until_the_next_one() {
    let mut editor = drawn(3);
    let (before, steps) = (warp(&editor), editor.history.undo_len());
    let ahead = editor.foresee_snap("wall-left", None).unwrap();
    assert_eq!(ahead.ahead(), "all 4 sides will move");
    // Drawn 3 camera pixels too small: about 8 projector pixels on every side.
    assert!(
        ahead.by.iter().all(|d| (2.0..12.0).contains(d)),
        "{ahead:?}"
    );
    assert_eq!(warp(&editor), before);
    assert_eq!(editor.history.undo_len(), steps);
    assert_eq!(editor.snapped_words("wall-left"), None);

    let done = editor.snap_surface_to_edges("wall-left", None).unwrap();
    assert_eq!(done, ahead, "what was foreseen is what happens");
    let words = "Moved all 4 sides. Undo puts it back.";
    assert_eq!(editor.snapped_words("wall-left"), Some(words));
    assert_eq!(editor.snapped_words("another"), None);
    assert!(editor.undo());
    assert_eq!(editor.snapped_words("wall-left"), None);
}

#[test]
fn the_forecast_names_the_sides_how_far_they_go_and_why_others_stay() {
    let (moved, right) = (SideSnap::Moved, SideSnap::Right);
    let none = SideSnap::Left(Kept::NoEdge);
    let two = SideSnap::Left(Kept::TwoEdges);
    let says = |sides| {
        let snap = EdgeSnap {
            corners: [[0.0; 2]; 4],
            sides,
            by: [4.0, 7.25, 0.0, 1.5],
            names: ["top", "right side", "bottom", "left side"],
        };
        (snap.ahead(), snap.forecast())
    };
    let said = |ahead: &str, forecast: &str| (ahead.to_string(), forecast.to_string());
    assert_eq!(
        says([moved, two, right, moved]),
        said(
            "2 sides will move",
            "Moves the top by 4.0 px and the left side by 1.5 px. 1 side is on its edge \
             already. The right side stays: two edges there are as likely."
        )
    );
    assert_eq!(
        says([right, none, none, right]),
        said(
            "no side will move",
            "2 sides are on their edges already. The right side and the bottom stay: no clear \
             edge there."
        )
    );
    assert_eq!(
        says([none; 4]),
        said(
            "nothing to snap to",
            "All 4 sides stay: no clear edge there."
        )
    );
    assert_eq!(
        says([right; 4]),
        said("already on the edges", "Already on the edges.")
    );
}

#[test]
fn what_cannot_be_snapped_says_why_and_stays() {
    let mut editor = drawn(3);
    let before = warp(&editor);
    let why = |e: &mut Editor| e.snap_surface_to_edges("wall-left", None).unwrap_err();
    editor.show_mode = true;
    assert!(why(&mut editor).contains("Leave show mode"));
    editor.show_mode = false;
    editor.project.surface_mut("wall-left").unwrap().locked = true;
    assert!(why(&mut editor).contains("locked"));
    editor.project.surface_mut("wall-left").unwrap().locked = false;
    // A plain grey wall.
    let output = editor.project.surface("wall-left").unwrap().output.clone();
    editor.scans.put(crate::scan::leaning_scan(&output));
    assert_eq!(
        why(&mut editor),
        "wall-left: Nothing moved. Left all 4 sides: no clear edge there."
    );
    assert_eq!(warp(&editor), before);
}

#[test]
fn the_words_name_the_sides_and_the_reasons() {
    let none = SideSnap::Left(Kept::NoEdge);
    let two = SideSnap::Left(Kept::TwoEdges);
    let (moved, right) = (SideSnap::Moved, SideSnap::Right);
    let square = [(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)].map(|(x, y)| Vec2::new(x, y));
    let says = |sides| {
        EdgeSnap {
            corners: [[0.0; 2]; 4],
            sides,
            by: [0.0; 4],
            names: names(&square),
        }
        .words()
    };
    assert_eq!(
        says([none, moved, moved, moved]),
        "Moved 3 sides. Left the top: no clear edge there. Undo puts it back."
    );
    assert_eq!(
        says([none, moved, two, none]),
        "Moved 1 side. Left the top and the left side: no clear edge there. Left the bottom: two \
         edges there are as likely. Undo puts it back."
    );
    assert_eq!(says([right; 4]), "Already on the edges.");
    assert_eq!(
        says([right, right, right, none]),
        "Nothing moved: 3 sides are already on their edges. Left the left side: no clear edge there."
    );
    // Drawn from another corner, or mirrored, a side is still called by where it is.
    let mut turned = square;
    turned.rotate_left(1);
    assert_eq!(names(&turned), ["right side", "bottom", "left side", "top"]);
    let mut mirrored = square;
    mirrored.reverse();
    assert_eq!(
        names(&mirrored),
        ["bottom", "right side", "top", "left side"]
    );
}
