//! The border of the projector's light is never one of the room's edges: on a flat wall that
//! fills more than the light, as a scan is made and as it is read back.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::ScanData;
use crate::room_scan::RoomScan;
use crate::room_view::RoomViews;
use crate::scan::multicam::AuxScanView;
use crate::Editor;
use lumap_core::project::{demo_project, SourceKind};
use lumap_vision::features::{blur, canny};
use lumap_vision::reach::Reach;
use lumap_vision::room_view::edges;
use lumap_vision::Gray;

fn lit(g: &Gray) -> usize {
    g.data.iter().filter(|v| **v > 0).count()
}

#[test]
fn a_flat_wall_past_the_light_has_no_edge_and_reads_back_without_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut scan = crate::scan::beam_wall(dir.path().to_path_buf(), 2, None);
    // The old rule, the edge finder on the projector's photo alone, sees the light's dim
    // border as a line all the way round the picture.
    let old = canny(&blur(&Gray::from_rgba(&scan.photo), 1.2), 25.0, 70.0);
    assert!(
        lit(&old) > 500,
        "the synthetic wall shows its border: {}",
        lit(&old)
    );
    assert_eq!(lit(&scan.edges), 0, "no room edge on a flat wall");
    assert!(scan.features.is_empty(), "{:?}", scan.features);
    // A scan kept by an older lumap held the border as an edge; the edges are not kept on
    // disk but made again from the photo when the scan is read, by the rule of today.
    scan.edges = old;
    scan.save(&scan.camera_photo()).unwrap();
    let read = ScanData::load("left", dir.path()).unwrap();
    assert_eq!(lit(&read.edges), 0, "read back without the border");
    assert!(read.features.is_empty());
}

#[test]
fn a_box_near_the_border_keeps_its_edges_and_nothing_runs_along_the_border() {
    let dir = tempfile::tempdir().unwrap();
    let scan = crate::scan::beam_wall(dir.path().to_path_buf(), 2, Some(256));
    let reach = Reach::of_scan(&scan.corr, &scan.map);
    let edges = &scan.edges;
    let near = |x0: u32, y0: u32| {
        (x0 - 2..=x0 + 2).any(|x| (y0 - 2..=y0 + 2).any(|y| edges.get(x, y) > 0))
    };
    // The photo's pixel n is the camera's n + 1 here, so the box starts at projector x 255
    // and y 21.
    assert!(near(255, 180), "the box's side");
    assert!(near(330, 21), "the box's top, 21 pixels into the light");
    for y in 0..edges.height {
        for x in 0..edges.width {
            if edges.get(x, y) == 0 || reach.dt.get(x, y) > reach.band {
                continue;
            }
            assert!(
                x.abs_diff(255) <= 4 || y.abs_diff(21) <= 4,
                "an edge along the border at ({x}, {y})"
            );
        }
    }
}

/// How many pixels the *Room edges* source lights for `scan` of the projector "left".
fn lit_by_the_source(scan: ScanData) -> usize {
    let mut project = demo_project();
    project.outputs[0].scan = Some("demo.scan/left".into());
    let mut e = Editor::new(project, None);
    let id = e.add_source(SourceKind::RoomEdges {
        projector: "left".into(),
        color: [1.0; 4],
        speed: 1.0,
    });
    e.scans.put(scan);
    let mut views = RoomViews::default();
    views.sync(&mut e);
    e.sources.poll();
    let frame = e.sources.frame(&id).unwrap();
    assert_eq!((frame.width, frame.height), (720, 420), "the scan's own");
    frame.rgba.chunks_exact(4).filter(|p| p[3] > 0).count()
}

#[test]
fn the_room_edges_source_does_not_show_the_light_s_rectangle() {
    let dir = tempfile::tempdir().unwrap();
    // A projector that shows black still leaks light: its rectangle stands out in the dark
    // photo (from camera x 40 and y 30, 640 by 360).
    let leak = Gray::from_fn(720, 420, |x, y| {
        if (40..680).contains(&x) && (30..390).contains(&y) {
            60
        } else {
            20
        }
    });
    assert!(lit(&edges(&leak)) > 1000, "the dark photo shows it");
    let mut flat = crate::scan::beam_wall(dir.path().to_path_buf(), 2, None);
    flat.black = leak.clone();
    assert_eq!(lit_by_the_source(flat), 0, "nothing on a flat wall");
    let mut with_box = crate::scan::beam_wall(dir.path().to_path_buf(), 2, Some(256));
    with_box.black = leak;
    assert!(lit_by_the_source(with_box) > 300, "a box still shows");
}

#[test]
fn a_headless_render_does_not_show_the_light_s_rectangle_either() {
    let dir = tempfile::tempdir().unwrap();
    let scan = crate::scan::beam_wall(dir.path().to_path_buf(), 2, None);
    let black = |with_box: bool| {
        Gray::from_fn(720, 420, |x, y| {
            if !((40..680).contains(&x) && (30..390).contains(&y)) {
                20
            } else if with_box && (200..400).contains(&x) && (100..300).contains(&y) {
                120
            } else {
                60
            }
        })
    };
    let drawn = |with_box| {
        let mesh = RoomScan::new(&scan.corr, black(with_box)).to_scan_mesh(true);
        mesh.edges.unwrap().data.iter().filter(|v| **v > 0).count()
    };
    assert_eq!(drawn(false), 0, "nothing on a flat wall");
    assert!(drawn(true) > 500, "a box still shows");
}

#[test]
fn what_only_a_second_camera_read_stays_lit() {
    let dir = tempfile::tempdir().unwrap();
    let mut scan = crate::scan::beam_wall(dir.path().to_path_buf(), 2, None);
    let side = AuxScanView {
        camera_id: "side".into(),
        camera_name: "Side".into(),
        role: lumap_core::project::CameraRole::SecondView,
        corr: scan.corr.clone(),
        map: scan.map.clone(),
        white: scan.white.clone(),
        black: scan.black.clone(),
        stats: scan.stats.clone(),
        lag_ms: 100,
    };
    // The wall camera read only the left half of the picture.
    for p in &mut scan.corr.proj {
        if p[0] >= 320.0 {
            *p = [f32::NAN; 2];
        }
    }
    scan.map = scan.corr.invert();
    let right = [160.5, 60.5];
    let size = (213, 120);
    assert_eq!(scan.reach_at(size).fade_at(right), 0.0, "one camera");
    scan.views.insert("side".into(), side);
    assert_eq!(scan.reach_at(size).fade_at(right), 1.0, "two cameras");
    // The edges still come from the wall camera's photo, and end with it.
    assert_eq!(scan.wall_reach_at(size).fade_at(right), 0.0);
}
