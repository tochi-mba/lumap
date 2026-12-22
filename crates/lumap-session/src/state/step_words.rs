//! What an undo step is called: words, not an address.

use lumap_core::warp::WarpKind;

/// The step that changed the value at `address`: "Change opacity of logo".
pub(super) fn change_words(address: &str) -> String {
    let parts: Vec<&str> = address.split('/').filter(|p| !p.is_empty()).collect();
    let words = |parts: &[&str]| parts.join(" ").replace('_', " ");
    match parts.as_slice() {
        ["surface", id, "visible"] => format!("Show or hide {id}"),
        ["surface" | "source" | "output", id, what @ ..] if !what.is_empty() => {
            format!("Change {} of {id}", words(what))
        }
        ["show", what @ ..] if !what.is_empty() => format!("Change {}", words(what)),
        all => format!("Change {}", words(all)),
    }
}

/// The step that gave `surface` a new shape: a move when every point went the same way.
pub(super) fn warp_words(surface: &str, before: &WarpKind, after: &WarpKind) -> String {
    let (a, b) = (before.points(), after.points());
    let moved = a.len() == b.len()
        && a.iter().zip(&b).all(|(p, q)| {
            let (d, first) = (*q - *p, b[0] - a[0]);
            (d.x - first.x).abs() < 1e-9 && (d.y - first.y).abs() < 1e-9
        });
    if moved {
        format!("Move {surface}")
    } else {
        format!("Move corners of {surface}")
    }
}
