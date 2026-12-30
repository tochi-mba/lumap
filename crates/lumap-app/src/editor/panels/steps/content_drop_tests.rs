use super::*;
use crate::editor::panels::steps::content::{press_tile, targets, LibraryState};
use lumap_core::looks::LOOKS;
use lumap_core::project::demo_project;

#[test]
fn tiles_put_looks_media_and_white_on_a_surface_and_never_a_card() {
    let mut e = Editor::new(demo_project(), None);
    let anniversary = LOOKS
        .iter()
        .position(|l| l.name == "Anniversary")
        .unwrap_or_else(|| unreachable!());
    apply_tile(&mut e, &Tile::Look(anniversary), "wall-left");
    assert_eq!(
        e.project
            .surface("wall-left")
            .map(|s| s.source.clone())
            .as_deref(),
        Some("look-anniversary")
    );
    apply_tile(&mut e, &Tile::Source("bars".into()), "wall-left");
    assert_eq!(
        e.project
            .surface("wall-left")
            .map(|s| s.source.clone())
            .as_deref(),
        Some("bars")
    );
    // A card is never content, whichever way it comes.
    let show = e.project.clone();
    for card in Card::ALL {
        apply_tile(&mut e, &Tile::Card(card), "wall-left");
        assert_eq!(e.project, show, "{card:?}");
    }
    let before = e.project.sources.len();
    apply_tile(&mut e, &Tile::White, "wall-right");
    apply_tile(&mut e, &Tile::White, "logo");
    assert_eq!(e.project.sources.len(), before + 1, "one white, shared");
    apply_tile(&mut e, &Tile::Look(usize::MAX), "wall-left");
    assert_eq!(Filter::default(), Filter::All);
    assert!(format!("{:?}", LibraryState::default()).contains("All"));
}

#[test]
fn a_click_goes_to_the_selection_or_to_the_whole_projector() {
    let mut e = Editor::new(demo_project(), None);
    let canvas = CanvasState::default();
    assert_eq!(targets(&e, &canvas), ["wall-left"]);
    e.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    e.extra_selected = vec!["wall-right".into()];
    assert_eq!(targets(&e, &canvas), ["logo", "wall-right"]);
    let empty = Editor::new(lumap_core::project::Project::default(), None);
    assert!(targets(&empty, &canvas).is_empty());
}

#[test]
fn setup_tool_tile_shows_over_running_show_and_second_click_restores_unchanged() {
    let mut e = Editor::new(demo_project(), None);
    let canvas = CanvasState::default();
    let mut lib = LibraryState::default();
    let before_project = e.project.clone();
    let before_undo = e.history.undo_len();

    press_tile(&mut e, &canvas, &mut lib, Tile::Card(Card::Straight));
    assert!(e.scan_pattern.is_some());
    assert_eq!(e.project, before_project);
    assert_eq!(e.history.undo_len(), before_undo);

    press_tile(&mut e, &canvas, &mut lib, Tile::Card(Card::Straight));
    assert!(e.scan_pattern.is_none());
    assert_eq!(e.project, before_project);
    assert_eq!(e.history.undo_len(), before_undo);
}

#[test]
fn light_white_tile_sets_default_3000k_warmth_and_15pct_soft_edge() {
    let mut e = Editor::new(demo_project(), None);
    apply_tile(&mut e, &Tile::White, "logo");
    let Some(logo) = e.project.surface("logo") else {
        panic!("missing logo surface");
    };
    let src_id = logo.source.clone();
    let Some(settings) = LightSettings::read(&e.project, &src_id) else {
        panic!("missing SolidLightSettings for white light");
    };
    assert!((settings.warmth_k - 3000.0).abs() < 1e-4);
    assert!((settings.soft_edge_pct - 15.0).abs() < 1e-4);
}

#[test]
fn active_tile_is_marked_on_surface_now_and_hidden_strip_preserves_target_content() {
    let mut e = Editor::new(demo_project(), None);
    let canvas = CanvasState::default();
    let mut lib = LibraryState::default();
    e.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    let Some(orig_logo) = e.project.surface("logo").map(|s| s.source.clone()) else {
        panic!("missing logo surface");
    };
    // Press White -> active on logo, second press restores orig_logo even after another edit.
    press_tile(&mut e, &canvas, &mut lib, Tile::White);
    let (active, surf) =
        crate::editor::panels::steps::library_menu::active_tile_for_targets(&e, &["logo".into()]);
    assert_eq!(active, Some(Tile::White));
    assert_eq!(surf.as_deref(), Some("logo"));
    e.edit(|p| p.master = 0.5);
    press_tile(&mut e, &canvas, &mut lib, Tile::White);
    assert_eq!(
        e.project.surface("logo").map(|s| s.source.as_str()),
        Some(orig_logo.as_str())
    );
    assert!((e.project.master - 0.5).abs() < 1e-6);

    // Press HiddenStrip -> attaches strip without overwriting logo's source; press again removes.
    press_tile(&mut e, &canvas, &mut lib, Tile::HiddenStrip);
    assert_eq!(
        e.project.surface("logo").map(|s| s.source.as_str()),
        Some(orig_logo.as_str())
    );
    assert!(lumap_session::room::whole::hidden_strip_for_surface(&e.project, "logo").is_some());
    press_tile(&mut e, &canvas, &mut lib, Tile::HiddenStrip);
    assert!(lumap_session::room::whole::hidden_strip_for_surface(&e.project, "logo").is_none());
}
