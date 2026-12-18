use super::*;
use lumap_core::companion::ambient::PieceWhat;
use lumap_core::companion::rights::CompanionAsker;
use lumap_core::companion::CompanionMood;
use lumap_core::params::ParamValue;
use lumap_core::project::demo_project;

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
