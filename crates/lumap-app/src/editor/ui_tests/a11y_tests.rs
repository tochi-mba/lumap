//! Every control the editor draws has an accessible name: the kittest suite, `POST /lab/ui`
//! and screen readers all find controls by it. The walk visits each step, each kind of
//! selection and the sections they fold away, and fails on any control without a name.

use super::{click, design_library, design_surfaces, harness, settle, workspace};
use crate::editor::{Editor, Selection};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use lumap_core::project::{demo_project, GeneratorKind, SourceKind};

/// Roles a person clicks, types into or drags.
pub(super) const INTERACTIVE: &[Role] = &[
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
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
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

/// How many kinds of content there are. A new [`SourceKind`] fails to compile in [`slot`]
/// until it is given a slot here and a sample in [`one_of_each_kind`].
const KINDS: usize = 23;

/// Each kind's place in [`one_of_each_kind`]: an exhaustive match, so no kind is forgotten.
fn slot(kind: &SourceKind) -> usize {
    match kind {
        SourceKind::TestPattern { .. } => 0,
        SourceKind::Solid { .. } => 1,
        SourceKind::Image { .. } => 2,
        SourceKind::Spout { .. } => 3,
        SourceKind::Video { .. } => 4,
        SourceKind::Sequence { .. } => 5,
        SourceKind::Camera { .. } => 6,
        SourceKind::Room { .. } => 7,
        SourceKind::Paint { .. } => 8,
        SourceKind::RoomView { .. } => 9,
        SourceKind::RoomEdges { .. } => 10,
        SourceKind::Generator { .. } => 11,
        SourceKind::Clock { .. } => 12,
        SourceKind::Notifications { .. } => 13,
        SourceKind::NoticeGlow { .. } => 14,
        SourceKind::DeviceStatus(_) => 15,
        SourceKind::NowPlaying(_) => 16,
        SourceKind::Pet(_) => 17,
        SourceKind::Illusion(_) => 18,
        SourceKind::Widget(_) => 19,
        SourceKind::Screen(_) => 20,
        SourceKind::Turns(_) => 21,
        SourceKind::BringToLife(_) => 22,
    }
}

/// One source of every kind, on the demo project's `left` projector and `bars` pattern. Files
/// that do not exist are fine: the inspector draws its controls either way.
pub(super) fn one_of_each_kind() -> Vec<SourceKind> {
    use lumap_core::project::{
        BannerLook, BannerStyle, Brush, ClockFace, DeviceStatus, NowPlaying, PaintInput,
        PictureFrame, Playback, RoomEffect, RoomTuning, TestPattern, WidgetConfig,
        NOTICE_IMAGE_PEAK,
    };
    vec![
        SourceKind::TestPattern {
            pattern: TestPattern::Grid,
        },
        SourceKind::Solid {
            color: [1.0, 0.5, 0.0, 1.0],
        },
        SourceKind::Image {
            path: "missing.png".into(),
        },
        SourceKind::Spout {
            sender: String::new(),
        },
        SourceKind::Video {
            path: "missing.mp4".into(),
            playback: Playback::default(),
        },
        SourceKind::Sequence {
            path: "missing-frames".into(),
            fps: 24.0,
            playback: Playback::default(),
        },
        SourceKind::Camera {
            device: String::new(),
        },
        SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::ALL[0],
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        },
        SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::default(),
            brush: Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        },
        SourceKind::RoomView {
            content: "bars".into(),
        },
        SourceKind::RoomEdges {
            projector: "left".into(),
            color: [1.0; 4],
            speed: 1.0,
        },
        SourceKind::Generator {
            pattern: GeneratorKind::Plasma,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
        SourceKind::Clock {
            face: ClockFace::default(),
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        },
        SourceKind::Notifications {
            speed: 2.5,
            color: [1.0; 4],
            passes: 2,
            wide: 4.0,
            images: true,
            image_peak: NOTICE_IMAGE_PEAK,
            picture: PictureFrame::default(),
            banner: BannerLook::default(),
        },
        SourceKind::NoticeGlow {
            color: [1.0, 0.7, 0.3, 1.0],
            peak: 0.6,
            speed: 2.5,
            passes: 2,
            wide: 4.0,
            images: true,
            style: BannerStyle::default(),
        },
        SourceKind::DeviceStatus(DeviceStatus::default()),
        SourceKind::NowPlaying(NowPlaying::default()),
        SourceKind::Pet(lumap_core::pet::PetConfig::default()),
        SourceKind::Illusion(lumap_core::illusion::IllusionConfig::default()),
        SourceKind::Widget(WidgetConfig::default()),
        SourceKind::Screen(lumap_core::project::ScreenShare::default()),
        SourceKind::Turns(lumap_core::project::Turns::new(
            vec!["bars".into(), "grid".into()],
            8.0,
            0.0,
        )),
        SourceKind::BringToLife(lumap_core::project::BringToLife::default()),
    ]
}

#[test]
fn the_sample_list_holds_every_kind_of_content_once() {
    let mut slots: Vec<usize> = one_of_each_kind().iter().map(slot).collect();
    slots.sort_unstable();
    assert_eq!(slots, (0..KINDS).collect::<Vec<_>>());
}

#[test]
fn every_kind_of_contents_inspector_names_its_controls() {
    use lumap_core::project::{WidgetConfig, WidgetKind};
    let mut h = harness(Editor::new(demo_project(), None));
    design_library(&mut h);
    let mut found = Vec::new();
    // Every kind, then every widget, whose inspectors differ by widget kind.
    let widgets = WidgetKind::ALL
        .iter()
        .map(|k| SourceKind::Widget(WidgetConfig::preset(*k)));
    for kind in one_of_each_kind().into_iter().chain(widgets) {
        let what = kind.label();
        let id = h.state_mut().editor.add_source(kind);
        h.state_mut().editor.selection = Selection::Source(id.clone());
        settle(&mut h);
        assert!(
            h.query_all_by_label(&format!("Content {id}"))
                .next()
                .is_some(),
            "the inspector of {id} ({what}) is not on screen"
        );
        for u in unnamed(&h) {
            found.push(format!("{id} ({what}): {u}"));
        }
    }
    assert!(
        found.is_empty(),
        "controls without an accessible name:\n{}",
        found.join("\n")
    );
}

#[test]
fn every_dialog_names_its_controls() {
    let _settings = super::settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    settle(&mut h);
    let mut found = Vec::new();
    let mut look = |h: &egui_kittest::Harness<'static, crate::editor::LumapApp>, at: &str| {
        for u in unnamed(h) {
            found.push(format!("{at}: {u}"));
        }
    };

    // Recover autosave.
    h.state_mut().editor.recovery = Some(super::config_dir().join("missing.autosave.lumap"));
    settle(&mut h);
    look(&h, "recover autosave");
    h.state_mut().editor.recovery = None;
    // Unsaved changes.
    h.state_mut().editor.dirty = true;
    h.state_mut().request(crate::editor::Pending::Close);
    settle(&mut h);
    look(&h, "unsaved changes");
    h.state_mut().editor.pending = None;
    h.state_mut().editor.dirty = false;
    // Keyboard shortcuts.
    h.state_mut().panels.help = true;
    settle(&mut h);
    look(&h, "keyboard shortcuts");
    h.state_mut().panels.help = false;
    // Save room spot.
    h.state_mut().panels.save_mapping_open = true;
    settle(&mut h);
    look(&h, "save room spot");
    h.state_mut().panels.save_mapping_open = false;
    // The game kit.
    h.state_mut().panels.game_kit = Some(lumap_session::stage_kit::KitPacks::ALL);
    settle(&mut h);
    look(&h, "game kit");
    h.state_mut().panels.game_kit = None;
    // The check before going live.
    h.state_mut().panels.golive = true;
    settle(&mut h);
    look(&h, "go live check");
    h.state_mut().panels.golive = false;
    // The projector moved: its banner, then the Redesign wizard.
    h.state_mut().live.moved_alert = Some(crate::editor::follow::MovedAlert {
        projector: "left".into(),
        dx_proj: 60.0,
        dy_proj: 0.0,
        px: 60.0,
        missing_faces: Vec::new(),
        stopped_pieces: Vec::new(),
        proposals: Vec::new(),
        wizard_open: false,
    });
    settle(&mut h);
    look(&h, "projector moved");
    if let Some(alert) = h.state_mut().live.moved_alert.as_mut() {
        alert.wizard_open = true;
    }
    settle(&mut h);
    look(&h, "redesign wizard");
    h.state_mut().live.moved_alert = None;
    settle(&mut h);
    // Scanning the room, last: it keeps running until the harness is dropped.
    h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    assert!(h
        .state_mut()
        .start_scan(
            crate::editor::scan::Kind::Full,
            Some("left"),
            std::time::Instant::now()
        )
        .is_ok());
    h.run_steps(5);
    look(&h, "scan");

    assert!(
        found.is_empty(),
        "controls without an accessible name:\n{}",
        found.join("\n")
    );
}
