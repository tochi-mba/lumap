use super::*;
use crate::blend::EdgeBlend;
use crate::geom::Vec2;
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::undo::KeyedValues;

#[test]
fn demo_project_is_valid_and_round_trips() {
    let p = demo_project();
    assert_eq!(p.validate(), Vec::<Issue>::new());
    assert!(p.is_valid());
    let text = p.to_toml().unwrap();
    assert!(text.starts_with("schema_version = 2"), "{text}");
    let back = Project::from_toml(&text).unwrap();
    assert_eq!(back, p);
    assert_eq!(
        p.surfaces_for_output("right")
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        ["wall-right", "logo"]
    );
    assert!(p.surfaces_for_output("nope").is_empty());
    assert_eq!(p.source("grid").map(|s| s.id.as_str()), Some("grid"));
    assert!(p.output("missing").is_none());
}

#[test]
fn save_and_load_are_atomic_and_create_dirs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("show.lumap.toml");
    let p = demo_project();
    p.save(&path).unwrap();
    assert_eq!(Project::load(&path).unwrap(), p);
    let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(leftovers, ["show.lumap.toml"], "no temp file left behind");
    // Overwrite keeps working.
    let mut p2 = p.clone();
    p2.name = "renamed".into();
    p2.save(&path).unwrap();
    assert_eq!(Project::load(&path).unwrap().name, "renamed");
    // A blocked temp file leaves the target whole (fails with a plain fs::write).
    let tmp_name = format!(".show.lumap.toml.tmp-{}", std::process::id());
    let tmp = path.parent().unwrap().join(tmp_name);
    std::fs::create_dir(&tmp).unwrap();
    p2.name = "blocked".into();
    assert!(matches!(p2.save(&path), Err(ProjectError::Io(_))));
    assert_eq!(Project::load(&path).unwrap().name, "renamed");
    std::fs::remove_dir(&tmp).unwrap();
    // Saving into a path whose parent is a file fails cleanly.
    let bad = path.join("child.toml");
    assert!(matches!(p.save(&bad), Err(ProjectError::Io(_))));
    assert!(matches!(
        Project::load(&dir.path().join("none.toml")),
        Err(ProjectError::Io(_))
    ));
    // A bare file name saves into the current directory.
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    p.save(Path::new("bare.toml")).unwrap();
    std::env::set_current_dir(cwd).unwrap();
    assert!(dir.path().join("bare.toml").exists());
}

#[test]
fn validate_reports_every_problem() {
    let mut p = demo_project();
    p.surfaces[0].output = "ghost".into();
    p.surfaces[0].source = "ghost".into();
    p.surfaces[0].opacity = 2.0;
    p.surfaces[1].masks.push(Mask::hole(vec![Vec2::ZERO]));
    p.outputs[0].width = 0;
    p.outputs[1].height = 20000;
    p.outputs.push(p.outputs[1].clone());
    p.sources[0].id = "bad id".into();
    if let WarpKind::Quad(q) = &mut p.surfaces[2].warp {
        q.corners[1] = q.corners[0];
    }
    p.schema_version = 99;
    let issues = p.validate();
    let msgs: Vec<String> = issues.iter().map(ToString::to_string).collect();
    let expect = [
        "error: schema_version 99 is newer than 2",
        "error: source id \"bad id\" must match",
        "error: duplicate output id \"right\"",
        "error: output \"left\" has a zero dimension",
        "warning: output \"right\" is larger than 16384px",
        "error: surface \"wall-left\" references unknown output \"ghost\"",
        "error: surface \"wall-left\" references unknown source \"ghost\"",
        "warning: surface \"wall-left\" opacity 2 is outside [0,1]",
        "error: surface \"wall-right\" mask 0 needs at least three finite points",
        "error: surface \"logo\" warp is invalid",
    ];
    for e in expect {
        assert!(
            msgs.iter().any(|m| m.starts_with(e)),
            "missing {e:?} in {msgs:#?}"
        );
    }
    assert!(!p.is_valid());
    let empty = Project::default();
    assert_eq!(
        empty.validate(),
        vec![Issue::warn("project has no outputs")]
    );
    assert!(empty.is_valid());
}

#[test]
fn migrates_schema_zero() {
    let legacy = r#"
name = "old show"
[[outputs]]
id = "a"
size = [1280, 720]
[[surfaces]]
id = "s"
output = "a"
source = "x"
alpha = 0.5
[[sources]]
id = "x"
kind = "solid"
color = [1.0, 0.0, 0.0, 1.0]
"#;
    let p = Project::from_toml(legacy).unwrap();
    assert_eq!(p.schema_version, 2);
    assert_eq!((p.outputs[0].width, p.outputs[0].height), (1280, 720));
    assert_eq!(p.surfaces[0].opacity, 0.5);
    assert!(p.is_valid());
    // Migration applies defaults for everything else.
    assert_eq!(p.outputs[0].blend, EdgeBlend::none());
    assert!(p.outputs[0].enabled);
    // A malformed size is dropped and then the schema rejects the missing width.
    let bad = "[[outputs]]\nid = \"a\"\nsize = [1]\n";
    assert!(matches!(
        Project::from_toml(bad),
        Err(ProjectError::Parse(_))
    ));
    // alpha never overrides an explicit opacity.
    let both = "[[surfaces]]\nid=\"s\"\noutput=\"a\"\nsource=\"x\"\nalpha=0.5\nopacity=0.9\n";
    assert_eq!(Project::from_toml(both).unwrap().surfaces[0].opacity, 0.9);
}

#[test]
fn rejects_newer_and_malformed_versions() {
    let err = Project::from_toml("schema_version = 3").unwrap_err();
    assert!(matches!(
        err,
        ProjectError::TooNew {
            found: 3,
            supported: 2
        }
    ));
    assert!(err.to_string().contains("newer"));
    let err = Project::from_toml("schema_version = \"one\"").unwrap_err();
    assert!(matches!(err, ProjectError::Parse(_)));
    assert!(Project::from_toml("schema_version = -1").is_err());
    assert!(Project::from_toml("this is not toml [").is_err());
    assert!(Project::from_toml("schema_version = 1\n[[outputs]]\nid = 5\n").is_err());
}

#[test]
fn params_get_and_set() {
    let mut p = demo_project();
    let set = |p: &mut Project, a: &str, v: ParamValue| {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(a).unwrap(),
            value: v,
        })
    };
    let get = |p: &Project, a: &str| p.get_param(&ParamAddress::parse(a).unwrap());

    set(&mut p, "/show/blackout", ParamValue::Bool(true)).unwrap();
    assert_eq!(get(&p, "/show/blackout"), Some(ParamValue::Bool(true)));
    set(&mut p, "/show/master", ParamValue::Number(7.0)).unwrap();
    assert_eq!(
        get(&p, "/show/master"),
        Some(ParamValue::Number(1.0)),
        "clamped"
    );
    // The songs' level and the GO guard are parameters too, clamped to what they can be.
    assert_eq!(get(&p, "/music/volume"), Some(ParamValue::Number(1.0)));
    set(&mut p, "/music/volume", ParamValue::Number(0.4)).unwrap();
    assert_eq!(get(&p, "/music/volume"), Some(ParamValue::Number(0.4)));
    set(&mut p, "/music/volume", ParamValue::Number(-3.0)).unwrap();
    assert_eq!(p.music_volume, 0.0);
    assert_eq!(
        get(&p, "/show/go_guard"),
        Some(ParamValue::Number(DEFAULT_GO_GUARD))
    );
    set(&mut p, "/show/go_guard", ParamValue::Number(0.5)).unwrap();
    assert_eq!(get(&p, "/show/go_guard"), Some(ParamValue::Number(0.5)));
    set(&mut p, "/show/go_guard", ParamValue::Number(99.0)).unwrap();
    assert_eq!(p.go_guard, MAX_GO_GUARD);
    // A switch counts as a number here (on is full), so only words that are no number are refused.
    set(&mut p, "/music/volume", ParamValue::Bool(true)).unwrap();
    assert_eq!(p.music_volume, 1.0);
    assert!(set(&mut p, "/music/volume", ParamValue::Text("loud".into())).is_err());
    assert!(set(&mut p, "/show/go_guard", ParamValue::Number(f64::NAN)).is_err());
    p.music_volume = 1.0;
    p.go_guard = 0.0;

    set(
        &mut p,
        "/surface/logo/opacity",
        ParamValue::Text("0.25".into()),
    )
    .unwrap();
    assert_eq!(
        get(&p, "/surface/logo/opacity"),
        Some(ParamValue::Number(0.25))
    );
    set(&mut p, "/surface/logo/visible", ParamValue::Number(0.0)).unwrap();
    assert_eq!(
        get(&p, "/surface/logo/visible"),
        Some(ParamValue::Bool(false))
    );
    set(&mut p, "/surface/logo/z", ParamValue::Number(-3.0)).unwrap();
    assert_eq!(get(&p, "/surface/logo/z"), Some(ParamValue::Number(-3.0)));
    set(&mut p, "/surface/logo/corner/2/x", ParamValue::Number(0.77)).unwrap();
    assert_eq!(
        get(&p, "/surface/logo/corner/2/x"),
        Some(ParamValue::Number(0.77))
    );
    set(&mut p, "/surface/logo/corner/2/y", ParamValue::Number(0.66)).unwrap();
    assert_eq!(
        get(&p, "/surface/logo/corner/2/y"),
        Some(ParamValue::Number(0.66))
    );

    set(&mut p, "/output/left/enabled", ParamValue::Bool(false)).unwrap();
    assert_eq!(
        get(&p, "/output/left/enabled"),
        Some(ParamValue::Bool(false))
    );
    for (a, v, want) in [
        ("/output/left/brightness", 9.0, 4.0),
        ("/output/left/contrast", -1.0, 0.0),
        ("/output/left/gamma", 0.0, 0.2),
        ("/output/left/blend/gamma", 10.0, 4.0),
        ("/output/left/blend/left/width", 0.3, 0.3),
        ("/output/left/blend/right/width", 2.0, 1.0),
        ("/output/left/blend/top/width", 0.1, 0.1),
        ("/output/left/blend/bottom/width", 0.2, 0.2),
    ] {
        set(&mut p, a, ParamValue::Number(v)).unwrap();
        assert_eq!(get(&p, a), Some(ParamValue::Number(want)), "{a}");
    }

    // Unknown and bad.
    for a in [
        "/nope",
        "/show/nope",
        "/surface/ghost/opacity",
        "/surface/logo/nope",
        "/surface/logo/corner/9/x",
        "/surface/logo/corner/x/x",
        "/surface/logo/corner/1/z",
        "/output/ghost/enabled",
        "/output/left/nope",
        "/output/left/blend/diagonal/width",
    ] {
        assert!(
            matches!(
                set(&mut p, a, ParamValue::Number(1.0)),
                Err(ProjectError::UnknownParam(_))
            ),
            "{a}"
        );
        assert_eq!(get(&p, a), None, "{a}");
    }
    let err = set(
        &mut p,
        "/surface/logo/opacity",
        ParamValue::Text("loud".into()),
    )
    .unwrap_err();
    assert!(matches!(err, ProjectError::BadValue(..)));
    assert!(err.to_string().contains("cannot take value"));
    assert!(set(&mut p, "/show/blackout", ParamValue::Text("maybe".into())).is_err());

    // Corner params only exist on quads.
    p.surfaces[2].warp = WarpKind::Bezier(crate::warp::BezierMesh::flat(1, 1).unwrap());
    assert_eq!(get(&p, "/surface/logo/corner/0/x"), None);
    assert!(set(&mut p, "/surface/logo/corner/0/x", ParamValue::Number(0.0)).is_err());
}

#[test]
fn non_finite_numbers_are_refused_everywhere() {
    let mut p = demo_project();
    let before = p.clone();
    let mut addresses: Vec<String> = crate::cues::capture(&p)
        .into_iter()
        .filter(|(_, v)| matches!(v, ParamValue::Number(_)))
        .map(|(a, _)| a)
        .collect();
    addresses.extend([
        "/show/master".into(),
        "/surface/logo/z".into(),
        "/surface/logo/corner/0/x".into(),
    ]);
    assert!(addresses.iter().any(|a| a == "/show/master"));
    for a in &addresses {
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let err = p
                .apply_patch(&ParamPatch {
                    address: ParamAddress::parse(a).unwrap(),
                    value: ParamValue::Number(v),
                })
                .unwrap_err();
            assert!(matches!(err, ProjectError::BadValue(..)), "{a} = {v}");
        }
    }
    assert_eq!(p, before, "nothing changed");
    assert!(p.is_valid());
}

#[test]
fn layer_order_is_rounded_and_bounded() {
    let mut p = demo_project();
    let mut set_z = |v: f64| {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse("/surface/logo/z").unwrap(),
            value: ParamValue::Number(v),
        })
        .unwrap();
        p.surface("logo").unwrap().z
    };
    assert_eq!(set_z(2.6), 3);
    assert_eq!(set_z(1e12), 100_000);
    assert_eq!(set_z(-1e12), -100_000);
}

#[test]
fn validate_flags_non_finite_values() {
    let mut p = demo_project();
    p.master = f64::NAN;
    p.surfaces[0].opacity = f64::INFINITY;
    let mut cue = crate::cues::Cue {
        role: None,
        wait_for_go: false,
        id: "bad".into(),
        name: "Bad".into(),
        fade_seconds: 0.0,
        follow_seconds: None,
        values: std::collections::BTreeMap::new(),
    };
    cue.values
        .insert("/show/master".into(), ParamValue::Number(f64::NAN));
    p.cues.push(cue);
    let issues: Vec<String> = p
        .validate()
        .into_iter()
        .filter(|i| i.error)
        .map(|i| i.message)
        .collect();
    assert!(issues
        .iter()
        .any(|m| m == "/show/master is not a finite number"));
    assert!(issues
        .iter()
        .any(|m| m.contains("opacity is not a finite number")));
    assert!(issues
        .iter()
        .any(|m| m.starts_with("cue \"bad\" stores /show/master")));
    assert!(!p.is_valid());
}

#[test]
fn a_generator_and_a_solid_colour_have_live_colour_parts() {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "gen".into(),
        kind: SourceKind::Generator {
            pattern: GeneratorKind::Plasma,
            speed: 1.0,
            color: [1.0, 0.5, 0.25, 1.0],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: LookTuning::default(),
        },
    });
    p.sources.push(Source {
        id: "fill".into(),
        kind: SourceKind::Solid { color: [0.0; 4] },
    });
    let set = |p: &mut Project, a: &str, v: ParamValue| {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(a).unwrap(),
            value: v,
        })
    };
    let get = |p: &Project, a: &str| p.get_param(&ParamAddress::parse(a).unwrap());
    assert_eq!(
        get(&p, "/source/gen/color/g"),
        Some(ParamValue::Number(0.5))
    );
    assert_eq!(
        get(&p, "/source/gen/color/b"),
        Some(ParamValue::Number(0.25))
    );
    set(&mut p, "/source/gen/color/r", ParamValue::Number(0.75)).unwrap();
    set(&mut p, "/source/fill/color/a", ParamValue::Number(4.0)).unwrap();
    set(&mut p, "/source/fill/color/b", ParamValue::Number(-1.0)).unwrap();
    assert_eq!(
        get(&p, "/source/gen/color/r"),
        Some(ParamValue::Number(0.75))
    );
    assert_eq!(
        get(&p, "/source/fill/color/a"),
        Some(ParamValue::Number(1.0)),
        "clamped to 0..1"
    );
    assert_eq!(
        get(&p, "/source/fill/color/b"),
        Some(ParamValue::Number(0.0))
    );
    assert_eq!(get(&p, "/source/gen/color/x"), None);
    assert!(set(&mut p, "/source/gen/color/x", ParamValue::Number(0.5)).is_err());
    // A switch is a number (on is full), so only words that are no number are refused.
    assert!(set(
        &mut p,
        "/source/gen/color/r",
        ParamValue::Text("red".into())
    )
    .is_err());
    assert_eq!(get(&p, "/source/grid/color/r"), None, "a pattern has none");
}

#[test]
fn source_transport_params() {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "clip".into(),
        kind: SourceKind::Video {
            path: "clip.mp4".into(),
            playback: Playback::default(),
        },
    });
    p.sources.push(Source {
        id: "gen".into(),
        kind: SourceKind::Generator {
            pattern: GeneratorKind::Plasma,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: LookTuning::default(),
        },
    });
    let set = |p: &mut Project, a: &str, v: ParamValue| {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(a).unwrap(),
            value: v,
        })
    };
    let get = |p: &Project, a: &str| p.get_param(&ParamAddress::parse(a).unwrap());
    assert_eq!(get(&p, "/source/clip/play"), Some(ParamValue::Bool(true)));
    set(&mut p, "/source/clip/play", ParamValue::Bool(false)).unwrap();
    assert!(p.source("clip").unwrap().kind.playback().unwrap().paused);
    set(&mut p, "/source/clip/loop", ParamValue::Bool(false)).unwrap();
    assert_eq!(get(&p, "/source/clip/loop"), Some(ParamValue::Bool(false)));
    set(&mut p, "/source/clip/speed", ParamValue::Number(99.0)).unwrap();
    assert_eq!(
        get(&p, "/source/clip/speed"),
        Some(ParamValue::Number(16.0))
    );
    assert_eq!(
        get(&p, "/source/clip/restart"),
        Some(ParamValue::Bool(false))
    );
    set(&mut p, "/source/clip/restart", ParamValue::Bool(true)).unwrap();
    assert_eq!(
        p.source("clip")
            .unwrap()
            .kind
            .playback()
            .unwrap()
            .restart_token,
        1
    );
    assert!(set(&mut p, "/source/clip/nope", ParamValue::Bool(true)).is_err());
    assert!(
        set(&mut p, "/source/grid/play", ParamValue::Bool(true)).is_err(),
        "patterns have no transport"
    );
    assert_eq!(get(&p, "/source/grid/play"), None);
    assert!(set(&mut p, "/source/ghost/play", ParamValue::Bool(true)).is_err());
    set(&mut p, "/source/gen/speed", ParamValue::Number(2.5)).unwrap();
    assert_eq!(get(&p, "/source/gen/speed"), Some(ParamValue::Number(2.5)));
    assert!(set(&mut p, "/source/gen/play", ParamValue::Bool(true)).is_err());
    assert!(set(&mut p, "/source/clip/speed", ParamValue::Text("x".into())).is_err());
    let text = p.to_toml().unwrap();
    assert!(
        !text.contains("restart_token"),
        "restart token is never saved"
    );
    let back = Project::from_toml(&text).unwrap();
    assert_eq!(
        back.source("clip").unwrap().kind.playback().unwrap().speed,
        16.0
    );
    let kinds = [
        SourceKind::Video {
            path: "v".into(),
            playback: Playback::default(),
        },
        SourceKind::Sequence {
            path: "d".into(),
            fps: 25.0,
            playback: Playback::default(),
        },
        SourceKind::Generator {
            pattern: GeneratorKind::Noise,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: LookTuning::default(),
        },
        SourceKind::Image { path: "i".into() },
        SourceKind::Spout {
            sender: String::new(),
        },
    ];
    assert_eq!(
        kinds.iter().map(SourceKind::label).collect::<Vec<_>>(),
        ["video", "sequence", "generator", "image", "spout"]
    );
    assert_eq!(kinds[1].path(), Some("d"));
    assert_eq!(kinds[2].path(), None);
    assert!(kinds[2].playback().is_none());
    let seq: Source = toml::from_str("id = \"s\"\nkind = \"sequence\"\npath = \"frames\"").unwrap();
    assert_eq!(
        seq.kind,
        SourceKind::Sequence {
            path: "frames".into(),
            fps: 25.0,
            playback: Playback::default()
        }
    );
    let g: Source =
        toml::from_str("id = \"g\"\nkind = \"generator\"\npattern = \"radar\"\n").unwrap();
    assert_eq!(
        g.kind,
        SourceKind::Generator {
            pattern: GeneratorKind::Radar,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: LookTuning::default(),
        }
    );
    assert_eq!(GeneratorKind::ALL.len(), 80);
    let names: std::collections::HashSet<_> =
        GeneratorKind::ALL.iter().map(|g| g.label()).collect();
    assert_eq!(names.len(), GeneratorKind::ALL.len(), "labels are unique");
    let candle: Source =
        toml::from_str("id = \"c\"\nkind = \"generator\"\npattern = \"candle\"\n").unwrap();
    assert!(matches!(
        candle.kind,
        SourceKind::Generator {
            pattern: GeneratorKind::Candle,
            ..
        }
    ));
    assert_eq!(GeneratorKind::Candle.category(), GeneratorCategory::Romance);
}

#[test]
fn the_seasonal_and_new_architectural_looks_read_and_audio_reactive_is_a_live_switch() {
    // The seasonal group, in the menu before the classics.
    assert_eq!(GeneratorCategory::ALL.len(), 9);
    assert_eq!(GeneratorCategory::Seasonal.label(), "Seasonal");
    let seasonal: Vec<GeneratorKind> = GeneratorKind::ALL
        .into_iter()
        .filter(|k| k.category() == GeneratorCategory::Seasonal)
        .collect();
    assert_eq!(
        seasonal,
        [
            GeneratorKind::CherryDrift,
            GeneratorKind::AutumnLanterns,
            GeneratorKind::FrostCrystal,
            GeneratorKind::WinterWindow,
            GeneratorKind::ChristmasTree,
            GeneratorKind::ChristmasFireside,
            GeneratorKind::TreeThatKnowsTheDate
        ]
    );
    assert_eq!(
        GeneratorKind::LissajousLaser.category(),
        GeneratorCategory::Party
    );
    assert_eq!(
        GeneratorKind::HearthEmbers.category(),
        GeneratorCategory::Nature
    );
    assert_eq!(
        GeneratorKind::BauhausGrid.category(),
        GeneratorCategory::Facade
    );
    // A file names them in snake case; a generator without the switch is not reactive, and
    // one that is says so.
    let g: Source = toml::from_str(
        "id = \"g\"
kind = \"generator\"
pattern = \"frost_crystal\"
audio_reactive = true
",
    )
    .unwrap();
    assert_eq!(
        g.kind,
        SourceKind::Generator {
            pattern: GeneratorKind::FrostCrystal,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: true,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: LookTuning::default(),
        }
    );
    let quiet: Source = toml::from_str(
        "id = \"q\"
kind = \"generator\"
pattern = \"crt_phosphor\"
",
    )
    .unwrap();
    assert!(matches!(
        quiet.kind,
        SourceKind::Generator {
            pattern: GeneratorKind::CrtPhosphor,
            audio_reactive: false,
            ..
        }
    ));
    // Off is not written; on is.
    assert!(!toml::to_string(&quiet).unwrap().contains("audio_reactive"));
    assert!(!toml::to_string(&quiet).unwrap().contains("beats_per_cycle"));
    assert!(toml::to_string(&g)
        .unwrap()
        .contains("audio_reactive = true"));

    // The beats a look keeps are a number, 0 for none.
    let mut beats = demo_project();
    beats.sources.push(Source {
        id: "floor".into(),
        ..quiet.clone()
    });
    let address = ParamAddress::parse("/source/floor/beats_per_cycle").unwrap();
    for (asked, kept) in [(4.0, 4.0), (900.0, 64.0), (-1.0, 0.0)] {
        beats
            .apply_patch(&ParamPatch {
                address: address.clone(),
                value: ParamValue::Number(asked),
            })
            .unwrap();
        assert_eq!(beats.get_param(&address), Some(ParamValue::Number(kept)));
    }
    // Live: OSC, MIDI and cues reach it as /source/<id>/audio_reactive, a bool or 0 and 1.
    let mut p = demo_project();
    p.sources.push(quiet);
    let address = "/source/q/audio_reactive";
    let get = |p: &Project, at: &str| p.get_param(&ParamAddress::parse(at).unwrap());
    assert_eq!(get(&p, address), Some(ParamValue::Bool(false)));
    let set = |p: &mut Project, value: ParamValue| {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(address).unwrap(),
            value,
        })
    };
    set(&mut p, ParamValue::Bool(true)).unwrap();
    assert_eq!(get(&p, address), Some(ParamValue::Bool(true)));
    set(&mut p, ParamValue::Number(0.0)).unwrap();
    assert_eq!(get(&p, address), Some(ParamValue::Bool(false)));
    set(&mut p, ParamValue::Number(1.0)).unwrap();
    assert_eq!(get(&p, address), Some(ParamValue::Bool(true)));
    assert!(set(&mut p, ParamValue::Text("loud".into())).is_err());
    // Only a generator has the switch: the demo's grid is a test pattern.
    let other = "/source/grid/audio_reactive";
    assert_eq!(get(&p, other), None);
    assert!(p
        .apply_patch(&ParamPatch {
            address: ParamAddress::parse(other).unwrap(),
            value: ParamValue::Bool(true),
        })
        .is_err());
}

#[test]
fn the_strobe_is_safe_as_it_comes_and_warns_when_it_is_not() {
    let strobe = GeneratorKind::Strobe;
    let at_rest = strobe.flashes_per_second(1.0).unwrap();
    assert!((at_rest - STROBE_FLASHES_PER_SECOND).abs() < 1e-6);
    assert!(at_rest <= 2.5, "{at_rest} flashes a second at speed 1");
    assert!(at_rest < PHOTOSAFE_FLASHES_PER_SECOND);
    assert_eq!(strobe.photosensitivity_warning(1.0), None);
    assert_eq!(
        strobe.photosensitivity_warning(1.1),
        None,
        "under 3 a second"
    );
    let fast = strobe.photosensitivity_warning(2.0).unwrap();
    assert!(fast.contains("5.0 times a second"), "{fast}");
    assert!(fast.contains("photosensitive epilepsy"), "{fast}");
    assert!(fast.contains("no faster than at speed 1.2"), "{fast}");
    assert!(
        strobe.photosensitivity_warning(-2.0).is_some(),
        "backwards is as fast"
    );

    let mut p = demo_project();
    let strobe_at = |speed: f32| Source {
        id: "strobe".into(),
        kind: SourceKind::Generator {
            pattern: GeneratorKind::Strobe,
            speed,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: LookTuning::default(),
        },
    };
    p.sources.push(strobe_at(1.0));
    assert!(p.validate().is_empty(), "{:?}", p.validate());
    p.sources.pop();
    p.sources.push(strobe_at(3.0));
    let issues = p.validate();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(!issues[0].error, "a warning: the show still runs");
    assert!(p.is_valid());
    let said = issues[0].to_string();
    assert!(
        said.starts_with("warning: source \"strobe\": Strobe would flash 7.5 times a second"),
        "{said}"
    );
}

#[test]
fn keyed_values_feed_undo() {
    use crate::undo::{History, SetValue};
    let mut p = demo_project();
    let mut h: History<Project> = History::default();
    let key = "/surface/logo/opacity";
    let before = p.get_param(&ParamAddress::parse(key).unwrap()).unwrap();
    h.push(
        &mut p,
        Box::new(SetValue {
            key: key.into(),
            before: before.clone(),
            after: ParamValue::Number(0.1),
        }),
    );
    assert_eq!(p.surfaces[2].opacity, 0.1);
    h.undo(&mut p);
    assert_eq!(p.surfaces[2].opacity, 0.8);
    // Keys that no longer resolve are ignored rather than panicking.
    p.set_keyed("/surface/gone/opacity", &ParamValue::Number(0.5));
    p.set_keyed("not an address", &ParamValue::Number(0.5));
    assert_eq!(p, demo_project());
}

#[test]
fn rename_rewrites_references_and_validates() {
    let mut p = demo_project();
    p.rename_output("left", "stage-left").unwrap();
    assert_eq!(p.surfaces[0].output, "stage-left");
    assert!(p.output("stage-left").is_some());
    p.rename_source("grid", "pattern").unwrap();
    assert_eq!(
        p.surfaces.iter().filter(|s| s.source == "pattern").count(),
        2
    );
    p.rename_surface("logo", "badge").unwrap();
    assert!(p.surface("badge").is_some());
    assert!(p.is_valid());
    assert!(p.rename_surface("badge", "bad id").is_err());
    assert!(
        p.rename_surface("badge", "bars").is_err(),
        "taken by a source"
    );
    assert!(
        p.rename_surface("badge", "badge").is_ok(),
        "same id is fine"
    );
    assert!(p.rename_surface("ghost", "x").is_err());
    assert!(p.rename_output("ghost", "x").is_err());
    assert!(p.rename_source("ghost", "x").is_err());
    assert!(p.id_in_use("badge") && !p.id_in_use("free"));
}

#[test]
fn placed_rects_and_blend_suggestions() {
    use crate::project::Placement;
    let mut p = demo_project();
    assert!(p.placed_rects().is_empty());
    assert_eq!(p.suggest_blends(), 0);
    p.outputs[0].placement = Some(Placement {
        monitor: "a".into(),
        x: 0,
        y: 0,
    });
    p.outputs[1].placement = Some(Placement {
        monitor: "b".into(),
        x: 1728,
        y: 0,
    });
    assert_eq!(p.placed_rects().len(), 2);
    assert_eq!(p.placed_rects()[1].1.x, 1728);
    assert_eq!(p.suggest_blends(), 2);
    assert!((p.outputs[0].blend.right.width - 0.1).abs() < 1e-9);
    assert!((p.outputs[1].blend.left.width - 0.1).abs() < 1e-9);
    assert_eq!(p.suggest_blends(), 0, "already matching");
    p.outputs[0].overlay = Some(Overlay::Grid);
    let text = p.to_toml().unwrap();
    assert!(text.contains("overlay = \"grid\""));
    assert!(!text.contains("overlay = \"none\""));
    let back = Project::from_toml(&text).unwrap();
    assert_eq!(back.outputs[0].overlay, Some(Overlay::Grid));
    assert_eq!(back.outputs[1].overlay, None);
}

#[test]
fn hand_written_files_need_only_the_fields_they_set() {
    let text = r#"
schema_version = 1
name = "minimal"
[[sources]]
id = "loop"
kind = "video"
path = "loop.mp4"
playback = { looping = true }
[[outputs]]
id = "o"
width = 1280
height = 720
[outputs.blend]
right = { width = 0.2 }
[[surfaces]]
id = "s"
output = "o"
source = "loop"
"#;
    let p = Project::from_toml(text).unwrap();
    let pb = p.sources[0].kind.playback().unwrap();
    assert!(pb.looping && !pb.paused);
    assert_eq!(pb.speed, 1.0);
    assert_eq!(p.outputs[0].blend.right.width, 0.2);
    assert_eq!(p.outputs[0].blend.gamma, 2.2);
    assert!(p.validate().iter().all(|i| !i.error), "{:?}", p.validate());
}

#[test]
fn fresh_ids_and_duplicates() {
    let mut p = demo_project();
    assert_eq!(p.fresh_id("new"), "new");
    assert_eq!(p.fresh_id("logo"), "logo-2");
    assert_eq!(p.fresh_id("bad id!"), "badid");
    assert_eq!(p.fresh_id("!!"), "item");
    let copy = p.duplicate_surface("logo").unwrap();
    assert_eq!(copy, "logo-copy");
    let c = p.surface("logo-copy").unwrap();
    assert_eq!(c.z, 2);
    assert_eq!(c.source, "bars");
    assert_eq!(p.duplicate_surface("logo").unwrap(), "logo-copy-2");
    assert!(p.duplicate_surface("ghost").is_none());
    assert!(p.is_valid());
}

#[test]
fn the_music_level_and_go_guard_are_only_written_when_they_are_set() {
    // New shows default to DEFAULT_GO_GUARD; an older file without go_guard loads as 0.0.
    let mut p = demo_project();
    assert_eq!(p.go_guard, DEFAULT_GO_GUARD);
    p.go_guard = 0.0;
    let text = p.to_toml().unwrap();
    assert!(!text.contains("music_volume") && !text.contains("go_guard"));
    let back = Project::from_toml(&text).unwrap();
    assert_eq!((back.music_volume, back.go_guard), (1.0, 0.0));
    let literal_old = "schema_version = 2\nname = \"old\"\n";
    assert_eq!(Project::from_toml(literal_old).unwrap().go_guard, 0.0);

    let mut p = demo_project();
    p.music_volume = 0.5;
    p.go_guard = 0.75;
    let text = p.to_toml().unwrap();
    assert!(text.contains("music_volume = 0.5") && text.contains("go_guard = 0.75"));
    assert_eq!(Project::from_toml(&text).unwrap(), p);
}

#[test]
fn id_rules() {
    assert!(is_valid_id("wall-1_a"));
    assert!(!is_valid_id(""));
    assert!(!is_valid_id("a/b"));
    assert!(!is_valid_id("é"));
}

#[test]
fn music_from_other_apps_is_a_switch_left_out_of_the_file_while_off() {
    let mut p = demo_project();
    let set = |p: &mut Project, a: &str, v: ParamValue| {
        p.apply_patch(&ParamPatch {
            address: ParamAddress::parse(a).unwrap(),
            value: v,
        })
    };
    let get = |p: &Project, a: &str| p.get_param(&ParamAddress::parse(a).unwrap());
    assert!(!p.outside_music);
    assert_eq!(get(&p, "/music/outside"), Some(ParamValue::Bool(false)));
    assert!(!p.to_toml().unwrap().contains("outside_music"));
    set(&mut p, "/music/outside", ParamValue::Bool(true)).unwrap();
    assert!(p.outside_music);
    assert_eq!(get(&p, "/music/outside"), Some(ParamValue::Bool(true)));
    let text = p.to_toml().unwrap();
    assert!(text.contains("outside_music = true"));
    assert!(Project::from_toml(&text).unwrap().outside_music);
    assert!(set(&mut p, "/music/outside", ParamValue::Text("loud".into())).is_err());
    assert!(p.outside_music, "a refused value changes nothing");
}

#[test]
fn with_companion_preserves_width_and_pixel_roundness_on_wide_projectors() {
    for (w, h) in [(1920, 1080), (1920, 1200)] {
        let mut p = demo_project();
        p.outputs[0].width = w;
        p.outputs[0].height = h;
        let out_id = p.outputs[0].id.clone();
        let copy = p.with_companion(&out_id, [0.5, 0.5], [0.24, 0.24]);
        let s = copy
            .surface(crate::companion::COMPANION_SURFACE_ID)
            .unwrap();
        let WarpKind::Quad(q) = &s.warp else {
            panic!("companion surface should be a quad");
        };
        let px_w = (q.corners[1].x - q.corners[0].x) * f64::from(w);
        let px_h = (q.corners[2].y - q.corners[0].y) * f64::from(h);
        assert!(
            ((q.corners[1].x - q.corners[0].x) - 0.24).abs() < 1e-6,
            "width must not shrink: {}",
            q.corners[1].x - q.corners[0].x
        );
        assert!(
            ((px_w - px_h).abs() / px_w) < 0.02,
            "circle must be round within 2% on {w}x{h}: {px_w} vs {px_h}"
        );
        let with_bubble = copy.with_companion_bubble(&out_id, [0.2, 0.1, 0.6, 0.2]);
        assert!(with_bubble
            .surface(crate::companion::COMPANION_BUBBLE_SURFACE_ID)
            .is_some());
    }
}

#[test]
fn literal_old_files_with_first_four_scenes_open_and_keep_parameters() {
    for (pattern, expected) in [
        ("astrolabe_vault", GeneratorKind::AstrolabeVault),
        ("kyoto_window", GeneratorKind::KyotoWindow),
        ("cathedral_corridor", GeneratorKind::CathedralCorridor),
        ("kintsugi_moon", GeneratorKind::KintsugiMoon),
    ] {
        let old_toml = format!(
            r#"schema_version = 1
name = "Old scene test"

[[sources]]
id = "s1"
kind = "generator"
pattern = "{pattern}"
speed = 1.25
"#
        );
        let parsed = Project::from_toml(&old_toml).unwrap();
        match &parsed.sources[0].kind {
            SourceKind::Generator { pattern, speed, .. } => {
                assert_eq!(*pattern, expected);
                assert!((*speed - 1.25).abs() < 1e-6);
            }
            other => panic!("expected generator, got {other:?}"),
        }
    }
}
