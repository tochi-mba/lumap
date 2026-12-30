//! A made show fades your own surfaces out while it plays. They are yours again, as bright as
//! they were, when it stops, when it is over, when it is removed and in the file that is saved.

use super::super::Editor;
use lumap_core::autoshow;
use lumap_core::params::ParamValue;
use lumap_core::project::{demo_project, Project};

/// The levels of the surfaces the person made, by id.
fn own(project: &Project) -> Vec<(String, f64)> {
    project
        .surfaces
        .iter()
        .filter(|s| !autoshow::is_made(&s.id))
        .map(|s| (s.id.clone(), s.opacity))
        .collect()
}

/// The demo, every surface of it fully on, with a show made for it without music.
fn made() -> (Editor, Vec<(String, f64)>) {
    let mut e = Editor::new(demo_project(), None);
    for s in &mut e.project.surfaces {
        s.opacity = 1.0;
    }
    let before = own(&e.project);
    assert!(!before.is_empty());
    e.make_show(30.0);
    assert!(e.has_made_show(), "{}", e.status);
    assert_eq!(own(&e.project), before, "making it moves nothing");
    (e, before)
}

/// Runs the show from its first cue for `seconds`, a frame every tenth of a second.
fn run(e: &mut Editor, seconds: f64) {
    assert!(e.cue_go(0, 100.0));
    let frames = (seconds * 10.0) as u32;
    for i in 1..=frames {
        let now = 100.0 + f64::from(i) / 10.0;
        e.sources.set_time(now);
        e.tick_cues(now);
    }
}

fn dark(e: &Editor) -> bool {
    own(&e.project).iter().all(|(_, level)| *level == 0.0)
}

#[test]
fn removing_the_made_show_leaves_your_surfaces_as_bright_as_they_were() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    assert!(
        dark(&e),
        "the show fades your own surfaces out while it plays"
    );
    assert!(e.clear_show());
    assert_eq!(
        e.status,
        "The made show is gone. Your own surfaces and cues are as they were."
    );
    assert_eq!(own(&e.project), before, "and that sentence is true");
}

#[test]
fn stopping_the_show_gives_your_surfaces_back_and_go_takes_them_again() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    assert!(dark(&e));
    e.cue_stop();
    assert_eq!(own(&e.project), before);
    // Stop is not the end: GO carries on, and the show fades them out again.
    run(&mut e, 10.0);
    assert!(dark(&e));
    e.cue_stop();
    assert_eq!(own(&e.project), before);
}

#[test]
fn a_show_that_plays_to_its_end_gives_your_surfaces_back() {
    let (mut e, before) = made();
    run(&mut e, 45.0);
    assert!(!e.show_is_on(), "a 30 second show is over");
    assert_eq!(own(&e.project), before);
}

#[test]
fn a_show_saved_while_it_plays_keeps_your_surfaces_in_its_file() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    assert!(dark(&e));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("party.lumap.toml");
    e.save_as(&path).unwrap();
    assert!(dark(&e), "saving does not touch the wall");
    let file = Project::load(&path).unwrap();
    assert_eq!(own(&file), before, "the file holds what is yours");
    assert_eq!(
        own(&e.with_own_levels()),
        before,
        "and so does a saved spot"
    );
}

#[test]
fn a_level_you_set_while_the_show_plays_is_yours_and_stays() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    let id = before[0].0.clone();
    assert!(e.set_param(&format!("/surface/{id}/opacity"), ParamValue::Number(0.4)));
    e.cue_stop();
    let after = own(&e.project);
    assert_eq!(after[0], (id, 0.4), "what you set is not put back over");
    assert_eq!(after[1..], before[1..]);
}

#[test]
fn undo_after_the_show_stopped_does_not_bring_the_dark_back() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    e.cue_stop();
    assert!(e.undo(), "the made show is one step");
    assert!(!e.has_made_show());
    assert_eq!(own(&e.project), before);
    assert!(e.redo());
    assert_eq!(own(&e.project), before);
}

#[test]
fn keep_my_surfaces_never_touches_them() {
    let mut e = Editor::new(demo_project(), None);
    for s in &mut e.project.surfaces {
        s.opacity = 1.0;
    }
    let before = own(&e.project);
    assert!(e.set_keep_surfaces(true));
    e.make_show(30.0);
    run(&mut e, 45.0);
    assert_eq!(own(&e.project), before);
}

#[test]
fn after_the_dark_end_your_surfaces_come_up_and_do_not_jump() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    let mut now = 110.0;
    while e.show_is_on() {
        now += 0.1;
        assert!(now < 200.0, "the show ends");
        e.sources.set_time(now);
        e.tick_cues(now);
    }
    assert!(own(&e.project).iter().all(|(_, level)| *level < 0.2));
    assert!(e.show_busy(), "every frame is drawn, or they would jump");
    e.tick_cues(now + 1.0);
    for (id, level) in own(&e.project) {
        assert!((0.3..0.7).contains(&level), "{id} is half way: {level}");
    }
    e.tick_cues(now + 2.5);
    assert_eq!(own(&e.project), before);
}

#[test]
fn a_surface_renamed_while_the_show_plays_still_gets_its_level_back() {
    let (mut e, _) = made();
    run(&mut e, 10.0);
    e.rename("logo", "badge").unwrap();
    assert!(e.undo() && e.redo());
    e.cue_stop();
    assert_eq!(e.project.surface("badge").unwrap().opacity, 1.0);
}

#[test]
fn a_paused_show_gives_nothing_back() {
    let (mut e, _) = made();
    run(&mut e, 10.0);
    assert!(e.pause_show(110.0));
    for i in 1..100 {
        e.tick_cues(110.0 + f64::from(i));
    }
    assert!(dark(&e));
}

#[test]
fn a_look_of_your_own_that_is_dark_stays_dark() {
    let (mut e, _) = made();
    run(&mut e, 10.0);
    // Your own cue, stored with your surfaces off, goes after the made one.
    let id = e.store_cue("all off", 0.0);
    let index = e.project.cues.iter().position(|c| c.id == id).unwrap();
    assert!(e.cue_go(index, 120.0));
    for i in 1..100 {
        e.tick_cues(120.0 + f64::from(i) / 10.0);
    }
    e.cue_stop();
    assert!(dark(&e), "your cue asked for it");
}

#[test]
fn a_scrub_back_and_a_stop_give_them_back_too() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    assert!(e.seek_show(20.0, 110.0));
    e.tick_cues(111.0);
    e.cue_stop();
    assert_eq!(own(&e.project), before);
}

#[test]
fn a_try_put_back_after_it_stopped_the_show_leaves_them_as_they_were() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    let rule = lumap_core::rules::Rule {
        id: "t".into(),
        name: "t".into(),
        enabled: true,
        trigger: lumap_core::rules::RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions: Vec::new(),
        cooldown_seconds: 0.0,
    };
    e.try_preview_rule("t", &rule, 110.0, std::time::Instant::now())
        .unwrap();
    e.cue_stop();
    e.restore_any_rule_try();
    assert_eq!(own(&e.project), before);
}

#[test]
fn undoing_the_making_while_a_scene_fades_does_not_leave_them_dark() {
    let (mut e, before) = made();
    run(&mut e, 1.0);
    let part_way = |(_, level): &(String, f64)| *level > 0.0 && *level < 1.0;
    assert!(own(&e.project).iter().all(part_way), "the scene fades in");
    assert!(e.undo());
    assert!(!e.has_made_show());
    for i in 1..=100 {
        let now = 101.0 + f64::from(i) / 10.0;
        e.sources.set_time(now);
        e.tick_cues(now);
    }
    assert_eq!(own(&e.project), before);
}

#[test]
fn a_surface_deleted_while_the_show_plays_comes_back_with_undo_as_bright_as_it_was() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    e.edit(|p| p.surfaces.retain(|s| s.id != "logo"));
    e.cue_stop();
    assert!(e.undo());
    assert_eq!(own(&e.project), before);
}

#[test]
fn a_cue_held_for_a_photo_keeps_its_picture_until_the_show_is_stopped() {
    let (mut e, before) = made();
    run(&mut e, 10.0);
    e.cue_stop_for_a_photo();
    for i in 1..50 {
        e.tick_cues(110.0 + f64::from(i) / 10.0);
    }
    assert!(dark(&e), "the photo is of the cue");
    e.cue_stop();
    assert_eq!(own(&e.project), before);
}
