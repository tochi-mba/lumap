#![allow(clippy::unwrap_used)]
use super::super::placed_on;
use super::*;
use lumap_core::project::demo_project;
use lumap_sources::live_input::display_id::Seen;
use std::time::Duration;

const LAPTOP: (&str, &str) = ("00000000000000aa", "00000000000000a1");
const PROJECTOR: (&str, &str) = ("00000000000000bb", "00000000000000b1");
/// The same model as [`PROJECTOR`], on two other connections.
const TWIN: (&str, &str) = ("00000000000000bb", "00000000000000b2");
const TWIN_3: (&str, &str) = ("00000000000000bb", "00000000000000b3");
const DESK: (&str, &str) = ("00000000000000cc", "00000000000000c1");

fn name(number: u32) -> String {
    format!(r"\\.\DISPLAY{number}")
}

fn monitor(number: u32, x: i32, (width, height): (u32, u32)) -> MonitorInfo {
    MonitorInfo {
        name: name(number),
        x,
        y: 0,
        width,
        height,
        scale: 1.0,
    }
}

const HD: (u32, u32) = (1920, 1080);
const SMALL: (u32, u32) = (1366, 768);

fn seen(number: u32, (model, connection): (&str, &str), kind: Kind) -> Seen {
    Seen {
        name: name(number),
        identity: DisplayIdentity::new(model, connection),
        kind,
    }
}

/// An editor on the first display, with `left` placed on display 2 at 1366, open, and nothing
/// placed for `right`.
fn editor() -> Editor {
    let mut p = demo_project();
    let left = p.output_mut("left").unwrap();
    left.placement = Some(Placement {
        monitor: name(2),
        x: 1366,
        y: 0,
    });
    (left.width, left.height) = HD;
    p.output_mut("right").unwrap().placement = None;
    let mut e = Editor::new(p, None);
    e.screens.editor_monitor = Some(name(1));
    e.open_outputs = vec!["left".into()];
    e
}

fn laptop_and_projector() -> Vec<MonitorInfo> {
    vec![monitor(1, 0, SMALL), monitor(2, 1366, HD)]
}

/// The room as it was mapped: the laptop, and the projector on display 2, already known.
fn mapped() -> Editor {
    let mut e = editor();
    e.screens.displays.heard(vec![
        seen(1, LAPTOP, Kind::BuiltIn),
        seen(2, PROJECTOR, Kind::Plain),
    ]);
    e.settle_displays(&laptop_and_projector(), Instant::now());
    assert_eq!(on(&e, "left", &laptop_and_projector()), Some(name(2)));
    e
}

/// The computer starts again: the displays are `monitors` now, and the system says `said`.
fn restart(e: &mut Editor, monitors: &[MonitorInfo], said: Vec<Seen>) {
    let text = e.project.to_toml().unwrap();
    e.project = Project::from_toml(&text).unwrap();
    e.screens.displays = DisplayBook::default();
    e.screens.editor_monitor = Some(monitors[0].name.clone());
    e.screens.displays.heard(said);
    e.settle_displays(monitors, Instant::now());
}

fn on(e: &Editor, id: &str, monitors: &[MonitorInfo]) -> Option<String> {
    placed_on(e.project.output(id).unwrap(), monitors).map(|m| m.name.clone())
}

fn doubt(e: &Editor) -> Option<Doubt> {
    let asks = e.screens.displays.asks();
    assert!(asks.len() < 2, "{asks:?}");
    asks.first().map(|a| a.doubt.clone())
}

/// A display added in front takes the projector's name: the laptop is display 2 now.
#[test]
fn a_projector_keeps_its_own_display_when_the_names_move() {
    let mut e = mapped();
    let monitors = [monitor(2, 0, HD), monitor(3, 1920, HD)];
    restart(
        &mut e,
        &monitors,
        vec![
            seen(2, LAPTOP, Kind::BuiltIn),
            seen(3, PROJECTOR, Kind::Plain),
        ],
    );
    assert_eq!(on(&e, "left", &monitors), Some(name(3)));
    let left = e.project.output("left").unwrap();
    assert_eq!(left.placement.as_ref().unwrap().monitor, name(3));
    assert_eq!(doubt(&e), None);
    assert!(!e.dirty, "finding it again is no edit");
}

#[test]
fn a_projector_that_is_off_never_lends_its_picture_to_the_laptop() {
    let mut e = mapped();
    // The laptop alone, under the projector's old name and with its size.
    let alone = [monitor(2, 0, HD)];
    restart(&mut e, &alone, vec![seen(2, LAPTOP, Kind::BuiltIn)]);
    assert_eq!(on(&e, "left", &alone), None);
    assert_eq!(doubt(&e), None, "there is no other display to offer");

    // A desk monitor is there as well: it is offered, and only a press takes it.
    let desk = [monitor(2, 0, HD), monitor(3, 1920, (2560, 1440))];
    restart(
        &mut e,
        &desk,
        vec![seen(2, LAPTOP, Kind::BuiltIn), seen(3, DESK, Kind::Plain)],
    );
    assert_eq!(on(&e, "left", &desk), None);
    assert_eq!(doubt(&e), Some(Doubt::NotHere { free: name(3) }));
    assert_eq!(
        e.place_new_projectors(&desk, Some(&name(2))),
        1,
        "only the one that never had a display is placed by itself"
    );
    assert_eq!(on(&e, "right", &desk), Some(name(3)));
    assert_eq!(on(&e, "left", &desk), None);
}

#[test]
fn the_press_puts_a_dark_projector_on_the_free_display_even_in_a_show() {
    let mut e = mapped();
    let desk = [monitor(1, 0, SMALL), monitor(3, 1366, (2560, 1440))];
    restart(
        &mut e,
        &desk,
        vec![seen(1, LAPTOP, Kind::BuiltIn), seen(3, DESK, Kind::Plain)],
    );
    let ask = e.screens.displays.asks()[0].clone();
    e.show_mode = true;
    assert!(e.answer_display(&ask));
    e.settle_displays(&desk, Instant::now());
    assert_eq!(on(&e, "left", &desk), Some(name(3)));
    assert_eq!(doubt(&e), None);
    // It is remembered: the old projector coming back does not take the picture away.
    let mark = e.project.output("left").unwrap().display_mark().unwrap();
    assert_eq!(mark.identity, DisplayIdentity::new(DESK.0, DESK.1));
}

#[test]
fn the_same_projector_in_another_socket_is_taken_and_said_once() {
    let mut e = mapped();
    let monitors = [monitor(1, 0, SMALL), monitor(3, 1366, HD)];
    let said = || vec![seen(1, LAPTOP, Kind::BuiltIn), seen(3, TWIN, Kind::Plain)];
    restart(&mut e, &monitors, said());
    assert_eq!(on(&e, "left", &monitors), Some(name(3)));
    assert_eq!(
        doubt(&e),
        Some(Doubt::OtherSocket {
            on: name(3),
            free: None
        })
    );
    let ask = e.screens.displays.asks()[0].clone();
    e.display_is_right(&ask);
    e.settle_displays(&monitors, Instant::now());
    assert_eq!(doubt(&e), None);
    restart(&mut e, &monitors, said());
    assert_eq!(doubt(&e), None, "it knows that socket now");
}

/// Two equal projectors, both on other connections: which is which cannot be known.
#[test]
fn two_equal_projectors_are_asked_about_and_swapped_in_one_press() {
    let mut e = mapped();
    let right = e.project.output_mut("right").unwrap();
    right.placement = Some(Placement {
        monitor: name(3),
        x: 3286,
        y: 0,
    });
    (right.width, right.height) = HD;
    e.open_outputs.push("right".into());
    let three = [
        monitor(1, 0, SMALL),
        monitor(2, 1366, HD),
        monitor(3, 3286, HD),
    ];
    let fourth = ("00000000000000bb", "00000000000000b4");
    e.screens.displays.heard(vec![
        seen(1, LAPTOP, Kind::BuiltIn),
        seen(2, PROJECTOR, Kind::Plain),
        seen(3, TWIN, Kind::Plain),
    ]);
    e.settle_displays(&three, Instant::now());
    assert_eq!(doubt(&e), None, "each is on its own connection");

    restart(
        &mut e,
        &three,
        vec![
            seen(1, LAPTOP, Kind::BuiltIn),
            seen(2, TWIN_3, Kind::Plain),
            seen(3, fourth, Kind::Plain),
        ],
    );
    assert_eq!(on(&e, "left", &three), Some(name(2)));
    assert_eq!(on(&e, "right", &three), Some(name(3)));
    let ask = e.screens.displays.asks()[0].clone();
    assert!(
        matches!(&ask.doubt, Doubt::LookAlike { with: Some(w), .. } if w == "right"),
        "{ask:?}"
    );
    assert!(e.answer_display(&ask));
    e.settle_displays(&three, Instant::now());
    assert_eq!(on(&e, "left", &three), Some(name(3)));
    assert_eq!(on(&e, "right", &three), Some(name(2)));
    assert_eq!(doubt(&e), None, "a person has said which is which");
}

/// Two equal projectors whose cables changed places are told apart by their connections.
#[test]
fn equal_projectors_on_known_connections_follow_them() {
    let mut e = mapped();
    let monitors = [
        monitor(1, 0, SMALL),
        monitor(2, 1366, HD),
        monitor(3, 3286, HD),
    ];
    restart(
        &mut e,
        &monitors,
        vec![
            seen(1, LAPTOP, Kind::BuiltIn),
            seen(2, TWIN, Kind::Plain),
            seen(3, PROJECTOR, Kind::Plain),
        ],
    );
    assert_eq!(on(&e, "left", &monitors), Some(name(3)));
}

#[test]
fn another_monitor_in_the_projectors_place_is_used_and_asked_about() {
    let mut e = mapped();
    let monitors = laptop_and_projector();
    let said = || vec![seen(1, LAPTOP, Kind::BuiltIn), seen(2, DESK, Kind::Plain)];
    restart(&mut e, &monitors, said());
    assert_eq!(on(&e, "left", &monitors), Some(name(2)));
    let ask = e.screens.displays.asks()[0].clone();
    assert!(matches!(ask.doubt, Doubt::NewDisplay { .. }), "{ask:?}");
    e.display_is_right(&ask);
    assert!(e.dirty, "it is remembered in the show's file");
    e.settle_displays(&monitors, Instant::now());
    restart(&mut e, &monitors, said());
    assert_eq!(doubt(&e), None);
}

/// A show from before the marks: nothing but a name, a place and a size.
#[test]
fn an_old_show_opens_as_before_and_is_marked() {
    let mut e = editor();
    let monitors = laptop_and_projector();
    e.settle_displays(&monitors, Instant::now());
    assert_eq!(
        e.project.output("left").unwrap().display,
        None,
        "nothing is written where the system was never asked"
    );
    assert_eq!(on(&e, "left", &monitors), Some(name(2)));
    let e = mapped();
    let mark = e.project.output("left").unwrap().display_mark().unwrap();
    assert_eq!(
        mark.identity,
        DisplayIdentity::new(PROJECTOR.0, PROJECTOR.1)
    );
    assert_eq!((mark.width, mark.height), HD);
}

#[test]
fn an_old_show_whose_name_the_laptop_has_goes_to_the_other_display_or_waits() {
    let mut e = editor();
    let monitors = [monitor(2, 0, SMALL), monitor(3, 1366, HD)];
    restart(
        &mut e,
        &monitors,
        vec![
            seen(2, LAPTOP, Kind::BuiltIn),
            seen(3, PROJECTOR, Kind::Plain),
        ],
    );
    assert_eq!(on(&e, "left", &monitors), Some(name(3)));

    let mut e = editor();
    let alone = [monitor(2, 0, SMALL)];
    restart(&mut e, &alone, vec![seen(2, LAPTOP, Kind::BuiltIn)]);
    assert_eq!(on(&e, "left", &alone), None);
}

#[test]
fn a_display_nobody_can_see_is_never_taken() {
    let mut e = mapped();
    // An extra-screen driver put its display where the projector was, with its size and name.
    let monitors = laptop_and_projector();
    let said = || vec![seen(1, LAPTOP, Kind::BuiltIn), seen(2, DESK, Kind::Virtual)];
    restart(&mut e, &monitors, said());
    assert_eq!(on(&e, "left", &monitors), None);
    assert_eq!(doubt(&e), None, "nor offered");
    assert!(e
        .free_displays_excluding(&monitors, Some(&name(1)))
        .is_empty());
    assert_eq!(e.place_new_projectors(&monitors, Some(&name(1))), 0);
    assert!(e
        .create_outputs_for_monitors_excluding(&monitors, Some(&name(1)), true)
        .is_empty());
    // Placed there by a person, it stays there.
    e.place_output("left", Some(&monitors[1]));
    e.settle_displays(&monitors, Instant::now());
    assert_eq!(on(&e, "left", &monitors), Some(name(2)));
    restart(&mut e, &monitors, said());
    assert_eq!(on(&e, "left", &monitors), Some(name(2)));
}

/// While the system is being asked, only a display that has not changed is used.
#[test]
fn a_window_waits_while_it_is_not_known_which_display_is_which() {
    let mut e = mapped();
    let t = Instant::now();
    let before = laptop_and_projector();
    // The projector went off and the laptop, larger now, took its name.
    let after = [monitor(2, 0, HD)];
    e.screens.displays.changed(&before, &after, t);
    e.settle_displays(&after, t);
    assert!(e.screens.displays.looking(t));
    assert_eq!(on(&e, "left", &after), None);
    assert!(has_a_display(e.project.output("left").unwrap(), &after));
    assert_eq!(doubt(&e), None, "no question before the answer");
    // No answer at all: after a while the names have to do, but not on the editor's display.
    e.screens.editor_monitor = Some(name(2));
    let late = t + Duration::from_mins(1);
    e.settle_displays(&after, late);
    assert!(!e.screens.displays.looking(late));
    assert_eq!(on(&e, "left", &after), None);
    let elsewhere = [monitor(1, 0, SMALL), monitor(2, 5000, HD)];
    e.screens.editor_monitor = Some(name(1));
    e.settle_displays(&elsewhere, late);
    assert_eq!(on(&e, "left", &elsewhere), Some(name(2)));
    // The answer comes after all.
    e.screens
        .displays
        .heard(vec![seen(2, LAPTOP, Kind::BuiltIn)]);
    e.settle_displays(&after, late);
    assert_eq!(on(&e, "left", &after), None);
}

#[test]
fn another_shape_keeps_the_picture_in_bars_until_a_person_says_otherwise() {
    let mut e = mapped();
    let said = || {
        vec![
            seen(1, LAPTOP, Kind::BuiltIn),
            seen(2, PROJECTOR, Kind::Plain),
        ]
    };
    // Smaller in the same shape: everything still fits, and it is said once.
    let smaller = [monitor(1, 0, SMALL), monitor(2, 1366, (1280, 720))];
    restart(&mut e, &smaller, said());
    assert_eq!(
        e.screens.displays.take_resized(),
        [("left".to_string(), (1280, 720))]
    );
    e.settle_displays(&smaller, Instant::now());
    assert!(e.screens.displays.take_resized().is_empty());
    assert_eq!(doubt(&e), None);

    let square = [monitor(1, 0, SMALL), monitor(2, 1366, (1024, 768))];
    restart(&mut e, &square, said());
    let left = e.project.output("left").unwrap();
    assert_eq!(shape_kept(left, &square[1]), Some((1280, 720)));
    let ask = e.screens.displays.asks()[0].clone();
    assert!(matches!(ask.doubt, Doubt::OtherShape { .. }), "{ask:?}");
    assert!(e.answer_display(&ask));
    e.settle_displays(&square, Instant::now());
    let left = e.project.output("left").unwrap();
    assert_eq!((left.width, left.height), (1024, 768));
    assert_eq!(shape_kept(left, &square[1]), None);
    assert_eq!(doubt(&e), None);
}

#[test]
fn a_question_put_away_stays_away_and_is_no_edit() {
    let mut e = mapped();
    let desk = [monitor(1, 0, SMALL), monitor(3, 1366, (2560, 1440))];
    restart(
        &mut e,
        &desk,
        vec![seen(1, LAPTOP, Kind::BuiltIn), seen(3, DESK, Kind::Plain)],
    );
    let ask = e.screens.displays.asks()[0].clone();
    e.display_is_right(&ask);
    e.settle_displays(&desk, Instant::now());
    assert_eq!(doubt(&e), None);
    assert!(!e.dirty);
    assert_eq!(on(&e, "left", &desk), None, "it still waits for its own");
}

#[test]
fn another_show_in_the_same_room_knows_the_displays() {
    let mut old = mapped();
    let mut next = editor();
    next.adopt_services(&mut old);
    next.settle_displays(&laptop_and_projector(), Instant::now());
    let mark = next.project.output("left").unwrap().display_mark();
    assert_eq!(
        mark.unwrap().identity,
        DisplayIdentity::new(PROJECTOR.0, PROJECTOR.1)
    );
}

/// The projector's cable comes out during a show, and `came` are the displays when something is
/// plugged in again. Nothing is known of the new one yet.
fn replugged_live(came: &[MonitorInfo]) -> Editor {
    let mut e = mapped();
    let t = Instant::now();
    e.show_mode = true;
    let alone = [monitor(1, 0, SMALL)];
    e.screens
        .displays
        .changed(&laptop_and_projector(), &alone, t);
    e.settle_displays(&alone, t);
    e.screens
        .displays
        .heard(vec![seen(1, LAPTOP, Kind::BuiltIn)]);
    e.settle_displays(&alone, t);
    assert_eq!(on(&e, "left", &alone), None);
    e.screens.displays.changed(&alone, came, t);
    e.settle_displays(came, t);
    assert_eq!(on(&e, "left", came), None, "it may be another display");
    assert!(has_a_display(e.project.output("left").unwrap(), came));
    e
}

#[test]
fn during_a_show_no_other_display_is_taken_without_a_person() {
    let two = laptop_and_projector();
    let mut three = two.clone();
    three.push(monitor(3, 3286, HD));
    let cases = [
        ("another monitor in its place", &two, vec![DESK]),
        ("the same model on another connection", &two, vec![TWIN]),
        ("two that look the same", &three, vec![TWIN, TWIN_3]),
    ];
    for (case, monitors, came) in cases {
        let mut e = replugged_live(monitors);
        let mut said = vec![seen(1, LAPTOP, Kind::BuiltIn)];
        said.extend(
            (2..)
                .zip(came)
                .map(|(n, which)| seen(n, which, Kind::Plain)),
        );
        e.screens.displays.heard(said);
        e.settle_displays(monitors, Instant::now());
        assert_eq!(on(&e, "left", monitors), None, "{case}");
        assert_eq!(doubt(&e), Some(Doubt::NotHere { free: name(2) }), "{case}");
        let ask = e.screens.displays.asks()[0].clone();
        assert!(e.answer_display(&ask), "{case}");
        e.settle_displays(monitors, Instant::now());
        assert_eq!(on(&e, "left", monitors), Some(name(2)), "{case}");
        assert_eq!(doubt(&e), None, "{case}");
    }
}

#[test]
fn during_a_show_the_projectors_own_display_is_used_once_it_is_known() {
    let monitors = laptop_and_projector();
    let mut e = replugged_live(&monitors);
    e.screens.displays.heard(vec![
        seen(1, LAPTOP, Kind::BuiltIn),
        seen(2, PROJECTOR, Kind::Plain),
    ]);
    e.settle_displays(&monitors, Instant::now());
    assert_eq!(on(&e, "left", &monitors), Some(name(2)));
    assert_eq!(doubt(&e), None);
}

/// The helper that reads the displays may be blocked or slow: a name and a place are not enough.
#[test]
fn during_a_show_with_no_answer_the_wall_stays_dark_and_a_person_is_asked() {
    let late = Instant::now() + Duration::from_mins(1);
    for size in [HD, (2560, 1440)] {
        let came = [monitor(1, 0, SMALL), monitor(2, 1366, size)];
        let mut e = replugged_live(&came);
        e.settle_displays(&came, late);
        assert_eq!(on(&e, "left", &came), None, "{size:?}");
        assert_eq!(
            doubt(&e),
            Some(Doubt::NotHere { free: name(2) }),
            "{size:?}"
        );
        // Its own after all, once the answer comes.
        let mut answered = replugged_live(&came);
        answered.settle_displays(&came, late);
        answered.screens.displays.heard(vec![
            seen(1, LAPTOP, Kind::BuiltIn),
            seen(2, PROJECTOR, Kind::Plain),
        ]);
        answered.settle_displays(&came, late);
        assert_eq!(on(&answered, "left", &came), Some(name(2)), "{size:?}");
        // Or the press, which holds with no answer at all, and while the next change is read.
        let ask = e.screens.displays.asks()[0].clone();
        assert!(e.answer_display(&ask));
        e.settle_displays(&came, late);
        assert_eq!(on(&e, "left", &came), Some(name(2)), "{size:?}");
        assert_eq!(doubt(&e), None, "{size:?}");
        let mut more = came.to_vec();
        more.push(monitor(3, 5000, HD));
        e.screens.displays.changed(&came, &more, late);
        e.settle_displays(&more, late);
        assert_eq!(on(&e, "left", &more), Some(name(2)), "{size:?}");
    }
}

/// `e` is started again and is live from its first frame, with `monitors` still being read.
fn live_from_the_start(e: &mut Editor, monitors: &[MonitorInfo], t: Instant) {
    let text = e.project.to_toml().unwrap();
    e.project = Project::from_toml(&text).unwrap();
    e.screens.displays = DisplayBook::default();
    e.screens.displays.heard(Vec::new());
    e.show_mode = true;
    e.screens.displays.changed(monitors, monitors, t);
    e.settle_displays(monitors, t);
    assert_eq!(on(e, "left", monitors), None, "it is not known yet");
}

#[test]
fn a_show_live_from_its_first_frame_is_dark_until_the_displays_are_known() {
    let t = Instant::now();
    let late = t + Duration::from_mins(1);
    let two = laptop_and_projector();
    let mut e = mapped();
    live_from_the_start(&mut e, &two, t);
    e.settle_displays(&two, late);
    assert_eq!(on(&e, "left", &two), None, "no answer");
    assert_eq!(doubt(&e), Some(Doubt::NotHere { free: name(2) }));
    e.screens.displays.heard(vec![
        seen(1, LAPTOP, Kind::BuiltIn),
        seen(2, PROJECTOR, Kind::Plain),
    ]);
    e.settle_displays(&two, late);
    assert_eq!(on(&e, "left", &two), Some(name(2)));
    assert_eq!(doubt(&e), None);

    // The editor's own display, alone, with the projector's name and place: never by itself.
    let mut e = mapped();
    let alone = [monitor(2, 1366, HD)];
    e.screens.editor_monitor = Some(name(2));
    live_from_the_start(&mut e, &alone, t);
    e.settle_displays(&alone, late);
    assert_eq!(on(&e, "left", &alone), None);
    assert_eq!(doubt(&e), None);

    // A show with no mark has nothing but the name and the place to go by, as before.
    let mut e = editor();
    live_from_the_start(&mut e, &two, t);
    e.settle_displays(&two, late);
    assert_eq!(on(&e, "left", &two), Some(name(2)));
}

/// Going live, or plugging something else in, never darkens a picture that is on the wall.
#[test]
fn during_a_show_a_picture_stays_on_the_display_it_is_on() {
    let mut e = mapped();
    let two = laptop_and_projector();
    restart(
        &mut e,
        &two,
        vec![seen(1, LAPTOP, Kind::BuiltIn), seen(2, DESK, Kind::Plain)],
    );
    let t = Instant::now();
    e.show_mode = true;
    e.settle_displays(&two, t);
    assert_eq!(on(&e, "left", &two), Some(name(2)));
    let mut three = two.clone();
    three.push(monitor(3, 3286, HD));
    e.screens.displays.changed(&two, &three, t);
    e.settle_displays(&three, t);
    assert_eq!(on(&e, "left", &three), Some(name(2)), "while it is read");
    // Even one that looks like the projector the show was made with.
    e.screens.displays.heard(vec![
        seen(1, LAPTOP, Kind::BuiltIn),
        seen(2, DESK, Kind::Plain),
        seen(3, TWIN, Kind::Plain),
    ]);
    e.settle_displays(&three, t);
    assert_eq!(on(&e, "left", &three), Some(name(2)), "once it is known");
}

/// Last night's show put back while the projector is off and the laptop has its name.
#[test]
fn last_night_comes_back_on_the_projector_or_waits_for_it() {
    use crate::recover::{LastNight, LastWindow, LastWorkspace};
    let last = LastNight {
        path: None,
        show_name: "Garden".into(),
        windows: vec![LastWindow {
            output_id: "left".into(),
            display_name: Some(name(2)),
            width: HD.0,
            height: HD.1,
        }],
        show_mode: false,
        ambient_enabled: false,
        master: 1.0,
        cue: None,
        cue_name: None,
        workspace: LastWorkspace::Rig,
        saved_at_unix: 0,
    };
    let mut e = mapped();
    // The laptop is display 2 now, and a desk monitor has the projector's size.
    let desk = [monitor(2, 0, HD), monitor(3, 1920, HD)];
    restart(
        &mut e,
        &desk,
        vec![seen(2, LAPTOP, Kind::BuiltIn), seen(3, DESK, Kind::Plain)],
    );
    let said = crate::resume::resume_last_night(&mut e, &last, &desk, Some(&name(2)));
    assert!(said.open_outputs.is_empty(), "{said:?}");
    assert_eq!(said.waiting_outputs, ["left"]);
    assert_eq!(on(&e, "left", &desk), None);
}
