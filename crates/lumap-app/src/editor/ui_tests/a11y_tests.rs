//! Every control the editor draws has an accessible name: the kittest suite, `POST /lab/ui`
//! and screen readers all find controls by it. The walk visits each step, each kind of
//! selection and the sections they fold away, and fails on any control without a name.

use super::{click, design_library, design_surfaces, harness, settle, workspace};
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
            audio_reactive: false,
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
    // A mapped fader, so the MIDI card draws a row with its range and its Forget.
    h.state_mut().editor.project.midi.learn(
        lumap_core::midimap::MidiKey::Cc {
            channel: 0,
            controller: 7,
        },
        "/show/master",
        lumap_core::midimap::MidiMode::Fader,
    );
    // A countdown, so its length and message are drawn beside the tick box.
    h.state_mut().editor.project.countdown.enabled = true;
    settle(&mut h);
    let mut found = Vec::new();
    let mut look = |h: &egui_kittest::Harness<'static, crate::editor::LumapApp>, at: &str| {
        for u in unnamed(h) {
            found.push(format!("{at}: {u}"));
        }
    };

    for tab in ["Rig", "Design", "Ambient", "Interactive", "Perform"] {
        workspace(&mut h, tab);
        h.state_mut().editor.selection = Selection::None;
        settle(&mut h);
        look(&h, tab);
    }
    // A projector, with its folded sections open.
    workspace(&mut h, "Rig");
    click(&mut h, "left");
    click(&mut h, "Precise");
    look(&h, "projector");
    // A surface, with Crop and Precise open.
    design_surfaces(&mut h);
    click(&mut h, "wall-left");
    click(&mut h, "Transform");
    click(&mut h, "Crop");
    click(&mut h, "Precise");
    look(&h, "surface");
    // Each kind of content with controls of its own.
    design_library(&mut h);
    for id in ["bars", "plasma", "paint"] {
        h.state_mut().editor.selection = Selection::Source(id.into());
        settle(&mut h);
        look(&h, id);
    }
    // A cue chosen in the Perform workspace, plus both Perform sub-tabs.
    workspace(&mut h, "Perform");
    h.state_mut().editor.selected_cue = Some(0);
    settle(&mut h);
    look(&h, "cue");
    for subtab in ["Show", "Control"] {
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
