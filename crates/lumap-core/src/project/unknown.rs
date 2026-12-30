//! What a show file holds that this lumap does not know, and would drop by saving over it.
//!
//! A field at the top of the file that this build does not know is kept ([`Project::extra`]). One
//! further in (a new setting of a surface, from a newer lumap) is read past, and gone with the
//! next save. The file carries no word of which lumap wrote it, and a field left out on
//! purpose looks the same as one never understood, so each value that a load and a save lose is
//! tried: a known field refuses a value of the wrong kind, and one nobody reads takes anything.

use super::Project;
use std::collections::HashMap;
use toml::{Table, Value};

/// How many different kinds of field are tried in one file. A file this lumap wrote has none.
const MOST_TRIES: usize = 200;

/// How many parts are named before "and N more".
const MOST_NAMED: usize = 4;

/// One step down into the file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Key(String),
    At(usize),
}

/// The parts of the show in `text` that a load and a save of this lumap would lose, in words
/// for a sentence (``"`glow` of the surface logo, and 2 more"``). `None` when nothing is lost, or
/// when the file does not open at all (`lumap-session` asks about one too new to open).
#[must_use]
pub fn parts_lost(text: &str) -> Option<String> {
    let doc = super::widget::repair_widget_sources(text);
    let mut doc: Table = toml::from_str(&doc).ok()?;
    super::migrate(&mut doc).ok()?;
    let project: Project = doc.clone().try_into().ok()?;
    let written: Table = toml::from_str(&project.to_toml().ok()?).ok()?;
    // What a save leaves out because it belongs to this computer is not lost: it is asked
    // about and kept here. The fields of that kind are known ones, and this list is the one
    // that sits among the settings kept as they stood, where any value would pass for unknown.
    crate::private_parts::take_safety_list(&mut doc);
    let _ = crate::private_parts::take_shortcut_keys(&mut doc);

    let mut found = Vec::new();
    let mut tried: HashMap<String, bool> = HashMap::new();
    for (key, value) in &doc {
        // Whatever is not known up here is kept whole, so only what is inside is looked at.
        inside(
            &mut vec![Step::Key(key.clone())],
            value,
            written.get(key),
            &mut |path: &[Step]| {
                let kind = kind_of(path, &doc);
                if let Some(unknown) = tried.get(&kind) {
                    return *unknown;
                }
                if tried.len() >= MOST_TRIES {
                    return false;
                }
                let unknown = nobody_reads(path, &doc);
                tried.insert(kind, unknown);
                unknown
            },
            &mut found,
        );
    }
    in_words(&found, &doc)
}

/// Looks through `value`, which is at `path`, for keys that are not in `written` and that
/// `unknown` says nobody reads.
fn inside(
    path: &mut Vec<Step>,
    value: &Value,
    written: Option<&Value>,
    unknown: &mut impl FnMut(&[Step]) -> bool,
    found: &mut Vec<Vec<Step>>,
) {
    if written == Some(value) {
        return;
    }
    match value {
        Value::Table(table) => {
            for (key, child) in table {
                let there = written.and_then(|w| w.get(key));
                path.push(Step::Key(key.clone()));
                if there.is_none() && unknown(path) {
                    found.push(path.clone());
                } else {
                    inside(path, child, there, unknown, found);
                }
                path.pop();
            }
        }
        Value::Array(list) => {
            for (i, child) in list.iter().enumerate() {
                path.push(Step::At(i));
                inside(path, child, written.and_then(|w| w.get(i)), unknown, found);
                path.pop();
            }
        }
        _ => {}
    }
}

/// The same field of every surface (or cue, or film) is tried once: the path without the
/// places in its lists, and the kind of what holds it.
fn kind_of(path: &[Step], doc: &Table) -> String {
    let mut out = String::new();
    let mut at: Option<&Value> = None;
    for step in path {
        let next = match (step, at) {
            (Step::Key(key), None) => doc.get(key),
            (Step::Key(key), Some(v)) => v.get(key),
            (Step::At(i), Some(v)) => v.get(*i),
            (Step::At(_), None) => None,
        };
        match step {
            Step::Key(key) => {
                out.push('/');
                out.push_str(key);
            }
            Step::At(_) => out.push_str("/*"),
        }
        if let Some(kind) = next.and_then(|v| v.get("kind")).and_then(Value::as_str) {
            out.push('=');
            out.push_str(kind);
        }
        at = next;
    }
    out
}

/// True when the show opens whatever stands at `path`: a yes or no, and an empty list.
fn nobody_reads(path: &[Step], doc: &Table) -> bool {
    [Value::Boolean(true), Value::Array(Vec::new())]
        .into_iter()
        .all(|other| {
            let mut doc = doc.clone();
            put(&mut doc, path, other) && doc.try_into::<Project>().is_ok()
        })
}

fn put(doc: &mut Table, path: &[Step], value: Value) -> bool {
    let Some((Step::Key(first), rest)) = path.split_first() else {
        return false;
    };
    let mut slot = doc.get_mut(first);
    for step in rest {
        slot = slot.and_then(|v| match step {
            Step::Key(key) => v.get_mut(key),
            Step::At(i) => v.get_mut(*i),
        });
    }
    slot.is_some_and(|slot| {
        *slot = value;
        true
    })
}

fn in_words(found: &[Vec<Step>], doc: &Table) -> Option<String> {
    if found.is_empty() {
        return None;
    }
    let mut names: Vec<String> = found
        .iter()
        .take(MOST_NAMED)
        .map(|path| named(path, doc))
        .collect();
    if found.len() > MOST_NAMED {
        names.push(format!("and {} more", found.len() - MOST_NAMED));
    }
    Some(names.join(", "))
}

/// One part: its key, and what it belongs to.
fn named(path: &[Step], doc: &Table) -> String {
    let (Some(Step::Key(key)), Some(Step::Key(top))) = (path.last(), path.first()) else {
        return String::new();
    };
    let id = match path.get(1) {
        Some(Step::At(i)) => doc
            .get(top)
            .and_then(|v| v.get(*i))
            .and_then(|v| v.get("id"))
            .and_then(Value::as_str),
        _ => None,
    };
    let of = match (top.as_str(), id) {
        ("surfaces", Some(id)) => format!("the surface {id}"),
        ("outputs", Some(id)) => format!("the projector {id}"),
        ("sources", Some(id)) => format!("the content {id}"),
        ("cues", Some(id)) => format!("the cue {id}"),
        (top, Some(id)) => format!("{id} in {}", top.replace('_', " ")),
        (top, None) => format!("the {} settings", top.replace('_', " ")),
    };
    format!("`{key}` of {of}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    /// The demo show as a table, changed by `f` as a newer lumap would write it.
    fn newer(f: impl FnOnce(&mut Table)) -> String {
        let mut doc: Table = toml::from_str(&demo_project().to_toml().unwrap()).unwrap();
        f(&mut doc);
        toml::to_string(&doc).unwrap()
    }

    fn first<'a>(doc: &'a mut Table, list: &str) -> &'a mut Table {
        doc.get_mut(list)
            .and_then(|l| l.get_mut(0))
            .and_then(Value::as_table_mut)
            .unwrap()
    }

    #[test]
    fn a_show_this_lumap_wrote_loses_nothing() {
        assert_eq!(parts_lost(&demo_project().to_toml().unwrap()), None);
        assert_eq!(
            parts_lost(include_str!(
                "../../../../examples/two-projector-demo.lumap.toml"
            )),
            None
        );
        assert_eq!(parts_lost("not a show"), None);
    }

    #[test]
    fn a_new_field_inside_a_surface_is_named() {
        let text = newer(|doc| {
            first(doc, "surfaces").insert("glow_ring".into(), Value::Float(0.4));
        });
        let id = demo_project().surfaces[0].id.clone();
        assert_eq!(
            parts_lost(&text),
            Some(format!("`glow_ring` of the surface {id}"))
        );
        // A table of its own is one part, not one for each value in it.
        let text = newer(|doc| {
            let mut ring = Table::new();
            ring.insert("width".into(), Value::Integer(3));
            ring.insert("on".into(), Value::Boolean(true));
            first(doc, "outputs").insert("ring".into(), Value::Table(ring));
        });
        let said = parts_lost(&text).unwrap();
        assert!(said.starts_with("`ring` of the projector ") && !said.contains(','));
    }

    #[test]
    fn a_field_at_the_top_is_kept_so_it_is_not_named() {
        let text = newer(|doc| {
            doc.insert("moon_mode".into(), Value::Boolean(true));
        });
        assert_eq!(parts_lost(&text), None);
    }

    #[test]
    fn a_known_value_left_out_because_it_is_the_usual_one_is_not_named() {
        // Every value written out, as a hand-made file may: a save leaves some out again.
        let text = newer(|doc| {
            first(doc, "surfaces").insert("locked".into(), Value::Boolean(false));
            let mut night = Table::new();
            night.insert("enabled".into(), Value::Boolean(false));
            doc.insert("night_mode".into(), Value::Table(night));
        });
        assert_eq!(parts_lost(&text), None);
        // A new one inside a part that is otherwise left out is found all the same.
        let text = newer(|doc| {
            let mut night = Table::new();
            night.insert("enabled".into(), Value::Boolean(false));
            night.insert("owl".into(), Value::Integer(2));
            doc.insert("night_mode".into(), Value::Table(night));
        });
        assert_eq!(
            parts_lost(&text).as_deref(),
            Some("`owl` of the night mode settings")
        );
    }

    #[test]
    fn what_a_save_keeps_on_this_computer_is_not_named() {
        // A show of an older lumap: the token and the safety list leave the file on saving, on
        // purpose, and neither is something this lumap does not know.
        let text = newer(|doc| {
            let mut focus = Table::new();
            focus.insert("enabled".into(), Value::Boolean(true));
            focus.insert(
                "safety_sources".into(),
                Value::Array(vec![Value::String("Smoke alarm".into())]),
            );
            doc.insert("focus".into(), Value::Table(focus));
            let mut target = Table::new();
            target.insert("id".into(), Value::String("ha".into()));
            target.insert("url".into(), Value::String("http://ha.local:8123".into()));
            target.insert("bearer_token".into(), Value::String("SECRET".into()));
            target.insert("is_home_assistant".into(), Value::Boolean(true));
            let mut home = Table::new();
            home.insert("targets".into(), Value::Array(vec![Value::Table(target)]));
            doc.insert("smart_home".into(), Value::Table(home));
        });
        assert_eq!(parts_lost(&text), None);
    }

    #[test]
    fn many_parts_are_counted() {
        let text = newer(|doc| {
            for i in 0..7 {
                first(doc, "surfaces").insert(format!("new_{i}"), Value::Integer(i));
            }
        });
        let said = parts_lost(&text).unwrap();
        assert!(said.ends_with("and 3 more"), "{said}");
        assert_eq!(said.matches('`').count(), 2 * MOST_NAMED);
    }
}
