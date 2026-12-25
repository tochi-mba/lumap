//! Deleting through the editor's delete edit (the one the Delete key and the tree's Delete use)
//! clears the feature tables kept in `Project::extra`, and one undo brings them back exactly.

use super::*;
use lumap_core::project::demo_project;

/// The demo show with every table in `extra` that names a surface, output or source.
fn editor() -> Editor {
    let mut project = demo_project();
    project.extra = include_str!("../../../lumap-core/src/project/rename_extra_fixture.toml")
        .parse::<toml::Table>()
        .unwrap();
    Editor::new(project, None)
}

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

/// How often `extra` names `id`, as a key, a value or an address's id segment.
fn mentions(e: &Editor, id: &str) -> usize {
    let mut all = Vec::new();
    names(&toml::Value::Table(e.project.extra.clone()), &mut all);
    let segment = format!("/{id}/");
    all.iter()
        .filter(|n| *n == id || n.contains(&segment))
        .count()
}

fn errors(e: &Editor) -> Vec<String> {
    e.project
        .validate()
        .into_iter()
        .filter(|i| i.error)
        .map(|i| i.message)
        .collect()
}

#[test]
fn deleting_a_projector_clears_every_extra_table_and_undoes_in_one_step() {
    let mut e = editor();
    assert!(errors(&e).is_empty(), "{:?}", errors(&e));
    let before = e.project.extra.clone();
    assert!(mentions(&e, "left") >= 6 && mentions(&e, "wall-left") > 10);

    e.selection = Selection::Output("left".into());
    e.delete_selection();
    assert!(e.project.output("left").is_none());
    assert!(
        e.project.surface("wall-left").is_none(),
        "its wall went too"
    );
    for gone in ["left", "wall-left"] {
        assert_eq!(mentions(&e, gone), 0, "extra still names {gone:?}");
    }
    assert!(e.project.extra["tool_stage_results"]
        .as_table()
        .unwrap()
        .is_empty());
    assert_eq!(
        e.project.extra["borrow_colour"]["ring"].as_str(),
        Some("right")
    );
    assert_eq!(
        e.project.extra["surface_zones"]["logo"].as_str(),
        Some("hall"),
        "another wall's entry stays"
    );
    assert!(mentions(&e, "grid") > 0, "no source was touched");
    assert!(errors(&e).is_empty(), "{:?}", errors(&e));

    assert!(e.undo(), "the delete is one undo step");
    assert!(e.project.output("left").is_some());
    assert_eq!(e.project.extra, before, "undo restores the tables exactly");
}

#[test]
fn deleting_a_wall_or_a_source_clears_the_tables_that_named_it() {
    let mut e = editor();
    let before = e.project.extra.clone();
    e.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    e.delete_selection();
    assert_eq!(mentions(&e, "wall-left"), 0);
    assert!(mentions(&e, "logo") > 0, "another wall stays");
    assert!(e.undo());
    assert_eq!(e.project.extra, before);

    // A source no wall shows can be deleted; the tables that drove it let go of it.
    e.selection = Selection::Source("bars".into());
    e.project.surfaces.retain(|s| s.source != "bars");
    e.delete_selection();
    assert!(e.project.source("bars").is_none());
    assert_eq!(mentions(&e, "bars"), 0);
    assert_eq!(
        e.project.extra["borrow_colour_sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
