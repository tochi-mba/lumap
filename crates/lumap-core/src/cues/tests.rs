use super::*;
use crate::project::{demo_project, Playback, Source, SourceKind};

fn project_with_cues() -> Project {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "clip".into(),
        kind: SourceKind::Video {
            path: "c.mp4".into(),
            playback: Playback::default(),
        },
    });
    let mut dark = capture(&p);
    dark.insert("/surface/logo/opacity".into(), ParamValue::Number(0.0));
    dark.insert("/show/blackout".into(), ParamValue::Bool(true));
    let mut bright = capture(&p);
    bright.insert("/surface/logo/opacity".into(), ParamValue::Number(1.0));
    p.cues = vec![
        Cue {
            role: None,
            wait_for_go: false,
            id: "dark".into(),
            name: "Dark".into(),
            fade_seconds: 2.0,
            follow_seconds: None,
            values: dark,
        },
        Cue {
            role: None,
            wait_for_go: false,
            id: "bright".into(),
            name: "Bright".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            values: bright,
        },
    ];
    p
}

#[test]
fn capture_covers_every_live_address() {
    let p = project_with_cues();
    let addrs = live_addresses(&p);
    assert!(!addrs.contains(&"/show/blackout".to_string()));
    assert!(!addrs.contains(&"/show/master".to_string()));
    assert!(addrs.contains(&"/surface/logo/visible".to_string()));
    assert!(addrs.contains(&"/output/left/gamma".to_string()));
    assert!(addrs.contains(&"/source/clip/speed".to_string()));
    assert!(
        !addrs.iter().any(|a| a.starts_with("/source/grid")),
        "patterns have no transport"
    );
    let snap = capture(&p);
    assert_eq!(snap.len(), addrs.len(), "every live address resolves");
    assert_eq!(snap["/surface/logo/opacity"], ParamValue::Number(0.8));
}

#[test]
fn values_blend() {
    assert_eq!(
        blend_value(&ParamValue::Number(0.0), &ParamValue::Number(1.0), 0.25),
        ParamValue::Number(0.25)
    );
    assert_eq!(
        blend_value(&ParamValue::Number(0.0), &ParamValue::Number(1.0), 7.0),
        ParamValue::Number(1.0)
    );
    assert_eq!(
        blend_value(&ParamValue::Bool(false), &ParamValue::Bool(true), 0.49),
        ParamValue::Bool(false)
    );
    assert_eq!(
        blend_value(&ParamValue::Bool(false), &ParamValue::Bool(true), 0.5),
        ParamValue::Bool(true)
    );
    assert_eq!(
        blend_value(&ParamValue::Text("a".into()), &ParamValue::Number(2.0), 0.0),
        ParamValue::Number(2.0)
    );
}

#[test]
fn runner_fades_numbers_and_switches_bools_at_midpoint() {
    let mut p = project_with_cues();
    let mut r = CueRunner::default();
    assert!(r.tick(0.0).is_empty());
    assert_eq!(r.go_next(&p, 10.0), Some(0));
    assert!(r.is_fading());
    let apply = |p: &mut Project, patches: Vec<ParamPatch>| {
        for patch in patches {
            p.apply_patch(&patch).unwrap();
        }
    };
    apply(&mut p, r.tick(10.5));
    assert!(
        (p.surface("logo").unwrap().opacity - 0.6).abs() < 1e-9,
        "quarter way: 0.8 -> 0.0"
    );
    assert!(!p.blackout, "bools hold until half way");
    apply(&mut p, r.tick(11.0));
    assert!(p.blackout);
    assert!(r.is_fading());
    apply(&mut p, r.tick(12.5));
    assert_eq!(p.surface("logo").unwrap().opacity, 0.0);
    assert!(!r.is_fading(), "fade finished");
    assert!(r.tick(13.0).is_empty());
    // Next cue has zero fade: lands immediately.
    assert_eq!(r.go_next(&p, 20.0), Some(1));
    apply(&mut p, r.tick(20.0));
    assert_eq!(p.surface("logo").unwrap().opacity, 1.0);
    assert!(!r.is_fading());
    assert_eq!(r.next_index(p.cues.len()), None);
    assert_eq!(r.go_next(&p, 21.0), None, "stops after the last cue");
    assert_eq!(r.current, Some(1), "the last cue stays current");
    r.stop();
    assert!(!r.is_fading());
    let empty = Project::default();
    assert_eq!(r.go_next(&empty, 0.0), None);
}

fn timed(id: &str, fade: f64, follow: Option<f64>) -> Cue {
    Cue {
        role: None,
        wait_for_go: false,
        id: id.into(),
        name: String::new(),
        fade_seconds: fade,
        follow_seconds: follow,
        values: BTreeMap::new(),
    }
}

#[test]
fn a_list_with_follow_times_runs_itself_and_ends() {
    let mut p = demo_project();
    p.cues = vec![
        timed("a", 2.0, Some(10.0)),
        timed("b", 2.0, Some(5.0)),
        timed("c", 3.0, None),
        timed("d", 1.0, Some(4.0)),
    ];
    assert_eq!(run_seconds(&p.cues), Some(18.0));
    assert_eq!(start_times(&p.cues), vec![0.0, 10.0, 15.0]);
    let mut r = CueRunner::default();
    assert_eq!(r.follow_in(&p.cues, 0.0), None, "nothing has gone");
    assert_eq!(r.follow_due(&p.cues, 99.0), None);
    assert_eq!(r.run_left(&p.cues, 99.0), None);
    assert!(!r.is_running(&p.cues));
    assert_eq!(r.go_next(&p, 100.0), Some(0));
    assert!(r.is_running(&p.cues));
    assert_eq!(r.follow_at(&p.cues), Some(110.0));
    assert_eq!(r.follow_in(&p.cues, 104.0), Some(6.0));
    assert_eq!(r.run_left(&p.cues, 104.0), Some(6.0 + 5.0 + 3.0));
    assert_eq!(r.follow_due(&p.cues, 109.9), None);
    assert_eq!(r.follow_due(&p.cues, 110.0), Some(1));
    let b = p.cues[1].clone();
    r.go(&p, &b, 1, 110.0);
    assert_eq!(r.follow_due(&p.cues, 114.0), None);
    assert_eq!(r.follow_due(&p.cues, 115.5), Some(2));
    assert_eq!(r.follow_in(&p.cues, 400.0), Some(0.0), "never negative");
    let c = p.cues[2].clone();
    r.go(&p, &c, 2, 115.0);
    assert_eq!(r.follow_in(&p.cues, 500.0), None, "this cue waits for GO");
    assert_eq!(r.follow_due(&p.cues, 500.0), None);
    assert_eq!(r.run_left(&p.cues, 500.0), None);
    assert!(!r.is_running(&p.cues));
}

#[test]
fn go_and_back_stop_at_parts_and_pass_the_hits() {
    let hit = |id: &str, follow| Cue {
        role: Some(CueRole::Hit),
        ..timed(id, 0.0, Some(follow))
    };
    let mut cues = vec![
        timed("dawn", 1.0, Some(10.0)),
        timed("drop", 1.0, Some(2.0)),
        hit("flash", 0.0),
        hit("dim", 2.0),
        hit("flash-2", 0.0),
        hit("dim-2", 2.0),
        timed("end", 1.0, None),
    ];
    let mut r = CueRunner::default();
    assert_eq!(
        (r.next_stop(&cues), r.back_stop(&cues, 0.0)),
        (Some(0), None)
    );
    // In the fall of the second hit, four and a half seconds into its part.
    (r.current, r.since) = (Some(5), Some(100.0));
    assert_eq!(r.next_stop(&cues), Some(6));
    assert_eq!(r.back_stop(&cues, 100.5), Some(1), "the part's own start");
    // Just into the part: the one before, whether a hit has gone yet or not.
    (r.current, r.since) = (Some(1), Some(100.0));
    assert_eq!(r.back_stop(&cues, 101.5), Some(0));
    assert_eq!(r.back_stop(&cues, 102.5), Some(1));
    r.paused = Some(101.0);
    assert_eq!(r.back_stop(&cues, 900.0), Some(0), "a pause takes no time");
    r.paused = None;
    // A part that waits for GO never goes back to itself, nor does a list that is held.
    (r.current, r.since) = (Some(6), Some(100.0));
    assert_eq!(r.back_stop(&cues, 500.0), Some(1));
    assert_eq!(r.next_stop(&cues), None);
    (r.current, r.since) = (Some(5), None);
    assert_eq!(r.back_stop(&cues, 500.0), Some(0));
    // A show made before cues had roles names its hits; your own cue of that name stays.
    for (id, made) in [("show-003-hit", true), ("hit", false)] {
        let old = Cue {
            id: id.into(),
            name: "Hit".into(),
            ..timed("x", 0.0, None)
        };
        assert_eq!(old.is_hit(), made, "{id}");
    }
    cues.truncate(3);
    assert_eq!(
        r.back_stop(&cues, 0.0),
        None,
        "a cue that is no longer there"
    );
    let text = toml::to_string(&cues[2]).unwrap();
    assert!(text.contains("role = \"hit\""), "{text}");
    assert_eq!(toml::from_str::<Cue>(&text).unwrap(), cues[2]);
    assert!(!toml::to_string(&cues[0]).unwrap().contains("role"));
}

#[test]
fn hold_and_stop_disarm_the_follow_on_until_the_next_go() {
    let mut p = demo_project();
    p.cues = vec![timed("a", 4.0, Some(1.0)), timed("b", 0.0, None)];
    let mut r = CueRunner::default();
    r.go_next(&p, 0.0);
    r.hold();
    assert!(r.is_fading(), "hold lets the fade finish");
    assert_eq!(r.follow_due(&p.cues, 60.0), None);
    assert!(!r.is_running(&p.cues));
    let a = p.cues[0].clone();
    r.go(&p, &a, 0, 70.0);
    assert_eq!(r.follow_due(&p.cues, 71.0), Some(1));
    r.stop();
    assert!(!r.is_fading());
    assert_eq!(r.follow_due(&p.cues, 99.0), None);
    assert_eq!(r.current, Some(0), "the cue stays current");
    r.delay(1.0);
    assert_eq!(r.since, None, "nothing to delay");
}

#[test]
fn a_paused_list_stands_still_and_runs_on_as_if_no_time_had_passed() {
    let mut p = demo_project();
    p.cues = vec![timed("a", 4.0, Some(10.0)), timed("b", 0.0, None)];
    let mut r = CueRunner::default();
    assert!(!r.resume(0.0), "not paused");
    r.go_next(&p, 100.0);
    assert!(r.pause(102.0));
    assert!(!r.pause(103.0), "paused already");
    // However long it is paused, the fade stays half done and nothing follows on.
    assert_eq!(r.follow_in(&p.cues, 500.0), Some(8.0));
    assert_eq!(r.follow_due(&p.cues, 500.0), None);
    r.tick(500.0);
    assert!(r.is_fading(), "the fade is not over");
    assert_eq!(r.fade.as_ref().unwrap().progress(r.paused.unwrap()), 0.5);
    // Let go 400 s later: two seconds of fade and eight of waiting are still to come.
    assert!(r.resume(502.0));
    assert_eq!(r.paused, None);
    assert_eq!(r.fade.as_ref().unwrap().progress(502.0), 0.5);
    assert_eq!(r.follow_at(&p.cues), Some(510.0));
    assert_eq!(r.follow_due(&p.cues, 509.0), None);
    assert_eq!(r.follow_due(&p.cues, 510.0), Some(1));
    r.tick(504.0);
    assert!(!r.is_fading());
    // A list paused at the moment its next cue is due does not let it go.
    assert!(r.pause(510.0));
    assert_eq!(r.follow_due(&p.cues, 510.0), None);
    // A GO ends the pause, and so does a stop.
    let b = p.cues[1].clone();
    r.go(&p, &b, 1, 600.0);
    assert_eq!(r.paused, None);
    r.pause(601.0);
    r.stop();
    assert_eq!(r.paused, None);
    // A pause that ends at no time at all moves nothing.
    let a = p.cues[0].clone();
    r.go(&p, &a, 0, 700.0);
    r.pause(701.0);
    assert!(r.resume(f64::NAN));
    assert_eq!(r.follow_at(&p.cues), Some(710.0));
}

#[test]
fn a_part_that_waits_for_go_holds_the_list_there_and_keeps_the_times_after_it() {
    let hit = |id: &str, follow| Cue {
        role: Some(CueRole::Hit),
        ..timed(id, 0.0, Some(follow))
    };
    let mut p = demo_project();
    p.cues = vec![
        Cue {
            wait_for_go: true,
            ..timed("a", 4.0, Some(2.0))
        },
        hit("flash", 1.0),
        timed("b", 0.0, Some(5.0)),
        timed("c", 0.0, None),
    ];
    assert_eq!(start_times(&p.cues), [0.0, 2.0, 3.0, 8.0], "its times stay");
    let mut r = CueRunner::default();
    r.go_next(&p, 100.0);
    // The hit inside the part goes by itself: the wait is at the end of the part.
    assert!(!r.waits_next(&p.cues) && !r.wait_if_due(&p.cues, 102.0));
    assert_eq!(r.follow_due(&p.cues, 102.0), Some(1));
    let flash = p.cues[1].clone();
    r.go(&p, &flash, 1, 102.0);
    assert!(r.waits_next(&p.cues) && !r.wait_if_due(&p.cues, 102.9));
    assert_eq!(r.follow_due(&p.cues, 110.0), None, "never by itself");
    assert!(r.wait_if_due(&p.cues, 103.4));
    assert_eq!(r.waiting, Some(103.0), "when it was due, not when noticed");
    assert!(!r.wait_if_due(&p.cues, 103.5), "said once");
    // It stands there, however long, while the fade goes on to its end.
    assert_eq!(r.place(&p.cues, 900.0), Some(3.0));
    assert_eq!(r.follow_in(&p.cues, 900.0), Some(0.0));
    assert!(r.is_running(&p.cues) && r.is_fading());
    r.tick(104.0);
    assert!(!r.is_fading());
    assert_eq!(r.next_stop(&p.cues), Some(2));
    assert_eq!(r.back_stop(&p.cues, 900.0), Some(0));
    // Without the wait it runs on, as if no time had passed.
    assert!(r.run_on(500.0) && !r.run_on(501.0));
    p.cues[0].wait_for_go = false;
    assert_eq!(r.follow_due(&p.cues, 500.0), Some(2));
    // A list that loops waits before it goes round, and GO takes it there.
    p.cues[3].follow_seconds = Some(1.0);
    p.cues[3].wait_for_go = true;
    let c = p.cues[3].clone();
    r.go(&p, &c, 3, 600.0);
    assert_eq!(r.next_stop(&p.cues), None);
    assert!(r.wait_if_due(&p.cues, 601.0));
    assert_eq!(r.next_stop(&p.cues), Some(0));
    r.stop();
    assert_eq!((r.waiting, r.place(&p.cues, 700.0)), (None, None));
    // The flag is in the file only where it is set.
    let text = p.to_toml().unwrap();
    assert_eq!(text.matches("wait_for_go = true").count(), 1, "{text}");
    assert_eq!(Project::from_toml(&text).unwrap().cues, p.cues);
}

#[test]
fn a_hit_leaves_the_fade_of_its_part_running() {
    let mut p = demo_project();
    let set = |id: &str, role, fade, values: &[(&str, f64)]| Cue {
        role,
        values: values
            .iter()
            .map(|(a, v)| ((*a).to_string(), ParamValue::Number(*v)))
            .collect(),
        ..timed(id, fade, None)
    };
    p.surfaces[0].opacity = 0.0;
    p.master = 0.0;
    let (layer, flash) = (
        format!("/surface/{}/opacity", p.surfaces[0].id),
        "/show/master",
    );
    let part = set("part", None, 4.0, &[(layer.as_str(), 1.0), (flash, 0.0)]);
    let hit = set("hit", Some(CueRole::Hit), 0.0, &[(flash, 1.0)]);
    let fall = set("fall", Some(CueRole::Hit), 1.0, &[(flash, 0.0)]);
    let mut r = CueRunner::default();
    let tick = |r: &mut CueRunner, p: &mut Project, now| {
        for patch in r.tick(now) {
            p.apply_patch(&patch).unwrap();
        }
        (p.surfaces[0].opacity, p.master)
    };
    r.go(&p, &part, 0, 100.0);
    assert_eq!(tick(&mut r, &mut p, 101.0), (0.25, 0.0));
    r.go(&p, &hit, 1, 101.0);
    assert_eq!(tick(&mut r, &mut p, 101.0), (0.25, 1.0));
    r.go(&p, &fall, 2, 101.0);
    assert_eq!(
        tick(&mut r, &mut p, 101.5),
        (0.375, 0.5),
        "both fades go on"
    );
    assert!(r.pause(102.0) && r.resume(202.0));
    assert_eq!(tick(&mut r, &mut p, 202.0), (0.5, 0.0));
    assert!(r.is_fading(), "the part is still coming in");
    assert_eq!(tick(&mut r, &mut p, 204.0), (1.0, 0.0));
    assert!(!r.is_fading());
    // The next part takes over from both.
    r.go(&p, &part, 0, 300.0);
    r.go(&p, &hit, 1, 301.0);
    r.go(
        &p,
        &set("next", None, 0.0, &[(layer.as_str(), 0.2)]),
        3,
        302.0,
    );
    tick(&mut r, &mut p, 302.0);
    assert!((p.surfaces[0].opacity - 0.2).abs() < 1e-9);
    assert!(!r.is_fading());
}

#[test]
fn a_delay_moves_the_follow_on_and_leaves_the_fade_alone() {
    let mut p = demo_project();
    p.cues = vec![timed("a", 4.0, Some(10.0)), timed("b", 0.0, None)];
    let mut r = CueRunner::default();
    r.go_next(&p, 100.0);
    r.delay(0.5);
    assert_eq!(r.follow_at(&p.cues), Some(110.5));
    assert_eq!(r.fade.as_ref().unwrap().start, 100.0);
    assert_eq!(
        r.fade.as_ref().unwrap().progress(102.0),
        0.5,
        "no jump in the picture"
    );
    r.delay(-0.25);
    assert_eq!(r.follow_at(&p.cues), Some(110.25));
    r.delay(f64::NAN);
    assert_eq!(r.follow_at(&p.cues), Some(110.25), "not a number: ignored");
}

#[test]
fn a_list_whose_every_cue_follows_on_loops() {
    let mut p = demo_project();
    p.cues = vec![timed("a", 0.0, Some(1.0)), timed("b", 0.0, Some(2.0))];
    assert_eq!(run_seconds(&p.cues), None, "no end");
    assert_eq!(start_times(&p.cues), vec![0.0, 1.0]);
    let mut r = CueRunner::default();
    let b = p.cues[1].clone();
    r.go(&p, &b, 1, 10.0);
    assert_eq!(r.follow_due(&p.cues, 11.0), None);
    assert_eq!(
        r.follow_due(&p.cues, 12.0),
        Some(0),
        "the first follows the last"
    );
    assert_eq!(r.run_left(&p.cues, 11.0), None);
    // A lone cue is never followed by itself.
    p.cues.truncate(1);
    let a = p.cues[0].clone();
    r.go(&p, &a, 0, 20.0);
    assert_eq!(r.follow_due(&p.cues, 99.0), None);
    assert_eq!(run_seconds(&p.cues), None);
    assert_eq!(run_seconds(&[]), None);
    assert!(start_times(&[]).is_empty());
    assert!(start_times(&[timed("x", 0.0, None)]).is_empty());
}

#[test]
fn odd_follow_times_are_tolerated_and_follow_times_round_trip() {
    let mut p = demo_project();
    p.cues = vec![
        timed("a", 0.0, Some(-5.0)),
        timed("b", 0.0, Some(f64::NAN)),
        timed("c", 0.0, None),
    ];
    let mut r = CueRunner::default();
    r.go_next(&p, 0.0);
    assert_eq!(
        r.follow_due(&p.cues, 0.0),
        Some(1),
        "a negative time is none"
    );
    let b = p.cues[1].clone();
    r.go(&p, &b, 1, 1.0);
    assert_eq!(
        r.follow_due(&p.cues, 1e9),
        None,
        "not a number: wait for GO"
    );
    assert_eq!(run_seconds(&p.cues), Some(0.0));
    p.cues = vec![timed("a", 1.5, Some(12.25)), timed("b", 0.0, None)];
    let text = p.to_toml().unwrap();
    assert!(text.contains("follow_seconds = 12.25"));
    assert_eq!(
        text.matches("follow_seconds").count(),
        1,
        "left out when unset"
    );
    let back = Project::from_toml(&text).unwrap();
    assert_eq!(back.cues, p.cues);
}

#[test]
fn missing_from_values_and_bad_addresses_are_tolerated() {
    let mut p = demo_project();
    let mut values = BTreeMap::new();
    values.insert("/surface/ghost/opacity".into(), ParamValue::Number(0.5));
    values.insert("not an address".into(), ParamValue::Number(0.5));
    values.insert("/show/master".into(), ParamValue::Number(0.25));
    let cue = Cue {
        role: None,
        wait_for_go: false,
        id: "c".into(),
        name: String::new(),
        fade_seconds: 1.0,
        follow_seconds: None,
        values,
    };
    let mut r = CueRunner::default();
    r.go(&p, &cue, 0, 0.0);
    let patches = r.tick(0.5);
    assert_eq!(patches.len(), 2, "the unparseable address is skipped");
    for patch in patches {
        let _ = p.apply_patch(&patch);
    }
    assert!((p.master - 0.625).abs() < 1e-9);
    assert_eq!(
        Fade {
            from: BTreeMap::new(),
            to: BTreeMap::new(),
            start: 0.0,
            duration: 0.0
        }
        .progress(0.0),
        1.0
    );
    let text = p.to_toml().unwrap();
    assert!(text.contains("[[cues]]") || p.cues.is_empty());
}

#[test]
fn cue_crossfades_controller_lamp_colours() {
    let mut p = project_with_cues();
    p.game.lightbar.rgb = [0, 0, 255];
    let a_vals = capture(&p);
    p.game.lightbar.rgb = [255, 100, 0];
    let b_vals = capture(&p);

    p.cues = vec![
        Cue {
            role: None,
            wait_for_go: false,
            id: "blue".into(),
            name: "Blue".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            values: a_vals,
        },
        Cue {
            role: None,
            wait_for_go: false,
            id: "amber".into(),
            name: "Amber".into(),
            fade_seconds: 2.0,
            follow_seconds: None,
            values: b_vals,
        },
    ];

    let mut r = CueRunner::default();
    r.go(&p, &p.cues[0], 0, 0.0);
    for patch in r.tick(0.0) {
        let _ = p.apply_patch(&patch);
    }
    assert_eq!(p.game.lightbar.rgb, [0, 0, 255]);

    r.go(&p, &p.cues[1], 1, 10.0);
    for patch in r.tick(11.0) {
        let _ = p.apply_patch(&patch);
    }
    assert!((126..=129).contains(&p.game.lightbar.rgb[0]));
    assert!((48..=52).contains(&p.game.lightbar.rgb[1]));
    assert!((126..=129).contains(&p.game.lightbar.rgb[2]));
}

#[test]
fn show_countdown_omits_defaults_and_round_trips() {
    let def = Project::default();
    assert!(def.countdown.is_empty());
    let toml_def = def.to_toml().unwrap();
    assert!(!toml_def.contains("countdown"));

    let mut custom = def;
    custom.countdown = ShowCountdown {
        enabled: true,
        seconds: 12.0,
        message: "Curtain up".into(),
    };
    let toml_custom = custom.to_toml().unwrap();
    assert!(toml_custom.contains("Curtain up"), "{toml_custom}");
    let parsed = Project::from_toml(&toml_custom).unwrap();
    assert_eq!(parsed.countdown, custom.countdown);
}

/// A room with two lamps: number 1 has a colour of its own, number 2 follows the room.
fn two_lamps() -> Project {
    let mut p = demo_project();
    for id in ["shelf", "door"] {
        p.game
            .set_pad_role(id, crate::haptics::ControllerRole::RoomLamp, None);
    }
    p.game.lamp_mut("shelf").rgb = Some([0, 0, 255]);
    p.game.lightbar.rgb = [255, 255, 255];
    p
}

/// The live look of `p` as a cue that takes `fade_seconds`.
fn look(p: &Project, fade_seconds: f64) -> Cue {
    Cue {
        role: None,
        wait_for_go: false,
        id: "look".into(),
        name: String::new(),
        fade_seconds,
        follow_seconds: None,
        values: capture(p),
    }
}

/// Applies what the runner moves at `now`, as the editor does: a patch for a thing that is gone
/// is passed over.
fn play(p: &mut Project, r: &mut CueRunner, now: f64) {
    for patch in r.tick(now) {
        let _ = p.apply_patch(&patch);
    }
}

#[test]
fn a_cue_fades_one_lamp_while_another_follows_the_room() {
    let mut p = two_lamps();
    let blue = look(&p, 0.0);
    assert_eq!(blue.lamps(), 2);
    p.game.lamp_mut("shelf").rgb = Some([255, 0, 0]);
    p.game.lamp_mut("shelf").brightness = 50;
    p.game.lightbar.rgb = [0, 0, 0];
    let red = look(&p, 2.0);

    let mut r = CueRunner::default();
    r.go(&p, &blue, 0, 0.0);
    play(&mut p, &mut r, 0.0);
    assert_eq!(p.game.lamps[0].rgb, Some([0, 0, 255]));
    assert_eq!(p.game.lamps[0].brightness, 100);

    r.go(&p, &red, 1, 10.0);
    play(&mut p, &mut r, 11.0);
    assert_eq!(p.game.lamps[0].rgb, Some([128, 0, 128]), "half way");
    assert_eq!(p.game.lamps[0].brightness, 75);
    assert_eq!(p.game.lamps[1].rgb, None, "it follows the room");
    assert!((126..=129).contains(&p.game.lightbar.rgb[0]));
    play(&mut p, &mut r, 12.0);
    assert_eq!(p.game.lamps[0].rgb, Some([255, 0, 0]));
    assert_eq!(p.game.lamps[0].brightness, 50);
    assert_eq!(p.game.lamps[1].rgb, None);
    assert!(!r.is_fading());
}

#[test]
fn a_lamp_fades_into_the_rooms_light_and_out_of_it() {
    let mut p = two_lamps();
    p.game.lamp_mut("shelf").rgb = Some([255, 0, 0]);
    let own = look(&p, 2.0);
    p.game.lamp_mut("shelf").rgb = None;
    p.game.lightbar.rgb = [0, 200, 0];
    p.game.lightbar.brightness = 50;
    let room = look(&p, 2.0);

    let mut r = CueRunner::default();
    r.go(&p, &own, 0, 0.0);
    play(&mut p, &mut r, 0.0);
    assert_eq!(
        p.game.lamps[0].rgb,
        Some([0, 100, 0]),
        "it starts in the light the room gave it"
    );
    play(&mut p, &mut r, 2.0);
    assert_eq!(p.game.lamps[0].rgb, Some([255, 0, 0]));

    r.go(&p, &room, 1, 10.0);
    play(&mut p, &mut r, 11.0);
    assert_eq!(p.game.lamps[0].rgb, Some([128, 50, 0]), "on its way there");
    play(&mut p, &mut r, 12.0);
    assert_eq!(p.game.lamps[0].rgb, None, "it follows the room again");
}

#[test]
fn a_cue_leaves_alone_a_lamp_added_after_it_and_where_every_lamp_stands() {
    let mut p = two_lamps();
    let cue = look(&p, 0.0);
    assert!(cue.values.keys().all(|a| !a.ends_with("/rumble")));
    p.game
        .set_pad_role("new", crate::haptics::ControllerRole::RoomLamp, None);
    p.game.lamp_mut("new").rgb = Some([1, 2, 3]);
    p.game.lamp_mut("new").brightness = 30;
    p.game.lamp_mut("shelf").rumble = false;
    p.game.lamp_mut("shelf").rgb = Some([9, 9, 9]);
    let mut want = p.game.lamps.clone();
    want[0].rgb = Some([0, 0, 255]);
    let mut r = CueRunner::default();
    r.go(&p, &cue, 0, 0.0);
    play(&mut p, &mut r, 0.0);
    assert_eq!(p.game.lamps, want);
}

/// A show saved before a cue kept anything of a lamp, word for word: one lamp blue at 40 %, one
/// that follows the room.
const OLD_LAMP_SHOW: &str = r#"
schema_version = 2
name = "Old lamps"

[[outputs]]
id = "o"
width = 1280
height = 720

[[sources]]
id = "white"
kind = "solid"
color = [1.0, 1.0, 1.0, 1.0]

[[surfaces]]
id = "wall"
output = "o"
source = "white"

[game.lightbar]
rgb = [0, 0, 255]
brightness = 100

[[game.controller_roles]]
id = "mac:020000000001"
role = "room_lamp"

[[game.controller_roles]]
id = "mac:020000000002"
role = "room_lamp"

[[game.lamps]]
id = "mac:020000000001"
rgb = [0, 0, 255]
brightness = 40

[[game.lamps]]
id = "mac:020000000002"

[[cues]]
id = "red"
name = "Red room"
fade_seconds = 2.0

[cues.values]
"/lightbar/b" = 0.0
"/lightbar/brightness" = 0.5
"/lightbar/g" = 0.0
"/lightbar/r" = 1.0
"/surface/wall/opacity" = 0.0
"/surface/wall/visible" = true

[[cues]]
id = "back"
name = "Back"
fade_seconds = 0.0

[cues.values]
"/lightbar/b" = 1.0
"/lightbar/r" = 0.0
"/surface/wall/opacity" = 1.0
"#;

/// What the runner sends at `now`, word for word, applied to `p` on the way.
fn sent(p: &mut Project, r: &mut CueRunner, now: f64) -> Vec<(String, ParamValue)> {
    let patches = r.tick(now);
    for patch in &patches {
        p.apply_patch(patch).unwrap();
    }
    patches
        .into_iter()
        .map(|patch| (patch.address.to_string(), patch.value))
        .collect()
}

#[test]
fn an_old_shows_cues_open_and_replay_exactly_as_before() {
    use ParamValue::{Bool, Number};
    let mut p = Project::from_toml(OLD_LAMP_SHOW).unwrap();
    let lamps = p.game.lamps.clone();
    assert_eq!(lamps.len(), 2);
    assert_eq!((p.cues[0].values.len(), p.cues[1].values.len()), (6, 3));
    assert_eq!((p.cues[0].lamps(), p.cues[1].lamps()), (0, 0));
    // Saved again, the cues are what they were: opening a show writes nothing into them.
    let text = p.to_toml().unwrap();
    assert!(!text.contains("/game/lamp/"), "{text}");
    assert_eq!(Project::from_toml(&text).unwrap().cues, p.cues);

    let step = |b: f64, level: f64, r: f64, opacity: f64| {
        vec![
            ("/lightbar/b".to_string(), Number(b)),
            ("/lightbar/brightness".to_string(), Number(level)),
            ("/lightbar/g".to_string(), Number(0.0)),
            ("/lightbar/r".to_string(), Number(r)),
            ("/surface/wall/opacity".to_string(), Number(opacity)),
            ("/surface/wall/visible".to_string(), Bool(true)),
        ]
    };
    let mut r = CueRunner::default();
    assert_eq!(r.go_next(&p, 10.0), Some(0));
    assert_eq!(sent(&mut p, &mut r, 10.0), step(1.0, 1.0, 0.0, 1.0));
    assert_eq!(sent(&mut p, &mut r, 11.0), step(0.5, 0.75, 0.5, 0.5));
    assert_eq!(sent(&mut p, &mut r, 12.0), step(0.0, 0.5, 1.0, 0.0));
    assert!(sent(&mut p, &mut r, 13.0).is_empty());
    assert_eq!(p.game.lamps, lamps, "its lamps are left alone");
    assert_eq!(r.go_next(&p, 20.0), Some(1));
    assert_eq!(
        sent(&mut p, &mut r, 20.0),
        [
            ("/lightbar/b".to_string(), Number(1.0)),
            ("/lightbar/r".to_string(), Number(0.0)),
            ("/surface/wall/opacity".to_string(), Number(1.0)),
        ]
    );
    assert_eq!(p.game.lamps, lamps);
}
