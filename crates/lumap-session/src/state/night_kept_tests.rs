//! The night that outlives a restart, in a room started the way the computer starts it, on a
//! clock held by the test: a restart at 3 am, somebody turning over in bed, the morning.

use super::super::live_tests::over_osc;
use super::FILE_NAME;
use crate::state::ambient_presence::PresenceReading;
use crate::state::Editor;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::geom::Vec2;
use lumap_core::last_light::{ClockTime, LastLightConfig};
use lumap_core::memory_pins::SpatialMemoryPin;
use lumap_core::midimap::{MidiEvent, MidiKey, MidiMode};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{demo_project, Piece, Project, Zone, ZoneKind};
use lumap_core::rules::{Notification, Rule, RuleAction, RuleEvent, RuleTrigger};
use lumap_sources::live_input::camera::FakeCamera;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const HOUR: f64 = 3600.0;

/// A room's show file and this computer's settings folder, which a restart keeps.
struct Room {
    _dir: tempfile::TempDir,
    show: PathBuf,
    settings: PathBuf,
    output: String,
}

/// A saved show with an ambient piece that is up all day and all night, Evening wind-down from
/// 21:00 to 7:00 and sleep after a minute of stillness, and a countdown that was due at 20:00.
fn room() -> Room {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("room.lumap.toml");
    let settings = dir.path().join("settings");
    let mut p = demo_project();
    let (surface, source) = (p.surfaces[0].id.clone(), p.sources[0].id.clone());
    let output = p.surfaces[0].output.clone();
    p.ambient.pieces = vec![Piece::new("glow", &surface, &source)];
    p.ambient.enabled = true;
    p.ambient.fade_seconds = 1.0;
    p.night_mode.schedule_enabled = true;
    p.night_mode.sleep_after_minutes = 1;
    p.memory_pins.pins.push(SpatialMemoryPin {
        id: "tea".into(),
        surface_id: surface,
        timer_due_unix: Some(due()),
        ..SpatialMemoryPin::default()
    });
    p.save(&show).unwrap();
    Room {
        _dir: dir,
        show,
        settings,
        output,
    }
}

/// Midnight of the day a held clock reads its time on.
fn midnight() -> f64 {
    (lumap_sources::timepiece::FIXED_DATE_UNIX.div_euclid(86_400) * 86_400) as f64
}

/// 20:00 on the evening the tests start in.
fn due() -> u64 {
    (midnight() + 20.0 * HOUR) as u64
}

impl Room {
    /// lumap starts by itself with the clock at `hour` (over 24 is the next day) and runs its
    /// first ten seconds.
    fn start(&self, hour: f64) -> Editor {
        let nobody = Arc::new(FakeCamera::stepped(
            Vec::new(),
            Arc::new(|_| lumap_sources::Frame::solid(4, 4, [255; 4])),
        ));
        let mut e = Editor::open_in(&self.show, nobody, Some(self.settings.clone())).unwrap();
        e.fixed_clock_secs = Some(hour * HOUR);
        e.start_up();
        assert!(e.show_mode, "a room started with the computer is live");
        run(&mut e, 0.0, 10.0);
        e
    }

    /// The room of [`Self::start`] at 23:00 after nobody moved for three minutes: asleep.
    fn asleep_at_eleven(&self) -> Editor {
        let mut e = self.start(23.0);
        assert!(!e.night_status().asleep, "awake at first");
        assert!(light(&mut e, &self.output) > 0.2, "and the scene is up");
        run(&mut e, 10.0, 200.0);
        assert!(
            e.night_status().asleep,
            "a minute of stillness in the night"
        );
        assert_eq!(
            light(&mut e, &self.output),
            0.0,
            "asleep, the wall is black"
        );
        e
    }
}

/// Runs the room from `from` to `to` seconds on the app's clock, two frames a second.
fn run(e: &mut Editor, from: f64, to: f64) {
    let mut t = from;
    while t <= to {
        e.sources.set_time(t);
        e.tick_show(t);
        t += 0.5;
    }
}

/// How much light the wall gets, 0 to 1: Master as the night leaves it, nothing under Blackout.
fn light(e: &mut Editor, output: &str) -> f64 {
    let scene = crate::helpers::scene_for_companion(e, output, false).unwrap();
    if scene.post.blackout {
        0.0
    } else {
        scene.post.master
    }
}

/// [`run`], with the wall black on every frame of it.
fn black_all_the_way(e: &mut Editor, output: &str, from: f64, to: f64) {
    let mut t = from;
    while t <= to {
        run(e, t, t);
        assert_eq!(light(e, output), 0.0, "black at {t} s");
        t += 0.5;
    }
}

fn kept(room: &Room) -> String {
    std::fs::read_to_string(room.settings.join(FILE_NAME)).unwrap_or_default()
}

#[test]
fn a_restart_at_3_am_leaves_a_sleeping_room_black() {
    let room = room();
    let e = room.asleep_at_eleven();
    assert_eq!(e.asleep_until_line().as_deref(), Some("Asleep until 7:00"));
    assert!(kept(&room).contains("asleep_until"), "{}", kept(&room));
    let show = std::fs::read_to_string(&room.show).unwrap();
    assert!(!show.contains("asleep"), "never in the show");
    drop(e);

    // Windows installs an update and starts the computer again.
    let mut e = room.start(27.0);
    assert!(e.night_status().asleep, "it was asleep: it is asleep");
    assert!(e.status.contains("Asleep until 7:00"), "{}", e.status);
    assert_eq!(light(&mut e, &room.output), 0.0);
    drop(e);
    // From its very first frame, and again the next time.
    let nobody = Arc::new(FakeCamera::stepped(
        Vec::new(),
        Arc::new(|_| lumap_sources::Frame::solid(4, 4, [255; 4])),
    ));
    let mut e = Editor::open_in(&room.show, nobody, Some(room.settings.clone())).unwrap();
    e.fixed_clock_secs = Some(28.0 * HOUR);
    e.start_up();
    black_all_the_way(&mut e, &room.output, 0.0, 30.0);

    // Somebody at the controls wakes it, in a moment, and a restart then finds a room awake.
    e.person_touched();
    run(&mut e, 30.5, 34.0);
    assert!(!e.night_status().asleep);
    assert!(light(&mut e, &room.output) > 0.2, "awake in two seconds");
    assert_eq!(e.asleep_until_line(), None);
    assert!(!kept(&room).contains("asleep_until"), "{}", kept(&room));
    drop(e);
    let mut e = room.start(28.5);
    assert!(!e.night_status().asleep);
    assert!(light(&mut e, &room.output) > 0.2, "the evening's dim scene");
}

#[test]
fn a_restart_by_the_watchdog_leaves_a_sleeping_room_black_too() {
    let room = room();
    drop(room.asleep_at_eleven());
    let nobody = Arc::new(FakeCamera::stepped(
        Vec::new(),
        Arc::new(|_| lumap_sources::Frame::solid(4, 4, [255; 4])),
    ));
    let mut e = Editor::open_in(&room.show, nobody, Some(room.settings.clone())).unwrap();
    e.fixed_clock_secs = Some(27.0 * HOUR);
    let resumed = crate::resume::Resumed {
        show: true,
        ..crate::resume::Resumed::default()
    };
    crate::resume::resume(&mut e, &resumed);
    resumed.go_live(&mut e);
    assert!(e.show_mode);
    assert!(e.status.contains("Asleep until 7:00"), "{}", e.status);
    black_all_the_way(&mut e, &room.output, 0.0, 30.0);
    assert!(e.night_status().asleep);
}

#[test]
fn a_sleeping_room_left_in_the_editor_comes_back_black() {
    let room = room();
    drop(room.asleep_at_eleven());
    let nobody = Arc::new(FakeCamera::stepped(
        Vec::new(),
        Arc::new(|_| lumap_sources::Frame::solid(4, 4, [255; 4])),
    ));
    let mut e = Editor::open_in(&room.show, nobody, Some(room.settings.clone())).unwrap();
    e.fixed_clock_secs = Some(27.0 * HOUR);
    let resumed = crate::resume::Resumed {
        windows: vec![room.output.clone()],
        ..crate::resume::Resumed::default()
    };
    crate::resume::resume(&mut e, &resumed);
    assert!(!e.show_mode, "it was in the editor");
    assert_eq!(e.open_outputs, [room.output.clone()]);
    assert!(e.status.contains("Asleep until 7:00"), "{}", e.status);
    black_all_the_way(&mut e, &room.output, 0.0, 30.0);
    assert!(e.night_status().asleep);
}

#[test]
fn a_room_that_was_awake_starts_awake_and_an_old_night_is_not_believed() {
    let room = room();
    let mut e = room.start(3.0);
    assert!(!e.night_status().asleep);
    assert!(light(&mut e, &room.output) > 0.2);
    assert!(!e.stay_asleep_after_restart(), "nothing kept");
    drop(e);

    // A night that ended while the computer was off, and one a wrong clock wrote.
    for until in [midnight() + 2.0 * HOUR, midnight() + 90.0 * HOUR] {
        let key = crate::consents::show_key(&room.show);
        std::fs::create_dir_all(&room.settings).unwrap();
        let text = format!("[shows.{key:?}]\nasleep_until = {}\n", until as u64);
        std::fs::write(room.settings.join(FILE_NAME), text).unwrap();
        let mut e = room.start(3.0);
        assert!(!e.night_status().asleep, "until {until}");
        assert!(light(&mut e, &room.output) > 0.2);
        assert!(!kept(&room).contains("asleep_until"), "and it is forgotten");
    }

    // A show never saved has no night to keep, and nothing is written for it.
    let mut e = Editor::new(demo_project(), None);
    assert!(!e.stay_asleep_after_restart());
    assert!(e.pin_may_ring("tea", 5, 10.0) && !e.pin_may_ring("tea", 5, 11.0));
}

fn control(e: &mut Editor, address: &str, value: ParamValue, now: f64) -> bool {
    let address = ParamAddress::parse(address).unwrap();
    e.handle_control(&ParamPatch { address, value }, now)
}

#[test]
fn turning_over_in_bed_leaves_the_wall_black_and_the_switch_gives_only_a_dim_light() {
    let room = room();
    let mut e = room.asleep_at_eleven();
    assert!(!e.project.night_mode.movement_wakes, "off unless asked for");

    // Somebody turns over, then gets up and crosses the room.
    e.presence.seeing_someone = true;
    black_all_the_way(&mut e, &room.output, 200.5, 215.0);
    e.enter_follower_zone("desk", 215.0);
    black_all_the_way(&mut e, &room.output, 215.5, 230.0);
    assert!(e.night_status().asleep);
    assert_eq!(e.path_light_level(230.0), 0.0, "no light nobody asked for");

    // *Movement wakes the room at night*: a dim Path Light, never the wall.
    assert!(control(
        &mut e,
        "/ambient/night/movement_wakes",
        ParamValue::Bool(true),
        230.0
    ));
    assert!(e.project.night_mode.movement_wakes);
    run(&mut e, 230.5, 240.0);
    assert!(e.night_status().asleep, "the room sleeps on");
    let glow = light(&mut e, &room.output);
    assert!(
        glow > 0.05 && glow <= 0.12,
        "a dim light to walk by: {glow}"
    );

    // Nobody moves any more: the light goes out by itself.
    e.presence.seeing_someone = false;
    e.leave_follower_zone(240.0);
    run(&mut e, 240.5, 320.0);
    assert_eq!(light(&mut e, &room.output), 0.0);
    assert!(e.night_status().asleep);

    // By day movement wakes a room that fell asleep, as it always did.
    assert!(control(
        &mut e,
        "/ambient/night/movement_wakes",
        ParamValue::Bool(false),
        320.0
    ));
    e.fixed_clock_secs = Some(31.0 * HOUR);
    run(&mut e, 320.5, 400.0);
    assert!(!e.night_status().asleep, "the morning came");
}

#[test]
fn the_morning_comes_up_over_a_minute() {
    let room = room();
    let mut e = room.asleep_at_eleven();
    e.fixed_clock_secs = Some(30.99 * HOUR);
    black_all_the_way(&mut e, &room.output, 200.5, 210.0);

    // 7:00: the hours are over.
    e.fixed_clock_secs = Some(31.0 * HOUR);
    run(&mut e, 210.5, 212.5);
    let st = e.night_status();
    assert!(!st.asleep, "awake");
    assert!(st.sleep_fade > 0.9, "and not there in two seconds");
    let early = light(&mut e, &room.output);
    assert!(early < 0.1, "barely any light yet: {early}");
    run(&mut e, 213.0, 240.0);
    let half = light(&mut e, &room.output);
    assert!(
        (0.3..0.7).contains(&half),
        "half way at half a minute: {half}"
    );
    run(&mut e, 240.5, 272.0);
    assert_eq!(e.night_status().sleep_fade, 0.0);
    assert!(
        light(&mut e, &room.output) > 0.99,
        "all of it after a minute"
    );
    assert_eq!(e.asleep_until(), None);
    assert!(!kept(&room).contains("asleep_until"), "{}", kept(&room));
}

#[test]
fn a_countdown_due_in_the_night_waits_for_the_morning_and_rings_once() {
    let room = room();
    let late = midnight() + 23.0 * HOUR;
    let e = room.asleep_at_eleven();
    assert!(
        !e.pin_may_ring("tea", due(), late),
        "not into a sleeping room"
    );
    drop(e);

    // Restarted in the night, twice: it stays silent.
    for hour in [26.0, 27.0] {
        let e = room.start(hour);
        assert!(e.night_status().asleep);
        assert!(!e.pin_may_ring("tea", due(), midnight() + hour * HOUR));
    }

    // The morning: it rings, once.
    let mut e = room.start(30.99);
    e.fixed_clock_secs = Some(31.0 * HOUR);
    run(&mut e, 10.5, 12.0);
    let morning = midnight() + 31.0 * HOUR;
    assert!(e.pin_may_ring("tea", due(), morning));
    assert!(!e.pin_may_ring("tea", due(), morning + 1.0));
    drop(e);

    // And not again however often lumap starts; a countdown set anew does.
    let e = room.start(36.0);
    assert!(
        !e.pin_may_ring("tea", due(), morning + 5.0 * HOUR),
        "it rang"
    );
    assert!(e.pin_may_ring("tea", due() + 60, morning + 5.0 * HOUR));
    assert!(kept(&room).contains("tea"), "{}", kept(&room));
    // A pin that is gone is forgotten the next time one rings.
    let mut e = e;
    e.project.memory_pins.pins[0].id = "eggs".into();
    assert!(e.pin_may_ring("eggs", 7, morning));
    assert!(!kept(&room).contains("tea"), "{}", kept(&room));
}

fn zone(id: &str, kind: ZoneKind) -> Zone {
    let mut zone = Zone::rect(id, Vec2::new(0.1, 0.1), Vec2::new(0.5, 0.5));
    zone.kind = kind;
    zone
}

#[test]
fn a_countdown_overdue_in_the_night_waits_in_a_room_awake_too() {
    let room = room();
    let e = room.start(27.0);
    assert!(!e.night_status().asleep, "nobody slept");
    let at_three = midnight() + 27.0 * HOUR;
    assert!(
        !e.pin_may_ring("tea", due(), at_three),
        "hours late, at 3 am"
    );
    let set_now = at_three as u64;
    // Looked at once a minute, and a frame may stall: a little late is still on time.
    assert!(e.pin_may_ring("eggs", set_now, at_three + 90.0), "on time");
    assert!(e.pin_may_ring("tea", due(), midnight() + 31.0 * HOUR));
}

#[test]
fn somebody_at_the_controls_does_not_wait_for_the_slow_morning() {
    let room = room();
    let mut e = room.asleep_at_eleven();
    e.fixed_clock_secs = Some(31.0 * HOUR);
    run(&mut e, 200.5, 205.0);
    // Movement leaves the morning its minute.
    e.presence.seeing_someone = true;
    run(&mut e, 205.5, 210.0);
    assert!(e.night_status().sleep_fade > 0.7);
    e.person_touched();
    run(&mut e, 210.5, 214.0);
    assert_eq!(e.night_status().sleep_fade, 0.0);
}

/// True when somebody lying still in the zone `id` for two minutes puts the room to sleep.
fn sleeps_in(id: &str, kind: ZoneKind) -> bool {
    let mut e = Editor::new(demo_project(), None);
    e.project.camera.zones.push(zone(id, kind));
    e.edit_night_mode("Configure sleep", |cfg| cfg.sleep_after_minutes = 1);
    e.enter_follower_zone(id, 0.0);
    e.tick_night_mode(0.0, Some(14.0));
    e.tick_night_mode(120.0, Some(14.0)).asleep
}

#[test]
fn the_bed_is_a_kind_of_zone_and_an_old_show_goes_by_the_name() {
    assert!(sleeps_in("lit", ZoneKind::Bed), "a bed in any language");
    assert!(
        !sleeps_in("bedside table", ZoneKind::Other),
        "said not to be"
    );
    assert!(sleeps_in("bed", ZoneKind::Unsaid), "an old show");
    assert!(!sleeps_in("sofa", ZoneKind::Unsaid));
}

#[test]
fn a_night_file_that_cannot_be_read_or_written_costs_nothing() {
    let room = room();
    std::fs::create_dir_all(&room.settings).unwrap();
    std::fs::write(room.settings.join(FILE_NAME), "not toml [").unwrap();
    let e = room.asleep_at_eleven();
    assert!(kept(&room).contains("asleep_until"), "written over");
    drop(e);
    // A folder where the file should be: nothing can be kept, and the room runs on.
    let file: &Path = &room.settings.join(FILE_NAME);
    std::fs::remove_file(file).unwrap();
    std::fs::create_dir_all(file.join("in the way")).unwrap();
    let mut e = room.start(23.0);
    run(&mut e, 10.0, 200.0);
    assert!(e.night_status().asleep);
    assert_eq!(light(&mut e, &room.output), 0.0);
}

impl Room {
    /// The show with its file changed while lumap is not running.
    fn change(&self, f: impl FnOnce(&mut Project)) {
        let mut p = Project::load(&self.show).unwrap();
        f(&mut p);
        p.save(&self.show).unwrap();
    }

    /// The show opened with the clock at `hour`, and nothing started yet.
    fn open(&self, hour: f64) -> Editor {
        let nobody = Arc::new(FakeCamera::stepped(
            Vec::new(),
            Arc::new(|_| lumap_sources::Frame::solid(4, 4, [255; 4])),
        ));
        let mut e = Editor::open_in(&self.show, nobody, Some(self.settings.clone())).unwrap();
        e.fixed_clock_secs = Some(hour * HOUR);
        e
    }
}

/// The brightest red on the wall of `output`, 0 to 255, as it is drawn now.
fn brightest(e: &mut Editor, output: &str) -> u8 {
    let scene = crate::helpers::scene_for_companion(e, output, false).unwrap();
    let wall = lumap_render::software::render_at(&scene, 64, 36);
    wall.pixels().map(|p| p.0[0]).max().unwrap()
}

/// Runs the room as the app does, presence fed `reading` on every frame, and says how bright the
/// wall got at most and how bright it is at the end.
fn watch(
    e: &mut Editor,
    output: &str,
    (from, to): (f64, f64),
    reading: Option<PresenceReading>,
) -> (u8, u8) {
    let (mut most, mut last) = (0, 0);
    let mut t = from;
    while t <= to {
        e.sources.set_time(t);
        e.feed_presence(t, reading);
        e.tick_show(t);
        last = brightest(e, output);
        most = most.max(last);
        t += 0.5;
    }
    (most, last)
}

const STILL: Option<PresenceReading> = Some(PresenceReading {
    motion: 0.0,
    at: None,
});
const MOVING: Option<PresenceReading> = Some(PresenceReading {
    motion: 0.5,
    at: None,
});

#[test]
fn a_restart_at_3_am_leaves_a_room_that_presence_kept_dark_black_until_it_sees_somebody() {
    let room = room();
    room.change(|p| p.ambient.presence.enabled = true);
    let mut e = room.open(27.0);
    e.start_up();
    assert!(!e.night_status().asleep, "it was not asleep: presence is");
    // The phone camera takes its time, its first pictures find their exposure, nobody is there.
    assert_eq!(watch(&mut e, &room.output, (0.0, 20.0), None).0, 0);
    assert_eq!(watch(&mut e, &room.output, (20.5, 22.5), MOVING).0, 0);
    assert_eq!(watch(&mut e, &room.output, (23.0, 33.0), STILL).0, 0);
    // Somebody gets up: presence says so, by its own rules.
    assert!(watch(&mut e, &room.output, (33.5, 40.0), MOVING).1 > 20);

    // The watchdog's restart is the same.
    let mut e = room.open(27.0);
    let resumed = crate::resume::Resumed {
        show: true,
        ..crate::resume::Resumed::default()
    };
    crate::resume::resume(&mut e, &resumed);
    resumed.go_live(&mut e);
    assert_eq!(watch(&mut e, &room.output, (0.0, 20.0), None).0, 0);

    // By day the room starts as it always did.
    let mut e = room.open(12.0);
    e.start_up();
    assert!(watch(&mut e, &room.output, (0.0, 5.0), None).1 > 20);
}

#[test]
fn a_dark_start_without_a_camera_ends_with_a_person_or_in_the_morning() {
    let room = room();
    room.change(|p| p.ambient.presence.enabled = true);
    let mut e = room.open(27.0);
    e.start_up();
    assert_eq!(watch(&mut e, &room.output, (0.0, 10.0), None).0, 0);
    e.person_touched();
    assert!(watch(&mut e, &room.output, (10.5, 15.0), None).1 > 20);

    let mut e = room.open(27.0);
    e.start_up();
    assert_eq!(watch(&mut e, &room.output, (0.0, 10.0), None).0, 0);
    e.fixed_clock_secs = Some(31.0 * HOUR);
    let _ = watch(&mut e, &room.output, (10.5, 15.0), None);
    let early = e.presence_look().shown_level();
    assert!(early > 0.0 && early < 0.2, "over a minute: {early}");
    let _ = watch(&mut e, &room.output, (15.5, 75.0), None);
    assert_eq!(e.presence_look().shown_level(), 1.0);
}

#[test]
fn somebody_at_the_controls_lights_a_dark_start_whatever_the_camera_sees() {
    let room = room();
    room.change(|p| {
        p.ambient.presence.enabled = true;
        p.night_mode.sleep_after_minutes = 0;
    });
    // A picture too dark to judge (it is night, and the wall is black), and a still one.
    for reading in [Some(PresenceReading::cannot_see()), STILL] {
        let mut e = room.open(27.0);
        e.start_up();
        assert_eq!(watch(&mut e, &room.output, (0.0, 20.0), reading).0, 0);
        e.person_touched();
        let lit = watch(&mut e, &room.output, (20.5, 25.0), reading).1;
        assert!(lit > 20, "{reading:?}: {lit}");
        // And it stays: the light does not go back to the dark start.
        let lit = watch(&mut e, &room.output, (25.5, 120.0), reading).1;
        assert!(lit > 20, "{reading:?}, later: {lit}");
    }
}

/// The room dark at 3 am after a restart: `asleep`, or only started dark by presence. A fader of a
/// MIDI controller is on Master, and a rule turns the wind-down off and moves Master.
fn dark_at_three(room: &Room, asleep: bool) -> Editor {
    if asleep {
        drop(room.asleep_at_eleven());
    } else {
        room.change(|p| {
            p.ambient.presence.enabled = true;
            p.night_mode.sleep_after_minutes = 0;
        });
    }
    let mut e = room.open(27.0);
    let set = |address: &str, value| RuleAction::Param {
        address: address.into(),
        value,
    };
    e.project.rules = vec![Rule {
        id: "any".into(),
        name: "Any notice".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![
            set("/ambient/night", ParamValue::Bool(false)),
            set("/show/master", ParamValue::Number(0.9)),
        ],
        cooldown_seconds: 0.0,
    }];
    let midi = &mut e.project.midi;
    midi.learn_ranged(FADER, "/show/master", MidiMode::Fader, 0.0, 1.0);
    e.start_up();
    assert_eq!(watch(&mut e, &room.output, (0.0, 10.0), STILL).0, 0);
    assert_eq!(e.night_status().asleep, asleep);
    e
}

const FADER: MidiKey = MidiKey::Cc {
    channel: 0,
    controller: 7,
};

#[test]
fn a_program_never_wakes_a_room_that_started_dark_or_asleep_and_a_person_does() {
    let people: [(&str, fn(&mut Editor)); 3] = [
        ("the pointer moved", Editor::person_moved),
        ("a key or a click", Editor::person_touched),
        ("a phone", |e| {
            let master = Command::SetParam {
                address: "/show/master".into(),
                value: ParamValue::Number(0.8),
            };
            let phone = CommandEnvelope::new(Actor::PhoneRemote, master);
            e.dispatch(phone, 60.0).unwrap();
        }),
    ];
    for asleep in [true, false] {
        for (who, person) in people {
            let room = room();
            let mut e = dark_at_three(&room, asleep);
            let dark = |e: &mut Editor, from: f64, what: &str| {
                let most = watch(e, &room.output, (from, from + 5.0), STILL).0;
                assert_eq!(most, 0, "{what} lit it (asleep: {asleep})");
                assert_eq!(e.night_status().asleep, asleep, "{what}");
            };
            let sent = [
                ("/show/master", 0.6),
                ("/ambient/night", 0.0),
                ("/ambient/quiet", 0.0),
                ("/ambient/override", 1.0),
            ];
            for ((address, value), at) in sent.into_iter().zip([11.0, 17.0, 23.0, 29.0]) {
                over_osc(&mut e, address, value);
                dark(&mut e, at, address);
            }
            let moved = MidiEvent {
                key: FADER,
                value: 100,
            };
            assert_eq!(e.handle_midi_event(moved, 34.5), 1);
            dark(&mut e, 35.0, "a MIDI fader");
            let notice = RuleEvent::Notification(Notification::new("door", "Door", ""));
            assert_eq!(e.dispatch_rule_event(notice, 40.5), 1);
            dark(&mut e, 41.0, "a rule");

            person(&mut e);
            let lit = watch(&mut e, &room.output, (60.0, 64.5), STILL).1;
            assert!(lit > 20, "{who} (asleep: {asleep}): {lit}");
            assert!(!e.night_status().asleep, "{who}");
        }
    }
}

#[test]
fn a_touch_after_a_stalled_frame_eases_the_light_in_and_never_jumps() {
    let room = room();
    room.change(|p| {
        p.ambient.presence.enabled = true;
        p.night_mode.sleep_after_minutes = 0;
    });
    let mut e = room.open(27.0);
    e.start_up();
    assert_eq!(watch(&mut e, &room.output, (0.0, 20.0), STILL).0, 0);
    // Twenty seconds without a frame, and then the touch.
    e.person_touched();
    let _ = watch(&mut e, &room.output, (40.0, 40.0), STILL);
    let first = e.presence_look().shown_level();
    assert!(first > 0.0 && first < 0.3, "the first frame: {first}");
    let _ = watch(&mut e, &room.output, (40.5, 42.0), STILL);
    assert_eq!(e.presence_look().shown_level(), 1.0);
}

#[test]
fn a_clock_put_forward_into_another_night_does_not_light_the_room() {
    let room = room();
    let mut e = room.asleep_at_eleven();
    // A wrong date put right: it is three in the night again, a day later.
    e.fixed_clock_secs = Some(51.0 * HOUR);
    black_all_the_way(&mut e, &room.output, 200.5, 230.0);
    assert!(e.night_status().asleep);
    assert_eq!(e.asleep_until(), Some(midnight() + 55.0 * HOUR));
}

#[test]
fn a_clock_put_right_in_the_night_never_leaves_the_room_dark_by_day() {
    let room = room();
    // Asleep until 7:00 tomorrow by a clock that is then put back to noon.
    let mut e = room.asleep_at_eleven();
    e.fixed_clock_secs = Some(12.0 * HOUR);
    run(&mut e, 200.5, 265.0);
    assert!(!e.night_status().asleep);
    assert!(light(&mut e, &room.output) > 0.99);
    assert!(!kept(&room).contains("asleep_until"), "{}", kept(&room));
    drop(e);

    // The same across a restart: nothing of last night is believed by day.
    drop(room.asleep_at_eleven());
    let mut e = room.start(12.0);
    assert!(!e.night_status().asleep);
    assert!(!e.status.contains("Asleep"), "{}", e.status);
    assert!(light(&mut e, &room.output) > 0.99);
    drop(e);

    // Put back inside the night, it is asleep until that night's morning.
    let mut e = room.asleep_at_eleven();
    e.fixed_clock_secs = Some(3.0 * HOUR);
    run(&mut e, 200.5, 202.0);
    assert_eq!(e.asleep_until(), Some(midnight() + 7.0 * HOUR));
}

#[test]
fn a_blackout_pressed_after_the_wake_time_stays() {
    let room = room();
    room.change(|p| wake_me(p, 5, 30));
    let mut e = room.asleep_at_eleven();
    e.fixed_clock_secs = Some(29.5 * HOUR);
    run(&mut e, 200.5, 300.0);
    assert!(light(&mut e, &room.output) > 0.2, "the wake time lit it");
    assert!(control(
        &mut e,
        "/show/blackout",
        ParamValue::Bool(true),
        300.0
    ));
    black_all_the_way(&mut e, &room.output, 300.5, 400.0);
    assert!(e.project.blackout);
}

#[test]
fn a_game_in_a_room_that_started_asleep_is_dark_until_somebody_plays() {
    let room = room();
    drop(room.asleep_at_eleven());
    let mut e = room.start(27.0);
    e.start_builtin_game();
    black_all_the_way(&mut e, &room.output, 10.5, 30.0);
    assert!(e.night_status().asleep);
    e.person_touched();
    run(&mut e, 30.5, 40.0);
    assert!(e.builtin_game_active(), "the game waited");
    assert!(light(&mut e, &room.output) > 0.2);
}

/// Goes live with the show `e` in one of the ways lumap starts.
type Start = fn(&mut Editor);

#[test]
fn a_sleeping_room_is_black_however_lumap_starts_and_whatever_it_opens() {
    let starts: [(&str, Start); 4] = [
        ("with the computer", Editor::start_up),
        ("with `lumap show`", |e| {
            e.enter_show_mode();
            e.opened_in_the_night(true);
        }),
        ("opened by hand", |e| e.opened_in_the_night(false)),
        ("by the watchdog, a cue on the wall", |e| {
            let resumed = crate::resume::Resumed {
                show: true,
                cue: Some(e.project.cues.last().unwrap().id.clone()),
                ..crate::resume::Resumed::default()
            };
            crate::resume::resume(e, &resumed);
            resumed.go_live(e);
            assert!(e.cues.since.is_none(), "its music would sound");
        }),
    ];
    for (how, start) in starts {
        for ambient in [true, false] {
            let room = room();
            drop(room.asleep_at_eleven());
            if !ambient {
                room.change(|p| p.ambient.pieces.clear());
            }
            let mut e = room.open(27.0);
            e.store_cue("look", 0.0);
            start(&mut e);
            assert!(
                e.status.contains("Asleep until 7:00"),
                "{how}: {}",
                e.status
            );
            black_all_the_way(&mut e, &room.output, 0.0, 20.0);
            // A cue nobody pressed (a rule, the clock) does not light it either.
            assert!(e.cue_go(0, 20.0));
            black_all_the_way(&mut e, &room.output, 20.5, 40.0);
            assert!(e.night_status().asleep, "{how}, ambient {ambient}");

            e.person_touched();
            run(&mut e, 40.5, 50.0);
            let lit = light(&mut e, &room.output);
            assert!(lit > 0.2, "{how}, ambient {ambient}: {lit}");
        }
    }
}

#[test]
fn a_live_show_that_started_asleep_comes_up_over_a_minute_in_the_morning() {
    let room = room();
    drop(room.asleep_at_eleven());
    room.change(|p| p.ambient.pieces.clear());
    let mut e = room.open(27.0);
    e.start_up();
    black_all_the_way(&mut e, &room.output, 0.0, 10.0);
    e.fixed_clock_secs = Some(31.0 * HOUR);
    run(&mut e, 10.5, 12.5);
    assert!(light(&mut e, &room.output) < 0.1, "not at once");
    run(&mut e, 13.0, 80.0);
    assert!(light(&mut e, &room.output) > 0.99);
}

/// Has the show wake whoever sleeps in the room at `hour`:`minute`.
fn wake_me(p: &mut Project, hour: u8, minute: u8) {
    let config = LastLightConfig {
        wake_me: Some(ClockTime::new(hour, minute)),
        ..LastLightConfig::default()
    };
    config.save_to_project_extra(p);
}

#[test]
fn a_wake_time_before_the_morning_wakes_the_room_then_and_nothing_wakes_it_sooner() {
    let room = room();
    room.change(|p| wake_me(p, 5, 30));
    let mut e = room.asleep_at_eleven();
    assert_eq!(e.asleep_until_line().as_deref(), Some("Asleep until 5:30"));
    e.fixed_clock_secs = Some(29.49 * HOUR);
    e.presence.seeing_someone = true;
    black_all_the_way(&mut e, &room.output, 200.5, 215.0);
    e.presence.seeing_someone = false;

    e.fixed_clock_secs = Some(29.5 * HOUR);
    run(&mut e, 215.5, 218.0);
    assert!(!e.night_status().asleep);
    assert!(light(&mut e, &room.output) < 0.1, "over a minute");
    // And whoever lies still a while longer is not left in the dark again.
    run(&mut e, 218.5, 600.0);
    assert!(!e.night_status().asleep);
    assert!(light(&mut e, &room.output) > 0.2);
    drop(e);

    // A restart in between keeps the wake time, not the morning.
    drop(room.asleep_at_eleven());
    let mut e = room.start(28.0);
    assert_eq!(e.asleep_until_line().as_deref(), Some("Asleep until 5:30"));
    // One set anew while the room sleeps moves it.
    wake_me(&mut e.project, 6, 15);
    run(&mut e, 10.5, 12.0);
    assert_eq!(e.asleep_until_line().as_deref(), Some("Asleep until 6:15"));
}

#[test]
fn a_wake_time_wakes_a_room_asleep_by_day_and_one_that_presence_keeps_dark() {
    // Eight in the morning, the night's hours over at seven, somebody still in bed.
    let room = room();
    room.change(|p| {
        wake_me(p, 8, 0);
        p.camera.zones.push(zone("lit", ZoneKind::Bed));
    });
    let mut e = room.start(31.9);
    e.enter_follower_zone("lit", 10.0);
    run(&mut e, 10.5, 200.0);
    assert!(e.night_status().asleep);
    e.fixed_clock_secs = Some(32.0 * HOUR);
    run(&mut e, 200.5, 270.0);
    assert!(!e.night_status().asleep);
    assert!(light(&mut e, &room.output) > 0.99);

    // Presence does not see whoever lies still: the wake time lights the room all the same.
    room.change(|p| {
        p.ambient.presence.enabled = true;
        p.night_mode.sleep_after_minutes = 0;
    });
    let mut e = room.open(27.0);
    e.start_up();
    assert_eq!(watch(&mut e, &room.output, (0.0, 20.0), STILL).0, 0);
    e.fixed_clock_secs = Some(32.0 * HOUR);
    assert!(watch(&mut e, &room.output, (20.5, 22.0), STILL).1 < 60);
    assert!(watch(&mut e, &room.output, (22.5, 85.0), STILL).1 > 60);
}
