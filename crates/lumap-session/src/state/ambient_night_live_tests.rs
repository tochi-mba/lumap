//! The night in a room started with the computer, which is live: the night is the room's
//! while the ambient scene is on the wall, and does nothing while a show has the wall,
//! however the show is played.

use super::*;
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::{day_part, demo_project, Piece};

/// The show's own Master in these rooms: not 1, so a night that touched it would show.
const SHOW_MASTER: f64 = 0.8;

/// A show with an evening ambient piece on *Auto* (`ambient`; none at all without) and Evening wind-down set
/// to sleep after a minute of stillness, with `cues` cues stepped by hand, started the way the
/// computer starts it (live, the ambient scene asked for) with the session clock at 21:00.
fn evening_room(ambient: bool, cues: usize) -> (Editor, String) {
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    let output = p.surfaces[0].output.clone();
    let mut evening = Piece::new("evening", &surface, &source);
    evening.hours = Some(day_part("evening").unwrap().hours);
    if ambient {
        p.ambient.pieces = vec![evening];
    }
    p.ambient.enabled = ambient;
    p.ambient.fade_seconds = 1.0;
    p.master = SHOW_MASTER;
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(21.0 * 3600.0);
    e.edit_night_mode("Configure sleep", |cfg| {
        cfg.enabled = true;
        cfg.sleep_after_minutes = 1;
        cfg.orientation_sliver = false;
    });
    for n in 0..cues {
        e.store_cue(&format!("Look {}", n + 1), 0.0);
    }
    for cue in &mut e.project.cues {
        cue.follow_seconds = None;
    }
    assert_eq!(e.project.cues.len(), cues);
    e.start_up();
    assert!(e.show_mode, "a room started with the computer is live");
    // The scene comes up, and the night over it: frames, not one long one.
    for frame in 0..=20 {
        e.tick_show(0.5 * f64::from(frame));
    }
    assert_eq!(e.ambient.showing(), ambient, "a show, or the scene");
    (e, output)
}

/// [`evening_room`] sitting on its ambient scene, with somebody lying still in bed from 10 s.
/// With `cues` it has two cues, so a GO leaves the list part way through.
fn room_started_live(cues: bool) -> (Editor, String) {
    let (mut e, output) = evening_room(true, if cues { 2 } else { 0 });
    assert_eq!(e.ambient_standing().phase, Phase::On, "the scene is up");
    e.enter_follower_zone("bed", 10.0);
    e.tick_show(10.0);
    (e, output)
}

/// Nobody seen and nobody touching anything for well past the sleep time, from `from`.
fn nobody_about(e: &mut Editor, from: f64) {
    for dt in [10.0, 90.0, 150.0, 200.0] {
        e.tick_show(from + dt);
    }
}

/// The night takes nothing off the picture and puts nothing on it: no warmth, no cap, no dark.
fn left_alone(e: &Editor) -> bool {
    let shown = e
        .effective_project_for_night()
        .unwrap_or_else(|| e.project.clone());
    !shown.night_mode.enabled
        && shown.master == e.project.master
        && shown.blackout == e.project.blackout
}

/// The night has left the show alone: not asleep, nothing laid over it, Master as `master`,
/// no warmth and no Blackout on the wall.
fn untouched(e: &mut Editor, output: &str, master: f64) {
    assert!(!e.night_status().asleep, "never slept on a show");
    assert!(left_alone(e), "no warmth, no cap, no dark");
    let scene = crate::helpers::scene_for_companion(e, output, false).unwrap();
    let gain = e.project.output(output).unwrap().color.gain;
    assert_eq!(scene.post.color.gain, gain, "no warmth on the wall");
    assert!(!scene.post.blackout, "no Blackout from the night");
    assert!(
        (scene.post.master - master).abs() < 1e-3,
        "Master as the show set it: {}",
        scene.post.master
    );
}

/// How bright the ambient scene's pieces are drawn on their own, 0 to 1 (red: amber keeps it).
fn pieces_light(scene: &lumap_render::Scene) -> f64 {
    let mut pieces = scene
        .draws
        .iter()
        .filter(|d| d.id.starts_with("ambient-piece-"));
    let first = pieces.next().unwrap().tint[0];
    assert!(pieces.all(|d| d.tint[0] == first));
    first
}

/// The night the crossing scene keeps, as light and warmth: all its light when it has none.
fn crossing(e: &Editor) -> (f64, f32) {
    e.crossing_scene_night().unwrap_or((1.0, 0.0))
}

/// The room of [`room_started_live`] asleep with the Path Light glowing (someone got up).
fn asleep_with_the_path_light_on(cues: bool) -> (Editor, String) {
    let (mut e, output) = room_started_live(cues);
    e.tick_show(90.0);
    assert!(e.night_status().asleep);
    assert!(e.trigger_standup_path_light_if_asleep(90.0));
    e.sources.set_time(100.0);
    assert!(e.path_light_level(100.0) > 0.09);
    (e, output)
}

#[test]
fn a_room_started_live_falls_asleep_in_the_evening_and_shows_the_path_light() {
    let (mut e, output) = room_started_live(false);
    e.tick_show(90.0);
    assert!(
        e.night_status().asleep,
        "a minute of stillness in the evening"
    );
    let asleep = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(
        asleep.post.blackout || asleep.post.master == 0.0,
        "asleep, the live wall is dark: master {}",
        asleep.post.master
    );

    // Someone gets up: the glow comes up over the live ambient scene, not black.
    assert!(e.trigger_standup_path_light_if_asleep(90.0));
    e.sources.set_time(100.0);
    assert!(e.path_light_level(100.0) > 0.09);
    let glow = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(!glow.post.blackout);
    assert!(
        glow.post.master > 0.09,
        "the Path Light shows on the live wall: master {}",
        glow.post.master
    );
}

#[test]
fn the_path_light_never_lights_a_wall_the_operator_blacked_out() {
    let (mut e, output) = asleep_with_the_path_light_on(false);
    assert!(e.toggle_blackout(100.0));
    assert!(e.project.blackout);
    let scene = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(scene.post.blackout, "the operator's Blackout stays black");
    // Without an ambient look the same rule holds.
    let mut bare = e.project.clone();
    bare.ambient.enabled = false;
    assert!(e.lay_night_over(&mut bare));
    assert!(bare.blackout);
}

#[test]
fn with_a_cue_list_running_the_room_neither_sleeps_nor_glows() {
    let (mut e, output) = room_started_live(true);
    assert!(e.cue_go(0, 10.0));
    for now in [10.5, 50.0, 90.0, 100.0] {
        e.tick_show(now);
    }
    assert!(!e.wall_can_be_borrowed(), "the cue list has the wall");
    assert!(
        !e.night_status().asleep,
        "a show on the wall is a room awake"
    );
    e.sources.set_time(100.0);
    assert!(
        !e.trigger_standup_path_light_if_asleep(100.0),
        "no Path Light over a show"
    );
    untouched(&mut e, &output, SHOW_MASTER);
}

#[test]
fn a_show_started_while_the_room_sleeps_has_master_as_it_set_it() {
    let (mut e, output) = asleep_with_the_path_light_on(true);
    let dark = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(
        (dark.post.master - SHOW_MASTER).abs() > 0.05,
        "the room is asleep under its glow before the show"
    );

    // GO: the night lets go at once, before another frame is ticked.
    assert!(e.cue_go(0, 100.0));
    assert!(left_alone(&e));
    let show = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(
        !show.post.blackout,
        "nothing of the sleep's Blackout is left"
    );
    // The scene is still all there is on the wall, and it is drawn at a Master of 1, not the
    // show's (`with_ambient_look`): it is dark by its own night, not by Master.
    assert!((show.post.master - 1.0).abs() < 1e-9);
    assert!(pieces_light(&show) < 1e-6, "the sleeping scene stays dark");
    assert!(
        (e.project.master - SHOW_MASTER).abs() < 1e-9,
        "nothing left dimmed in the show itself"
    );

    // The person who got up is watching the show: their Path Light fades out as when it is
    // cancelled (unseen under the show), and the room is awake.
    e.tick_show(100.5);
    let left = e.path_light_remaining_secs(100.5);
    assert!(left > 0.0 && left <= 8.0 + 1e-6, "fading out: {left}");
    // The scene has gone, and Master is the show's own.
    for now in [101.0, 102.0, 103.0] {
        e.tick_show(now);
    }
    untouched(&mut e, &output, SHOW_MASTER);
}

#[test]
fn after_a_show_the_scene_comes_in_at_the_nights_level_and_stays_there() {
    let (mut e, _output) = room_started_live(true);
    assert!(e.cue_go(0, 10.0));
    for now in [20.0, 30.0, 30.5] {
        e.tick_show(now);
    }
    assert!(left_alone(&e));
    e.project.ambient.fade_seconds = 2.0;

    e.cue_stop();
    assert!(
        e.wall_can_be_borrowed(),
        "a stopped list gives the room back"
    );
    let night = e.night_status();
    let (cap, warmth) = (f64::from(night.max_luminance), night.warmth);
    assert!(cap < 0.9 && warmth > 0.1, "{cap} {warmth}");
    let mut coming = 0;
    for step in 1..=600 {
        e.tick_show(30.5 + 0.1 * f64::from(step));
        match e.ambient_standing().phase {
            Phase::FadingIn => {
                coming += 1;
                assert!(left_alone(&e), "the show under it is never dimmed");
                let (light, warm) = crossing(&e);
                assert!((light - cap).abs() < 1e-3, "frame {coming}: {light}");
                assert!((warm - warmth).abs() < 1e-3, "frame {coming}: {warm}");
            }
            Phase::On => break,
            _ => assert!(left_alone(&e)),
        }
    }
    assert!(coming > 10, "it faded in: {coming}");
    assert_eq!(e.ambient_standing().phase, Phase::On);
    // All there on its first frame: neither a jump nor a second fade.
    let p = e.effective_project_for_night().unwrap();
    assert!((f64::from(p.night_mode.max_luminance) - cap).abs() < 1e-3);
    assert!((p.night_mode.warmth - warmth).abs() < 1e-3);
}

/// While editing: the show with two cues that fade, at night, the wind-down on.
#[test]
fn a_list_rehearsed_at_night_is_not_dimmed_and_the_night_fades_back_after_it() {
    let (live, _output) = evening_room(false, 2);
    let mut e = Editor::new(live.project.clone(), None);
    e.fixed_clock_secs = Some(21.0 * 3600.0);
    e.project.cues[1].fade_seconds = 2.0;
    e.tick_show(0.0);
    assert!(!e.show_mode && !left_alone(&e), "the night is on the wall");
    let full = e.night_status().max_luminance;

    assert!(e.cue_go(1, 0.0));
    e.tick_show(1.0);
    assert!(left_alone(&e), "the list plays as it was made");
    assert_eq!(e.night_status().phase, NightPhase::WaitingForShow);
    let mut caps = Vec::new();
    for step in 0..=24 {
        e.tick_show(2.5 + 0.5 * f64::from(step));
        if let Some(p) = e.effective_project_for_night() {
            if p.night_mode.enabled {
                caps.push(p.night_mode.max_luminance);
            }
        }
    }
    assert!(caps[0] > full + 0.2, "the first step is small: {caps:?}");
    assert!(
        caps.windows(2).all(|w| w[1] <= w[0] + 1e-6),
        "the night only comes on: {caps:?}"
    );
    assert!((caps[caps.len() - 1] - full).abs() < 1e-4, "{caps:?}");
}

/// While editing, with the scene on in the evening: a cue tried on it, and the end of that
/// rehearsal, never show the scene brighter than the evening has it.
#[test]
fn a_rehearsal_over_the_evening_scene_ends_without_a_flash() {
    use crate::state::ambient_studio::RoomMode;
    for cue_fade in [0.4, 3.0] {
        let (live, output) = evening_room(true, 2);
        let mut e = Editor::new(live.project.clone(), None);
        e.fixed_clock_secs = Some(21.0 * 3600.0);
        e.project.cues[0].fade_seconds = cue_fade;
        assert!(e.set_room_mode(RoomMode::OnNow));
        for frame in 0..=40 {
            e.tick_show(0.25 * f64::from(frame));
        }
        assert!(!e.show_mode);
        assert_eq!(e.ambient_standing().phase, Phase::On, "the scene is up");
        let cap = f64::from(e.night_status().max_luminance);
        assert!(cap < 0.9, "the evening dims it: {cap}");

        assert!(e.cue_go(0, 10.0));
        let mut rehearsed = false;
        for frame in 0..=100 {
            e.tick_show(10.0 + 0.05 * f64::from(frame));
            rehearsed |= e.night_status().phase == NightPhase::WaitingForShow;
            if e.ambient.showing() {
                let (own, _) = crossing(&e);
                let scene = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
                let light = own * scene.post.master;
                assert!(light <= cap + 2e-3, "frame {frame}: {light}, not {cap}");
            }
        }
        assert!(rehearsed, "the cue was a rehearsal");
    }
}

/// [`evening_room`] with the scene on, `cues` cues, and a GO of every one in turn: the list is
/// held on its last cue, and the scene not back for an hour.
fn held_on_the_last_cue(cues: usize) -> (Editor, String) {
    let (mut e, output) = evening_room(true, cues);
    e.project.ambient.after_seconds = 3600.0;
    for i in 0..cues {
        assert!(e.cue_go(i, 10.5));
    }
    e.tick_show(11.0);
    assert!(e.wall_can_be_borrowed(), "the last cue gave the room back");
    assert_ne!(e.ambient_standing().phase, Phase::On, "the scene is not up");
    (e, output)
}

#[test]
fn a_list_held_on_its_last_cue_is_never_dimmed_or_slept_on() {
    let (mut e, output) = held_on_the_last_cue(2);
    nobody_about(&mut e, 11.0);
    untouched(&mut e, &output, SHOW_MASTER);
}

#[test]
fn a_one_cue_show_is_never_dimmed_or_slept_on() {
    let (mut e, output) = held_on_the_last_cue(1);
    nobody_about(&mut e, 11.0);
    untouched(&mut e, &output, SHOW_MASTER);
}

#[test]
fn a_show_with_no_cues_and_the_ambient_scene_off_is_never_dimmed_or_slept_on() {
    let (mut e, output) = evening_room(false, 0);
    nobody_about(&mut e, 10.0);
    untouched(&mut e, &output, SHOW_MASTER);
}

#[test]
fn a_look_set_live_by_hand_is_never_dimmed_or_slept_on() {
    let (mut e, output) = evening_room(false, 0);
    let master = ParamPatch {
        address: ParamAddress::parse("/show/master").unwrap(),
        value: ParamValue::Number(0.7),
    };
    assert!(e.handle_control(&master, 10.5));
    nobody_about(&mut e, 10.5);
    untouched(&mut e, &output, 0.7);
}

#[test]
fn a_look_recalled_live_with_no_ambient_scene_is_never_dimmed_or_slept_on() {
    let (mut e, output) = evening_room(false, 0);
    e.exit_show_mode();
    let look = e.save_room_as_atmosphere("Late set");
    e.enter_show_mode();
    e.recall_custom_atmosphere(&look.id, 10.5).unwrap();
    nobody_about(&mut e, 10.5);
    assert_ne!(e.ambient_standing().phase, Phase::On, "no scene is up");
    untouched(&mut e, &output, SHOW_MASTER);
}

/// Sends `address` with `value` to `e` as another program or a fader does, over the network,
/// and waits until it was run.
fn over_osc(e: &mut Editor, address: &str, value: f32) {
    if e.osc.is_none() {
        e.osc = Some(lumap_control::OscServer::bind("127.0.0.1:0").unwrap());
    }
    let to = e.osc.as_ref().unwrap().local_addr();
    let from = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let packet = crate::state::tests::rosc_packet(address, value);
    from.send_to(&packet, to).unwrap();
    for _ in 0..100 {
        if e.poll_osc() > 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("{address} was never run");
}

#[test]
fn messages_from_programs_never_wake_a_sleeping_room_and_a_control_does() {
    let (mut e, _output) = room_started_live(false);
    e.tick_show(90.0);
    assert!(e.night_status().asleep);
    let sent = [
        "/game/hello",
        "/notify/doorbell",
        "/ambient/path_light",
        "/show/master",
    ];
    for (address, at) in sent.into_iter().zip([91.0, 92.0, 93.0, 94.0]) {
        e.sources.set_time(at);
        over_osc(&mut e, address, 0.7);
        e.tick_show(at);
        assert!(e.night_status().asleep, "{address} over OSC woke the room");
    }
    assert!(e.path_light_remaining_secs(94.0) > 50.0, "the glow is on");

    // MIDI is also not a person (D12).
    let midi_cmd = lumap_core::command::Command::SetParam {
        address: "/show/master".into(),
        value: ParamValue::Number(0.6),
    };
    let _ = e.dispatch(CommandEnvelope::new(Actor::Midi, midi_cmd), 94.5);
    e.tick_show(94.5);
    assert!(e.night_status().asleep, "MIDI must not wake the room");

    let person_cmd = lumap_core::command::Command::SetParam {
        address: "/show/master".into(),
        value: ParamValue::Number(0.75),
    };
    let _ = e.dispatch(CommandEnvelope::new(Actor::Person, person_cmd), 95.0);
    e.tick_show(95.0);
    assert!(!e.night_status().asleep, "a person on the fader wakes it");
}

#[test]
fn a_person_working_the_room_is_never_slept_on() {
    let (mut e, _output) = room_started_live(false);
    // A person adjusting the room every 30 s, nobody seen by the camera.
    for (at, value) in [(40.0, 0.7), (70.0, 0.8), (100.0, 0.7), (130.0, 0.8)] {
        e.tick_show(at - 10.0);
        let cmd = lumap_core::command::Command::SetParam {
            address: "/show/master".into(),
            value: ParamValue::Number(value),
        };
        let _ = e.dispatch(CommandEnvelope::new(Actor::Person, cmd), at);
        e.tick_show(at);
        assert!(!e.night_status().asleep, "slept on at {at}");
    }
    assert!(
        !left_alone(&e),
        "the scene has the wall: the wind-down is on"
    );
}

#[test]
fn the_scene_shown_with_on_now_and_auto_off_sleeps_and_glows() {
    use crate::state::ambient_studio::RoomMode;
    let (mut e, output) = evening_room(true, 0);
    assert!(e.set_room_mode(RoomMode::Off));
    assert!(!e.project.ambient.enabled, "Auto is off");
    for frame in 0..=10 {
        e.tick_show(11.0 + 0.5 * f64::from(frame));
    }
    assert!(left_alone(&e), "with the scene off the show has the wall");
    assert!(e.set_room_mode(RoomMode::OnNow));
    for frame in 0..=20 {
        e.tick_show(17.0 + 0.5 * f64::from(frame));
    }
    assert!(!e.project.ambient.enabled);
    assert!(!left_alone(&e), "the wind-down is over the scene");
    e.tick_show(110.0);
    assert!(e.night_status().asleep);
    assert!(e.trigger_standup_path_light_if_asleep(110.0));
    e.sources.set_time(120.0);
    let glow = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(!glow.post.blackout);
    assert!(glow.post.master > 0.09, "it glows: {}", glow.post.master);
}

#[test]
fn a_room_started_at_night_never_comes_up_brighter_than_the_night_allows() {
    let (live, output) = evening_room(true, 0);
    let mut p = live.project.clone();
    p.ambient.fade_seconds = 3.0;
    // The ambient scene is drawn at a Master of 1, not the show's (`with_ambient_look`), so the
    // wind-down's cap is all that dims it.
    let cap = f64::from(p.night_mode.max_luminance);
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(21.0 * 3600.0);
    e.start_up();
    for frame in 0..=60 {
        e.tick_show(0.1 * f64::from(frame));
        let scene = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
        assert!(
            scene.post.master <= cap + 1e-3,
            "frame {frame} flashed: {}",
            scene.post.master
        );
    }
    assert_eq!(e.ambient_standing().phase, Phase::On);
}

#[test]
fn a_go_never_flashes_the_dimmed_scene_up_or_white_as_it_leaves() {
    for linear in [false, true] {
        let (mut e, output) = room_started_live(true);
        for o in &mut e.project.outputs {
            o.color.linear_light = linear;
        }
        e.tick_show(20.0);
        let night = e.night_status();
        assert_eq!(crossing(&e), (1.0, 0.0), "the night has the whole wall");
        let picture = |e: &mut Editor| {
            let scene = crate::helpers::scene_for_companion(e, &output, false).unwrap();
            lumap_render::software::render_at(&scene, 64, 36)
        };
        let before = picture(&mut e);
        assert!(before.pixels().any(|p| p.0[0] > 20), "something is lit");

        assert!(e.cue_go(0, 20.0));
        let after = picture(&mut e);
        for (a, b) in before.pixels().zip(after.pixels()) {
            for (x, y) in a.0.iter().zip(b.0) {
                assert!(x.abs_diff(y) <= 1, "linear {linear}: {a:?} became {b:?}");
            }
        }
        e.tick_show(20.1);
        assert_eq!(e.ambient_standing().phase, Phase::FadingOut);
        let (light, warmth) = crossing(&e);
        assert!((light - f64::from(night.max_luminance)).abs() < 1e-3);
        assert!((warmth - night.warmth).abs() < 1e-3, "all its way out");
        let scene = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
        assert!(
            scene
                .draws
                .iter()
                .filter(|d| !d.id.starts_with("ambient-piece-"))
                .all(|d| d.tint == [1.0; 3]),
            "the show that comes in is not dimmed"
        );
        for now in [21.5, 22.0, 23.0] {
            e.tick_show(now);
        }
        assert_eq!(crossing(&e), (1.0, 0.0), "it is gone");
    }
}

#[test]
fn on_now_while_a_sleeping_scene_leaves_brings_it_up_without_a_jump() {
    use crate::state::ambient_studio::RoomMode;
    let (mut e, _output) = room_started_live(true);
    e.tick_show(90.0);
    e.tick_show(100.0);
    assert!(e.night_status().asleep);
    let cap = f64::from(e.night_status().max_luminance);
    assert!(e.cue_go(0, 100.0));
    for frame in 1..=5 {
        e.tick_show(100.0 + 0.1 * f64::from(frame));
        assert!(crossing(&e).0 < 1e-6, "dark all its way out");
    }
    assert_eq!(e.ambient_standing().phase, Phase::FadingOut);
    assert!(e.set_room_mode(RoomMode::OnNow));
    let mut last = 0.0;
    for frame in 6..=20 {
        e.tick_show(100.0 + 0.1 * f64::from(frame));
        let (light, _) = crossing(&e);
        assert!(
            light >= last - 1e-9 && light <= last + 0.15,
            "frame {frame}: {last} to {light}"
        );
        assert!(light <= cap + 1e-3, "never above the evening's level");
        last = light;
    }
    assert_eq!(e.ambient_standing().phase, Phase::On);
    assert!((last - cap).abs() < 1e-3, "there when it is up: {last}");
}

/// [`room_started_live`] asleep at 90 s.
fn asleep() -> Editor {
    let (mut e, _output) = room_started_live(false);
    e.tick_show(90.0);
    assert!(e.night_status().asleep);
    e
}

#[test]
fn a_web_notification_never_wakes_a_room_the_camera_watches() {
    let mut e = asleep();
    e.project.ambient.presence.enabled = true;
    let nobody = crate::state::ambient_presence::PresenceReading::default();
    let path_light = ParamPatch {
        address: ParamAddress::parse("/ambient/path_light").unwrap(),
        value: ParamValue::Bool(true),
    };
    let sent = [
        RemoteCommand::Notify {
            topic: "doorbell".into(),
            title: "Front door".into(),
            body: String::new(),
            color: None,
            written: false,
        },
        RemoteCommand::Param(path_light),
    ];
    for (command, at) in sent.into_iter().zip([91.0, 92.0]) {
        let said = format!("{command:?}");
        assert!(e.run_remote_command(command, at).is_ok(), "{said}");
        e.feed_presence(at, Some(nobody));
        e.tick_show(at);
        assert!(!e.presence.seeing_someone, "{said} is nobody");
        assert!(e.night_status().asleep, "{said} woke the room");
    }
    assert!(e
        .run_remote_command(RemoteCommand::SetFocus(true), 93.0)
        .is_ok());
    e.feed_presence(93.0, Some(nobody));
    assert!(e.presence.seeing_someone, "a hand on the phone is somebody");
}

#[test]
fn what_a_person_does_on_the_phone_wakes_the_room_and_the_path_light_does_not() {
    let by_hand = [
        RemoteCommand::Dock(DockAction::MuteRoom(true)),
        RemoteCommand::Dock(DockAction::WindDown(true)),
        RemoteCommand::SetFocus(true),
        RemoteCommand::AmbientStylePack(None),
    ];
    for command in by_hand {
        let mut e = asleep();
        let said = format!("{command:?}");
        let _ = e.run_remote_command(command, 91.0);
        e.tick_show(91.0);
        assert!(!e.night_status().asleep, "{said} is somebody");
    }

    let mut e = asleep();
    let glow = RemoteCommand::Dock(DockAction::PathLight {
        duration_secs: 60.0,
        surfaces: Vec::new(),
    });
    assert_eq!(e.run_remote_command(glow, 91.0), Ok(true));
    let measured = RemoteCommand::RoomLightLux(3.0);
    assert_eq!(e.run_remote_command(measured, 91.0), Ok(true));
    let dimmed_in_bed = RemoteCommand::Dock(DockAction::Dimmer(0.1));
    assert!(e.run_remote_command(dimmed_in_bed, 91.0).is_ok());
    e.tick_show(91.0);
    assert!(e.night_status().asleep, "the room sleeps on under its glow");
}

#[test]
fn blackout_off_on_the_dock_brings_a_sleeping_rooms_light_back() {
    let (mut e, output) = room_started_live(false);
    e.tick_show(90.0);
    e.project.blackout = true;
    assert!(e.night_status().asleep);
    let off = RemoteCommand::Dock(DockAction::Blackout(false));
    assert_eq!(e.run_remote_command(off, 91.0), Ok(true));
    for now in [91.0, 92.0, 93.0, 94.0] {
        e.tick_show(now);
    }
    let scene = crate::helpers::scene_for_companion(&mut e, &output, false).unwrap();
    assert!(!scene.post.blackout);
    let cap = f64::from(e.night_status().max_luminance);
    assert!((scene.post.master - cap).abs() < 1e-3, "lit again");
}

#[test]
fn osc_and_midi_faders_never_wake_a_dimmed_or_sleeping_room() {
    let (mut e, _output) = room_started_live(false);
    e.project.ambient.presence = lumap_core::presence::PresenceConfig {
        enabled: true,
        rest_after_secs: 10.0,
        dark_after_secs: 30.0,
        fade_secs: 4.0,
        wake_secs: 0.4,
        ..lumap_core::presence::PresenceConfig::default()
    };
    let nobody = crate::state::ambient_presence::PresenceReading::default();
    e.feed_presence(0.0, Some(nobody));
    e.feed_presence(15.0, Some(nobody));
    assert_eq!(
        e.presence_state(),
        lumap_core::presence::PresenceState::Resting
    );

    for step in 0..=9 {
        let at = 16.0 + 10.0 * f64::from(step);
        over_osc(&mut e, "/show/master", 0.7);
        e.feed_presence(at, Some(nobody));
        e.tick_show(at);
    }
    assert!(
        e.night_status().asleep,
        "OSC repeated fader leaves room asleep"
    );
    assert_eq!(
        e.presence_state(),
        lumap_core::presence::PresenceState::Dark,
        "OSC repeated fader leaves room dimmed/dark"
    );

    // Moving the fader over OSC or MIDI still must not wake either state (D12).
    over_osc(&mut e, "/show/master", 0.55);
    let midi_cmd = lumap_core::command::Command::SetParam {
        address: "/show/master".into(),
        value: ParamValue::Number(0.45),
    };
    let _ = e.dispatch(CommandEnvelope::new(Actor::Midi, midi_cmd), 120.0);
    e.feed_presence(120.0, Some(nobody));
    e.tick_show(120.0);
    assert!(e.night_status().asleep, "OSC/MIDI move must not wake sleep");
    assert_eq!(
        e.presence_state(),
        lumap_core::presence::PresenceState::Dark,
        "OSC/MIDI move must not wake absence-dimmed room"
    );
    assert!(!e.presence.at_controls);
}

#[test]
fn window_touch_eases_absence_dimmed_room_to_hours_level_and_night_level() {
    use lumap_core::presence::{PresenceConfig, PresenceState};
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    p.ambient.pieces = vec![Piece::new("all-day", &surface, &source)];
    p.ambient.enabled = true;
    p.ambient.level = 0.6;
    p.ambient.fade_seconds = 1.0;
    p.ambient.presence = PresenceConfig {
        enabled: true,
        rest_after_secs: 10.0,
        dark_after_secs: 25.0,
        rest_level: 0.2,
        fade_secs: 4.0,
        greet_secs: 2.0,
        wake_secs: 0.4,
        ..PresenceConfig::default()
    };
    let mut e = Editor::new(p, None);
    e.fixed_clock_secs = Some(12.0 * 3600.0);
    let nobody = crate::state::ambient_presence::PresenceReading::default();
    e.feed_presence(0.0, Some(nobody));
    e.feed_presence(15.0, Some(nobody));
    assert_eq!(e.presence_state(), PresenceState::Resting);
    assert!((e.presence_look().level_scale - 0.2).abs() < 1e-6);

    // One window touch wakes immediately past wake_secs debounce, easing level_scale upward
    // instead of jumping to full.
    e.window_touched();
    e.feed_presence(15.5, Some(nobody));
    assert!(e.presence.at_controls);
    assert_eq!(e.presence_state(), PresenceState::Greeting);
    let step1 = e.presence_look().level_scale;
    assert!(step1 > 0.2 && step1 < 0.5, "eased step, not jump: {step1}");
    assert!(
        e.project.ambient.level * step1 < 0.6,
        "never above the hour's level"
    );

    // Advance over the rest of the fade; settles at the hour's level (0.6), not full (1.0).
    for step in 1..=10 {
        e.feed_presence(15.5 + 0.5 * f64::from(step), Some(nobody));
    }
    assert!(e.presence.at_controls, "still lit from window touch");
    assert_eq!(e.presence_state(), PresenceState::Active);
    let day_target = e.project.ambient.level * e.presence_look().level_scale;
    assert!(
        (day_target - 0.6).abs() < 1e-6,
        "settled at hour level 0.6, got {day_target}"
    );

    // At night (21:00) with Evening wind-down on, waking eases up to the night level, not full.
    let (mut ne, _out) = room_started_live(false);
    ne.project.ambient.presence = PresenceConfig {
        enabled: true,
        rest_after_secs: 10.0,
        dark_after_secs: 25.0,
        rest_level: 0.2,
        fade_secs: 4.0,
        greet_secs: 2.0,
        wake_secs: 0.4,
        ..PresenceConfig::default()
    };
    let cap = f64::from(ne.night_status().max_luminance);
    assert!(cap < 0.9, "night dims the room: {cap}");
    ne.feed_presence(10.0, Some(nobody));
    ne.feed_presence(20.0, Some(nobody));
    assert_eq!(ne.presence_state(), PresenceState::Resting);
    ne.window_touched();
    ne.feed_presence(20.5, Some(nobody));
    assert!(ne.presence.at_controls);
    let early = ne.presence_look().level_scale;
    assert!(early > 0.2 && early < 0.5, "night wake eased: {early}");
    for step in 1..=10 {
        ne.feed_presence(20.5 + 0.5 * f64::from(step), Some(nobody));
    }
    let night_eff = ne.effective_project_for_night().unwrap();
    assert!(
        f64::from(night_eff.night_mode.max_luminance) <= cap + 1e-3,
        "night wake capped at night level {cap}, got {}",
        night_eff.night_mode.max_luminance
    );
}

#[test]
fn a_live_spout_game_is_left_alone_by_a_wind_down_switched_on_by_hand() {
    let (mut e, output) = evening_room(false, 0);
    e.project.game.enabled = true;
    let frame = lumap_sources::Frame::solid(4, 4, [0, 255, 0, 255]);
    e.sources.insert(
        lumap_core::game::GAME_SOURCE_ID.to_string(),
        Box::new(lumap_sources::StaticSource(std::sync::Arc::new(frame))),
    );
    e.sources.poll();
    assert_eq!(e.stage_state().owner, WallOwner::SpoutGame);
    assert!(e.project.night_mode.enabled);
    untouched(&mut e, &output, SHOW_MASTER);
}

#[test]
fn during_a_show_the_wind_down_says_it_waits_for_the_end_everywhere() {
    let (mut e, _output) = room_started_live(true);
    assert_eq!(e.night_status().phase, NightPhase::Manual);
    let dock = e.dock_snapshot(10.0);
    assert!(!dock.wind_down_waiting && !dock.live_show);
    assert!(e.cue_go(0, 10.5));
    e.tick_show(11.0);
    let words = "Wind-down: On, waiting for the show to end";
    assert_eq!(e.night_status().phase.label(), words);
    let phone = e.remote_ambient().unwrap();
    assert!(phone.night_active, "still on");
    assert_eq!(phone.night_phase.as_deref(), Some(words));
    let dock = e.dock_snapshot(11.0);
    assert!(dock.wind_down && dock.wind_down_waiting && dock.live_show);
}

#[test]
fn a_game_left_on_with_nobody_playing_lets_the_room_sleep() {
    let mut e = Editor::new(demo_project(), None);
    e.edit_night_mode("Configure sleep", |cfg| {
        cfg.enabled = true;
        cfg.sleep_after_minutes = 1;
        cfg.orientation_sliver = false;
    });
    e.start_builtin_game();
    assert!(e.builtin_game_active());
    e.enter_follower_zone("bed", 0.0);
    let _ = e.tick_night_mode(0.0, Some(21.0));
    assert!(
        e.tick_night_mode(80.0, Some(21.0)).asleep,
        "nobody plays: the room sleeps"
    );

    // Somebody picks up the pad: the game is played, and the room wakes.
    e.game.last_manual_input = Some(std::time::Instant::now());
    assert!(!e.tick_night_mode(81.0, Some(21.0)).asleep);
}
