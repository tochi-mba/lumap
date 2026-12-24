use super::super::super::super::canvas::CanvasState;
use super::super::content::{apply_tile, press_tile};
use super::super::library_menu::active_tile_for_targets;
use super::*;
use lumap_core::project::demo_project;

const LAMP: Tile = Tile::Light(LightShape::Lamplight);

fn source_of(e: &Editor, surface: &str) -> String {
    e.project.surface(surface).unwrap().source.clone()
}

fn select(e: &mut Editor, surface: &str) {
    e.selection = Selection::Surface {
        id: surface.into(),
        mask: None,
    };
    e.extra_selected.clear();
}

#[test]
fn a_new_light_is_the_light_its_tile_names() {
    for shape in LightShape::OFFERED {
        let mut e = Editor::new(demo_project(), None);
        apply_tile(&mut e, &Tile::Light(shape), "logo");
        let id = source_of(&e, "logo");
        assert_eq!(light_of(&e.project, &id), Some(LightSettings::new(shape)));
        let (on, _) = active_tile_for_targets(&e, &["logo".into()]);
        assert_eq!(on, Some(Tile::Light(shape)), "its tile shows it is on");
    }
}

#[test]
fn a_second_press_takes_it_off_and_a_third_keeps_what_was_set() {
    let mut e = Editor::new(demo_project(), None);
    let (canvas, mut lib) = (CanvasState::default(), LibraryState::default());
    select(&mut e, "logo");
    let before = source_of(&e, "logo");
    press_tile(&mut e, &canvas, &mut lib, LAMP);
    let lamp = source_of(&e, "logo");
    assert!(e.set_param(
        &format!("/source/{lamp}/warmth"),
        ParamValue::Number(2000.0)
    ));
    e.commit();
    press_tile(&mut e, &canvas, &mut lib, LAMP);
    assert_eq!(source_of(&e, "logo"), before, "off again");
    press_tile(&mut e, &canvas, &mut lib, LAMP);
    assert_eq!(source_of(&e, "logo"), lamp, "the same light");
    assert_eq!(light_of(&e.project, &lamp).unwrap().warmth_k, 2000.0);
}

#[test]
fn surfaces_of_different_shapes_get_lights_of_their_own_in_one_step() {
    let mut e = Editor::new(demo_project(), None);
    let steps = e.history.undo_len();
    let surfaces = ["wall-left".to_string(), "logo".to_string()];
    super::super::content::apply_tile_to_surfaces(&mut e, &LAMP, &surfaces);
    assert_eq!(e.history.undo_len(), steps + 1);
    let shape = |sid: &str| {
        lumap_sources::surface_aspect(&e.project, e.project.surface(sid).unwrap()).unwrap()
    };
    let alike = (shape("wall-left") / shape("logo")).ln().abs() < SAME_SHAPE;
    assert_eq!(source_of(&e, "wall-left") == source_of(&e, "logo"), alike);
}

#[test]
fn an_old_light_is_not_a_tile_and_still_has_its_settings() {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "Warmamber".into(),
        kind: SourceKind::Solid {
            color: [1.0, 0.78, 0.5, 1.0],
        },
    });
    LightSettings {
        warmth_k: 2400.0,
        ..LightSettings::default()
    }
    .write(&mut p, "Warmamber");
    p.surface_mut("logo").unwrap().source = "Warmamber".into();
    let e = Editor::new(p, None);
    let (on, _) = active_tile_for_targets(&e, &["logo".into()]);
    assert_eq!(on, Some(Tile::Source("Warmamber".into())));
    assert!(e.get_param("/source/Warmamber/brightness").is_some());
}

#[test]
fn add_to_ambient_makes_a_light_and_not_a_white_rectangle() {
    let mut e = Editor::new(demo_project(), None);
    let put = lumap_session::state::ambient::Put {
        id: String::new(),
        surface: "logo".into(),
        content: lumap_session::state::ambient::Content::Light(LightShape::CandleGlow),
        opacity: None,
        blend: None,
        hours: None,
        sound: None,
    };
    let piece = e.ambient_put(put).unwrap();
    let source = e.project.ambient.piece(&piece).unwrap().source.clone();
    assert_eq!(shape_on(&e.project, &source), Some(LightShape::CandleGlow));
    // The room's light is not the show's: no cue stores it.
    let stored = lumap_core::cues::capture(&e.project);
    assert!(stored.keys().all(|k| !k.contains(&source)), "{stored:?}");
}

#[test]
fn the_search_finds_lights_by_name_and_by_what_they_do() {
    assert_eq!(matching(""), LightShape::OFFERED);
    assert_eq!(matching("candle"), [LightShape::CandleGlow]);
    assert_eq!(matching("flicker"), [LightShape::CandleGlow]);
    assert!(matching("zebra").is_empty());
    assert!(window_light("window").is_some());
}
