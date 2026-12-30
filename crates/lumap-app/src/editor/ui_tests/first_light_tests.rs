//! First light through the real UI: from the welcome page to something on the wall and a saved
//! show in at most six presses, and every way out of it.

#![allow(clippy::unwrap_used)]

use super::every_control_tests::{audit_screen, collect_controls};
use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::panels::first_light::fit::CORNERS;
use crate::editor::panels::first_light::words::{
    BACK, CHANGE_THINGS, ELSEWHERE, GO_ON, HELP, KEEP, LOOK_AGAIN, NOT_NOW, NO_CAMERA,
    PICK_ANOTHER, PLAY_NOW, START,
};
use lumap_core::project::Project;
use lumap_session::first_light::{name, wear, Page};
use lumap_session::scan::rematch::fixture::{wall_scan, Thing, PROJECTOR};
use lumap_sources::live_input::camera::{FakeCamera, FakeRig};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Painted white, so the plaster's grain does not show on it: what can be picked is found in the
/// photo when the saved scan is read again, and a grainy brown door is no one flat colour there.
const DOOR: Thing = Thing {
    name: "door",
    kind: "door",
    at: [20.0, 15.0, 50.0, 75.0],
    colour: [255, 255, 255],
};
const LOOK: &str = "Look at my wall";
const YES: &str = "Yes, it glows";
const NOBODY: &str = "I have no projector here";
const OPEN: &str = PLAY_NOW;

/// This window's display and `beamers` projectors of the size the made-up scans have.
fn displays(beamers: usize) -> Vec<MonitorInfo> {
    let mut all = monitors();
    all.truncate(1);
    for i in 0..beamers {
        all.push(MonitorInfo {
            name: format!("DISPLAY{}", i + 2),
            x: 1920 + 320 * i32::try_from(i).unwrap(),
            y: 0,
            width: PROJECTOR.0,
            height: PROJECTOR.1,
            scale: 1.0,
        });
    }
    all
}

/// The welcome page of a computer lumap was never used on.
fn welcome(size: [f32; 2], beamers: usize, camera: bool) -> Harness<'static, LumapApp> {
    let mut app = app(Editor::new(demo_project(), None));
    app.monitors = displays(beamers);
    let cameras: Vec<FakeCamera> = camera
        .then(|| FakeCamera::solid("First light (ui test)", 64, 36, [40, 40, 40, 255]))
        .into_iter()
        .collect();
    app.camera = listed(CameraHub::new(Arc::new(FakeRig::new(cameras)) as Arc<_>));
    app.settings = crate::settings::Settings::default();
    app.settings.prove_camera = false;
    app.settings.scan_closeups = false;
    app.panels.saved_mappings.clear();
    app.panels.home = true;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::from(size))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(4);
    h
}

const WINDOW: [f32; 2] = [1280.0, 760.0];

fn page(h: &Harness<'static, LumapApp>) -> Option<Page> {
    let run = h.state().panels.first_light.as_ref();
    run.map(|r| r.machine.page())
}

fn has(h: &Harness<'static, LumapApp>, name: &str) -> bool {
    h.query_by_label(name).is_some()
}

/// The camera has seen every stripe: the look that runs lands, with a door on the wall.
fn land(h: &mut Harness<'static, LumapApp>) {
    let dir = tempfile::tempdir().unwrap();
    let scan = wall_scan("projector-1", dir.path().join("new"), &[DOOR], Vec2::ZERO);
    let session = h.state_mut().scan.as_mut().unwrap();
    session.land_for_test(scan).unwrap();
    let asked = Instant::now();
    while page(h) == Some(Page::Looking) {
        assert!(asked.elapsed() < Duration::from_mins(1), "it never came");
        // What it found is shown for some seconds; nobody waits for that here.
        h.state_mut().editor.reveal = None;
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    // Saving the show moves its scan beside it, which is then read again on a thread.
    h.run_steps(1);
    while h.state().editor.scans.any_loading() {
        assert!(asked.elapsed() < Duration::from_mins(1), "it never came");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(3);
}

fn wall_shows(h: &Harness<'static, LumapApp>, wall: &str) -> String {
    let surface = h.state().editor.project.surface(wall).unwrap();
    assert!(surface.visible);
    surface.source.clone()
}

#[test]
fn from_the_welcome_page_to_a_saved_show_in_six_presses() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, true);
    assert!(h
        .query_by_label_contains("The light goes on Display 2")
        .is_some());
    let mut presses = 0;
    let mut press = |h: &mut Harness<'static, LumapApp>, label: &str| {
        click(h, label);
        presses += 1;
    };

    press(&mut h, START);
    assert_eq!(page(&h), Some(Page::Glow));
    assert!(has(&h, "lumap put a warm light on Display 2."));
    assert_eq!(h.state().editor.open_outputs, ["projector-1"]);
    assert_eq!(wall_shows(&h, "projector-1-wall"), "warm-light");

    press(&mut h, YES);
    press(&mut h, LOOK);
    assert_eq!(page(&h), Some(Page::Looking));
    assert!(!h.state().panels.scan_sheet, "one page, no sheet over it");
    land(&mut h);

    // Something plays from the first moment, and is in a file already.
    assert_eq!(page(&h), Some(Page::Pick));
    assert_eq!(wall_shows(&h, "projector-1-wall"), "look-northern-lights");
    let file = h.state().editor.path.clone().unwrap();
    assert!(file.is_file());
    assert!(name::of(&file).starts_with(name::ROOM), "{file:?}");
    assert_eq!(h.state().settings.first_light.as_ref(), Some(&file));

    press(&mut h, "Campfire");
    assert_eq!(wall_shows(&h, "projector-1-wall"), "look-campfire");
    press(&mut h, KEEP);
    assert_eq!(page(&h), Some(Page::Kept));
    assert!(has(&h, PLAY_NOW) && has(&h, CHANGE_THINGS) && has(&h, PICK_ANOTHER));
    assert!(h.query_by_label_contains(&name::of(&file)).is_some());
    let saved = Project::load(&file).unwrap();
    assert_eq!(
        saved.surface("projector-1-wall").unwrap().source,
        "look-campfire"
    );
    assert_eq!(saved.name, name::of(&file));
    assert_eq!(
        h.state().settings.first_light,
        None,
        "nothing is left to do"
    );

    press(&mut h, OPEN);
    assert!(presses <= 6, "{presses} presses");
    let app = h.state();
    assert!(app.panels.first_light.is_none() && !app.panels.home);
    assert_eq!(app.editor.path.as_ref(), Some(&file));
    assert_eq!(
        app.editor.open_outputs,
        ["projector-1"],
        "the wall stays lit"
    );
    assert!(!app.editor.dirty);
}

#[test]
fn a_thing_on_the_wall_can_be_picked_in_place_of_all_of_it() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, true);
    for label in [START, YES, LOOK] {
        click(&mut h, label);
    }
    land(&mut h);
    let found = wear::things(&h.state().editor);
    click(&mut h, &found.first().unwrap().name);
    let p = &h.state().editor.project;
    assert!(!p.surface("projector-1-wall").unwrap().visible);
    let door = p.surfaces.iter().find(|s| s.visible).unwrap();
    assert_eq!(door.source, "look-northern-lights");
    click(&mut h, "The whole wall");
    let p = &h.state().editor.project;
    assert_eq!(p.surfaces.len(), 1, "what it made for the door is gone");
    assert!(p.surfaces[0].visible);
}

#[test]
fn enter_alone_goes_the_whole_way() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, false);
    click(&mut h, START);
    for want in [Page::Look, Page::Fit, Page::Pick, Page::Kept] {
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(page(&h), Some(want));
    }
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(page(&h), None);
}

#[test]
fn without_a_projector_it_plays_on_the_practice_wall_and_a_projector_that_comes_is_offered() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 0, false);
    assert!(h.query_by_label_contains("go on without one").is_some());
    click(&mut h, START);
    assert_eq!(page(&h), Some(Page::Plug));
    assert!(h.query_by_label_contains("choose Extend").is_some());
    click(&mut h, NOBODY);
    assert_eq!(page(&h), Some(Page::Pick));
    assert!(
        h.state().editor.open_outputs.is_empty(),
        "nothing on this screen"
    );
    assert!(h.state().editor.path.is_some());

    h.state_mut().take_displays(displays(1));
    settle(&mut h);
    click(&mut h, "Light up Display 2");
    assert_eq!(page(&h), Some(Page::Glow));
    assert_eq!(h.state().editor.open_outputs, ["projector-1"]);
}

#[test]
fn a_projector_that_is_plugged_in_goes_on_by_itself_and_one_that_goes_is_waited_for() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 0, false);
    click(&mut h, START);
    h.state_mut().take_displays(displays(1));
    settle(&mut h);
    assert_eq!(page(&h), Some(Page::Glow), "nothing was pressed");
    h.state_mut().take_displays(displays(0));
    settle(&mut h);
    assert!(has(&h, "The projector is gone"));
    h.state_mut().take_displays(displays(1));
    settle(&mut h);
    assert_eq!(page(&h), Some(Page::Glow));
}

#[test]
fn with_two_projectors_it_asks_which_and_can_take_both() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 2, false);
    assert!(h.query_by_label_contains("You say which display").is_some());
    click(&mut h, START);
    assert_eq!(page(&h), Some(Page::Which));
    assert!(
        h.state().editor.open_outputs.is_empty(),
        "no light before an answer"
    );
    click(&mut h, "Display 3 · 320×180");
    let placed = h.state().editor.project.outputs[0].placement.clone();
    assert_eq!(placed.unwrap().monitor, "DISPLAY3");
    click(&mut h, BACK);
    click(&mut h, "They are all projectors");
    assert_eq!(h.state().editor.open_outputs.len(), 2);
    assert!(has(
        &h,
        "lumap put a warm light on Display 2 and Display 3."
    ));
}

#[test]
fn no_light_says_what_to_try_and_offers_the_other_display() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, false);
    click(&mut h, START);
    click(&mut h, "No light on my wall");
    assert!(h.query_by_label_contains("Press Source on it").is_some());
    assert!(!has(&h, "Try another display"), "there is no other");
    h.state_mut().take_displays(displays(2));
    settle(&mut h);
    click(&mut h, "Try another display");
    assert_eq!(page(&h), Some(Page::Which));
}

#[test]
fn without_a_camera_the_corners_are_dragged_and_the_light_follows() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, false);
    click(&mut h, START);
    click(&mut h, YES);
    assert!(h
        .query_by_label_contains("There is no camera yet")
        .is_some());
    assert!(!has(&h, LOOK));
    click(&mut h, NO_CAMERA);
    assert_eq!(page(&h), Some(Page::Fit));
    let corner = |h: &Harness<'static, LumapApp>| {
        let wall = h
            .state()
            .editor
            .project
            .surface("projector-1-wall")
            .unwrap();
        match &wall.warp {
            WarpKind::Quad(q) => q.corners[0],
            WarpKind::Bezier(_) => panic!("four corners"),
        }
    };
    let at = h.get_by_label(CORNERS[0]).rect().center();
    drag(&mut h, at, at + egui::vec2(60.0, 30.0));
    let dragged = corner(&h);
    assert!(dragged.x > 0.02 && dragged.y > 0.02, "{dragged:?}");
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    assert!(corner(&h).x > dragged.x, "the arrow keys go on from there");
    click(&mut h, "It fits");
    assert_eq!(page(&h), Some(Page::Pick));
    assert!(corner(&h).x > dragged.x, "what plays keeps the corners");
}

#[test]
fn a_blind_camera_says_what_to_do_and_a_look_that_fails_can_be_tried_again() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, true);
    for label in [START, YES, LOOK] {
        click(&mut h, label);
    }
    let advice = vec!["Turn it a little to the left.".to_string()];
    let look = h.state_mut().scan.as_mut().unwrap();
    look.set_adjust_for_test(advice);
    h.run_steps(2);
    assert!(h.query_by_label_contains("a little to the left").is_some());
    assert!(has(&h, "Good enough"));
    let look = h.state_mut().scan.as_mut().unwrap();
    look.set_blind_for_test();
    h.run_steps(2);
    assert!(has(&h, "Turn the camera a little"));
    assert!(!has(&h, "Good enough"), "it sees nothing");
    click(&mut h, BACK);
    assert_eq!(page(&h), Some(Page::Look));
    assert!(h.state().scan_session().is_none(), "the wall is given back");

    click(&mut h, LOOK);
    h.state_mut().panels.error = Some("The camera was unplugged.".into());
    settle(&mut h);
    assert_eq!(page(&h), Some(Page::Failed));
    assert!(has(&h, "The camera was unplugged."));
    click(&mut h, LOOK_AGAIN);
    assert_eq!(page(&h), Some(Page::Looking));
    h.state_mut().panels.sees.ask =
        Some(crate::editor::panels::steps::sees::SeesAsk::Unseen(vec![
            "projector-1".into(),
        ]));
    settle(&mut h);
    assert_eq!(page(&h), Some(Page::NotSeen));
    click(&mut h, NO_CAMERA);
    assert_eq!(page(&h), Some(Page::Fit));
}

#[test]
fn not_now_and_escape_leave_everything_as_it_was() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, false);
    click(&mut h, START);
    click(&mut h, NOT_NOW);
    let app = h.state();
    assert!(app.panels.first_light.is_none() && app.panels.home);
    assert!(app.editor.open_outputs.is_empty(), "the wall is dark");
    assert_eq!(app.editor.project.name, "Two projector demo");
    assert!(!app.editor.dirty && app.settings.first_light.is_none());

    click(&mut h, START);
    click(&mut h, YES);
    click(&mut h, HELP);
    assert!(has(&h, "Read more in the guide"));
    for want in [Some(Page::Look), Some(Page::Glow), None] {
        h.key_press(Key::Escape);
        h.run_steps(4);
        assert_eq!(page(&h), want);
        assert!(!has(&h, "Read more in the guide"));
    }
    click(&mut h, START);
    h.key_press(Key::F1);
    settle(&mut h);
    assert!(
        has(&h, "Read more in the guide"),
        "F1 works while a button has the keyboard"
    );
    click(&mut h, NOT_NOW);
    assert!(h.state().panels.home);
}

#[test]
fn closed_in_the_middle_it_is_offered_again_and_goes_on_with_what_plays() {
    let _settings = settings_guard();
    let mut h = welcome(WINDOW, 1, false);
    for label in [START, YES, NO_CAMERA, "It fits", "Campfire"] {
        click(&mut h, label);
    }
    let file = h.state().editor.path.clone().unwrap();
    let left = h.state().settings.first_light.clone();
    drop(h);

    let mut h = welcome(WINDOW, 1, false);
    h.state_mut().settings.first_light = left;
    settle(&mut h);
    assert!(h.query_by_label_contains(&name::of(&file)).is_some());
    click(&mut h, GO_ON);
    assert_eq!(page(&h), Some(Page::Pick));
    let run = h.state().panels.first_light.as_ref().unwrap();
    let playing = run.machine.pieces()[run.machine.playing()];
    assert_eq!(playing.name(), "Campfire");
    assert_eq!(h.state().editor.open_outputs, ["projector-1"]);
    click(&mut h, NOT_NOW);
    assert!(h.state().panels.home);
    assert_eq!(h.state().editor.path.as_ref(), Some(&file), "it is kept");
    assert_eq!(h.state().settings.first_light, None);
}

#[test]
fn a_second_show_of_one_day_gets_a_name_of_its_own() {
    let _settings = settings_guard();
    let mut files = Vec::new();
    for _ in 0..2 {
        let mut h = welcome(WINDOW, 0, false);
        for label in [START, NOBODY, KEEP, OPEN] {
            click(&mut h, label);
        }
        files.push(h.state().editor.path.clone().unwrap());
        assert!(h.state().wall_sim.open, "the practice wall stays in sight");
    }
    assert_ne!(files[0], files[1]);
    assert!(files.iter().all(|f| f.is_file()));
}

#[test]
fn a_show_that_cannot_be_saved_goes_on_playing_and_offers_another_folder() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = welcome(WINDOW, 0, false);
    click(&mut h, START);
    click(&mut h, NOBODY);
    let run = h.state_mut().panels.first_light.as_mut().unwrap();
    run.machine.not_saved("The disk is full.");
    settle(&mut h);
    assert!(has(&h, "The disk is full."));
    let file = dir.path().join("Attic.lumap.toml");
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        save: Some(file.clone()),
        ..FakeDialogs::default()
    });
    click(&mut h, ELSEWHERE);
    assert_eq!(page(&h), Some(Page::Kept));
    assert_eq!(Project::load(&file).unwrap().name, "Attic");
}

#[test]
fn somebody_with_shows_is_not_pushed_and_finds_it_again() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("gala.lumap.toml");
    demo_project().save(&show).unwrap();
    let mut h = welcome(WINDOW, 1, false);
    h.state_mut().settings.recent = vec![show];
    // What exists on the disk is looked at again every two seconds, or when the list changes.
    settle(&mut h);
    assert!(!has(&h, crate::editor::panels::first_light::card::TITLE));
    assert!(has(&h, START), "a plain row still has it");
    // Unsaved work is asked about before a new show takes its place.
    h.state_mut().panels.home = false;
    h.state_mut().editor.dirty = true;
    settle(&mut h);
    click(&mut h, "Menu");
    click(&mut h, START);
    assert_eq!(h.state().editor.pending, Some(Pending::FirstLight));
    assert_eq!(page(&h), None);
    click(&mut h, "Start without saving");
    assert_eq!(page(&h), Some(Page::Glow));
}

#[test]
fn every_page_fits_the_smallest_window_and_every_control_has_a_name() {
    let _settings = settings_guard();
    for size in [[800.0, 500.0], WINDOW] {
        let mut h = welcome(size, 1, false);
        click(&mut h, START);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        for next in [YES, NO_CAMERA, "It fits", KEEP, OPEN] {
            let on = page(&h).unwrap();
            let controls = collect_controls(&h);
            let found = audit_screen(&format!("{on:?}"), &controls, &[]);
            assert!(found.is_empty(), "{found:#?}");
            for c in &controls {
                assert!(window.contains_rect(c.rect), "{on:?} at {size:?}: {c:?}");
            }
            let main = h.get_by_label(next).rect();
            assert!(main.height() >= 44.0, "{on:?}: {main:?}");
            click(&mut h, next);
        }
    }
}

#[test]
fn recent_show_asks_put_it_on_the_wall_and_respects_no_projector() {
    use crate::editor::panels::output_pill::{
        LOOK_AGAIN, NO_PROJECTOR_PLUGGED_IN, OFFER_NOT_NOW, PUT_ON_WALL_TITLE, YES_LIGHT_WALL,
    };
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let birthday = dir.path().join("Birthday.lumap.toml");
    demo_project().save(&birthday).unwrap();

    // With a projector connected, clicking a recent show asks before lighting the wall.
    let mut h = welcome(WINDOW, 1, false);
    h.state_mut().settings.recent = vec![birthday];
    settle(&mut h);
    click(&mut h, "Birthday.lumap.toml");
    assert!(has(&h, PUT_ON_WALL_TITLE));
    assert!(has(&h, YES_LIGHT_WALL));
    assert!(has(&h, OFFER_NOT_NOW));
    // "Not now" opens without lighting outputs and is remembered for this sitting.
    click(&mut h, OFFER_NOT_NOW);
    assert!(h.state().editor.open_outputs.is_empty());
    h.state_mut().panels.home = true;
    settle(&mut h);
    click(&mut h, "Birthday.lumap.toml");
    assert!(!has(&h, PUT_ON_WALL_TITLE));

    // With no external projector, it says so and offers Look again instead of lighting this screen.
    let gala = dir.path().join("Gala.lumap.toml");
    demo_project().save(&gala).unwrap();
    let mut h2 = welcome(WINDOW, 0, false);
    h2.state_mut().settings.recent = vec![gala];
    settle(&mut h2);
    click(&mut h2, "Gala.lumap.toml");
    assert!(has(&h2, PUT_ON_WALL_TITLE));
    assert!(has(&h2, NO_PROJECTOR_PLUGGED_IN));
    assert!(has(&h2, LOOK_AGAIN));
    assert!(!has(&h2, YES_LIGHT_WALL));
}

#[test]
fn scan_my_room_on_empty_show_asks_for_a_projector_and_camera_card_jumps_to_rig() {
    use crate::editor::canvas::CanvasView;
    use crate::editor::panels::shell::Workspace;
    use crate::editor::panels::Actions;

    let _settings = settings_guard();
    let mut app = app(Editor::new(Project::default(), None));
    let ctx = egui::Context::default();

    app.run_actions(
        Actions {
            quick_scan_room: true,
            ..Actions::default()
        },
        &ctx,
    );
    assert_eq!(app.panels.workspace, Workspace::Rig);
    assert!(app
        .panels
        .error
        .as_deref()
        .is_some_and(|e| e.contains("Add a projector in Rig")));

    app.panels.workspace = Workspace::Design;
    app.canvas.view = CanvasView::Stage;
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("lumap-open-camera-card"), true));
    app.run_actions(Actions::default(), &ctx);
    assert_eq!(app.panels.workspace, Workspace::Rig);
    assert_eq!(app.canvas.view, CanvasView::Projector);
    assert_eq!(
        ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("lumap-scroll-camera-card"))),
        Some(true)
    );
}
