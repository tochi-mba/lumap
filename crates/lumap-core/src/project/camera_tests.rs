use super::*;

#[test]
fn zones_check_their_corners_and_setups_know_when_they_are_empty() {
    let z = Zone::rect("door", Vec2::new(0.1, 0.2), Vec2::new(0.4, 0.9));
    assert!(z.is_valid());
    assert_eq!(z.points.len(), 4);
    let mut bad = z.clone();
    bad.points.truncate(2);
    assert!(!bad.is_valid());
    let mut outside = z.clone();
    outside.points[0] = Vec2::new(1.5, 0.0);
    assert!(!outside.is_valid());
    let mut numb = z.clone();
    numb.sensitivity = 0.0;
    assert!(!numb.is_valid());
    let mut setup = CameraSetup::default();
    assert!(setup.is_empty());
    setup.draw_device = "Desk webcam".into();
    assert!(!setup.is_empty());
    setup.draw_device.clear();
    setup.zones.push(z);
    assert!(!setup.is_empty());
}

#[test]
fn every_effect_input_and_brush_has_words() {
    for e in RoomEffect::ALL {
        assert!(!e.label().is_empty() && !e.blurb().is_empty());
    }
    assert!(RoomEffect::Letters.needs_camera());
    assert!(!RoomEffect::Trace.needs_camera());
    // Snow settles on shoulders and marbles are shoved by shadows: both watch the camera.
    assert!(RoomEffect::Snow.needs_camera() && RoomEffect::MarbleRun.needs_camera());
    let watching = FIRST_SEVEN.iter().filter(|e| e.needs_camera()).count();
    assert_eq!(watching, FIRST_SEVEN.len() - 1);
    for layer in ScanLayer::ALL {
        assert!(!layer.label().is_empty());
    }
    for i in PaintInput::ALL {
        assert!(!i.label().is_empty());
    }
    for b in Brush::ALL {
        assert!(!b.label().is_empty());
    }
}

/// The effects lumap had before room effects were tuned.
const FIRST_SEVEN: [RoomEffect; 7] = [
    RoomEffect::Trace,
    RoomEffect::Letters,
    RoomEffect::ShadowFill,
    RoomEffect::ShadowMonsters,
    RoomEffect::Snow,
    RoomEffect::Bounce,
    RoomEffect::MarbleRun,
];

#[test]
fn every_effect_says_what_it_draws_from_and_answers_to() {
    for e in FIRST_SEVEN {
        // All of the first seven answer to sound and the controllers. None of them treats
        // the camera as an extra: they need it, or never look.
        assert!(e.uses_audio(), "{e:?}");
        assert!(e.uses_controller(), "{e:?}");
        assert!(!e.uses_live_camera_bonus());
        // So a show's camera reaction changes nothing about who watches the camera.
        assert_eq!(e.watches_camera(true), e.needs_camera());
        assert_eq!(e.watches_camera(false), e.needs_camera());
    }
    for e in RoomEffect::ALL {
        // No layer of the scan is named twice, and they come in badge order.
        let tags = e.scan_tags();
        for (i, tag) in tags.iter().enumerate() {
            assert!(!tags[..i].contains(tag), "{e:?} names {tag:?} twice");
        }
        let order: Vec<usize> = tags
            .iter()
            .map(|t| ScanLayer::ALL.iter().position(|l| l == t).unwrap())
            .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{e:?}");
    }
    assert_eq!(
        RoomEffect::Trace.scan_tags(),
        [ScanLayer::Edges, ScanLayer::Clutter]
    );
    assert!(RoomEffect::ShadowFill.scan_tags().is_empty());
    assert!(RoomEffect::ShadowMonsters.scan_tags().is_empty());
    // What lands on the room's solids reads the layers the solids are made from.
    for e in [
        RoomEffect::Letters,
        RoomEffect::Snow,
        RoomEffect::Bounce,
        RoomEffect::MarbleRun,
    ] {
        assert!(e.scan_tags().contains(&ScanLayer::Features), "{e:?}");
        assert!(e.scan_tags().contains(&ScanLayer::Clutter), "{e:?}");
        assert!(!e.scan_tags().contains(&ScanLayer::Relief), "{e:?}");
    }
}

#[test]
fn the_light_and_relief_effects_run_from_the_scan_and_take_the_camera_as_an_extra() {
    let four = [
        RoomEffect::Topography,
        RoomEffect::RoomArcs,
        RoomEffect::Kintsugi,
        RoomEffect::ShadowPortals,
    ];
    for e in four {
        assert!(RoomEffect::ALL.contains(&e));
        assert!(!e.needs_camera(), "{e:?} draws with no camera at all");
        assert!(e.uses_live_camera_bonus() && e.uses_audio(), "{e:?}");
        // The camera is opened for it only when the show asks for its reaction.
        assert!(e.watches_camera(true) && !e.watches_camera(false), "{e:?}");
        // Every one keeps its light off the scan's clutter and reads its edges.
        assert!(e.scan_tags().contains(&ScanLayer::Clutter), "{e:?}");
        assert!(e.scan_tags().contains(&ScanLayer::Edges), "{e:?}");
        let name = serde_json::to_string(&e).unwrap();
        let back: RoomEffect = serde_json::from_str(&name).unwrap();
        assert_eq!(back, e);
    }
    assert!(RoomEffect::Topography
        .scan_tags()
        .contains(&ScanLayer::Relief));
    assert!(RoomEffect::RoomArcs
        .scan_tags()
        .contains(&ScanLayer::Features));
    assert!(RoomEffect::Kintsugi.scan_tags().contains(&ScanLayer::Steps));
    assert!(RoomEffect::ShadowPortals
        .scan_tags()
        .contains(&ScanLayer::Unreached));
    // The lamp, the beacon, the wave's origin and a gate follow the controller.
    assert!(RoomEffect::Topography.uses_controller());
    assert!(RoomEffect::RoomArcs.uses_controller());
    assert!(RoomEffect::Kintsugi.uses_controller());
    assert!(RoomEffect::ShadowPortals.uses_controller());
    assert_eq!(
        serde_json::to_string(&RoomEffect::ShadowPortals).unwrap(),
        "\"shadow_portals\""
    );
    assert_eq!(
        serde_json::to_string(&RoomEffect::RoomArcs).unwrap(),
        "\"room_arcs\""
    );
}

#[test]
fn the_physics_and_nature_effects_run_from_the_scan_and_answer_to_the_room() {
    let nature = [
        RoomEffect::Waterfall,
        RoomEffect::ShadowVines,
        RoomEffect::AcousticRipples,
        RoomEffect::Fireflies,
    ];
    assert_eq!(&RoomEffect::ALL[11..15], &nature);
    for e in nature {
        // They work with no camera at all; the camera only joins in when asked.
        assert!(!e.needs_camera() && e.uses_live_camera_bonus(), "{e:?}");
        assert!(e.watches_camera(true) && !e.watches_camera(false), "{e:?}");
        assert!(e.uses_audio() && e.uses_controller(), "{e:?}");
        assert!(e.scan_tags().contains(&ScanLayer::Features), "{e:?}");
        assert!(e.scan_tags().contains(&ScanLayer::Clutter), "{e:?}");
    }
    assert!(RoomEffect::ShadowVines
        .scan_tags()
        .contains(&ScanLayer::Unreached));
    assert!(RoomEffect::AcousticRipples
        .scan_tags()
        .contains(&ScanLayer::Relief));
    assert!(RoomEffect::Fireflies
        .scan_tags()
        .contains(&ScanLayer::Albedo));
    // Their names in a project file.
    for (e, name) in
        nature
            .into_iter()
            .zip(["waterfall", "shadow_vines", "acoustic_ripples", "fireflies"])
    {
        let text = toml::to_string(&Named { effect: e }).unwrap();
        assert_eq!(text.trim(), format!("effect = \"{name}\""));
        assert_eq!(toml::from_str::<Named>(&text).unwrap().effect, e);
    }
}

#[test]
fn every_effect_starts_in_a_colour_of_its_own_that_shows_on_a_wall() {
    for e in RoomEffect::ALL {
        let c = e.default_color();
        assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "{e:?}: {c:?}");
        assert!((c[3] - 1.0).abs() < 1e-6, "{e:?} is opaque");
        let most = c[..3].iter().copied().fold(0.0, f32::max);
        let least = c[..3].iter().copied().fold(1.0, f32::min);
        assert!(most >= 0.9, "{e:?} is bright: {c:?}");
        assert!(least < 0.9, "{e:?} is a colour, not white: {c:?}");
    }
}

#[test]
#[allow(clippy::float_cmp)]
fn a_saved_effect_keeps_its_colour_and_one_saved_without_stays_white() {
    use crate::project::{Source, SourceKind};
    let colour = |line: &str| {
        let text = format!(
            "id = \"fx\"\nkind = \"room\"\nprojector = \"left\"\neffect = \"fireflies\"\n{line}"
        );
        match toml::from_str::<Source>(&text).unwrap().kind {
            SourceKind::Room { color, .. } => color,
            other => panic!("not a room source: {other:?}"),
        }
    };
    let saved = [0.25, 0.5, 0.75, 1.0];
    assert_eq!(colour("color = [0.25, 0.5, 0.75, 1.0]"), saved);
    assert_eq!(colour("color = [1.0, 1.0, 1.0, 1.0]"), [1.0; 4]);
    assert_eq!(colour(""), [1.0; 4], "as it always opened");
}

/// A room effect as a project file names it.
#[derive(Debug, Serialize, Deserialize)]
struct Named {
    effect: RoomEffect,
}

#[test]
fn a_setup_round_trips_through_toml() {
    let mut setup = CameraSetup {
        device: "Integrated Camera".into(),
        draw_device: "Desk webcam".into(),
        view: crate::camview::CameraView {
            turn: 90,
            mirror: false,
            crop: Some([388, 0, 893, 720]),
        },
        hand_ring_live: true,
        ..CameraSetup::default()
    };
    setup
        .zones
        .push(Zone::rect("path", Vec2::new(0.0, 0.5), Vec2::new(0.3, 1.0)));
    setup.map.learn(
        crate::cammap::CamKey::Zone {
            zone: "path".into(),
        },
        "/cue/go",
        crate::midimap::MidiMode::Button,
    );
    let text = toml::to_string(&setup).unwrap();
    let back: CameraSetup = toml::from_str(&text).unwrap();
    assert_eq!(back, setup);
}

#[test]
fn old_shows_load_and_roles_resolve_cleanly() {
    let old: CameraSetup = toml::from_str("device = \"Phone\"\n").unwrap();
    assert!(old.views.is_empty());
    assert!(!old.hand_ring_live, "no audience sees it unasked");
    assert_eq!(old.camera_for(CameraRole::Main).as_deref(), Some("Phone"));
    assert_eq!(old.camera_for(CameraRole::SecondView), None);
    assert_eq!(old.all_slots().len(), 1);

    let mut multi = CameraSetup::default();
    multi.views.push(CameraSlot {
        id: "sofa".into(),
        name: "Sofa ActionCam".into(),
        kind: CameraKind::ActionCam {
            address: "192.168.100.1".into(),
            adapter: Some("Wi-Fi 2".into()),
            exposure: None,
        },
        role: CameraRole::AudienceView,
        view: crate::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: crate::project::NightVisionMode::default(),
    });
    assert_eq!(multi.view_cameras().len(), 1);
    assert_eq!(
        multi.camera_for(CameraRole::AudienceView).as_deref(),
        Some("actioncam://192.168.100.1:8080?adapter=Wi-Fi 2")
    );
    assert_eq!(
        multi.views[0].kind.stream_key(),
        "actioncam://192.168.100.1:8080?adapter=Wi-Fi 2"
    );
    let bound = CameraKind::ActionCam {
        address: "192.168.100.1".into(),
        adapter: Some("192.168.100.20".into()),
        exposure: None,
    };
    assert_eq!(
        bound.stream_key(),
        "actioncam://192.168.100.1:8080?bind=192.168.100.20"
    );
    let serialized = toml::to_string(&multi).unwrap();
    let back: CameraSetup = toml::from_str(&serialized).unwrap();
    assert_eq!(back, multi);
}
