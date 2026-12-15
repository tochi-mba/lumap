#![allow(clippy::all, clippy::pedantic, dead_code, missing_docs)]
#[path = "before_old.rs"]
mod old;
use lumap_vision::room_features::{FeatureKind, RoomFeature};
use lumap_vision::testroom::{DrawnRoom, DrawnScan};
use lumap_vision::{features, photo, Gray};

pub fn old_list(s: &DrawnScan) -> Vec<RoomFeature> {
    let map = s.corr.invert();
    let eye = photo::projector_eye(&map, &s.color);
    let grey = Gray::from_rgba(&eye);
    let edges = features::canny(&features::blur(&grey, 1.2), 25.0, 70.0);
    old::extract(&s.white, &s.black, &edges, &map)
        .into_iter()
        .map(|f| {
            let kind = match f.kind {
                old::FeatureKind::Ledge => FeatureKind::Ledge,
                old::FeatureKind::Lip => FeatureKind::Lip,
                old::FeatureKind::Corner => FeatureKind::Corner,
                old::FeatureKind::Clutter => FeatureKind::Clutter,
            };
            RoomFeature::from_outline(&f.id, kind, f.outline)
        })
        .collect()
}

#[test]
fn before_counts() {
    let mut t = String::new();
    type Make = fn(f64) -> DrawnRoom;
    let rooms: [(&str, Make); 3] = [
        ("shelves", DrawnRoom::shelves),
        ("doorway", DrawnRoom::doorway),
        ("bare", DrawnRoom::bare),
    ];
    for (name, make) in rooms {
        for deg in [0.0, 4.0, 12.0] {
            let room = make(deg);
            let list = old_list(&room.scan());
            let n = |k| list.iter().filter(|f| f.kind == k).count();
            t += &format!(
                "BEFORE {name} {deg}: entries {} corners {} clutter {} {:?}\n",
                list.len(),
                n(FeatureKind::Corner),
                n(FeatureKind::Clutter),
                room.judge(&list)
            );
        }
    }
    panic!("{t}");
}
