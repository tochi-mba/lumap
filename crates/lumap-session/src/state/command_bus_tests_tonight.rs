use super::tonight::{TONIGHT_LINES, TONIGHT_UNDOABLE};
use super::*;
use lumap_core::companion::ambient::PieceWhat;
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::companion::CompanionMood;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;
use std::sync::Arc;

fn comp_editor() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e.project.companion.speak_audio = false;
    e.set_surface_nicknames("logo", &["the shelf".into()])
        .unwrap();
    // 2026-12-18 21:14:00 local
    e.bus.clock_override_local_secs = Some(1_797_628_440);
    e
}

#[test]
fn companion_own_bus_commands_run_and_apply_cleanly() {
    let mut e = comp_editor();
    let ask = |e: &mut Editor, cmd: Command| {
        e.dispatch(
            CommandEnvelope::new(Actor::Companion(CompanionAsker::Phone), cmd),
            1.0,
        )
    };

    // CompanionMove by nickname ("the shelf"), mood, look_at, quiet, card.
    ask(
        &mut e,
        Command::CompanionMove {
            x: None,
            y: None,
            surface: Some("the shelf".into()),
            size: None,
            instant: true,
        },
    )
    .unwrap();
    ask(
        &mut e,
        Command::CompanionMood {
            mood: CompanionMood::Happy,
        },
    )
    .unwrap();
    assert_eq!(e.companion.mood, CompanionMood::Happy);

    let ray = ask(
        &mut e,
        Command::CompanionLookAt {
            target: Some("the shelf".into()),
        },
    )
    .unwrap();
    assert!(
        ray.message.as_deref().unwrap_or("").contains("Looking at"),
        "{ray:?}"
    );

    ask(
        &mut e,
        Command::CompanionCard {
            title: "Tea".into(),
            body: "Ready in 3 minutes".into(),
            bullets: vec!["kettle".into()],
            progress: Some(0.5),
            clear: false,
        },
    )
    .unwrap();
    assert_eq!(
        e.companion.card.as_ref().map(|c| c.title.as_str()),
        Some("Tea")
    );

    ask(
        &mut e,
        Command::CompanionQuiet {
            minutes: Some(60),
            quiet: None,
        },
    )
    .unwrap();
    assert!(e.companion.tell.is_quiet());

    ask(
        &mut e,
        Command::CompanionQuiet {
            minutes: None,
            quiet: Some(false),
        },
    )
    .unwrap();
    assert!(!e.companion.tell.is_quiet());
}

#[test]
fn companion_bus_enforces_three_rights_groups_and_guest_cooldown() {
    let mut e = comp_editor();

    // Never is always refused, even on dry_run or dispatch_approved.
    let scan = CommandEnvelope::new(Actor::Companion(CompanionAsker::Owner), Command::ScanAll);
    assert!(e.dispatch(scan.clone(), 1.0).is_err());
    assert!(e.dispatch_approved(scan, 1.0).is_err());

    let cam_param = CommandEnvelope::new(
        Actor::Companion(CompanionAsker::Phone),
        Command::SetParam {
            address: "/cam/exposure".into(),
            value: ParamValue::Number(0.5),
        },
    );
    assert!(e.dispatch(cam_param, 1.0).is_err());

    // AsksFirst fails without approval, succeeds with dispatch_approved.
    let rename = CommandEnvelope::new(
        Actor::Companion(CompanionAsker::Phone),
        Command::SetSurfaceNicknames {
            surface: "logo".into(),
            nicknames: vec!["mantel".into()],
        },
    );
    let err = e.dispatch(rename.clone(), 1.0).unwrap_err();
    assert!(err.contains("Needs your OK first"), "{err}");
    assert!(e.dispatch_approved(rename, 1.0).is_ok());

    // Guest phone may only run DoesIt, and at most one change in 20 s each.
    let guest_asks_first = CommandEnvelope::new(
        Actor::Companion(CompanionAsker::GuestPhone),
        Command::SetSurfaceNicknames {
            surface: "logo".into(),
            nicknames: vec!["desk".into()],
        },
    );
    assert!(e.dispatch(guest_asks_first, 2.0).is_err());

    let mut g1 = CommandEnvelope::new(
        Actor::Companion(CompanionAsker::GuestPhone),
        Command::CompanionMood {
            mood: CompanionMood::Happy,
        },
    );
    g1.batch_id = Some("guest-1".into());
    assert!(e.dispatch(g1.clone(), 10.0).is_ok());

    // Same guest within 20 s is refused; another guest succeeds; first guest succeeds at t=30.
    let err_cd = e.dispatch(g1.clone(), 25.0).unwrap_err();
    assert!(err_cd.contains("20 seconds"), "{err_cd}");

    let mut g2 = g1.clone();
    g2.batch_id = Some("guest-2".into());
    assert!(e.dispatch(g2, 12.0).is_ok());
    assert!(e.dispatch(g1, 30.0).is_ok());
}

#[test]
fn undo_tonight_lists_words_reverses_newest_first_and_keeps_owner_edits_in_between() {
    let mut e = comp_editor();
    let initial_level = e.project.ambient.level;
    let initial_surface_opacity = e.project.surfaces[0].opacity;

    // 21:14, asked from a phone: put a globe on the shelf.
    e.dispatch(
        CommandEnvelope::new(
            Actor::Companion(CompanionAsker::Phone),
            Command::AmbientAddPiece {
                what: PieceWhat {
                    illusion: Some("globe".into()),
                    ..PieceWhat::default()
                },
                place: "the shelf".into(),
                zone: None,
            },
        ),
        1.0,
    )
    .unwrap();
    assert!(e.project.ambient.piece("globe").is_some());

    // Owner makes an edit in between on surface[0].
    let owner_before = e.history.undo_len();
    e.edit_named("Owner dim surface", |p| {
        p.surfaces[0].opacity = 0.35;
    });
    assert_eq!(e.history.undo_len(), owner_before + 1);

    // 21:18, asked by voice: companion dims ambient brightness.
    e.bus.clock_override_local_secs = Some(1_797_628_440 + 4 * 60);
    e.dispatch(
        CommandEnvelope::new(
            Actor::Companion(CompanionAsker::Voice),
            Command::SetParam {
                address: "/ambient/level".into(),
                value: ParamValue::Number(0.4),
            },
        ),
        2.0,
    )
    .unwrap();
    assert!((e.project.ambient.level - 0.4).abs() < 1e-6);

    // Check tonight list is newest first with words, time, and who asked.
    let entries = e.tonight_entries_newest_first();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].time_hm, "21:18");
    assert_eq!(entries[0].asked_by, "asked by voice");
    assert_eq!(entries[1].time_hm, "21:14");
    assert_eq!(entries[1].asked_by, "asked from a phone");
    assert!(
        entries[1].in_words().contains("21:14, asked from a phone"),
        "{}",
        entries[1].in_words()
    );

    // Undo tonight restores scene (removes globe + restores brightness) and keeps owner's edit!
    let report = e.undo_what_companion_did_tonight();
    assert_eq!(report.reverted, 2, "{report:?}");
    assert!(report.kept.is_empty(), "{report:?}");
    assert!(e.project.ambient.piece("globe").is_none());
    assert!((e.project.ambient.level - initial_level).abs() < 1e-6);
    assert!(
        (e.project.surfaces[0].opacity - 0.35).abs() < 1e-6,
        "owner's edit in between must survive (was {initial_surface_opacity})"
    );
}

#[test]
fn undo_tonight_leaves_piece_alone_and_names_it_when_owner_changed_it_afterwards() {
    let mut e = comp_editor();
    e.dispatch(
        CommandEnvelope::new(
            Actor::Companion(CompanionAsker::Phone),
            Command::AmbientAddPiece {
                what: PieceWhat {
                    illusion: Some("globe".into()),
                    ..PieceWhat::default()
                },
                place: "the shelf".into(),
                zone: None,
            },
        ),
        1.0,
    )
    .unwrap();

    // Owner edits the globe itself afterwards.
    e.edit_named("Owner tweak globe", |p| {
        p.ambient
            .pieces
            .iter_mut()
            .find(|x| x.id == "globe")
            .unwrap()
            .opacity = 0.5;
    });

    let report = e.undo_what_companion_did_tonight();
    assert_eq!(report.reverted, 0, "{report:?}");
    assert!(
        !report.kept.is_empty(),
        "owner-modified piece must be named"
    );
    assert!(
        report.kept[0].contains("globe"),
        "expected globe in kept names: {:?}",
        report.kept
    );
    assert!(
        e.project.ambient.piece("globe").is_some(),
        "globe edited by owner must be left alone"
    );
}

#[test]
fn tonight_list_keeps_one_evening_and_lets_old_lines_go_without_undoing_the_wrong_thing() {
    let mut e = comp_editor();
    let dim = |e: &mut Editor, step: usize| {
        e.dispatch(
            CommandEnvelope::new(
                Actor::Companion(CompanionAsker::Voice),
                Command::SetParam {
                    address: "/ambient/level".into(),
                    value: ParamValue::Number(step as f64 / 1_000.0),
                },
            ),
            1.0,
        )
        .unwrap();
    };
    let over = 5;
    for step in 1..=TONIGHT_UNDOABLE + over {
        dim(&mut e, step);
    }
    let entries = e.tonight_entries_newest_first();
    assert_eq!(
        entries.len(),
        TONIGHT_UNDOABLE + over,
        "every line is still listed"
    );
    assert_eq!(entries.iter().filter(|x| x.too_old()).count(), over);
    assert!(entries[..TONIGHT_UNDOABLE].iter().all(|x| !x.too_old()));
    let held = e
        .bus
        .tonight
        .iter()
        .filter(|x| matches!(x.revert, TonightRevert::Project { .. }))
        .count();
    assert_eq!(
        held, TONIGHT_UNDOABLE,
        "only the newest lines hold copies of the show"
    );

    // A let-go line cannot be ticked, and undo says it left it alone.
    let oldest = entries.last().unwrap().id;
    e.set_tonight_entry_ticked(oldest, true);
    assert_eq!(e.tonight_active_count(), TONIGHT_UNDOABLE);
    let report = e.undo_what_companion_did_tonight();
    assert_eq!(report.reverted, TONIGHT_UNDOABLE, "{report:?}");
    assert_eq!(report.too_old, over, "{report:?}");
    assert!(
        report
            .message
            .contains("Left 5 older lines alone: too old to undo."),
        "{}",
        report.message
    );
    // Undone back to just after the oldest kept step, never past it.
    let after_oldest_kept = over as f64 / 1_000.0;
    assert!(
        (e.project.ambient.level - after_oldest_kept).abs() < 1e-6,
        "level {} should be {after_oldest_kept}",
        e.project.ambient.level
    );

    // The next evening's first line drops every line of the evening before.
    e.bus.clock_override_local_secs = Some(1_797_628_440 + 86_400);
    dim(&mut e, 1);
    assert_eq!(e.bus.tonight.len(), 1);
    assert_eq!(e.tonight_entries_newest_first().len(), 1);
}

#[test]
fn tonight_list_keeps_at_most_its_line_cap() {
    let mut e = comp_editor();
    let shared = Arc::new(e.project.clone());
    for _ in 0..TONIGHT_LINES + 3 {
        e.record_tonight_project_edit(
            "Dim the room",
            CompanionAsker::Phone,
            Arc::clone(&shared),
            Arc::clone(&shared),
            None,
        );
    }
    assert_eq!(e.bus.tonight.len(), TONIGHT_LINES);
    // The newest are the ones kept: ids run to the last one given.
    let last = e.bus.tonight.last().unwrap().id;
    assert_eq!(
        e.bus.tonight.first().unwrap().id,
        last + 1 - TONIGHT_LINES as u64
    );
}

/// The music's volume is weighed against the music's own volume, not the ambient sound level,
/// and any rise asks first, so a run of small steps cannot turn the room up without a yes.
#[test]
fn companion_asks_before_turning_the_music_up_even_in_small_steps() {
    let mut e = comp_editor();
    e.project.ambient.sound_level = 0.8;
    e.project.music_volume = 0.2;
    let volume = |v: f64| {
        CommandEnvelope::new(
            Actor::Companion(CompanionAsker::Phone),
            Command::SetParam {
                address: "/music/volume".into(),
                value: ParamValue::Number(v),
            },
        )
    };

    // Old rule: 0.9 is within 0.15 of the ambient sound (0.8), so it ran without asking.
    let err = e.dispatch(volume(0.9), 1.0).unwrap_err();
    assert!(err.contains("Needs your OK first"), "{err}");
    assert!((e.project.music_volume - 0.2).abs() < 1e-9);

    // A small step up asks too: steps repeat.
    let err = e.dispatch(volume(0.3), 2.0).unwrap_err();
    assert!(err.contains("Needs your OK first"), "{err}");
    assert!((e.project.music_volume - 0.2).abs() < 1e-9);

    // Down just runs.
    e.dispatch(volume(0.1), 3.0).unwrap();
    assert!((e.project.music_volume - 0.1).abs() < 1e-9);

    // With the owner's yes it goes up.
    e.dispatch_approved(volume(0.4), 5.0).unwrap();
    assert!((e.project.music_volume - 0.4).abs() < 1e-9);

    // The ambient sound is weighed against itself the same way.
    let ambient_up = CommandEnvelope::new(
        Actor::Companion(CompanionAsker::Phone),
        Command::SetParam {
            address: "/ambient/sound_level".into(),
            value: ParamValue::Number(0.85),
        },
    );
    let err = e.dispatch(ambient_up, 6.0).unwrap_err();
    assert!(err.contains("Needs your OK first"), "{err}");
    assert!((e.project.ambient.sound_level - 0.8).abs() < 1e-9);
}

/// Going live is the owner's alone (`Never` in the rights table, and a local-UI command, so no
/// companion asker may invoke it, even with a yes), so the companion can never be the one whose
/// Go live puts a try back. The real way in: the companion asks and is refused, changing nothing; the owner
/// goes live, which puts the try back, and that leaves nothing tonight to undo.
#[test]
fn a_try_put_back_by_the_companion_going_live_is_no_line_to_undo_tonight() {
    use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
    let mut e = comp_editor();
    e.add_rule(Rule {
        id: "r".into(),
        name: "r".into(),
        enabled: true,
        trigger: RuleTrigger::Notification { topic: "*".into() },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![RuleAction::Blackout { on: true }],
        cooldown_seconds: 0.0,
    });
    let lines = e.bus.tonight.len();
    e.try_rule("r", 1.0, Instant::now()).unwrap();
    assert!(e.project.blackout);

    let asked = CommandEnvelope::new(Actor::Companion(CompanionAsker::Phone), Command::GoLive);
    let err = e.dispatch_approved(asked, 1.0).unwrap_err();
    assert!(err.contains("not authorized"), "{err}");
    assert!(
        !e.show_mode,
        "the companion cannot go live, even with a yes"
    );
    assert!(
        e.project.blackout,
        "and its refused ask leaves the try running"
    );

    let live = CommandEnvelope::new(Actor::Person, Command::GoLive);
    e.dispatch(live, 1.0).unwrap();
    assert!(
        e.show_mode && !e.project.blackout,
        "live as it was before the try"
    );
    assert_eq!(
        e.bus.tonight.len(),
        lines,
        "nothing tonight brings the try back"
    );
}

/// The rights table never promises a yes the bus refuses: every command it says the companion
/// asks first about runs after the owner's yes through the real funnel (it may still fail on its
/// own terms, such as a name that is not there, but never as not authorized, never as still
/// waiting for a yes, and never as passed on to lumap's window, which a companion step does not
/// reach), and every never is refused with and without a yes, changing nothing.
#[test]
fn every_asks_first_command_runs_after_a_yes_and_every_never_is_refused() {
    use lumap_core::companion::rights::{command_right_with, CompanionRight};
    let (mut asks_first, mut never) = (0, 0);
    for cmd in lumap_core::command::command_examples() {
        let mut e = comp_editor();
        let right = command_right_with(&cmd, &e.companion_right_context(&cmd));
        let env = CommandEnvelope::new(Actor::Companion(CompanionAsker::Owner), cmd.clone());
        match right {
            CompanionRight::AsksFirst => {
                asks_first += 1;
                match e.dispatch_approved(env, 1.0) {
                    Ok(done) => assert_ne!(
                        done.message.as_deref(),
                        Some("deferred-to-shell"),
                        "{cmd:?}: the yes ran nothing"
                    ),
                    Err(why) => {
                        assert!(!why.contains("not authorized"), "{cmd:?}: {why}");
                        assert!(!why.contains("Needs your OK first"), "{cmd:?}: {why}");
                    }
                }
            }
            CompanionRight::Never => {
                never += 1;
                let before = e.project.clone();
                let windows = e.open_outputs.clone();
                assert!(e.dispatch(env.clone(), 1.0).is_err(), "{cmd:?}");
                assert!(e.dispatch_approved(env, 2.0).is_err(), "{cmd:?}");
                assert!(!e.show_mode, "{cmd:?}");
                assert!(e.project == before, "{cmd:?} changed the show");
                assert_eq!(e.open_outputs, windows, "{cmd:?}");
            }
            CompanionRight::DoesIt => {}
        }
    }
    assert!(asks_first >= 20, "{asks_first}");
    assert!(never >= 10, "{never}");
}

/// A yes for one of lumap's own controls is for that one command, once, from the owner: a guest's
/// phone never gets past, a second try has no yes, and a show that is live still refuses it.
#[test]
fn a_yes_opens_one_local_control_once_and_the_live_rules_still_hold() {
    let mut e = comp_editor();
    let as_who = |asker, cmd| CommandEnvelope::new(Actor::Companion(asker), cmd);
    let open = |output: &str| Command::OpenWindow {
        output: output.into(),
    };

    let err = e
        .dispatch(as_who(CompanionAsker::Phone, open("left")), 1.0)
        .unwrap_err();
    assert!(err.contains("not authorized"), "no yes, no way past: {err}");
    let err = e
        .dispatch_approved(as_who(CompanionAsker::GuestPhone, open("left")), 1.0)
        .unwrap_err();
    assert!(err.contains("not authorized"), "{err}");
    assert!(e.open_outputs.is_empty());

    e.dispatch_approved(as_who(CompanionAsker::Phone, open("left")), 2.0)
        .unwrap();
    assert_eq!(e.open_outputs, vec!["left".to_string()]);
    let err = e
        .dispatch(as_who(CompanionAsker::Phone, open("right")), 3.0)
        .unwrap_err();
    assert!(err.contains("not authorized"), "the yes was used: {err}");
    assert_eq!(e.open_outputs, vec!["left".to_string()]);

    e.dispatch(CommandEnvelope::new(Actor::Person, Command::GoLive), 4.0)
        .unwrap();
    let windows = e.open_outputs.clone();
    let close = Command::CloseWindow {
        output: "left".into(),
    };
    let err = e
        .dispatch_approved(as_who(CompanionAsker::Phone, close), 5.0)
        .unwrap_err();
    assert!(err.contains("stays open during the show"), "{err}");
    assert_eq!(e.open_outputs, windows);
}
