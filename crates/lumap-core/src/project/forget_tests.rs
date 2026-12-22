//! Deleting a wall, projector, source, cue, zone or viewpoint takes its id out of every typed
//! place that names it, so the project still validates and nothing points at what went.

use super::super::*;
use crate::cammap::{CamKey, CamMapping, Gesture};
use crate::cues::Cue;
use crate::follower::{FollowerSlot, ZoneOverride};
use crate::geom::Vec2;
use crate::haptics::ControllerLocation;
use crate::illusion::{IllusionConfig, IllusionViewpoint};
use crate::memory_pins::SpatialMemoryPin;
use crate::midimap::{MidiKey, MidiMapping, MidiMode};
use crate::params::ParamValue;
use crate::rules::{Rule, RuleAction, RuleTrigger};
use std::collections::BTreeMap;

const WALL: &str = "door-oak";
const BEAM: &str = "beam-west";
const SPARE: &str = "glow-q";
const CUE: &str = "opening-q";
const ZONE: &str = "zone-hall7";
const VIEW: &str = "seat-vp7";

fn rule(id: &str, trigger: RuleTrigger, actions: Vec<RuleAction>) -> Rule {
    Rule {
        id: id.into(),
        name: id.into(),
        enabled: true,
        trigger,
        conditions: Vec::new(),
        run_during_show: true,
        actions,
        cooldown_seconds: 1.0,
    }
}

fn path_light(surfaces: &[&str]) -> RuleAction {
    RuleAction::PathLight {
        duration_secs: 60.0,
        max_luminance: 0.1,
        warmth: 0.9,
        surfaces: surfaces.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn param(address: &str) -> RuleAction {
    RuleAction::Param {
        address: address.into(),
        value: ParamValue::Number(0.5),
    }
}

fn midi(note: u8, address: &str) -> MidiMapping {
    MidiMapping {
        key: MidiKey::Note { channel: 0, note },
        address: address.into(),
        mode: MidiMode::Fader,
        min: 0.0,
        max: 1.0,
    }
}

fn group(id: &str, output: &str, members: &[&str]) -> SurfaceGroup {
    SurfaceGroup {
        id: id.into(),
        name: id.into(),
        output: output.into(),
        visible: true,
        locked: false,
        collapsed: false,
        members: members.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn slot(id: &str, source: &str, surfaces: &[&str], pinned: Option<&str>) -> FollowerSlot {
    FollowerSlot {
        id: id.into(),
        name: id.into(),
        source: source.into(),
        surfaces: surfaces.iter().map(|s| (*s).to_string()).collect(),
        pinned_surface: pinned.map(str::to_string),
    }
}

/// The two-projector demo where every typed place that can hold an id names the wall
/// `door-oak` (on projector `beam-west`), the unused source `glow-q`, the cue `opening-q`, the
/// zone `zone-hall7` or the viewpoint `seat-vp7`, next to things that name other ids.
fn every_place() -> Project {
    let mut p = demo_project();
    p.rename_output("left", BEAM).unwrap();
    p.rename_surface("wall-left", WALL).unwrap();
    p.sources.push(Source {
        id: SPARE.into(),
        kind: SourceKind::TestPattern {
            pattern: TestPattern::Bars,
        },
    });
    p.sources.push(Source {
        id: "room-fx".into(),
        kind: SourceKind::Room {
            projector: BEAM.into(),
            effect: RoomEffect::Snow,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        },
    });
    p.sources.push(Source {
        id: "edges-fx".into(),
        kind: SourceKind::RoomEdges {
            projector: BEAM.into(),
            color: [1.0; 4],
            speed: 1.0,
        },
    });
    p.viewpoints.push(IllusionViewpoint {
        id: VIEW.into(),
        name: "Seat".into(),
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
            viewpoint: VIEW.into(),
            ..IllusionConfig::default()
        }),
    });

    let mut backdrop = Piece::new("backdrop", WALL, "grid");
    backdrop.layers.push(PieceLayer::new("top", "bars"));
    let mut halo = Piece::new("halo", "logo", "grid");
    halo.layers.push(PieceLayer::new("glowlayer", SPARE));
    p.ambient.pieces = vec![backdrop, halo, Piece::new("glowpiece", "logo", SPARE)];
    p.ambient.enabled = true;

    p.camera
        .zones
        .push(Zone::rect(ZONE, Vec2::new(0.1, 0.1), Vec2::new(0.4, 0.4)));
    p.camera.map.mappings = vec![
        CamMapping {
            key: CamKey::Zone { zone: ZONE.into() },
            address: "/show/master".into(),
            mode: MidiMode::Fader,
            min: 0.0,
            max: 1.0,
        },
        CamMapping {
            key: CamKey::Gesture {
                gesture: Gesture::OpenPalm,
            },
            address: format!("/surface/{WALL}/opacity"),
            mode: MidiMode::Fader,
            min: 0.0,
            max: 1.0,
        },
    ];

    let mut values = crate::cues::capture(&p);
    values.insert(format!("/source/{SPARE}/speed"), ParamValue::Number(1.0));
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: CUE.into(),
        name: "Opening".into(),
        fade_seconds: 1.0,
        follow_seconds: None,
        values,
    });
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: "finale".into(),
        name: "Finale".into(),
        fade_seconds: 1.0,
        follow_seconds: None,
        values: BTreeMap::from([("/surface/logo/opacity".into(), ParamValue::Number(1.0))]),
    });
    p.midi.mappings = vec![
        midi(1, &format!("/surface/{WALL}/opacity")),
        midi(2, &format!("/output/{BEAM}/brightness")),
        midi(3, &format!("/source/{SPARE}/speed")),
        midi(4, &format!("/cue/{CUE}/go")),
        midi(5, "/ambient/piece/backdrop/opacity"),
        midi(6, "/ambient/piece/halo/layer/glowlayer/opacity"),
        midi(7, "/surface/logo/opacity"),
    ];

    p.rules = vec![
        rule(
            "zone_rule",
            RuleTrigger::CameraZone { zone: ZONE.into() },
            vec![RuleAction::Blackout { on: false }],
        ),
        rule(
            "cue_rule",
            RuleTrigger::CueGo { cue: CUE.into() },
            vec![RuleAction::Blackout { on: true }],
        ),
        rule(
            "mixed",
            RuleTrigger::RoomActive,
            vec![
                RuleAction::ShowSurface {
                    surface: WALL.into(),
                    visible: true,
                },
                RuleAction::FlashSurface {
                    surface: WALL.into(),
                    rgb: [255, 0, 0],
                    duration_ms: 500,
                },
                path_light(&[WALL]),
                path_light(&[WALL, "logo"]),
                param(&format!("/surface/{WALL}/opacity")),
                param(&format!("/output/{BEAM}/gamma")),
                param(&format!("/source/{SPARE}/speed")),
                param("/ambient/piece/halo/layer/glowlayer/opacity"),
                RuleAction::CreatureAct {
                    creature: SPARE.into(),
                    pose: "greet".into(),
                },
                RuleAction::EffectMoment {
                    effect: SPARE.into(),
                },
                RuleAction::CueGo { cue: CUE.into() },
                RuleAction::FlashSurface {
                    surface: "logo".into(),
                    rgb: [0, 255, 0],
                    duration_ms: 500,
                },
            ],
        ),
        rule(
            "wall_only",
            RuleTrigger::RoomActive,
            vec![path_light(&[WALL])],
        ),
        rule(
            "piece_only",
            RuleTrigger::RoomActive,
            vec![
                RuleAction::AmbientPieceVisible {
                    piece: "backdrop".into(),
                    visible: true,
                },
                RuleAction::ShowSurface {
                    surface: "backdrop".into(),
                    visible: false,
                },
                param("/ambient/piece/backdrop/opacity"),
            ],
        ),
        rule("nothing_yet", RuleTrigger::RoomActive, Vec::new()),
    ];

    p.companion.projector = BEAM.into();
    p.companion.enabled = true;
    p.companion.allowed_surfaces = vec![WALL.into()];
    p.companion.blocked_surfaces = vec![WALL.into(), "logo".into()];

    p.game.surface_id = Some(WALL.into());
    p.game.surface_roles.insert(WALL.into(), "floor".into());
    p.game.surface_roles.insert("logo".into(), "goal".into());
    p.game.controller_location = Some(ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: Some(BEAM.into()),
        projector_pos: Some([0.5, 0.5]),
        stage_pos: [0.5, 0.5],
        surface_id: Some(WALL.into()),
        confidence: 0.9,
        by_hand: false,
    });

    p.groups = vec![
        group("g-west", BEAM, &[WALL]),
        group("g-east", "right", &["logo"]),
    ];
    p.followers.slots = vec![
        slot("solo", "grid", &[WALL], None),
        slot("pair", "grid", &[WALL, "logo"], None),
        slot("pinned", "grid", &[], Some(WALL)),
        slot("fed", SPARE, &[], None),
    ];
    p.followers.zone_overrides = vec![ZoneOverride {
        zone_id: ZONE.into(),
        pin_followers: BTreeMap::from([
            ("pair".into(), WALL.into()),
            ("solo".into(), "logo".into()),
            ("fed".into(), "logo".into()),
        ]),
        activate_surfaces: vec![WALL.into(), "logo".into()],
    }];
    p.memory_pins.pins = vec![
        SpatialMemoryPin {
            id: "on-wall".into(),
            surface_id: WALL.into(),
            ..SpatialMemoryPin::default()
        },
        SpatialMemoryPin {
            id: "by-zone".into(),
            surface_id: "logo".into(),
            zone: Some(ZONE.into()),
            ..SpatialMemoryPin::default()
        },
    ];
    p
}

fn strings(v: &toml::Value, out: &mut Vec<String>) {
    match v {
        toml::Value::String(s) => out.push(s.clone()),
        toml::Value::Array(items) => items.iter().for_each(|i| strings(i, out)),
        toml::Value::Table(t) => {
            for (k, v) in t {
                out.push(k.clone());
                strings(v, out);
            }
        }
        _ => {}
    }
}

/// Every value or key in the saved project that is `id`, or an address naming it.
fn mentions(p: &Project, id: &str) -> Vec<String> {
    let mut all = Vec::new();
    // A whole saved file is a table: `toml::Value`'s `FromStr` reads one value only.
    let saved: toml::Table = p.to_toml().unwrap().parse().unwrap();
    strings(&toml::Value::Table(saved), &mut all);
    let segment = format!("/{id}/");
    all.into_iter()
        .filter(|n| n == id || n.contains(&segment))
        .collect()
}

fn errors(p: &Project) -> Vec<String> {
    p.validate()
        .into_iter()
        .filter(|i| i.error)
        .map(|i| i.message)
        .collect()
}

fn rule_ids(p: &Project) -> Vec<&str> {
    p.rules.iter().map(|r| r.id.as_str()).collect()
}

fn names_everything() -> Project {
    let p = every_place();
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    for id in [WALL, BEAM, SPARE, CUE, ZONE, VIEW] {
        assert!(!mentions(&p, id).is_empty(), "the fixture names {id}");
    }
    p
}

#[test]
fn deleting_a_wall_takes_it_out_of_every_typed_place() {
    let mut p = names_everything();
    p.forget_id(IdKind::Surface, WALL);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(mentions(&p, WALL).is_empty(), "{:?}", mentions(&p, WALL));

    // The piece on it went, and so did whatever named the piece.
    assert!(p.ambient.piece("backdrop").is_none());
    let piece_addresses = mentions(&p, "backdrop")
        .into_iter()
        .filter(|n| n.contains("/backdrop/"))
        .collect::<Vec<_>>();
    assert!(piece_addresses.is_empty(), "{piece_addresses:?}");
    assert!(p.ambient.piece("halo").is_some());
    // A rule loses what acted on the wall and keeps the rest; one left with nothing goes.
    assert_eq!(
        rule_ids(&p),
        ["zone_rule", "cue_rule", "mixed", "nothing_yet"]
    );
    let mixed = &p.rules[2].actions;
    assert_eq!(
        *mixed,
        [
            path_light(&["logo"]),
            param(&format!("/output/{BEAM}/gamma")),
            param(&format!("/source/{SPARE}/speed")),
            param("/ambient/piece/halo/layer/glowlayer/opacity"),
            RuleAction::CreatureAct {
                creature: SPARE.into(),
                pose: "greet".into(),
            },
            RuleAction::EffectMoment {
                effect: SPARE.into(),
            },
            RuleAction::CueGo { cue: CUE.into() },
            RuleAction::FlashSurface {
                surface: "logo".into(),
                rgb: [0, 255, 0],
                duration_ms: 500,
            },
        ]
    );
    // Nothing acts on more walls than before: an emptied list never becomes "every wall".
    assert!(!p.companion.enabled, "its only allowed wall went");
    assert_eq!(p.companion.blocked_surfaces, ["logo"]);
    let slots: Vec<&str> = p.followers.slots.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(slots, ["pair", "fed"]);
    assert_eq!(p.followers.slots[0].surfaces, ["logo"]);
    let zone = &p.followers.zone_overrides[0];
    assert_eq!(
        zone.pin_followers,
        BTreeMap::from([("fed".into(), "logo".into())])
    );
    assert_eq!(zone.activate_surfaces, ["logo"]);
    assert_eq!(p.game.surface_id, None);
    assert_eq!(p.game.surface_roles.len(), 1);
    let place = p.game.controller_location.as_ref().unwrap();
    assert_eq!(place.surface_id, None);
    assert_eq!(
        place.projector.as_deref(),
        Some(BEAM),
        "its projector stays"
    );
    assert_eq!(p.groups[0].members, Vec::<String>::new());
    assert_eq!(p.memory_pins.pins.len(), 1);
    assert_eq!(p.midi.mappings.len(), 5);
    assert_eq!(p.camera.map.mappings.len(), 1);
}

#[test]
fn deleting_a_projector_takes_its_walls_and_room_sources_with_it() {
    let mut p = names_everything();
    p.forget_id(IdKind::Output, BEAM);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    for gone in [BEAM, WALL, "room-fx", "edges-fx"] {
        assert!(
            mentions(&p, gone).is_empty(),
            "{gone}: {:?}",
            mentions(&p, gone)
        );
    }
    assert!(p.output("right").is_some() && p.surface("logo").is_some());
    assert_eq!(p.companion.projector, "");
    assert!(!p.companion.enabled);
    let place = p.game.controller_location.as_ref().unwrap();
    assert_eq!(
        (place.projector.as_deref(), place.projector_pos),
        (None, None)
    );
    let groups: Vec<&str> = p.groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(groups, ["g-east"]);
}

#[test]
fn a_room_source_another_projector_still_shows_stays() {
    let mut p = every_place();
    p.surfaces
        .iter_mut()
        .find(|s| s.id == "logo")
        .unwrap()
        .source = "room-fx".into();
    p.forget_id(IdKind::Output, BEAM);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(p.source("room-fx").is_some(), "a wall still shows it");
    assert!(matches!(
        &p.source("room-fx").unwrap().kind,
        SourceKind::Room { projector, .. } if projector == "right"
    ));
    assert!(p.source("edges-fx").is_none());
}

#[test]
fn deleting_the_game_wall_stops_the_game_instead_of_spreading_it() {
    let mut p = every_place();
    p.game.enabled = true;
    p.rename_surface(WALL, "door-pine").unwrap();
    assert!(p.game.enabled, "a rename leaves the game alone");
    p.forget_id(IdKind::Surface, "door-pine");
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(!p.game.enabled, "no wall would mean the whole stage");
    assert_eq!(p.game.surface_id, None);
    assert_eq!(p.game_surface(), None);
}

#[test]
fn deleting_a_projector_switches_the_companion_off() {
    let mut p = every_place();
    p.companion.allowed_surfaces = vec!["logo".into()];
    p.forget_id(IdKind::Output, BEAM);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(!p.companion.enabled, "it would move to another projector");
    assert_eq!(p.companion.projector, "");
    assert_eq!(p.companion.allowed_surfaces, ["logo"]);
}

/// The fixture with `setup` applied, after deleting projector `beam-west`.
fn without_the_projector(setup: impl FnOnce(&mut Project)) -> Project {
    let mut p = every_place();
    setup(&mut p);
    p.forget_id(IdKind::Output, BEAM);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    p
}

fn drawn_for(p: &Project, id: &str) -> Option<String> {
    match &p.source(id)?.kind {
        SourceKind::Room { projector, .. } | SourceKind::RoomEdges { projector, .. } => {
            Some(projector.clone())
        }
        _ => None,
    }
}

#[test]
fn a_piece_on_another_projector_keeps_the_room_source_it_shows() {
    let p = without_the_projector(|p| {
        p.ambient
            .pieces
            .push(Piece::new("snowfall", "logo", "room-fx"));
        p.midi
            .mappings
            .push(midi(9, "/ambient/piece/snowfall/opacity"));
        p.rules.push(rule(
            "snow_rule",
            RuleTrigger::RoomActive,
            vec![RuleAction::AmbientPieceVisible {
                piece: "snowfall".into(),
                visible: true,
            }],
        ));
        let halo = p
            .ambient
            .pieces
            .iter_mut()
            .find(|x| x.id == "halo")
            .unwrap();
        halo.layers.push(PieceLayer::new("edgelayer", "edges-fx"));
    });
    assert_eq!(drawn_for(&p, "room-fx").as_deref(), Some("right"));
    assert_eq!(drawn_for(&p, "edges-fx").as_deref(), Some("right"));
    assert!(p.ambient.piece("snowfall").is_some());
    let halo = p.ambient.piece("halo").unwrap();
    assert!(halo.layers.iter().any(|l| l.id == "edgelayer"));
    assert!(rule_ids(&p).contains(&"snow_rule"));
    assert!(p
        .midi
        .mappings
        .iter()
        .any(|m| m.address == "/ambient/piece/snowfall/opacity"));
    assert!(mentions(&p, BEAM).is_empty(), "{:?}", mentions(&p, BEAM));
}

#[test]
fn a_follower_or_room_view_that_may_still_show_a_room_source_keeps_it() {
    for (name, kept) in [
        ("pinned", slot("pin-fx", "room-fx", &[], Some("logo"))),
        ("listed", slot("list-fx", "room-fx", &[WALL, "logo"], None)),
        ("any wall", slot("any-fx", "room-fx", &[], None)),
    ] {
        let p = without_the_projector(|p| p.followers.slots.push(kept.clone()));
        assert_eq!(drawn_for(&p, "room-fx").as_deref(), Some("right"), "{name}");
        assert!(p.followers.slots.iter().any(|s| s.id == kept.id), "{name}");
    }
    let p = without_the_projector(|p| {
        p.sources.push(Source {
            id: "view-fx".into(),
            kind: SourceKind::RoomView {
                content: "room-fx".into(),
            },
        });
    });
    assert_eq!(drawn_for(&p, "room-fx").as_deref(), Some("right"));
}

#[test]
fn a_room_source_only_the_projectors_own_walls_show_goes_with_them() {
    let p = without_the_projector(|p| {
        p.ambient
            .pieces
            .push(Piece::new("snowfall", WALL, "room-fx"));
        p.rules.push(rule(
            "snow_rule",
            RuleTrigger::RoomActive,
            vec![RuleAction::AmbientPieceVisible {
                piece: "snowfall".into(),
                visible: true,
            }],
        ));
        p.followers
            .slots
            .push(slot("pin-fx", "room-fx", &[], Some(WALL)));
        p.followers
            .slots
            .push(slot("list-fx", "room-fx", &[WALL], None));
    });
    assert!(p.source("room-fx").is_none());
    assert!(p.ambient.piece("snowfall").is_none());
    assert!(!rule_ids(&p).contains(&"snow_rule"));
    assert!(p.followers.slots.iter().all(|s| !s.id.ends_with("-fx")));
    assert!(
        mentions(&p, "room-fx").is_empty(),
        "{:?}",
        mentions(&p, "room-fx")
    );
}

#[test]
fn deleting_a_source_no_wall_shows_takes_it_out_of_every_typed_place() {
    let mut p = names_everything();
    p.forget_id(IdKind::Source, SPARE);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(mentions(&p, SPARE).is_empty(), "{:?}", mentions(&p, SPARE));
    assert!(p.ambient.piece("glowpiece").is_none());
    let halo = p.ambient.piece("halo").unwrap();
    assert!(halo.layers.is_empty(), "the layer that showed it went");
    assert!(mentions(&p, "glowlayer").is_empty());
    assert!(p.followers.slots.iter().all(|s| s.id != "fed"));
    let pins = &p.followers.zone_overrides[0].pin_followers;
    assert!(!pins.contains_key("fed"));
    assert_eq!(pins.len(), 2);
    assert_eq!(rule_ids(&p).len(), 6, "every rule had something else to do");
}

#[test]
fn a_source_a_wall_still_shows_keeps_that_wall() {
    let mut p = every_place();
    p.forget_id(IdKind::Source, "grid");
    assert!(p.source("grid").is_none());
    assert!(
        p.surface("wall-right").is_some(),
        "a delete never takes a wall away"
    );
}

#[test]
fn deleting_a_cue_drops_what_it_started_and_what_went_to_it() {
    let mut p = names_everything();
    p.forget_id(IdKind::Cue, CUE);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(mentions(&p, CUE).is_empty(), "{:?}", mentions(&p, CUE));
    assert!(!rule_ids(&p).contains(&"cue_rule"), "its trigger went");
    assert!(rule_ids(&p).contains(&"mixed"));
    assert_eq!(p.cues.len(), 1);
}

#[test]
fn deleting_a_zone_drops_what_it_started_and_what_it_drove() {
    let mut p = names_everything();
    p.forget_id(IdKind::Zone, ZONE);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(mentions(&p, ZONE).is_empty(), "{:?}", mentions(&p, ZONE));
    assert!(!rule_ids(&p).contains(&"zone_rule"), "never 'any zone'");
    assert!(p.followers.zone_overrides.is_empty());
    assert_eq!(p.memory_pins.pins[1].zone, None);
    assert_eq!(p.camera.map.mappings.len(), 1);
}

#[test]
fn deleting_a_viewpoint_leaves_its_illusion_without_one() {
    let mut p = names_everything();
    p.forget_id(IdKind::Viewpoint, VIEW);
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    assert!(mentions(&p, VIEW).is_empty(), "{:?}", mentions(&p, VIEW));
    assert!(p.source("globe").is_some());
}

#[test]
fn a_show_action_naming_a_piece_of_the_same_name_stays() {
    let mut p = every_place();
    p.ambient.pieces.push(Piece::new(WALL, "logo", "grid"));
    p.forget_id(IdKind::Surface, WALL);
    let mixed = &p.rules.iter().find(|r| r.id == "mixed").unwrap().actions;
    assert!(mixed.contains(&RuleAction::ShowSurface {
        surface: WALL.into(),
        visible: true,
    }));
    assert!(p.ambient.piece(WALL).is_some());
}

#[test]
fn a_rename_still_reaches_every_place_a_delete_does() {
    let mut p = every_place();
    p.rename_source(SPARE, "glow-r").unwrap();
    assert!(mentions(&p, SPARE).is_empty(), "{:?}", mentions(&p, SPARE));
    assert!(p.rules[2].actions.contains(&RuleAction::CreatureAct {
        creature: "glow-r".into(),
        pose: "greet".into(),
    }));
    assert!(p.rules[2].actions.contains(&RuleAction::EffectMoment {
        effect: "glow-r".into(),
    }));
    p.rename_surface(WALL, "door-pine").unwrap();
    assert!(mentions(&p, WALL).is_empty(), "{:?}", mentions(&p, WALL));
    assert_eq!(
        p.game.surface_roles.get("door-pine").map(String::as_str),
        Some("floor")
    );
    assert!(errors(&p).is_empty(), "{:?}", errors(&p));
}

#[test]
fn a_forgotten_lamp_goes_from_the_cues_and_the_ones_after_it_keep_their_looks() {
    let mut p = demo_project();
    for (id, red) in [("a", 1), ("b", 2), ("c", 3)] {
        p.game
            .set_pad_role(id, crate::haptics::ControllerRole::RoomLamp, None);
        p.game.lamp_mut(id).rgb = Some([red, 0, 0]);
    }
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: CUE.into(),
        name: "Opening".into(),
        fade_seconds: 0.0,
        follow_seconds: None,
        values: crate::cues::capture(&p),
    });
    p.midi.mappings = vec![
        midi(1, "/game/lamp/2/brightness"),
        midi(2, "/game/lamp/3/brightness"),
    ];
    p.rules = vec![rule(
        "lamps",
        RuleTrigger::RoomActive,
        vec![
            param("/game/lamp/1/brightness"),
            param("/game/lamp/2/brightness"),
        ],
    )];
    let kept = |p: &Project, n: usize| {
        let value = p.cues[0].values.get(&format!("/game/lamp/{n}/rgb"));
        value.cloned()
    };
    let text = |t: &str| Some(ParamValue::Text(t.into()));
    p.forget_pad("b");
    assert_eq!(p.game.lamp_number("c"), Some(2));
    assert_eq!(kept(&p, 1), text("#010000"));
    assert_eq!(
        kept(&p, 2),
        text("#030000"),
        "c's own, under its new number"
    );
    assert_eq!((kept(&p, 3), p.cues[0].lamps()), (None, 2));
    assert_eq!(p.midi.mappings, [midi(2, "/game/lamp/2/brightness")]);
    assert_eq!(p.rules[0].actions, [param("/game/lamp/1/brightness")]);

    // The same controller under its own name at last: nothing is lost. One with a part of its
    // own already: what was kept for the other goes.
    p.same_pad("a", "d");
    assert_eq!(p.game.lamp_number("d"), Some(1));
    assert_eq!(
        (kept(&p, 1), kept(&p, 2)),
        (text("#010000"), text("#030000"))
    );
    p.same_pad("d", "c");
    assert_eq!(p.game.lamp_number("c"), Some(1));
    assert_eq!((kept(&p, 1), kept(&p, 2)), (text("#030000"), None));
    p.forget_pad("nobody");
    assert_eq!(p.cues[0].lamps(), 1);
}
