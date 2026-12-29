//! Pure unit tests for `ambient::design` (surface-part placement and three-aim proposals).

use super::*;
use crate::geom::Vec2;

fn card(id: &str, share: f64, sharp: Option<f64>, clutter: f64, hidden: bool) -> SurfaceCard {
    SurfaceCard {
        id: id.into(),
        output: "left".into(),
        nicknames: Vec::new(),
        hidden,
        on_edge: false,
        middle: Vec2::new(0.5, 0.5),
        width: share.sqrt(),
        height: share.sqrt(),
        share,
        flat: sharp.map(|_| 0.95),
        sharp,
        gives_back: sharp.map(|_| 0.8),
        reads: sharp.map(|s| s >= MIN_CLOCK_SHARP),
        ledges: 0,
        clutter,
    }
}

#[test]
fn clock_goes_to_sharp_wall_never_bowl_clutter_or_hidden() {
    let cards = vec![
        card("bowl", 0.04, Some(0.95), 0.0, false),
        card("cables", 0.20, Some(0.90), 0.75, false),
        card("hidden_wall", 0.45, Some(0.99), 0.0, true),
        card("wall", 0.50, Some(0.92), 0.0, false),
        card("shelf", 0.08, Some(0.50), 0.0, false),
    ];
    let parts = BTreeMap::from([
        ("bowl".into(), SurfacePart::Spark),
        ("cables".into(), SurfacePart::KeepDark),
        ("hidden_wall".into(), SurfacePart::Stage),
        ("wall".into(), SurfacePart::ReadingPlace),
        ("shelf".into(), SurfacePart::Line),
    ]);
    let designs = design_three(&cards, &parts, 0);
    for d in &designs {
        assert!(d.has_clock, "{:?}", d.aim);
        let clk = d.slots.iter().find(|s| s.role == DesignRole::Clock);
        assert_eq!(clk.map(|s| s.surface.as_str()), Some("wall"));
        for slot in &d.slots {
            assert_ne!(slot.surface, "cables", "nothing on clutter");
            assert_ne!(slot.surface, "hidden_wall", "hidden surface unused");
            assert_ne!(slot.surface, "bowl", "clock never on bowl");
        }
    }
}

#[test]
fn no_sharp_surface_omits_clock_and_explains() {
    let cards = vec![
        card("soft_wall", 0.55, Some(0.18), 0.0, false),
        card("side", 0.20, Some(0.12), 0.0, false),
    ];
    let parts = BTreeMap::from([
        ("soft_wall".into(), SurfacePart::Stage),
        ("side".into(), SurfacePart::Chorus),
    ]);
    for d in design_three(&cards, &parts, 0) {
        assert!(!d.has_clock);
        assert_eq!(d.note, Some(NO_SHARP_CLOCK_NOTE));
        assert!(d.slots.iter().all(|s| s.role != DesignRole::Clock));
    }
}

#[test]
fn atmosphere_plan_puts_backdrop_on_stage_never_light_switch_first_in_list() {
    let cards = vec![
        card("switch", 0.02, Some(0.95), 0.0, false),
        card("cables", 0.18, Some(0.90), 0.8, false),
        card("main_wall", 0.55, Some(0.88), 0.0, false),
        card("desk_wall", 0.22, Some(0.96), 0.0, false),
    ];
    let parts = BTreeMap::from([
        ("switch".into(), SurfacePart::Spark),
        ("cables".into(), SurfacePart::KeepDark),
        ("main_wall".into(), SurfacePart::Stage),
        ("desk_wall".into(), SurfacePart::ReadingPlace),
    ]);
    let plan = assign_atmosphere(&cards, &parts, 2);
    assert_eq!(plan.backdrop.as_deref(), Some("main_wall"));
    assert_eq!(plan.widgets[0], "desk_wall");
    assert!(plan
        .widgets
        .iter()
        .all(|id| id != "cables" && id != "switch"));
}

#[test]
fn design_three_leaves_one_surface_empty_and_rotates_on_seed() {
    let cards = vec![
        card("main", 0.50, Some(0.9), 0.0, false),
        card("read", 0.25, Some(0.95), 0.0, false),
        card("left", 0.12, Some(0.6), 0.0, false),
        card("right", 0.12, Some(0.6), 0.0, false),
    ];
    let parts = BTreeMap::from([
        ("main".into(), SurfacePart::Stage),
        ("read".into(), SurfacePart::ReadingPlace),
        ("left".into(), SurfacePart::Chorus),
        ("right".into(), SurfacePart::Chorus),
    ]);
    let a = design_three(&cards, &parts, 0);
    let b = design_three(&cards, &parts, 1);
    for d in &a {
        assert!(!d.empty_surfaces.is_empty(), "{:?}", d.aim);
        assert!(d.day_line.contains(':') && d.night_line.contains(':'));
    }
    assert_ne!(a[1].slots, b[1].slots, "seed rotates secondary placement");
}

#[test]
fn all_hidden_or_keep_dark_returns_empty_plan() {
    let cards = vec![
        card("h", 0.5, Some(0.9), 0.0, true),
        card("k", 0.3, Some(0.9), 0.9, false),
    ];
    let parts = BTreeMap::from([
        ("h".into(), SurfacePart::Stage),
        ("k".into(), SurfacePart::KeepDark),
    ]);
    let plan = assign_atmosphere(&cards, &parts, 2);
    assert_eq!(plan.backdrop, None);
    assert!(plan.widgets.is_empty());
}
