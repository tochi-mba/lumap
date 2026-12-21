//! The alignment check through the real UI: the buttons that start it, the sheet that says why
//! nothing could be measured, "Apply corrections" moving a surface as one undo step, and a
//! check made before the surface changed refused with a sentence.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::scan::align::{Report, Surface, STALE_REPORT};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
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
    click(&mut h, "Check alignment");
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

/// A check of `id` as it is now that found every side 3 projector pixels to the left of its
/// edge.
fn every_side_left(h: &Harness<'static, LumapApp>, id: &str) -> Report {
    let editor = &h.state().editor;
    let s = editor.project.surface(id).unwrap();
    let out = editor.project.output(&s.output).unwrap();
    let size = (out.width, out.height);
    let outline = align::outline_of(s, size).unwrap();
    let n = outline.sides.len();
    let right = Vec2::new(3.0, 0.0);
    let reading = Reading {
        samples: Vec::new(),
        ends: Some((3.0, 3.0)),
        median: 3.0,
        worst: 3.0,
    };
    Report {
        surfaces: vec![Surface {
            id: id.into(),
            projector: s.output.clone(),
            size,
            outline: Some(outline),
            checks: vec![
                Check {
                    cam: Vec::new(),
                    result: Measure::Measured(reading),
                };
                n
            ],
            shifts: vec![
                Shift {
                    at: vec![(0.0, right), (1.0, right)],
                };
                n
            ],
            skipped: None,
        }],
        tolerance: 1.0,
        round: 1,
        applied: false,
        photos: Vec::new(),
    }
}

/// A window of `n` points round the middle of a surface.
fn window(n: u32) -> Mask {
    Mask::window(
        (0..n)
            .map(|i| {
                let a = f64::from(i) / f64::from(n) * std::f64::consts::TAU;
                Vec2::new(0.5 + 0.3 * a.cos(), 0.5 + 0.3 * a.sin())
            })
            .collect(),
    )
}

/// Puts `report` up in the sheet, clicks "Apply corrections" and checks it was refused: the
/// sentence on the status line and in the sheet, the show as it was, the report dropped so the
/// button is gone, and "Check again" offered instead.
fn apply_is_refused(h: &mut Harness<'static, LumapApp>, report: Report) {
    {
        let a = &mut h.state_mut().live.align;
        a.report = Some(report);
        a.open = true;
    }
    settle(h);
    let before = h.state().editor.project.clone();
    click(h, "Apply corrections");
    assert_eq!(h.state().editor.status, STALE_REPORT);
    assert_eq!(h.state().live.align.error.as_deref(), Some(STALE_REPORT));
    assert!(h.state().live.align.report.is_none());
    assert_eq!(h.state().editor.project, before);
    settle(h);
    assert!(h.query_by_label("Apply corrections").is_none());
    assert!(h.query_by_label("Check again").is_some());
    assert!(h.query_all_by_label(STALE_REPORT).next().is_some());
}

#[test]
fn corrections_for_a_mask_that_was_shortened_are_refused_with_a_sentence() {
    let mut h = on_map();
    h.state_mut().editor.edit(|p| {
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        s.masks = vec![window(6)];
    });
    let report = every_side_left(&h, "wall-left");
    assert_eq!(report.surfaces[0].shifts.len(), 6);
    // The mask is cut to four points after the check.
    h.state_mut().editor.edit(|p| {
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        s.masks = vec![window(4)];
    });
    apply_is_refused(&mut h, report);
    assert_eq!(
        h.state().editor.project.surface("wall-left").unwrap().masks,
        vec![window(4)]
    );
}

#[test]
fn corrections_made_before_an_undo_or_a_deleted_surface_are_refused() {
    let mut h = on_map();
    // A corner moved, checked, then the move undone.
    h.state_mut().editor.edit(|p| {
        let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
        if let WarpKind::Quad(q) = &mut s.warp {
            q.corners[0].x += 0.02;
        }
    });
    let report = every_side_left(&h, "wall-left");
    assert!(h.state_mut().editor.undo());
    apply_is_refused(&mut h, report);
    // Checked, then the surface deleted.
    let report = every_side_left(&h, "wall-left");
    h.state_mut()
        .editor
        .edit(|p| p.surfaces.retain(|s| s.id != "wall-left"));
    apply_is_refused(&mut h, report);
}
