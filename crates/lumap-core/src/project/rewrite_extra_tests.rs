use super::*;
use crate::cues::Cue;
use crate::geom::Vec2;
use crate::illusion::IllusionViewpoint;

/// The demo show with a cue, a camera zone, a viewpoint and every table in `extra` that names
/// an id (see `rename_extra_fixture.toml`).
pub(super) fn every_reference_show() -> Project {
    let mut p = demo_project();
    p.extra = include_str!("rename_extra_fixture.toml")
        .parse::<toml::Table>()
        .unwrap();
    p.viewpoints.push(IllusionViewpoint {
        id: "sofa".into(),
        name: "Sofa".into(),
        pairs: vec![
            ([0.0, 0.0], [0.1, 0.1]),
            ([1.0, 0.0], [0.9, 0.1]),
            ([1.0, 1.0], [0.9, 0.9]),
            ([0.0, 1.0], [0.1, 0.9]),
        ],
        white_ref: None,
        black_ref: None,
        camera_id: None,
        azimuth_deg: None,
    });
    p.camera.zones.push(Zone::rect(
        "doorway",
        Vec2::new(0.1, 0.1),
        Vec2::new(0.4, 0.4),
    ));
    let values = crate::cues::capture(&p);
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: "intro".into(),
        name: "Intro".into(),
        fade_seconds: 1.0,
        follow_seconds: None,
        values,
    });
    p
}

/// Every key and string in `v`, at any depth.
fn names(v: &toml::Value, out: &mut Vec<String>) {
    match v {
        toml::Value::String(s) => out.push(s.clone()),
        toml::Value::Array(items) => items.iter().for_each(|i| names(i, out)),
        toml::Value::Table(t) => {
            for (k, v) in t {
                out.push(k.clone());
                names(v, out);
            }
        }
        _ => {}
    }
}

fn extra_names(p: &Project) -> Vec<String> {
    let mut out = Vec::new();
    names(&toml::Value::Table(p.extra.clone()), &mut out);
    out
}

/// No key or string in `extra` names `id`, alone or as the id segment of an address.
pub(super) fn assert_gone(p: &Project, id: &str) {
    let segment = format!("/{id}/");
    for name in extra_names(p) {
        assert!(name != id, "extra still names {id:?}");
        assert!(!name.contains(&segment), "{name:?} still names {id:?}");
    }
}

fn count(p: &Project, id: &str) -> usize {
    extra_names(p).iter().filter(|n| *n == id).count()
}

pub(super) fn errors(p: &Project) -> Vec<String> {
    p.validate()
        .into_iter()
        .filter(|i| i.error)
        .map(|i| i.message)
        .collect()
}

pub(super) fn at<'a>(p: &'a Project, path: &[&str]) -> &'a toml::Value {
    let mut v = p.extra.get(path[0]).unwrap();
    for key in &path[1..] {
        v = match key.parse::<usize>() {
            Ok(i) => &v.as_array().unwrap()[i],
            Err(_) => v.get(*key).unwrap(),
        };
    }
    v
}

pub(super) fn s<'a>(p: &'a Project, path: &[&str]) -> &'a str {
    at(p, path).as_str().unwrap()
}

#[test]
fn renaming_a_surface_reaches_every_extra_table() {
    let mut p = every_reference_show();
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    let before = count(&p, "wall-left");
    assert_eq!(before, 16, "the fixture names wall-left 16 times");
    p.rename_surface("wall-left", "front").unwrap();
    assert_gone(&p, "wall-left");
    assert_eq!(count(&p, "front"), before);
    assert_eq!(s(&p, &["cast_rules", "rules", "0", "surface_id"]), "front");
    assert_eq!(s(&p, &["cast_rules", "rules", "1", "surface_id"]), "logo");
    assert_eq!(
        s(&p, &["bedside_dock", "path_light", "surfaces", "0"]),
        "front"
    );
    assert_eq!(s(&p, &["sketchpad", "allowed_surfaces", "1"]), "logo");
    assert_eq!(s(&p, &["sketchpad", "strokes", "0", "surface_id"]), "front");
    assert_eq!(
        s(&p, &["wall_buttons", "buttons", "0", "action", "surface"]),
        "front"
    );
    assert_eq!(
        s(&p, &["wall_buttons", "buttons", "4", "action", "address"]),
        "/surface/front/opacity"
    );
    assert_eq!(s(&p, &["borrow_colour", "ring", "surface"]), "front");
    assert_eq!(s(&p, &["surface_zones", "front"]), "kitchen");
    assert_eq!(s(&p, &["surface_zones", "logo"]), "hall");
    assert_eq!(s(&p, &["soundboard_loops", "0", "surface_id"]), "front");
    assert_eq!(s(&p, &["snow_dome", "grid", "object"]), "front");
    let atmosphere = ["custom_atmospheres", "0"];
    assert_eq!(
        s(&p, &[atmosphere, ["follower_pins", "slot-1"]].concat()),
        "front"
    );
    assert_eq!(
        s(&p, &[atmosphere, ["follower_pins", "slot-2"]].concat()),
        "logo"
    );
    let piece = ["custom_atmospheres", "0", "pieces", "0", "surface"];
    assert_eq!(s(&p, &piece), "front");
    let change = [
        "rules_held",
        "holds",
        "0",
        "changes",
        "0",
        "target",
        "surface",
    ];
    assert_eq!(s(&p, &change), "front");
    let held_piece = [
        "rules_held",
        "holds",
        "0",
        "changes",
        "2",
        "before",
        "snapshot",
        "ambient",
        "pieces",
        "0",
        "surface",
    ];
    assert_eq!(s(&p, &held_piece), "front");
    assert_eq!(count(&p, "grid"), 10, "no source changed");
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn renaming_a_source_reaches_every_extra_table() {
    let mut p = every_reference_show();
    p.rename_source("grid", "lattice").unwrap();
    assert_gone(&p, "grid");
    assert_eq!(s(&p, &["borrow_colour_sources", "0"]), "lattice");
    assert_eq!(s(&p, &["borrow_colour_sources", "1"]), "bars");
    assert_eq!(s(&p, &["last_light_sources", "0"]), "lattice");
    for key in ["solid_light", "hidden_strip_lights", "snow_dome"] {
        assert!(at(&p, &[key]).get("lattice").is_some(), "{key}");
    }
    assert_eq!(s(&p, &["snow_dome", "lattice", "object"]), "wall-left");
    assert_eq!(
        s(&p, &["wall_buttons", "buttons", "6", "action", "address"]),
        "/source/lattice/speed"
    );
    let piece = ["custom_atmospheres", "0", "pieces", "0"];
    assert_eq!(s(&p, &[&piece[..], &["source"][..]].concat()), "lattice");
    assert_eq!(
        s(&p, &[&piece[..], &["layers", "0", "source"][..]].concat()),
        "lattice"
    );
    assert_eq!(
        s(&p, &[&piece[..], &["layers", "1", "source"][..]].concat()),
        "bars"
    );
    assert_eq!(
        s(
            &p,
            &["custom_atmospheres", "0", "owned_sources", "0", "content"]
        ),
        "lattice"
    );
    let snapshot = [
        "rules_held",
        "holds",
        "0",
        "changes",
        "2",
        "before",
        "snapshot",
    ];
    assert_eq!(
        s(
            &p,
            &[&snapshot[..], &["ambient", "pieces", "0", "source"][..]].concat()
        ),
        "lattice"
    );
    assert_eq!(
        s(
            &p,
            &[&snapshot[..], &["owned_sources", "0", "content"][..]].concat()
        ),
        "lattice"
    );
    assert_eq!(count(&p, "wall-left"), 16, "no surface changed");
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn renaming_an_output_reaches_every_extra_table() {
    let mut p = every_reference_show();
    p.rename_output("left", "stage-left").unwrap();
    assert_gone(&p, "left");
    assert!(at(&p, &["tool_stage_results"]).get("stage-left").is_some());
    for i in ["1", "2", "3"] {
        assert_eq!(
            s(
                &p,
                &["custom_atmospheres", "0", "owned_sources", i, "projector"]
            ),
            "stage-left"
        );
    }
    assert_eq!(
        s(&p, &["wall_buttons", "buttons", "5", "action", "address"]),
        "/output/stage-left/brightness"
    );
    assert_eq!(
        s(
            &p,
            &[
                "rules_held",
                "holds",
                "0",
                "changes",
                "1",
                "target",
                "address"
            ]
        ),
        "/output/stage-left/gamma"
    );
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn renaming_a_cue_zone_or_viewpoint_reaches_every_extra_table() {
    let mut p = every_reference_show();
    p.rename_cue("intro", "opening").unwrap();
    assert_gone(&p, "intro");
    assert_eq!(
        s(&p, &["wall_buttons", "buttons", "3", "action", "cue"]),
        "opening"
    );
    assert_eq!(
        s(&p, &["wall_buttons", "buttons", "7", "action", "address"]),
        "/cue/opening/fade"
    );
    assert_eq!(s(&p, &["room_shortcuts", "0", "target", "id"]), "opening");
    assert_eq!(
        s(&p, &["rules_held", "holds", "1", "trigger", "cue"]),
        "opening"
    );

    p.rename_zone("doorway", "porch").unwrap();
    assert_gone(&p, "doorway");
    assert_eq!(
        s(&p, &["rules_held", "holds", "0", "trigger", "zone"]),
        "porch"
    );

    p.rename_viewpoint("sofa", "armchair").unwrap();
    assert_gone(&p, "sofa");
    assert_eq!(
        s(
            &p,
            &["custom_atmospheres", "0", "owned_sources", "4", "viewpoint"]
        ),
        "armchair"
    );
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn a_renamed_entry_wins_over_a_leftover_one_and_survives_save() {
    let mut p = every_reference_show();
    p.extra
        .get_mut("surface_zones")
        .and_then(toml::Value::as_table_mut)
        .unwrap()
        .insert("front".into(), toml::Value::String("old".into()));
    p.rename_surface("wall-left", "front").unwrap();
    assert_eq!(s(&p, &["surface_zones", "front"]), "kitchen");
    let saved = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(saved.extra, p.extra);
}

/// Every table of `extra` in a shape the walk does not expect (shared with the delete tests).
pub(super) const ODD_SHAPES: &str = r#"
        borrow_colour_sources = "grid"
        last_light_sources = [1, "grid"]
        cast_rules = "grid"
        surface_zones = 3
        soundboard_loops = [7, { surface_id = 2 }]
        snow_dome = { mug = "wall-left", other = { object = "logo" } }
        tool_stage_results = []
        room_shortcuts = [{ id = "x", target = "cue_go" }]
        custom_atmospheres = [{ id = "a", follower_pins = [] }]
        bedside_dock = { path_light = "wall-left" }
        sketchpad = { allowed_surfaces = "wall-left" }
        borrow_colour = { ring = "right" }
        future_table = { surface_id = "wall-left", source = "grid" }

        [wall_buttons]
        buttons = [{ id = "b", surface_id = "logo", action = "show_surface" }, { action = { surface = "wall-left" } }]

        [rules_held]
        holds = [{ trigger = "cue_go", changes = [{ target = "param" }, { target = { address = 5, kind = "param" } }] }]
    "#;

#[test]
fn tables_of_an_unexpected_shape_are_left_alone() {
    let mut p = demo_project();
    p.extra = ODD_SHAPES.parse::<toml::Table>().unwrap();
    let mut expected = p.extra.clone();
    p.rename_surface("wall-left", "front").unwrap();
    p.rename_source("grid", "lattice").unwrap();
    p.rename_output("left", "stage-left").unwrap();
    // The one entry of the right shape among them is the only change.
    expected
        .get_mut("last_light_sources")
        .and_then(toml::Value::as_array_mut)
        .unwrap()[1] = toml::Value::String("lattice".into());
    assert_eq!(p.extra, expected);
}

#[test]
fn a_rename_that_fails_changes_no_extra_table() {
    let mut p = every_reference_show();
    let before = p.extra.clone();
    assert!(p.rename_surface("wall-left", "logo").is_err());
    assert!(p.rename_surface("nowhere", "front").is_err());
    assert!(p.rename_source("grid", "bad id").is_err());
    p.rename_surface("wall-left", "wall-left").unwrap();
    assert_eq!(p.extra, before);
}
