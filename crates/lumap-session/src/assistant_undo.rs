//! Actor-tagged undo for the Co-Pilot: takes back exactly what the Co-Pilot changed, value by
//! value, and keeps every edit a person made since (a three-way merge of each recorded change
//! against the show as it is now). Lists by id (surfaces, sources, cues, outputs) merge per item.

use super::assistant_bus::AssistantEdit;
use lumap_core::project::Project;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// What an undo did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UndoReport {
    /// Co-Pilot changes taken back.
    pub reverted: usize,
    /// Places a person changed after the Co-Pilot, left as the person made them.
    pub kept: Vec<String>,
}

fn keyed(items: &[Value]) -> bool {
    items.iter().all(|v| v["id"].is_string())
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}

/// Reverts `base -> after` inside `cur` wherever `cur` still holds the Co-Pilot's value.
pub fn revert_value(
    base: &Value,
    after: &Value,
    cur: &mut Value,
    path: &str,
    kept: &mut Vec<String>,
) {
    if base == after {
        return;
    }
    if cur == after {
        *cur = base.clone();
        return;
    }
    match (base, after, cur) {
        (Value::Object(b), Value::Object(a), Value::Object(c)) => {
            revert_object(b, a, c, path, kept);
        }
        (Value::Array(b), Value::Array(a), Value::Array(c))
            if !(b.is_empty() && a.is_empty()) && keyed(b) && keyed(a) && keyed(c) =>
        {
            revert_keyed(b, a, c, path, kept);
        }
        _ => kept.push(path.to_string()),
    }
}

fn revert_object(
    b: &Map<String, Value>,
    a: &Map<String, Value>,
    c: &mut Map<String, Value>,
    path: &str,
    kept: &mut Vec<String>,
) {
    let keys: BTreeSet<String> = b.keys().chain(a.keys()).cloned().collect();
    for k in keys {
        let (bv, av) = (b.get(&k), a.get(&k));
        if bv == av {
            continue;
        }
        let sub = join(path, &k);
        match (bv, av) {
            (None, Some(av)) => {
                if c.get(&k) == Some(av) {
                    c.remove(&k);
                } else if c.contains_key(&k) {
                    kept.push(sub);
                }
            }
            (Some(bv), None) => {
                if c.contains_key(&k) {
                    kept.push(sub);
                } else {
                    c.insert(k, bv.clone());
                }
            }
            (Some(bv), Some(av)) => match c.get_mut(&k) {
                Some(cv) => revert_value(bv, av, cv, &sub, kept),
                None => kept.push(sub),
            },
            (None, None) => {}
        }
    }
}

fn revert_keyed(b: &[Value], a: &[Value], c: &mut Vec<Value>, path: &str, kept: &mut Vec<String>) {
    let id_of = |v: &Value| v["id"].as_str().unwrap_or_default().to_string();
    let find = |arr: &[Value], id: &str| arr.iter().position(|v| v["id"] == id);
    // Items the Co-Pilot added: removed again unless a person changed them since.
    for av in a {
        let id = id_of(av);
        if find(b, &id).is_some() {
            continue;
        }
        if let Some(i) = find(c, &id) {
            if c[i] == *av {
                c.remove(i);
            } else {
                kept.push(format!("{path}[{id}]"));
            }
        }
    }
    // Items it changed or removed.
    for (index, bv) in b.iter().enumerate() {
        let id = id_of(bv);
        let sub = format!("{path}[{id}]");
        match (find(a, &id), find(c, &id)) {
            (None, None) => c.insert(index.min(c.len()), bv.clone()),
            (None, Some(_)) => kept.push(sub),
            (Some(ai), Some(ci)) => revert_value(bv, &a[ai], &mut c[ci], &sub, kept),
            (Some(ai), None) => {
                if a[ai] != *bv {
                    kept.push(sub);
                }
            }
        }
    }
}

/// The show with every recorded Co-Pilot change in `edits` taken back (newest first), keeping
/// whatever a person changed since.
pub fn revert_edits(
    current: &Project,
    edits: &[AssistantEdit],
) -> Result<(Project, UndoReport), String> {
    let mut cur =
        serde_json::to_value(current).map_err(|e| format!("cannot read the show: {e}"))?;
    let mut report = UndoReport::default();
    for edit in edits.iter().rev() {
        let base = serde_json::to_value(&*edit.before).map_err(|e| e.to_string())?;
        let after = serde_json::to_value(&*edit.after).map_err(|e| e.to_string())?;
        let mut kept = Vec::new();
        let was = cur.clone();
        revert_value(&base, &after, &mut cur, "", &mut kept);
        if cur != was {
            report.reverted += 1;
        }
        report.kept.extend(kept);
    }
    report.kept.sort();
    report.kept.dedup();
    let mut project: Project =
        serde_json::from_value(cur).map_err(|e| format!("cannot rebuild the show: {e}"))?;
    // File serialization omits this live state. Undo must keep the current blackout.
    project.blackout = current.blackout;
    Ok((project, report))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn values_and_keyed_lists_merge_three_ways() {
        let base = json!({"a": 1, "b": {"x": 1, "y": 2}, "list": [{"id": "s1", "v": 1}, {"id": "s2", "v": 2}]});
        let after = json!({"a": 2, "b": {"x": 5, "y": 2}, "new": true, "list": [{"id": "s1", "v": 9}, {"id": "s3", "v": 3}]});
        // A person then changed b.y and s3 and added s4.
        let mut cur = json!({"a": 2, "b": {"x": 5, "y": 7}, "new": true, "list": [{"id": "s1", "v": 9}, {"id": "s3", "v": 4}, {"id": "s4", "v": 0}]});
        let mut kept = Vec::new();
        revert_value(&base, &after, &mut cur, "", &mut kept);
        assert_eq!(cur["a"], 1);
        assert_eq!(cur["b"], json!({"x": 1, "y": 7}), "the person's y stays");
        assert!(cur.get("new").is_none());
        let ids: Vec<&str> = cur["list"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            ["s1", "s2", "s3", "s4"],
            "s2 comes back, s3 (edited) and s4 stay"
        );
        assert_eq!(cur["list"][0]["v"], 1);
        assert_eq!(kept, ["list[s3]"]);

        // A scalar the person overwrote is kept and reported.
        let mut cur = json!(5);
        let mut kept = Vec::new();
        revert_value(&json!(1), &json!(2), &mut cur, "x", &mut kept);
        assert_eq!((cur, kept), (json!(5), vec!["x".to_string()]));
    }

    #[test]
    fn copilot_edits_are_undone_and_person_edits_survive() {
        let start = demo_project();
        let mut after = start.clone();
        after.surfaces[0].opacity = 0.25;
        after.master = 0.5;
        let edit = AssistantEdit {
            label: "dim".into(),
            before: Arc::new(start.clone()),
            after: Arc::new(after.clone()),
        };
        let mut now = after.clone();
        now.master = 0.8; // a person took the master after the Co-Pilot
        now.blackout = true;
        let (back, report) = revert_edits(&now, &[edit]).unwrap();
        assert!((back.surfaces[0].opacity - start.surfaces[0].opacity).abs() < 1e-9);
        assert!((back.master - 0.8).abs() < 1e-9);
        assert!(back.blackout);
        assert_eq!(report.reverted, 1);
        assert_eq!(report.kept, ["master"]);
    }
}
