use super::*;

#[test]
fn every_generator_is_deterministic_and_consistent() {
    for kind in GeneratorKind::ALL {
        let a = render(kind, 1.25, [1.0, 0.5, 0.25, 1.0], 32);
        let b = render(kind, 1.25, [1.0, 0.5, 0.25, 1.0], 32);
        assert_eq!(a, b, "{kind:?} is deterministic");
        assert!(a.is_consistent());
        let later = render(kind, 2.3, [1.0, 0.5, 0.25, 1.0], 32);
        assert_ne!(a, later, "{kind:?} animates");
        assert!(a.rgba.chunks_exact(4).all(|p| p[3] == 255));
        let tinted = render(kind, 1.25, [0.0, 1.0, 0.0, 0.5], 32);
        assert!(
            tinted
                .rgba
                .chunks_exact(4)
                .all(|p| p[0] == 0 && p[3] == 128),
            "{kind:?} honours the tint and alpha"
        );
    }
    assert_eq!(
        render(GeneratorKind::Plasma, 0.0, [1.0; 4], 1).width,
        2,
        "size is clamped to 2"
    );
}

/// How long each generator takes to draw one frame at the size the show uses: the best of
/// a few tries, so a busy computer does not blur it.
fn costs() -> Vec<(GeneratorKind, std::time::Duration)> {
    GeneratorKind::ALL
        .into_iter()
        .map(|kind| {
            let (w, h) = native_size(kind);
            let best = (0..5)
                .map(|i| {
                    let start = std::time::Instant::now();
                    let frame = render_sized(kind, 1.0 + f64::from(i) * 0.37, [1.0; 4], w, h);
                    std::hint::black_box(frame);
                    start.elapsed()
                })
                .min()
                .unwrap();
            (kind, best)
        })
        .collect()
}

/// Prints what every generator costs, then a look with its dial, one told the hour and the
/// drawing helpers: `cargo test -p lumap-sources -- --ignored --nocapture generator_costs`.
#[test]
#[ignore = "prints timings; run on purpose"]
#[allow(clippy::print_stderr)]
fn generator_costs() {
    let mut all = costs();
    all.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    eprintln!("{:>11}  {:>11}  kind (native / 2x)", "native", "2x");
    for (kind, t) in all {
        let (w, h) = native_size(kind);
        let t2 = (0..5)
            .map(|i| {
                let start = std::time::Instant::now();
                let frame = render_sized(kind, 1.0 + f64::from(i) * 0.37, [1.0; 4], w * 2, h * 2);
                std::hint::black_box(frame);
                start.elapsed()
            })
            .min()
            .unwrap();
        eprintln!(
            "{:>8.2} ms  {:>8.2} ms  {kind:?} ({w}x{h} / {}x{})",
            t.as_secs_f64() * 1000.0,
            t2.as_secs_f64() * 1000.0,
            w * 2,
            h * 2
        );
    }
    // A look with its dial, one that knows the hour, and the drawing helpers.
    for (what, t) in helpers::costs() {
        eprintln!("{:>8.2} ms  {what}", t.as_secs_f64() * 1000.0);
    }
}

/// Every lit generator is drawn again on every frame of a show, so one that costs far more
/// than the rest makes the whole show stutter while it is up. The night sky did: a tenth of
/// a second a frame, thirty times the others. Compared with the others rather than with a
/// clock, so a slow computer and an unoptimised build pass alike.
#[test]
fn no_generator_costs_many_times_what_the_others_do() {
    let mut all = costs();
    all.sort_by_key(|(_, t)| *t);
    let middle = all[all.len() / 2].1;
    let (slowest, cost) = all[all.len() - 1];
    assert!(
        cost <= middle * 10,
        "{slowest:?} takes {cost:?} a frame; a generator in the middle takes {middle:?}"
    );
}

#[test]
fn strobe_flashes_and_radar_sweeps() {
    let on = render(GeneratorKind::Strobe, 0.0, [1.0; 4], 4);
    let off = render(GeneratorKind::Strobe, 0.3, [1.0; 4], 4);
    assert_eq!(on.pixel(0, 0)[0], 255);
    assert_eq!(off.pixel(0, 0)[0], 0);
    let r = render(GeneratorKind::Radar, 0.0, [1.0; 4], 64);
    assert_eq!(r.pixel(0, 0), [0, 0, 0, 255], "outside the dish is black");
    assert!(r.pixel(32, 32)[0] > 0);
}

#[test]
fn helpers() {
    assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), [1.0, 0.0, 0.0]);
    assert_eq!(hsv_to_rgb(1.0 / 3.0, 1.0, 1.0)[1], 1.0);
    assert_eq!(hsv_to_rgb(2.0 / 3.0, 1.0, 1.0)[2], 1.0);
    for h in [0.1, 0.3, 0.5, 0.7, 0.9] {
        let rgb = hsv_to_rgb(h, 1.0, 1.0);
        assert!(rgb.iter().all(|c| (0.0..=1.0).contains(c)));
    }
    let n = value_noise(0.5, 0.5, 0.5);
    assert!((0.0..=1.0).contains(&n));
    assert_eq!(
        value_noise(1.0, 2.0, 3.0),
        hash(1, 2, 3),
        "lattice points hit the hash"
    );
}

#[test]
fn source_caches_per_time_and_reconfigures() {
    let mut g = GeneratorSource::new(GeneratorKind::Noise, 1.0, [1.0; 4]);
    assert!(g.is_live());
    let a = g.frame(1.0).unwrap();
    let b = g.frame(1.0).unwrap();
    assert!(Arc::ptr_eq(&a, &b), "same time, same frame");
    let c = g.frame(1.5).unwrap();
    assert!(!Arc::ptr_eq(&a, &c));
    g.configure(2.0, [1.0; 4]);
    let d = g.frame(1.5).unwrap();
    assert!(!Arc::ptr_eq(&c, &d), "reconfiguring re-renders");
    g.configure(2.0, [1.0; 4]);
    let e = g.frame(1.5).unwrap();
    assert!(Arc::ptr_eq(&d, &e));
    g.set_playback(&Playback::default());
    FrameSource::configure(
        &mut g,
        &SourceKind::Generator {
            pattern: GeneratorKind::Radar,
            speed: 2.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
    );
    let f = g.frame(1.5).unwrap();
    assert!(!Arc::ptr_eq(&e, &f), "a new pattern re-renders");
    FrameSource::configure(&mut g, &SourceKind::Solid { color: [0.0; 4] });
    assert!(
        Arc::ptr_eq(&f, &g.frame(1.5).unwrap()),
        "foreign kinds are ignored"
    );
}

#[test]
fn a_speed_changed_mid_show_carries_the_pattern_on_without_a_jump() {
    let ink = [1.0; 4];
    let mut g = GeneratorSource::new(GeneratorKind::Plasma, 1.0, ink);
    let before = g.frame(120.0).unwrap();
    assert_eq!(
        *before,
        render_sized(GeneratorKind::Plasma, 120.0, ink, 256, 256)
    );
    g.configure(3.0, ink);
    // The same instant is the same picture, not the one 240 seconds on.
    assert_eq!(*g.frame(120.0).unwrap(), *before);
    // Half a second later it has run a second and a half.
    assert_eq!(
        *g.frame(120.5).unwrap(),
        render_sized(GeneratorKind::Plasma, 121.5, ink, 256, 256)
    );
    // A new colour alone keeps the pattern where it is.
    g.configure(3.0, [0.5; 4]);
    assert_eq!(
        *g.frame(120.5).unwrap(),
        render_sized(GeneratorKind::Plasma, 121.5, [0.5; 4], 256, 256)
    );
}

#[test]
fn silence_draws_every_look_as_it_always_has() {
    for kind in GeneratorKind::ALL {
        assert_eq!(
            render_live(kind, 1.7, [1.0, 0.5, 0.25, 1.0], 24, 20, AudioPulse::QUIET),
            render_sized(kind, 1.7, [1.0, 0.5, 0.25, 1.0], 24, 20),
            "{kind:?}"
        );
    }
    // A look with no beat of its own breathes with the song: dimmer between beats, as
    // bright as ever on one.
    let between = AudioPulse {
        env: 0.8,
        bass: 0.6,
        beat_phase: 0.5,
        beat_hit: 0.0,
    };
    let on_beat = AudioPulse {
        beat_hit: 1.0,
        beat_phase: 0.0,
        ..between
    };
    let plain = render_sized(GeneratorKind::Plasma, 1.7, [1.0; 4], 32, 32);
    assert_eq!(
        render_live(GeneratorKind::Plasma, 1.7, [1.0; 4], 32, 32, on_beat),
        plain
    );
    let dipped = render_live(GeneratorKind::Plasma, 1.7, [1.0; 4], 32, 32, between);
    assert_eq!(
        dipped,
        render_sized(GeneratorKind::Plasma, 1.7, [0.7, 0.7, 0.7, 1.0], 32, 32)
    );
}

#[test]
fn only_an_audio_reactive_generator_moves_with_the_music() {
    let ink = [1.0; 4];
    let beat = AudioPulse {
        env: 0.7,
        bass: 0.5,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };
    let kind = GeneratorKind::LissajousLaser;
    let mut deaf = GeneratorSource::new(kind, 1.0, ink);
    deaf.set_audio_pulse(beat);
    assert_eq!(
        *deaf.frame(2.0).unwrap(),
        render_sized(kind, 2.0, ink, 256, 256)
    );

    let mut hearing = GeneratorSource::new(kind, 1.0, ink).with_audio_reactive(true);
    let quiet = hearing.frame(2.0).unwrap();
    assert_eq!(*quiet, render_sized(kind, 2.0, ink, 256, 256));
    // The same instant is drawn again for a beat, and again for silence.
    hearing.set_audio_pulse(beat);
    let loud = hearing.frame(2.0).unwrap();
    assert!(!Arc::ptr_eq(&quiet, &loud));
    assert_eq!(*loud, render_live(kind, 2.0, ink, 256, 256, beat));
    hearing.set_audio_pulse(beat);
    assert!(
        Arc::ptr_eq(&loud, &hearing.frame(2.0).unwrap()),
        "same pulse"
    );
    hearing.set_audio_pulse(AudioPulse::QUIET);
    assert_eq!(*hearing.frame(2.0).unwrap(), *quiet);

    // A held pattern (speed 0) still answers the beat.
    let mut held = GeneratorSource::new(kind, 0.0, ink).with_audio_reactive(true);
    let still = held.frame(1.0).unwrap();
    held.set_audio_pulse(beat);
    assert_ne!(*held.frame(1.0).unwrap(), *still);

    // The switch comes from the project, and turning it off draws the look plain again.
    let mut g = GeneratorSource::new(kind, 1.0, ink);
    g.set_audio_pulse(beat);
    let source = |audio_reactive| SourceKind::Generator {
        pattern: kind,
        speed: 1.0,
        color: ink,
        audio_reactive,
        beats_per_cycle: None,
        dial: None,
        restart_token: 0,
        own: lumap_core::project::LookTuning::default(),
    };
    FrameSource::configure(&mut g, &source(true));
    assert_eq!(
        *g.frame(3.0).unwrap(),
        render_live(kind, 3.0, ink, 256, 256, beat)
    );
    FrameSource::configure(&mut g, &source(false));
    assert_eq!(
        *g.frame(3.0).unwrap(),
        render_sized(kind, 3.0, ink, 256, 256)
    );
}

#[test]
fn a_look_that_keeps_the_beat_is_drawn_where_the_song_is() {
    let ink = [1.0; 4];
    let kind = GeneratorKind::Disco;
    let song = SongPlace {
        beats: 33.5,
        bpm: 120.0,
    };
    let mut free = GeneratorSource::new(kind, 1.0, ink);
    free.set_song_place(Some(song));
    assert_eq!(
        *free.frame(2.0).unwrap(),
        render_sized(kind, 2.0, ink, 256, 256),
        "it was not asked to"
    );
    let mut held = GeneratorSource::new(kind, 1.0, ink).with_beats_per_cycle(Some(1.0));
    held.set_song_place(Some(song));
    // Half way through the thirty-fourth beat, at half a second a cycle.
    assert_eq!(
        *held.frame(2.0).unwrap(),
        render_sized(kind, 16.75, ink, 256, 256)
    );
    held.set_song_place(None);
    assert_eq!(
        *held.frame(2.25).unwrap(),
        render_sized(kind, 17.0, ink, 256, 256),
        "and runs on from there"
    );
    // The switch comes from the project.
    FrameSource::configure(
        &mut free,
        &SourceKind::Generator {
            pattern: kind,
            speed: 1.0,
            color: ink,
            audio_reactive: false,
            beats_per_cycle: Some(1.0),
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
    );
    assert_eq!(
        *free.frame(9.0).unwrap(),
        render_sized(kind, 16.75, ink, 256, 256)
    );
}

#[test]
fn a_running_generator_draws_into_the_bytes_of_a_frame_nothing_shows_any_more() {
    let ink = [1.0; 4];
    let mut g = GeneratorSource::new(GeneratorKind::Plasma, 1.0, ink);
    // The first two frames are new. Nothing holds them afterwards, as when the show has
    // moved on to the next.
    drop(g.frame(0.0).unwrap());
    drop(g.frame(1.0).unwrap());
    let made = scratch::made();
    for i in 2..8 {
        drop(g.frame(f64::from(i)).unwrap());
    }
    assert_eq!(scratch::made(), made, "no new frame bytes once it runs");
    let last = g.frame(7.0).unwrap();
    assert_eq!(
        *last,
        render_sized(GeneratorKind::Plasma, 7.0, ink, 256, 256)
    );
}

#[test]
fn the_kinetic_column_and_the_night_sky_reuse_their_layers_and_draw_the_same() {
    for kind in [GeneratorKind::KineticColumn, GeneratorKind::Stars] {
        // Small enough to be drawn on this thread alone, so nothing else holds a layer.
        let first = render_sized(kind, 0.5, [1.0; 4], 64, 64);
        let expected = first.clone();
        scratch::give_rgba(first.rgba);
        let made = scratch::made();
        for _ in 0..4 {
            let again = render_sized(kind, 0.5, [1.0; 4], 64, 64);
            assert_eq!(again, expected, "{kind:?}");
            scratch::give_rgba(again.rgba);
        }
        assert_eq!(scratch::made(), made, "{kind:?} makes no new buffers");
    }
}

#[test]
fn a_picture_is_drawn_at_the_shape_it_is_asked_for() {
    for kind in GeneratorKind::ALL {
        // The strobe is one colour all over, and says so with four pixels.
        if kind == GeneratorKind::Strobe {
            continue;
        }
        for (w, h) in [(40, 40), (64, 36), (36, 64)] {
            let f = render_sized(kind, 0.7, [1.0; 4], w, h);
            assert_eq!((f.width, f.height), (w, h), "{kind:?}");
            assert!(f.is_consistent());
        }
        let square = render(kind, 0.7, [1.0; 4], 40);
        assert_eq!(
            square,
            render_sized(kind, 0.7, [1.0; 4], 40, 40),
            "{kind:?}"
        );
    }
    let strobe = render_sized(GeneratorKind::Strobe, 0.0, [1.0; 4], 64, 36);
    assert!(strobe.rgba.chunks_exact(4).all(|p| p == [255; 4]));
}

#[test]
fn a_generator_takes_the_shape_of_its_place_and_a_tall_photograph_keeps_its_own() {
    // Nothing known about the place: square, or the photograph's shape.
    assert_eq!(native_size(GeneratorKind::Plasma), (256, 256));
    assert_eq!(size_for(GeneratorKind::Plasma, None), (256, 256));
    assert_eq!(size_for(GeneratorKind::NeonSubway, None), (256, 456));
    // A 16:9 wall, a tall door and a square: about the same number of pixels each.
    assert_eq!(
        size_for(GeneratorKind::Plasma, Some(16.0 / 9.0)),
        (341, 192)
    );
    assert_eq!(size_for(GeneratorKind::Hearts, Some(0.5)), (181, 362));
    assert_eq!(size_for(GeneratorKind::Radar, Some(1.0)), (256, 256));
    assert_eq!(size_for(GeneratorKind::Radar, Some(f64::NAN)), (256, 256));
    // A photograph keeps its own shape inside a fitted canvas matching the place (never stretched).
    assert_eq!(size_for(GeneratorKind::NeonSubway, None), (256, 456));
    assert_eq!(size_for(GeneratorKind::KyotoWindow, None), (256, 384));
    assert_eq!(size_for(GeneratorKind::CathedralCorridor, None), (224, 456));
    assert_eq!(size_for(GeneratorKind::EscherStairwell, None), (288, 384));
    for kind in [
        GeneratorKind::NeonSubway,
        GeneratorKind::KyotoWindow,
        GeneratorKind::CathedralCorridor,
        GeneratorKind::EscherStairwell,
    ] {
        let native = native_size(kind);
        for aspect in [16.0 / 9.0, 0.3] {
            assert_eq!(
                size_for(kind, Some(aspect)),
                fitted::size(native, aspect, None),
                "{kind:?} at {aspect}"
            );
        }
    }

    let mut g = GeneratorSource::new(GeneratorKind::Radar, 1.0, [1.0; 4]);
    assert_eq!(g.size(), (256, 256));
    let square = g.frame(1.0).unwrap();
    assert_eq!((square.width, square.height), (256, 256));
    assert!(!g.set_shown_aspect(None), "nothing changed");
    assert!(
        !g.set_shown_aspect(Some(1.0)),
        "a square place is a square picture"
    );
    assert!(Arc::ptr_eq(&square, &g.frame(1.0).unwrap()));
    assert!(g.set_shown_aspect(Some(16.0 / 9.0)));
    assert_eq!(g.size(), (341, 192));
    let wide = g.frame(1.0).unwrap();
    assert_eq!((wide.width, wide.height), (341, 192), "drawn again at once");
    assert!(!g.set_shown_aspect(Some(16.0 / 9.0)), "the same place");
    assert!(Arc::ptr_eq(&wide, &g.frame(1.0).unwrap()));
    // Another pattern is drawn for the same place; a photograph at its own shape; and
    // back from the photograph the place is remembered.
    let pattern = |pattern| SourceKind::Generator {
        pattern,
        speed: 1.0,
        color: [1.0; 4],
        audio_reactive: false,
        beats_per_cycle: None,
        dial: None,
        restart_token: 0,
        own: lumap_core::project::LookTuning::default(),
    };
    FrameSource::configure(&mut g, &pattern(GeneratorKind::Bricks));
    assert_eq!(g.size(), (341, 192));
    FrameSource::configure(&mut g, &pattern(GeneratorKind::PaperForest));
    let expected_wide = fitted::size(native_size(GeneratorKind::PaperForest), 16.0 / 9.0, None);
    assert_eq!(g.size(), expected_wide);
    let tall = g.frame(1.0).unwrap();
    assert_eq!((tall.width, tall.height), expected_wide);
    assert!(
        g.set_shown_aspect(Some(2.0)),
        "wider place widens the fitted canvas"
    );
    assert_eq!(
        g.size(),
        fitted::size(native_size(GeneratorKind::PaperForest), 2.0, None)
    );
    FrameSource::configure(&mut g, &pattern(GeneratorKind::Stars));
    assert_eq!(g.size(), (362, 181));
    assert!(g.set_shown_aspect(None));
    assert_eq!(g.size(), (256, 256));
}
