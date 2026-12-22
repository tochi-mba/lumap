use super::ambient::{Content, Put};
use super::*;
use lumap_core::ambient::Phase;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{day_part, demo_project, BlendMode, ClockFace, OWN_SOURCE};

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

fn clock() -> Content {
    Content::Kind(SourceKind::Clock {
        face: ClockFace::Analog,
        seconds: true,
        hours24: true,
        color: [1.0; 4],
        glow: 0.0,
        wide: false,
    })
}

fn put(surface: &str, content: Content) -> Put {
    Put {
        id: String::new(),
        surface: surface.into(),
        content,
        opacity: None,
        blend: None,
        hours: None,
        sound: None,
    }
}

fn patch(a: &str, v: ParamValue) -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(a).unwrap(),
        value: v,
    }
}

/// Runs the editor's clock from `from` to `to` in tenths of a second.
fn run(e: &mut Editor, from: f64, to: f64) {
    let mut t = from;
    while t <= to + 1e-9 {
        e.tick_show(t);
        t += 0.1;
    }
}

#[test]
fn a_piece_is_put_on_a_surface_and_the_others_stay_as_they_are() {
    let mut e = editor();
    assert_eq!(e.ambient_put(put("logo", clock())).unwrap(), "logo");
    assert_eq!(e.project.ambient.pieces[0].source, "ambient-logo");
    assert!(
        e.sources.contains("ambient-logo"),
        "opened without a reload"
    );
    let first = e.project.ambient.pieces[0].clone();
    let id = e
        .ambient_put(put("wall-left", Content::Source("bars".into())))
        .unwrap();
    assert_eq!(id, "wall-left");
    assert_eq!(e.project.ambient.pieces[0], first);
    // the same surface again gets a second piece with a fresh id
    let again = e
        .ambient_put(put("logo", Content::Look("aurora".into())))
        .unwrap_or_else(|_| {
            let look = lumap_core::looks::LOOKS[0].name;
            e.ambient_put(put("logo", Content::Look(look.into())))
                .unwrap()
        });
    assert_eq!(again, "logo-2");
    assert_eq!(e.project.ambient.pieces[0], first);
    assert_eq!(e.project.ambient.pieces.len(), 3);
    // replacing by id keeps its place, its opacity and everything else
    e.edit_ambient(|p| p.ambient.pieces[0].opacity = 0.4);
    let others = e.project.ambient.pieces[1..].to_vec();
    let mut replace = put("wall-right", Content::Source("grid".into()));
    replace.id = "logo".into();
    replace.blend = Some(BlendMode::Add);
    e.ambient_put(replace).unwrap();
    let p = &e.project.ambient.pieces[0];
    assert_eq!(
        (p.surface.as_str(), p.source.as_str()),
        ("wall-right", "grid")
    );
    assert_eq!((p.opacity, p.blend_mode), (0.4, BlendMode::Add));
    assert_eq!(e.project.ambient.pieces[1..], others[..]);
    assert!(
        e.project.source("ambient-logo").is_none(),
        "the clock made for the replaced piece went with it"
    );
    assert!(e.project.validate().iter().all(|i| !i.error));
}

#[test]
fn a_look_put_on_its_piece_again_keeps_the_colour_it_was_given() {
    let mut e = editor();
    let mut fire = put("logo", Content::Look("Campfire".into()));
    fire.id = "fire".into();
    e.ambient_put(fire.clone()).unwrap();
    e.edit_source("ambient-fire", |k| {
        if let SourceKind::Generator { color, .. } = k {
            *color = [0.1, 0.2, 1.0, 1.0];
        }
    });
    let mine = e.project.source("ambient-fire").unwrap().kind.clone();
    e.ambient_put(fire).unwrap();
    assert_eq!(e.project.source("ambient-fire").unwrap().kind, mine);
    // Another look on the piece comes as it is.
    let mut stars = put("logo", Content::Look("Starfield".into()));
    stars.id = "fire".into();
    e.ambient_put(stars).unwrap();
    assert_eq!(
        e.project.source("ambient-fire").unwrap().kind,
        lumap_core::looks::find("Starfield").unwrap().source_kind()
    );
}

#[test]
fn bad_pieces_are_refused_and_change_nothing() {
    let mut e = editor();
    let before = e.project.clone();
    assert!(e.ambient_put(put("ghost", clock())).is_err());
    assert!(e
        .ambient_put(put("logo", Content::Source("ghost".into())))
        .is_err());
    assert!(e
        .ambient_put(put("logo", Content::Look("no such look".into())))
        .is_err());
    let mut bad = put("logo", clock());
    bad.id = "not an id".into();
    assert!(e.ambient_put(bad).is_err());
    assert_eq!(e.project, before);
    assert!(!e.ambient_remove("ghost"));
    assert_eq!(e.ambient_clear(), 0);
    assert!(!e.dirty);
}

#[test]
fn the_scene_can_be_edited_while_live_and_undone_afterwards() {
    let mut e = editor();
    e.enter_show_mode();
    assert!(
        !e.edit(|p| p.name = "no".into()),
        "ordinary edits stay locked"
    );
    e.ambient_put(put("logo", clock())).unwrap();
    assert_eq!(e.project.ambient.pieces.len(), 1);
    assert!(e.dirty);
    assert!(e.ambient_settings(|a| {
        a.enabled = true;
        a.level = 7.0;
        a.after_seconds = f64::NAN;
    }));
    assert_eq!(e.project.ambient.level, 1.0);
    assert_eq!(e.project.ambient.after_seconds, 20.0);
    // an ambient edit cannot reach the rest of the show
    e.edit_ambient(|p| {
        p.name = "changed".into();
        p.surfaces.clear();
        p.ambient.fade_seconds = 1.0;
    });
    assert_ne!(e.project.name, "changed");
    assert!(!e.project.surfaces.is_empty());
    assert_eq!(e.project.ambient.fade_seconds, 1.0);
    e.exit_show_mode();
    assert!(e.undo());
    assert_eq!(e.project.ambient.fade_seconds, 3.0);
}

#[test]
fn deleting_a_surface_takes_its_pieces_in_the_same_step() {
    let mut e = editor();
    e.ambient_put(put("logo", clock())).unwrap();
    e.ambient_put(put("wall-left", Content::Source("bars".into())))
        .unwrap();
    e.selection = Selection::Surface {
        id: "logo".into(),
        mask: None,
    };
    e.delete_selection();
    assert_eq!(e.project.ambient.pieces.len(), 1);
    assert!(e
        .project
        .sources
        .iter()
        .all(|s| !s.id.starts_with(OWN_SOURCE)));
    assert!(e.undo());
    assert_eq!(e.project.ambient.pieces.len(), 2);
    assert!(e.project.surface("logo").is_some());
    assert!(e.project.source("ambient-logo").is_some());
}

#[test]
fn it_comes_when_the_room_is_quiet_and_leaves_on_go() {
    let mut e = editor();
    e.store_cue("one", 0.5);
    e.store_cue("two", 0.5);
    e.ambient_put(put("logo", clock())).unwrap();
    e.ambient_settings(|a| {
        a.enabled = true;
        a.after_seconds = 5.0;
        a.fade_seconds = 2.0;
    });
    run(&mut e, 0.0, 30.0);
    assert_eq!(e.ambient_mix(), 0.0, "never by itself while editing");
    e.sources.set_time(30.0);
    e.enter_show_mode();
    run(&mut e, 30.0, 33.0);
    assert_eq!(e.ambient.phase(), Phase::On, "going live brings it at once");
    assert!(e.ambient_sources().contains(&"ambient-logo"));
    // GO: gone within a second, and it stays away while the list is part way through
    assert!(e.cue_go(0, 33.0));
    run(&mut e, 33.0, 34.2);
    assert_eq!(e.ambient_mix(), 0.0);
    run(&mut e, 34.2, 60.0);
    assert_eq!(
        e.ambient_mix(),
        0.0,
        "a list stepped by hand keeps the room"
    );
    assert_eq!(e.ambient.phase(), Phase::Off);
    // the last cue: when its fade is over the wait starts
    assert!(e.cue_go(1, 60.0));
    run(&mut e, 60.0, 63.0);
    assert_eq!(e.ambient.phase(), Phase::Waiting);
    assert!(e.ambient.next_in().unwrap() < 5.0);
    run(&mut e, 63.0, 70.0);
    assert_eq!(e.ambient.phase(), Phase::On);
    // stop gives the room back too
    assert!(e.cue_go(0, 70.0));
    run(&mut e, 70.0, 72.0);
    e.cue_stop();
    run(&mut e, 72.0, 80.0);
    assert_eq!(e.ambient.phase(), Phase::On);
    // an overlay is not drawn live, so it does not take the wall there; while editing it does,
    // at once
    e.set_overlay_for_test();
    e.tick_show(80.1);
    assert_eq!(e.ambient_mix(), 1.0);
    e.show_mode = false;
    e.ambient_show(true);
    e.tick_show(80.2);
    assert_eq!(e.ambient_mix(), 0.0);
}

impl Editor {
    fn set_overlay_for_test(&mut self) {
        self.project.outputs[0].overlay = Some(lumap_core::project::Overlay::Grid);
    }
}

#[test]
fn controllers_show_hold_and_toggle_it() {
    let mut e = editor();
    e.ambient_put(put("logo", clock())).unwrap();
    e.ambient_settings(|a| a.fade_seconds = 0.0);
    e.tick_show(0.0);
    assert!(e.handle_control(&patch("/ambient/on", ParamValue::Bool(true)), 1.0));
    e.tick_show(1.0);
    e.tick_show(1.1);
    assert_eq!(
        e.ambient.phase(),
        Phase::On,
        "shown on request while editing"
    );
    assert!(e.handle_control(&patch("/ambient/on", ParamValue::Number(0.0)), 2.0));
    run(&mut e, 2.0, 4.0);
    assert_eq!(e.ambient_mix(), 0.0);
    assert!(e.handle_control(&patch("/ambient/toggle", ParamValue::Bool(true)), 4.0));
    assert!(e.handle_control(&patch("/ambient/toggle", ParamValue::Bool(false)), 4.0));
    run(&mut e, 4.0, 4.5);
    assert_eq!(
        e.ambient.phase(),
        Phase::On,
        "letting the button go is not a press"
    );
    assert!(e.handle_control(&patch("/ambient/hold", ParamValue::Bool(true)), 5.0));
    run(&mut e, 5.0, 7.0);
    assert!(e.ambient_standing().held);
    assert_eq!(e.ambient_mix(), 0.0);
    assert!(!e.handle_control(&patch("/ambient/dance", ParamValue::Bool(true)), 7.0));
    // the scene's own values arrive like any parameter, live too
    e.enter_show_mode();
    assert!(e.handle_control(&patch("/ambient/level", ParamValue::Number(0.5)), 8.0));
    assert_eq!(e.project.ambient.level, 0.5);
    assert!(e.handle_control(
        &patch("/ambient/piece/logo/opacity", ParamValue::Number(0.25)),
        8.0
    ));
    assert_eq!(e.project.ambient.pieces[0].opacity, 0.25);
}

#[test]
fn the_wall_shows_the_scene_mixed_in_and_the_show_is_not_changed() {
    let mut e = editor();
    // Use a frame available immediately, independent of the wall clock's background startup.
    let solid = Content::Kind(SourceKind::Solid { color: [1.0; 4] });
    e.ambient_put(put("logo", solid)).unwrap();
    e.ambient_settings(|a| a.fade_seconds = 1.0);
    e.poll_sources(false);
    let output = e.project.surface("logo").unwrap().output.clone();
    let plain = super::super::helpers::scene_for(&mut e, &output).unwrap();
    e.ambient_show(true);
    e.tick_show(0.0);
    e.tick_show(0.5);
    assert!((e.ambient_mix() - 0.5).abs() < 1e-9, "half way in");
    e.poll_sources_now(false);
    assert!(
        e.sources.frame("ambient-logo").is_some(),
        "its content is drawn"
    );
    let before = e.project.clone();
    let mixed = super::super::helpers::scene_for(&mut e, &output).unwrap();
    assert_eq!(e.project, before);
    assert_eq!(mixed.draws.len(), plain.draws.len() + 1);
    e.ambient_show(false);
    run(&mut e, 0.6, 3.0);
    let after = super::super::helpers::scene_for(&mut e, &output).unwrap();
    assert_eq!(after.draws.len(), plain.draws.len());
}

/// The brightest thing on the wall `output` draws this frame, 0 to 255.
fn brightest(e: &mut Editor, output: &str) -> u8 {
    e.poll_sources(false);
    let scene = super::super::helpers::scene_for(e, output).unwrap();
    lumap_render::software::render_at(&scene, 64, 36)
        .pixels()
        .flat_map(|p| [p.0[0], p.0[1], p.0[2]])
        .max()
        .unwrap()
}

/// A live room with one piece, white bars on `wall-left`, for the evening only, at `hour`.
fn evening_room(hour: f64) -> (Editor, String) {
    let mut e = editor();
    e.ambient_put(Put {
        id: "evening".into(),
        hours: Some(Some(day_part("evening").unwrap().hours)),
        ..put("wall-left", Content::Source("bars".into()))
    })
    .unwrap();
    e.ambient_settings(|a| {
        a.enabled = true;
        a.fade_seconds = 1.0;
    });
    let output = e.project.surface("wall-left").unwrap().output.clone();
    e.fixed_clock_secs = Some(hour * 3600.0);
    e.enter_show_mode();
    (e, output)
}

#[test]
fn when_the_evening_ends_the_wall_fades_to_black_and_the_show_stays_away() {
    let (mut e, output) = evening_room(22.9);
    run(&mut e, 0.0, 3.0);
    assert_eq!(e.ambient.phase(), Phase::On);
    let lit = brightest(&mut e, &output);
    assert!(lit > 150, "{lit}");
    assert_eq!(e.ambient_dark_because(), None);
    // Eleven at night: the piece's hours are over. It fades rather than cuts.
    e.fixed_clock_secs = Some(23.0 * 3600.0);
    run(&mut e, 3.1, 3.5);
    let fading = brightest(&mut e, &output);
    assert!(fading > 0 && fading < lit, "{fading} of {lit}");
    assert!(e.show_busy(), "a fade needs every frame");
    run(&mut e, 3.6, 10.0);
    assert_eq!(brightest(&mut e, &output), 0, "black until the evening");
    assert_eq!(e.ambient_mix(), 0.0, "the lamp goes out with it");
    assert!(!e.show_busy());
    assert_eq!(
        e.ambient_dark_because(),
        Some("The wall is dark: no piece is set for this hour.")
    );
    // Off brings the show's picture back.
    e.ambient_show(false);
    e.ambient_settings(|a| a.enabled = false);
    run(&mut e, 10.1, 12.0);
    assert!(brightest(&mut e, &output) > 0);
    assert_eq!(e.ambient_dark_because(), None);
}

#[test]
fn going_live_at_night_never_flashes_the_show() {
    let (mut e, output) = evening_room(23.5);
    for t in [0.0, 0.1, 0.5, 2.0] {
        e.tick_show(t);
        assert_eq!(brightest(&mut e, &output), 0, "at {t} s");
    }
    // With no piece to its name the scene has no room: going live shows the show.
    e.exit_show_mode();
    e.ambient_remove("evening");
    e.enter_show_mode();
    e.tick_show(3.0);
    assert!(brightest(&mut e, &output) > 0);
}

#[test]
fn no_brightness_is_black_and_saving_energy_is_only_dimmer() {
    let (mut e, output) = evening_room(21.0);
    run(&mut e, 0.0, 3.0);
    let full = brightest(&mut e, &output);
    // Saving energy at 60 %: darker, and the show is as far away as before.
    e.power.ambient_scale = 0.6;
    let look = e.ambient_look();
    assert_eq!((look.mix, look.show), (1.0, 0.0));
    assert!((look.light - 0.6).abs() < 1e-9 && (e.ambient_mix() - 0.6).abs() < 1e-9);
    let saving = brightest(&mut e, &output);
    assert!(saving > 0 && saving < full, "{saving} of {full}");
    // Ambient brightness pulled to 0 is a dark wall.
    e.power.ambient_scale = 1.0;
    e.ambient_settings(|a| a.level = 0.0);
    e.tick_show(3.1);
    assert_eq!(brightest(&mut e, &output), 0);
    assert_eq!(
        e.ambient_dark_because(),
        Some("The wall is dark: Ambient brightness is at 0.")
    );
    // So is hiding the last piece.
    e.ambient_settings(|a| a.level = 1.0);
    e.edit_ambient(|p| p.ambient.pieces[0].visible = false);
    run(&mut e, 3.2, 6.0);
    assert_eq!(brightest(&mut e, &output), 0);
    assert_eq!(
        e.ambient_dark_because(),
        Some("The wall is dark: every piece is hidden.")
    );
}

#[test]
fn a_wall_borrowed_for_a_check_comes_back_as_it_was() {
    let (mut e, _) = evening_room(21.0);
    run(&mut e, 0.0, 3.0);
    assert_eq!(e.ambient.phase(), Phase::On);
    let white = Arc::new(lumap_sources::Frame::solid(4, 4, [255, 255, 255, 255]));
    e.scan_pattern = Some(("output".into(), white));
    run(&mut e, 3.1, 8.0);
    assert!(e.ambient.showing(), "nobody is told that it went");
    assert_eq!(e.ambient_look(), lumap_core::ambient::Look::SCENE);
    e.scan_pattern = None;
    e.tick_show(8.1);
    assert_eq!(e.ambient_look(), lumap_core::ambient::Look::SCENE);
}

#[test]
fn what_is_on_the_wall_becomes_the_scene() {
    let mut e = editor();
    e.set_param("/surface/logo/opacity", ParamValue::Number(0.0));
    e.commit();
    let lit = e
        .project
        .surfaces
        .iter()
        .filter(|s| s.visible && s.opacity > 0.0)
        .count();
    assert_eq!(e.ambient_keep_wall(), lit);
    assert_eq!(e.project.ambient.pieces.len(), lit);
    assert!(e.project.ambient.piece("logo").is_none());
    assert!(e.project.ambient.piece("wall-left").is_some());
    assert_eq!(e.ambient_clear(), lit);
    assert!(e.project.ambient.pieces.is_empty());
}

#[test]
fn the_hour_swaps_one_part_of_the_day_for_the_next() {
    let mut e = Editor::new(demo_project(), None);
    let surface = e.project.surfaces[0].id.clone();
    let source = e.project.sources[0].id.clone();
    let hours = |name: &str| day_part(name).unwrap().hours;
    for name in ["midday", "night"] {
        e.ambient_put(Put {
            id: name.into(),
            hours: Some(Some(hours(name))),
            ..put(&surface, Content::Source(source.clone()))
        })
        .unwrap();
    }
    e.ambient_settings(|a| a.enabled = true);
    e.show_mode = true;
    let drawn = |e: &Editor| -> Vec<String> {
        e.project
            .with_ambient_at(1.0, e.ambient_time)
            .surfaces
            .iter()
            .filter(|s| s.id.starts_with("ambient-piece-"))
            .map(|s| s.id.clone())
            .collect()
    };
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    e.tick_ambient(0.0);
    assert_eq!(e.ambient_time, Some(12.0));
    assert_eq!(drawn(&e), ["ambient-piece-midday"]);
    e.fixed_clock_secs = Some(23.5 * 3600.0);
    e.tick_ambient(1.0);
    assert_eq!(drawn(&e), ["ambient-piece-night"]);
    e.fixed_clock_secs = Some(18.0 * 3600.0);
    e.tick_ambient(1.5);
    assert!(drawn(&e).is_empty(), "nothing has dusk for its hours");
    // With no clock held still the computer's is asked, and it is some hour of the day as soon
    // as the system has said the time zone.
    e.fixed_clock_secs = None;
    e.tick_ambient(1.6);
    let until = Instant::now() + std::time::Duration::from_secs(30);
    while e.ambient_time.is_none() && Instant::now() < until {
        e.tick_ambient(1.6);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(e.ambient_time.is_some_and(|h| (0.0..24.0).contains(&h)));
    // Replacing a piece without saying when keeps its hours; saying "all day" clears them;
    // with no timed piece the hour is not asked about at all.
    e.ambient_put(Put {
        id: "night".into(),
        opacity: Some(0.5),
        ..put(&surface, Content::Source(source.clone()))
    })
    .unwrap();
    assert_eq!(
        e.project.ambient.piece("night").unwrap().hours,
        Some(hours("night"))
    );
    e.ambient_put(Put {
        id: "night".into(),
        hours: Some(None),
        ..put(&surface, Content::Source(source.clone()))
    })
    .unwrap();
    assert_eq!(e.project.ambient.piece("night").unwrap().hours, None);
    e.ambient_remove("midday");
    e.tick_ambient(2.0);
    assert_eq!(e.ambient_time, None);
}

#[test]
fn the_wall_can_be_borrowed_while_only_the_ambient_scene_is_live() {
    let mut e = Editor::new(demo_project(), None);
    assert!(e.wall_can_be_borrowed(), "not live");
    e.show_mode = true;
    assert!(
        e.wall_can_be_borrowed(),
        "live with nothing running: ambient only"
    );
    // A cue list part way through has the room: a check would cut into the show.
    e.show_mode = false;
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.show_mode = true;
    assert_eq!(e.project.cues.len(), 2);
    assert!(e.cue_go(0, 0.0));
    e.tick_ambient(0.1);
    assert!(!e.wall_can_be_borrowed(), "a show is running");
    e.show_mode = false;
    assert!(
        e.wall_can_be_borrowed(),
        "out of show mode the user is mapping"
    );
}

#[test]
fn solar_schedule_shifts_day_parts_with_sun_times() {
    use lumap_core::sun::{sun_times, SunLocation, SunSchedule};
    let mut e = Editor::new(demo_project(), None);
    let surface = e.project.surfaces[0].id.clone();
    let source = e.project.sources[0].id.clone();
    let golden = day_part("golden").unwrap().hours;
    let dusk = day_part("dusk").unwrap().hours;
    e.ambient_put(Put {
        id: "gold".into(),
        hours: Some(Some(golden)),
        ..put(&surface, Content::Source(source.clone()))
    })
    .unwrap();
    e.ambient_put(Put {
        id: "dusk".into(),
        hours: Some(Some(dusk)),
        ..put(&surface, Content::Source(source))
    })
    .unwrap();
    // Winter solstice in London: sunset around 15:53, so 16:15 is already dusk under Solar,
    // whereas fixed clock hours still treat 16:15 as Golden hour.
    let loc = SunLocation::default();
    let winter_sun = sun_times(loc.latitude, loc.longitude, 2026, 12, 21, 0.0).unwrap();
    assert!(winter_sun.sunset < 16.0);
    e.ambient_settings(|a| {
        a.sun_schedule = SunSchedule::Solar;
        a.location = Some(SunLocation::default());
    });
    let names = |hour: f64, sun| -> Vec<String> {
        e.project
            .ambient_pieces_at_with_sun(Some(hour), sun)
            .into_iter()
            .map(|(p, _)| p.id.clone())
            .collect()
    };
    assert_eq!(names(16.25, None), vec!["gold"]);
    assert_eq!(names(16.25, Some(winter_sun)), vec!["dusk"]);
}

#[test]
fn shape_of_supports_quad_bezier_and_clamps_extremes() {
    let mut e = Editor::new(demo_project(), None);
    let sid = e.project.surfaces[0].id.clone();
    let Ok(mesh) = lumap_core::warp::BezierMesh::flat(1, 1) else {
        panic!("1x1 bezier");
    };
    let bz = WarpKind::Bezier(mesh);
    e.edit(|p| {
        if let Some(s) = p.surface_mut(&sid) {
            s.warp = bz;
        }
    });
    let aspect = ambient::shape_of(&e.project, &sid).unwrap();
    assert!((0.1..=20.0).contains(&aspect));
}

#[test]
fn ambient_put_refuses_teleporting_track_and_accepts_smooth_track() {
    use lumap_core::project::ambient_sound::PieceSound;
    let dir = tempfile::tempdir().unwrap();
    let project_file = dir.path().join("show.lumap.toml");
    let track_bad = dir.path().join("bad.track.json");
    std::fs::write(
        &track_bad,
        r#"[{"t":0.0,"x":100,"y":500,"scale":1.0,"visible":true},{"t":0.1,"x":1800,"y":500,"scale":1.0,"visible":true}]"#,
    )
    .unwrap();
    let track_good = dir.path().join("good.track.json");
    std::fs::write(
        &track_good,
        r#"[{"t":0.0,"x":200,"y":500,"scale":1.0,"visible":true},{"t":1.0,"x":400,"y":500,"scale":1.0,"visible":true},{"t":2.0,"x":220,"y":500,"scale":1.0,"visible":true}]"#,
    )
    .unwrap();

    let mut e = Editor::new(demo_project(), Some(project_file));
    let surf = e.project.surfaces[0].id.clone();

    let bad = Put {
        sound: Some(Some(PieceSound {
            track: Some("bad.track.json".into()),
            ..PieceSound::new("steps.wav")
        })),
        ..put(&surf, clock())
    };
    let err = e.ambient_put(bad).unwrap_err();
    assert!(err.contains("failed travel check"), "{err}");
    assert!(
        e.project.ambient.pieces.is_empty(),
        "show untouched on reject"
    );

    let good = Put {
        sound: Some(Some(PieceSound {
            track: Some("good.track.json".into()),
            ..PieceSound::new("steps.wav")
        })),
        ..put(&surf, clock())
    };
    assert!(e.ambient_put(good).is_ok());
    assert_eq!(e.project.ambient.pieces.len(), 1);
}

/// Minutes and seconds past an hour, as an hour of the day.
fn at(hour: u32, minute: u32, second: u32) -> f64 {
    f64::from(hour) + f64::from(minute) / 60.0 + f64::from(second) / 3600.0
}

/// A live room with a grey picture for Dusk and one for Evening on `wall-left`, crossing over
/// the five minutes a new scene comes with. Each has a source nothing else shows.
fn dusk_and_evening(hour: f64) -> (Editor, String) {
    let mut e = editor();
    for name in ["dusk", "evening"] {
        let grey = SourceKind::Solid {
            color: [0.6, 0.6, 0.6, 1.0],
        };
        e.ambient_put(Put {
            id: name.into(),
            hours: Some(Some(day_part(name).unwrap().hours)),
            ..put("wall-left", Content::Kind(grey))
        })
        .unwrap();
    }
    e.ambient_settings(|a| {
        a.enabled = true;
        a.fade_seconds = 1.0;
    });
    let output = e.project.surface("wall-left").unwrap().output.clone();
    e.fixed_clock_secs = Some(hour * 3600.0);
    e.enter_show_mode();
    run(&mut e, 0.0, 3.0);
    assert_eq!(e.ambient.phase(), Phase::On);
    (e, output)
}

/// Moves the room's clock to `hour`, ticks, and gives how much of each piece the wall draws.
fn pieces_at(e: &mut Editor, output: &str, now: f64, hour: f64) -> Vec<(String, f64)> {
    e.fixed_clock_secs = Some(hour * 3600.0);
    e.tick_show(now);
    e.poll_sources(false);
    let scene = super::super::helpers::scene_for(e, output).unwrap();
    let piece = |id: &str| id.strip_prefix("ambient-piece-").map(str::to_string);
    let draws = scene.draws.iter();
    draws
        .filter_map(|d| Some((piece(&d.id)?, d.opacity)))
        .collect()
}

fn assert_pieces(got: &[(String, f64)], want: &[(&str, f64)]) {
    assert_eq!(got.len(), want.len(), "{got:?} for {want:?}");
    for ((id, up), (want_id, want_up)) in got.iter().zip(want) {
        assert!(
            id == want_id && (up - want_up).abs() < 1e-3,
            "{got:?} for {want:?}"
        );
    }
}

#[test]
fn dusk_crosses_into_evening_and_the_wall_is_never_brighter_than_one_of_them() {
    let (mut e, output) = dusk_and_evening(19.5);
    let one = brightest(&mut e, &output);
    assert!(one > 50, "{one}");
    // Nothing at 19:55, half way at 19:57:30, done on the hour.
    let half = [("dusk", 0.5), ("evening", 0.5)];
    assert_pieces(
        &pieces_at(&mut e, &output, 3.1, at(19, 54, 59)),
        &[("dusk", 1.0)],
    );
    assert_pieces(&pieces_at(&mut e, &output, 3.2, at(19, 57, 30)), &half);
    assert_pieces(&pieces_at(&mut e, &output, 3.3, 20.0), &[("evening", 1.0)]);
    let mut dusk_was = 1.0;
    for second in 0..=360 {
        let hour = at(19, 54, 30) + f64::from(second) / 3600.0;
        let now = 4.0 + f64::from(second) / 10.0;
        let up = pieces_at(&mut e, &output, now, hour);
        let dusk = up.iter().find(|(id, _)| id == "dusk").map_or(0.0, |p| p.1);
        assert!(
            (dusk_was - dusk).abs() < 0.01,
            "a jump at {hour}: {dusk_was} to {dusk}"
        );
        dusk_was = dusk;
        let bright = brightest(&mut e, &output);
        assert!(
            bright > 0 && bright <= one + 1,
            "{bright} of {one} at {hour}"
        );
    }
    assert_eq!(dusk_was, 0.0);
}

#[test]
fn the_picture_that_comes_runs_before_its_hour_strikes() {
    let mut e = editor();
    for (name, look) in [("dusk", "Starfield"), ("evening", "Campfire")] {
        e.ambient_put(Put {
            id: name.into(),
            hours: Some(Some(day_part(name).unwrap().hours)),
            ..put("wall-left", Content::Look(look.into()))
        })
        .unwrap();
    }
    e.ambient_settings(|a| a.enabled = true);
    let output = e.project.surface("wall-left").unwrap().output.clone();
    e.fixed_clock_secs = Some(at(19, 50, 0) * 3600.0);
    e.enter_show_mode();
    run(&mut e, 0.0, 5.0);
    // The fire's picture at `now`, seconds on the app's clock, and `hour` in the room.
    let mut fire = |now: f64, hour: f64| {
        e.sources.set_time(now);
        let up = pieces_at(&mut e, &output, now, hour);
        (Arc::clone(e.sources.frame("ambient-evening").unwrap()), up)
    };
    // Before the crossfade it rests: the same picture two seconds on.
    let (resting, _) = fire(6.0, at(19, 54, 0));
    assert!(Arc::ptr_eq(&resting, &fire(8.0, at(19, 54, 2)).0));
    // Half way in, still before the hour, it burns.
    let (first, up) = fire(10.0, at(19, 57, 30));
    assert_pieces(&up, &[("dusk", 0.5), ("evening", 0.5)]);
    assert!(!Arc::ptr_eq(&resting, &first), "a fresh picture comes in");
    let (then, _) = fire(12.0, at(19, 57, 32));
    assert_ne!(first.rgba, then.rgba, "and it moves");
}

#[test]
fn a_rule_that_hides_one_piece_in_the_crossfade_never_makes_the_wall_brighter() {
    use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
    for hidden in ["dusk", "evening"] {
        let (mut e, output) = dusk_and_evening(19.5);
        let one = brightest(&mut e, &output);
        e.add_rule(Rule {
            id: "hide".into(),
            name: "hide".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: true,
            actions: vec![RuleAction::AmbientPieceVisible {
                piece: hidden.into(),
                visible: false,
            }],
            cooldown_seconds: 0.0,
        });
        assert_eq!(pieces_at(&mut e, &output, 3.1, at(19, 57, 30)).len(), 2);
        assert!(e.test_rule("hide", 3.1));
        assert!(!e.project.ambient.piece(hidden).unwrap().visible);
        for second in 0..=200 {
            let hour = at(19, 57, 30) + f64::from(second) / 3600.0;
            let up = pieces_at(&mut e, &output, 3.2 + f64::from(second) / 10.0, hour);
            assert!(up.iter().all(|(id, _)| id != hidden), "{up:?}");
            let bright = brightest(&mut e, &output);
            assert!(bright <= one + 1, "{bright} of {one} at {hour}");
        }
        // Past the hour: the evening in full, or the dark when it is the one that was hidden.
        let after = brightest(&mut e, &output);
        assert_eq!(after > 50, hidden == "dusk", "{hidden}: {after} of {one}");
    }
}

#[test]
fn a_change_by_hand_is_never_left_half_way_and_its_end_is_no_cut() {
    // Taken over well before the hour: held until Evening, and it crosses into it.
    let (mut e, output) = dusk_and_evening(19.0);
    assert!(e.take_over("a hand"));
    let half = [("dusk", 0.5), ("evening", 0.5)];
    assert_pieces(
        &pieces_at(&mut e, &output, 3.1, at(19, 50, 0)),
        &[("dusk", 1.0)],
    );
    assert_pieces(&pieces_at(&mut e, &output, 3.2, at(19, 57, 30)), &half);
    assert!(e.takeover_view().is_some(), "still held");
    assert_pieces(&pieces_at(&mut e, &output, 3.3, 20.0), &[("evening", 1.0)]);
    assert!(e.takeover_view().is_none());
    // Taken over in the middle of the crossfade, it outlasts the hour: what was going stays.
    let (mut e, output) = dusk_and_evening(at(19, 57, 30));
    assert!(e.take_over("a hand"));
    for hour in [at(19, 57, 30), at(19, 59, 0), at(20, 1, 0)] {
        assert_pieces(&pieces_at(&mut e, &output, 3.1, hour), &[("dusk", 1.0)]);
    }
}
