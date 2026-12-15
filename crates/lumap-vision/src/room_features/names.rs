//! What to call an edge of the room: what it is and where a person in the room sees it.

use super::{FeatureKind, RoomFeature};
use lumap_core::geom::Vec2;

/// A feature with where it is in what the projector lights, as the camera sees it: 0 to 1
/// across and down.
pub(super) struct Placed {
    feature: RoomFeature,
    ends: [Vec2; 2],
}

impl Placed {
    /// `feature`, whose ends are at `ends` in the camera's picture, where the projector lights
    /// the box `lit`.
    pub fn new(feature: RoomFeature, ends: [Vec2; 2], lit: [f64; 4]) -> Self {
        let place = |p: Vec2| {
            Vec2::new(
                ((p.x - lit[0]) / (lit[2] - lit[0]).max(1.0)).clamp(0.0, 1.0),
                ((p.y - lit[1]) / (lit[3] - lit[1]).max(1.0)).clamp(0.0, 1.0),
            )
        };
        Self {
            feature,
            ends: ends.map(place),
        }
    }

    fn middle(&self) -> Vec2 {
        self.ends[0].lerp(self.ends[1], 0.5)
    }
}

/// A strip along an edge as top left, top right, bottom right, bottom left: `side` is the edge
/// itself and `other` its far side, end for end.
pub(super) fn ordered(side: [Vec2; 2], other: [Vec2; 2], upright: bool) -> [Vec2; 4] {
    let turn = |[a, b]: [Vec2; 2], swap: bool| if swap { [b, a] } else { [a, b] };
    if upright {
        let swap = side[0].y > side[1].y;
        let (s, o) = (turn(side, swap), turn(other, swap));
        let (l, r) = if s[0].x + s[1].x <= o[0].x + o[1].x {
            (s, o)
        } else {
            (o, s)
        };
        [l[0], r[0], r[1], l[1]]
    } else {
        let swap = side[0].x > side[1].x;
        let (s, o) = (turn(side, swap), turn(other, swap));
        let (t, b) = if s[0].y + s[1].y <= o[0].y + o[1].y {
            (s, o)
        } else {
            (o, s)
        };
        [t[0], t[1], b[1], b[0]]
    }
}

/// What it is, in a word or two, by how much of the picture it spans.
fn what(kind: FeatureKind, ends: [Vec2; 2]) -> &'static str {
    let (across, down) = ((ends[1].x - ends[0].x).abs(), (ends[1].y - ends[0].y).abs());
    match kind {
        FeatureKind::Ledge | FeatureKind::Lip if across >= 0.4 => "Long ledge",
        FeatureKind::Ledge | FeatureKind::Lip if across < 0.16 => "Short ledge",
        FeatureKind::Ledge | FeatureKind::Lip => "Ledge",
        FeatureKind::Upright if down >= 0.6 => "Tall upright edge",
        FeatureKind::Upright => "Upright edge",
        FeatureKind::Corner => "Corner",
        FeatureKind::Clutter => "Clutter",
    }
}

/// Where it is, as a person says it.
fn place(kind: FeatureKind, ends: [Vec2; 2]) -> String {
    let m = ends[0].lerp(ends[1], 0.5);
    let row = if m.y < 0.36 {
        "upper"
    } else if m.y > 0.64 {
        "lower"
    } else {
        ""
    };
    if kind == FeatureKind::Upright {
        let across = match m.x {
            x if x < 0.2 => "far left",
            x if x < 0.43 => "left of the middle",
            x if x <= 0.57 => "in the middle",
            x if x <= 0.8 => "right of the middle",
            _ => "far right",
        };
        return across.into();
    }
    if kind.is_edge() && (ends[1].x - ends[0].x).abs() >= 0.7 {
        let across = match row {
            "upper" => "across the top",
            "lower" => "across the bottom",
            _ => "across the middle",
        };
        return across.into();
    }
    let side = if m.x < 0.38 {
        "left"
    } else if m.x > 0.62 {
        "right"
    } else {
        ""
    };
    match (row, side) {
        ("", "") => "in the middle".into(),
        ("", side) => format!("on the {side}"),
        (row, "") => format!("{row} middle"),
        (row, side) => format!("{row} {side}"),
    }
}

/// `first`, `second` and so on, in words.
fn nth(n: usize) -> String {
    const WORDS: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    WORDS
        .get(n)
        .map_or_else(|| format!("number {}", n + 1), ToString::to_string)
}

/// Tells features with one name apart by where they are to each other: "the higher one", "the
/// left one", "the second from the top".
fn tell_apart(group: &mut [&mut Placed]) {
    let spread = |of: fn(Vec2) -> f64, g: &[&mut Placed]| {
        let (lo, hi) = g
            .iter()
            .map(|p| of(p.middle()))
            .fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
        hi - lo
    };
    let down = spread(|p| p.y, group) > spread(|p| p.x, group);
    group.sort_by(|a, b| {
        let (p, q) = (a.middle(), b.middle());
        if down {
            p.y.total_cmp(&q.y).then(p.x.total_cmp(&q.x))
        } else {
            p.x.total_cmp(&q.x).then(p.y.total_cmp(&q.y))
        }
    });
    let n = group.len();
    for (i, p) in group.iter_mut().enumerate() {
        let which = match (down, n, i) {
            (true, 2, 0) => "the higher one".into(),
            (true, 2, _) => "the lower one".into(),
            (false, 2, 0) => "the left one".into(),
            (false, 2, _) => "the right one".into(),
            (true, _, 0) => "the highest".into(),
            (true, _, i) if i + 1 == n => "the lowest".into(),
            (true, _, i) => format!("the {} from the top", nth(i)),
            (false, _, 0) => "the leftmost".into(),
            (false, _, i) if i + 1 == n => "the rightmost".into(),
            (false, _, i) => format!("the {} from the left", nth(i)),
        };
        p.feature.name = format!("{}, {which}", p.feature.name);
    }
}

/// Gives every feature its name and its id, and puts them in order: the sure edges, the others,
/// then clutter, each part as a person reads the room, top to bottom and left to right.
pub(super) fn give(mut found: Vec<Placed>) -> Vec<RoomFeature> {
    // Rows a tenth of the picture high, so two edges on one shelf line read left to right.
    found.sort_by_key(|p| {
        let m = p.middle();
        let part = match (p.feature.kind, p.feature.sure) {
            (FeatureKind::Clutter, _) => 3,
            (_, true) => 0,
            (FeatureKind::Corner, _) => 2,
            (_, false) => 1,
        };
        (part, (m.y * 10.0) as i32, (m.x * 1000.0) as i32)
    });
    for p in &mut found {
        let kind = p.feature.kind;
        p.feature.name = format!("{}, {}", what(kind, p.ends), place(kind, p.ends));
    }
    let mut names: Vec<String> = found.iter().map(|p| p.feature.name.clone()).collect();
    names.sort();
    names.dedup();
    for name in names {
        let mut group: Vec<&mut Placed> = found
            .iter_mut()
            .filter(|p| p.feature.name == name)
            .collect();
        if group.len() < 2 {
            continue;
        }
        tell_apart(&mut group);
        // One or two to be offered first are told from each other only, so a lone one keeps
        // its short name beside the less sure ones.
        let mut sure: Vec<&mut Placed> = group.into_iter().filter(|p| p.feature.sure).collect();
        if sure.len() <= 2 {
            for p in &mut sure {
                p.feature.name.clone_from(&name);
            }
            if sure.len() == 2 {
                tell_apart(&mut sure);
            }
        }
    }
    let mut counts = std::collections::HashMap::new();
    found
        .into_iter()
        .map(|p| {
            let mut f = p.feature;
            let n = counts.entry(f.kind.name()).or_insert(0u32);
            *n += 1;
            f.id = format!("{}-{n}", f.kind.name());
            f
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(kind: FeatureKind, a: (f64, f64), b: (f64, f64)) -> Placed {
        let f = RoomFeature::from_outline("", kind, vec![Vec2::ZERO; 4]);
        let at = |p: (f64, f64)| Vec2::new(p.0 * 200.0 + 10.0, p.1 * 100.0 + 5.0);
        Placed::new(f, [at(a), at(b)], [10.0, 5.0, 210.0, 105.0])
    }

    fn names(found: Vec<Placed>) -> Vec<String> {
        give(found).into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn a_name_says_what_it_is_and_where() {
        use FeatureKind::{Clutter, Corner, Ledge, Upright};
        let told = names(vec![
            placed(Ledge, (0.05, 0.2), (0.55, 0.2)),
            placed(Upright, (0.7, 0.3), (0.7, 0.6)),
            placed(Corner, (0.9, 0.9), (0.9, 0.9)),
            placed(Ledge, (0.1, 0.5), (0.9, 0.52)),
            placed(Clutter, (0.7, 0.7), (0.9, 0.9)),
        ]);
        assert_eq!(
            told,
            [
                "Long ledge, upper left",
                "Upright edge, right of the middle",
                "Long ledge, across the middle",
                "Corner, lower right",
                "Clutter, lower right",
            ]
        );
    }

    #[test]
    fn a_sure_edge_keeps_its_short_name_beside_less_sure_ones() {
        let at = |y: f64, sure: bool| {
            let mut p = placed(FeatureKind::Ledge, (0.1, y), (0.4, y));
            p.feature.sure = sure;
            p
        };
        assert_eq!(
            names(vec![at(0.1, false), at(0.2, true), at(0.3, false)]),
            [
                "Ledge, upper left",
                "Ledge, upper left, the highest",
                "Ledge, upper left, the lowest"
            ]
        );
        assert_eq!(
            names(vec![at(0.1, false), at(0.2, true), at(0.3, true)]),
            [
                "Ledge, upper left, the higher one",
                "Ledge, upper left, the lower one",
                "Ledge, upper left, the highest"
            ]
        );
    }

    #[test]
    fn two_alike_are_told_apart_by_place_never_by_a_number() {
        use FeatureKind::{Ledge, Upright};
        let two = names(vec![
            placed(Ledge, (0.1, 0.3), (0.4, 0.3)),
            placed(Ledge, (0.1, 0.1), (0.4, 0.1)),
        ]);
        assert_eq!(
            two,
            [
                "Ledge, upper left, the higher one",
                "Ledge, upper left, the lower one"
            ]
        );
        let three = names(vec![
            placed(Upright, (0.45, 0.1), (0.45, 0.5)),
            placed(Upright, (0.50, 0.1), (0.50, 0.5)),
            placed(Upright, (0.55, 0.1), (0.55, 0.5)),
        ]);
        assert_eq!(three[0], "Upright edge, in the middle, the leftmost");
        assert_eq!(
            three[1],
            "Upright edge, in the middle, the second from the left"
        );
        assert_eq!(three[2], "Upright edge, in the middle, the rightmost");
        assert!(three.iter().all(|n| !n.chars().any(|c| c.is_ascii_digit())));
    }
}
