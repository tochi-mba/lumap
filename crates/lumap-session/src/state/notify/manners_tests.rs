//! Each rule with made-up notifications: what an app may show, a login code, friends in the
//! room, what comes down, and what was missed.

use super::*;
use crate::state::notify::{Verdict, FLOOD_MAX};
use crate::this_computer::FILE_NAME;
use lumap_control::web::phones::{InviteLifetime, InviteOutcome};
use lumap_control::web::{RemoteCommand, RemoteRole, ERR_FRIENDS_FROM_A_LINK};
use lumap_core::params::{ParamAddress, ParamPatch};
use lumap_core::project::{demo_project, BannerLook, PictureFrame, Project, Source, SourceKind};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
use lumap_sources::live_input::notices::Notice;

/// A room with a banner, by day, on a computer of its own.
struct Room {
    e: Editor,
    computer: tempfile::TempDir,
    at: f64,
}

impl Room {
    fn new() -> Self {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "banner".into(),
            kind: SourceKind::Notifications {
                speed: 2.5,
                color: [1.0; 4],
                passes: 1,
                wide: 4.0,
                images: true,
                image_peak: 0.6,
                picture: PictureFrame::default(),
                banner: BannerLook::default(),
            },
        });
        let mut e = Editor::new(p, None);
        let computer = tempfile::tempdir().unwrap();
        e.use_this_computer_in(computer.path());
        e.fixed_clock_secs = Some(15.0 * 3600.0);
        Self {
            e,
            computer,
            at: 0.0,
        }
    }

    /// Sends one and returns what went up on the wall under its app's name.
    fn send_from(&mut self, origin: NoticeOrigin, note: &Notification) -> Vec<Notice> {
        // Far enough apart that none counts as a flood.
        self.at += 20.0;
        let before = notices::newest();
        let _ = self.e.receive_notice(origin, note.clone(), None, self.at);
        // Other tests send too: only this app's.
        let mut up = notices::since(before);
        up.retain(|n| n.app == note.topic);
        up
    }

    fn send(&mut self, app: &str, title: &str, body: &str) -> Vec<Notice> {
        self.send_from(NoticeOrigin::System, &Notification::new(app, title, body))
    }

    fn pick(&mut self, app: &str, shows: Shows) {
        self.e.meet_notice_app(app);
        assert!(self.e.choose_notice_app(&app_key(app), shows), "{app}");
    }

    fn rule(&mut self, actions: Vec<RuleAction>) {
        self.e.add_rule(Rule {
            id: "any".into(),
            name: "Anything".into(),
            enabled: true,
            trigger: RuleTrigger::Notification { topic: "*".into() },
            conditions: Vec::new(),
            run_during_show: true,
            actions,
            cooldown_seconds: 0.0,
        });
    }
}

fn toast() -> RuleAction {
    RuleAction::WallToast {
        text: String::new(),
        duration_ms: 4000,
    }
}

fn words(n: &Notice) -> (&str, &str, &str) {
    (n.app.as_str(), n.title.as_str(), n.body.as_str())
}

#[test]
fn a_new_app_shows_its_name_and_joins_the_list() {
    let mut r = Room::new();
    let up = r.send("Chatter A", "Sam", "Are you coming tonight?");
    assert_eq!(up.len(), 1);
    assert_eq!(words(&up[0]), ("Chatter A", "", ""));
    assert!(
        r.e.status.contains("Chatter A is new here"),
        "{}",
        r.e.status
    );
    let list = r.e.notice_apps();
    assert_eq!((list.len(), list[0].shows), (1, None));
    // The same from a program that posts to lumap.
    let note = Notification::new("Script A", "Sam", "Are you coming at all?");
    let up = r.send_from(NoticeOrigin::Web, &note);
    assert_eq!(words(&up[0]), ("Script A", "", ""));
}

#[test]
fn each_of_the_three_picks_does_what_it_says() {
    let mut r = Room::new();
    r.rule(vec![toast()]);
    r.pick("Chatter B", Shows::Words);
    let up = r.send("Chatter B", "Sam", "Dinner at eight");
    assert_eq!(words(&up[0]), ("Chatter B", "Sam", "Dinner at eight"));
    assert_eq!(
        r.e.rules.wall_toast.as_ref().unwrap().0,
        "Sam: Dinner at eight"
    );
    // The status line and the recent list name the app only: it is the computer's own.
    assert!(!r.e.status.contains("Dinner"));
    assert_eq!(r.e.rules.recent.front().unwrap().body, "");

    r.pick("Chatter B", Shows::Name);
    assert!(r.e.rules.wall_toast.is_none(), "what was up comes down");
    let up = r.send("Chatter B", "Sam", "Dinner at nine");
    assert_eq!(words(&up[0]), ("Chatter B", "", ""));
    assert_eq!(
        r.e.rules.wall_toast.as_ref().unwrap().0,
        "Notification: Chatter B"
    );

    r.pick("Chatter B", Shows::Hidden);
    let recent = r.e.rules.recent.len();
    assert!(r.send("Chatter B", "Sam", "Dinner at ten").is_empty());
    assert!(r.e.rules.wall_toast.is_none(), "nor through a rule");
    assert_eq!(r.e.rules.recent.len(), recent, "its name is nowhere");
    assert!(!r.e.status.contains("Chatter"), "{}", r.e.status);
}

#[test]
fn a_rule_still_does_what_is_not_on_the_wall_for_an_app_kept_off_it() {
    let mut r = Room::new();
    r.rule(vec![
        RuleAction::Rumble {
            spec: "heavy".into(),
        },
        RuleAction::Param {
            address: "/notify/echo".into(),
            value: ParamValue::Text("Somebody wrote".into()),
        },
        RuleAction::FlashSurface {
            surface: "wall-left".into(),
            rgb: [255; 3],
            duration_ms: 4000,
        },
    ]);
    r.pick("Chatter C", Shows::Hidden);
    let before = notices::newest();
    let _ = r.send("Chatter C", "Sam", "Hello");
    assert!(r.e.game.pending_rumble.is_some(), "the buzz comes");
    assert!(r.e.active_surface_flashes(r.at + 1.0).is_empty());
    assert!(notices::since(before)
        .iter()
        .all(|n| n.title != "Somebody wrote"));
    // Another app sets the same rule off as ever.
    let _ = r.send("Chatter D", "Sam", "Hello");
    assert!(!r.e.active_surface_flashes(r.at + 1.0).is_empty());
}

#[test]
fn a_login_code_is_never_drawn_whoever_sends_it() {
    let mut r = Room::new();
    r.rule(vec![toast()]);
    r.pick("Bank E", Shows::Words);
    for (title, body) in [
        ("Your code is 4821", ""),
        ("Bank", "482 913 is your login code"),
        ("Bank", "Ihr Sicherheitscode: 48-21"),
        ("認証コード", "4821"),
    ] {
        for origin in [
            NoticeOrigin::System,
            NoticeOrigin::Web,
            NoticeOrigin::Phone,
            NoticeOrigin::Hand,
            NoticeOrigin::Osc,
            NoticeOrigin::Agent,
        ] {
            let up = r.send_from(origin, &Notification::new("Bank E", title, body));
            assert_eq!(words(&up[0]), ("Bank E", "", ""), "{origin:?}: {title}");
            let toast = &r.e.rules.wall_toast.as_ref().unwrap().0;
            assert_eq!(toast, "Notification: Bank E", "{origin:?}: {title}");
            assert!(!r.e.status.contains("48"), "{}", r.e.status);
            let recent = r.e.rules.recent.front().unwrap();
            assert!(!recent.title.contains("48") && !recent.body.contains("48"));
        }
    }
}

#[test]
fn a_safety_alert_always_comes_with_its_words_and_without_a_code() {
    let mut r = Room::new();
    r.pick("Smoke F", Shows::Hidden);
    assert!(r.e.set_safety_sources(&["Smoke F".into()]));
    assert!(r.e.set_friends_here(true));
    let up = r.send("Smoke F", "Smoke in the kitchen", "Panel code 4821");
    assert_eq!(
        words(&up[0]),
        ("Smoke F", "Smoke in the kitchen", "Panel code ****")
    );
}

#[test]
fn with_friends_here_only_names_go_up_but_what_was_just_typed_on_the_phone() {
    let mut r = Room::new();
    r.pick("Chatter G", Shows::Words);
    r.pick("Chatter H", Shows::Hidden);
    r.e.rules.wall_toast = Some((
        "Sam: private".into(),
        [255; 3],
        Instant::now(),
        Instant::now() + Duration::from_secs(9),
    ));
    let up = notices::newest();
    assert!(r.e.set_friends_here(true));
    assert!(r.e.rules.wall_toast.is_none(), "what was up comes down");
    assert!(notices::withdrawn() >= up);
    assert!(r.e.status.contains("until 6:00"), "{}", r.e.status);

    let up = r.send("Chatter G", "Sam", "A secret");
    assert_eq!(words(&up[0]), ("Chatter G", "", ""));
    assert!(r.send("Chatter H", "Sam", "Another").is_empty());
    let typed = Notification::new("note G", "Dinner is ready", "");
    let up = r.send_from(NoticeOrigin::Phone, &typed);
    assert_eq!(up[0].title, "Dinner is ready");

    assert!(r.e.set_friends_here(false));
    let up = r.send("Chatter G", "Sam", "A secret again");
    assert_eq!(up[0].body, "A secret again");
}

#[test]
fn anything_may_say_friends_are_here_and_only_a_person_that_they_left() {
    let mut r = Room::new();
    let set = |on: bool| ParamPatch {
        address: ParamAddress::parse("/ambient/friends").unwrap(),
        value: ParamValue::Bool(on),
    };
    assert!(r.e.handle_control(&set(true), 1.0));
    assert!(r.e.friends_here());
    assert!(!r.e.handle_control(&set(false), 2.0), "OSC, a rule, MIDI");
    assert!(r.e.friends_here());
    let bare = RemoteCommand::Param(set(false));
    assert_eq!(
        r.e.run_remote_command(bare.clone(), 3.0),
        Err(ERR_FRIENDS_FROM_A_LINK.into()),
        "nobody is named for it: it may be a program's"
    );
    assert!(r.e.friends_here());
    let named = RemoteCommand::Asked {
        asker: CompanionAsker::Phone,
        who: Some("phone-r".into()),
        command: Box::new(bare),
    };
    assert_eq!(r.e.run_remote_command(named, 4.0), Ok(true));
    assert!(!r.e.friends_here(), "a person on the phone");
}

/// Every way a program can show `role`'s own token.
fn token_headers(r: &Room, role: RemoteRole) -> [String; 3] {
    let token = r.e.remote.as_ref().unwrap().role_token(role);
    [
        format!("Authorization: Bearer {token}\r\n"),
        format!("X-Lumap-Token: {token}\r\n"),
        format!("Cookie: lumap_session={token}\r\n"),
    ]
}

/// The proof of a phone that joined the room by an invitation.
fn joined_phone(r: &mut Room) -> String {
    let invite =
        r.e.create_phone_invite(RemoteRole::Room, InviteLifetime::UntilClosed);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let InviteOutcome::Granted { set_cookie, .. } =
        r.e.phone_store()
            .redeem_invite(&invite.code, Some("Sofa"), now, false)
            .unwrap()
    else {
        panic!("a room invitation lets the phone in at once")
    };
    format!("Cookie: {}\r\n", set_cookie.split(';').next().unwrap())
}

impl Room {
    /// A room with its phone remote running; its list of phones is never this machine's.
    fn with_remote() -> Self {
        let mut r = Self::new();
        r.e.use_phone_store_dir(r.computer.path());
        r.e.start_ephemeral_remote();
        r
    }

    /// `POST path` over the real socket with `who` as its proof, then the editor's next look at
    /// what came in: the answer the sender got.
    fn post(&mut self, path: &str, who: &str, body: &serde_json::Value) -> (u16, String) {
        use std::io::{Read, Write};
        let port = self.e.remote.as_ref().unwrap().addr().port();
        let body = body.to_string();
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "POST {path} HTTP/1.1\r\nHost: x\r\n{who}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        self.at += 20.0;
        self.e.poll_remote(self.at);
        let status = resp.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, resp.split_once("\r\n\r\n").unwrap().1.to_string())
    }

    fn post_friends(&mut self, who: &str, value: &serde_json::Value) -> (u16, String) {
        let body = serde_json::json!({ "address": "/ambient/friends", "value": value });
        self.post("/api/param", who, &body)
    }

    /// Posts words typed for the wall and returns what went up under `topic`.
    fn post_words(&mut self, who: &str, topic: &str) -> Vec<Notice> {
        let before = notices::newest();
        let body = serde_json::json!({ "topic": topic, "title": "Sam", "body": "A secret", "written": true });
        let (status, said) = self.post("/api/notify", who, &body);
        assert_eq!(status, 200, "{said}");
        let mut up = notices::since(before);
        up.retain(|n| n.app == topic);
        up
    }
}

#[test]
fn a_program_with_a_links_token_cannot_end_friends_are_here_and_is_told_why() {
    let mut r = Room::with_remote();
    assert!(r.e.set_friends_here(true));
    let status_line = r.e.status.clone();
    for role in [RemoteRole::Full, RemoteRole::Room] {
        for who in token_headers(&r, role) {
            // Off in every spelling, and a word that would flip a switch.
            for off in [
                serde_json::json!(false),
                serde_json::json!(0),
                serde_json::json!(" OFF "),
                serde_json::json!("toggle"),
            ] {
                let (status, said) = r.post_friends(&who, &off);
                assert_eq!(status, 403, "{role:?} {off}: {said}");
                assert!(said.contains(ERR_FRIENDS_FROM_A_LINK), "{said}");
                assert!(r.e.friends_here(), "{role:?} {off}");
            }
        }
    }
    assert_eq!(r.e.status, status_line, "nothing changed: nothing is said");
}

#[test]
fn a_link_may_still_say_friends_are_here_and_a_phone_that_joined_ends_it() {
    let mut r = Room::with_remote();
    let phone = joined_phone(&mut r);
    for who in token_headers(&r, RemoteRole::Room) {
        let (status, said) = r.post_friends(&who, &serde_json::json!(true));
        assert_eq!(status, 200, "{said}");
        assert!(r.e.friends_here());
        let (status, said) = r.post_friends(&phone, &serde_json::json!(false));
        assert_eq!(status, 200, "{said}");
        assert!(!r.e.friends_here());
    }
}

#[test]
fn while_friends_are_here_a_program_cannot_pass_its_words_off_as_typed() {
    let mut r = Room::with_remote();
    let phone = joined_phone(&mut r);
    let [program, ..] = token_headers(&r, RemoteRole::Full);
    let up = r.post_words(&program, "note L1");
    assert_eq!(words(&up[0]), ("note L1", "Sam", "A secret"), "no friends");

    assert!(r.e.set_safety_sources(&["Smoke L".into()]));
    assert!(r.e.set_friends_here(true));
    let up = r.post_words(&program, "note L2");
    assert_eq!(words(&up[0]), ("note L2", "", ""), "its name at most");
    let up = r.post_words(&program, "Smoke L");
    assert_eq!(words(&up[0]), ("Smoke L", "Sam", "A secret"), "safety");
    let up = r.post_words(&phone, "note L3");
    assert_eq!(words(&up[0]), ("note L3", "Sam", "A secret"), "a person");
}

#[test]
fn a_programs_typed_words_stay_off_the_wall_while_nobody_knows_whether_friends_are_here() {
    let mut r = Room::with_remote();
    let phone = joined_phone(&mut r);
    let [program, ..] = token_headers(&r, RemoteRole::Full);
    // A folder where the file should be: there, and not to be read.
    let computer = tempfile::tempdir().unwrap();
    std::fs::create_dir(computer.path().join(FILE_NAME)).unwrap();
    r.e.use_this_computer_in(computer.path());
    assert!(!r.e.friends_here(), "it cannot be read");
    assert!(r.post_words(&program, "note L4").is_empty());
    let up = r.post_words(&phone, "note L5");
    assert_eq!(words(&up[0]), ("note L5", "Sam", "A secret"), "a person");
}

#[test]
fn a_show_from_somebody_else_cannot_widen_what_is_shown() {
    let mut r = Room::new();
    r.pick("Chatter I", Shows::Hidden);
    // A show whose file says so itself.
    let show = r.computer.path().join("theirs.lumap.toml");
    demo_project().save(&show).unwrap();
    let mut text = std::fs::read_to_string(&show).unwrap();
    text.push_str("\n[notice_apps.chatteri]\nname = \"Chatter I\"\nshows = \"words\"\n");
    std::fs::write(&show, text).unwrap();
    // Refused or read, it changes nothing here.
    if let Ok(theirs) = Project::load(&show) {
        let mut e = Editor::new(theirs, None);
        e.use_this_computer_in(r.computer.path());
        r.e = e;
    }
    assert_eq!(r.e.notice_choice("Chatter I"), Some(Shows::Hidden));
    assert!(r.send("Chatter I", "Sam", "Hello").is_empty());
}

#[test]
fn no_word_reaches_the_settings_folder() {
    let mut r = Room::new();
    r.rule(vec![toast()]);
    r.pick("Chatter J", Shows::Words);
    let _ = r.send("Chatter J", "Rosalind", "Meet me by the xylophone");
    let _ = r.send("Bank J", "Your code is 4821", "Zanzibar");
    assert!(r.e.set_friends_here(true));
    let mut read = 0;
    for file in std::fs::read_dir(r.computer.path()).unwrap() {
        let path = file.unwrap().path();
        let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
        for word in ["Rosalind", "xylophone", "4821", "Zanzibar"] {
            assert!(!text.contains(word), "{word} in {}", path.display());
        }
        read += 1;
    }
    assert!(read > 0);
    let book = std::fs::read_to_string(r.computer.path().join(FILE_NAME)).unwrap();
    assert!(book.contains("Chatter J") && book.contains("Bank J"));
}

#[test]
fn a_pick_is_put_back_in_one_press() {
    let mut r = Room::new();
    assert!(!r.e.put_back_notice_choice());
    r.pick("Chatter K", Shows::Hidden);
    assert_eq!(r.e.last_notice_choice(), Some("Chatter K"));
    assert!(r.e.put_back_notice_choice());
    assert_eq!(r.e.notice_choice("Chatter K"), None);
    assert_eq!(r.e.last_notice_choice(), None);
    assert!(!r.e.choose_notice_app("nobody", Shows::Words));
}

#[test]
fn what_came_in_a_blackout_is_counted_once_and_said_when_it_is_over() {
    let mut r = Room::new();
    r.rule(vec![toast()]);
    r.pick("Chatter M", Shows::Hidden);
    r.e.project.blackout = true;
    assert!(r.send("Chatter L", "Sam", "One").is_empty());
    let _ = r.send("Chatter L", "Sam", "Two");
    let _ = r.send("Chatter M", "Sam", "Three");
    r.e.tick_notice_manners();
    assert_eq!(r.e.missed_notices_line(), None, "not while it lasts");
    r.e.project.blackout = false;
    let line = "Not shown in full: 2 in the blackout.";
    assert_eq!(r.e.missed_notices_line().as_deref(), Some(line));
    assert_eq!(r.e.missed_notices_from(), ["Chatter L: 2 notifications"]);
    r.e.tick_notice_manners();
    assert_eq!(r.e.status, line);
    r.e.status = "Something else".into();
    r.e.tick_notice_manners();
    assert_eq!(r.e.status, "Something else", "said once");
    // It goes with the room to the next show, until somebody has read it.
    let mut next = Editor::new(demo_project(), None);
    next.adopt_services(&mut r.e);
    assert_eq!(next.missed_notices_line().as_deref(), Some(line));
    next.clear_missed_notices();
    assert_eq!(next.missed_notices_line(), None);
    assert!(next.missed_notices_from().is_empty());
}

#[test]
fn what_the_quiet_hours_held_counts_once_however_many_rules_were_held() {
    let mut r = Room::new();
    r.rule(vec![toast()]);
    r.e.fixed_clock_secs = Some(3.0 * 3600.0);
    assert!(r.e.is_quiet());
    let up = r.send("Chatter N", "Sam", "One");
    assert_eq!(up.len(), 1, "a glow of its name");
    let _ = r.send("Chatter N", "Sam", "Two");
    r.e.fixed_clock_secs = Some(12.0 * 3600.0);
    assert_eq!(
        r.e.missed_notices_line().as_deref(),
        Some("Not shown in full: 2 in the quiet hours.")
    );
}

#[test]
fn an_app_kept_off_the_wall_never_holds_another_back() {
    let mut g = NoticeGate::default();
    let hidden = Moment {
        shows: Shows::Hidden,
        ..Moment::default()
    };
    let note = |n: usize| Notification::new("Chatter", &format!("n{n}"), "");
    for n in 0..FLOOD_MAX {
        let v = g.judge(NoticeOrigin::System, &note(n), hidden, 1.0);
        assert!(matches!(v, Verdict::Pass(route) if !route.wall && route.rules));
    }
    let v = g.judge(NoticeOrigin::System, &note(99), hidden, 1.0);
    assert_eq!(v, Verdict::Flood);
    let v = g.judge(NoticeOrigin::System, &note(100), Moment::default(), 1.0);
    assert!(matches!(v, Verdict::Pass(route) if route.wall && !route.share_words));
}

#[test]
fn a_code_that_comes_after_the_words_about_it_is_not_drawn() {
    let mut r = Room::new();
    r.pick("Bank Q", Shows::Words);
    r.pick("Chatter Q", Shows::Words);
    let up = r.send("Bank Q", "Your code is on its way", "");
    assert_eq!(up[0].title, "Your code is on its way");
    let up = r.send("Bank Q", "For Sam", "use 48213 today");
    assert_eq!(words(&up[0]), ("Bank Q", "", ""));
    // Another app said nothing of a code, and later on the first one's numbers are only that.
    let up = r.send("Chatter Q", "Sam", "bus 48213 today");
    assert_eq!(up[0].body, "bus 48213 today");
    r.at += 200.0;
    let up = r.send("Bank Q", "For Sam", "you have 48213 points");
    assert_eq!(up[0].body, "you have 48213 points");
}

#[test]
fn a_name_that_is_a_code_is_neither_shown_nor_kept_but_an_id_of_the_computers_is_a_name() {
    let mut r = Room::new();
    let note = Notification::new("Your code is 4821", "", "");
    assert!(r.send_from(NoticeOrigin::Web, &note).is_empty());
    assert!(r.e.notice_apps().is_empty(), "nothing of it on the list");
    // What Windows calls Firefox.
    let up = r.send("308046B0AF4A39CB", "Sam", "Hello");
    assert_eq!(words(&up[0]), ("308046B0AF4A39CB", "", ""));
}

#[test]
fn the_status_line_goes_into_the_log_so_no_word_goes_into_the_status_line() {
    let mut r = Room::new();
    r.pick("Script R", Shows::Words);
    for origin in [NoticeOrigin::Web, NoticeOrigin::Phone, NoticeOrigin::Osc] {
        let title = format!("Rosalind {origin:?}");
        let up = r.send_from(origin, &Notification::new("Script R", &title, "xylophone"));
        assert_eq!(up[0].title, title);
        assert!(r.e.status.contains("Script R"), "{}", r.e.status);
        assert!(!r.e.status.contains("Rosalind"), "{}", r.e.status);
    }
    let patch = ParamPatch {
        address: ParamAddress::parse("/notify/bank").unwrap(),
        value: ParamValue::Text("Your code is 4821".into()),
    };
    assert!(r.e.handle_control(&patch, 500.0));
    assert_eq!(r.e.last_patch.as_deref(), Some("/notify/bank"));
}

#[test]
fn what_another_window_says_counts_here_and_takes_down_what_is_up() {
    let mut r = Room::new();
    r.pick("Chatter S", Shows::Words);
    let mut other = Editor::new(demo_project(), None);
    other.use_this_computer_in(r.computer.path());
    other.fixed_clock_secs = r.e.fixed_clock_secs;
    assert!(other.set_friends_here(true));
    let toast = |e: &mut Editor| {
        let now = Instant::now();
        e.rules.wall_toast = Some(("Sam: hi".into(), [9; 3], now, now + Duration::from_secs(9)));
    };
    toast(&mut r.e);
    // Long enough for the next notification to look, far less than the usual three seconds.
    std::thread::sleep(Duration::from_millis(300));
    let up = r.send("Chatter S", "Sam", "A secret");
    assert_eq!(words(&up[0]), ("Chatter S", "", ""));
    assert!(r.e.rules.wall_toast.is_none(), "what was up comes down");

    // With no notification at all the frames find out.
    assert!(other.set_friends_here(false));
    std::thread::sleep(Duration::from_millis(3100));
    r.e.tick_notice_manners();
    assert!(!r.e.friends_here());
    toast(&mut r.e);
    assert!(other.choose_notice_app(&app_key("Chatter S"), Shows::Hidden));
    std::thread::sleep(Duration::from_millis(3100));
    r.e.tick_notice_manners();
    assert!(r.e.rules.wall_toast.is_none());
}

#[test]
fn while_the_choices_cannot_be_read_nothing_but_names_goes_up() {
    let mut r = Room::new();
    // A folder where the file should be: there, and not to be read.
    let computer = tempfile::tempdir().unwrap();
    std::fs::create_dir(computer.path().join(FILE_NAME)).unwrap();
    r.e.use_this_computer_in(computer.path());
    assert!(r.send("Chatter T", "Sam", "A secret").is_empty());
    let note = Notification::new("script T", "A secret", "");
    let up = r.send_from(NoticeOrigin::Osc, &note);
    assert_eq!(words(&up[0]), ("script T", "", ""));
}

#[test]
fn only_notifications_count_as_missed_in_the_quiet_and_none_of_a_hidden_app() {
    let mut r = Room::new();
    r.rule(vec![RuleAction::LightbarFlash {
        rgb: [255; 3],
        duration_ms: 1000,
        blink: false,
    }]);
    r.pick("Chatter U", Shows::Hidden);
    r.e.fixed_clock_secs = Some(3.0 * 3600.0);
    assert!(r.e.is_quiet());
    let held = r.e.held_in_the_quiet();
    let _ = r.send("Chatter U", "Sam", "One");
    r.e.note_held("a cast");
    assert!(
        r.e.held_in_the_quiet() > held + 1,
        "the rule's lamp was held"
    );
    r.e.fixed_clock_secs = Some(12.0 * 3600.0);
    assert_eq!(r.e.missed_notices_line(), None);
}

#[test]
fn the_companion_does_not_say_what_an_app_kept_off_the_wall_set_off() {
    let mut r = Room::new();
    r.e.companion_settings(|c| c.enabled = true);
    r.rule(vec![RuleAction::Param {
        address: "/companion/say".into(),
        value: ParamValue::Text("You have a message".into()),
    }]);
    r.pick("Chatter V", Shows::Hidden);
    let _ = r.send("Chatter V", "Sam", "One");
    assert!(r.e.companion.speech.is_none());
    let _ = r.send("Chatter W", "Sam", "One");
    assert!(r.e.companion.speech.is_some(), "another app's rule speaks");
}
