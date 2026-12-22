//! Names a person can find on the wall.

use super::{Suggestion, SuggestionKind};

/// Gives each suggestion a name a person can find on the wall: its shape and where it sits
/// (`"Tall panel, left"`, `"Round, top right"`). Repeated names get a number (`"... 2"`).
pub(super) fn by_shape(out: &mut [Suggestion], w: f64, h: f64) {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for s in out.iter_mut() {
        let base = describe(s, w, h);
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        s.label = if *n == 1 { base } else { format!("{base} {n}") };
    }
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
