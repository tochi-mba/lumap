//! Remove unused scans never lists a scan anything still names: the show, any state Undo or
//! Redo can bring back (whatever the step), the undo-tonight list, its autosave, another show
//! file sharing the scan folder, a show on the recent list in another folder. It refuses when a
//! file that could be a show cannot be read, when a listed show cannot be reached, when the show
//! names a scan that is missing, and when a link stands where a scan folder would be. What it
//! moves goes whole into `.lumap-removed/`, beside lumap's marker; only folders with a
//! believable marker past their days are offered for deleting, and only when asked. Folders
//! inside the test sandbox; one whole scan through a fake camera.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::takes_tests::{files, folder, named, scanned, serves};
use super::*;
use crate::scan::scan_root;
use crate::scan::unused::{self, KEPT_DAYS, REMOVED};
use lumap_core::project::{demo_project, SourceKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A scan folder at `at`, its files saying `what`.
pub(super) fn plant(at: &Path, what: &str) {
    std::fs::create_dir_all(at.join("captures")).unwrap();
    std::fs::write(at.join("scan.toml"), what).unwrap();
    std::fs::write(at.join("captures").join("one.png"), what.repeat(100)).unwrap();
}

/// A saved show `dir/show.lumap.toml` whose projector `left` has its scan in `left`.
pub(super) fn saved(dir: &Path) -> Editor {
    plant(&dir.join("show.scan").join("left"), "left");
    let mut project = demo_project();
    project.outputs[0].scan = Some("show.scan/left".into());
    let show = dir.join("show.lumap.toml");
    project.save(&show).unwrap();
    let e = Editor::open(&show).unwrap();
    assert_eq!(e.project.outputs[0].id, "left");
    e
}

/// Points projector `left` at the scan folder `name`, as one undo step.
fn point_at(e: &mut Editor, name: &str) {
    let scan = format!("show.scan/{name}");
    assert!(e.edit(|p| p.outputs[0].scan = Some(scan)));
}

/// The names of the folders listed as unused.
fn listed(e: &Editor) -> Vec<String> {
    let survey = unused::survey(e, false, Vec::new()).unwrap();
    survey.unused.into_iter().map(|u| u.name).collect()
}

/// [`listed`], counting only the files and the history: not the folders the window loaded or
/// named this session.
fn listed_by_history(e: &Editor) -> Vec<String> {
    let (show, mut open) = unused::open_of(e, false, Vec::new()).unwrap();
    open.folders.clear();
    let survey = unused::survey_show(&show, &open, crate::mappings::now_unix()).unwrap();
    let mut names: Vec<String> = survey.unused.into_iter().map(|u| u.name).collect();
    names.sort();
    names
}

#[test]
fn a_scan_the_show_names_is_never_listed() {
    let dir = folder("unused-show");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-a"), "a");
    plant(&root.join("right"), "right");
    // The file on disk names `left`; the show as it is now names `left.take-a`, unsaved.
    e.project.outputs[0].scan = Some("show.scan/left.take-a".into());
    assert_eq!(listed(&e), ["right"]);
}

#[test]
fn a_scan_an_undo_step_or_a_redo_step_brings_back_is_never_listed() {
    let dir = folder("unused-history");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    for name in ["left.take-u", "left.take-now", "left.take-r", "left.take-x"] {
        plant(&root.join(name), name);
    }
    point_at(&mut e, "left.take-u");
    point_at(&mut e, "left.take-now");
    point_at(&mut e, "left.take-r");
    assert!(e.undo());
    // Undo reaches `left.take-u`, Redo `left.take-r`; nothing reaches `left.take-x`.
    assert_eq!(e.history.redo_len(), 1);
    assert_eq!(listed(&e), ["left.take-x"]);
    // The history alone protects them, without the folders the window remembers.
    assert_eq!(listed_by_history(&e), ["left.take-x"]);
    // Once a new step drops Redo's, its scan is no longer reached; Undo's still are.
    point_at(&mut e, "left");
    assert_eq!(e.history.redo_len(), 0);
    assert_eq!(listed_by_history(&e), ["left.take-r", "left.take-x"]);
}

#[test]
fn a_picture_an_undo_step_of_a_source_brings_back_is_never_listed() {
    let dir = folder("unused-source-step");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-media"), "media");
    plant(&root.join("left.take-x"), "x");
    // The source showed a picture kept in a scan folder; it is switched to a pattern, one
    // source step (not a whole-show step), and that is saved.
    let picture = "show.scan/left.take-media/captures/one.png".to_string();
    e.project.sources[0].kind = SourceKind::Image { path: picture };
    let id = e.project.sources[0].id.clone();
    let pattern = demo_project().sources[0].kind.clone();
    assert!(e.edit_source_live(&id, true, |k| *k = pattern));
    e.save().unwrap();
    assert_eq!(listed_by_history(&e), ["left.take-x"]);
}

#[test]
fn a_scan_on_the_undo_tonight_list_is_never_listed() {
    use crate::state::command_bus::{TonightEntry, TonightRevert};
    let dir = folder("unused-tonight");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-tonight"), "tonight");
    plant(&root.join("left.take-x"), "x");
    let mut before = e.project.clone();
    before.outputs[0].scan = Some("show.scan/left.take-tonight".into());
    e.bus.tonight.push(TonightEntry {
        id: 1,
        history_mark_id: None,
        tell_turn_id: None,
        evening: 0,
        time_hm: "21:00".into(),
        asked_by: "test".into(),
        summary: "a change the companion made".into(),
        ticked: false,
        undone: false,
        kept_names: Vec::new(),
        revert: TonightRevert::Project {
            before: Arc::new(before),
            after: Arc::new(e.project.clone()),
        },
    });
    assert_eq!(listed_by_history(&e), ["left.take-x"]);
}

#[test]
fn a_scan_the_autosave_names_is_never_listed() {
    let dir = folder("unused-autosave");
    let e = saved(&dir);
    let show = e.path.clone().unwrap();
    let root = scan_root(&show);
    plant(&root.join("left.take-auto"), "auto");
    plant(&root.join("left.take-x"), "x");
    let mut draft = e.project.clone();
    draft.outputs[0].scan = Some("show.scan/left.take-auto".into());
    draft.save(&crate::autosave::autosave_path(&show)).unwrap();
    assert_eq!(listed(&e), ["left.take-x"]);
}

#[test]
fn a_scan_another_show_file_sharing_the_scan_folder_names_is_never_listed() {
    let dir = folder("unused-siblings");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    for name in [
        "left.take-toml",
        "left.take-copy",
        "right.take-abs",
        "left.take-x",
    ] {
        plant(&root.join(name), name);
    }
    let mut other = demo_project();
    other.outputs[0].scan = Some("show.scan/left.take-toml".into());
    other.save(&dir.join("show.toml")).unwrap();
    other.outputs[0].scan = Some("show.scan/left.take-copy".into());
    other.outputs[1].scan = Some("D:\\gigs\\show.scan\\right.take-abs".into());
    other.save(&dir.join("show - Copy.lumap.toml")).unwrap();
    // A TOML file that is plainly not a show neither blocks nor protects by its keys.
    std::fs::write(dir.join("notes.toml"), "title = \"gala\"\n").unwrap();
    assert_eq!(listed(&e), ["left.take-x"]);
}

#[test]
fn a_show_on_the_recent_list_in_another_folder_protects_and_an_unreachable_one_refuses() {
    let dir = folder("unused-recent");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-far"), "far");
    plant(&root.join("left.take-x"), "x");
    // Save As into another folder kept the scan where it was: the new show names it by a path
    // that climbs back.
    let tour = folder("unused-recent-tour");
    let mut far = demo_project();
    far.outputs[0].scan = Some("../unused-recent/show.scan/left.take-far".into());
    far.save(&tour.join("tour.lumap.toml")).unwrap();
    let recent = vec![tour.join("tour.lumap.toml")];
    let survey = unused::survey(&e, false, recent).unwrap();
    let names: Vec<String> = survey.unused.into_iter().map(|u| u.name).collect();
    assert_eq!(names, ["left.take-x"]);
    // A listed show on a drive that is not here, or one that does not read, refuses.
    let gone = dir.join("no-such-drive").join("gig.lumap.toml");
    let why = unused::survey(&e, false, vec![gone]).unwrap_err();
    assert!(why.contains("gig.lumap.toml"), "{why}");
    std::fs::write(tour.join("broken.lumap.toml"), "not a show {").unwrap();
    let why = unused::survey(&e, false, vec![tour.join("broken.lumap.toml")]).unwrap_err();
    assert!(why.contains("broken.lumap.toml"), "{why}");
}

#[test]
fn a_file_beside_the_show_that_could_be_a_show_and_does_not_read_refuses() {
    let dir = folder("unused-unreadable");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-x"), "x");
    std::fs::write(dir.join("show.lumap"), "this is not a show {").unwrap();
    let why = unused::survey(&e, false, Vec::new()).unwrap_err();
    assert!(why.contains("show.lumap"), "{why}");
    let chosen = [root.join("left.take-x")];
    assert!(unused::remove(&e, false, Vec::new(), &chosen).is_err());
    assert!(root.join("left.take-x").join("scan.toml").is_file());
    // A show of a newer kind that does not read refuses too, whatever it is called.
    std::fs::remove_file(dir.join("show.lumap")).unwrap();
    std::fs::write(dir.join("later.toml"), "schema_version = 9999\n").unwrap();
    assert!(unused::survey(&e, false, Vec::new()).is_err());
}

#[test]
fn a_scan_the_show_names_that_is_missing_refuses() {
    let dir = folder("unused-missing");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-x"), "x");
    point_at(&mut e, "left.take-gone");
    let why = unused::survey(&e, false, Vec::new()).unwrap_err();
    assert!(why.contains("left.take-gone"), "{why}");
}

#[test]
fn a_show_never_saved_a_running_scan_and_a_show_refuse() {
    let dir = folder("unused-busy");
    let mut e = saved(&dir);
    assert_eq!(
        unused::survey(&e, true, Vec::new()).unwrap_err(),
        unused::SCANNING
    );
    e.show_mode = true;
    assert_eq!(
        unused::survey(&e, false, Vec::new()).unwrap_err(),
        unused::SHOW_RUNNING
    );
    let fresh = Editor::new(demo_project(), None);
    assert_eq!(
        unused::survey(&fresh, false, Vec::new()).unwrap_err(),
        unused::NOT_SAVED
    );
}

/// Makes `link` a link to the folder `to`: a symbolic link, or on Windows a junction when
/// links need rights the tests do not have. False when neither can be made here.
pub(crate) fn link_folder(to: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(to, link).is_ok()
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(to, link).is_ok()
            || std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(to)
                .output()
                .is_ok_and(|o| o.status.success())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (to, link);
        false
    }
}

#[test]
fn a_link_where_a_scan_folder_would_be_refuses() {
    let dir = folder("unused-link");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    let outside = folder("unused-link-outside");
    plant(&outside, "someone else's");
    assert!(
        link_folder(&outside, &root.join("left.take-link")),
        "no link"
    );
    let why = unused::survey(&e, false, Vec::new()).unwrap_err();
    assert!(why.contains("left.take-link"), "{why}");
    assert!(outside.join("scan.toml").is_file());
}

#[test]
fn a_listed_scan_moves_whole_and_the_show_still_opens_with_its_scan() {
    let dir = folder("unused-move");
    let (mut session, mut e) = scanned("camera (unused scans test)", &dir);
    assert_eq!(session.adopt(&mut e), 1);
    e.save().unwrap();
    let show = e.path.clone().unwrap();
    let kept = files(&named(&e, "p"));
    let root = scan_root(&show);
    let old = root.join("p.take-left-behind");
    plant(&old, "left behind");
    let before = files(&old);
    let survey = unused::survey(&e, false, Vec::new()).unwrap();
    let names: Vec<&str> = survey.unused.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["p.take-left-behind"]);
    let moved = unused::remove(&e, false, Vec::new(), &survey.to_move()).unwrap();
    assert_eq!(moved.moved.len(), 1, "{}", moved.said());
    assert!(moved.said().contains("30 days"), "{}", moved.said());
    assert!(!old.exists());
    let holds: Vec<_> = std::fs::read_dir(root.join(REMOVED))
        .unwrap()
        .map(|d| d.unwrap().path())
        .collect();
    assert_eq!(holds.len(), 1);
    assert!(holds[0].join("removed-by-lumap.toml").is_file());
    assert!(
        files(&holds[0].join("p.take-left-behind")) == before,
        "the scan did not move whole"
    );
    // The show opens again and serves the scan it names.
    let mut again = Editor::open(&show).unwrap();
    let base = again.base_dir();
    again.scans.sync(&again.project, &base);
    serves(&mut again, &kept, "camera (unused scans test)");
    assert!(unused::survey(&again, false, Vec::new())
        .unwrap()
        .is_empty());
}

/// Moves `left.take-<what>` of the show in `e` away at `at`, and returns its folder there.
fn removed_at(e: &Editor, what: &str, at: u64) -> PathBuf {
    let show = e.path.clone().unwrap();
    let folder = scan_root(&show).join(format!("left.take-{what}"));
    plant(&folder, what);
    let open = unused::open_of(e, false, Vec::new()).unwrap().1;
    let moved = unused::remove_from_show(&show, &open, &[folder], at).unwrap();
    assert_eq!(moved.moved.len(), 1, "{}", moved.said());
    scan_root(&show)
        .join(REMOVED)
        .join(format!("{at}-left.take-{what}"))
}

#[test]
fn removed_scans_are_offered_for_deleting_after_thirty_days_and_go_only_when_asked() {
    let dir = folder("unused-kept");
    let e = saved(&dir);
    let show = e.path.clone().unwrap();
    let month = KEPT_DAYS * 86_400;
    let moved = 1_700_000_000;
    let hold = removed_at(&e, "old", moved);
    let open = unused::open_of(&e, false, Vec::new()).unwrap().1;
    let early = unused::survey_show(&show, &open, moved + month - 60).unwrap();
    assert!(early.expired.is_empty(), "still within its days");
    let later = moved + month + 60;
    let due = unused::survey_show(&show, &open, later).unwrap();
    assert_eq!(due.expired.len(), 1);
    // Removing something else, without asking about it, leaves it.
    plant(&scan_root(&show).join("left.take-y"), "y");
    let y = [scan_root(&show).join("left.take-y")];
    unused::remove_from_show(&show, &open, &y, later).unwrap();
    assert!(hold.is_dir(), "deleted without being asked");
    let done = unused::remove_from_show(&show, &open, &due.to_delete(), later).unwrap();
    assert_eq!(done.deleted.len(), 1, "{}", done.said());
    assert!(!hold.exists());
}

#[test]
fn folders_lumap_did_not_mark_or_dated_wrongly_are_never_deleted() {
    let dir = folder("unused-unmarked");
    let e = saved(&dir);
    let show = e.path.clone().unwrap();
    let root = scan_root(&show);
    // A person's own folder in a `deleted` folder, and in lumap's, named like a date.
    let own = root.join("deleted").join("2024-12-01-left");
    plant(&own, "mine");
    let mine = root.join(REMOVED).join("2024-12-01-left");
    plant(&mine, "mine");
    // Marked by lumap, but dated before 2020, or ahead of the clock.
    let now = 1_900_000_000;
    let ancient = removed_at(&e, "ancient", 1_000_000);
    let ahead = removed_at(&e, "ahead", now + 86_400);
    let open = unused::open_of(&e, false, Vec::new()).unwrap().1;
    let survey = unused::survey_show(&show, &open, now).unwrap();
    assert!(survey.expired.is_empty(), "{:?}", survey.expired);
    let everything = [own.clone(), mine.clone(), ancient.clone(), ahead.clone()];
    unused::remove_from_show(&show, &open, &everything, now).unwrap();
    for kept in [own, mine, ancient, ahead] {
        assert!(kept.is_dir(), "{} went", kept.display());
    }
}

#[test]
fn a_removed_scan_something_names_under_its_new_name_is_never_deleted() {
    let dir = folder("unused-named-removed");
    let mut e = saved(&dir);
    let show = e.path.clone().unwrap();
    let moved = 1_700_000_000;
    let hold = removed_at(&e, "back", moved);
    // The show is pointed at the removed scan, spelled with other capitals and slashes.
    let spelled = format!(
        "show.scan\\{}\\{moved}-LEFT.take-back\\left.take-back",
        REMOVED.to_uppercase()
    );
    assert!(e.edit(|p| p.outputs[1].scan = Some(spelled)));
    let open = unused::open_of(&e, false, Vec::new()).unwrap().1;
    let later = moved + KEPT_DAYS * 86_400 + 60;
    match unused::survey_show(&show, &open, later) {
        Ok(survey) => assert!(survey.expired.is_empty(), "{:?}", survey.expired),
        // On a computer whose files are told apart by case the name is missing: refused.
        Err(why) => assert!(why.contains("not on this computer"), "{why}"),
    }
    assert!(hold.is_dir());
}

#[test]
fn what_was_moved_says_where_and_how_to_bring_it_back_and_a_folder_named_since_stays_named() {
    let dir = folder("unused-said");
    let mut e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    plant(&root.join("left.take-a"), "a");
    plant(&root.join("left.take-b"), "b");
    let survey = unused::survey(&e, false, Vec::new()).unwrap();
    assert_eq!(survey.to_move().len(), 2);
    assert!(survey.to_delete().is_empty());
    // Between the list and the click, the show comes to name one of them.
    point_at(&mut e, "left.take-b");
    let moved = unused::remove(&e, false, Vec::new(), &survey.to_move()).unwrap();
    let said = moved.said();
    assert_eq!(moved.moved.len(), 1, "{said}");
    assert!(root.join("left.take-b").join("scan.toml").is_file());
    assert_eq!(moved.stayed.len(), 1, "{said}");
    assert!(
        said.contains("left.take-b stayed where it was: something names it now"),
        "{said}"
    );
    assert!(
        said.contains(&root.join(REMOVED).display().to_string()),
        "{said}"
    );
    assert!(
        said.contains("press Put back beside it in Remove unused scans"),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "Nothing there is deleted for {KEPT_DAYS} days, and then only when you say so"
        )),
        "{said}"
    );
}

#[test]
fn no_folder_named_walkaround_anything_is_ever_listed() {
    let dir = folder("unused-walkaround");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    for name in [
        "walkaround",
        "walkaround.photos-1",
        "walkaround.take-1",
        "Walkaround-old",
        "left.take-a",
    ] {
        plant(&root.join(name), name);
    }
    assert_eq!(listed(&e), ["left.take-a"]);
}

#[test]
fn the_setlist_saved_last_counts_and_a_missing_drive_refuses_while_a_deleted_one_is_skipped() {
    use crate::settings::Settings;
    let dir = folder("unused-setlist");
    let recent = dir.join("recent.lumap.toml");
    let mut settings = Settings {
        recent: vec![recent.clone()],
        ..Settings::default()
    };
    let loaded = [dir.join("loaded.lumap.toml")];
    // No setlist: the recent list and the playlist open in the window.
    let (shows, note) = unused::known_shows(&settings, &loaded).unwrap();
    assert_eq!(shows, [recent.clone(), loaded[0].clone()]);
    assert!(note.is_none());

    // A saved setlist names a show elsewhere: it counts.
    let setlist = dir.join("tonight.lumap-setlist.toml");
    let elsewhere = dir.join("elsewhere").join("gala.lumap.toml");
    std::fs::write(
        &setlist,
        format!("[[entries]]\npath = '{}'\n", elsewhere.display()),
    )
    .unwrap();
    settings.last_setlist = Some(setlist.clone());
    let (shows, _) = unused::known_shows(&settings, &[]).unwrap();
    assert!(shows.contains(&elsewhere), "{shows:?}");

    // One on a share is never looked for: refused, and said.
    std::fs::write(
        &setlist,
        "[[entries]]\npath = '//203.0.113.9/shows/gala.lumap.toml'\n",
    )
    .unwrap();
    let why = unused::known_shows(&settings, &[]).unwrap_err();
    assert!(why.contains("a network share"), "{why}");

    // There but not a setlist: refused.
    std::fs::write(&setlist, "not a setlist {").unwrap();
    let why = unused::known_shows(&settings, &[]).unwrap_err();
    assert!(why.contains("does not read"), "{why}");

    // Deleted from a folder that is here: skipped, and said.
    std::fs::remove_file(&setlist).unwrap();
    let (shows, note) = unused::known_shows(&settings, &[]).unwrap();
    assert_eq!(shows, [recent]);
    assert!(note.unwrap().contains("no longer there"));

    // On a drive that is not here: refused.
    settings.last_setlist = Some(
        dir.join("unplugged")
            .join("stick")
            .join("show.lumap-setlist.toml"),
    );
    let why = unused::known_shows(&settings, &[]).unwrap_err();
    assert!(why.contains("its folder is not here"), "{why}");
}

#[test]
fn a_scan_an_earlier_version_names_is_never_listed_though_the_version_does_not_open() {
    let dir = folder("unused-versions");
    let e = saved(&dir);
    let root = scan_root(e.path.as_ref().unwrap());
    for name in ["left.take-old", "left.take-newer", "left.take-x"] {
        plant(&root.join(name), name);
    }
    let versions = dir.join("show.lumap.toml.history");
    std::fs::create_dir_all(&versions).unwrap();
    let mut old = e.project.clone();
    old.outputs[0].scan = Some("show.scan/left.take-old".into());
    old.save(&versions.join("old.lumap.toml")).unwrap();
    // From a newer lumap: this one cannot open it, and it may be opened there again.
    std::fs::write(
        versions.join("newer.lumap.toml"),
        "schema_version = 99\n[[outputs]]\nid = \"left\"\nscan = \"show.scan/left.take-newer\"\n",
    )
    .unwrap();
    assert_eq!(listed(&e), ["left.take-x"]);
}
