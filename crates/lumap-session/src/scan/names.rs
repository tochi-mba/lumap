//! The names a person gives found areas, kept with the scan: which area of a scan is meant by a
//! name, and which area of a scan made again (a close-up merged in, the scan moved along with
//! its camera, a projector put back) is the one of the scan before.
//!
//! A name is kept in `room.toml` as an edit that says where its area is, in projector pixels.
//! The found areas and the room's faces are two lists in two orders, and both are made again
//! with every rebuild: only the place on the wall says which is which.

use super::store::room_model_io;
use super::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::find::Suggestion;
use lumap_vision::room_model::{EditKind, RoomEdit, RoomModel};
use lumap_vision::Rgba;
use std::collections::{BTreeMap, HashSet};

/// Two areas are the same place when what they share is at least this much of what they cover.
const SAME: f64 = 0.5;
/// Looks across and down, to measure what two areas share.
const LOOKS: u32 = 32;

/// Left, top, right and bottom of `points`.
fn bounds(points: &[Vec2]) -> [f64; 4] {
    points.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |[l, t, r, b], p| [l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y)],
    )
}

fn inside(points: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    let mut b = points[points.len() - 1];
    for &a in points {
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) {
            inside = !inside;
        }
        b = a;
    }
    inside
}

/// How much of what `a` and `b` cover they share, 0 to 1.
fn shared(a: &[Vec2], b: &[Vec2]) -> f64 {
    if a.len() < 3 || b.len() < 3 {
        return 0.0;
    }
    let ([al, at, ar, ab], [bl, bt, br, bb]) = (bounds(a), bounds(b));
    if al >= br || bl >= ar || at >= bb || bt >= ab {
        return 0.0;
    }
    let (l, t, r, b_) = (al.min(bl), at.min(bt), ar.max(br), ab.max(bb));
    let (mut both, mut either) = (0u32, 0u32);
    for j in 0..LOOKS {
        for i in 0..LOOKS {
            let at = |k: u32| (f64::from(k) + 0.5) / f64::from(LOOKS);
            let p = Vec2::new(l + (r - l) * at(i), t + (b_ - t) * at(j));
            let (in_a, in_b) = (inside(a, p), inside(b, p));
            both += u32::from(in_a && in_b);
            either += u32::from(in_a || in_b);
        }
    }
    f64::from(both) / f64::from(either.max(1))
}

/// Which of `among` is the same place as `area`.
fn same_place<'a>(area: &[Vec2], among: impl Iterator<Item = &'a [Vec2]>) -> Option<usize> {
    among
        .enumerate()
        .map(|(i, points)| (i, shared(area, points)))
        .filter(|(_, much)| *much >= SAME)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Which found area of `among` is the same place as `area`, an outline in projector pixels.
pub(super) fn same_area(area: &[Vec2], among: &[Suggestion]) -> Option<usize> {
    same_place(area, among.iter().map(|s| s.points.as_slice()))
}

/// The names a person gave the found areas of `scan`, by the area's place in its list.
pub(super) fn of(scan: &ScanData) -> BTreeMap<usize, String> {
    in_model(&scan.room_model(), &scan.found)
}

fn in_model(model: &RoomModel, found: &[Suggestion]) -> BTreeMap<usize, String> {
    let mut names = BTreeMap::new();
    let mut told = HashSet::new();
    for edit in &model.edit {
        if edit.kind != EditKind::Renamed || edit.coords.is_empty() {
            continue;
        }
        told.insert(edit.target.as_str());
        let area: Vec<Vec2> = edit.coords.iter().map(|c| Vec2::new(c[0], c[1])).collect();
        let Some(i) = same_area(&area, found) else {
            continue;
        };
        match edit
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            Some(name) => names.insert(i, name.to_string()),
            None => names.remove(&i),
        };
    }
    // Before names said where their area is, the face at the area's number took the name.
    for (i, face) in model.face.iter().enumerate() {
        if face.name_from == "user"
            && !face.name.trim().is_empty()
            && !told.contains(face.id.as_str())
        {
            names.entry(i).or_insert_with(|| face.name.clone());
        }
    }
    names
}

/// The edit that names the found area at `index` of `scan`, or gives its own name back.
fn edit(scan: &ScanData, index: usize, name: Option<&str>) -> Option<RoomEdit> {
    let area = &scan.found.get(index)?.points;
    let model = scan.room_model();
    let faces: Vec<Vec<Vec2>> = model
        .face
        .iter()
        .map(|f| model.face_polygon(f).unwrap_or_default())
        .collect();
    let face = same_place(area, faces.iter().map(Vec::as_slice));
    Some(RoomEdit {
        kind: EditKind::Renamed,
        target: face.map_or_else(String::new, |i| model.face[i].id.clone()),
        detail: None,
        coords: area.iter().map(|p| [p.x, p.y]).collect(),
        text: name.map(str::to_string),
        value: None,
    })
}

/// Keeps `name` for the found area at `index` with the scan and in its folder; `None` gives the
/// scan's own name back.
pub(super) fn keep(scan: &ScanData, index: usize, name: Option<&str>) {
    let Some(edit) = edit(scan, index, name) else {
        return;
    };
    if let Err(e) = scan.apply_room_edit(edit) {
        log::warn!("{}: the name was not kept: {e}", scan.projector);
    }
}

/// Gives `new`, a scan made again from `old`, the names of the areas both found; `moved` is
/// where a projector pixel of `old` is in `new`. Nothing is written: `new` is saved with them.
/// `color` is `new`'s colour photo.
pub(crate) fn carry(old: &ScanData, new: &ScanData, color: &Rgba, moved: impl Fn(Vec2) -> Vec2) {
    // A room never looked at has no names, and making it takes a while.
    if old.room.get().is_none() {
        return;
    }
    let areas = of(old)
        .into_iter()
        .filter_map(|(i, name)| {
            let area = old.found.get(i)?.points.iter().map(|p| moved(*p)).collect();
            Some((area, name))
        })
        .collect();
    give(new, areas, color);
}

/// Names the areas of `scan` that are where `areas` are. Nothing is written.
pub(crate) fn give(scan: &ScanData, areas: Vec<(Vec<Vec2>, String)>, color: &Rgba) {
    if areas.is_empty() {
        return;
    }
    room_model_io::make(scan, color);
    for (area, name) in areas {
        let edit = same_area(&area, &scan.found).and_then(|i| edit(scan, i, Some(&name)));
        if let Some(Err(e)) = edit.map(|e| scan.edit_room(e)) {
            log::warn!("{}: the name {name} was not carried: {e}", scan.projector);
        }
    }
}

/// The named areas of `scan`, in projector pixels.
pub(crate) fn areas(scan: &ScanData) -> Vec<(Vec<Vec2>, String)> {
    if scan.room.get().is_none() {
        return Vec::new();
    }
    of(scan)
        .into_iter()
        .filter_map(|(i, name)| Some((scan.found.get(i)?.points.clone(), name)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(l: f64, t: f64, w: f64, h: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(l, t),
            Vec2::new(l + w, t),
            Vec2::new(l + w, t + h),
            Vec2::new(l, t + h),
        ]
    }

    #[test]
    fn an_area_is_known_again_by_its_place_and_not_by_its_number() {
        let areas = [
            boxed(100.0, 10.0, 60.0, 40.0),
            boxed(0.0, 0.0, 300.0, 170.0),
            boxed(12.0, 11.0, 40.0, 60.0),
        ];
        let which = |area: &[Vec2]| same_place(area, areas.iter().map(Vec::as_slice));
        assert_eq!(which(&boxed(10.0, 10.0, 42.0, 61.0)), Some(2));
        assert_eq!(which(&boxed(103.0, 12.0, 58.0, 38.0)), Some(0));
        assert_eq!(
            which(&boxed(200.0, 100.0, 40.0, 40.0)),
            None,
            "only inside the big one"
        );
        assert_eq!(which(&[]), None);
        // The other way round the outline is the same place.
        let mut back = areas[0].clone();
        back.reverse();
        assert!((shared(&areas[0], &back) - 1.0).abs() < 1e-9);
    }
}
