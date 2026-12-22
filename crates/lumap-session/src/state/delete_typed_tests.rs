//! Deleting through the editor's delete edits takes the id out of the typed places that named
//! it (cue values, MIDI and camera mappings, rules, the companion, illusions), so the show still
//! validates; one undo brings the whole project back exactly.

use super::*;
use lumap_core::cammap::{CamKey, CamMapping, Gesture};
use lumap_core::cues::Cue;
use lumap_core::illusion::{IllusionConfig, IllusionViewpoint};
use lumap_core::midimap::{Follow, MidiKey, MidiMapping, MidiMode};
use lumap_core::project::{demo_project, Project, RoomEffect, RoomTuning};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};

fn midi(note: u8, address: &str) -> MidiMapping {
    MidiMapping {
        key: MidiKey::Note { channel: 0, note },
        address: address.into(),
        mode: MidiMode::Fader,
        min: 0.0,
        max: 1.0,
        follow: Follow::default(),
    }
}

/// The demo show with a cue that captured every value, controllers, a rule, the companion and
/// an illusion naming its walls, projectors, a spare source and a viewpoint.
fn project() -> Project {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "spare".into(),
        kind: SourceKind::TestPattern {
            pattern: TestPattern::Bars,
        },
    });
    p.sources.push(Source {
        id: "snow".into(),
        kind: SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::Snow,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        },
    });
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
    p.sources.push(Source {
        id: "globe".into(),
        kind: SourceKind::Illusion(IllusionConfig {
            viewpoint: "sofa".into(),
            ..IllusionConfig::default()
        }),
    });
    let mut values = lumap_core::cues::capture(&p);
    values.insert("/source/spare/speed".into(), ParamValue::Number(1.0));
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: "intro".into(),
        name: "Intro".into(),
        fade_seconds: 1.0,
        follow_seconds: None,
        values,
    });
    p.midi.mappings = vec![
        midi(1, "/surface/wall-left/opacity"),
        midi(2, "/output/left/brightness"),
        midi(3, "/source/spare/speed"),
        midi(4, "/surface/logo/opacity"),
    ];
    p.camera.map.mappings.push(CamMapping {
        key: CamKey::Gesture {
            gesture: Gesture::OpenPalm,
        },
        address: "/surface/wall-left/opacity".into(),
        mode: MidiMode::Fader,
        min: 0.0,
        max: 1.0,
    });
    p.rules.push(Rule {
        id: "welcome".into(),
        name: "Welcome".into(),
        enabled: true,
        trigger: RuleTrigger::RoomActive,
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![
            RuleAction::ShowSurface {
                surface: "wall-left".into(),
                visible: true,
            },
            RuleAction::Param {
                address: "/output/left/gamma".into(),
                value: ParamValue::Number(2.0),
            },
            RuleAction::FlashSurface {
                surface: "logo".into(),
                rgb: [255, 0, 0],
                duration_ms: 500,
            },
        ],
        cooldown_seconds: 1.0,
    });
    p.companion.enabled = true;
    p.companion.projector = "left".into();
    p.companion.allowed_surfaces = vec!["wall-left".into(), "logo".into()];
    p
}

fn errors(e: &Editor) -> Vec<String> {
    e.project
        .validate()
        .into_iter()
        .filter(|i| i.error)
        .map(|i| i.message)
        .collect()
}

/// Every stored address, rule target and companion setting that names `id`.
fn named(e: &Editor, id: &str) -> Vec<String> {
    let p = &e.project;
    let segment = format!("/{id}/");
    let mut out: Vec<String> = p
        .cues
        .iter()
        .flat_map(|c| c.values.keys().cloned())
        .collect();
    out.extend(p.midi.mappings.iter().map(|m| m.address.clone()));
    out.extend(p.camera.map.mappings.iter().map(|m| m.address.clone()));
    for r in &p.rules {
        for a in &r.actions {
            match a {
                RuleAction::ShowSurface { surface, .. }
                | RuleAction::FlashSurface { surface, .. } => {
                    out.push(surface.clone());
                }
                RuleAction::Param { address, .. } => out.push(address.clone()),
                _ => {}
            }
        }
    }
    out.extend(p.companion.allowed_surfaces.iter().cloned());
    out.push(p.companion.projector.clone());
    out.into_iter()
        .filter(|n| n == id || n.contains(&segment))
        .collect()
}

/// Deletes what `select` picks with the real delete edit, checks the show still validates and
/// names nothing of `gone`, then that one undo restores it exactly.
fn delete_and_undo(select: impl FnOnce(&mut Editor), gone: &[&str]) -> Editor {
    let mut e = Editor::new(project(), None);
    assert!(errors(&e).is_empty(), "{:?}", errors(&e));
    let before = e.project.clone();
    select(&mut e);
    e.delete_selection();
    assert!(errors(&e).is_empty(), "{:?}", errors(&e));
    for id in gone {
        assert!(named(&e, id).is_empty(), "{id}: {:?}", named(&e, id));
    }
    let after = e.project.clone();
    assert!(e.undo(), "the delete is one undo step");
    assert_eq!(e.project, before, "undo restores the project exactly");
    e.project = after;
    e
}

#[test]
fn deleting_a_wall_clears_cues_controllers_rules_and_the_companion() {
    let e = delete_and_undo(
        |e| {
            e.selection = Selection::Surface {
                id: "wall-left".into(),
                mask: None,
            };
        },
        &["wall-left"],
    );
    assert_eq!(
        e.project.rules[0].actions.len(),
        2,
        "the rule keeps its other actions"
    );
    assert_eq!(e.project.companion.allowed_surfaces, ["logo"]);
    assert!(e.project.companion.enabled);
    assert_eq!(e.project.midi.mappings.len(), 3);
}

#[test]
fn deleting_several_walls_at_once_clears_them_all() {
    let e = delete_and_undo(
        |e| {
            e.selection = Selection::Surface {
                id: "logo".into(),
                mask: None,
            };
            e.extra_selected = vec!["wall-left".into()];
        },
        &["wall-left", "logo"],
    );
    assert!(
        !e.project.companion.enabled,
        "with none of its walls left the companion goes quiet, never onto every wall"
    );
}

#[test]
fn deleting_a_projector_clears_its_walls_and_room_sources_too() {
    let e = delete_and_undo(
        |e| e.selection = Selection::Output("left".into()),
        &["left", "wall-left", "snow"],
    );
    assert!(e.project.source("snow").is_none());
    assert_eq!(e.project.companion.projector, "");
}

#[test]
fn deleting_a_source_no_wall_shows_clears_what_drove_it() {
    let e = delete_and_undo(
        |e| e.selection = Selection::Source("spare".into()),
        &["spare"],
    );
    assert!(e.project.source("spare").is_none());
}

#[test]
fn removing_a_viewpoint_leaves_its_illusion_valid_and_undoes_in_one_step() {
    let mut e = Editor::new(project(), None);
    let before = e.project.clone();
    e.remove_viewpoint("sofa");
    assert!(errors(&e).is_empty(), "{:?}", errors(&e));
    assert!(e.project.viewpoints.is_empty());
    assert!(e.undo());
    assert_eq!(e.project, before);
}
