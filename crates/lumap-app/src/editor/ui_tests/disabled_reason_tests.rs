//! Every control that can be greyed out says why, when the pointer rests on it. One test walks
//! the editor's own source for a control that is greyed out with no reason given; the others
//! rest the pointer on real greyed-out controls and read what comes up.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::panels::dialogs::{NO_SCAN_TO_INCLUDE, SPOT_NEEDS_A_NAME};
use crate::editor::panels::shell::{NOTHING_TO_REDO, NOTHING_TO_UNDO};
use crate::editor::panels::steps::map::{
    ADD_MENU, CUT_OUT_NEEDS_SURFACE, NEEDS_SCAN as TOOL_NEEDS_SCAN, TOOLS_MENU,
};
use egui_kittest::kittest::NodeT;
use std::path::Path;

/// The two ways a panel greys a control out. Both are method calls on a `Ui`.
const GREYING_CALLS: [&str; 2] = [".add_enabled_ui(", ".add_enabled("];

/// What gives a greyed-out control its reason.
const REASON_CALLS: [&str; 2] = ["on_disabled_hover_text(", "on_disabled_hover_ui("];

/// Files another change is rebuilding right now and gives reasons in itself. Take a file out
/// of this list when its controls say why.
const NOT_YET: [&str; 0] = [];

/// The index of the last byte of the string, comment or character literal starting at `i`,
/// or `None` when none starts there (a lifetime's quote starts none).
fn token_end(b: &[u8], i: usize) -> Option<usize> {
    let last = b.len().saturating_sub(1);
    match (b[i], b.get(i + 1).copied()) {
        (b'"', _) => {
            let mut j = i + 1;
            while j < b.len() {
                match b[j] {
                    b'\\' => j += 2,
                    b'"' => return Some(j),
                    _ => j += 1,
                }
            }
            Some(last)
        }
        (b'/', Some(b'/')) => Some(
            b[i..]
                .iter()
                .position(|&c| c == b'\n')
                .map_or(last, |n| i + n - 1),
        ),
        (b'/', Some(b'*')) => Some(
            b[i + 2..]
                .windows(2)
                .position(|w| w == b"*/")
                .map_or(last, |n| i + 2 + n + 1),
        ),
        // An escaped character: the closing quote is the first one after the escaped byte.
        (b'\'', Some(b'\\')) => b
            .get(i + 3..)?
            .iter()
            .position(|&c| c == b'\'')
            .map(|n| i + 3 + n),
        (b'\'', Some(lead)) => {
            let len = match lead {
                0..=0x7f => 1,
                0x80..=0xdf => 2,
                0xe0..=0xef => 3,
                _ => 4,
            };
            (b.get(i + 1 + len) == Some(&b'\'')).then_some(i + 1 + len)
        }
        _ => None,
    }
}

/// The index of the bracket that closes the one at `open`, strings and comments skipped.
fn close_of(b: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut i = open;
    while i < b.len() {
        if let Some(end) = token_end(b, i) {
            i = end + 1;
            continue;
        }
        match b[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Where the chain of `.field`, `.method(...)` and `?` that starts at `start` ends.
fn chain_end(b: &[u8], start: usize) -> usize {
    let mut end = start;
    loop {
        let mut j = end;
        while b.get(j).is_some_and(u8::is_ascii_whitespace) {
            j += 1;
        }
        if b.get(j) == Some(&b'?') {
            end = j + 1;
            continue;
        }
        let named = b.get(j) == Some(&b'.')
            && b.get(j + 1)
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_');
        if !named {
            return end;
        }
        let mut k = j + 1;
        while b
            .get(k)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            k += 1;
        }
        end = if b.get(k) == Some(&b'(') {
            match close_of(b, k) {
                Some(close) => close + 1,
                None => return b.len(),
            }
        } else {
            k
        };
    }
}

/// The lines of `source` where a control is greyed out and nothing in the same expression (its
/// arguments, closures included, and the calls chained onto it) gives the reason.
fn unexplained(source: &str) -> Vec<usize> {
    let b = source.as_bytes();
    let mut lines = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if let Some(end) = token_end(b, i) {
            i = end + 1;
            continue;
        }
        if let Some(call) = GREYING_CALLS
            .iter()
            .find(|call| b[i..].starts_with(call.as_bytes()))
        {
            let open = i + call.len() - 1;
            let stop = close_of(b, open).map_or(b.len(), |close| chain_end(b, close + 1));
            let expression = &source[i..stop];
            if !REASON_CALLS.iter().any(|r| expression.contains(r)) {
                lines.push(source[..i].matches('\n').count() + 1);
            }
        }
        i += 1;
    }
    lines
}

/// Every Rust file under `dir` that is the editor's own code: no tests.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "ui_tests" {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs")
            && name != "tests.rs"
            && !name.ends_with("_tests.rs")
        {
            out.push(path);
        }
    }
}

#[test]
fn the_walker_tells_a_reason_from_none() {
    // No reason at all, with brackets in a string on the way.
    let bare = "fn f(ui: &mut Ui) {\n    if ui.add_enabled(ok, Button::new(\"Go (now)\")).clicked() {}\n}\n";
    assert_eq!(unexplained(bare), vec![2]);
    // The reason chained on, after the tooltip an enabled control shows.
    let chained = "let r = ui\n    .add_enabled(ok, Button::new(\"Go\"))\n    \
                   .on_hover_text(\"Runs it\")\n    .on_disabled_hover_text(\"Nothing to run\")\n    \
                   .clicked();\n";
    assert!(unexplained(chained).is_empty());
    // A group greyed out as one, each control inside saying why.
    let inside = "ui.add_enabled_ui(ok, |ui| {\n    ui.checkbox(&mut on, \"Focus map\")\n        \
                  .on_disabled_hover_text(\"No focus was measured\");\n});\n";
    assert!(unexplained(inside).is_empty());
    // Or the group saying it once, through the response it returns.
    let group = "ui.add_enabled_ui(ok, |ui| tools(ui))\n    .response\n    \
                 .on_disabled_hover_text(\"Scan first\");\n";
    assert!(unexplained(group).is_empty());
    // A reason given in a later statement is not seen: it has to be on the same expression.
    let later = "let r = ui.add_enabled(ok, w);\nr.on_disabled_hover_text(\"why\");\n";
    assert_eq!(unexplained(later), vec![1]);
    // A comment that mentions the call is not a call, and a lifetime is not a string.
    let quiet =
        "// ui.add_enabled(false, w) would grey it out\nfn f<'a>(s: &'a str) -> char { '(' }\n";
    assert!(unexplained(quiet).is_empty());
}

#[test]
fn every_control_that_can_be_greyed_out_says_why() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    files.sort();
    let mut walked = 0;
    let mut missing = Vec::new();
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        if NOT_YET.contains(&name.as_ref()) {
            continue;
        }
        let source = std::fs::read_to_string(path).unwrap();
        walked += GREYING_CALLS
            .iter()
            .map(|call| source.matches(call).count())
            .sum::<usize>();
        for line in unexplained(&source) {
            missing.push(format!("{}:{line}", path.display()));
        }
    }
    assert!(
        walked > 40,
        "the walk found only {walked} greyed-out controls: is it reading the editor's source?"
    );
    assert!(
        missing.is_empty(),
        "these controls can be greyed out and do not say why (chain \
         .on_disabled_hover_text(\"...\") onto them):\n{}",
        missing.join("\n")
    );
}

/// Rests the pointer on the greyed-out control named `label` and checks `reason` comes up.
fn says_why(h: &mut Harness<'static, LumapApp>, label: &str, reason: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(6);
    assert!(
        h.get_by_label(label).accesskit_node().is_disabled(),
        "{label} should be greyed out here"
    );
    assert_eq!(
        h.query_all_by_label(reason).count(),
        0,
        "the reason is on screen before the pointer is on {label}"
    );
    h.get_by_label(label).hover();
    // Half a second of a still pointer brings a tooltip up; a step is a quarter of one.
    h.run_steps(6);
    assert!(
        h.query_all_by_label(reason).count() >= 1,
        "{label} is greyed out and does not say: {reason}"
    );
}

#[test]
fn a_greyed_out_button_on_the_top_bar_says_why_when_the_pointer_rests_on_it() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.history.clear();
    settle(&mut h);
    says_why(&mut h, "Undo", NOTHING_TO_UNDO);
    says_why(&mut h, "Redo", NOTHING_TO_REDO);
}

#[test]
fn greyed_out_items_in_the_map_menus_say_what_they_wait_for() {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);

    // No surface is selected: a cut-out has nothing to belong to.
    click(&mut h, ADD_MENU);
    says_why(&mut h, "Add cut-out", CUT_OUT_NEEDS_SURFACE);
    click(&mut h, ADD_MENU);
    assert!(h.query_by_label("Add cut-out").is_none());

    // No scan: the tools that work on the wall photo wait for one.
    click(&mut h, TOOLS_MENU);
    says_why(&mut h, "Pick a thing in the photo", TOOL_NEEDS_SCAN);
}

#[test]
fn the_save_spot_dialog_says_why_its_greyed_out_controls_wait() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.open_save_mapping("Desk");
    h.state_mut().panels.mapping_name.clear();
    settle(&mut h);
    // The demo has no scan, and the name was just emptied.
    says_why(
        &mut h,
        "Include camera scans (wall photos & optical alignment maps)",
        NO_SCAN_TO_INCLUDE,
    );
    says_why(&mut h, "Save spot", SPOT_NEEDS_A_NAME);
}

#[test]
fn suggest_blends_waits_for_a_second_placed_projector_and_says_why() {
    use lumap_core::project::Placement;
    const BLENDS_NEED_TWO: &str = "Blends need two projectors that overlap. Add the second one, \
         then choose the display of each here in Rig.";
    // The one-projector demo, as the start page's "One projector only" builds it, with its
    // projector on a display: there is nothing for it to blend into.
    let mut project = demo_project();
    project.name = "One projector demo".into();
    let first = project.outputs[0].clone();
    project.surfaces.retain(|s| s.output == first.id);
    project.outputs = vec![first];
    project.outputs[0].placement = Some(Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    let mut h = harness(Editor::new(project, None));
    workspace(&mut h, "Rig");
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    says_why(&mut h, "Suggest blends", BLENDS_NEED_TWO);

    // A second projector placed beside it gives the button something to do.
    h.state_mut().editor.add_output();
    let second = h.state().editor.project.outputs.len() - 1;
    let x = i32::try_from(h.state().editor.project.outputs[0].width).unwrap() - 200;
    h.state_mut().editor.project.outputs[second].placement = Some(Placement {
        monitor: "DISPLAY2".into(),
        x,
        y: 0,
    });
    h.state_mut().editor.selection = Selection::None;
    settle(&mut h);
    assert!(!h
        .get_by_label("Suggest blends")
        .accesskit_node()
        .is_disabled());
}
