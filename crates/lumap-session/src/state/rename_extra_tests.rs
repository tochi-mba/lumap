//! Renaming through the editor's rename edit (the one the inspector's name field uses) reaches
//! the feature tables kept in `Project::extra`.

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
fn rename_reaches_every_extra_table_and_undoes_in_one_step() {
    let mut e = editor();
    assert!(errors(&e).is_empty(), "{:?}", errors(&e));
    let walls = mentions(&e, "wall-left");
    let outputs = mentions(&e, "left");
    let sources = mentions(&e, "grid");
    assert!(walls > 10 && outputs >= 6 && sources >= 10);

    e.rename("wall-left", "front").unwrap();
    e.rename("left", "stage-left").unwrap();
    e.rename("grid", "lattice").unwrap();

    for old in ["wall-left", "left", "grid"] {
        assert_eq!(mentions(&e, old), 0, "extra still names {old:?}");
    }
    assert_eq!(mentions(&e, "front"), walls);
    assert_eq!(mentions(&e, "stage-left"), outputs);
    assert_eq!(mentions(&e, "lattice"), sources);
    assert_eq!(
        e.project.extra["surface_zones"]["front"].as_str(),
        Some("kitchen")
    );
    assert!(e.project.extra["solid_light"].get("lattice").is_some());
    assert!(e.project.extra["tool_stage_results"]
        .get("stage-left")
        .is_some());
    assert!(errors(&e).is_empty(), "{:?}", errors(&e));

    assert!(e.undo(), "the source rename is one undo step");
    assert_eq!(mentions(&e, "grid"), sources);
    assert_eq!(mentions(&e, "lattice"), 0);
}
