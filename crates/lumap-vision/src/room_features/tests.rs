//! What the detector finds in drawn rooms, against what is really in them.

use super::{extract, FeatureKind, RoomFeature, Scanned};
use crate::lens::LensDistortion;
use crate::reach::Reach;
use crate::testroom::{Block, DrawnRoom, DrawnScan, Judged, Pinhole, Worth};
use crate::{screen, Gray};
use std::fmt::Write as _;

/// The projector level, hung a little off, and hung badly off.
const TURNS: [f64; 3] = [0.0, 4.0, 12.0];

fn found(scan: &DrawnScan) -> Vec<RoomFeature> {
    found_with(scan, None)
}

fn found_with(scan: &DrawnScan, lens: Option<LensDistortion>) -> Vec<RoomFeature> {
    let wall = screen::wall_with_lens(&scan.corr, lens.as_ref());
    let reach = Reach::of_scan(&scan.corr, &scan.corr.invert());
    extract(&Scanned {
        white: &scan.white,
        black: &scan.black,
        corr: &scan.corr,
        wall: wall.as_ref(),
        sharp: Some(&scan.sharp),
        reach: Some(&reach),
        lens,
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

/// A phone's wide lens, on the drawn rooms' camera.
fn phone_lens() -> LensDistortion {
    LensDistortion {
        k1: 0.03,
        ..LensDistortion::identity(960, 540)
    }
}

/// How far apart, in projector pixels, an edge's end may be found through a lens and without
/// one: five of the camera's pixels, which reads where the light ends in steps of two.
const SAME_END: f64 = 12.0;

#[test]
fn a_room_seen_through_a_wide_lens_gives_the_same_edges_with_the_same_ends() {
    let lens = phone_lens();
    let mut rooms = vec![("high shelf".to_string(), DrawnRoom::high_shelf())];
    for deg in TURNS {
        rooms.push((format!("shelves at {deg}"), DrawnRoom::shelves(deg)));
        rooms.push((format!("doorway at {deg}"), DrawnRoom::doorway(deg)));
    }
    let mut wrong = Vec::new();
    for (name, room) in rooms {
        let plain = room.judge(&found(&room.scan()));
        let all = found_with(&room.scan_through(&lens), Some(lens));
        let through = room.judge(&all);
        let sure: Vec<RoomFeature> = all.into_iter().filter(|f| f.sure).collect();
        let sure = room.judge(&sure);
        let same = plain.missed.is_empty()
            && through.missed.is_empty()
            && plain.found.len() == through.found.len()
            && plain
                .found
                .iter()
                .zip(&through.found)
                .all(|(p, t)| p.0 == t.0 && (p.1 - t.1).abs() <= SAME_END);
        if !same || sure.invented + sure.twice > 0 {
            wrong.push(format!(
                "{name}\n  without {plain:?}\n  through {through:?}\n  sure {sure:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Without the lens the arc of the shelf breaks in two, and the edge found stops short.
#[test]
fn a_long_shelf_a_wide_lens_bends_stops_short_when_the_lens_is_not_known() {
    let room = DrawnRoom::high_shelf();
    let judged = room.judge(&found(&room.scan_through(&phone_lens())));
    assert!(
        !judged.missed.is_empty() || judged.worst_end() > 100.0,
        "{judged:?}"
    );
}

#[test]
fn a_lens_that_bends_nothing_changes_nothing() {
    let scan = DrawnRoom::shelves(4.0).scan();
    let none = found(&scan);
    assert!(!none.is_empty());
    let identity = LensDistortion::identity(scan.white.width, scan.white.height);
    assert_eq!(found_with(&scan, Some(identity)), none);
}
