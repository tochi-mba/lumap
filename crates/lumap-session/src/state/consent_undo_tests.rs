//! Only a person's tick turns a camera, microphone or internet permission on: Undo, Redo, a
//! rule's step, a rule's try put back, a tick that could not be kept, a close with an untick
//! waiting and a show file that cannot be found for a moment never turn one on.

use super::{KEPT_NOW, LEFT_BESIDE, NOT_KEPT, RETRY_PAUSE};
use crate::consents::{self, ConsentBook};
use crate::state::Editor;
use lumap_core::companion::CompanionConfig;
use lumap_core::project::{demo_project, Project};
use lumap_core::rules::{Notification, Rule, RuleAction, RuleTrigger};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A fresh folder of this test's own inside the test sandbox.
fn sandboxed(name: &str) -> PathBuf {
    let dir = crate::folders::sandbox_root().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A show whose file turns on the companion's camera view and the microphone.
fn sent_show(path: &Path) {
    let mut p: Project = demo_project();
    p.companion.allow_camera_view = true;
    p.companion.mic.enabled = true;
    p.save(path).unwrap();
}

fn open(path: &Path, computer: &Path) -> Editor {
    Editor::open_in(
        path,
        lumap_sources::live_input::camera::backend(),
        Some(computer.to_path_buf()),
    )
    .unwrap()
}

/// What a tick box in the AI Companion card does.
fn tick(e: &mut Editor, f: impl FnOnce(&mut CompanionConfig)) -> bool {
    e.by_consent_control(|e| e.companion_settings(f))
}

/// What the book agrees to for `show` now (nothing when it names nothing).
fn agreed(computer: &Path, show: &Path) -> consents::ShowConsents {
    ConsentBook::load(computer)
        .shows
        .get(&consents::show_key(show))
        .cloned()
        .unwrap_or_default()
}

/// A while after `now`: past the pause between two reads of the book.
fn later(now: Instant) -> Instant {
    now + RETRY_PAUSE + Duration::from_secs(1)
}

#[test]
fn undo_and_redo_never_turn_back_on_a_camera_another_window_unticked() {
    let dir = sandboxed("consents-undo-other-window");
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    sent_show(&show);
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    // Window A moves a wall.
    assert!(a.edit(|p| p.surfaces[0].opacity = 0.25));
    // Window B, on the same show, unticks the camera.
    let mut b = open(&show, &computer);
    assert!(b.project.companion.allow_camera_view);
    assert!(b.companion_settings(|c| c.allow_camera_view = false));
    assert!(!agreed(&computer, &show).camera_view);
    // Within three seconds A reads the book and turns it off too.
    a.keep_consents_at(later(Instant::now()));
    assert!(!a.project.companion.allow_camera_view);
    // Ctrl+Z in A takes the wall move back; the camera stays off, here and in the book.
    assert!(a.undo());
    assert!((a.project.surfaces[0].opacity - 0.25).abs() > 1e-6);
    assert!(!a.project.companion.allow_camera_view, "{}", a.status);
    assert!(!agreed(&computer, &show).camera_view);
    assert!(
        a.status
            .contains("Only your own tick turns on the companion looking"),
        "{}",
        a.status
    );
    // And Redo.
    assert!(a.redo());
    assert!((a.project.surfaces[0].opacity - 0.25).abs() < 1e-6);
    assert!(!a.project.companion.allow_camera_view);
    assert!(!agreed(&computer, &show).camera_view);
    // A frame later nothing has changed, and the next open keeps it off.
    a.keep_consents_at(later(later(Instant::now())));
    assert!(!a.project.companion.allow_camera_view);
    drop((a, b));
    assert!(!open(&show, &computer).project.companion.allow_camera_view);
}

#[test]
fn undo_after_a_broken_book_was_set_aside_turns_nothing_back_on() {
    let dir = sandboxed("consents-undo-set-aside");
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    sent_show(&show);
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    assert!(a.edit(|p| p.surfaces[0].opacity = 0.25));
    // The book breaks; ticking the microphone sets it aside, and the camera follows it off.
    std::fs::write(computer.join(consents::FILE_NAME), "shows = [half").unwrap();
    assert!(tick(&mut a, |c| c.mic.enabled = true));
    assert!(!a.project.companion.allow_camera_view);
    assert!(a.project.companion.mic.enabled);
    // Every undo after that leaves the camera off and never writes a tick for it.
    while a.undo() {
        assert!(!a.project.companion.allow_camera_view, "{}", a.status);
        assert!(!agreed(&computer, &show).camera_view);
    }
    assert!(
        !a.project.companion.mic.enabled,
        "undoing a tick is an untick"
    );
    assert!(!agreed(&computer, &show).microphone);
    while a.redo() {
        assert!(!a.project.companion.allow_camera_view);
        assert!(!a.project.companion.mic.enabled, "redo is not a tick");
    }
    let book = agreed(&computer, &show);
    assert!(!book.camera_view && !book.microphone, "{book:?}");
}

fn rule(actions: Vec<RuleAction>) -> Rule {
    Rule {
        id: "r".into(),
        name: "r".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: true,
        actions,
        cooldown_seconds: 0.0,
    }
}

/// Window A with the camera ticked and kept, and window B that then unticks it.
fn ticked_then_unticked_elsewhere(name: &str) -> (Editor, Editor, PathBuf, PathBuf) {
    let dir = sandboxed(name);
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    sent_show(&show);
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    let b = open(&show, &computer);
    (a, b, computer, show)
}

#[test]
fn a_rules_undo_step_and_its_try_put_back_never_bring_a_withdrawn_camera_back() {
    let (mut a, mut b, computer, show) = ticked_then_unticked_elsewhere("consents-rule-undo");
    a.add_rule(rule(vec![RuleAction::ShowSurface {
        surface: "logo".into(),
        visible: false,
    }]));
    assert!(a.dispatch_notification(Notification::new("doorbell", "Door", ""), 1.0) > 0);
    assert!(b.companion_settings(|c| c.allow_camera_view = false));
    a.keep_consents_at(later(Instant::now()));
    assert!(!a.project.companion.allow_camera_view);
    // The rule's step taken back.
    assert!(a.undo());
    assert!(a.project.surface("logo").unwrap().visible);
    assert!(!a.project.companion.allow_camera_view);
    assert!(a.redo());
    assert!(!a.project.companion.allow_camera_view);
    assert!(!agreed(&computer, &show).camera_view);

    // A rule's try, put back after ten seconds, from a show that still had the camera on.
    let (mut a, mut b, computer, show) = ticked_then_unticked_elsewhere("consents-rule-try");
    a.add_rule(rule(vec![RuleAction::Blackout { on: true }]));
    let now = Instant::now();
    a.try_rule("r", 1.0, now).unwrap();
    assert!(a.project.blackout);
    assert!(b.companion_settings(|c| c.allow_camera_view = false));
    a.keep_consents_at(later(now));
    assert!(!a.project.companion.allow_camera_view);
    assert!(a.tick_rule_tries(now + Duration::from_secs(11)));
    assert!(!a.project.blackout, "the show is put back");
    assert!(!a.project.companion.allow_camera_view, "{}", a.status);
    assert!(!agreed(&computer, &show).camera_view);
}

#[test]
fn an_untick_waiting_at_close_is_applied_at_the_next_start() {
    let dir = sandboxed("consents-close-pending");
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    sent_show(&show);
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    // Another lumap holds the book; the untick waits.
    let held = crate::folders::hold_lock(&computer.join(consents::LOCK_FILE)).unwrap();
    assert!(a.companion_settings(|c| c.allow_camera_view = false));
    assert!(a.status.contains(NOT_KEPT), "{}", a.status);
    // The window closes a moment later, inside the pause between tries.
    a.write_kept(f64::INFINITY);
    assert!(a.status.contains(LEFT_BESIDE), "{}", a.status);
    assert!(!a.status.contains(NOT_KEPT), "{}", a.status);
    assert!(a.consents.unkept.is_empty());
    let left: Vec<_> = std::fs::read_dir(&computer)
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(consents::pending::PREFIX)
        })
        .collect();
    assert_eq!(left.len(), 1, "one file of waiting unticks");
    let text = std::fs::read_to_string(left[0].path()).unwrap();
    assert!(text.contains("camera_view = true"), "{text}");
    assert!(
        !text.contains("microphone = true"),
        "only the untick: {text}"
    );
    drop(a);
    // Still held: the book itself still says yes, but nothing reading it agrees.
    let written = std::fs::read_to_string(computer.join(consents::FILE_NAME)).unwrap();
    assert!(written.contains("camera_view = true"), "{written}");
    assert!(!consents::agreed_now(&show, &computer).unwrap().camera_view);
    drop(held);
    // The next start puts the untick in the book before the show opens.
    let again = open(&show, &computer);
    assert!(!again.project.companion.allow_camera_view);
    assert!(!agreed(&computer, &show).camera_view);
    assert!(std::fs::read_dir(&computer).unwrap().flatten().all(|e| !e
        .file_name()
        .to_string_lossy()
        .starts_with(consents::pending::PREFIX)));
}

#[test]
fn a_tick_that_cannot_be_kept_at_once_is_put_back_off_and_never_tried_again() {
    let dir = sandboxed("consents-tick-not-retried");
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    sent_show(&show);
    let mut a = open(&show, &computer);
    let held = crate::folders::hold_lock(&computer.join(consents::LOCK_FILE)).unwrap();
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    assert!(!a.project.companion.allow_camera_view, "{}", a.status);
    assert!(
        a.status
            .contains("Your tick of the companion looking through the camera"),
        "{}",
        a.status
    );
    assert!(!a.status.contains(NOT_KEPT), "nothing waits: {}", a.status);
    assert!(a.consents.unkept.is_empty());
    // The book is free again; frames go by: the tick is not written.
    drop(held);
    let start = Instant::now();
    for step in 1..=3u32 {
        a.keep_consents_at(start + RETRY_PAUSE * step);
    }
    assert!(!a.project.companion.allow_camera_view);
    assert!(!agreed(&computer, &show).camera_view);
    // Ticked again, it is kept.
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    assert!(a.project.companion.allow_camera_view);
    assert!(agreed(&computer, &show).camera_view);
}

#[test]
fn a_show_file_that_cannot_be_found_for_a_moment_changes_nothing() {
    let dir = sandboxed("consents-unresolvable");
    let computer = dir.join("this-computer");
    // Reached by a path that names a folder and goes back out of it, as a share's can.
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let real = dir.join("mine.lumap.toml");
    let show = dir.join("sub").join("..").join("mine.lumap.toml");
    sent_show(&real);
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    assert!(agreed(&computer, &real).camera_view);
    // The share drops: the file is not there for a moment.
    let away = dir.join("away.lumap.toml");
    std::fs::rename(&real, &away).unwrap();
    assert_eq!(consents::agreed_now(&show, &computer), None, "unknown");
    let start = Instant::now();
    a.keep_consents_at(later(start));
    assert!(a.project.companion.allow_camera_view, "{}", a.status);
    assert!(!a.status.contains("no longer agrees"), "{}", a.status);
    // An untick made meanwhile waits rather than going under another name.
    assert!(a.companion_settings(|c| c.allow_camera_view = false));
    assert!(a.status.contains(NOT_KEPT), "{}", a.status);
    std::fs::rename(&away, &real).unwrap();
    a.keep_consents_at(later(later(start)));
    assert!(!agreed(&computer, &real).camera_view);
    assert!(a.status.contains(KEPT_NOW), "{}", a.status);
    assert!(a.consents.unkept.is_empty());
}

#[test]
fn kept_now_replaces_the_unreadable_book_sentence() {
    let dir = sandboxed("consents-unreadable-replaced");
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    sent_show(&show);
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    // The book is there but cannot be read (here: a folder in its place).
    let book = computer.join(consents::FILE_NAME);
    std::fs::remove_file(&book).unwrap();
    std::fs::create_dir_all(&book).unwrap();
    assert!(a.companion_settings(|c| c.allow_camera_view = false));
    let unreadable = "not kept until the book can be read again";
    assert!(a.status.contains(unreadable), "{}", a.status);
    std::fs::remove_dir_all(&book).unwrap();
    a.keep_consents_at(later(Instant::now()));
    assert!(a.status.contains(KEPT_NOW), "{}", a.status);
    assert!(!a.status.contains(unreadable), "{}", a.status);
    assert!(!agreed(&computer, &show).camera_view);
}
