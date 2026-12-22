//! The tool stage without a window: what is up, what takes it off, and that the show, its undo
//! history and its windows are as they were afterwards.

use super::*;
use crate::scan::beam_wall;
use crate::state::wall_says::{wall_says, WallFix};
use crate::state::CameraFreeFix;
use lumap_core::command::{Command, CommandEnvelope};
use lumap_core::project::{demo_project, Overlay};

const GRID: ToolKind = ToolKind::Pattern(TestPattern::Grid);
const BARS: ToolKind = ToolKind::Pattern(TestPattern::Bars);
const FINE: ToolKind = ToolKind::FineGrid;

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

/// The demo show with Grid on projector left, whose window was closed before.
fn with_grid() -> Editor {
    let mut e = editor();
    assert!(e.open_outputs.is_empty());
    assert!(e.enter_tool_stage("left", GRID));
    e
}

fn other_picture() -> Arc<Frame> {
    Arc::new(Frame::solid(4, 4, [0, 0, 0, 255]))
}

#[test]
fn a_second_click_leaves_the_show_its_history_and_its_windows_as_they_were() {
    let mut e = editor();
    let (show, undo) = (e.project.clone(), e.history.undo_len());
    assert!(e.toggle_tool_stage("left", GRID));
    let (on, frame) = e.scan_pattern.clone().unwrap();
    let out = e.project.output("left").unwrap();
    assert_eq!(on, "left");
    assert_eq!((frame.width, frame.height), (out.width, out.height));
    assert_eq!(e.open_outputs, ["left"], "its window opens to show it");
    // Another tool takes its place in the same window, which still goes at the end.
    assert!(e.toggle_tool_stage("left", BARS));
    assert_eq!(e.tool_up().unwrap().kind, BARS);
    assert!(!e.toggle_tool_stage("left", BARS));
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());
    assert!(e.open_outputs.is_empty(), "and closes again");
    assert_eq!(e.project, show);
    assert_eq!(e.history.undo_len(), undo);
    assert!(!e.dirty);
}

#[test]
fn a_window_that_was_open_stays_open_and_a_move_closes_only_the_tools_own() {
    let mut e = editor();
    e.open_outputs.push("right".into());
    e.enter_tool_stage("left", GRID);
    e.enter_tool_stage("right", GRID);
    assert_eq!(e.open_outputs, ["right"]);
    assert!(e.exit_tool_stage());
    assert_eq!(e.open_outputs, ["right"]);
}

#[test]
fn a_tool_is_up_only_while_its_own_picture_is_on_the_wall() {
    let mut e = with_grid();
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
    assert!(!e.enter_tool_stage("left", GRID));
    assert!(Arc::ptr_eq(&e.scan_pattern.as_ref().unwrap().1, &scan));
    e.scan_pattern = None;
    e.show_mode = true;
    assert!(!e.enter_tool_stage("left", GRID));
    assert!(e.scan_pattern.is_none());
}

#[test]
fn going_live_a_rig_pattern_and_aiming_a_camera_take_it_off() {
    let mut e = with_grid();
    e.enter_show_mode();
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());

    let mut e = with_grid();
    e.set_overlay("right", Some(Overlay::Crosshair));
    assert!(e.scan_pattern.is_none() && !e.tool_stage_active());

    let mut e = with_grid();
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
    let mut e = with_grid();
    let asked = e.dispatch(CommandEnvelope::new(Actor::Palette, Command::ScanAll), 1.0);
    let refused = asked.err().unwrap_or_default();
    assert!(!refused.contains("already running"), "{refused}");
}

#[test]
fn escape_takes_the_tool_off_before_it_lets_go_of_the_selection() {
    use crate::state::Selection;
    let mut e = with_grid();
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
    let mut e = with_grid();
    // Neither reaches a tool, which is drawn over the show.
    e.project.master = 0.0;
    e.set_wall_held(true);
    let says = wall_says(&e, &[]);
    assert_eq!(says.line, "On the wall: Grid, on projector left.");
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
    e.enter_tool_stage("left", GRID);
    assert!(e.status.contains("Blackout is on"), "{}", e.status);
    let says = wall_says(&e, &[]);
    assert_eq!(
        says.whole(),
        "The wall is black. Blackout is on. Grid is on projector left."
    );
    assert_eq!(says.fix, Some(WallFix::EndBlackout));
    assert_eq!(says.also, Some(WallFix::TakeOffTool));
    e.fix_wall(WallFix::EndBlackout);
    assert!(!e.project.blackout && e.tool_stage_active());
}

#[test]
fn it_comes_off_by_itself_when_nobody_is_there_and_says_so_once() {
    let mut e = with_grid();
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
    let mut e = with_grid();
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
    let mut e = with_grid();
    let show = e.project.clone();
    for old in ["up", "left", "select"] {
        press(&mut e, old);
    }
    assert!(e.tool_stage_active());
    assert_eq!(e.project, show);
    press(&mut e, "back");
    assert!(!e.tool_stage_active());
}

/// The demo show whose projector left is as large as the scan [`beam_wall`] makes of it.
fn sized_for_the_scan() -> Editor {
    let mut e = editor();
    let left = &mut e.project.outputs[0];
    assert_eq!(left.id, "left");
    (left.width, left.height) = (640, 360);
    e
}

fn a_scan() -> crate::scan::ScanData {
    beam_wall(std::env::temp_dir().join("lumap-fine-grid-tests"), 0, None)
}

#[test]
fn the_fine_grid_waits_for_a_scan_that_fits_and_says_why() {
    let mut e = sized_for_the_scan();
    assert!(!e.enter_tool_stage("left", FINE));
    assert!(e.status.contains(fine_grid::NO_SCAN), "{}", e.status);
    e.scans.put(a_scan());
    e.project.outputs[0].width = 1920;
    assert!(!e.enter_tool_stage("left", FINE));
    assert!(e.status.contains(fine_grid::OTHER_SIZE), "{}", e.status);
    assert!(e.scan_pattern.is_none() && e.open_outputs.is_empty());

    e.project.outputs[0].width = 640;
    e.show_mode = true;
    assert!(!e.enter_tool_stage("left", FINE), "not in a live show");
    e.show_mode = false;
    let show = e.project.clone();
    assert!(e.enter_tool_stage("left", FINE), "{}", e.status);
    let (on, frame) = e.scan_pattern.clone().unwrap();
    assert_eq!((on.as_str(), frame.width, frame.height), ("left", 640, 360));
    assert!(frame.rgba.chunks_exact(4).any(|p| p[0] > 150), "lines");
    let says = wall_says(&e, &[]);
    assert_eq!(
        says.line,
        "On the wall: Fine grid from the scan, on projector left."
    );
    e.fix_wall(WallFix::TakeOffTool);
    assert!(e.scan_pattern.is_none() && e.open_outputs.is_empty());
    assert_eq!(e.project, show);
}

#[test]
fn the_fine_grid_comes_off_when_its_scan_is_not_the_projectors_any_more() {
    let mut e = sized_for_the_scan();
    e.scans.put(a_scan());
    assert!(e.enter_tool_stage("left", FINE));
    e.tick_tool_stage(Instant::now(), None);
    assert!(e.tool_stage_active(), "the same scan leaves it up");
    e.scans.put(a_scan());
    e.tick_tool_stage(Instant::now(), None);
    assert!(!e.tool_stage_active() && e.scan_pattern.is_none());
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
    assert!(e.enter_tool_stage("left", GRID) && e.exit_tool_stage());
    let new = dir.path().join("new.lumap.toml");
    e.save_as(&new).unwrap();
    let again = Editor::open(&new).unwrap();
    assert_eq!(again.project.extra["tool_stage_results"], saved);
}
