//! Changing the ambient scene by name with no camera: through the editor, the command bus,
//! the companion's HTTP API and its MCP tools.

use super::*;
use crate::state::stage::{CompanionStatus, WallOwner};
use lumap_control::web::{parse_request, RemoteCommand, RemoteState};
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::companion::ambient::PieceWhat;
use lumap_core::project::{demo_project, SourceKind};

fn put(what: PieceWhat, place: &str) -> AmbientRequest {
    AmbientRequest::Put {
        what,
        place: place.into(),
        zone: None,
    }
}

fn widget(name: &str) -> PieceWhat {
    PieceWhat {
        widget: Some(name.into()),
        ..PieceWhat::default()
    }
}

fn globe() -> PieceWhat {
    PieceWhat {
        illusion: Some("globe".into()),
        ..PieceWhat::default()
    }
}

/// The demo room (no camera, no scan) with a clock on the left wall and the logo called
/// "the shelf".
fn room() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.set_surface_nicknames("logo", &["the shelf".into(), " The Shelf ".into()])
        .unwrap();
    assert_eq!(e.project.surface("logo").unwrap().nicknames, ["the shelf"]);
    e.ambient_request(&put(widget("clock"), "wall-left"), "Person", false)
        .unwrap();
    e
}

fn source_of<'a>(e: &'a Editor, piece: &str) -> &'a SourceKind {
    let p = e.project.ambient.piece(piece).unwrap();
    &e.project.source(&p.source).unwrap().kind
}

#[test]
fn remove_the_clock_by_what_it_shows_in_one_undo_step() {
    let mut e = room();
    assert!(matches!(source_of(&e, "clock"), SourceKind::Clock { .. }));
    assert!(e.project.ambient.piece("clock").unwrap().zone.is_some());
    let before = e.history.undo_len();
    let req: AmbientRequest =
        serde_json::from_str(r#"{"op":"remove","shows":"the clock"}"#).unwrap();
    let said = e.ambient_request(&req, "Companion", true).unwrap();
    assert_eq!(said, "take down clock");
    assert!(e.project.ambient.piece("clock").is_none());
    assert_eq!(e.history.undo_len(), before + 1);
    assert_eq!(e.history.undo_label(), Some("Companion: take down clock"));
    assert!(e.undo());
    assert!(
        e.project.ambient.piece("clock").is_some(),
        "one undo brings it back"
    );
}

#[test]
fn a_globe_goes_on_surface_2_and_on_the_shelf_with_no_camera() {
    let mut e = room();
    let before = e.history.undo_len();
    let said = e
        .ambient_request(&put(globe(), "surface 2"), "Companion", true)
        .unwrap();
    assert_eq!(said, "put the globe on wall-right");
    assert_eq!(e.history.undo_len(), before + 1);
    let piece = e.project.ambient.piece("globe").unwrap();
    assert_eq!(piece.surface, "wall-right");
    assert!(piece.zone.is_none(), "an illusion takes the whole surface");
    let SourceKind::Illusion(cfg) = source_of(&e, "globe") else {
        panic!("the globe is a 3D illusion")
    };
    assert_eq!(cfg.shape, lumap_core::illusion::IllusionShape::Globe);
    e.ambient_request(&put(globe(), "on the shelf"), "Companion", true)
        .unwrap();
    assert_eq!(e.project.ambient.piece("globe-2").unwrap().surface, "logo");
    // The listing names it in words.
    let listing = e.ambient_listing(true);
    let shows: Vec<&str> = listing.pieces.iter().map(|p| p.shows.as_str()).collect();
    assert_eq!(shows, ["clock", "globe", "globe"]);
}

#[test]
fn an_unclear_place_asks_back_and_changes_nothing() {
    let mut e = room();
    let pieces = e.project.ambient.pieces.clone();
    let e1 = e
        .ambient_request(&put(globe(), "the ceiling"), "Companion", true)
        .unwrap_err();
    assert_eq!(e1.candidates, ["wall-left", "wall-right", "logo"]);
    // Two clocks: "the clock" is unclear.
    e.ambient_request(&put(widget("hands clock"), "wall-right"), "Person", false)
        .unwrap();
    let e2 = e
        .ambient_request(
            &serde_json::from_str(r#"{"op":"remove","shows":"clock"}"#).unwrap(),
            "Companion",
            true,
        )
        .unwrap_err();
    assert_eq!(e2.candidates, ["clock", "hands-clock"]);
    assert_eq!(e.project.ambient.pieces.len(), pieces.len() + 1);
    // The bus answers the same, before anything is shown for approval.
    let refused = e
        .dispatch(
            CommandEnvelope {
                actor: Actor::Assistant,
                command: Command::AmbientAddPiece {
                    what: globe(),
                    place: "the ceiling".into(),
                    zone: None,
                },
                dry_run: true,
                batch_id: None,
            },
            0.0,
        )
        .unwrap_err();
    assert!(refused.contains("wall-left (surface 1)"), "{refused}");
}

#[test]
fn nothing_changes_while_a_show_runs() {
    let mut e = room();
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.enter_show_mode();
    e.cue_go(0, 1.0);
    e.tick_ambient(1.1);
    assert!(e.ambient_change_blocked().is_some());
    let pieces = e.project.ambient.pieces.clone();
    let err = e
        .ambient_request(&put(globe(), "surface 2"), "Companion", true)
        .unwrap_err();
    assert!(err.message.contains("show has the room"), "{err}");
    assert!(e
        .dispatch(
            CommandEnvelope::new(
                Actor::Mcp,
                Command::AmbientRemovePiece {
                    piece: None,
                    shows: Some("clock".into()),
                    place: None,
                    all: false,
                },
            ),
            1.2,
        )
        .is_err());
    let op = AmbientOp::Remove {
        pieces: vec!["clock".into()],
    };
    assert!(e.ambient_apply(&op, "Companion").is_err());
    assert_eq!(e.project.ambient.pieces, pieces);
}

#[test]
fn the_permission_in_the_companion_card_gates_the_ai() {
    let mut e = room();
    e.project.companion.enabled = true;
    assert!(e.project.companion.allow_ambient_edits, "on by default");
    assert!(e.ambient_listing(true).may_change);
    e.project.companion.allow_ambient_edits = false;
    let l = e.ambient_listing(true);
    assert!(!l.may_change);
    assert_eq!(l.why_not.as_deref(), Some(NOT_ALLOWED));
    // The editor's own Co-Pilot and bus are not the companion: they still may.
    assert!(e.ambient_listing(false).may_change);
    let op = AmbientOp::Remove {
        pieces: vec!["clock".into()],
    };
    assert!(!e.apply_companion_ambient(&op));
    assert!(e.project.ambient.piece("clock").is_some());
    let events = e.cached_companion_events_json();
    let last = events["events"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["kind"], "ambient_changed");
    assert_eq!(last["data"]["ok"], false);
    e.project.companion.allow_ambient_edits = true;
    assert!(e.apply_companion_ambient(&op));
    assert!(e.project.ambient.piece("clock").is_none());
    assert_eq!(e.history.undo_label(), Some("Companion: take down clock"));
}

/// What the phone-remote server would publish for this editor.
fn published(e: &Editor) -> RemoteState {
    RemoteState {
        companion_ambient: Some(e.ambient_listing_json(true)),
        ..RemoteState::default()
    }
}

fn run(e: &mut Editor, commands: Vec<RemoteCommand>) {
    for c in commands {
        let RemoteCommand::CompanionAmbient(op) = c else {
            panic!("an ambient change")
        };
        assert!(e.apply_companion_ambient(&op));
    }
}

#[test]
fn the_companion_http_api_lists_and_changes_the_scene() {
    let mut e = room();
    e.project.companion.enabled = true;
    let state = published(&e);
    let got = parse_request("GET", "/api/companion/ambient", "", &state);
    assert_eq!(got.status, 200);
    let listing: serde_json::Value = serde_json::from_str(&got.body).unwrap();
    assert_eq!(listing["surfaces"].as_array().unwrap().len(), 3);
    assert_eq!(listing["surfaces"][2]["nicknames"][0], "the shelf");
    assert_eq!(listing["pieces"][0]["shows"], "clock");
    assert!(listing["can_put"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["name"] == "globe"));

    let removed = parse_request(
        "POST",
        "/api/companion/ambient",
        r#"{"op":"remove","shows":"the clock"}"#,
        &state,
    );
    assert_eq!(removed.status, 200, "{}", removed.body);
    assert!(removed.body.contains("take down clock"));
    let before = e.history.undo_len();
    run(&mut e, removed.commands);
    assert!(e.project.ambient.piece("clock").is_none());
    assert_eq!(e.history.undo_len(), before + 1);

    let state = published(&e);
    let put_globe = parse_request(
        "POST",
        "/api/companion/ambient",
        r#"{"op":"put","what":{"illusion":"globe"},"place":"the shelf"}"#,
        &state,
    );
    assert_eq!(put_globe.status, 200, "{}", put_globe.body);
    run(&mut e, put_globe.commands);
    assert_eq!(e.project.ambient.piece("globe").unwrap().surface, "logo");

    let unclear = parse_request(
        "POST",
        "/api/companion/ambient",
        r#"{"op":"put","what":{"name":"globe"},"place":"the ceiling"}"#,
        &published(&e),
    );
    assert_eq!(unclear.status, 409);
    assert!(unclear.commands.is_empty());
    let answer: serde_json::Value = serde_json::from_str(&unclear.body).unwrap();
    assert_eq!(answer["candidates"].as_array().unwrap().len(), 3);

    e.project.companion.allow_ambient_edits = false;
    let refused = parse_request(
        "POST",
        "/api/companion/ambient",
        r#"{"op":"hide"}"#,
        &published(&e),
    );
    assert_eq!(refused.status, 403);
    let bad = parse_request(
        "POST",
        "/api/companion/ambient",
        r#"{"op":"dance"}"#,
        &state,
    );
    assert_eq!(bad.status, 400);
    let off = parse_request(
        "POST",
        "/api/companion/ambient",
        r#"{"op":"hide"}"#,
        &RemoteState::default(),
    );
    assert_eq!(off.status, 503);
}

#[test]
fn the_companion_mcp_tools_list_and_change_the_scene() {
    let mut e = room();
    e.project.companion.enabled = true;
    let state = published(&e);
    let call = |name: &str, args: &str, state: &RemoteState| {
        lumap_control::mcp::handle_json_rpc_pure(
            &format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{args}}}}}"#
            ),
            state,
            None,
        )
    };
    let read = call("companion_ambient", "{}", &state);
    let text = read.response.unwrap()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("\"shows\": \"clock\""), "{text}");
    let removed = call(
        "companion_ambient_change",
        r#"{"op":"remove","shows":"clock"}"#,
        &state,
    );
    run(&mut e, removed.commands);
    assert!(e.project.ambient.piece("clock").is_none());
    let put_globe = call(
        "companion_ambient_change",
        r#"{"op":"put","what":{"illusion":"globe"},"place":"surface 2"}"#,
        &published(&e),
    );
    run(&mut e, put_globe.commands);
    assert_eq!(
        e.project.ambient.piece("globe").unwrap().surface,
        "wall-right"
    );
    let unclear = call(
        "companion_ambient_change",
        r#"{"op":"move","shows":"globe","to":"the ceiling"}"#,
        &published(&e),
    );
    assert!(unclear.commands.is_empty());
    let out = unclear.response.unwrap();
    assert_eq!(out["result"]["isError"], true);
    assert!(out["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("candidates"));
}

#[test]
#[allow(clippy::too_many_lines)]
fn bus_commands_replace_move_and_set_pieces() {
    let mut e = room();
    let run_bus = |e: &mut Editor, command: Command| {
        e.dispatch(CommandEnvelope::new(Actor::Mcp, command), 0.0)
    };
    run_bus(
        &mut e,
        Command::AmbientReplacePiece {
            piece: None,
            shows: Some("clock".into()),
            place: None,
            what: PieceWhat {
                look: Some("Starfield".into()),
                ..PieceWhat::default()
            },
        },
    )
    .unwrap();
    assert!(!matches!(source_of(&e, "clock"), SourceKind::Clock { .. }));
    assert_eq!(
        e.project.ambient.piece("clock").unwrap().surface,
        "wall-left"
    );
    run_bus(
        &mut e,
        Command::AmbientMovePiece {
            piece: Some("clock".into()),
            shows: None,
            place: None,
            to: "the shelf".into(),
            zone: Some("top".into()),
        },
    )
    .unwrap();
    let p = e.project.ambient.piece("clock").unwrap();
    assert_eq!(p.surface, "logo");
    assert!((p.zone.unwrap().w - 0.9).abs() < 1e-9);
    run_bus(
        &mut e,
        Command::AmbientSetPiece {
            piece: Some("clock".into()),
            shows: None,
            place: None,
            visible: Some(false),
            day_parts: Some(vec!["evening".into()]),
        },
    )
    .unwrap();
    let p = e.project.ambient.piece("clock").unwrap();
    assert!(!p.visible);
    assert_eq!(p.spans().len(), 1);
    // A soundscape is given to the piece on the place.
    e.ambient_request(
        &put(
            PieceWhat {
                soundscape: Some("rain".into()),
                ..PieceWhat::default()
            },
            "logo",
        ),
        "Person",
        false,
    )
    .unwrap();
    let sound = e
        .project
        .ambient
        .piece("clock")
        .unwrap()
        .sound
        .clone()
        .unwrap();
    assert_eq!(sound.path, std::path::PathBuf::from("soundscape:rain"));
    assert!(e
        .ambient_request(
            &put(
                PieceWhat {
                    soundscape: Some("rain".into()),
                    ..PieceWhat::default()
                },
                "wall-left",
            ),
            "Person",
            false,
        )
        .is_err());
    run_bus(
        &mut e,
        Command::SetSurfaceNicknames {
            surface: "wall-right".into(),
            nicknames: vec!["the big wall".into()],
        },
    )
    .unwrap();
    assert_eq!(
        crate::assistant_bus::answer_query(&e, &lumap_core::command::Query::Ambient)["surfaces"][1]
            ["nicknames"][0],
        "the big wall"
    );
    assert!(run_bus(
        &mut e,
        Command::SetSurfaceNicknames {
            surface: "nope".into(),
            nicknames: Vec::new(),
        },
    )
    .is_err());
    // Show needs something drawable; hide always works.
    assert!(e.ambient_apply(&AmbientOp::Hide, "Person").is_ok());
}

#[test]
fn the_companion_stays_on_the_wall_while_only_the_ambient_scene_plays() {
    let mut e = room();
    e.apply_companion_command(lumap_core::companion::CompanionCommand::SetEnabled(true));
    e.enter_show_mode();
    assert!(e.ambient_apply(&AmbientOp::Show, "Companion").is_ok());
    e.tick_ambient(1.0);
    e.tick_ambient(10.0);
    let stage = e.stage_state();
    assert_eq!(stage.owner, WallOwner::Ambient);
    assert_eq!(stage.companion_status, CompanionStatus::Active);
    // And the companion's AI may still change the scene there.
    assert!(e.ambient_listing(true).may_change);
}

fn feature(
    id: &str,
    kind: lumap_vision::room_features::FeatureKind,
    x: f64,
    y: f64,
) -> lumap_vision::room_features::RoomFeature {
    use lumap_core::geom::Vec2;
    lumap_vision::room_features::RoomFeature {
        normal: [0.0, -1.0],
        score: 0.9,
        ..lumap_vision::room_features::RoomFeature::from_outline(
            id,
            kind,
            vec![
                Vec2::new(x - 0.1, y - 0.02),
                Vec2::new(x + 0.1, y - 0.02),
                Vec2::new(x + 0.1, y + 0.02),
                Vec2::new(x - 0.1, y + 0.02),
            ],
        )
    }
}

#[test]
fn a_scanned_ledge_names_the_wall_it_is_on() {
    use lumap_vision::room_features::FeatureKind;
    let mut e = room();
    // No scan: no features, and places still resolve with no camera.
    assert!(e.scanned_places().is_empty());
    assert!(e
        .ambient_listing(true)
        .surfaces
        .iter()
        .all(|s| s.features.is_empty()));
    let mut scan = crate::scan::leaning_scan("left");
    scan.features = vec![
        feature("ledge-1", FeatureKind::Ledge, 0.5, 0.3),
        feature("clutter-1", FeatureKind::Clutter, 0.5, 0.7),
    ];
    e.scans.put(scan);
    let places = e.scanned_places();
    assert_eq!(places.len(), 1, "keep-dark clutter is no place");
    assert_eq!(places[0].name, "ledge");
    assert_eq!(places[0].projector, "left");
    assert!((places[0].center[0] - 0.5).abs() < 1e-9 && (places[0].center[1] - 0.3).abs() < 1e-9);
    let listing = e.ambient_listing(true);
    assert_eq!(listing.surfaces[0].features, ["ledge"]);
    let said = e
        .ambient_request(&put(globe(), "the ledge"), "Companion", true)
        .unwrap();
    assert_eq!(said, "put the globe on wall-left");
    assert!(e
        .ambient_request(&put(globe(), "the clutter"), "Companion", true)
        .is_err());
}
