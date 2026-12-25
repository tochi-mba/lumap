use super::*;
use lumap_core::project::{demo_project, SourceKind};

const DOOR: (&str, [f64; 4]) = ("Door", [200.0, 40.0, 60.0, 130.0]);
const PANEL: (&str, [f64; 4]) = ("Panel", [212.0, 60.0, 34.0, 40.0]);
const FRAME: (&str, [f64; 4]) = ("Frame", [40.0, 40.0, 70.0, 50.0]);

/// The demo with no surfaces, and a scan of its left projector that found `things`.
fn scanned(things: &[(&str, [f64; 4])]) -> Editor {
    let mut project = demo_project();
    project.surfaces.clear();
    let mut e = Editor::new(project, None);
    e.scans.put(scan_of("left", things));
    e
}

fn all(e: &mut Editor) -> Result<Mapped, String> {
    map_room(
        e,
        Ask {
            projector: None,
            leave_out: &[],
            guard: true,
        },
    )
}

fn names(e: &Editor) -> Vec<&str> {
    e.project.surfaces.iter().map(|s| s.id.as_str()).collect()
}

#[test]
fn one_edit_maps_every_place_and_one_undo_takes_them_all_away() {
    let mut e = scanned(&[PANEL, FRAME, DOOR]);
    let before = e.project.clone();
    let done = all(&mut e).unwrap();
    // The largest first, so the panel lies over the door it is in.
    assert_eq!(done.added, ["door", "frame", "panel"]);
    assert_eq!(names(&e), ["door", "frame", "panel"]);
    let z = |id: &str| e.project.surface(id).unwrap().z;
    assert!(z("panel") > z("door"));
    for s in &e.project.surfaces {
        assert_eq!((s.output.as_str(), s.source.as_str()), ("left", "grid"));
    }
    let follows = |id: &str| e.project.surface(id).unwrap().made_from.is_some();
    assert!(
        follows("door") && follows("frame"),
        "the next scan can move them"
    );
    assert_eq!(e.selected_surfaces().len(), 3, "a look goes on all of them");
    assert_eq!(e.history.undo_len(), 1);
    assert_eq!(e.history.undo_label(), Some(STEP));
    assert!(e.status.contains("3 surfaces added"), "{}", e.status);

    assert!(e.undo());
    assert_eq!(e.project, before);
    // The scan is still there, so the same places are on offer again.
    assert_eq!(Tally::of(&places(&e, "left")).on, 3);
}

#[test]
fn an_empty_show_gets_its_first_content_in_the_same_step() {
    let mut e = scanned(&[DOOR]);
    e.project.sources.clear();
    all(&mut e).unwrap();
    assert_eq!(e.project.sources.len(), 1);
    assert!(matches!(
        e.project.sources[0].kind,
        SourceKind::TestPattern { .. }
    ));
    assert_eq!(e.project.surfaces[0].source, e.project.sources[0].id);
    assert_eq!(e.history.undo_len(), 1);
    assert!(e.undo());
    assert!(e.project.sources.is_empty() && e.project.surfaces.is_empty());
}

#[test]
fn places_not_worth_mapping_are_left_out_and_counted_until_somebody_switches_them_on() {
    let sliver = ("Ledge", [20.0, 150.0, 120.0, 6.0]);
    let mut e = Editor::new(demo_project(), None);
    e.project.surfaces.clear();
    let mut scan = scan_of("left", &[DOOR, FRAME, sliver]);
    scan.stretch[1] = Some(lumap_vision::square::SHALLOW + 1.0);
    e.scans.put(scan);

    let now = places(&e, "left");
    assert_eq!(now[1].doubt, Some(Doubt::Shallow));
    assert_eq!(now[2].doubt, Some(Doubt::Thin));
    assert_eq!(now[1].spoken(), "Frame, off, too shallow to map");
    assert_eq!(now[0].spoken(), "Door, on");
    assert_eq!(
        Tally::of(&now).left_out(),
        "1 too shallow to map, 1 too thin to map"
    );
    let done = all(&mut e).unwrap();
    assert_eq!(done.added, ["door"]);
    assert!(done.said().contains("Left out: 1 too shallow to map"));

    e.scans.switch_found("left", 1, true);
    assert_eq!(all(&mut e).unwrap().added, ["frame"]);
}

#[test]
fn a_place_the_show_has_a_surface_on_is_not_made_twice_and_nothing_else_moves() {
    let mut e = scanned(&[DOOR, PANEL, FRAME]);
    e.scans.switch_found("left", 1, false);
    e.scans.switch_found("left", 2, false);
    all(&mut e).unwrap();
    // Moved a little by hand, it is still the surface on the door.
    let mut warp = e.project.surfaces[0].warp.clone();
    if let WarpKind::Quad(q) = &mut warp {
        q.corners[0].x += 0.01;
    }
    e.project.surfaces[0].warp = warp;
    let door = e.project.surfaces[0].clone();

    let now = places(&e, "left");
    assert_eq!(now[0].standing, Standing::InShow("door".into()));
    // The panel lies in the door, but nothing is on the panel.
    assert_eq!(now[1].standing, Standing::Off);
    e.scans.switch_found("left", 1, true);
    e.scans.switch_found("left", 2, true);
    let done = all(&mut e).unwrap();
    assert_eq!(done.added, ["frame", "panel"]);
    assert_eq!(done.tally.in_show, 1);
    assert_eq!(e.project.surface("door"), Some(&door));
    assert_eq!(all(&mut e).unwrap_err(), ALL_IN_SHOW);
    assert_eq!(e.history.undo_len(), 2, "a refusal leaves no undo step");
}

#[test]
fn names_come_from_the_person_and_clashes_get_a_number() {
    let mut e = scanned(&[DOOR, ("Door", FRAME.1), PANEL]);
    e.scans.rename_found("left", 2, "Grandma's clock");
    let done = all(&mut e).unwrap();
    assert_eq!(done.added.len(), 3);
    assert_eq!(done.added[..2], ["door", "door-2"]);
    assert_eq!(done.added[2], slug("Grandma's clock"));

    // A name with no letter an id can have falls back to the scan's.
    let mut e = scanned(&[DOOR]);
    e.scans.rename_found("left", 0, "\u{6249}");
    assert_eq!(all(&mut e).unwrap().added, ["door"]);
}

#[test]
fn every_scanned_projector_is_mapped_in_one_step_or_only_the_one_asked_for() {
    let mut e = scanned(&[DOOR]);
    e.scans.put(scan_of("right", &[FRAME]));
    let right = Ask {
        projector: Some("right"),
        leave_out: &[],
        guard: true,
    };
    assert_eq!(map_room(&mut e, right).unwrap().added, ["frame"]);
    assert_eq!(e.project.surfaces[0].output, "right");
    assert!(e.undo());
    assert_eq!(all(&mut e).unwrap().added, ["door", "frame"]);
    assert!(e.undo());
    assert!(e.project.surfaces.is_empty());
}

#[test]
fn a_refusal_says_why_and_changes_nothing() {
    let mut e = scanned(&[]);
    assert_eq!(all(&mut e).unwrap_err(), NOTHING);

    e.scans.put(scan_of("left", &[DOOR, FRAME]));
    let nobody = ["kettle".to_string()];
    let ask = Ask {
        projector: Some("left"),
        leave_out: &nobody,
        guard: true,
    };
    let why = map_room(&mut e, ask).unwrap_err();
    assert!(
        why.contains("kettle") && why.contains("Door, Frame"),
        "{why}"
    );
    let elsewhere = |p| Ask {
        projector: Some(p),
        leave_out: &[],
        guard: true,
    };
    let why = map_room(&mut e, elsewhere("right")).unwrap_err();
    assert!(why.contains("no scan yet"), "{why}");
    assert!(map_room(&mut e, elsewhere("attic")).is_err());

    e.scans.switch_found("left", 0, false);
    e.scans.switch_found("left", 1, false);
    assert_eq!(all(&mut e).unwrap_err(), ALL_OFF);
    e.scans.switch_found("left", 0, true);
    e.show_mode = true;
    assert_eq!(all(&mut e).unwrap_err(), LIVE);
    e.show_mode = false;
    assert!(e.project.surfaces.is_empty());
    assert_eq!(e.history.undo_len(), 0);
}

#[test]
fn leaving_out_by_name_and_a_new_scan_forgetting_the_switches() {
    let mut e = scanned(&[DOOR, FRAME]);
    let out = ["door".to_string()];
    let ask = Ask {
        projector: None,
        leave_out: &out,
        guard: true,
    };
    let done = map_room(&mut e, ask).unwrap();
    assert_eq!(
        (done.added.as_slice(), done.tally.off),
        (&["frame".to_string()][..], 1)
    );
    assert!(e.undo());

    e.scans.switch_found("left", 0, false);
    assert!(!places(&e, "left")[0].on());
    e.scans.put(scan_of("left", &[FRAME, DOOR]));
    assert!(places(&e, "left").iter().all(Place::on));
}

#[test]
fn a_round_place_shows_only_inside_its_outline() {
    let mut e = scanned(&[]);
    let mut scan = scan_of("left", &[FRAME]);
    scan.found[0].kind = SuggestionKind::Circle;
    scan.found[0].points = (0..24)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 24.0;
            Vec2::new(100.0 + 40.0 * a.cos(), 90.0 + 40.0 * a.sin())
        })
        .collect();
    e.scans.put(scan);
    all(&mut e).unwrap();
    assert_eq!(e.project.surfaces[0].masks.len(), 1);
    assert_eq!(all(&mut e).unwrap_err(), ALL_IN_SHOW);
}

#[test]
fn the_smallest_place_under_a_point_is_the_one_meant() {
    let e = scanned(&[DOOR, PANEL]);
    let now = places(&e, "left");
    let at = |x: f64, y: f64| place_at(&now, Vec2::new(x / 320.0, y / 180.0)).map(|p| p.index);
    assert_eq!(at(230.0, 80.0), Some(1));
    assert_eq!(at(230.0, 150.0), Some(0));
    assert_eq!(at(10.0, 10.0), None);
}

#[test]
fn a_surface_the_last_scan_left_behind_is_named_and_not_touched() {
    let mut e = scanned(&[DOOR]);
    all(&mut e).unwrap();
    e.project.surfaces[0].leave_behind();
    let stays = e.project.surfaces[0].clone();
    assert_eq!(left_behind(&e.project, "left"), ["door"]);
    e.scans.put(scan_of("left", &[FRAME]));
    let done = all(&mut e).unwrap();
    assert_eq!(done.left_behind, ["door"]);
    assert!(done.said().contains("door still stands"));
    assert_eq!(e.project.surface("door"), Some(&stays));
}

#[test]
fn the_command_does_the_same() {
    use lumap_core::command::{Actor, Command, CommandEnvelope};
    let mut e = scanned(&[DOOR, FRAME]);
    let map = Command::MapRoom {
        projector: None,
        leave_out: vec!["Frame".into()],
    };
    let run = |e: &mut Editor| e.dispatch(CommandEnvelope::new(Actor::Lab, map.clone()), 0.0);
    let said = run(&mut e).unwrap().message.unwrap();
    assert!(
        said.starts_with("Mapped the room: 1 surface added."),
        "{said}"
    );
    assert_eq!(names(&e), ["door"]);
    assert_eq!(e.history.undo_label(), Some(STEP));
    e.show_mode = true;
    assert!(run(&mut e).unwrap_err().contains("Leave show mode"));
}
