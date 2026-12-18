//! Checks that the app explains its own names from the single canonical `docs/terms.json`
//! list: every N and W term met on a workspace screen has an accessible description, and the
//! Light Bridge tile cannot drift from `docs/terms.json`.

use super::*;
use crate::editor::panels::term_description;
use egui_kittest::kittest::NodeT;
use lumap_core::haptics::LampTile;
use serde::Deserialize;
use std::collections::BTreeMap;

const TERMS_JSON: &str = include_str!("../../../../../docs/terms.json");

#[derive(Deserialize)]
struct TermEntry {
    name: String,
    #[serde(default)]
    also: Vec<String>,
    how: String,
    says: String,
}

fn nw_terms() -> BTreeMap<String, (&'static str, String)> {
    let entries: Vec<TermEntry> = serde_json::from_str(TERMS_JSON).unwrap();
    let mut map = BTreeMap::new();
    for entry in entries {
        if entry.how == "N" || entry.how == "W" {
            let canon = Box::leak(entry.name.clone().into_boxed_str());
            map.insert(
                entry.name.to_ascii_lowercase(),
                (&*canon, entry.says.clone()),
            );
            for alt in entry.also {
                map.insert(alt.to_ascii_lowercase(), (&*canon, entry.says.clone()));
            }
        }
    }
    map
}

fn collect_missing_nw(
    h: &Harness<'static, LumapApp>,
    at: &str,
    terms: &BTreeMap<String, (&'static str, String)>,
    missing: &mut Vec<String>,
) {
    for node in h.root().children_recursive() {
        let ak = node.accesskit_node();
        let Some(label) = ak.label() else {
            continue;
        };
        let key = label.trim().to_ascii_lowercase();
        let Some((canon, _)) = terms.get(&key) else {
            continue;
        };
        let has_desc = ak.description().is_some_and(|d| !d.trim().is_empty());
        if !has_desc {
            missing.push(format!(
                "{at}: {label:?} (canonical {canon:?}, role {:?})",
                ak.role()
            ));
        }
    }
}

#[test]
fn every_workspace_n_and_w_term_label_has_a_description() {
    let _settings = settings_guard();
    let terms = nw_terms();
    let mut h = harness(Editor::new(demo_project(), None));
    let mut missing = Vec::new();

    for tab in ["Rig", "Design", "Ambient", "Interactive", "Perform"] {
        workspace(&mut h, tab);
        h.state_mut().editor.selection = Selection::None;
        settle(&mut h);
        collect_missing_nw(&h, tab, &terms, &mut missing);
    }

    // Rig with a projector selected (Edge blending, Gamma, Contrast, Linear light).
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    settle(&mut h);
    collect_missing_nw(&h, "Rig:left", &terms, &mut missing);

    // Ambient with Light Bridge selected.
    workspace(&mut h, "Ambient");
    click(&mut h, "Light Bridge");
    settle(&mut h);
    collect_missing_nw(&h, "Ambient:LightBridge", &terms, &mut missing);

    // Perform Control tab (Phone remote, MIDI, Camera, OSC).
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    settle(&mut h);
    collect_missing_nw(&h, "Perform:Control", &terms, &mut missing);

    assert!(
        missing.is_empty(),
        "N/W terms on screen without an accessible description:\n{}",
        missing.join("\n")
    );
}

#[test]
fn light_bridge_tile_and_term_list_share_one_canonical_sentence() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Ambient");

    let expected = term_description("Light Bridge")
        .unwrap_or_else(|| panic!("Light Bridge in docs/terms.json"));
    assert_eq!(LampTile::LightBridge.help(), expected);

    let tile = h.get_by_label("Light Bridge");
    assert_eq!(
        tile.accesskit_node().description().as_deref(),
        Some(expected)
    );
}
