//! What the detector finds in drawn rooms, against what is really in them.

use super::{extract, FeatureKind, RoomFeature, Scanned};
use crate::reach::Reach;
use crate::testroom::{Block, DrawnRoom, DrawnScan, Judged, Pinhole, Worth};
use crate::{screen, Gray};
use std::fmt::Write as _;

/// The projector level, hung a little off, and hung badly off.
const TURNS: [f64; 3] = [0.0, 4.0, 12.0];

fn found(scan: &DrawnScan) -> Vec<RoomFeature> {
    let wall = screen::wall(&scan.corr);
    let reach = Reach::of_scan(&scan.corr, &scan.corr.invert());
    extract(&Scanned {
        white: &scan.white,
        black: &scan.black,
        corr: &scan.corr,
        wall: wall.as_ref(),
        sharp: Some(&scan.sharp),
        reach: Some(&reach),
    })
}

/// Every drawn room at every turn: its name, the ones vouched for judged, and all of them.
fn measured() -> Vec<(String, Judged, Judged, Vec<RoomFeature>)> {
    type Make = fn(f64) -> DrawnRoom;
    let rooms: [(&str, Make); 3] = [
        ("shelves", DrawnRoom::shelves),
        ("doorway", DrawnRoom::doorway),
        ("bare", DrawnRoom::bare),
    ];
    rooms
        .into_iter()
        .flat_map(|(name, make)| TURNS.map(|deg| (format!("{name} at {deg}"), make(deg))))
        .map(|(name, room)| {
            let all = found(&room.scan());
            let sure: Vec<RoomFeature> = all.iter().filter(|f| f.sure).cloned().collect();
            (name, room.judge(&sure), room.judge(&all), all)
        })
        .collect()
}

#[test]
fn real_edges_are_found_with_both_ends_and_nothing_is_invented() {
    let mut table = String::new();
    let mut wrong = Vec::new();
    for (name, sure, all, list) in measured() {
        let _ = writeln!(table, "{name}\n  sure {sure:?}\n  all  {all:?}");
        for f in &list {
            let _ = writeln!(
                table,
                "    {} | {} {} sure {} {:?} {:.2} {:.0},{:.0} {:.0},{:.0}",
                f.id,
                f.name,
                f.kind.name(),
                f.sure,
                f.why,
                f.score,
                f.ends[0].x * 1920.0,
                f.ends[0].y * 1080.0,
                f.ends[1].x * 1920.0,
                f.ends[1].y * 1080.0
            );
        }
        if sure.invented + sure.twice > 0 || sure.worst_end() > 45.0 {
            wrong.push(format!("{name}: vouches for what is not there"));
        }
        if !all.missed.is_empty() {
            wrong.push(format!("{name}: misses {:?}", all.missed));
        }
        let mut names: Vec<&str> = list.iter().map(|f| f.name.as_str()).collect();
        names.sort_unstable();
        let many = names.len();
        names.dedup();
        if names.len() != many {
            wrong.push(format!("{name}: two edges share a name"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}\n{table}");
}

#[test]
fn a_dark_scan_has_no_edges_and_no_names_to_give() {
    let mut scan = DrawnRoom::shelves(0.0).scan();
    scan.white = Gray::new(scan.white.width, scan.white.height);
    assert!(found(&scan).iter().all(|f| !f.kind.is_edge()));
    assert!(FeatureKind::Upright.is_edge() && !FeatureKind::Clutter.is_edge());
}

/// A box 20 cm deep that the bottom of the picture cuts, with the camera half a metre to the
/// projector's right: it hides a strip of the wall left of the box, all the way to the frame.
#[test]
fn a_deep_box_cut_by_the_frame_keeps_both_its_sides() {
    let mut room = DrawnRoom::bare(0.0);
    room.paint.clear();
    room.blocks = vec![Block {
        lo: [-0.2, 0.0, 0.0],
        hi: [0.4, 1.5, 0.2],
        tone: 0.5,
    }];
    let side = |name, x| Worth {
        name,
        ends: [[x, 1.5, 0.2], [x, 0.0, 0.2]],
    };
    room.worth = vec![side("left side", -0.2), side("right side", 0.4)];
    let wall = [0.0, 1.3, 0.0];
    room.projector = Pinhole::new([-0.12, 1.25, 2.8], wall, 2.0, (1920, 1080), 0.0);
    room.camera = Pinhole::new([0.38, 1.45, 3.1], wall, 3.6, (960, 540), 0.0);
    let judged = room.judge(&found(&room.scan()));
    assert!(judged.missed.is_empty(), "{judged:?}");
}
