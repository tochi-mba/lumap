use super::reader::{News, Reader};
use super::*;
use lumap_core::project::demo_project;

const DAY_MS: u64 = 86_400_000;
/// 21 December 2026, 12:00 UTC, in milliseconds.
const NOON: u64 = 1_797_854_400_000;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(&dir.path().join("gala.lumap.toml"), 0);
    (dir, store)
}

/// Keeps a show called `name`, `ms` after 1970.
fn keep(store: &Store, name: &str, why: Why, ms: u64) -> Option<PathBuf> {
    store
        .keep_at(&format!("name = \"{name}\"\n"), ms / 1000, why, ms)
        .unwrap()
}

/// What the copies hold, newest first.
fn names(store: &Store) -> Vec<String> {
    let all = store.all().unwrap();
    let name = |v: &Version| body_of(&v.file).unwrap().replace(['\n', '"'], "");
    all.iter().map(|v| name(v).replace("name = ", "")).collect()
}

#[test]
fn a_copy_says_what_it_is_and_opens_as_a_show() {
    let (_dir, store) = store();
    let text = demo_project().to_toml().unwrap();
    let file = store
        .keep_at(&text, NOON / 1000, Why::Played, NOON)
        .unwrap()
        .unwrap();
    assert_eq!(
        file.file_name().unwrap(),
        "2026-12-21_12-00-00_played-live.lumap.toml"
    );
    assert_eq!(
        Project::load(&file).unwrap(),
        Project::from_toml(&text).unwrap()
    );
    assert_eq!(body_of(&file).unwrap(), text);
    let read = Version::read(&file).unwrap();
    assert_eq!((read.at, read.why), (NOON / 1000, Why::Played));
    assert!(read.is_ours());
    // Nothing half-written is left beside it.
    let inside = std::fs::read_dir(store.folder()).unwrap().flatten();
    assert!(inside
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .all(|n| !n.contains(".tmp")));
}

#[test]
fn the_same_show_twice_is_kept_once_but_one_played_live_is_kept_too() {
    let (_dir, store) = store();
    assert!(keep(&store, "a", Why::Saved, NOON).is_some());
    assert!(keep(&store, "a", Why::Saved, NOON + 1000).is_none());
    assert!(keep(&store, "a", Why::Played, NOON + 2000).is_some());
    assert!(keep(&store, "a", Why::Played, NOON + 3000).is_none());
    assert!(keep(&store, "a", Why::Played, NOON + DAY_MS).is_some());
    assert!(keep(&store, "b", Why::Saved, NOON + DAY_MS).is_some());
    // Going back to a show kept before the newest is a version again.
    assert!(keep(&store, "a", Why::Saved, NOON + DAY_MS + 5000).is_some());
    // The very file kept before is not.
    assert!(keep(&store, "b", Why::Saved, NOON + DAY_MS).is_none());
    assert_eq!(names(&store), ["a", "b", "a", "a", "a"]);
}

#[test]
fn two_of_one_second_have_names_and_an_order_of_their_own() {
    let (_dir, store) = store();
    let a = keep(&store, "a", Why::Saved, NOON).unwrap();
    let b = keep(&store, "b", Why::Saved, NOON).unwrap();
    // The clock went back an hour: still the newest.
    let c = keep(&store, "c", Why::Saved, NOON - 3_600_000).unwrap();
    assert!(a != b && b != c);
    assert_eq!(names(&store), ["c", "b", "a"]);
}

#[test]
fn old_ones_go_with_their_pictures_and_only_those_lumap_made() {
    let (_dir, store) = store();
    // Two a day for seventy days.
    let mut first = None;
    for day in 0..70 {
        for n in 0..2 {
            let ms = NOON + day * DAY_MS + n * 60_000;
            let file = keep(&store, &format!("{day}-{n}"), Why::Saved, ms).unwrap();
            std::fs::write(picture_beside(&file), "picture").unwrap();
            first.get_or_insert(file);
        }
    }
    let first = first.unwrap();
    // Somebody's own: a renamed copy, a show saved in there, and a note.
    let renamed = store.folder().join("the good one.lumap.toml");
    std::fs::rename(&first, &renamed).unwrap();
    let theirs = store.folder().join("mine.lumap.toml");
    std::fs::write(&theirs, "name = \"mine\"\n").unwrap();
    let note = store.folder().join("notes.txt");
    std::fs::write(&note, "read me").unwrap();

    let today = NOON + 69 * DAY_MS + 3_600_000;
    store.prune_at(today);
    for kept in [&renamed, &theirs, &note] {
        assert!(kept.is_file(), "{}", kept.display());
    }
    let left = names(&store);
    let mut want: Vec<String> = Vec::new();
    // The last twenty: ten whole days.
    for day in (60..70).rev() {
        want.extend((0..2).rev().map(|n| format!("{day}-{n}")));
    }
    // Then the first of each day, for sixty days counting today.
    want.extend((10..60).rev().map(|day| format!("{day}-0")));
    want.push("0-0".into()); // the renamed one
    assert_eq!(left, want);
    let pictures = std::fs::read_dir(store.folder()).unwrap().flatten();
    let pictures = pictures.filter(|e| e.path().extension().is_some_and(|x| x == "png"));
    // One of the renamed copy stays under its old name: it is not lumap's to know.
    assert_eq!(pictures.count(), want.len());
    // Again, and nothing more goes.
    store.prune_at(today);
    assert_eq!(names(&store), want);
}

#[test]
fn a_show_saved_over_another_starts_a_list_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("gala.lumap.toml");
    let save = |name: &str, arrives: bool| {
        let new = format!("name = \"{name}\"\n");
        let before = Before::read(&show, &new, arrives);
        before.keep().unwrap();
        std::fs::write(&show, new).unwrap();
        before.saved().unwrap();
    };
    save("mine 1", true);
    save("mine 2", false);
    save("other 1", true);
    save("other 2", false);
    save("other 3", false);
    let store = Store::of(&show);
    let listed = store.listed().unwrap();
    let former: Vec<bool> = listed.iter().map(|(_, former)| *former).collect();
    assert_eq!(names(&store), ["other 2", "other 1", "mine 2", "mine 1"]);
    assert_eq!(former, [false, false, true, true]);
    assert_eq!(listed[2].0.why, Why::Replaced);
    // A show of the same name but another ending has a folder of its own.
    assert_ne!(
        Store::of(&show).folder(),
        Store::of(&dir.path().join("gala.toml")).folder()
    );
}

#[test]
fn a_copy_never_holds_a_token_or_a_home_address() {
    let old = "schema_version = 2\nname = \"old\"\n\n[[smart_home.targets]]\nid = \"ha\"\n\
               name = \"Home\"\nurl = \"http://homeassistant.local:8123\"\n\
               bearer_token = \"SECRET-TOKEN\"\nis_home_assistant = true\n";
    let kept = fit_to_keep(old.as_bytes()).unwrap();
    assert!(!kept.contains("SECRET-TOKEN"), "{kept}");
    assert_eq!(Project::from_toml(&kept).unwrap().name, "old");
    // One that does not read cannot be cleaned, so it is refused, and its words are not told.
    let broken = old.replace("[[smart_home.targets]]", "[[smart_home.targets");
    let why = fit_to_keep(broken.as_bytes()).unwrap_err();
    assert!(!why.contains("SECRET"), "{why}");
    // Broken without any of it, it is kept as it is: it may be mended by hand.
    assert_eq!(fit_to_keep(b"name = \"half").unwrap(), "name = \"half");
}

#[test]
fn an_older_format_is_kept_as_it_was_written() {
    let old = "# by hand\n[[outputs]]\nid = \"a\"\nsize = [640, 360]\n";
    assert_eq!(fit_to_keep(old.as_bytes()).unwrap(), old);
    let with_mark = format!("\u{feff}{old}");
    assert_eq!(fit_to_keep(with_mark.as_bytes()).unwrap(), old);
}

#[test]
fn a_folder_that_cannot_be_made_is_said_and_breaks_nothing() {
    let (_dir, store) = store();
    std::fs::write(store.folder(), "a file in its place").unwrap();
    let why = store
        .keep_at("name = \"a\"\n", NOON / 1000, Why::Saved, NOON)
        .unwrap_err();
    assert!(why.contains("gala.lumap.toml.history"), "{why}");
    assert_eq!(
        std::fs::read_to_string(store.folder()).unwrap(),
        "a file in its place"
    );
}

#[test]
fn the_copies_beside_a_show_are_found_for_the_scans_they_name() {
    let (dir, store) = store();
    let mut show = demo_project();
    show.outputs[0].scan = Some("gala.scan/left".into());
    let file = store.keep(&show.to_toml().unwrap(), 5, Why::Saved).unwrap();
    keep(&store, "half\" = ", Why::Saved, NOON);
    // One that does not open as a show is no reason to refuse.
    assert_eq!(beside(dir.path()), [file.unwrap()]);
}

#[test]
fn the_list_is_read_newest_first_with_what_differs_and_a_picture_of_each() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gala.lumap.toml");
    let now = Project::from_toml(&demo_project().to_toml().unwrap()).unwrap();
    let mut old = now.clone();
    old.master = 0.5;
    old.outputs[0].scan = Some("gone.scan/left".into());
    let store = Store::of(&path);
    let secs = now_secs();
    store
        .keep(&old.to_toml().unwrap(), secs, Why::Saved)
        .unwrap();
    store
        .keep(&now.to_toml().unwrap(), secs, Why::Played)
        .unwrap();
    store.keep("name = \"half", secs, Why::Saved).unwrap();

    let reader = Reader::start(path, Some(now), || ());
    let mut rows = Vec::new();
    let mut pictures = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while pictures.len() < 3 && std::time::Instant::now() < deadline {
        for news in reader.news() {
            match news {
                News::Rows(read) => rows = read.unwrap(),
                News::Picture(file, drawn) => pictures.push((file, drawn.is_some())),
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(rows.len(), 3);
    assert!(rows[0].broken.is_some());
    assert!(rows[1].same && rows[1].why == Why::Played && rows[1].no_scan.is_empty());
    assert!(!rows[2].same && rows[2].what.contains("other settings"));
    assert_eq!(rows[2].no_scan, [demo_project().outputs[0].id.clone()]);
    // Three of one second are still told apart.
    let mut said: Vec<&str> = rows.iter().map(|r| r.when.as_str()).collect();
    said.sort_unstable();
    said.dedup();
    assert_eq!(said.len(), 3);
    let drawn: Vec<bool> = pictures.iter().map(|(_, drawn)| *drawn).collect();
    assert_eq!(drawn, [false, true, true]);
    assert!(
        picture_beside(&rows[1].file).is_file(),
        "kept for next time"
    );
}
