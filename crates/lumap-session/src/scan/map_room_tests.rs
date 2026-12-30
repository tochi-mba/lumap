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

#[test]
fn wall_minus_child_punches_hole_and_leaves_zero_accidental_overlaps() {
    let wall = ("Wall", [10.0, 10.0, 300.0, 160.0]);
    let panel = ("Panel", [40.0, 40.0, 60.0, 80.0]);
    let tv = ("Box TV", [180.0, 40.0, 80.0, 50.0]);
    let mut e = scanned(&[wall, panel, tv]);
    all(&mut e).unwrap();

    let wall_s = e.project.surface("wall").unwrap();
    assert_eq!(wall_s.masks.iter().filter(|m| m.subtract).count(), 2);
    let links = e.project.cut_by_of("wall");
    assert_eq!(links.len(), 2);
    let panel_link = links.iter().find(|l| l.child == "panel").unwrap();
    assert_eq!(panel_link.when_hidden, CutWhenHidden::FillWall);
    let tv_link = links.iter().find(|l| l.child == "box-tv").unwrap();
    assert_eq!(tv_link.when_hidden, CutWhenHidden::StayDark);

    // Overlap check on the resulting parent/child tree in projector px finds zero accidental
    // double-lit pixels.
    let faces: Vec<(String, Vec<Vec2>, Option<String>, f64)> = e
        .project
        .surfaces
        .iter()
        .map(|s| {
            let WarpKind::Quad(q) = &s.warp else {
                panic!("quad expected");
            };
            let px = q
                .corners
                .iter()
                .map(|c| Vec2::new(c.x * 320.0, c.y * 180.0))
                .collect();
            let parent = (s.id != "wall").then(|| "wall".to_string());
            (s.id.clone(), px, parent, 0.9)
        })
        .collect();
    let report = lumap_vision::room_model::cuts::find_accidental_overlaps(&faces, 320, 180);
    assert_eq!(report.double_lit_pixels, 0);
}

#[test]
fn hiding_child_honors_stay_dark_and_fill_wall() {
    let wall = ("Wall", [10.0, 10.0, 300.0, 160.0]);
    let panel = ("Panel", [40.0, 40.0, 60.0, 80.0]);
    let tv = ("Box TV", [180.0, 40.0, 80.0, 50.0]);
    let mut e = scanned(&[wall, panel, tv]);
    all(&mut e).unwrap();
    let holes = |e: &Editor| {
        e.project
            .surface("wall")
            .unwrap()
            .masks
            .iter()
            .filter(|m| m.subtract)
            .count()
    };
    assert_eq!(holes(&e), 2);

    // Hiding a FillWall panel removes its cutout so the wall fills back in.
    assert!(set_child_visible(&mut e, "panel", false));
    assert!(!e.project.surface("panel").unwrap().visible);
    assert_eq!(holes(&e), 1);
    assert!(set_child_visible(&mut e, "panel", true));
    assert_eq!(holes(&e), 2);

    // Hiding a StayDark object keeps its cutout dark.
    assert!(set_child_visible(&mut e, "box-tv", false));
    assert!(!e.project.surface("box-tv").unwrap().visible);
    assert_eq!(holes(&e), 2);
}

#[test]
fn deleting_child_fills_wall_back_in_and_undo_restores_both() {
    let wall = ("Wall", [10.0, 10.0, 300.0, 160.0]);
    let panel = ("Panel", [40.0, 40.0, 60.0, 80.0]);
    let tv = ("Box TV", [180.0, 40.0, 80.0, 50.0]);
    let mut e = scanned(&[wall, panel, tv]);
    all(&mut e).unwrap();
    let holes = |e: &Editor| {
        e.project
            .surface("wall")
            .unwrap()
            .masks
            .iter()
            .filter(|m| m.subtract)
            .count()
    };
    assert_eq!(holes(&e), 2);

    assert!(delete_child_filling_wall(&mut e, "box-tv"));
    assert!(e.project.surface("box-tv").is_none());
    assert_eq!(holes(&e), 1);
    assert_eq!(e.project.cut_by_of("wall").len(), 1);

    assert!(e.undo());
    assert!(e.project.surface("box-tv").is_some());
    assert_eq!(holes(&e), 2);
    assert_eq!(e.project.cut_by_of("wall").len(), 2);
}

#[test]
fn dark_tv_obstacle_inside_wall_gets_automatic_cutout_hole() {
    let wall = ("Wall", [10.0, 10.0, 300.0, 160.0]);
    let mut scan = scan_of("left", &[wall]);
    scan.photo = lumap_vision::Rgba::from_fn(320, 180, |x, y| {
        if (180..240).contains(&x) && (50..90).contains(&y) {
            [8, 8, 8, 255]
        } else {
            [200, 200, 200, 255]
        }
    });
    let mut project = demo_project();
    project.surfaces.clear();
    let mut e = Editor::new(project, None);
    e.scans.put(scan);
    all(&mut e).unwrap();

    let wall_s = e.project.surface("wall").unwrap();
    let hole_masks: Vec<_> = wall_s.masks.iter().filter(|m| m.subtract).collect();
    assert_eq!(hole_masks.len(), 1);
    let WarpKind::Quad(wq) = &wall_s.warp else {
        panic!("quad expected");
    };
    let h = wq.homography().unwrap();
    let tv_local = h.unmap(Vec2::new(210.0 / 320.0, 70.0 / 180.0)).unwrap();
    let wall_local = h.unmap(Vec2::new(40.0 / 320.0, 26.0 / 180.0)).unwrap();
    assert!(hole_masks[0].contains(tv_local));
    assert!(!hole_masks[0].contains(wall_local));
}

#[test]
fn software_renderer_shows_zero_overlap_and_honors_stay_dark_vs_fill_wall() {
    use lumap_core::project::Source;
    use lumap_render::scene::{Scene, DEFAULT_MESH_DENSITY};
    use lumap_render::software;
    use lumap_sources::SourceSet;

    let wall = ("Wall", [10.0, 10.0, 300.0, 160.0]);
    let panel = ("Panel", [40.0, 40.0, 60.0, 80.0]);
    let tv = ("Box TV", [180.0, 40.0, 80.0, 50.0]);
    let mut e = scanned(&[wall, panel, tv]);
    e.project.sources.clear();
    e.project.sources.push(Source {
        id: "white".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    e.project.outputs[0].width = 320;
    e.project.outputs[0].height = 180;
    e.project.outputs[0].color.gamma = 1.0;
    e.project.outputs[0].blend = lumap_core::blend::EdgeBlend::none();
    all(&mut e).unwrap();

    let render = |proj: &Project| {
        let (mut sources, errs) = SourceSet::open(proj, std::path::Path::new("."));
        assert!(errs.is_empty(), "{errs:?}");
        sources.poll();
        let scene = Scene::build(proj, "left", &sources, DEFAULT_MESH_DENSITY).unwrap();
        software::render_at(&scene, 320, 180)
    };

    // Hide both children: FillWall panel lights up white, StayDark TV stays dark.
    assert!(set_child_visible(&mut e, "panel", false));
    assert!(set_child_visible(&mut e, "box-tv", false));
    let img = render(&e.project);
    let panel_px = img.get_pixel(70, 80)[0];
    let tv_px = img.get_pixel(220, 65)[0];
    let wall_px = img.get_pixel(140, 130)[0];
    assert!(wall_px > 200, "wall lit: {wall_px}");
    assert!(panel_px > 200, "FillWall panel fills in: {panel_px}");
    assert!(tv_px < 20, "StayDark TV stays dark: {tv_px}");

    // Show panel again: with wall rendered alone, zero wall light leaks into either child, and
    // under 0.2% of visible wall pixels outside both holes are unlit.
    assert!(set_child_visible(&mut e, "panel", true));
    let mut wall_only = e.project.clone();
    wall_only.surfaces.retain(|s| s.id == "wall");
    let only = render(&wall_only);
    assert!(only.get_pixel(70, 80)[0] < 20, "no wall leak under panel");
    assert!(only.get_pixel(220, 65)[0] < 20, "no wall leak under TV");
    let mut visible_wall = 0usize;
    let mut unlit_wall = 0usize;
    for y in 14..166u32 {
        for x in 14..306u32 {
            let in_panel = (36..104).contains(&x) && (36..124).contains(&y);
            let in_tv = (176..264).contains(&x) && (36..94).contains(&y);
            if in_panel || in_tv {
                continue;
            }
            visible_wall += 1;
            if only.get_pixel(x, y)[0] < 200 {
                unlit_wall += 1;
            }
        }
    }
    let unlit_share = unlit_wall as f64 / visible_wall.max(1) as f64;
    assert!(
        unlit_share < 0.002,
        "unlit wall share {unlit_share:.5} ({unlit_wall}/{visible_wall})"
    );
}

#[test]
fn collapsed_decode_scan_offers_no_places_and_refuses_map_room() {
    let mut scan = scan_of("left", &[DOOR, FRAME]);
    scan.stats.valid_fraction = 0.036;
    let mut project = demo_project();
    project.surfaces.clear();
    let mut e = Editor::new(project, None);
    e.scans.put(scan);

    assert!(places(&e, "left").is_empty());
    assert_eq!(all(&mut e).unwrap_err(), NOTHING);
    assert!(e.project.surfaces.is_empty());
}

#[test]
fn real_scan_maps_room_model_faces_when_found_is_empty() {
    use lumap_vision::room_model::{build_model, CandidateFace, EdgeHint, FaceCurve};

    let dir = tempfile::tempdir().unwrap();
    let mut scan = scan_of("left", &[]);
    scan.folder = dir.path().to_path_buf();
    scan.stats.valid_fraction = 0.72;
    let photo = scan.camera_photo();
    scan.save(&photo).unwrap();

    let lamp_pts: Vec<Vec2> = (0..12)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 12.0;
            Vec2::new(220.0 + 24.0 * a.cos(), 90.0 + 24.0 * a.sin())
        })
        .collect();
    let model = build_model(
        &crate::scan::store::room_model_io::scan_id("left", &scan.stats),
        None,
        vec![
            CandidateFace {
                id: Some("wall".into()),
                outline: vec![
                    Vec2::new(10.0, 10.0),
                    Vec2::new(310.0, 10.0),
                    Vec2::new(310.0, 170.0),
                    Vec2::new(10.0, 170.0),
                ],
                curve: None,
                kind: "wall".into(),
                name: "Wall".into(),
                name_from: "finder".into(),
                size: None,
                sure: 0.95,
                plane_fit: None,
                edge_hints: vec![
                    EdgeHint {
                        seen: 0.9,
                        ..EdgeHint::default()
                    };
                    4
                ],
            },
            CandidateFace {
                id: Some("lamp".into()),
                outline: lamp_pts,
                curve: Some(FaceCurve {
                    kind: "circle".into(),
                    center: [220.0, 90.0],
                    radii: [24.0, 24.0],
                    angle: 0.0,
                    control_points: Vec::new(),
                }),
                kind: "lamp".into(),
                name: "Lamp".into(),
                name_from: "finder".into(),
                size: None,
                sure: 0.9,
                plane_fit: None,
                edge_hints: vec![
                    EdgeHint {
                        seen: 0.9,
                        ..EdgeHint::default()
                    };
                    12
                ],
            },
        ],
    );
    crate::scan::store::room_model_io::save_room_model(dir.path(), &model).unwrap();

    let mut loaded = ScanData::load("left", dir.path()).unwrap();
    loaded.found.clear();
    let mut project = demo_project();
    project.surfaces.clear();
    let mut e = Editor::new(project, None);
    e.scans.put(loaded);

    assert_eq!(places(&e, "left").len(), 2);
    let mapped = all(&mut e).unwrap();
    assert_eq!(mapped.added, ["wall", "lamp"]);
    assert!(e.undo());

    let skip = ["Lamp".to_string()];
    let partial = map_room(
        &mut e,
        Ask {
            projector: None,
            leave_out: &skip,
            guard: true,
        },
    )
    .unwrap();
    assert_eq!(partial.added, ["wall"]);
}
