#![allow(clippy::unwrap_used)]
    use super::*;
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};

    fn param(address: &str) -> RemoteCommand {
        RemoteCommand::Param(ParamPatch {
            address: ParamAddress::parse(address).unwrap(),
            value: ParamValue::Number(0.5),
        })
    }

    #[test]
    fn roles_have_words_names_and_summaries() {
        for role in RemoteRole::ALL {
            assert_eq!(RemoteRole::parse(role.slug()), Some(role));
            assert_eq!(
                RemoteRole::parse(&role.slug().to_ascii_uppercase()),
                Some(role)
            );
            assert!(!role.label().is_empty() && !role.summary().is_empty());
        }
        assert_eq!(RemoteRole::parse("admin"), None);
        assert_eq!(RemoteRole::default(), RemoteRole::Full);
        assert!(!RemoteRole::SCOPED.contains(&RemoteRole::Full));
        assert_eq!(
            serde_json::to_string(&RemoteRole::Guest).unwrap(),
            "\"guest\""
        );
    }

    #[test]
    fn each_role_sets_only_its_own_parameters() {
        use RemoteRole::{Full, Game, Guest, Room, Show};
        let table: [(&str, &[RemoteRole]); 16] = [
            ("/show/master", &[Full, Show]),
            ("/show/blackout", &[Full, Show, Room]),
            ("/camera/hands", &[Full, Room]),
            ("/surface/wall/opacity", &[Full, Show]),
            ("/output/left/brightness", &[Full, Show]),
            ("/record/active", &[Full]),
            // It changes nothing of the show, so the room's own link has it; a guest's not.
            ("/source/arcs/moment", &[Full, Show, Room]),
            ("/show/moment", &[Full, Show, Room]),
            ("/source/arcs/speed", &[Full, Show]),
            ("/ambient/level", &[Full, Room]),
            ("/companion/enabled", &[Full, Room]),
            ("/lightbar/rgb", &[Full, Room, Guest]),
            ("/game/vibration", &[Full]),
            ("/game/difficulty", &[Full, Guest, Game]),
            ("/game/pause", &[Full, Guest, Game]),
            ("/game/resume", &[Full, Guest, Game]),
        ];
        for (address, allowed) in table {
            for role in RemoteRole::ALL {
                assert_eq!(
                    role.may_set(address),
                    allowed.contains(&role),
                    "{role:?} {address}"
                );
                assert_eq!(
                    role.permits(&param(address)),
                    allowed.contains(&role),
                    "{role:?} {address}"
                );
            }
        }
        // Everyone is told about blackout; only some may cause it.
        assert!(Game.may_see("/show/blackout") && !Game.may_set("/show/blackout"));
        assert!(!Guest.may_see("/show/master"));
        // A prefix is a whole segment: `/showcase/x` is not under `/show/`.
        assert!(!Show.may_set("/showcase/x"));
        assert!(!Room.may_set("/camera/hands/x") && !Room.may_set("/camera/enabled"));
        assert!(!Guest.may_see("/camera/hands") && !Game.may_see("/camera/hands"));
        // The difficulty, pause and resume are whole addresses, not prefixes.
        assert!(!Game.may_set("/game/difficulty/x") && !Guest.may_set("/game/vibration"));
        assert!(!Game.may_set("/game/pause/x") && !Guest.may_set("/game/resume/x"));
        assert!(!Game.may_set("/game/enabled") && !Guest.may_set("/game/enabled"));
        // Pet interactions: Full and Room get all four; Guest gets Stroke only; Show and Game none.
        for (addr, allowed) in [
            ("/source/pet-1/pet/stroke", &[Full, Room, Guest][..]),
            ("/source/pet-1/pet/throw_ball", &[Full, Room][..]),
            ("/source/pet-1/pet/feed", &[Full, Room][..]),
            ("/source/pet-1/pet/call", &[Full, Room][..]),
            ("/source/pet-1/pet/unknown", &[][..]),
        ] {
            for role in RemoteRole::ALL {
                assert_eq!(
                    role.may_set(addr),
                    allowed.contains(&role),
                    "{role:?} {addr}"
                );
            }
        }
        // Only the owner's Full link may start, stop, or toggle recording, or show its button.
        let state = super::super::RemoteState::default();
        for addr in [
            "/record/start",
            "/record/stop",
            "/record/toggle",
            "/record/active",
        ] {
            let body = format!(r#"{{"address":"{addr}","value":true}}"#);
            for role in RemoteRole::ALL {
                let allowed = role == Full;
                assert_eq!(role.may_record(), allowed, "{role:?}");
                assert_eq!(
                    role.phone_link_role().shows_record_button(),
                    allowed,
                    "{role:?}"
                );
                let got = super::super::routes::parse_request_as(
                    role,
                    "POST",
                    "/api/param",
                    &body,
                    &state,
                );
                if allowed {
                    assert_eq!(got.status, 200, "{role:?} {addr}: {}", got.body);
                } else {
                    assert_eq!(got.status, 403, "{role:?} {addr}: {}", got.body);
                    assert!(
                        got.body
                            .contains(lumap_core::recording_consent::REFUSE_SCOPED_PHONE),
                        "{role:?} {addr}: {}",
                        got.body
                    );
                }
            }
        }
    }

    #[test]
    fn only_seated_players_and_full_may_pause_or_resume_via_param_route() {
        let state = super::super::RemoteState::default();
        for addr in ["/game/pause", "/game/resume"] {
            let body = format!(r#"{{"address":"{addr}","value":true}}"#);
            // Unseated Guest/Game are refused with 403; Show/Room always refused.
            for role in [
                RemoteRole::Guest,
                RemoteRole::Game,
                RemoteRole::Show,
                RemoteRole::Room,
            ] {
                let got = super::super::routes::parse_request_with_seat(
                    role,
                    None,
                    None,
                    "POST",
                    "/api/param",
                    &body,
                    &state,
                );
                assert_eq!(got.status, 403, "{role:?} unseated {addr}");
                assert!(got.commands.is_empty());
            }
            // Seated Guest/Game succeed and carry their server-verified seat_id (never client value).
            let spoof = format!(r#"{{"address":"{addr}","value":"other-seat"}}"#);
            for role in [RemoteRole::Guest, RemoteRole::Game] {
                let got = super::super::routes::parse_request_with_seat(
                    role,
                    Some("seat-2"),
                    Some(2),
                    "POST",
                    "/api/param",
                    &spoof,
                    &state,
                );
                assert_eq!(got.status, 200, "{role:?} seated {addr}: {}", got.body);
                assert_eq!(
                    got.commands,
                    vec![RemoteCommand::Param(ParamPatch {
                        address: ParamAddress::parse(addr).unwrap(),
                        value: ParamValue::Text("seat-2".into()),
                    })]
                );
            }
            // Full may pause/resume even without a seat.
            let full = super::super::routes::parse_request_with_seat(
                RemoteRole::Full,
                None,
                None,
                "POST",
                "/api/param",
                &body,
                &state,
            );
            assert_eq!(full.status, 200, "full {addr}");
        }
    }

    #[test]
    fn round_controls_are_the_owners_and_the_hosts_between_rounds() {
        let (owner, host, guest) = (
            RoundCaller::of(true, false),
            RoundCaller::of(false, true),
            RoundCaller::of(false, false),
        );
        assert_eq!(owner, RoundCaller::Owner);
        // (who, anyone seated, round running)
        assert!(may_change_round(owner, true, true), "the owner always");
        assert!(may_change_round(guest, false, true), "nobody seated yet");
        assert!(
            may_change_round(host, true, false),
            "the host between rounds"
        );
        assert!(!may_change_round(host, true, true), "not while it runs");
        assert!(!may_change_round(guest, true, false), "not a guest");
    }

    #[test]
    fn each_role_runs_only_its_own_commands() {
        use RemoteRole::{Full, Game, Guest, Room, Show};
        let game = RemoteCommand::GameInput {
            steer: Some(1.0),
            pointer_x: None,
            launch: false,
            restart: false,
            steer_y: None,
            pointer_y: None,
            seat_id: None,
            seq: None,
            heartbeat: false,
            is_full: true,
        };
        let notify = RemoteCommand::Notify {
            topic: "alert".into(),
            title: "Door".into(),
            body: String::new(),
            color: None,
            written: true,
        };
        let table: [(RemoteCommand, &[RemoteRole]); 17] = [
            (RemoteCommand::CueGo(None), &[Full, Show]),
            (
                RemoteCommand::CueExpect {
                    back: true,
                    expect: "c1".into(),
                    skips: false,
                },
                &[Full, Show],
            ),
            (RemoteCommand::CueStop, &[Full, Show]),
            (notify, &[Full, Room]),
            (RemoteCommand::RoomLightLux(300.0), &[Full, Room]),
            (RemoteCommand::AmbientStylePack(None), &[Full, Room]),
            (
                RemoteCommand::MemoryPinAdd {
                    surface: "wall".into(),
                    text: "Keys".into(),
                    zone: None,
                    timer_minutes: None,
                },
                &[Full, Room],
            ),
            (
                RemoteCommand::MemoryPinDismiss { id: "p1".into() },
                &[Full, Room],
            ),
            (
                RemoteCommand::InboundHook {
                    hook_id: "arrived".into(),
                    secret: None,
                    payload_json: "{}".into(),
                },
                &[Full],
            ),
            (
                RemoteCommand::RoomEdge {
                    projector: "left".into(),
                    id: "ledge-1".into(),
                    on: true,
                },
                &[Full, Room],
            ),
            (
                RemoteCommand::Companion(lumap_core::companion::CompanionCommand::ClearDeadZones),
                &[Full, Room],
            ),
            (game, &[Full, Guest, Game]),
            (RemoteCommand::AssistantAsk("hi".into()), &[Full]),
            (
                RemoteCommand::AssistantApprove {
                    id: "a".into(),
                    allow: true,
                },
                &[Full],
            ),
            (RemoteCommand::AssistantStop, &[Full]),
            (RemoteCommand::AssistantUndo, &[Full]),
            (
                RemoteCommand::SaveAtmosphere {
                    name: "Cozy".into(),
                },
                &[Full, Room],
            ),
        ];
        for (command, allowed) in &table {
            for role in RemoteRole::ALL {
                assert_eq!(
                    role.permits(command),
                    allowed.contains(&role),
                    "{role:?} {command:?}"
                );
            }
        }
    }

    #[test]
    fn phone_pointer_and_cast_role_permissions_hold() {
        use RemoteRole::{Full, Game, Guest, Room};
        let table = [
            (
                RemoteCommand::PhonePointer(crate::web::wire::PhonePointerInput {
                    owner: "seat:a".into(),
                    client_id: "p1".into(),
                    seq: 1,
                    mode: crate::web::wire::PhonePointerMode::Gyro,
                    dx: Some(0.01),
                    dy: Some(-0.02),
                    abs_x: None,
                    abs_y: None,
                    active: true,
                    locked_beam: false,
                    grab: None,
                    recenter: false,
                    sleep: false,
                    action: None,
                }),
                &[Full, Room, Guest, Game][..],
            ),
            (
                RemoteCommand::PhonePointer(crate::web::wire::PhonePointerInput {
                    owner: "seat:a".into(),
                    client_id: "p1".into(),
                    seq: 3,
                    mode: crate::web::wire::PhonePointerMode::Touchpad,
                    dx: None,
                    dy: None,
                    abs_x: Some(0.3),
                    abs_y: Some(0.4),
                    active: true,
                    locked_beam: false,
                    grab: None,
                    recenter: false,
                    sleep: false,
                    action: Some(PhonePointerAction::Select),
                }),
                &[Full, Room][..],
            ),
            (
                RemoteCommand::PhonePointer(crate::web::wire::PhonePointerInput {
                    owner: "seat:a".into(),
                    client_id: "p1".into(),
                    seq: 2,
                    mode: crate::web::wire::PhonePointerMode::Touchpad,
                    dx: None,
                    dy: None,
                    abs_x: None,
                    abs_y: None,
                    active: true,
                    locked_beam: false,
                    grab: Some(true),
                    recenter: false,
                    sleep: false,
                    action: Some(PhonePointerAction::Menu),
                }),
                &[Full, Room][..],
            ),
            (
                RemoteCommand::Cast(crate::web::cast::CastRouteAction::UndoCast {
                    cast_id: "cast-1".into(),
                }),
                &[Full, Room][..],
            ),
        ];
        for (command, allowed) in &table {
            for role in RemoteRole::ALL {
                assert_eq!(
                    role.permits(command),
                    allowed.contains(&role),
                    "{role:?} {command:?}"
                );
            }
        }
    }

    #[test]
    fn scoped_roles_read_only_what_is_listed() {
        for role in RemoteRole::ALL {
            assert!(role.may_read("/api/state") && role.may_read("/api/v1/events"));
            assert_eq!(
                role.may_read("/api/companion/view.png"),
                role.runs_the_room()
            );
            assert_eq!(role.may_read("/api/companion/zones"), role.runs_the_room());
            assert_eq!(role.may_read("/api/pins"), role.runs_the_room());
            assert_eq!(role.may_read("/remote/assistant"), role == RemoteRole::Full);
            assert_eq!(role.may_read("/api/anything-new"), role == RemoteRole::Full);
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn guest_phones_get_first_group_only_and_wait_twenty_seconds_each() {
        use lumap_core::companion::CompanionMood;
        let mood_cmd = Command::CompanionMood {
            mood: CompanionMood::Happy,
        };
        let stop_cmd = Command::StopShow;
        let scan_cmd = Command::ScanAll;

        assert!(!RemoteRole::Guest.permits_companion_command(&mood_cmd));
        assert!(!RemoteRole::Guest.permits_companion_command(&stop_cmd));
        assert!(!RemoteRole::Guest.permits_companion_command(&scan_cmd));
        assert_eq!(
            RemoteRole::Guest.companion_access(),
            CompanionLinkAccess::AnswerOnly
        );
        assert_eq!(
            RemoteRole::Full.companion_access(),
            CompanionLinkAccess::AskAndAct
        );
        assert_eq!(
            RemoteRole::Room.companion_access(),
            CompanionLinkAccess::AskAndAct
        );
        assert_eq!(
            RemoteRole::Show.companion_access(),
            CompanionLinkAccess::Refused
        );
        assert_eq!(
            RemoteRole::Game.companion_access(),
            CompanionLinkAccess::Refused
        );
        // Every Command is refused to Guest (guests are answer-only).
        for cmd in lumap_core::command::command_examples() {
            assert!(
                !RemoteRole::Guest.permits_companion_command(&cmd),
                "Guest must be refused command {cmd:?}"
            );
        }
        assert!(RemoteRole::Room.permits_companion_command(&stop_cmd));
        // Saving writes the show's file, which is never the companion's.
        assert!(!RemoteRole::Room.permits_companion_command(&Command::Save));
        assert!(!RemoteRole::Room.permits_companion_command(&scan_cmd));
        assert!(!RemoteRole::Game.permits_companion_command(&mood_cmd));

        // Guest tells are passed through so the session returns a plain-word Err(why)
        // for anything that changes the room or makes sound (never silently accepted).
        assert!(RemoteRole::Guest.permits(&RemoteCommand::CompanionTell("what time is it".into())));
        assert!(RemoteRole::Guest.permits(&RemoteCommand::CompanionTell(
            "put a globe on the shelf".into()
        )));

        let tell = RemoteCommand::CompanionTell("dimmer".into());
        for (role, asker) in [
            (RemoteRole::Full, CompanionAsker::Phone),
            (RemoteRole::Room, CompanionAsker::Phone),
            (RemoteRole::Guest, CompanionAsker::GuestPhone),
            (RemoteRole::Game, CompanionAsker::GuestPhone),
        ] {
            let wrapped = role.asked(Some("phone-1".into()), tell.clone());
            assert_eq!(
                wrapped,
                RemoteCommand::Asked {
                    asker,
                    who: Some("phone-1".into()),
                    command: Box::new(tell.clone()),
                }
            );
            assert_eq!(role.permits(&wrapped), role.permits(&tell), "{role:?}");
        }
        assert_eq!(
            RemoteRole::Full.asked(None, RemoteCommand::CueStop),
            RemoteCommand::CueStop
        );
        // Without a paired phone a full or room token is an outside AI; a guest stays a guest.
        for (role, asker) in [
            (RemoteRole::Full, CompanionAsker::OutsideAi),
            (RemoteRole::Room, CompanionAsker::OutsideAi),
            (RemoteRole::Guest, CompanionAsker::GuestPhone),
        ] {
            assert_eq!(
                role.asked(None, tell.clone()),
                RemoteCommand::Asked {
                    asker,
                    who: None,
                    command: Box::new(tell.clone()),
                },
                "{role:?}"
            );
        }

        let mut gate = GuestChangeGate;
        assert!(gate
            .allow_command(RemoteRole::Guest, "guest-a", &mood_cmd, 100.0)
            .is_err());
        assert!(gate
            .allow_command(RemoteRole::Room, "room-a", &mood_cmd, 100.0)
            .is_ok());

        // /api/keyboard targeting the companion wraps sender identity just like /api/companion/tell.
        let state = super::super::RemoteState::default();
        let kb = r#"{"target_kind":"companion","text":"yes"}"#;
        let unpaired =
            RemoteRole::Room.parse_request_from(None, "POST", "/api/keyboard", kb, &state);
        assert!(matches!(
            unpaired.commands.as_slice(),
            [RemoteCommand::Asked {
                asker: CompanionAsker::OutsideAi,
                who: None,
                ..
            }]
        ));
        let paired = RemoteRole::Room.parse_request_from(
            Some("phone-r"),
            "POST",
            "/api/keyboard",
            kb,
            &state,
        );
        assert!(matches!(
            paired.commands.as_slice(),
            [RemoteCommand::Asked { asker: CompanionAsker::Phone, who: Some(w), .. }] if w == "phone-r"
        ));
    }

    #[test]
    fn a_guest_is_known_by_a_paired_phone_never_by_a_seat_code() {
        let tell = RemoteCommand::CompanionTell("dimmer".into());
        // Through the real route: a guest is known by a paired phone, never by a seat code
        // (a new tab gets a new one), so unpaired guests share one 20 seconds.
        let state = super::super::RemoteState::default();
        let body = r#"{"text":"dimmer"}"#;
        for seat in ["seat-a", "seat-b"] {
            let got = super::super::routes::parse_request_with_seat(
                RemoteRole::Guest,
                Some(seat),
                None,
                "POST",
                "/api/companion/tell",
                body,
                &state,
            );
            assert_eq!(got.status, 200, "{}", got.body);
            assert_eq!(
                got.commands,
                vec![RemoteCommand::Asked {
                    asker: CompanionAsker::GuestPhone,
                    who: None,
                    command: Box::new(tell.clone()),
                }],
                "{seat}"
            );
        }
        let paired = RemoteRole::Guest.parse_request_from(
            Some("phone-g"),
            "POST",
            "/api/companion/tell",
            body,
            &state,
        );
        assert_eq!(
            paired.commands,
            vec![RemoteCommand::Asked {
                asker: CompanionAsker::GuestPhone,
                who: Some("phone-g".into()),
                command: Box::new(tell.clone()),
            }]
        );
    }

    fn d12_http(
        addr: std::net::SocketAddr,
        token: &str,
        method: &str,
        path: &str,
        body: &str,
    ) -> (u16, String) {
        use std::io::{Read, Write};
        use std::time::Duration;
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        let code = resp.split_whitespace().nth(1).unwrap().parse().unwrap();
        let body = resp.split_once("\r\n\r\n").map_or("", |(_, b)| b);
        (code, body.to_string())
    }

    fn d12_test_server() -> (super::super::RemoteServer, std::net::SocketAddr, String, String) {
        use std::sync::Arc;
        let phones = Arc::new(super::super::phones::PhoneStore::new_in_memory());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let pair_role = |role: RemoteRole, name: &str| {
            let pin = phones.issue_role_pin(role, now);
            phones
                .redeem_pin(&pin.pin, Some(name), now, false)
                .unwrap()
                .1
        };
        let paired_full = pair_role(RemoteRole::Full, "Owner phone");
        let paired_room = pair_role(RemoteRole::Room, "Wall tablet");
        let server = super::super::RemoteServer::bind_with_phones(0, phones).unwrap();
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], server.addr().port()));
        let mut st = super::super::RemoteState {
            keep_personal_on_phone: true,
            ..Default::default()
        };
        st.private_inbox
            .push(super::super::second_screen::PrivateInboxNote {
                id: "p1".into(),
                seq: 1,
                kind: super::super::second_screen::PrivateInboxKind::Notification,
                topic: "Bank".into(),
                title: "Your code is 482910".into(),
                body: "Never share".into(),
                at_secs: now,
            });
        server.publish(st);
        (server, addr, paired_full, paired_room)
    }

    #[test]
    fn http_friends_are_here_and_personal_inbox_enforce_d12_per_token() {
        use lumap_core::friends_guard::{
            ONE_TAP_CANNOT_END_MSG, PERSONAL_REDACTED_MSG, SCOPED_LINK_DENY_MSG,
        };
        let (server, addr, paired_full, paired_room) = d12_test_server();
        let off = r#"{"address":"/ambient/friends","value":0}"#;
        let on = r#"{"address":"/ambient/friends","value":1}"#;

        // One-tap Full and Room links may turn Friends are here ON, never OFF, and never see codes.
        for role in [RemoteRole::Full, RemoteRole::Room] {
            let tok = server.role_token(role);
            assert_eq!(d12_http(addr, &tok, "POST", "/api/param", on).0, 200);
            let (st_off, body_off) = d12_http(addr, &tok, "POST", "/api/param", off);
            assert_eq!(st_off, 403, "{role:?} off: {body_off}");
            assert!(body_off.contains(ONE_TAP_CANNOT_END_MSG), "{body_off}");
            let (st_get, body_get) = d12_http(addr, &tok, "GET", "/api/state", "");
            assert_eq!(st_get, 200);
            assert!(!body_get.contains("482910"), "{role:?} leaked code");
            assert!(body_get.contains(PERSONAL_REDACTED_MSG), "{body_get}");
        }

        // Scoped links cannot end Friends are here and never see the private inbox.
        for role in [RemoteRole::Show, RemoteRole::Guest, RemoteRole::Game] {
            let tok = server.role_token(role);
            let (st_off, body_off) = d12_http(addr, &tok, "POST", "/api/param", off);
            assert_eq!(st_off, 403, "{role:?} off: {body_off}");
            assert!(body_off.contains(SCOPED_LINK_DENY_MSG), "{body_off}");
            let (st_get, body_get) = d12_http(addr, &tok, "GET", "/api/state", "");
            assert_eq!(st_get, 200);
            assert!(!body_get.contains("482910"), "{role:?} leaked code");
        }

        // Notify-only token cannot call /api/param, and its /api/notify is tagged OutsideAi.
        let notify_tok = server.notify_token();
        assert_eq!(d12_http(addr, &notify_tok, "POST", "/api/param", off).0, 401);
        assert_eq!(
            d12_http(
                addr,
                &notify_tok,
                "POST",
                "/api/notify",
                r#"{"topic":"ci","title":"Done","written":true}"#,
            )
            .0,
            200
        );

        // Paired Full and Room phones may end Friends are here and read personal notes.
        for tok in [&paired_full, &paired_room] {
            assert_eq!(d12_http(addr, tok, "POST", "/api/param", off).0, 200);
            let (st_get, body_get) = d12_http(addr, tok, "GET", "/api/state", "");
            assert_eq!(st_get, 200);
            assert!(body_get.contains("482910"), "{body_get}");
        }

        let drained = server.drain();
        assert!(drained.iter().any(|c| matches!(
            c,
            RemoteCommand::Asked {
                asker: CompanionAsker::OutsideAi,
                who: None,
                command,
            } if matches!(command.as_ref(), RemoteCommand::Notify { written: true, .. })
        )));
        assert_eq!(
            drained
                .iter()
                .filter(|c| matches!(
                    c,
                    RemoteCommand::Asked {
                        asker: CompanionAsker::Phone,
                        who: Some(_),
                        command,
                    } if matches!(
                        command.as_ref(),
                        RemoteCommand::Param(p) if p.address.to_string() == "/ambient/friends"
                    )
                ))
                .count(),
            2
        );
    }
