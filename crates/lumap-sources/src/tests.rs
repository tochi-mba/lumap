use super::*;
use lumap_core::project::TestPattern;

#[test]
fn solid_and_from_fn() {
    let f = Frame::solid(2, 2, [1, 2, 3, 4]);
    assert!(f.is_consistent());
    assert_eq!(f.pixel(1, 1), [1, 2, 3, 4]);
    assert_eq!(f.pixel(-5, 99), [1, 2, 3, 4], "clamped");
    let g = Frame::from_fn(3, 1, |x, _| [x as u8, 0, 0, 255]);
    assert_eq!(g.pixel(2, 0), [2, 0, 0, 255]);
    assert_eq!(Frame::solid(0, 0, [0; 4]).width, 1);
    let mut bad = Frame::solid(2, 2, [0; 4]);
    bad.rgba.pop();
    assert!(!bad.is_consistent());
}

#[test]
fn rows_shared_between_threads_make_the_same_picture() {
    let pixel = |x: u32, y: u32| [x as u8, y as u8, (x ^ y) as u8, 255];
    // Too small to share, a size the looks use, and rows that do not divide evenly.
    for (w, h) in [(0, 0), (3, 1), (5, 7), (256, 256), (300, 131), (128, 129)] {
        let shared = Frame::from_fn_shared(w, h, pixel);
        assert_eq!(shared, Frame::from_fn(w, h, pixel), "{w}x{h}");
        assert!(shared.is_consistent());
    }
    assert_eq!(
        workers_for(64, 64),
        1,
        "a small picture is not worth the threads"
    );
    assert!((1..=MOST_WORKERS).contains(&workers_for(256, 256)));
    assert_eq!(workers_for(40_000, 1), 1, "never more threads than rows");
}

#[test]
fn a_frame_with_no_pixels_or_a_short_buffer_reads_as_transparent_black() {
    let empty = Frame {
        width: 0,
        height: 0,
        rgba: Vec::new(),
    };
    assert_eq!(empty.pixel(0, 0), [0; 4]);
    assert_eq!(empty.sample_bilinear(0.5, 0.5), [0.0; 4]);
    let short = Frame {
        width: 4,
        height: 4,
        rgba: vec![200; 4 * 4],
    };
    assert_eq!(short.pixel(0, 0), [200; 4], "what is there still reads");
    assert_eq!(
        short.pixel(3, 3),
        [0; 4],
        "past the buffer is transparent black"
    );
}

#[test]
fn bilinear_sampling_interpolates_and_clamps() {
    let f = Frame::from_fn(2, 1, |x, _| {
        if x == 0 {
            [0, 0, 0, 255]
        } else {
            [255, 255, 255, 255]
        }
    });
    let mid = f.sample_bilinear(0.5, 0.5);
    assert!((mid[0] - 0.5).abs() < 1e-9);
    assert_eq!(f.sample_bilinear(0.0, 0.5)[0], 0.0);
    assert_eq!(f.sample_bilinear(1.0, 0.5)[0], 1.0);
    assert_eq!(f.sample_bilinear(-3.0, 9.0)[0], 0.0);
    assert_eq!(
        f.sample_bilinear(0.25, 0.5)[0],
        0.0,
        "pixel centre of the first texel"
    );
    assert!((f.sample_bilinear(0.375, 0.5)[0] - 0.25).abs() < 1e-9);
}

#[test]
fn image_round_trip_and_errors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("img.png");
    let img = image::RgbaImage::from_fn(4, 3, |x, y| {
        image::Rgba([x as u8 * 10, y as u8 * 10, 7, 255])
    });
    img.save(&path).unwrap();
    let f = Frame::load(&path).unwrap();
    assert_eq!((f.width, f.height), (4, 3));
    assert_eq!(f.pixel(3, 2), [30, 20, 7, 255]);
    let err = Frame::load(&dir.path().join("nope.png")).unwrap_err();
    assert!(err.to_string().contains("cannot load image"));
    std::fs::write(dir.path().join("junk.png"), b"not a png").unwrap();
    assert!(Frame::load(&dir.path().join("junk.png")).is_err());

    // open_source resolves relative paths against base_dir.
    let src = Source {
        id: "i".into(),
        kind: SourceKind::Image {
            path: "img.png".into(),
        },
    };
    let mut s = open_source(&src, dir.path()).unwrap();
    assert_eq!(s.frame(0.0).unwrap().width, 4);
    assert!(!s.is_live());
    let abs = Source {
        id: "i".into(),
        kind: SourceKind::Image {
            path: path.to_string_lossy().into(),
        },
    };
    assert!(open_source(&abs, Path::new("/elsewhere")).is_ok());
}

#[test]
fn open_source_kinds() {
    let pat = Source {
        id: "p".into(),
        kind: SourceKind::TestPattern {
            pattern: TestPattern::Grid,
        },
    };
    let mut s = open_source(&pat, Path::new(".")).unwrap();
    assert_eq!(s.frame(0.0).unwrap().width, PATTERN_SIZE.0);
    let solid = Source {
        id: "s".into(),
        kind: SourceKind::Solid {
            color: [1.0, 0.5, 0.0, 2.0],
        },
    };
    let mut s = open_source(&solid, Path::new(".")).unwrap();
    assert_eq!(s.frame(0.0).unwrap().pixel(0, 0), [255, 128, 0, 255]);
    let spout = Source {
        id: "sp".into(),
        kind: SourceKind::Spout {
            sender: String::new(),
        },
    };
    let r = open_source(&spout, Path::new("."));
    if cfg!(feature = "spout") {
        assert!(r.is_ok());
    } else {
        let e = r.err().unwrap();
        assert!(matches!(e, SourceError::Unavailable(_, "spout")));
        assert!(e.to_string().contains("spout"));
    }
}

#[test]
fn new_kinds_open_and_playback_syncs() {
    let dir = tempfile::tempdir().unwrap();
    let seq = dir.path().join("frames");
    std::fs::create_dir(&seq).unwrap();
    for i in 0..2 {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([i * 100, 0, 0, 255]))
            .save(seq.join(format!("{i}.png")))
            .unwrap();
    }
    let mut p = Project::default();
    p.sources.push(Source {
        id: "seq".into(),
        kind: SourceKind::Sequence {
            path: "frames".into(),
            fps: 10.0,
            playback: Playback::default(),
        },
    });
    p.sources.push(Source {
        id: "gen".into(),
        kind: SourceKind::Generator {
            pattern: lumap_core::project::GeneratorKind::Plasma,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
    });
    p.sources.push(Source {
        id: "vid".into(),
        kind: SourceKind::Video {
            path: "missing.mp4".into(),
            playback: Playback::default(),
        },
    });
    let (mut set, errors) = SourceSet::open(&p, dir.path());
    assert_eq!(errors.len(), 1, "the missing video fails: {errors:?}");
    assert!(errors[0].to_string().contains("missing.mp4"));
    assert!(set.contains("seq") && set.contains("gen") && !set.contains("nope"));
    set.poll_at(0.0);
    assert_eq!(set.time(), 0.0);
    assert_eq!(set.frame("seq").unwrap().pixel(0, 0)[0], 0);
    set.poll_at(0.15);
    assert_eq!(set.frame("seq").unwrap().pixel(0, 0)[0], 100);
    let g0 = Arc::clone(set.frame("gen").unwrap());
    set.poll_at(0.5);
    assert!(
        !Arc::ptr_eq(&g0, set.frame("gen").unwrap()),
        "generators animate"
    );
    assert_eq!(
        set.live_ids().len(),
        2,
        "sequence and generator are live, the fallback is not"
    );
    p.sources[0].kind.playback_mut().unwrap().paused = true;
    set.sync(&p);
    set.poll_at(1.0);
    let held = set.frame("seq").unwrap().pixel(0, 0)[0];
    set.poll_at(1.5);
    assert_eq!(set.frame("seq").unwrap().pixel(0, 0)[0], held);
    assert_eq!(
        resolve("/abs/x.png", Path::new("/base")),
        PathBuf::from("/abs/x.png")
    );
    assert_eq!(
        resolve("rel.png", Path::new("/base")),
        PathBuf::from("/base/rel.png")
    );
}

#[test]
fn source_set_falls_back_and_polls() {
    let mut p = Project::default();
    p.sources.push(Source {
        id: "ok".into(),
        kind: SourceKind::Solid {
            color: [0.0, 0.0, 1.0, 1.0],
        },
    });
    p.sources.push(Source {
        id: "bad".into(),
        kind: SourceKind::Image {
            path: "missing.png".into(),
        },
    });
    let (mut set, errors) = SourceSet::open(&p, Path::new("."));
    assert_eq!(errors.len(), 1);
    assert!(set.frame("ok").is_none(), "nothing cached before poll");
    set.poll();
    assert_eq!(set.frame("ok").unwrap().pixel(0, 0), [0, 0, 255, 255]);
    assert!(
        set.frame("bad").is_none(),
        "nothing is drawn for a file that is not there"
    );
    assert!(set
        .trouble("bad")
        .unwrap()
        .contains("missing.png is missing"));
    assert!(set.trouble("ok").is_none());
    assert!(set.frame("ghost").is_none());
    assert!(set.live_ids().is_empty());
    set.insert(
        "ok".into(),
        Box::new(StaticSource(Arc::new(Frame::solid(1, 1, [9; 4])))),
    );
    assert!(set.frame("ok").is_none(), "cache cleared on insert");
    set.poll();
    assert_eq!(set.frame("ok").unwrap().pixel(0, 0), [9; 4]);
    assert!(missing_frame().is_consistent());
}

/// Counts what it is asked: a picture, or to rest.
struct Counted(Arc<std::sync::Mutex<(u32, Vec<f64>)>>);

impl FrameSource for Counted {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        self.0.lock().unwrap().0 += 1;
        Some(Arc::new(Frame::solid(1, 1, [1; 4])))
    }
    fn rests(&self) -> bool {
        true
    }
    fn rest(&mut self, t: f64) {
        self.0.lock().unwrap().1.push(t);
    }
}

#[test]
fn a_resting_source_is_told_so_instead_of_asked_for_a_picture() {
    let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
    let asked = Arc::new(std::sync::Mutex::new((0, Vec::new())));
    set.insert("film".into(), Box::new(Counted(Arc::clone(&asked))));
    set.set_time(1.0);
    set.poll_shown(|_| false);
    assert_eq!(
        asked.lock().unwrap().0,
        1,
        "polled once for a first picture"
    );
    for t in [2.0, 3.0] {
        set.set_time(t);
        set.poll_shown(|_| false);
    }
    assert_eq!(*asked.lock().unwrap(), (1, vec![2.0, 3.0]));
    set.poll_shown(|id| id == "film");
    assert_eq!(asked.lock().unwrap().0, 2, "shown again, asked again");
}

#[test]
fn a_look_nobody_shows_rests_and_one_with_no_picture_is_polled_once() {
    use lumap_core::project::GeneratorKind;
    let mut p = Project::default();
    for id in ["lit", "dark"] {
        p.sources.push(Source {
            id: id.into(),
            kind: SourceKind::Generator {
                pattern: GeneratorKind::Plasma,
                speed: 1.0,
                color: [1.0; 4],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        });
    }
    p.sources.push(Source {
        id: "flat".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    let (mut set, _) = SourceSet::open(&p, Path::new("."));
    let lit = |id: &str| id == "lit";
    set.set_time(1.0);
    set.poll_shown(lit);
    let first: Vec<Arc<Frame>> = ["lit", "dark", "flat"]
        .iter()
        .map(|id| Arc::clone(set.frame(id).unwrap()))
        .collect();
    set.set_time(2.0);
    set.poll_shown(lit);
    assert!(
        !Arc::ptr_eq(set.frame("lit").unwrap(), &first[0]),
        "drawn again"
    );
    assert!(Arc::ptr_eq(set.frame("dark").unwrap(), &first[1]), "rested");
    assert!(
        set.frame("flat").is_some(),
        "a source that cannot rest is polled"
    );
    set.set_time(3.0);
    set.poll();
    assert!(
        !Arc::ptr_eq(set.frame("dark").unwrap(), &first[1]),
        "poll is everything"
    );
}

#[test]
fn static_and_sequence_configure_live_without_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let seq = dir.path().join("seq");
    std::fs::create_dir(&seq).unwrap();
    for i in 0..4u8 {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([i * 60, 0, 0, 255]))
            .save(seq.join(format!("{i}.png")))
            .unwrap();
    }

    let mut p = Project::default();
    p.sources.push(Source {
        id: "pat".into(),
        kind: SourceKind::TestPattern {
            pattern: TestPattern::Grid,
        },
    });
    p.sources.push(Source {
        id: "sol".into(),
        kind: SourceKind::Solid {
            color: [1.0, 0.0, 0.0, 1.0],
        },
    });
    p.sources.push(Source {
        id: "seq".into(),
        kind: SourceKind::Sequence {
            path: "seq".into(),
            fps: 2.0,
            playback: Playback::default(),
        },
    });

    let (mut set, errors) = SourceSet::open(&p, dir.path());
    assert!(errors.is_empty(), "{errors:?}");
    set.poll_at(0.0);
    let grid_frame = Arc::clone(set.frame("pat").unwrap());
    assert_eq!(set.frame("sol").unwrap().pixel(0, 0), [255, 0, 0, 255]);

    // TestPattern + Solid update cached frames via sync without reload_diff.
    p.sources[0].kind = SourceKind::TestPattern {
        pattern: TestPattern::Ramp,
    };
    p.sources[1].kind = SourceKind::Solid {
        color: [0.0, 1.0, 0.0, 1.0],
    };
    set.sync(&p);
    assert_ne!(
        set.frame("pat").unwrap().rgba,
        grid_frame.rgba,
        "TestPattern must update immediately on sync"
    );
    assert_eq!(
        set.frame("sol").unwrap().pixel(0, 0),
        [0, 255, 0, 255],
        "Solid colour must update immediately on sync"
    );
    let ramp_frame = Arc::clone(set.frame("pat").unwrap());
    set.sync(&p);
    assert!(
        Arc::ptr_eq(set.frame("pat").unwrap(), &ramp_frame),
        "no-op sync must not regenerate unchanged static TestPattern frames"
    );

    // Sequence FPS and seek work live without reopening frames.
    assert_eq!(set.playhead("seq"), Some((0.0, Some(2.0))));
    assert!(set.seek("seq", 1.0).is_some());
    p.sources[2].kind = SourceKind::Sequence {
        path: "seq".into(),
        fps: 10.0,
        playback: Playback::default(),
    };
    set.sync(&p);
    let (pos, dur) = set.playhead("seq").unwrap();
    assert!(
        (dur.unwrap() - 0.4).abs() < 1e-6,
        "duration updated for 10 fps: {dur:?}"
    );
    assert!(
        (pos - 0.2).abs() < 1e-4,
        "relative progress preserved: {pos}"
    );
}

#[test]
fn a_spout_input_moved_to_another_sender_drops_the_old_senders_picture() {
    // A receiver as Spout's is: live, and empty again when told to listen to another sender.
    struct Receiver(Option<Arc<Frame>>);
    impl FrameSource for Receiver {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            self.0.clone()
        }
        fn is_live(&self) -> bool {
            true
        }
        fn configure(&mut self, _kind: &SourceKind) {
            self.0 = None;
        }
    }
    let spout = |sender: &str| SourceKind::Spout {
        sender: sender.into(),
    };
    let mut p = Project::default();
    p.sources.push(Source {
        id: "sp".into(),
        kind: spout("Resolume"),
    });
    let (mut set, _) = SourceSet::open(&p, Path::new("."));
    let receiver = Receiver(Some(Arc::new(Frame::solid(2, 2, [7; 4]))));
    set.insert("sp".into(), Box::new(receiver));
    assert!(set.is_live("sp"));
    assert!(!set.is_live("ghost"));
    set.poll();
    assert_eq!(set.frame("sp").unwrap().pixel(0, 0), [7; 4]);
    set.sync(&p);
    assert!(
        set.frame("sp").is_some(),
        "the same sender keeps its picture"
    );
    p.sources[0].kind = spout("TouchDesigner");
    set.sync(&p);
    assert!(
        set.frame("sp").is_none(),
        "the old sender's picture is gone"
    );
    set.poll();
    assert!(
        set.frame("sp").is_none(),
        "and nothing shows until the new sender sends"
    );
}

#[test]
fn the_set_tells_every_source_what_the_music_does_and_only_a_reactive_one_answers() {
    use lumap_core::project::GeneratorKind;
    let laser = |id: &str, audio_reactive| Source {
        id: id.into(),
        kind: SourceKind::Generator {
            pattern: GeneratorKind::LissajousLaser,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
    };
    let mut p = Project::default();
    p.sources.push(laser("hears", true));
    p.sources.push(laser("deaf", false));
    let (mut set, errors) = SourceSet::open(&p, Path::new("."));
    assert!(errors.is_empty());
    assert_eq!(set.audio_pulse(), AudioPulse::QUIET);
    set.poll_at(2.0);
    let plain = generator::render_sized(GeneratorKind::LissajousLaser, 2.0, [1.0; 4], 256, 256);
    assert_eq!(
        **set.frame("hears").unwrap(),
        plain,
        "silence changes nothing"
    );
    let beat = AudioPulse {
        env: 0.7,
        bass: 0.4,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    set.set_audio_pulse(beat);
    assert_eq!(set.audio_pulse(), beat);
    set.poll_at(2.0);
    assert_eq!(
        **set.frame("hears").unwrap(),
        generator::render_live(GeneratorKind::LissajousLaser, 2.0, [1.0; 4], 256, 256, beat)
    );
    assert_ne!(**set.frame("hears").unwrap(), plain);
    assert_eq!(**set.frame("deaf").unwrap(), plain);
    // Whatever comes in is kept in range; a source put in later hears the music too.
    set.set_audio_pulse(AudioPulse {
        beat_hit: 7.0,
        ..beat
    });
    assert_eq!(set.audio_pulse(), beat);
    set.insert(
        "late".into(),
        Box::new(
            generator::GeneratorSource::new(GeneratorKind::LissajousLaser, 1.0, [1.0; 4])
                .with_audio_reactive(true),
        ),
    );
    set.poll_at(2.0);
    assert_eq!(
        set.frame("late").unwrap(),
        set.frame("hears").unwrap(),
        "the same picture"
    );
}

#[test]
fn the_set_tells_every_source_the_hour_and_a_source_put_in_later_hears_it_too() {
    use lumap_core::project::GeneratorKind;
    let mut p = Project::default();
    p.sources.push(Source {
        id: "sun".into(),
        kind: SourceKind::Generator {
            pattern: GeneratorKind::SunShafts,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
    });
    let (mut set, errors) = SourceSet::open(&p, Path::new("."));
    assert!(errors.is_empty());
    set.poll_at(2.0);
    let shafts = |t| generator::render_sized(GeneratorKind::SunShafts, t, [1.0; 4], 256, 256);
    assert_eq!(**set.frame("sun").unwrap(), shafts(2.0), "told nothing");
    set.set_hour(Some(ShowHour {
        seconds: 7.0 * 3600.0,
        date: (2026, 3, 20),
        sun: timepiece::DEFAULT_SUN,
    }));
    set.poll_at(2.5);
    assert_ne!(**set.frame("sun").unwrap(), shafts(2.5), "the morning sun");
    set.insert(
        "late".into(),
        Box::new(generator::GeneratorSource::new(
            GeneratorKind::SunShafts,
            1.0,
            [1.0; 4],
        )),
    );
    set.poll_at(2.5);
    assert_eq!(
        set.frame("late").unwrap(),
        set.frame("sun").unwrap(),
        "the same morning"
    );
}

/// A show file someone sent, naming pictures, films and frames that are not on this computer.
const FAR_AWAY_SHOW: &str = r#"
schema_version = 1
name = "Sent to me"

[[sources]]
id = "web-film"
kind = "video"
path = "http://example.invalid/film.mp4"

[[sources]]
id = "stream"
kind = "video"
path = "rtsp://example.invalid/live"

[[sources]]
id = "joined"
kind = "video"
path = "concat:a.mp4|b.mp4"

[[sources]]
id = "share-film"
kind = "video"
path = '\\host\share\film.mp4'

[[sources]]
id = "slash-share"
kind = "video"
path = "//host/share/film.mp4"

[[sources]]
id = "long-share"
kind = "image"
path = '\\?\UNC\host\share\photo.png'

[[sources]]
id = "device"
kind = "image"
path = '\\.\pipe\photo'

[[sources]]
id = "web-photo"
kind = "image"
path = "https://example.invalid/photo.png"

[[sources]]
id = "share-frames"
kind = "sequence"
path = '\\host\share\frames'
fps = 10.0
"#;

fn assert_refused_far_away(errors: &[SourceError], project: &Project) {
    assert_eq!(errors.len(), project.sources.len(), "{errors:?}");
    for (error, source) in errors.iter().zip(&project.sources) {
        let SourceError::NotLocal { id, path, .. } = error else {
            panic!("{} was opened instead of refused: {error}", source.id);
        };
        assert_eq!(id, &source.id);
        assert_eq!(Some(path.as_str()), source.kind.path());
        let said = error.to_string();
        assert!(
            said.starts_with(&format!("The show asks {:?}", source.id)),
            "{said}"
        );
        assert!(said.contains("not a file on this computer"), "{said}");
        assert!(said.ends_with("so lumap did not open it."), "{said}");
    }
}

#[test]
fn a_show_file_cannot_make_lumap_open_a_web_address_or_a_network_share() {
    let project = Project::from_toml(FAR_AWAY_SHOW).unwrap();
    assert_eq!(project.sources.len(), 9);
    // A show opened by its bare file name has an empty folder: still nothing is opened.
    for base in [Path::new(""), Path::new("/shows/lounge")] {
        // Opening a show: every source is refused before it is read or a decoder is started
        // (a started decoder or a read file would fail as a video or image error instead).
        let (set, errors) = SourceSet::open(&project, base);
        assert_refused_far_away(&errors, &project);
        for source in &project.sources {
            assert!(
                set.contains(&source.id),
                "{} shows the missing frame",
                source.id
            );
        }
        // Changing a running show: films and photos would open on a thread there, without
        // an error; refused, they say why at once instead.
        let (mut set, none) = SourceSet::open(&Project::default(), base);
        assert!(none.is_empty());
        let errors = set.reload_diff(&project, base, &live_input::camera::backend());
        assert_refused_far_away(&errors, &project);
    }
}

#[test]
fn a_refused_path_resolves_to_no_file_and_a_local_one_still_opens() {
    assert_eq!(
        resolve(r"\\host\share\film.mp4", Path::new("/shows")),
        Path::new("/shows").join(local_path::REFUSED)
    );
    let dir = tempfile::tempdir().unwrap();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 0, 0, 255]))
        .save(dir.path().join("here.png"))
        .unwrap();
    let mut p = Project::default();
    p.sources.push(Source {
        id: "here".into(),
        kind: SourceKind::Image {
            path: "here.png".into(),
        },
    });
    let (_, errors) = SourceSet::open(&p, dir.path());
    assert!(errors.is_empty(), "{errors:?}");
}

/// A new light in the room is laid over a clock, not over a photo or a pattern: throwing those
/// away as well decoded and uploaded every one of them again.
#[test]
fn another_room_light_draws_only_what_it_changes_again() {
    use lumap_core::project::{WidgetConfig, WidgetKind};
    let mut p = Project::default();
    for (id, kind) in [
        (
            "wall",
            SourceKind::Solid {
                color: [0.0, 0.0, 1.0, 1.0],
            },
        ),
        (
            "quote",
            SourceKind::Widget(WidgetConfig::preset(WidgetKind::QuoteOfDay)),
        ),
    ] {
        p.sources.push(Source {
            id: id.into(),
            kind,
        });
    }
    let (mut set, _) = SourceSet::open(&p, Path::new("."));
    // The quote is the day's, so it is not drawn before the time zone is known.
    assert!(live_input::localtime::wait_ready(
        std::time::Duration::from_secs(10)
    ));
    set.poll();
    let wall = Arc::clone(set.frame("wall").unwrap());
    assert!(set.frame("quote").is_some());
    set.set_room_light(Some(room_light::LightAdaptation::for_luma(0.9)));
    assert!(Arc::ptr_eq(&wall, set.frame("wall").unwrap()));
    assert!(set.frame("quote").is_none(), "drawn again at the next poll");
}
