use super::*;
use crate::versions::Version;
use lumap_core::project::demo_project;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The demo show, saved in a folder of its own, and an editor on it.
fn saved() -> (tempfile::TempDir, PathBuf, Editor) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gala.lumap.toml");
    demo_project().save(&path).unwrap();
    let e = Editor::open(&path).unwrap();
    (dir, path, e)
}

/// The versions of the show at `path`, newest first.
fn listed(path: &Path) -> Vec<Version> {
    let all = Store::of(path).listed().unwrap();
    all.into_iter().map(|(v, _)| v).collect()
}

fn named(version: &Version) -> String {
    Project::load(&version.file).unwrap().name
}

fn save_as_name(e: &mut Editor, name: &str) {
    assert!(e.edit(|p| p.name = name.into()));
    e.save().unwrap();
}

/// Waits for the threads making copies.
fn settle(e: &Editor) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while e.kept.versions.busy() {
        assert!(Instant::now() < deadline, "a copy never got made");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_first_of_three_saves_comes_back_and_undo_returns_the_third() {
    let (_dir, path, mut e) = saved();
    let start = e.project.name.clone();
    for name in ["one", "two", "three"] {
        save_as_name(&mut e, name);
    }
    let all = listed(&path);
    let names: Vec<String> = all.iter().map(named).collect();
    assert_eq!(names, ["two", "one", start.as_str()]);

    e.put_back_version(&all[1].file, "Today 20:00").unwrap();
    assert_eq!(e.project.name, "one");
    assert!(e.dirty);
    assert!(
        e.status.contains("Put back the show from today 20:00"),
        "{}",
        e.status
    );
    // The file is the third until it is saved, and what was open is a version now.
    assert_eq!(Project::load(&path).unwrap().name, "three");
    let newest = &listed(&path)[0];
    assert_eq!(
        (named(newest).as_str(), newest.why),
        ("three", Why::PutBack)
    );
    assert!(e.undo());
    assert_eq!(e.project.name, "three");
    assert!(e.redo());
    e.save().unwrap();
    assert_eq!(Project::load(&path).unwrap().name, "one");
}

#[test]
fn saving_the_same_show_again_keeps_nothing() {
    let (_dir, path, mut e) = saved();
    save_as_name(&mut e, "one");
    let before = listed(&path).len();
    e.save().unwrap();
    e.save().unwrap();
    assert_eq!(listed(&path).len(), before);
}

#[test]
fn unsaved_work_put_away_for_an_older_show_is_kept() {
    let (_dir, path, mut e) = saved();
    save_as_name(&mut e, "one");
    assert!(e.edit(|p| p.name = "never saved".into()));
    let first = listed(&path).pop().unwrap();
    e.put_back_version(&first.file, "Yesterday 21:40").unwrap();
    assert_eq!(named(&listed(&path)[0]), "never saved");
}

#[test]
fn nothing_is_put_back_when_what_is_open_cannot_be_kept() {
    let (dir, path, mut e) = saved();
    save_as_name(&mut e, "one");
    // A copy somewhere else, and no folder to keep the present in.
    let away = dir.path().join("away.lumap.toml");
    std::fs::rename(&listed(&path)[0].file, &away).unwrap();
    std::fs::remove_dir_all(Store::of(&path).folder()).unwrap();
    std::fs::write(Store::of(&path).folder(), "in the way").unwrap();
    let why = e.put_back_version(&away, "Today 20:00").unwrap_err();
    assert!(why.starts_with("Nothing was put back"), "{why}");
    assert_eq!(e.project.name, "one");
    assert!(!e.dirty);
}

#[test]
fn a_copy_that_cannot_be_made_never_stops_a_save_and_is_said_once() {
    let (_dir, path, mut e) = saved();
    std::fs::write(Store::of(&path).folder(), "in the way").unwrap();
    save_as_name(&mut e, "one");
    assert_eq!(Project::load(&path).unwrap().name, "one");
    assert!(e.status.contains(NO_COPY), "{}", e.status);
    save_as_name(&mut e, "two");
    assert!(!e.status.contains(NO_COPY), "{}", e.status);
    // Once one works again, the next that does not is said again.
    std::fs::remove_file(Store::of(&path).folder()).unwrap();
    save_as_name(&mut e, "three");
    std::fs::remove_dir_all(Store::of(&path).folder()).unwrap();
    std::fs::write(Store::of(&path).folder(), "in the way").unwrap();
    save_as_name(&mut e, "four");
    assert!(e.status.contains(NO_COPY), "{}", e.status);
}

#[test]
fn a_file_that_does_not_open_is_never_saved_over_without_a_copy() {
    let private = b"[[smart_home.targets]\n".as_slice();
    for (held, live) in [
        (private, false),
        (private, true),
        (&[0xff, 0xfe, 0x00][..], false),
    ] {
        let (dir, path, mut e) = saved();
        assert!(e.edit(|p| p.name = "mine".into()));
        std::fs::write(&path, held).unwrap();
        if live {
            e.enter_show_mode();
        }
        let why = e.save().unwrap_err();
        assert!(why.starts_with(versions::NEVER_OVER), "{why}");
        assert_eq!(std::fs::read(&path).unwrap(), held, "left as it is");
        settle(&e);
        // Under another name it is saved, and the first file is still there.
        let copy = dir.path().join("copy.lumap.toml");
        e.save_as(&copy).unwrap();
        assert_eq!(Project::load(&copy).unwrap().name, "mine");
        assert_eq!(std::fs::read(&path).unwrap(), held);
    }

    // Nor when the copy could be made but there is nowhere to put it; with room for it, it is.
    let (_dir, path, mut e) = saved();
    std::fs::write(&path, "this is [not a show").unwrap();
    std::fs::write(Store::of(&path).folder(), "in the way").unwrap();
    assert!(e.edit(|p| p.name = "mine".into()));
    assert!(e.save().unwrap_err().starts_with(versions::NEVER_OVER));
    std::fs::remove_file(Store::of(&path).folder()).unwrap();
    e.save().unwrap();
    let kept = versions::body_of(&listed(&path)[0].file).unwrap();
    assert_eq!(kept, "this is [not a show");
}

/// Puts something that is there and cannot be read or written over in place of the file at
/// `path`, as when another program holds it. Returns where the file is meanwhile.
fn hold(path: &Path) -> PathBuf {
    let away = path.with_file_name("away.lumap.toml");
    std::fs::rename(path, &away).unwrap();
    std::fs::create_dir(path).unwrap();
    std::fs::write(path.join("x"), "x").unwrap();
    away
}

/// Lets go of the file again.
fn let_go(path: &Path, away: &Path) {
    std::fs::remove_dir_all(path).unwrap();
    std::fs::rename(away, path).unwrap();
}

#[test]
fn a_healthy_show_another_program_holds_is_refused_plainly_and_saved_once_it_is_let_go() {
    for live in [false, true] {
        let (_dir, path, mut e) = saved();
        assert!(e.edit(|p| p.name = "mine".into()));
        if live {
            e.enter_show_mode();
            settle(&e);
        }
        let away = hold(&path);
        let why = e.save().unwrap_err();
        assert!(!why.starts_with(versions::NEVER_OVER), "{why}");
        assert!(e.dirty);
        let_go(&path, &away);
        e.save().unwrap();
        assert_eq!(Project::load(&path).unwrap().name, "mine");
        settle(&e);
    }
}

#[cfg(unix)]
#[test]
fn a_healthy_show_that_cannot_be_read_but_written_is_saved() {
    let (_dir, path, mut e) = saved();
    assert!(e.edit(|p| p.name = "mine".into()));
    // A link to itself: reading it fails, for root too, and a file may be renamed over it.
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&path, &path).unwrap();
    e.save().unwrap();
    assert_eq!(Project::load(&path).unwrap().name, "mine");
    assert!(e.status.contains(NO_COPY), "{}", e.status);
}

#[test]
fn a_file_that_did_not_open_is_not_saved_over_while_it_cannot_be_read() {
    let (_dir, path, mut first) = saved();
    save_as_name(&mut first, "one");
    std::fs::write(&path, "this is [not a show").unwrap();
    let mut e = Editor::open_newest_version(&path, first.cameras.clone()).unwrap();
    let away = hold(&path);
    assert!(e.save().unwrap_err().starts_with(versions::NEVER_OVER));
    let_go(&path, &away);
    e.save().unwrap();
    let kept = versions::body_of(&listed(&path)[0].file).unwrap();
    assert_eq!(kept, "this is [not a show");
    // Saved, it is a show like any other again.
    assert!(e.edit(|p| p.name = "two".into()));
    hold(&path);
    assert!(!e.save().unwrap_err().starts_with(versions::NEVER_OVER));
}

#[test]
fn two_broken_states_of_a_file_are_kept_apart() {
    let (_dir, path, mut e) = saved();
    let broken = ["this is [not a show", "nor is [this"];
    for (text, name) in broken.iter().zip(["one", "two"]) {
        std::fs::write(&path, text).unwrap();
        save_as_name(&mut e, name);
    }
    let kept: Vec<String> = listed(&path)
        .iter()
        .map(|v| versions::body_of(&v.file).unwrap())
        .collect();
    assert_eq!(kept, [broken[1], broken[0]]);
}

#[test]
fn a_save_that_fails_leaves_no_copy_of_what_is_still_there() {
    let (_dir, path, mut e) = saved();
    let start = e.project.name.clone();
    // Where the file is written first is taken.
    let tmp = format!(".gala.lumap.toml.tmp-{}", std::process::id());
    std::fs::create_dir(path.with_file_name(tmp)).unwrap();
    assert!(e.edit(|p| p.name = "one".into()));
    assert!(e.save().is_err());
    assert_eq!(Project::load(&path).unwrap().name, start);
    assert!(listed(&path).is_empty());
}

#[test]
fn save_as_over_another_show_keeps_that_show_apart() {
    let (dir, path, mut e) = saved();
    save_as_name(&mut e, "mine");
    let other = dir.path().join("other.lumap.toml");
    let mut theirs = demo_project();
    theirs.name = "theirs".into();
    theirs.save(&other).unwrap();
    e.save_as(&other).unwrap();
    save_as_name(&mut e, "mine, later");
    let all = Store::of(&other).listed().unwrap();
    let told: Vec<(String, bool)> = all.iter().map(|(v, f)| (named(v), *f)).collect();
    assert_eq!(
        told,
        [("mine".to_string(), false), ("theirs".to_string(), true)]
    );
    // The show saved elsewhere keeps the versions of its old file there.
    assert_eq!(listed(&path).len(), 1);
}

#[test]
fn two_windows_on_one_show_each_keep_what_they_write_over() {
    let (_dir, path, mut a) = saved();
    let mut b = Editor::open(&path).unwrap();
    save_as_name(&mut a, "from a");
    save_as_name(&mut b, "from b");
    save_as_name(&mut a, "from a again");
    let names: Vec<String> = listed(&path).iter().map(named).collect();
    assert_eq!(names[..2], ["from b", "from a"]);
    assert!(Store::of(&path)
        .listed()
        .unwrap()
        .iter()
        .all(|(_, former)| !former));
}

#[test]
fn going_live_keeps_the_show_as_it_is_played_unsaved_edits_and_all() {
    let (_dir, path, mut e) = saved();
    let start = e.project.name.clone();
    assert!(e.edit(|p| p.name = "tonight".into()));
    e.enter_show_mode();
    settle(&e);
    let all = listed(&path);
    assert_eq!(
        (named(&all[0]).as_str(), all[0].why),
        ("tonight", Why::Played)
    );
    assert_eq!((named(&all[1]), all[1].why), (start, Why::Saved));
    // Nothing is put back while it runs.
    assert_eq!(
        e.put_back_version(&all[1].file, "Today 20:00").unwrap_err(),
        NOT_LIVE
    );
    assert_eq!(e.project.name, "tonight");
    // The same show going live again the same day is the one version.
    e.exit_show_mode();
    e.enter_show_mode();
    settle(&e);
    assert_eq!(listed(&path).len(), all.len());
}

#[test]
fn a_copy_that_fails_as_the_show_starts_is_said_after_it() {
    let (_dir, path, mut e) = saved();
    std::fs::write(Store::of(&path).folder(), "in the way").unwrap();
    e.enter_show_mode();
    settle(&e);
    e.maybe_autosave(Instant::now());
    assert!(!e.status.contains(NO_COPY), "{}", e.status);
    e.exit_show_mode();
    e.maybe_autosave(Instant::now());
    assert!(e.status.contains(NO_COPY), "{}", e.status);
}

#[test]
fn a_show_with_no_file_says_to_save_it_first() {
    let mut e = Editor::new(demo_project(), None);
    let why = e
        .put_back_version(Path::new("x"), "Today 20:00")
        .unwrap_err();
    assert_eq!(why, versions::NOT_SAVED);
}

#[test]
fn the_same_file_by_another_name_is_no_other_show() {
    let (dir, path, mut e) = saved();
    save_as_name(&mut e, "one");
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    let round = dir.path().join("sub").join("..").join("gala.lumap.toml");
    assert!(e.edit(|p| p.name = "two".into()));
    e.save_as(&round).unwrap();
    let all = Store::of(&path).listed().unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|(v, former)| !former && v.why == Why::Saved));
}
