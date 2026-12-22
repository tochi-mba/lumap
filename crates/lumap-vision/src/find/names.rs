//! Names a person can find on the wall.

use super::outline::{bounds, middle, part_inside, share};
use super::{Suggestion, SuggestionKind};

/// Gives each suggestion a name a person can find on the wall: what it is where that is plain
/// (`"Door, left"`), else its shape, and where it sits (`"Tall panel, left"`, `"Round, top
/// right"`). Repeated names get a number (`"... 2"`).
pub(super) fn give(out: &mut [Suggestion], w: f64, h: f64) {
    let bases: Vec<String> = (0..out.len())
        .map(|i| {
            let shape = describe(&out[i], w, h);
            match (thing(out, i), shape.split_once(", ")) {
                (Some(thing), Some((_, place))) => format!("{thing}, {place}"),
                _ => shape,
            }
        })
        .collect();
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (s, base) in out.iter_mut().zip(bases) {
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        s.label = if *n == 1 { base } else { format!("{base} {n}") };
    }
}

/// What a four-sided shape is, where the shapes in it leave little doubt: a tall one with two or
/// more panels one above the other is a door, one with another evenly inside it is a frame.
fn thing(all: &[Suggestion], i: usize) -> Option<&'static str> {
    if is_door(all, i) {
        return Some("Door");
    }
    let in_a_door = (0..all.len()).any(|d| is_panel_of(&all[i], &all[d]) && is_door(all, d));
    if in_a_door {
        return Some("Door panel");
    }
    let outer = &all[i];
    let framed = all.iter().any(|inner| {
        let (lo, hi) = bounds(&outer.points);
        let off = middle(&inner.points) - middle(&outer.points);
        both_quads(inner, outer)
            && part_inside(&inner.points, &outer.points) > 0.97
            && (0.45..0.9).contains(&share(&inner.points, &outer.points))
            && off.x.abs() < 0.05 * (hi.x - lo.x)
            && off.y.abs() < 0.05 * (hi.y - lo.y)
    });
    framed.then_some("Frame")
}

fn both_quads(a: &Suggestion, b: &Suggestion) -> bool {
    a.kind == SuggestionKind::Quad && b.kind == SuggestionKind::Quad
}

fn is_door(all: &[Suggestion], i: usize) -> bool {
    let (lo, hi) = bounds(&all[i].points);
    let tall = (hi.y - lo.y) / (hi.x - lo.x).max(1.0);
    let panels: Vec<f64> = all
        .iter()
        .filter(|p| is_panel_of(p, &all[i]))
        .map(|p| middle(&p.points).y)
        .collect();
    let apart = panels.iter().copied().fold(f64::MIN, f64::max)
        - panels.iter().copied().fold(f64::MAX, f64::min);
    (1.5..3.5).contains(&tall) && panels.len() >= 2 && apart > 0.25 * (hi.y - lo.y)
}

/// Whether `inner` is set into `outer` in the middle of its width, and is a good part of it.
fn is_panel_of(inner: &Suggestion, outer: &Suggestion) -> bool {
    let (lo, hi) = bounds(&outer.points);
    let off = middle(&inner.points).x - middle(&outer.points).x;
    both_quads(inner, outer)
        && part_inside(&inner.points, &outer.points) > 0.95
        && (0.06..0.5).contains(&share(&inner.points, &outer.points))
        && off.abs() < 0.12 * (hi.x - lo.x)
}

/// Shape and position of one suggestion in plain words.
fn describe(s: &Suggestion, w: f64, h: f64) -> String {
    if s.points.is_empty() || w <= 0.0 || h <= 0.0 {
        return s.label.clone();
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &s.points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let (bw, bh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let share = (bw * bh) / (w * h);
    let aspect = bw / bh;
    let shape = match s.kind {
        SuggestionKind::Circle => "Round",
        SuggestionKind::Quad if share > 0.25 => "Large panel",
        SuggestionKind::Quad if aspect < 0.6 => "Tall panel",
        SuggestionKind::Quad if aspect > 1.8 => "Wide panel",
        SuggestionKind::Quad => "Panel",
        SuggestionKind::Polygon if aspect < 0.6 => "Tall shape",
        SuggestionKind::Polygon if aspect > 1.8 => "Wide shape",
        SuggestionKind::Polygon => "Shape",
    };
    let (cx, cy) = ((x0 + x1) / (2.0 * w), (y0 + y1) / (2.0 * h));
    let col = if cx < 0.36 {
        "left"
    } else if cx > 0.64 {
        "right"
    } else {
        ""
    };
    let row = if cy < 0.36 {
        "top"
    } else if cy > 0.64 {
        "bottom"
    } else {
        ""
    };
    let place = match (row, col) {
        ("", "") => "middle".to_string(),
        ("", c) => c.to_string(),
        (r, "") => r.to_string(),
        (r, c) => format!("{r} {c}"),
    };
    format!("{shape}, {place}")
}
