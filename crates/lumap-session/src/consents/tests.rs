//! Tests of [`super`].

use super::*;

fn all_on(c: &mut Project) {
    c.companion.allow_camera_view = true;
    c.companion.mic.enabled = true;
}

#[test]
fn a_file_alone_turns_nothing_on_and_says_what_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("sent.lumap.toml");
    let mut p = Project::default();
    all_on(&mut p);
    let said = gate(&mut p, Some(&show), Some(dir.path())).unwrap();
    assert!(!p.companion.allow_camera_view && !p.companion.mic.enabled);
    assert!(said.contains("Allow AI to access live camera"), "{said}");
    assert!(said.contains("Listen through microphone"), "{said}");
    assert!(ConsentBook::load(dir.path()).migrated);
}

#[test]
fn a_show_opened_here_before_keeps_its_consent_once_and_for_good() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("mine.lumap.toml");
    std::fs::write(&show, "").unwrap();
    let mut settings = crate::settings::Settings::default();
    settings.push_recent(&show);
    settings.save_to(&dir.path().join("settings.toml")).unwrap();
    let mut p = Project::default();
    all_on(&mut p);
    assert_eq!(gate(&mut p, Some(&show), Some(dir.path())), None);
    assert!(p.companion.allow_camera_view && p.companion.mic.enabled);
    let book = ConsentBook::load(dir.path());
    assert!(book.opened_before.is_empty());
    assert!(book.shows[&show_key(&show)].camera_view);
}

/// A settings folder whose recent list holds `show`, a file that turns everything on.
fn recent_show(dir: &Path) -> (PathBuf, Project) {
    let show = dir.join("sent.lumap.toml");
    std::fs::write(&show, "").unwrap();
    let mut settings = crate::settings::Settings::default();
    settings.push_recent(&show);
    settings.save_to(&dir.join("settings.toml")).unwrap();
    let mut p = Project::default();
    all_on(&mut p);
    (show, p)
}

#[test]
fn a_book_that_cannot_be_read_is_set_aside_and_agrees_to_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (show, mut p) = recent_show(dir.path());
    // Written half, or by a hand: not a book.
    let broken = "migrated = \"half a wri";
    std::fs::write(dir.path().join(FILE_NAME), broken).unwrap();
    let said = gate(&mut p, Some(&show), Some(dir.path()));
    assert!(said.is_some(), "the recent show is not taken as agreed");
    assert!(!p.companion.allow_camera_view && !p.companion.mic.enabled);
    let aside = std::fs::read_to_string(dir.path().join("consents.bad.toml")).unwrap();
    assert_eq!(aside, broken, "the old book is kept as it was");
    // A second broken book gets the next number and the first copy stays.
    std::fs::write(dir.path().join(FILE_NAME), broken).unwrap();
    let _ = ConsentBook::load(dir.path());
    assert!(dir.path().join("consents.bad.2.toml").exists());
    assert!(dir.path().join("consents.bad.toml").exists());
}

#[test]
fn a_lost_book_never_takes_the_recent_shows_as_agreed_again() {
    let dir = tempfile::tempdir().unwrap();
    let (show, mut p) = recent_show(dir.path());
    // A book an earlier lumap wrote: migrated, nothing agreed, no marker beside it.
    std::fs::write(dir.path().join(FILE_NAME), "migrated = true\n").unwrap();
    assert!(ConsentBook::load(dir.path()).opened_before.is_empty());
    assert!(dir.path().join(MIGRATED_FILE).exists());
    std::fs::remove_file(dir.path().join(FILE_NAME)).unwrap();
    let said = gate(&mut p, Some(&show), Some(dir.path()));
    assert!(said.is_some(), "the file alone turns nothing on");
    assert!(!p.companion.allow_camera_view && !p.companion.mic.enabled);
    assert!(ConsentBook::load(dir.path()).opened_before.is_empty());
}

#[test]
fn the_book_is_written_whole_over_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut book = ConsentBook {
        migrated: true,
        ..ConsentBook::default()
    };
    book.set(
        "a",
        ShowConsents {
            camera_view: true,
            ..ShowConsents::default()
        },
    );
    book.save(dir.path()).unwrap();
    book.set(
        "b",
        ShowConsents {
            microphone: true,
            ..ShowConsents::default()
        },
    );
    book.save(dir.path()).unwrap();
    assert_eq!(ConsentBook::load(dir.path()), book);
    let left: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            Path::new(n)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("tmp"))
        })
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// A fresh folder of this test's own inside the test sandbox.
fn sandboxed(name: &str) -> PathBuf {
    let dir = crate::folders::sandbox_root().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn camera() -> ShowConsents {
    ShowConsents {
        camera_view: true,
        ..ShowConsents::default()
    }
}

fn microphone() -> ShowConsents {
    ShowConsents {
        microphone: true,
        ..ShowConsents::default()
    }
}

#[test]
fn two_writers_interleaved_keep_both_shows_ticks() {
    let dir = sandboxed("consents-two-writers");
    let mut first = ConsentBook::load(&dir);
    first.set("show-old", camera());
    first.save(&dir).unwrap();
    // Two lumaps read the same book, then each keeps a tick for its own show.
    let mut editor = ConsentBook::load(&dir);
    let mut command = ConsentBook::load(&dir);
    editor.set("show-a", camera());
    editor.save(&dir).unwrap();
    command.set("show-b", microphone());
    command.save(&dir).unwrap();
    // The editor then unticks the old show: the command's tick still stays.
    editor.set("show-old", ShowConsents::default());
    editor.save(&dir).unwrap();
    let book = ConsentBook::load(&dir);
    assert_eq!(book.shows.get("show-a"), Some(&camera()), "{book:?}");
    assert_eq!(book.shows.get("show-b"), Some(&microphone()), "{book:?}");
    assert!(!book.shows.contains_key("show-old"), "{book:?}");
}

#[test]
fn a_lock_held_by_another_writer_writes_nothing() {
    let dir = sandboxed("consents-held-lock");
    let mut book = ConsentBook::load(&dir);
    book.set("show-a", camera());
    book.save(&dir).unwrap();
    // Another lumap holds the lock for longer than a writer waits.
    let held = crate::folders::hold_lock(&dir.join(LOCK_FILE)).unwrap();
    let mut late = ConsentBook::load(&dir);
    late.set("show-b", microphone());
    assert!(late
        .save_within(&dir, std::time::Duration::from_millis(50))
        .is_err());
    drop(held);
    let kept = ConsentBook::load(&dir);
    assert!(!kept.shows.contains_key("show-b"), "{kept:?}");
    assert_eq!(kept.shows.get("show-a"), Some(&camera()));
}

#[test]
fn a_missing_book_with_the_marker_there_adopts_nothing_from_an_old_copy() {
    let dir = sandboxed("consents-missing-with-marker");
    let (show, mut p) = recent_show(&dir);
    // First run: the recent show is noted as opened before, the marker written.
    let mut held = ConsentBook::load(&dir);
    assert_eq!(held.opened_before, vec![show_key(&show)]);
    assert!(dir.join(MIGRATED_FILE).exists());
    // The book is lost while this copy is still in memory, then the copy keeps a tick.
    std::fs::remove_file(dir.join(FILE_NAME)).unwrap();
    held.set("another-show", camera());
    held.save(&dir).unwrap();
    let book = ConsentBook::load(&dir);
    assert!(book.opened_before.is_empty(), "{book:?}");
    // So the recent show is not taken as agreed when it opens.
    assert!(gate(&mut p, Some(&show), Some(&dir)).is_some());
    assert!(!p.companion.allow_camera_view && !p.companion.mic.enabled);
}

#[test]
fn a_change_is_put_on_the_book_switch_by_switch() {
    let dir = sandboxed("consents-switch-by-switch");
    let show = dir.join("both.lumap.toml");
    std::fs::write(&show, "").unwrap();
    let mut first = ConsentBook::load(&dir);
    first.set(&show_key(&show), camera());
    first.save(&dir).unwrap();
    // One window unticks the camera; another, whose copy still has it on, ticks the mic.
    let both = camera().and(&microphone());
    let off = Change {
        path: show.clone(),
        before: camera(),
        now: ShowConsents::default(),
    };
    keep(&dir, &[off], LOCK_WAIT).unwrap();
    let on = Change {
        path: show.clone(),
        before: camera(),
        now: both,
    };
    let (_, book) = keep(&dir, &[on], LOCK_WAIT).unwrap();
    assert_eq!(book.shows.get(&show_key(&show)), Some(&microphone()));
    let read = ConsentBook::load(&dir);
    assert_eq!(read.shows.get(&show_key(&show)), Some(&microphone()));
}

#[test]
fn the_sentence_names_each_switch_once() {
    let mut off = ShowConsents {
        internet: ["weather".to_string()].into(),
        ..ShowConsents::default()
    };
    let said = off.opening_sentence().unwrap();
    assert!(said.contains("internet weather for weather"), "{said}");
    assert!(!said.contains("AI Companion"), "{said}");
    off.camera_view = true;
    let said = off.opening_sentence().unwrap();
    assert!(said.ends_with("widget's settings."), "{said}");
    assert_eq!(ShowConsents::default().opening_sentence(), None);
    assert_eq!(and_list(&["a", "b", "c"]), "a, b and c");
}
