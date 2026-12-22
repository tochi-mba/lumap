use super::*;
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use proptest::prelude::*;

#[test]
fn serde_defaults_for_optional_fields() {
    let text = r#"
schema_version = 1
[[sources]]
id = "s"
kind = "spout"
[[outputs]]
id = "o"
width = 10
height = 10
[[surfaces]]
id = "a"
output = "o"
source = "s"
"#;
    let p = Project::from_toml(text).unwrap();
    assert_eq!(
        p.sources[0].kind,
        SourceKind::Spout {
            sender: String::new()
        }
    );
    let s = &p.surfaces[0];
    assert!(s.visible && s.opacity == 1.0 && s.z == 0 && s.masks.is_empty());
    assert_eq!(s.blend_mode, BlendMode::Normal);
    assert_eq!(s.crop, Crop::default());
    assert_eq!(s.warp, WarpKind::default());
    assert_eq!(p.outputs[0].color, ColorAdjust::default());
    assert_eq!(p.outputs[0].placement, None);
    assert_eq!(p.master, 1.0);
    assert!(!p.blackout);
    let img: Source = toml::from_str("id = \"i\"\nkind = \"image\"\npath = \"x.png\"").unwrap();
    assert_eq!(
        img.kind,
        SourceKind::Image {
            path: "x.png".into()
        }
    );
    let pl: Placement = toml::from_str("monitor = \"m\"").unwrap();
    assert_eq!(
        pl,
        Placement {
            monitor: "m".into(),
            x: 0,
            y: 0
        }
    );
    for pat in ["grid", "bars", "checker", "ramp"] {
        let s: Source = toml::from_str(&format!(
            "id = \"p\"\nkind = \"test_pattern\"\npattern = \"{pat}\""
        ))
        .unwrap();
        assert!(matches!(s.kind, SourceKind::TestPattern { .. }));
    }
}

proptest! {
    #[test]
    fn opacity_patches_always_land_in_range(v in -10.0f64..10.0) {
        let mut p = demo_project();
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse("/surface/logo/opacity").unwrap(),
            value: ParamValue::Number(v),
        }).unwrap();
        prop_assert!((0.0..=1.0).contains(&p.surfaces[2].opacity));
        prop_assert!(p.is_valid());
    }

    #[test]
    fn toml_round_trip_preserves_any_name(name in "[a-zA-Z0-9 _-]{0,20}") {
        let mut p = demo_project();
        p.name = name;
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        prop_assert_eq!(back, p);
    }
}

#[test]
fn room_views_and_room_edges_validate_round_trip_and_take_a_live_speed() {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "edges".into(),
        kind: SourceKind::RoomEdges {
            projector: "left".into(),
            color: [1.0; 4],
            speed: 1.0,
        },
    });
    p.sources.push(Source {
        id: "room".into(),
        kind: SourceKind::RoomView {
            content: "edges".into(),
        },
    });
    assert!(p.is_valid(), "{:?}", p.validate());
    assert_eq!(Project::from_toml(&p.to_toml().unwrap()).unwrap(), p);
    assert!(p.source_in_use("edges"), "the room view shows it");
    assert!(!p.source_in_use("room"), "nothing shows the room view yet");
    assert_eq!(p.source("room").map(|s| s.kind.label()), Some("room-view"));
    assert_eq!(
        p.source("edges").map(|s| s.kind.label()),
        Some("room-edges")
    );
    // A minimal file: colour and speed take their defaults.
    let text =
        "schema_version = 1\n[[sources]]\nid = \"e\"\nkind = \"room_edges\"\nprojector = \"p\"\n";
    let e = Project::from_toml(text).unwrap();
    assert_eq!(
        e.sources[0].kind,
        SourceKind::RoomEdges {
            projector: "p".into(),
            color: [1.0; 4],
            speed: 1.0
        }
    );
    // The light's speed is live.
    let address = ParamAddress::parse("/source/edges/speed").unwrap();
    p.apply_patch(&ParamPatch {
        address: address.clone(),
        value: ParamValue::Number(2.5),
    })
    .unwrap();
    assert_eq!(p.get_param(&address), Some(ParamValue::Number(2.5)));
    assert!(p
        .get_param(&ParamAddress::parse("/source/room/speed").unwrap())
        .is_none());
    // What a room view or room edges may not name.
    let errors = |p: &Project| {
        p.validate()
            .into_iter()
            .filter(|i| i.error)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
    };
    let mut bad = p.clone();
    if let SourceKind::RoomView { content } = &mut bad.sources.last_mut().unwrap().kind {
        *content = "ghost".into();
    }
    assert!(
        errors(&bad)
            .iter()
            .any(|e| e.contains("unknown source \"ghost\"")),
        "{:?}",
        errors(&bad)
    );
    bad.sources.push(Source {
        id: "loop".into(),
        kind: SourceKind::RoomView {
            content: "room".into(),
        },
    });
    assert!(
        errors(&bad).iter().any(|e| e.contains("another room view")),
        "{:?}",
        errors(&bad)
    );
    let mut far = p.clone();
    let edges = far.sources.len() - 2;
    if let SourceKind::RoomEdges { projector, .. } = &mut far.sources[edges].kind {
        *projector = "nowhere".into();
    }
    assert!(
        errors(&far)
            .iter()
            .any(|e| e.contains("unknown output \"nowhere\"")),
        "{:?}",
        errors(&far)
    );
}

#[test]
fn a_surface_can_be_cropped_live_and_the_crop_stays_inside_its_source() {
    let mut p = demo_project();
    let set = |p: &mut Project, a: &str, v: f64| {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(a).unwrap(),
            value: ParamValue::Number(v),
        })
    };
    let get = |p: &Project, a: &str| p.get_param(&ParamAddress::parse(a).unwrap());
    let id = p.surfaces[0].id.clone();
    let at = |axis: &str| format!("/surface/{id}/crop/{axis}");
    set(&mut p, &at("w"), 0.5).unwrap();
    set(&mut p, &at("x"), 0.25).unwrap();
    assert_eq!(get(&p, &at("x")), Some(ParamValue::Number(0.25)));
    assert_eq!(get(&p, &at("w")), Some(ParamValue::Number(0.5)));
    // Pushed past the source's edge, the box shrinks rather than leaving it.
    set(&mut p, &at("x"), 0.8).unwrap();
    let c = p.surfaces[0].crop;
    assert!(
        (c.x - 0.8).abs() < 1e-9 && (c.w - 0.2).abs() < 1e-9,
        "{c:?}"
    );
    set(&mut p, &at("w"), 5.0).unwrap();
    assert!((p.surfaces[0].crop.w - 0.2).abs() < 1e-9);
    set(&mut p, &at("h"), 0.0).unwrap();
    assert!((p.surfaces[0].crop.h - 0.01).abs() < 1e-9, "never empty");
    set(&mut p, &at("y"), -1.0).unwrap();
    assert_eq!(get(&p, &at("y")), Some(ParamValue::Number(0.0)));
    assert!(set(&mut p, &at("q"), 0.5).is_err());
    assert_eq!(get(&p, &at("q")), None);
    assert!(set(&mut p, &at("x"), f64::NAN).is_err());
    assert!(p.validate().iter().all(|i| !i.error));
}

#[test]
fn a_notice_glow_has_the_banner_defaults_and_a_live_peak() {
    let mut p = Project::default();
    let glow: Source = toml::from_str("id = \"hall\"\nkind = \"notice_glow\"\n").unwrap();
    assert_eq!(
        glow.kind,
        SourceKind::NoticeGlow {
            color: [1.0, 0.82, 0.55, 1.0],
            peak: 0.6,
            speed: 2.5,
            passes: 2,
            wide: 4.0,
            images: true,
            style: BannerStyle::Rich,
        }
    );
    assert_eq!(glow.kind.label(), "notice-glow");
    p.sources.push(glow);
    let at = ParamAddress::parse("/source/hall/peak").unwrap();
    let set = |p: &mut Project, v: f64| {
        p.apply_patch(&ParamPatch {
            address: at.clone(),
            value: ParamValue::Number(v),
        })
    };
    set(&mut p, 0.25).unwrap();
    assert_eq!(p.get_param(&at), Some(ParamValue::Number(0.25)));
    set(&mut p, 3.0).unwrap();
    assert_eq!(
        p.get_param(&at),
        Some(ParamValue::Number(1.0)),
        "kept to 0..1"
    );
    let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(back.sources, p.sources);
}

#[test]
fn a_banner_shows_pictures_unless_told_not_to() {
    let mut p = Project::default();
    let banner: Source = toml::from_str(
        "id = \"top\"
kind = \"notifications\"
",
    )
    .unwrap();
    let SourceKind::Notifications {
        images, image_peak, ..
    } = banner.kind
    else {
        panic!("a banner")
    };
    assert!(images);
    assert!((image_peak - NOTICE_IMAGE_PEAK).abs() < f32::EPSILON);
    p.sources.push(banner);
    // The defaults are not written, so an old file saves as it was.
    assert!(!p.to_toml().unwrap().contains("images"));
    let images = ParamAddress::parse("/source/top/images").unwrap();
    p.apply_patch(&ParamPatch {
        address: images.clone(),
        value: ParamValue::Bool(false),
    })
    .unwrap();
    assert_eq!(p.get_param(&images), Some(ParamValue::Bool(false)));
    let peak = ParamAddress::parse("/source/top/image_peak").unwrap();
    p.apply_patch(&ParamPatch {
        address: peak.clone(),
        value: ParamValue::Number(2.0),
    })
    .unwrap();
    assert_eq!(p.get_param(&peak), Some(ParamValue::Number(1.0)));
    let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(back.sources, p.sources);
}

#[test]
fn a_banner_frames_its_pictures_and_each_setting_is_live() {
    let mut p = Project::default();
    let banner: Source = toml::from_str("id = \"top\"\nkind = \"notifications\"\n").unwrap();
    let SourceKind::Notifications { picture, .. } = banner.kind else {
        panic!("a banner")
    };
    assert_eq!(picture, PictureFrame::default());
    assert!((picture.picture_scale - PICTURE_SCALE).abs() < f32::EPSILON);
    assert!(picture.frame && picture.text_follows_frame);
    assert_eq!(picture.frame_harmony, FrameHarmony::Auto);
    p.sources.push(banner);
    let saved = p.to_toml().unwrap();
    for name in ["picture_scale", "frame", "text_follows_frame"] {
        assert!(!saved.contains(name), "a default is not written: {name}");
    }
    let set = |p: &mut Project, name: &str, value: ParamValue| {
        let address = ParamAddress::parse(&format!("/source/top/{name}")).unwrap();
        p.apply_patch(&ParamPatch {
            address: address.clone(),
            value,
        })
        .unwrap();
        p.get_param(&address).unwrap()
    };
    assert_eq!(
        set(&mut p, "picture_scale", ParamValue::Number(5.0)),
        ParamValue::Number(f64::from(PICTURE_SCALE_RANGE.1))
    );
    assert_eq!(
        set(&mut p, "picture_scale", ParamValue::Number(0.75)),
        ParamValue::Number(0.75)
    );
    assert_eq!(
        set(&mut p, "frame", ParamValue::Bool(false)),
        ParamValue::Bool(false)
    );
    assert_eq!(
        set(&mut p, "text_follows_frame", ParamValue::Bool(false)),
        ParamValue::Bool(false)
    );
    assert_eq!(
        set(&mut p, "frame_harmony", ParamValue::Text("Split".into())),
        ParamValue::Text("split".into())
    );
    assert_eq!(
        set(&mut p, "frame_harmony", ParamValue::Number(2.0)),
        ParamValue::Text("complementary".into())
    );
    let harmony = ParamAddress::parse("/source/top/frame_harmony").unwrap();
    assert!(p
        .apply_patch(&ParamPatch {
            address: harmony,
            value: ParamValue::Text("clashing".into()),
        })
        .is_err());
    // Written beside the banner's other settings, and read back the same.
    let saved = p.to_toml().unwrap();
    assert!(
        saved.contains("frame_harmony = \"complementary\""),
        "{saved}"
    );
    assert!(saved.contains("picture_scale = 0.75"), "{saved}");
    let back = Project::from_toml(&saved).unwrap();
    assert_eq!(back.sources, p.sources);
    // A file written by hand reads the same way.
    let hand: Source = toml::from_str(
        "id = \"top\"
kind = \"notifications\"
frame = false
frame_harmony = \"analogous\"
picture_scale = 1
",
    )
    .unwrap();
    let SourceKind::Notifications { picture, .. } = hand.kind else {
        panic!("a banner")
    };
    assert!(!picture.frame);
    assert_eq!(picture.frame_harmony, FrameHarmony::Analogous);
    assert!((picture.picture_scale - 1.0).abs() < f32::EPSILON);
}

#[test]
fn output_color_gain_params_round_trip_and_omit_default() {
    let mut p = demo_project();
    assert!(!p.to_toml().unwrap().contains("gain"));
    for (axis, val) in [("r", 0.76), ("g", 1.0), ("b", 0.79)] {
        let addr = ParamAddress::parse(&format!("/output/left/gain/{axis}")).unwrap();
        p.apply_patch(&ParamPatch {
            address: addr.clone(),
            value: ParamValue::Number(val),
        })
        .unwrap();
        assert_eq!(p.get_param(&addr), Some(ParamValue::Number(val)));
    }
    let saved = p.to_toml().unwrap();
    assert!(saved.contains("gain"), "{saved}");
    let back = Project::from_toml(&saved).unwrap();
    assert_eq!(back.output("left").unwrap().color.gain, [0.76, 1.0, 0.79]);
}

#[test]
fn mixing_in_linear_light_is_off_until_asked_for_and_saves() {
    let mut p = demo_project();
    assert!(!p.to_toml().unwrap().contains("linear_light"));
    let addr = ParamAddress::parse("/output/left/linear_light").unwrap();
    assert_eq!(p.get_param(&addr), Some(ParamValue::Bool(false)));
    p.apply_patch(&ParamPatch {
        address: addr.clone(),
        value: ParamValue::Bool(true),
    })
    .unwrap();
    assert_eq!(p.get_param(&addr), Some(ParamValue::Bool(true)));
    let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert!(back.output("left").unwrap().color.linear_light);
    assert!(!back.output("right").unwrap().color.linear_light);
}

#[test]
fn a_show_with_every_widget_saves_and_opens_again() {
    use crate::project::{widget::WidgetKind, Source, WidgetConfig};
    let mut p = demo_project();
    for (n, kind) in WidgetKind::ALL.into_iter().enumerate() {
        p.sources.push(Source {
            id: format!("widget-{n}"),
            kind: SourceKind::Widget(WidgetConfig::preset(kind)),
        });
    }
    let saved = p.to_toml().unwrap();
    let back = Project::from_toml(&saved).unwrap();
    assert_eq!(back.sources, p.sources);

    // What lumap 0.14.0 wrote: the widget's own kind under a second `kind` key.
    let broken = saved.replace("\nwidget = ", "\nkind = ");
    assert!(toml::from_str::<toml::Table>(&broken).is_err());
    assert_eq!(Project::from_toml(&broken).unwrap().sources, p.sources);
    // A file with nothing to mend is not touched.
    assert_eq!(widget::repair_widget_sources(&saved), saved);
}

#[test]
fn a_new_show_guards_go_and_an_old_file_keeps_what_it_has() {
    // The app's new show ignores a doubled GO for 0.3 s, and saves that.
    let fresh = Project::new_show();
    assert_eq!(fresh.go_guard, NEW_SHOW_GO_GUARD);
    assert_eq!(fresh.go_guard, 0.3);
    let text = fresh.to_toml().unwrap();
    assert!(text.contains("go_guard = 0.3"), "{text}");
    assert_eq!(Project::from_toml(&text).unwrap().go_guard, 0.3);
    // A file saved before the guard had a default has none, and gets none.
    let old = "schema_version = 2\nname = \"last year\"\n";
    let old = Project::from_toml(old).unwrap();
    assert_eq!(old.go_guard, 0.0);
    assert!(!old.to_toml().unwrap().contains("go_guard"));
    // Switched off in a new show, it stays off when the show is opened again.
    let off = Project {
        go_guard: 0.0,
        ..Project::new_show()
    };
    let back = Project::from_toml(&off.to_toml().unwrap()).unwrap();
    assert_eq!(back.go_guard, 0.0);
}
