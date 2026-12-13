//! The alignment check through the real UI: the buttons that start it, the sheet that says why
//! nothing could be measured, and "Apply corrections" moving a surface as one undo step.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::scan::align::{Report, Surface};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::geom::Vec2;
use lumap_core::project::demo_project;
use lumap_vision::align::{self, Check, Measure, Reading, Sample, Shift, Why};

fn on_map() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h
}

/// A check of wall-left that found its top side 2 camera pixels outside the edge (4 projector
/// pixels to move down) and could not measure the other sides.
fn top_side_out(h: &Harness<'static, LumapApp>) -> Report {
    let editor = &h.state().editor;
    let s = editor.project.surface("wall-left").unwrap();
    let out = editor.project.output(&s.output).unwrap();
    let size = (out.width, out.height);
    let outline = align::outline_of(s, size).unwrap();
    let n = outline.sides.len();
    let sample = Sample {
        s: 0.5,
        edge: Vec2::new(50.0, 20.0),
        normal: Vec2::new(0.0, -1.0),
        offset: 2.0,
    };
    let mut checks = vec![Check {
        cam: vec![Vec2::new(10.0, 20.0), Vec2::new(90.0, 20.0)],
        result: Measure::Measured(Reading {
            samples: vec![sample; 6],
            ends: Some((2.0, 2.0)),
            median: 2.0,
            worst: 2.0,
        }),
    }];
    checks.extend((1..n).map(|_| Check {
        cam: Vec::new(),
        result: Measure::Not(Why::OnFrame),
    }));
    let down = Vec2::new(0.0, 4.0);
    let mut shifts = vec![Shift {
        at: vec![(0.0, down), (1.0, down)],
    }];
    shifts.extend((1..n).map(|_| Shift::default()));
    Report {
        surfaces: vec![Surface {
            id: "wall-left".into(),
            projector: s.output.clone(),
            size,
            outline: Some(outline),
            checks,
            shifts,
            skipped: None,
        }],
        tolerance: 1.0,
        round: 1,
        applied: false,
        photos: Vec::new(),
    }
}

#[test]
fn the_alignment_buttons_start_a_check_and_say_why_nothing_was_measured() {
    let mut h = on_map();
    click(&mut h, "Check alignment of all surfaces");
    let error = h.state().live.align.error.clone().unwrap();
    assert!(error.contains("window is not open"), "{error}");
    assert!(h.state().live.align.open);
    assert!(h.query_by_label("Close alignment check").is_some());
    click(&mut h, "Close alignment check");
    assert!(!h.state().live.align.open);
    // One surface, from its inspector.
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    click(&mut h, "Check this surface's alignment");
    let error = h.state().live.align.error.clone().unwrap();
    assert!(error.contains("wall-left"), "{error}");
    assert!(!error.contains("wall-right"), "{error}");
    assert_eq!(h.state().live.align.asked, vec!["wall-left".to_string()]);
}

#[test]
fn applying_the_corrections_moves_the_surface_as_one_undo_step() {
    let mut h = on_map();
    let report = top_side_out(&h);
    let height = f64::from(report.surfaces[0].size.1);
    let before = surface_warp(&h, "wall-left");
    {
        let a = &mut h.state_mut().live.align;
        a.report = Some(report);
        a.open = true;
    }
    settle(&mut h);
    for label in [
        "Apply corrections",
        "Check again",
        "Apply and check until aligned",
        "Close alignment check",
    ] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    click(&mut h, "Apply corrections");
    let WarpKind::Quad(q) = surface_warp(&h, "wall-left") else {
        panic!("a quad")
    };
    let WarpKind::Quad(old) = &before else {
        panic!("a quad")
    };
    // The top corners moved down by 4 projector pixels (along the slanted sides); the bottom
    // ones stayed.
    for i in 0..2 {
        let moved = (q.corners[i].y - old.corners[i].y) * height;
        assert!((moved - 4.0).abs() < 0.1, "corner {i} moved {moved}");
    }
    for i in 2..4 {
        assert!(q.corners[i].distance(old.corners[i]) < 1e-9, "corner {i}");
    }
    assert!(h.state().live.align.report.as_ref().unwrap().applied);
    // One undo puts it all back.
    assert!(h.state_mut().editor.undo());
    assert_eq!(surface_warp(&h, "wall-left"), before);
    // Checking again needs the projectors' windows open.
    click(&mut h, "Check again");
    assert!(h.state().live.align.error.is_some());
}
