//! The border of the projector's light is never one of the room's edges: on a flat wall that
//! fills more than the light, as a scan is made and as it is read back.

#![allow(clippy::unwrap_used)]

use super::{reach_of, ScanData};
use lumap_vision::features::{blur, canny};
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
    let reach = reach_of(&scan.corr, &scan.map);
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
