//! What a playlist keeps of the shows that left the wall, when their folder fails. One test for
//! each row of the table in docs/plans/untested/playlist-keeps-live-changes-when-the-folder-fails.md.

use crate::autosave;
use crate::state::*;
use lumap_core::cues::Cue;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::demo_project;

/// Two shows in two folders, `a` in one that can be read and not written.
struct Shows {
    dir: tempfile::TempDir,
    a: PathBuf,
    b: PathBuf,
}

/// Folders with something in them where the new file of `show` and its autosave would go: no user
/// and no system can write those then, and the show can still be read.
fn blocks(show: &Path) -> [PathBuf; 2] {
    let name = show.file_name().unwrap().to_string_lossy().into_owned();
    [
        show.with_file_name(format!(".{name}.tmp-{}", std::process::id())),
        autosave::autosave_path(show),
    ]
}

fn block(show: &Path) {
    for block in blocks(show) {
        std::fs::create_dir_all(block.join("in the way")).unwrap();
    }
}

fn unblock(show: &Path) {
    for block in blocks(show) {
        std::fs::remove_dir_all(block).unwrap();
    }
}

fn shows() -> Shows {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("one").join("a.lumap.toml");
    let b = dir.path().join("two").join("b.lumap.toml");
    demo_project().save(&a).unwrap();
    demo_project().save(&b).unwrap();
    block(&a);
    Shows { dir, a, b }
}

/// What the app does between two shows of a playlist (`play_next_show`).
fn next(old: &mut Editor, path: &Path) -> Editor {
    let mut e = Editor::open(path).unwrap();
    old.leave_the_wall();
    e.adopt_services(old);
    e.show_mode = old.show_mode;
    e.go_on_in_playlist();
    e
}

fn live(path: &Path) -> Editor {
    let mut e = Editor::open(path).unwrap();
    e.enter_show_mode();
    // The version it keeps as it goes live is written beside the show, on a thread.
    while e.kept.versions.busy() {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    e
}

fn send(e: &mut Editor, address: &str, value: f64, at: f64) {
    let patch = ParamPatch {
        address: ParamAddress::parse(address).unwrap(),
        value: ParamValue::Number(value),
    };
    assert!(e.handle_control(&patch, at));
}

const EDGE: &str = "/output/left/blend/right/width";
const LIGHT: &str = "/output/right/brightness";

fn edge(file: &Path) -> f64 {
    let show = Project::load(file).unwrap();
    show.outputs[0].blend.right.width
}

fn light(file: &Path) -> f64 {
    let show = Project::load(file).unwrap();
    show.outputs[1].color.brightness
}

fn copy(show: &Path, n: usize) -> PathBuf {
    autosave::safety_copies(show).nth(n - 1).unwrap()
}

/// Takes every name in lumap's own folder, as a folder that cannot be written would: nothing of
/// `show` can be kept there.
fn no_room(show: &Path) {
    std::fs::create_dir_all(copy(show, 1).parent().unwrap()).unwrap();
    for taken in autosave::safety_copies(show).filter(|c| !c.exists()) {
        std::fs::write(taken, "in the way").unwrap();
    }
}

fn make_room(show: &Path) {
    for taken in autosave::safety_copies(show) {
        std::fs::remove_file(taken).unwrap();
    }
}

#[test]
fn a_folder_that_cannot_be_written_keeps_both_rounds_beside_an_earlier_evenings_copy() {
    let s = shows();
    let mut earlier = demo_project();
    earlier.name = "an earlier evening".into();
    autosave::write(&earlier, &copy(&s.a, 1), "that evening").unwrap();
    let evening = std::fs::read(copy(&s.a, 1)).unwrap();

    let mut e = live(&s.a);
    send(&mut e, EDGE, 0.35, 1.0);
    // Off the wall within the two seconds a fader has to settle.
    let mut e = next(&mut e, &s.b);
    assert_eq!(edge(&copy(&s.a, 2)), 0.35);
    assert!(e.safety.is_none(), "another folder is another matter");
    let mut e = next(&mut e, &s.a);
    assert_eq!(e.project.outputs[0].blend.right.width, 0.35, "goes on");
    send(&mut e, LIGHT, 0.8, 20.0);
    assert!(!e.write_kept(30.0));
    assert_eq!((edge(&copy(&s.a, 2)), light(&copy(&s.a, 2))), (0.35, 0.8));
    assert_eq!(e.safety.as_ref().unwrap().tries, 1, "tried once in all");
    assert!(!copy(&s.a, 3).exists());
    assert_eq!(std::fs::read(copy(&s.a, 1)).unwrap(), evening);

    // The session ends on the other show, with the folder back.
    let mut e = next(&mut e, &s.b);
    unblock(&s.a);
    e.exit_show_mode();
    assert_eq!((edge(&s.a), light(&s.a)), (0.35, 0.8));
    assert!(!copy(&s.a, 2).exists(), "all of it is in the file");
    assert_eq!(e.problem, None);
    assert!(!e.close_would_lose());
    let theirs = Project::load(&copy(&s.a, 1)).unwrap();
    assert_eq!(theirs.name, "an earlier evening");
}

#[test]
fn edits_nobody_saved_are_never_merged_with_a_later_round() {
    let s = shows();
    let mut e = Editor::open(&s.a).unwrap();
    // Another order, and one renamed: what a merge by name would lose or double.
    assert!(e.edit(|p| p.surfaces.reverse()));
    let order: Vec<String> = e.project.surfaces.iter().map(|s| s.id.clone()).collect();
    e.enter_show_mode();
    send(&mut e, EDGE, 0.35, 1.0);
    let mut e = next(&mut e, &s.a);
    assert_ne!(e.project.surfaces[0].id, order[0], "nobody saved that");
    let first = std::fs::read(copy(&s.a, 1)).unwrap();
    send(&mut e, EDGE, 0.4, 20.0);
    assert!(!e.write_kept(30.0));
    assert_eq!(std::fs::read(copy(&s.a, 1)).unwrap(), first);
    assert_eq!(edge(&copy(&s.a, 2)), 0.4);

    unblock(&s.a);
    e.exit_show_mode();
    assert_eq!(edge(&s.a), 0.4);
    // The edits are offered, with the projector as it was left.
    assert_eq!(autosave::recoverable(&s.a), Some(copy(&s.a, 1)));
    let kept = Project::load(&copy(&s.a, 1)).unwrap();
    let kept_order: Vec<String> = kept.surfaces.iter().map(|s| s.id.clone()).collect();
    assert_eq!(kept_order, order);
    assert_eq!(edge(&copy(&s.a, 1)), 0.4);
}

/// Gives the show `a` a cue that turns its first surface down to 0.2. The address it sets.
fn with_a_cue(s: &Shows) -> String {
    let mut show = demo_project();
    let address = format!("/surface/{}/opacity", show.surfaces[0].id);
    show.cues.push(Cue {
        id: "low".into(),
        name: String::new(),
        fade_seconds: 0.0,
        follow_seconds: None,
        wait_for_go: false,
        role: None,
        values: [(address.clone(), ParamValue::Number(0.2))].into(),
    });
    unblock(&s.a);
    show.save(&s.a).unwrap();
    block(&s.a);
    address
}

fn level(file: &Path) -> f64 {
    Project::load(file).unwrap().surfaces[0].opacity
}

#[test]
fn where_the_cues_left_things_is_nobodys_work() {
    let s = shows();
    let address = with_a_cue(&s);
    let mut e = live(&s.a);
    send(&mut e, &address, 0.2, 1.0);
    send(&mut e, EDGE, 0.35, 1.0);
    assert!(!e.write_kept(10.0));
    assert_eq!(level(&copy(&s.a, 1)), level(&s.a));
    assert_eq!(edge(&copy(&s.a, 1)), 0.35);
    unblock(&s.a);
    e.exit_show_mode();
    assert_eq!(edge(&s.a), 0.35);
    assert!(!e.dirty, "closing asks nothing: nobody edited");
    assert_eq!(autosave::recoverable(&s.a), None);
}

#[test]
fn master_and_blackout_are_somebodys_and_closing_asks() {
    for address in ["/show/master", "/show/blackout"] {
        let s = shows();
        let mut e = live(&s.a);
        let patch = ParamPatch {
            address: ParamAddress::parse(address).unwrap(),
            value: match address {
                "/show/master" => ParamValue::Number(0.4),
                _ => ParamValue::Bool(true),
            },
        };
        assert!(e.handle_control(&patch, 1.0));
        send(&mut e, EDGE, 0.35, 1.0);
        assert!(!e.write_kept(10.0));
        let kept = Project::load(&copy(&s.a, 1)).unwrap();
        assert_eq!(kept.get_param(&patch.address), Some(patch.value.clone()));
        unblock(&s.a);
        e.exit_show_mode();
        // The projector's setting is in the file, what a hand set is not, and it is not dropped.
        assert_eq!(edge(&s.a), 0.35);
        let file = Project::load(&s.a).unwrap();
        assert_ne!(file.get_param(&patch.address), Some(patch.value));
        assert!(e.dirty && !e.request(Pending::Close), "{address}");
    }
}

#[test]
fn a_folder_still_failing_at_the_end_leaves_it_in_the_copy_and_says_so() {
    let s = shows();
    let mut e = live(&s.a);
    send(&mut e, EDGE, 0.35, 1.0);
    let mut e = next(&mut e, &s.b);
    // Away altogether by now.
    let folder = s.a.parent().unwrap().to_path_buf();
    std::fs::rename(&folder, s.dir.path().join("away")).unwrap();
    e.exit_show_mode();
    let said = e.problem.take().unwrap();
    assert!(
        said.contains("a.lumap.toml") && said.contains(autosave::FALLBACK_DIR),
        "{said}"
    );
    assert!(!folder.exists(), "not made again");
    assert!(!e.close_would_lose(), "it is kept");
    assert!(!e.dirty, "the show that is open has nothing to save");
    // The next start, with the folder back.
    std::fs::rename(s.dir.path().join("away"), &folder).unwrap();
    assert_eq!(autosave::recoverable(&s.a), Some(copy(&s.a, 1)));
    assert_eq!(edge(&copy(&s.a, 1)), 0.35);
}

#[test]
fn a_power_cut_after_the_show_left_the_wall_leaves_the_copy() {
    let s = shows();
    let mut e = live(&s.a);
    send(&mut e, EDGE, 0.35, 1.0);
    let e = next(&mut e, &s.b);
    // Nothing is written as an editor goes: this is what is on the disk.
    drop(e);
    assert_eq!(autosave::recoverable(&s.a), Some(copy(&s.a, 1)));
    assert_eq!(edge(&copy(&s.a, 1)), 0.35);
}

#[test]
fn what_is_kept_nowhere_is_said_and_holds_the_close_once() {
    let s = shows();
    no_room(&s.a);
    let mut e = live(&s.a);
    send(&mut e, EDGE, 0.35, 1.0);
    let mut e = next(&mut e, &s.b);
    assert_eq!(e.problem, None, "nothing over the show");
    // lumap is closed straight from the show.
    e.write_kept(f64::INFINITY);
    assert!(e.close_would_lose());
    let said = e.problem.take().unwrap();
    assert!(
        said.contains("a.lumap.toml") && said.contains("not kept anywhere"),
        "{said}"
    );
    e.write_kept(f64::INFINITY);
    assert!(!e.close_would_lose(), "told, and closed all the same");

    // With room again, the next try keeps it.
    make_room(&s.a);
    e.write_kept(f64::INFINITY);
    assert_eq!(edge(&copy(&s.a, 1)), 0.35);
    assert!(!e.close_would_lose());
}

#[test]
fn unsaved_edits_kept_nowhere_are_not_dropped_by_the_next_round() {
    let s = shows();
    no_room(&s.a);
    let mut e = Editor::open(&s.a).unwrap();
    assert!(e.edit(|p| p.name = "not saved yet".into()));
    e.enter_show_mode();
    let mut e = next(&mut e, &s.a);
    let mut e = next(&mut e, &s.b);
    make_room(&s.a);
    e.exit_show_mode();
    let kept = Project::load(&copy(&s.a, 1)).unwrap();
    assert_eq!(kept.name, "not saved yet");
    assert!(!e.close_would_lose());
}

#[test]
fn another_show_in_a_folder_that_failed_is_not_tried_before_the_show_ends() {
    let s = shows();
    let c = s.a.with_file_name("c.lumap.toml");
    demo_project().save(&c).unwrap();
    let before = std::fs::read(&c).unwrap();
    let mut e = live(&s.a);
    send(&mut e, EDGE, 0.35, 1.0);
    let mut e = next(&mut e, &c);
    // This one could be written: any try would leave a mark.
    send(&mut e, EDGE, 0.4, 20.0);
    assert!(!e.write_kept(30.0));
    assert_eq!(std::fs::read(&c).unwrap(), before);
    assert_eq!(edge(&copy(&c, 1)), 0.4);
    e.exit_show_mode();
    assert_eq!(edge(&c), 0.4);
    assert!(!copy(&c, 1).exists());
}

#[test]
fn a_level_a_person_set_live_is_kept_though_a_cue_stores_that_address_too() {
    let s = shows();
    let address = with_a_cue(&s);
    // Where a hand left it: no cue stores that.
    let mut e = live(&s.a);
    send(&mut e, &address, 0.6, 1.0);
    send(&mut e, EDGE, 0.35, 1.0);
    let _ = next(&mut e, &s.b);
    assert_eq!(level(&copy(&s.a, 1)), 0.6);
}

/// `a` left the wall with 0.35 waiting, and was then opened by hand with its folder back.
fn opened_again_by_hand(s: &Shows) -> Editor {
    let mut e = live(&s.a);
    send(&mut e, EDGE, 0.35, 1.0);
    let mut e = next(&mut e, &s.b);
    unblock(&s.a);
    let mut by_hand = Editor::open(&s.a).unwrap();
    by_hand.adopt_services(&mut e);
    by_hand
}

#[test]
fn what_waited_is_never_put_over_what_was_saved_by_hand_since() {
    let s = shows();
    let mut by_hand = opened_again_by_hand(&s);
    by_hand.project.outputs[0].blend.right.width = 0.5;
    by_hand.save().unwrap();
    let mut e = Editor::open(&s.b).unwrap();
    e.adopt_services(&mut by_hand);
    e.write_kept(f64::INFINITY);
    assert_eq!(edge(&s.a), 0.5);
    assert_eq!(edge(&copy(&s.a, 1)), 0.35, "and the older is not lost");
}

#[test]
fn the_file_of_a_show_open_in_the_window_is_not_changed_under_it() {
    let s = shows();
    let mut by_hand = opened_again_by_hand(&s);
    let before = std::fs::read(&s.a).unwrap();
    by_hand.write_kept(f64::INFINITY);
    assert_eq!(std::fs::read(&s.a).unwrap(), before);
    assert_eq!(edge(&copy(&s.a, 1)), 0.35);
    let said = by_hand.problem.take().unwrap();
    assert!(said.contains(autosave::FALLBACK_DIR), "{said}");
}
