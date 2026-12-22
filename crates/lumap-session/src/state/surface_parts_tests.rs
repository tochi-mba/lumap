#![allow(clippy::unwrap_used)]
use super::*;
use lumap_core::project::demo_project;
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::room_features::RoomFeature;
use lumap_vision::Rgba;

/// The corners of an upright box, clockwise from the top left.
fn corners([l, t, r, b]: [f64; 4]) -> [Vec2; 4] {
    [
        Vec2::new(l, t),
        Vec2::new(r, t),
        Vec2::new(r, b),
        Vec2::new(l, b),
    ]
}

/// The big wall, a box low on the right and a small tile, all on the left projector.
fn room() -> Editor {
    let mut p = demo_project();
    let like = p.surfaces[0].clone();
    p.surfaces = [
        ("wall", [0.05, 0.05, 0.95, 0.9]),
        ("box", [0.6, 0.55, 0.9, 0.85]),
        ("tile", [0.1, 0.1, 0.17, 0.2]),
    ]
    .into_iter()
    .map(|(id, at)| Surface {
        id: id.into(),
        warp: WarpKind::Quad(Quad {
            corners: corners(at),
        }),
        ..like.clone()
    })
    .collect();
    Editor::new(p, None)
}

/// A flat wall, sharp all over, with `features` on it.
fn scanned(mut e: Editor, features: Vec<RoomFeature>) -> Editor {
    let folder = std::env::temp_dir().join("lumap-surface-parts");
    let mut scan = crate::scan::beam_wall(folder, 0, None);
    scan.sharp = Rgba::from_fn(720, 420, |_, _| [95, 95, 98, 100]);
    scan.features = features;
    e.scans.put(scan);
    e
}

fn card(e: &Editor, id: &str) -> SurfaceCard {
    let mut cards = e.surface_cards();
    let at = cards.iter().position(|c| c.id == id).unwrap();
    cards.swap_remove(at)
}

#[test]
fn a_scan_fills_in_the_card_and_without_one_it_stays_unsaid() {
    let bare = card(&room(), "wall");
    assert_eq!(
        (bare.flat, bare.sharp, bare.gives_back, bare.reads),
        (None, None, None, None)
    );
    let ledge = RoomFeature::from_outline(
        "ledge-1",
        FeatureKind::Ledge,
        corners([0.2, 0.3, 0.5, 0.32]).to_vec(),
    );
    let e = scanned(room(), vec![ledge]);
    let wall = card(&e, "wall");
    assert!(wall.flat.unwrap() > 0.9, "{wall:?}");
    assert!(wall.sharp.unwrap() > 0.9, "{wall:?}");
    // 160 lit and 20 dark, of 255.
    assert!((wall.gives_back.unwrap() - 140.0 / 255.0).abs() < 1e-9);
    assert_eq!(wall.reads, Some(true));
    assert_eq!(wall.ledges, 1);
    assert_eq!(card(&e, "box").ledges, 0);
    // 36 px high: under the height a line of text needs.
    assert_ne!(card(&e, "tile").reads, Some(true));
}

#[test]
fn clutter_the_scan_found_on_a_surface_keeps_it_dark() {
    let e = scanned(room(), Vec::new());
    assert_eq!(e.surface_parts()["box"], SurfacePart::ReadingPlace);
    let clutter = RoomFeature::from_outline(
        "clutter-1",
        FeatureKind::Clutter,
        corners([0.55, 0.5, 0.8, 0.95]).to_vec(),
    );
    let e = scanned(room(), vec![clutter]);
    // Two thirds of the box's width lie under it.
    let share = card(&e, "box").clutter;
    assert!((share - 2.0 / 3.0).abs() < 0.05, "{share}");
    let parts = e.surface_parts();
    assert_eq!(parts["box"], SurfacePart::KeepDark);
    assert_eq!(
        parts["wall"],
        SurfacePart::Stage,
        "a big wall is not all clutter"
    );
}
