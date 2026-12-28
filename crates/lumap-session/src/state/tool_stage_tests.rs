//! The tool stage without a window: what is up, what takes it off, and that the show, its undo
//! history and its windows are as they were afterwards.

use super::*;
use crate::state::wall_says::{wall_says, WallFix};
use crate::state::CameraFreeFix;
use lumap_core::command::{Command, CommandEnvelope};
use lumap_core::project::{demo_project, Overlay};

const GRID: ToolKind = ToolKind::Pattern(TestPattern::Grid);
const STRAIGHT: ToolKind = ToolKind::Card(Card::Straight);
const COLOURS: ToolKind = ToolKind::Card(Card::Colours);

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

/// The demo show with "Is it straight?" on projector left, whose window was closed before.
fn with_card() -> Editor {
    let mut e = editor();
    assert!(e.open_outputs.is_empty());
    assert!(e.enter_tool_stage("left", STRAIGHT));
    e
}

fn with_grid() -> Editor {
    let mut editor = editor();
    assert!(editor.enter_tool_stage("left", GRID));
    editor
}

fn other_picture() -> Arc<Frame> {
    Arc::new(Frame::solid(4, 4, [0, 0, 0, 255]))
}

#[test]
fn a_second_click_leaves_the_show_its_history_and_its_windows_as_they_were() {
    let mut e = editor();
    let (show, undo) = (e.project.clone(), e.history.undo_len());
    assert!(e.toggle_tool_stage("left", STRAIGHT));
    let (on, frame) = e.scan_pattern.clone().unwrap();
    let out = e.project.output("left").unwrap();
    assert_eq!(on, "left");
    assert_eq!((frame.width, frame.height), (out.width, out.height));
    assert_eq!(e.open_outputs, ["left"], "its window opens to show it");
    // Another tool takes its place in the same window, which still goes at the end.
    assert!(e.toggle_tool_stage("left", COLOURS));
    assert_eq!(e.tool_up().unwrap().kind, COLOURS);
    assert!(!e.toggle_tool_stage("left", COLOURS));
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());
    assert!(e.open_outputs.is_empty(), "and closes again");
    assert_eq!(e.project, show);
    assert_eq!(e.history.undo_len(), undo);
    assert!(!e.dirty);
}

/// The colour in the middle of the picture on the wall.
fn middle(e: &Editor) -> [u8; 4] {
    let (_, frame) = e.scan_pattern.as_ref().unwrap();
    frame.pixel(i64::from(frame.width / 2), i64::from(frame.height / 2))
}

const MIDDLE_MARK: [u8; 4] = [0, 220, 255, 255];

#[test]
fn a_card_on_one_surface_leaves_the_rest_black_and_follows_its_corners() {
    let mut e = editor();
    let corners = |x0: f64, y0: f64, x1: f64, y1: f64| {
        lumap_core::warp::WarpKind::Quad(lumap_core::warp::Quad {
            corners: [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                .map(|(x, y)| lumap_core::Vec2::new(x, y)),
        })
    };
    e.project.surface_mut("logo").unwrap().warp = corners(0.25, 0.25, 0.75, 0.75);
    e.project.surface_mut("logo").unwrap().masks.clear();
    let on = e.project.surface("logo").unwrap().output.clone();
    let show = e.project.clone();
    assert!(e.enter_tool_on_surface("logo", STRAIGHT));
    let place = format!("logo, on projector {on}");
    assert_eq!(e.tool_up().unwrap().place(), place);
    assert!(e.status.contains(&place), "{}", e.status);
    assert_eq!(e.project, show, "nothing is put into the show");
    let (_, frame) = e.scan_pattern.clone().unwrap();
    let (w, h) = (i64::from(frame.width), i64::from(frame.height));
    assert_eq!(middle(&e), MIDDLE_MARK);
    assert_eq!(frame.pixel(w / 8, h / 2), [0, 0, 0, 255], "beside it");
    assert_eq!(frame.pixel(w / 2, h / 8), [0, 0, 0, 255], "above it");
    // Its own white edge is where its corners are.
    assert!(frame.pixel(w / 4 + 1, h * 3 / 8)[0] > 200);

    // A corner that is dragged is followed once it rests, not at every step.
    let start = Instant::now();
    let after = |ms: u64| start + Duration::from_millis(ms);
    e.project.surface_mut("logo").unwrap().warp = corners(0.0, 0.0, 0.5, 0.5);
    e.tick_tool_stage(start, None);
    e.project.surface_mut("logo").unwrap().warp = corners(0.0, 0.0, 0.4, 0.4);
    e.tick_tool_stage(after(200), None);
    assert_eq!(middle(&e), MIDDLE_MARK, "still moving");
    e.tick_tool_stage(after(400), None);
    assert_eq!(middle(&e), [0, 0, 0, 255]);
    assert!(e.tool_stage_active(), "the new picture is the tool's too");

    // The next card goes on the same surface, and one whose surface is gone comes off.
    assert!(e.next_tool());
    let up = e.tool_up().unwrap();
    assert_eq!(up.kind, ToolKind::Card(Card::Sharp));
    assert_eq!(up.surface.as_deref(), Some("logo"));
    e.project.surfaces.retain(|s| s.id != "logo");
    e.tick_tool_stage(after(500), None);
    assert!(!e.tool_stage_active() && e.scan_pattern.is_none());
    assert!(!e.next_tool() && !e.enter_tool_on_surface("logo", STRAIGHT));
}

#[test]
fn a_card_is_drawn_at_the_size_of_its_window() {
    let mut e = with_card();
    let size = |e: &Editor| {
        let (_, f) = e.scan_pattern.as_ref().unwrap();
        (f.width, f.height)
    };
    e.tool_window("right", (640, 480));
    e.tool_window("left", (1280, 800));
    let start = Instant::now();
    e.tick_tool_stage(start, None);
    e.tick_tool_stage(start + Duration::from_secs(1), None);
    assert_eq!(size(&e), (1280, 800));
    // The next card in that window has the size at once.
    e.enter_tool_stage("left", COLOURS);
    assert_eq!(size(&e), (1280, 800));
}

#[test]
fn light_and_colour_cards_show_what_the_projectors_colours_do_and_the_others_do_not() {
    let brightest = |e: &Editor| {
        let (_, f) = e.scan_pattern.as_ref().unwrap();
        f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap()
    };
    let mut e = editor();
    e.project.output_mut("left").unwrap().color.brightness = 0.5;
    for (card, most) in [
        (Card::Straight, 255),
        (Card::Sharp, 255),
        (Card::DarkAndBright, 128),
        (Card::Colours, 128),
    ] {
        assert!(e.enter_tool_stage("left", ToolKind::Card(card)));
        assert_eq!(brightest(&e), most, "{card:?}");
    }
    // Turned up again while it is on the wall.
    let start = Instant::now();
    e.project.output_mut("left").unwrap().color.brightness = 1.0;
    e.tick_tool_stage(start, None);
    e.tick_tool_stage(start + Duration::from_secs(1), None);
    assert_eq!(brightest(&e), 255);
}

#[test]
fn a_window_that_was_open_stays_open_and_a_move_closes_only_the_tools_own() {
    let mut e = editor();
    e.open_outputs.push("right".into());
    e.enter_tool_stage("left", STRAIGHT);
    e.enter_tool_stage("right", STRAIGHT);
    assert_eq!(e.open_outputs, ["right"]);
    assert!(e.exit_tool_stage());
    assert_eq!(e.open_outputs, ["right"]);
}

#[test]
fn a_tool_is_up_only_while_its_own_picture_is_on_the_wall() {
    let mut e = with_card();
    e.scan_pattern = Some(("left".into(), other_picture()));
    assert!(!e.tool_stage_active());
    assert_eq!(e.stage_state().owner, WallOwner::Scan);
    assert!(!e.exit_tool_stage());
    assert!(e.scan_pattern.is_some(), "the scan keeps its picture");
}

#[test]
fn a_scan_under_way_and_a_live_show_refuse_a_tool() {
    let mut e = editor();
    let scan = other_picture();
    e.scan_pattern = Some(("left".into(), Arc::clone(&scan)));
    assert!(!e.enter_tool_stage("left", STRAIGHT));
    assert!(Arc::ptr_eq(&e.scan_pattern.as_ref().unwrap().1, &scan));
    e.scan_pattern = None;
    e.show_mode = true;
    assert!(!e.enter_tool_stage("left", STRAIGHT));
    assert!(e.scan_pattern.is_none());
}

#[test]
fn going_live_a_rig_pattern_and_aiming_a_camera_take_it_off() {
    let mut e = with_card();
    e.enter_show_mode();
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());

    let mut e = with_card();
    e.set_overlay("right", Some(Overlay::Crosshair));
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());

    let mut e = with_card();
    let open_before = e.open_outputs.clone();
    e.start_wall_aim(
        vec!["cam".into()],
        &["left".into()],
        open_before,
        Instant::now(),
    );
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());
    e.stop_wall_aim();
    assert!(e.open_outputs.is_empty(), "the tool's window is not kept");
}

#[test]
fn a_tool_is_not_called_a_scan_when_a_scan_is_asked_for() {
    let mut e = with_card();
    let asked = e.dispatch(CommandEnvelope::new(Actor::Palette, Command::ScanAll), 1.0);
    let refused = asked.err().unwrap_or_default();
    assert!(!refused.contains("already running"), "{refused}");
}

#[test]
fn escape_takes_the_tool_off_before_it_lets_go_of_the_selection() {
    use crate::state::Selection;
    let mut e = with_card();
    let chosen = Selection::Output("left".into());
    e.selection = chosen.clone();
    let now = Instant::now();
    assert!(!e.press_escape(now, Duration::from_secs(2)));
    assert!(!e.tool_stage_active());
    assert_eq!(e.selection, chosen);
    e.press_escape(now, Duration::from_secs(2));
    assert_eq!(e.selection, Selection::None);
}

#[test]
fn the_wall_line_names_the_tool_and_takes_it_off() {
    let mut e = with_card();
    // Neither reaches a tool, which is drawn over the show.
    e.project.master = 0.0;
    e.set_wall_held(true);
    let says = wall_says(&e, &[]);
    assert_eq!(
        says.line,
        "On the wall: \"Is it straight?\", on projector left."
    );
    assert_eq!(says.fix, Some(WallFix::TakeOffTool));
    let issues = e.camera_free_issues(&[], None, false);
    let codes: Vec<&str> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&"tool"), "{codes:?}");
    for wrong in ["camera_borrowing", "master_zero", "wall_held"] {
        assert!(!codes.contains(&wrong), "{codes:?}");
    }
    let tool = issues.iter().find(|i| i.code == "tool").unwrap();
    assert_eq!(tool.fix, CameraFreeFix::TakeOffTool);
    e.fix_wall(WallFix::TakeOffTool);
    assert!(!e.tool_stage_active());
}

#[test]
fn a_blackout_is_said_and_can_be_ended_with_the_tool_still_up() {
    let mut e = editor();
    e.project.blackout = true;
    e.enter_tool_stage("left", STRAIGHT);
    assert!(e.status.contains("Blackout is on"), "{}", e.status);
    let says = wall_says(&e, &[]);
    assert_eq!(
        says.whole(),
        "The wall is black. Blackout is on. \"Is it straight?\" is on projector left."
    );
    assert_eq!(says.fix, Some(WallFix::EndBlackout));
    assert_eq!(says.also, Some(WallFix::TakeOffTool));
    e.fix_wall(WallFix::EndBlackout);
    assert!(!e.project.blackout && e.tool_stage_active());
}

#[test]
fn it_comes_off_by_itself_when_nobody_is_there_and_says_so_once() {
    let mut e = with_card();
    let start = Instant::now();
    let minutes = |m: u64| start + Duration::from_mins(m);
    e.tick_tool_stage(start, None);
    // Somebody moves the mouse, then a phone asks for something: both start the wait again.
    e.tick_tool_stage(minutes(15), Some(minutes(15)));
    e.tick_tool_stage(minutes(34), None);
    assert!(e.tool_stage_active());
    let by = |actor| CommandEnvelope::new(actor, Command::ToggleBlackout);
    let _ = e.dispatch(by(Actor::PhoneRemote), 1.0);
    e.tick_tool_stage(minutes(34), None);
    e.tick_tool_stage(minutes(53), None);
    assert!(e.tool_stage_active());
    // A program is nobody.
    let _ = e.dispatch(by(Actor::Lab), 2.0);
    e.tick_tool_stage(minutes(54), None);
    assert!(!e.tool_stage_active());
    assert!(e.scan_pattern.is_none() && e.open_outputs.is_empty());
    assert!(e.status.contains("by itself"), "{}", e.status);
    assert_eq!(e.take_tool_note().as_deref(), Some(e.status.as_str()));
    assert_eq!(e.take_tool_note(), None);
}

#[test]
fn closing_the_window_takes_the_tool_off_with_it() {
    let mut e = with_card();
    e.toggle_output_window("left");
    e.tick_tool_stage(Instant::now(), None);
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());
}

#[test]
fn osc_takes_it_off_and_what_moved_the_old_cursor_does_nothing() {
    use lumap_core::params::{ParamPatch, ParamValue};
    let press = |e: &mut Editor, button: &str| {
        let address = "/tool_stage/button".parse().unwrap();
        let value = ParamValue::Text(button.into());
        e.handle_control(&ParamPatch { address, value }, 0.0);
    };
    let mut e = with_card();
    let show = e.project.clone();
    for old in ["up", "left", "select"] {
        press(&mut e, old);
    }
    assert_eq!(e.tool_up().unwrap().kind, STRAIGHT);
    assert_eq!(e.project, show);
    press(&mut e, "next");
    assert_eq!(e.tool_up().unwrap().kind, ToolKind::Card(Card::Sharp));
    press(&mut e, "back");
    assert!(!e.tool_stage_active());
    press(&mut e, "next");
    assert!(!e.tool_stage_active(), "it puts none up by itself");
}

/// Tools once saved a point into the show. Nothing reads it, and a file that has one still opens
/// and keeps it.
#[test]
fn a_show_with_the_old_saved_points_opens_and_saves() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.lumap.toml");
    demo_project().save(&old).unwrap();
    let mut text = std::fs::read_to_string(&old).unwrap();
    text.push_str(
        "\n[tool_stage_results.left]\ntool = \"Grid\"\ncursor_x = 0.5\ncursor_y = 0.25\n",
    );
    std::fs::write(&old, text).unwrap();
    let mut e = Editor::open(&old).unwrap();
    let saved = e.project.extra["tool_stage_results"].clone();
    assert_eq!(saved["left"]["tool"].as_str(), Some("Grid"));
    assert!(e.enter_tool_stage("left", STRAIGHT) && e.exit_tool_stage());
    let new = dir.path().join("new.lumap.toml");
    e.save_as(&new).unwrap();
    let again = Editor::open(&new).unwrap();
    assert_eq!(again.project.extra["tool_stage_results"], saved);
}

#[test]
fn fine_grid_from_scan_needs_a_scan_and_clears_like_any_tool() {
    let mut e = with_grid();
    assert!(!e.enter_tool_stage("left", ToolKind::FineGridFromScan));
    assert!(
        e.status.contains("needs a scan"),
        "expected reason without a scan, got: {}",
        e.status
    );
    assert_eq!(
        e.tool_up().map(|u| u.kind),
        Some(GRID),
        "refusing FineGridFromScan must leave the existing tool up"
    );
    assert!(e.exit_tool_stage());

    let scan = crate::scan::leaning_scan("left");
    assert!(scan.wall.is_some());
    e.scans.put(scan);

    e.show_mode = true;
    assert!(!e.enter_tool_stage("left", ToolKind::FineGridFromScan));
    e.show_mode = false;

    assert!(e.enter_tool_stage("left", ToolKind::FineGridFromScan));
    assert_eq!(e.tool_up().unwrap().kind, ToolKind::FineGridFromScan);
    let says = wall_says(&e, &[]);
    assert_eq!(
        says.line,
        "On the wall: Fine grid from the scan, on projector left."
    );
    assert_eq!(says.fix, Some(WallFix::TakeOffTool));
    e.fix_wall(WallFix::TakeOffTool);
    assert!(!e.tool_stage_active());
}
