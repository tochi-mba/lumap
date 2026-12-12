//! Every control the editor draws has an accessible name: the kittest suite, `POST /lab/ui`
//! and screen readers all find controls by it. The walk visits each step, each kind of
//! selection and the sections they fold away, and fails on any control without a name.

use super::{click, harness, settle, step};
use crate::editor::{Editor, Selection};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use lumap_core::project::{demo_project, GeneratorKind, SourceKind};

/// Roles a person clicks, types into or drags.
const INTERACTIVE: &[Role] = &[
    Role::Button,
    Role::CheckBox,
    Role::ComboBox,
    Role::Slider,
    Role::SpinButton,
    Role::TextInput,
    Role::MenuItem,
    Role::ColorWell,
    Role::Tab,
    Role::RadioButton,
    Role::Switch,
];

/// The controls on screen now that have no accessible name, as `role @ rect`.
pub(super) fn unnamed(h: &egui_kittest::Harness<'static, crate::editor::LumapApp>) -> Vec<String> {
    h.root()
        .children_recursive()
        .filter(|n| INTERACTIVE.contains(&n.accesskit_node().role()))
        .filter(|n| {
            n.accesskit_node()
                .label()
                .is_none_or(|l| l.trim().is_empty())
        })
        .map(|n| format!("{:?} @ {:?}", n.accesskit_node().role(), n.rect()))
        .collect()
}

#[test]
fn every_control_has_a_name() {
    let mut project = demo_project();
    project.sources.push(lumap_core::project::Source {
        id: "plasma".into(),
        kind: SourceKind::Generator {
            pattern: GeneratorKind::Plasma,
            speed: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
        },
    });
    project.sources.push(lumap_core::project::Source {
        id: "paint".into(),
        kind: SourceKind::Solid {
            color: [1.0, 0.5, 0.0, 1.0],
        },
    });
    let mut h = harness(Editor::new(project, None));
    h.state_mut().editor.store_cue("one", 1.0);
    settle(&mut h);
    let mut found = Vec::new();
    let mut look = |h: &egui_kittest::Harness<'static, crate::editor::LumapApp>, at: &str| {
        for u in unnamed(h) {
            found.push(format!("{at}: {u}"));
        }
    };

    for tab in ["1 Setup", "2 Map", "3 Content", "4 Show"] {
        step(&mut h, tab);
        h.state_mut().editor.selection = Selection::None;
        settle(&mut h);
        look(&h, tab);
    }
    // A projector, with its folded sections open.
    step(&mut h, "1 Setup");
    click(&mut h, "left");
    click(&mut h, "Precise");
    look(&h, "projector");
    // A surface, with Crop and Precise open.
    step(&mut h, "2 Map");
    click(&mut h, "wall-left");
    click(&mut h, "Crop");
    click(&mut h, "Precise");
    look(&h, "surface");
    // Each kind of content with controls of its own.
    step(&mut h, "3 Content");
    for id in ["bars", "plasma", "paint"] {
        h.state_mut().editor.selection = Selection::Source(id.into());
        settle(&mut h);
        look(&h, id);
    }
    // A cue chosen in the list, plus all Step 4 sub-tabs.
    step(&mut h, "4 Show");
    h.state_mut().editor.selected_cue = Some(0);
    settle(&mut h);
    look(&h, "cue");
    for subtab in ["Show", "Room", "Interactive", "Control"] {
        click(&mut h, subtab);
        h.state_mut().editor.selection = Selection::None;
        settle(&mut h);
        look(&h, subtab);
    }

    // Command palette and Settings modals.
    h.state_mut().panels.palette.open_fresh();
    settle(&mut h);
    look(&h, "palette");
    h.state_mut().panels.palette.open = false;
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    look(&h, "settings");
    h.state_mut().panels.settings_open = false;

    // Show Mode operator deck.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    look(&h, "show_mode");

    assert!(
        found.is_empty(),
        "controls without an accessible name (label them with labelled_by, \
         ComboBox::from_label or a widget_info):\n{}",
        found.join("\n")
    );
}
