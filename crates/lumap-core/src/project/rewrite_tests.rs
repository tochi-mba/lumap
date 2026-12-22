use super::*;
use crate::cammap::{CamKey, CamMapping, Gesture};
use crate::cues::{Cue, ShowCountdown};
use crate::geom::Vec2;
use crate::haptics::ControllerLocation;
use crate::illusion::{IllusionConfig, IllusionViewpoint};
use crate::midimap::{Follow, MidiKey, MidiMapping, MidiMode};
use crate::params::ParamValue;
use crate::project::ambient_sound::PieceSound;
use crate::rules::{Rule, RuleAction, RuleTrigger};
use crate::soundtrack::{Soundtrack, Track};
use proptest::prelude::*;

fn rich_cross_referenced_project() -> Project {
    let mut p = demo_project();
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
        id: "room-fx".into(),
        kind: SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::Snow,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        },
    });
    p.sources.push(Source {
        id: "paint-fx".into(),
        kind: SourceKind::Paint {
            projector: "right".into(),
            input: PaintInput::default(),
            brush: Brush::default(),
            color: [1.0; 4],
            size: 12.0,
            fade_seconds: 0.0,
        },
    });
    p.sources.push(Source {
        id: "edges-fx".into(),
        kind: SourceKind::RoomEdges {
            projector: "left".into(),
            color: [1.0; 4],
            speed: 1.0,
        },
    });
    p.sources.push(Source {
        id: "overview".into(),
        kind: SourceKind::RoomView {
            content: "bars".into(),
        },
    });
    p.sources.push(Source {
        id: "globe".into(),
        kind: SourceKind::Illusion(IllusionConfig {
            viewpoint: "sofa".into(),
            ..IllusionConfig::default()
        }),
    });

    p.camera.zones.push(Zone::rect(
        "doorway",
        Vec2::new(0.1, 0.1),
        Vec2::new(0.4, 0.4),
    ));
    p.camera.map.mappings.push(CamMapping {
        key: CamKey::Zone {
            zone: "doorway".into(),
        },
        address: "/surface/wall-left/opacity".into(),
        mode: MidiMode::Fader,
        min: 0.0,
        max: 1.0,
    });
    p.camera.map.mappings.push(CamMapping {
        key: CamKey::Gesture {
            gesture: Gesture::OpenPalm,
        },
        address: "/cue/intro/go".into(),
        mode: MidiMode::Button,
        min: 0.0,
        max: 1.0,
    });

    let mut values = crate::cues::capture(&p);
    values.insert("/surface/wall-left/opacity".into(), ParamValue::Number(0.5));
    values.insert("/output/right/brightness".into(), ParamValue::Number(0.9));
    p.cues.push(Cue {
        role: None,
        wait_for_go: false,
        id: "intro".into(),
        name: "Intro".into(),
        fade_seconds: 1.5,
        follow_seconds: Some(4.0),
        values,
    });
    p.midi.mappings.push(MidiMapping {
        key: MidiKey::Cc {
            channel: 0,
            controller: 7,
        },
        address: "/output/left/brightness".into(),
        mode: MidiMode::Fader,
        min: 0.0,
        max: 1.0,
        follow: Follow::default(),
    });
    p.midi.mappings.push(MidiMapping {
        key: MidiKey::Note {
            channel: 0,
            note: 60,
        },
        address: "/cue/intro/go".into(),
        mode: MidiMode::Button,
        min: 0.0,
        max: 1.0,
        follow: Follow::default(),
    });

    let mut piece = Piece::new("backdrop", "wall-left", "overview");
    piece.layers.push(PieceLayer::new("top", "bars"));
    piece.sound = Some(PieceSound::new("rain.wav"));
    p.ambient.pieces.push(piece);
    p.ambient.enabled = true;

    p.game.surface_id = Some("logo".into());
    p.game.controller_location = Some(ControllerLocation {
        camera_pos: [0.5, 0.5],
        projector: Some("left".into()),
        projector_pos: Some([0.5, 0.5]),
        stage_pos: [0.5, 0.5],
        surface_id: Some("wall-left".into()),
        confidence: 0.9,
        by_hand: false,
    });
    p.game.lamp_mut("mac:01").location = p.game.controller_location.clone();

    p.companion.projector = "right".into();
    p.companion.allowed_surfaces = vec!["wall-left".into()];
    p.companion.blocked_surfaces = vec!["logo".into()];

    p.rules.push(Rule {
        id: "zone_trigger".into(),
        name: "Zone trigger".into(),
        enabled: true,
        trigger: RuleTrigger::CameraZone {
            zone: "doorway".into(),
        },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![
            RuleAction::ShowSurface {
                surface: "wall-left".into(),
                visible: true,
            },
            RuleAction::FlashSurface {
                surface: "logo".into(),
                rgb: [255, 128, 0],
                duration_ms: 800,
            },
            RuleAction::CueGo {
                cue: "intro".into(),
            },
            RuleAction::Param {
                address: "/output/left/gamma".into(),
                value: ParamValue::Number(2.0),
            },
        ],
        cooldown_seconds: 1.0,
    });
    p.rules.push(Rule {
        id: "cue_watch".into(),
        name: "Cue watch".into(),
        enabled: true,
        trigger: RuleTrigger::CueGo {
            cue: "intro".into(),
        },
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![RuleAction::Param {
            address: "/surface/logo/visible".into(),
            value: ParamValue::Bool(true),
        }],
        cooldown_seconds: 1.0,
    });

    p.soundtrack = Soundtrack {
        crossfade: 2.0,
        length: Some(30.0),
        tracks: vec![Track {
            path: "song.mp3".into(),
            title: "Song".into(),
            seconds: 40.0,
        }],
    };
    p.countdown = ShowCountdown {
        enabled: true,
        seconds: 5.0,
        message: "Starting soon".into(),
    };
    p
}

#[test]
fn validates_cues_mappings_rules_companion_viewpoints_soundtrack_and_countdown() {
    let base = rich_cross_referenced_project();
    assert!(
        base.validate().iter().all(|i| !i.error),
        "{:?}",
        base.validate()
    );

    let mut p = base.clone();
    p.cues[0].fade_seconds = -1.0;
    p.cues[0]
        .values
        .insert("/surface/missing/opacity".into(), ParamValue::Number(0.5));
    let msgs: Vec<String> = p
        .validate()
        .iter()
        .filter(|i| i.error)
        .map(|i| i.message.clone())
        .collect();
    assert!(msgs.iter().any(|m| m.contains("fade_seconds")));
    assert!(msgs
        .iter()
        .any(|m| m.contains("unknown surface \"missing\"")));

    let mut p = base.clone();
    p.midi.mappings[0].address = "/output/missing/brightness".into();
    p.camera.map.mappings[0].key = CamKey::Zone {
        zone: "ghost-zone".into(),
    };
    let msgs: Vec<String> = p
        .validate()
        .iter()
        .filter(|i| i.error)
        .map(|i| i.message.clone())
        .collect();
    assert!(msgs.iter().any(|m| m.contains("MIDI mapping 0")));
    assert!(msgs
        .iter()
        .any(|m| m.contains("unknown camera zone \"ghost-zone\"")));

    let mut p = base.clone();
    p.rules[0].trigger = RuleTrigger::Schedule {
        weekday: None,
        hour: 25,
        minute: 0,
    };
    p.rules[0].actions[0] = RuleAction::ShowSurface {
        surface: "nope".into(),
        visible: false,
    };
    p.rules[0].actions[2] = RuleAction::CueGo {
        cue: "nope-cue".into(),
    };
    let msgs: Vec<String> = p
        .validate()
        .iter()
        .filter(|i| i.error)
        .map(|i| i.message.clone())
        .collect();
    assert!(msgs.iter().any(|m| m.contains("25:00")));
    assert!(msgs.iter().any(|m| m.contains("unknown surface \"nope\"")));
    assert!(msgs.iter().any(|m| m.contains("unknown cue \"nope-cue\"")));

    let mut p = base.clone();
    p.companion.projector = "missing-out".into();
    p.companion.allowed_surfaces.push("missing-surf".into());
    p.companion.max_blur_px = f32::NAN;
    let msgs: Vec<String> = p
        .validate()
        .iter()
        .filter(|i| i.error)
        .map(|i| i.message.clone())
        .collect();
    assert!(msgs.iter().any(|m| m.contains("companion projector")));
    assert!(msgs.iter().any(|m| m.contains("allowed_surfaces")));
    assert!(msgs.iter().any(|m| m.contains("max_blur_px")));

    let mut p = base;
    p.viewpoints.clear();
    p.soundtrack.tracks[0].seconds = 0.0;
    p.countdown.seconds = 999.0;
    let msgs: Vec<String> = p
        .validate()
        .iter()
        .filter(|i| i.error)
        .map(|i| i.message.clone())
        .collect();
    assert!(msgs
        .iter()
        .any(|m| m.contains("unknown viewpoint \"sofa\"")));
    assert!(msgs.iter().any(|m| m.contains("soundtrack track 0")));
    assert!(msgs.iter().any(|m| m.contains("countdown seconds")));
}

#[test]
fn migrates_v1_to_v2_and_preserves_unknown_fields_round_trip() {
    let raw_v1 = r#"
schema_version = 1
name = "Forward compat show"
future_flag = true
future_count = 42
future_tags = ["spatial", "hdr"]

[[outputs]]
id = "out1"
width = 1280
height = 720

[[sources]]
id = "src1"
kind = "solid"
color = [1.0, 1.0, 1.0, 1.0]

[[surfaces]]
id = "surf1"
output = "out1"
source = "src1"

[future_plugin]
endpoint = "https://example.invalid"
gain = 1.5

[[future_fixtures]]
id = "dmx-1"
universe = 2
"#;
    let p = Project::from_toml(raw_v1).unwrap();
    assert_eq!(p.schema_version, 2);
    assert!(p.is_valid());
    assert_eq!(
        p.extra.get("future_flag"),
        Some(&toml::Value::Boolean(true))
    );
    assert_eq!(p.extra.get("future_count"), Some(&toml::Value::Integer(42)));
    assert!(p.extra.contains_key("future_plugin"));
    assert!(p.extra.contains_key("future_fixtures"));

    let saved = p.to_toml().unwrap();
    assert!(saved.starts_with("schema_version = 2"), "{saved}");
    let reloaded = Project::from_toml(&saved).unwrap();
    assert_eq!(reloaded, p);
    assert_eq!(
        reloaded
            .extra
            .get("future_plugin")
            .and_then(|v| v.get("gain")),
        Some(&toml::Value::Float(1.5))
    );
}

proptest! {
    #[test]
    fn proptest_rewrite_id_keeps_all_cross_references_valid(
        sfx_surf in "[a-z0-9]{1,8}",
        sfx_out in "[a-z0-9]{1,8}",
        sfx_src in "[a-z0-9]{1,8}",
        sfx_cue in "[a-z0-9]{1,8}",
        sfx_zone in "[a-z0-9]{1,8}",
        sfx_vp in "[a-z0-9]{1,8}",
    ) {
        let mut p = rich_cross_referenced_project();
        let new_surf = format!("s_{sfx_surf}");
        let new_out = format!("o_{sfx_out}");
        let new_src = format!("r_{sfx_src}");
        let new_cue = format!("c_{sfx_cue}");
        let new_zone = format!("z_{sfx_zone}");
        let new_vp = format!("v_{sfx_vp}");

        p.rename_surface("wall-left", &new_surf).unwrap();
        p.rename_output("left", &new_out).unwrap();
        p.rename_source("bars", &new_src).unwrap();
        p.rename_cue("intro", &new_cue).unwrap();
        p.rename_zone("doorway", &new_zone).unwrap();
        p.rename_viewpoint("sofa", &new_vp).unwrap();

        let errs: Vec<_> = p.validate().into_iter().filter(|i| i.error).collect();
        prop_assert!(errs.is_empty(), "validation errors after renames: {errs:?}");

        prop_assert!(p.surface(&new_surf).is_some() && p.surface("wall-left").is_none());
        prop_assert!(p.output(&new_out).is_some() && p.output("left").is_none());
        prop_assert!(p.source(&new_src).is_some() && p.source("bars").is_none());
        prop_assert!(p.cues.iter().any(|c| c.id == new_cue));
        prop_assert!(p.camera.zones.iter().any(|z| z.id == new_zone));
        prop_assert!(p.viewpoints.iter().any(|v| v.id == new_vp));
        let cue_surf_key = format!("/surface/{new_surf}/opacity");
        prop_assert!(p.cues[0].values.contains_key(&cue_surf_key));
        prop_assert!(!p.cues[0].values.contains_key("/surface/wall-left/opacity"));
        prop_assert_eq!(&p.midi.mappings[0].address, &format!("/output/{new_out}/brightness"));
        prop_assert_eq!(&p.midi.mappings[1].address, &format!("/cue/{new_cue}/go"));
        prop_assert_eq!(p.ambient.pieces[0].surface.as_str(), new_surf.as_str());
        prop_assert_eq!(p.ambient.pieces[0].layers[0].source.as_str(), new_src.as_str());
        prop_assert_eq!(p.companion.allowed_surfaces, vec![new_surf.clone()]);
        prop_assert_eq!(
            p.game.controller_location.as_ref().and_then(|l| l.surface_id.as_deref()),
            Some(new_surf.as_str())
        );
        prop_assert_eq!(
            p.game.controller_location.as_ref().and_then(|l| l.projector.as_deref()),
            Some(new_out.as_str())
        );
        // Every lamp's place follows too.
        prop_assert_eq!(&p.game.lamps[0].location, &p.game.controller_location);
    }
}
