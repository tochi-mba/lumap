//! The real commands, the real ticks and the real answers, on a desktop, a browser and a
//! network that are not there.

use super::pages::{ERR_A_PERSON_OPENS, ERR_NO_DISPLAY, ERR_ONE_AT_A_TIME, NOTE_NOT_FULL};
use super::*;
use crate::displays::MonitorInfo;
use lumap_control::web::trackpad_keyboard::TrackpadKeyboardCommand;
use lumap_control::web::window_remote::{WindowPicture, HIDDEN_NO_YES};
use lumap_control::web::{RemoteCommand, RemoteRole};
use lumap_core::couch_input::TrackpadPacket;
use lumap_core::cues::Cue;
use lumap_core::params::ParamValue;
use lumap_core::project::{demo_project, Placement, Project, Source, Turns};
use lumap_sources::live_input::input_inject::{LineHelper, OsInputInjector};
use lumap_sources::live_input::screens::{FakeScreenBackend, ScreenRuntime, WindowEntry};
use lumap_sources::live_input::web_page::{
    Browser, FakeBrowser, FakeDesktop, FakeNet, FakeWindow, ERR_CALLED_OFF, ERR_COVERED, ERR_HANDS,
    ERR_LOCKED,
};
use std::sync::Arc;
use std::time::Duration;

const PAGE: u64 = 21;
const OWN: u64 = 10;
const LINK: &str = "https://youtu.be/dQw4w9WgXcQ";

struct Rig {
    e: Editor,
    desk: FakeDesktop,
    screens: Arc<FakeScreenBackend>,
    browser: Arc<FakeBrowser>,
    /// Two phones lumap remembers.
    a: Who,
    b: Who,
    _phones: tempfile::TempDir,
    now: f64,
}

/// Pairs a phone with a PIN for the Full remote, as a person does.
#[allow(clippy::unnecessary_wraps)] // what the editor is told a phone by
fn pair(e: &Editor, name: &str) -> Who {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let store = e.phone_store();
    let pin = store.issue_role_pin(RemoteRole::Full, now);
    let (phone, _, _) = store.redeem_pin(&pin.pin, Some(name), now, false).unwrap();
    Some(phone.id)
}

fn monitor(name: &str, x: i32) -> MonitorInfo {
    MonitorInfo {
        name: name.into(),
        x,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.5,
    }
}

fn rig() -> Rig {
    let page = FakeWindow::new(PAGE, 5);
    let desk = FakeDesktop::new(vec![FakeWindow::new(OWN, 7)]);
    let browser = Arc::new(FakeBrowser::new(&desk, vec![page]));
    let screens = Arc::new(FakeScreenBackend::new(
        vec![
            FakeScreenBackend::sample_window(OWN, 7, "notepad.exe", "Notes"),
            page_window("Cats - YouTube"),
        ],
        vec![FakeScreenBackend::sample_display(
            1,
            r"\\.\DISPLAY1",
            0,
            true,
        )],
    ));
    let mut project = demo_project();
    for out in &mut project.outputs {
        out.placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    }
    let runtime = ScreenRuntime::new(Arc::<FakeScreenBackend>::clone(&screens));
    let (sources, _) = lumap_sources::SourceSet::open_with_screens(
        &project,
        std::path::Path::new("."),
        &lumap_sources::live_input::camera::backend(),
        &runtime,
    );
    let mut e = Editor::new(project, None);
    e.sources = sources;
    e.screens.monitors = vec![monitor(r"\\.\DISPLAY1", 0), monitor(r"\\.\DISPLAY2", 1920)];
    e.screens.editor_monitor = Some(r"\\.\DISPLAY1".into());
    let started: Arc<dyn Browser> = Arc::<FakeBrowser>::clone(&browser);
    e.window_remote = WindowRemote::with(
        PageOpener::new(Some(desk.starter()), Arc::new(FakeNet::default()), started)
            .with_wait(Duration::from_millis(400))
            .with_line_wait(Duration::from_millis(300)),
        WindowHand::new(Some(desk.starter())),
    );
    let phones = tempfile::tempdir().unwrap();
    e.use_phone_store_dir(phones.path());
    Rig {
        a: pair(&e, "Ann's phone"),
        b: pair(&e, "Ben's phone"),
        _phones: phones,
        e,
        desk,
        screens,
        browser,
        now: 0.0,
    }
}

fn page_window(title: &str) -> WindowEntry {
    FakeScreenBackend::sample_window(PAGE, 5, "msedge.exe", title)
}

impl Rig {
    fn tick(&mut self) {
        self.now += 0.05;
        self.screens.advance();
        self.e.sources.poll();
        self.e.tick_window_remote(self.now);
    }

    /// Ticks, with a little real time for the threads, until `f`.
    fn until(&mut self, what: &str, f: impl Fn(&Self) -> bool) {
        for _ in 0..2000 {
            self.tick();
            if f(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        panic!("never came: {what}");
    }

    /// What the web server does with a request of the full link: the route, then its commands.
    fn phone(&mut self, who: &Who, method: &str, url: &str, body: &str) -> (u16, String) {
        let mut state = lumap_control::web::RemoteState::default();
        self.e.populate_batch7_remote_state(&mut state);
        let got = RemoteRole::Full.parse_request_from(who.as_deref(), method, url, body, &state);
        for c in got.commands {
            assert!(matches!(c, RemoteCommand::Window(_)));
            let _ = self.e.run_remote_command(c, self.now);
        }
        (got.status, got.body)
    }

    fn open(&mut self, who: &Who) {
        let surface = self.surface();
        let body = format!(r#"{{"url":"{LINK}","surface":"{surface}"}}"#);
        assert_eq!(self.phone(who, "POST", "/api/page/open", &body).0, 200);
    }

    fn surface(&self) -> String {
        self.e.project.surfaces[0].id.clone()
    }

    fn told(&mut self, who: &Who) -> serde_json::Value {
        let (_, body) = self.phone(who, "GET", "/api/window", "");
        serde_json::from_str(&body).unwrap()
    }

    fn said(&self, who: &Who) -> Option<Result<String, String>> {
        self.e.window_remote.said.get(who).map(|s| s.1.clone())
    }

    /// Answers the question that is up, a yes once no phone's hands are on the computer.
    fn answer(&mut self, answer: WindowAnswer) {
        // A press that is still on its way counts as a phone's hand from the next look on.
        self.tick();
        if answer != WindowAnswer::No && self.e.phone_hands_on() {
            self.until("the phones' hands off", |r| !r.e.phone_hands_on());
        }
        let serial = self.e.window_question().unwrap().serial;
        self.e.answer_window_question(serial, answer);
    }

    /// Opens the page for the first phone, which may work it too, and gives its screen.
    fn page_on_wall(&mut self) -> String {
        let a = self.a.clone();
        self.open(&a);
        self.answer(WindowAnswer::YesAndWork);
        self.until(
            "the page on the wall",
            |r| matches!(r.said(&a), Some(Ok(t)) if t.contains("on the wall")),
        );
        let id = self.e.project.surfaces[0].source.clone();
        self.picture_of(&id);
        id
    }

    fn picture_of(&mut self, id: &str) {
        let id = id.to_string();
        self.until("a picture", |r| {
            r.e.sources.frame(&id).is_some() && r.e.workable(&id).is_ok()
        });
    }

    /// Shares the person's own window on the wall.
    fn own_window_on_wall(&mut self) -> String {
        let surface = self.surface();
        let (monitors, own) = (
            self.e.screens.monitors.clone(),
            self.e.screens.editor_monitor.clone(),
        );
        let id = self
            .e
            .put_screen_on_surfaces(
                ScreenTarget::Window { hwnd: OWN, pid: 7 },
                "Notes",
                &[surface],
                &monitors,
                own.as_deref(),
            )
            .unwrap();
        self.picture_of(&id);
        id
    }

    /// The browser's next window is `hwnd`, beside the ones that are listed already.
    fn next_page_is(&mut self, hwnd: u64) {
        let window = vec![FakeWindow::new(hwnd, 5)];
        let started: Arc<dyn Browser> = Arc::new(FakeBrowser::new(&self.desk, window));
        self.e.window_remote.opener = PageOpener::new(
            Some(self.desk.starter()),
            Arc::new(FakeNet::default()),
            started,
        )
        .with_wait(Duration::from_millis(400))
        .with_line_wait(Duration::from_millis(300));
        self.screens.set_windows(vec![
            FakeScreenBackend::sample_window(OWN, 7, "notepad.exe", "Notes"),
            page_window("Cats - YouTube"),
            FakeScreenBackend::sample_window(hwnd, 5, "msedge.exe", "Another page"),
        ]);
    }

    /// Opens `link` on the first surface, as a person at the computer does, and gives its screen.
    fn page_here(&mut self, link: &str) -> String {
        let surface = self.surface();
        self.e.open_page_here(link, &[surface]).unwrap();
        self.until("the page on the wall", |r| r.e.page_opening().is_none());
        assert!(self.e.failed_page().is_none(), "{:?}", self.e.failed_page());
        self.e.project.surfaces[0].source.clone()
    }

    /// Every screen in the show's list of content.
    fn screens_listed(&self) -> Vec<String> {
        let all = self.e.project.sources.iter();
        all.filter(|s| matches!(s.kind, SourceKind::Screen(_)))
            .map(|s| s.id.clone())
            .collect()
    }

    fn act(&mut self, who: &Who, path: &str, body: &str) {
        assert_eq!(self.phone(who, "POST", path, body).0, 200);
    }

    fn done(&mut self, start: &str) -> String {
        let desk = self.desk.clone();
        for _ in 0..2000 {
            if let Some(line) = desk.take_done().into_iter().find(|l| l.starts_with(start)) {
                return line;
            }
            self.tick();
            std::thread::sleep(Duration::from_millis(3));
        }
        panic!("{start} never came");
    }
}

#[test]
fn a_link_from_the_phone_waits_for_the_computers_yes_then_plays_and_closes_with_its_surface() {
    let mut r = rig();
    let before = r.e.project.surfaces[0].source.clone();
    let a = r.a.clone();
    r.open(&a);
    // Asked, and nothing started.
    let q = r.e.window_question().unwrap().clone();
    assert_eq!(
        (q.what.as_str(), q.about, q.paired),
        ("youtube.com", AskedAbout::Page, true)
    );
    assert_eq!(q.phone, "Ann's phone");
    assert_eq!(r.told(&a)["asking"], "you");
    // The question cannot be swapped for another under the person's finger.
    let other = format!(
        r#"{{"url":"https://example.com/","surface":"{}"}}"#,
        r.surface()
    );
    r.phone(&a, "POST", "/api/page/open", &other);
    assert_eq!(r.said(&a), Some(Err(ERR_STILL_ASKING.into())));
    assert_eq!(r.e.window_question(), Some(&q));
    for _ in 0..5 {
        r.tick();
    }
    assert!(r.browser.started().is_empty(), "started without a yes");

    // Neither an answer to another question nor the lab's click is a yes to this one.
    r.e.answer_window_question(q.serial + 1, WindowAnswer::Yes);
    r.e.window_remote.lab_hands = true;
    r.e.answer_window_question(q.serial, WindowAnswer::Yes);
    assert_eq!(r.e.window_question(), Some(&q));
    r.e.window_remote.lab_hands = false;

    r.answer(WindowAnswer::Yes);
    r.until("the page on the wall", |r| {
        r.e.project.surfaces[0].source != before
    });
    let id = r.e.project.surfaces[0].source.clone();
    assert_eq!(r.browser.started().len(), 1);
    // On the display without a projector.
    let place = r.done("PLACE");
    let x: i32 = place.split(' ').nth(3).unwrap().parse().unwrap();
    assert!((0..1920).contains(&x), "{place}");
    // The show file holds the site and not the address.
    assert!(!format!("{:?}", r.e.project).contains("dQw4w9WgXcQ"));
    assert_eq!(r.e.screen_name(&id), "youtube.com");

    // The film is made to fill the picture.
    assert_eq!(r.done("KEYS"), format!("KEYS {PAGE} 5 70"));
    // Opening it was the yes. Working it is another.
    let told = r.told(&a);
    assert_eq!(told["may_open"], true);
    assert_eq!(told["screens"][0]["may_work"], false);
    let tap = format!(r#"{{"screen":"{id}","x":0.5,"y":0.5}}"#);
    r.act(&a, "/api/window/tap", &tap);
    assert_eq!(r.said(&a), Some(Err(ERR_NO_YES.into())));
    r.act(&a, "/api/window/ask", &format!(r#"{{"screen":"{id}"}}"#));
    assert_eq!(
        r.e.window_question().map(|q| q.about),
        Some(AskedAbout::OwnPage)
    );
    r.answer(WindowAnswer::Yes);
    assert_eq!(r.told(&a)["screens"][0]["may_work"], true);

    // Taken off: that window closes, and only that one.
    r.phone(
        &a,
        "POST",
        "/api/page/close",
        &format!(r#"{{"screen":"{id}"}}"#),
    );
    r.until("the window closed", |r| !r.desk.has(PAGE));
    assert!(r.desk.has(OWN), "another window was closed");
    assert_eq!(r.e.project.surfaces[0].source, before);
}

#[test]
fn undo_another_show_and_lumap_closing_each_close_the_page_too() {
    let mut r = rig();
    let id = r.page_on_wall();
    // Kept as a page of lumap's own: its window is never looked for when the show opens again.
    let app = match &r.e.project.source(&id).unwrap().kind {
        SourceKind::Screen(share) => share.app.clone(),
        other => panic!("{other:?}"),
    };
    assert!(r.e.shared_here(&id, &app).unwrap().page);
    r.e.undo();
    r.until("closed by undo", |r| !r.desk.has(PAGE));

    let mut r = rig();
    r.page_on_wall();
    r.e.session_id += 1;
    r.until("closed by another show", |r| !r.desk.has(PAGE));

    // Another show ends every yes too, and the one that waits for an answer.
    let mut r = rig();
    r.page_on_wall();
    let (a, b) = (r.a.clone(), r.b.clone());
    r.open(&b);
    let mut next = Editor::new(demo_project(), None);
    next.adopt_services(&mut r.e);
    r.e = next;
    r.now = 0.0;
    assert!(r.e.window_question().is_none() && r.e.window_phones().is_empty());
    // The phones lumap remembers are the same ones, so each can ask again.
    assert!(r.e.paired(&a) && r.e.paired(&b));
    assert_eq!(r.told(&a)["may_open"], false);
    assert_eq!(r.said(&b), Some(Err(ERR_ANOTHER_SHOW.into())));
    r.until("closed by the next show", |r| !r.desk.has(PAGE));

    let mut r = rig();
    r.page_on_wall();
    let desk = r.desk.clone();
    drop(r);
    assert!(!desk.has(PAGE), "left open when lumap closed");
    assert!(desk.has(OWN));
}

#[test]
fn no_silence_and_a_running_show_open_nothing() {
    let mut r = rig();
    let b = r.b.clone();
    r.open(&None);
    r.answer(WindowAnswer::No);
    assert_eq!(r.said(&None), Some(Err(ERR_SAID_NO.into())));
    // It may not nag.
    r.open(&None);
    assert!(r.e.window_question().is_none());
    r.now += QUIET_SECONDS;
    r.tick();
    r.open(&None);
    assert!(r.e.window_question().is_some());
    // Another phone waits its turn.
    r.open(&b);
    assert_eq!(r.said(&b), Some(Err(ERR_ANOTHER_ASKS.into())));
    // Nobody answers.
    r.now += QUESTION_SECONDS;
    r.tick();
    assert!(r.e.window_question().is_none());
    assert_eq!(r.said(&None), Some(Err(ERR_NO_ANSWER.into())));
    // A question does not stay up over a show, and none comes up in one.
    r.open(&None);
    r.e.show_mode = true;
    r.tick();
    assert!(r.e.window_question().is_none());
    r.open(&None);
    assert_eq!(r.said(&None), Some(Err(ERR_SHOW_MODE.into())));
    assert!(r.browser.started().is_empty());
}

#[test]
fn every_display_with_a_projector_leaves_nowhere_to_open_a_page() {
    let mut r = rig();
    r.e.screens.monitors.remove(0);
    let surface = r.surface();
    let why = r.e.open_page_here(LINK, &[surface]).unwrap_err();
    assert_eq!(why, ERR_NO_DISPLAY);
}

#[test]
fn at_the_computer_nobody_is_asked_and_a_failure_offers_the_qr_code() {
    let mut r = rig();
    let surface = r.surface();
    let here = std::slice::from_ref(&surface);
    assert!(r.e.open_page_here("http://192.168.0.1/", here).is_err());
    r.e.window_remote.lab_hands = true;
    let why = r.e.open_page_here(LINK, here).unwrap_err();
    assert_eq!(why, ERR_A_PERSON_OPENS, "the lab opened a page");
    r.e.window_remote.lab_hands = false;
    r.e.open_page_here(LINK, here).unwrap();
    assert_eq!(r.e.page_opening(), Some("youtube.com"));
    assert_eq!(
        r.e.open_page_here(LINK, here).unwrap_err(),
        ERR_ONE_AT_A_TIME
    );
    r.until("the page on the wall", |r| r.e.page_opening().is_none());
    assert!(r.e.failed_page().is_none(), "{:?}", r.e.failed_page());

    // A browser that never shows a window.
    let mut r = rig();
    let nothing: Arc<dyn Browser> = Arc::new(FakeBrowser::new(&r.desk, Vec::new()));
    r.e.window_remote.opener = PageOpener::new(
        Some(r.desk.starter()),
        Arc::new(FakeNet::default()),
        nothing,
    )
    .with_wait(Duration::from_millis(50));
    r.e.open_page_here(LINK, here).unwrap();
    r.until("the failure", |r| r.e.failed_page().is_some());
    r.e.failed_page_as_qr().unwrap();
    assert!(r.e.failed_page().is_none());
    assert!(r
        .e
        .project
        .sources
        .iter()
        .any(|s| matches!(&s.kind, SourceKind::Image { path } if path.contains("link-"))));
}

#[test]
fn a_tap_reaches_only_a_window_with_a_yes_and_says_why_when_it_does_not_land() {
    let mut r = rig();
    let id = r.own_window_on_wall();
    let tap = format!(r#"{{"screen":"{id}","x":0.5,"y":0.5}}"#);
    let named = format!(r#"{{"screen":"{id}"}}"#);
    let (a, b) = (r.a.clone(), r.b.clone());
    let (a, b) = (&a, &b);
    r.act(a, "/api/window/tap", &tap);
    assert_eq!(r.said(a), Some(Err(ERR_NO_YES.into())));

    // A phone lumap does not know is sent to be paired, and nobody is asked.
    for path in ["/api/window/ask", "/api/window/tap"] {
        r.act(
            &None,
            path,
            if path.ends_with("tap") { &tap } else { &named },
        );
        assert_eq!(r.said(&None), Some(Err(ERR_PAIR_FIRST.into())));
        assert!(r.e.window_question().is_none());
    }

    r.act(a, "/api/window/ask", &named);
    let q = r.e.window_question().unwrap();
    assert_eq!((q.what.as_str(), q.about), ("Notes", AskedAbout::Window));
    r.answer(WindowAnswer::Yes);
    r.act(a, "/api/window/tap", &tap);
    assert!(r.done("TAP").starts_with(&format!("TAP {OWN} 7 1280 720 ")));

    // Another phone with a yes waits until the first has let go.
    r.act(b, "/api/window/ask", &named);
    r.answer(WindowAnswer::Yes);
    r.act(a, "/api/window/tap", &tap);
    r.act(b, "/api/window/tap", &tap);
    assert_eq!(r.said(b), Some(Err(ERR_ANOTHER_PHONE.into())));
    r.now += HOLD_SECONDS;
    r.done("TAP");

    // What only the computer sees comes back as a sentence.
    let refused = |r: &mut Rig, why: &'static str| {
        r.act(a, "/api/window/tap", &tap);
        r.until(why, |r| r.said(a) == Some(Err(why.into())));
        assert!(r.desk.take_done().is_empty(), "{why}: pressed anyway");
    };
    r.desk.change(OWN, |w| w.covered = true);
    refused(&mut r, ERR_COVERED);
    r.desk.change(OWN, |w| w.covered = false);
    r.desk.set_hands(true);
    refused(&mut r, ERR_HANDS);
    r.desk.set_hands(false);
    r.desk.set_locked(true);
    refused(&mut r, ERR_LOCKED);
    r.desk.set_locked(false);

    // Show mode, blackout and the cover win.
    r.e.show_mode = true;
    refused(&mut r, ERR_SHOW_MODE);
    r.e.show_mode = false;
    r.e.project.blackout = true;
    refused(&mut r, ERR_BLACKOUT);
    r.e.project.blackout = false;
    r.e.computer_cover_all_screens();
    refused(&mut r, ERR_COVERED_SCREEN);
    r.e.computer_uncover_all_screens();

    // A window that is not a player has the computer's sound and no more.
    let told = r.told(a);
    assert_eq!(
        told["screens"][0]["buttons"],
        serde_json::json!(["quieter", "louder", "mute"])
    );
    let play = format!(r#"{{"screen":"{id}","button":"play"}}"#);
    r.act(a, "/api/window/button", &play);
    assert_eq!(r.said(a), Some(Err(ERR_NO_BUTTON.into())));

    // One press at the computer ends it for everybody.
    assert_eq!(r.told(a)["screens"][0]["may_work"], true);
    r.e.stop_window_phones();
    refused(&mut r, ERR_NO_YES);
}

#[test]
fn presses_that_wait_are_never_done_once_the_computer_says_stop() {
    let stops: [(&str, fn(&mut Rig, Editor)); 5] = [
        ("stop", |r, _| r.e.stop_window_phones()),
        ("a cover", |r, _| {
            r.e.computer_cover_all_screens();
        }),
        ("blackout", |r, _| r.e.project.blackout = true),
        ("show mode", |r, _| r.e.show_mode = true),
        ("another show", |r, mut next| {
            next.adopt_services(&mut r.e);
            r.e = next;
        }),
    ];
    for (what, stop) in stops {
        let mut r = rig();
        // Made before the presses: making it takes longer than a press waits on a slow computer.
        let next = Editor::new(demo_project(), None);
        let id = r.own_window_on_wall();
        let a = r.a.clone();
        let named = format!(r#"{{"screen":"{id}"}}"#);
        r.act(&a, "/api/window/ask", &named);
        r.answer(WindowAnswer::Yes);
        r.desk.slow_down("LOOK", Duration::from_millis(500));
        let tap = format!(r#"{{"screen":"{id}","x":0.5,"y":0.5}}"#);
        for _ in 0..4 {
            r.act(&a, "/api/window/tap", &tap);
        }
        assert_eq!(r.e.window_remote.waiting.len(), 4, "{what}");
        stop(&mut r, next);
        r.e.window_brakes();
        r.until("every answer", |r| r.e.window_remote.waiting.is_empty());
        assert_eq!(r.said(&a), Some(Err(ERR_CALLED_OFF.into())), "{what}");
        assert_eq!(r.desk.take_done(), Vec::<String>::new(), "{what}");
    }
}

#[test]
fn a_phone_lumap_does_not_know_gets_one_page_and_a_show_keeps_pages_as_they_are() {
    let mut r = rig();
    r.open(&None);
    let q = r.e.window_question().unwrap().clone();
    assert!(!q.paired && q.phone.contains("full link"));
    // Even an answer the question does not offer gives it no more than the one page.
    r.answer(WindowAnswer::Always);
    r.until(
        "the page on the wall",
        |r| matches!(r.said(&None), Some(Ok(t)) if t.contains("on the wall")),
    );
    let id = r.e.project.surfaces[0].source.clone();
    assert!(r.e.window_remote.always.is_empty() && r.e.window_phones().is_empty());
    let told = r.told(&None);
    assert_eq!(told["may_open"], false);
    assert_eq!(told["pair_first"], ERR_PAIR_FIRST);
    assert_eq!(told["screens"][0]["may_work"], false);

    let close = format!(r#"{{"screen":"{id}"}}"#);
    // Not another phone's to close, nor anybody's while a show is on.
    let b = r.b.clone();
    r.act(&b, "/api/page/close", &close);
    assert_eq!(r.said(&b), Some(Err(ERR_NO_YES.into())));
    r.e.show_mode = true;
    r.act(&None, "/api/page/close", &close);
    assert_eq!(r.said(&None), Some(Err(ERR_SHOW_MODE.into())));
    assert_eq!(r.e.project.surfaces[0].source, id);
    r.e.show_mode = false;
    r.act(&None, "/api/page/close", &close);
    r.until("the window closed", |r| !r.desk.has(PAGE));
    // The next page is asked about again.
    r.open(&None);
    assert!(r.e.window_question().is_some());
}

#[test]
fn a_page_opened_again_on_its_surface_uses_its_earlier_screen_as_it_was_set() {
    let mut r = rig();
    let surface = r.surface();
    let before = r.e.project.surfaces[0].source.clone();
    let id = r.page_here(LINK);
    r.e.edit(|p| {
        p.surfaces[0].crop.w = 0.5;
        let source = p.sources.iter_mut().find(|s| s.id == id).unwrap();
        if let SourceKind::Screen(share) = &mut source.kind {
            share.called = "Film night".into();
            share.fps = 24;
            share.pointer = false;
        }
    });
    let set = r.e.project.source(&id).unwrap().clone();
    // Something else goes on the surface, so the page closes and its screen stays in the list.
    r.e.edit(|p| {
        p.put_on(&surface, &before);
    });
    r.until("the first page closed", |r| !r.desk.has(PAGE));
    let without = r.e.project.clone();

    r.next_page_is(PAGE + 1);
    assert_eq!(r.page_here("https://example.com/"), id);
    assert_eq!(r.screens_listed(), [id.as_str()]);
    assert_eq!(r.e.project.source(&id), Some(&set));
    assert_eq!(r.e.screen_info(&id).fps, 24);
    assert!((r.e.project.surfaces[0].crop.w - 0.5).abs() < 1e-9);
    assert!(r.desk.has(PAGE + 1));

    // One step back is the show as it was, with that page closed.
    r.e.undo();
    assert_eq!(r.e.project, without);
    r.until("closed by undo", |r| !r.desk.has(PAGE + 1));
}

#[test]
fn a_page_never_takes_a_screen_that_a_surface_still_shows() {
    let mut r = rig();
    let first = r.page_here(LINK);
    // Straight over the page that is on: undo can still put that one back.
    r.next_page_is(PAGE + 1);
    let second = r.page_here("https://example.com/");
    assert_ne!(second, first);
    r.until("the first page closed", |r| !r.desk.has(PAGE));
    // The third takes the first one's, which nothing shows, and the site's name is its own.
    r.next_page_is(PAGE + 2);
    assert_eq!(r.page_here("https://example.org/"), first);
    assert_eq!(r.screens_listed(), [first.as_str(), second.as_str()]);
    assert_eq!(r.e.screen_name(&first), "example.org");
    r.until("the second page closed", |r| !r.desk.has(PAGE + 1));

    // The second goes on another surface, so the fourth finds both in use.
    let other = r.e.project.surfaces[1].id.clone();
    r.e.edit(|p| {
        p.put_on(&other, &second);
    });
    r.next_page_is(PAGE + 3);
    let fourth = r.page_here("https://example.net/");
    assert_ne!(fourth, first);
    assert_ne!(fourth, second);
    assert_eq!(r.e.project.surfaces[1].source, second);
}

#[test]
fn a_page_never_takes_a_screen_that_the_show_still_names() {
    // One of the pictures that take turns on another surface.
    let in_turns = |p: &mut Project, id: &str| {
        let turns = Turns::new(vec![id.to_string()], 8.0, 0.0);
        p.sources.push(Source {
            id: "photos".into(),
            kind: SourceKind::Turns(turns),
        });
        p.surfaces[1].source = "photos".into();
    };
    // A cue that sets its pointer.
    let in_a_cue = |p: &mut Project, id: &str| {
        let value = (format!("/source/{id}/pointer"), ParamValue::Bool(false));
        p.cues.push(Cue {
            id: "film".into(),
            name: "Film".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: [value].into(),
        });
    };
    let ways: [(&str, fn(&mut Project, &str)); 2] = [("turns", in_turns), ("cue", in_a_cue)];
    for (what, name) in ways {
        let mut r = rig();
        let surface = r.surface();
        let before = r.e.project.surfaces[0].source.clone();
        let first = r.page_here(LINK);
        r.e.edit(|p| {
            name(p, &first);
            p.put_on(&surface, &before);
        });
        r.until("the first page closed", |r| !r.desk.has(PAGE));
        let kept = r.e.project.source(&first).unwrap().clone();
        r.next_page_is(PAGE + 1);
        assert_ne!(r.page_here("https://example.com/"), first, "{what}");
        assert_eq!(r.e.project.source(&first), Some(&kept), "{what}");
    }
}

#[test]
fn a_window_that_will_not_close_is_asked_again_until_it_is_gone() {
    let mut r = rig();
    r.page_on_wall();
    // The page asks whether to leave it, so the first tries do nothing.
    r.desk.change(PAGE, |w| w.stays_for = 2);
    r.e.undo();
    for _ in 0..200 {
        r.now += 1.0;
        r.tick();
        std::thread::sleep(Duration::from_millis(3));
    }
    assert!(!r.desk.has(PAGE), "it was asked only once");
    let asked = r.desk.take_done();
    let closes = asked.iter().filter(|l| l.starts_with("CLOSE")).count();
    assert_eq!(closes, 3, "{asked:?}");
}

#[test]
fn stop_opening_frees_the_opener_at_once_even_when_its_helper_hangs() {
    let mut r = rig();
    let surface = r.surface();
    let here = std::slice::from_ref(&surface);
    r.desk.hang_on(Some("WINS"));
    r.e.open_page_here(LINK, here).unwrap();
    r.tick();
    assert_eq!(
        r.e.open_page_here(LINK, here).unwrap_err(),
        ERR_ONE_AT_A_TIME
    );
    r.e.cancel_page_opening();
    assert!(r.e.page_opening().is_none());
    // The next one is on its way, and arrives once the helper that hangs has been ended.
    r.e.open_page_here(LINK, here).unwrap();
    r.desk.hang_on(None);
    r.until("the page on the wall", |r| r.e.page_opening().is_none());
    assert!(r.e.failed_page().is_none(), "{:?}", r.e.failed_page());
}

#[test]
fn a_yes_for_one_window_is_not_a_yes_for_the_next_one_in_its_place() {
    let mut r = rig();
    let id = r.page_on_wall();
    let a = r.a.clone();
    assert!(r.e.phone_may_work(&a, &id, (PAGE, 5)));
    assert!(!r.e.phone_may_work(&a, &id, (OWN, 7)));
    // Nor for another program's window that was given the same number.
    assert!(!r.e.phone_may_work(&a, &id, (PAGE, 6)));
    // A phone lumap has forgotten may nothing any more.
    assert!(r.e.remove_known_phone(a.as_deref().unwrap()).is_some());
    assert!(!r.e.phone_may_work(&a, &id, (PAGE, 5)) && !r.e.phone_may_open(&a));
    assert!(r.e.window_phones().is_empty());
}

#[test]
fn a_yes_that_can_be_a_phones_own_click_is_none() {
    let mut r = rig();
    // The pointer's helper is still at the click, as when it has to start first.
    let pointer = FakeDesktop::default();
    pointer.hang_on(Some("C L"));
    r.e.input_injector = OsInputInjector::with_helper(pointer.starter());
    r.e.set_allow_phone_pointer(true);
    let a = r.a.clone();
    r.open(&a);
    assert!(!r.e.phone_hands_on());
    let click = TrackpadPacket {
        client_id: "a-phone".into(),
        seq: 1,
        tap_click: true,
        ..TrackpadPacket::default()
    };
    let click = RemoteCommand::TrackpadKeyboard(TrackpadKeyboardCommand::Trackpad(click));
    let _ = r.e.run_remote_command(click, r.now);
    let serial = r.e.window_question().unwrap().serial;
    let yes = |r: &mut Rig| {
        for answer in [WindowAnswer::Yes, WindowAnswer::Always] {
            r.e.answer_window_question(serial, answer);
            assert!(r.e.window_question().is_some(), "a phone said {answer:?}");
        }
    };
    yes(&mut r);
    // Long after it was asked for: it can still land.
    for _ in 0..60 {
        r.tick();
    }
    yes(&mut r);
    // It lands, and for a moment after that a click is still taken for the phone's, also when
    // lumap was held up in between.
    let end = pointer.ender().unwrap();
    r.until("the click done", |r| {
        end();
        r.e.input_injector.injections() == (0, 1)
    });
    r.now += 30.0;
    r.tick();
    yes(&mut r);
    assert!(r.browser.started().is_empty());
    r.answer(WindowAnswer::Yes);
    assert!(r.e.window_question().is_none() && r.e.page_opening().is_some());

    // A no is anybody's, at once.
    let mut r = rig();
    let id = r.own_window_on_wall();
    let (a, b) = (r.a.clone(), r.b.clone());
    r.act(&a, "/api/window/ask", &format!(r#"{{"screen":"{id}"}}"#));
    r.answer(WindowAnswer::Yes);
    r.open(&b);
    // A phone at work in a window counts like one that has the pointer.
    let tap = format!(r#"{{"screen":"{id}","x":0.5,"y":0.5}}"#);
    r.act(&a, "/api/window/tap", &tap);
    let serial = r.e.window_question().unwrap().serial;
    r.e.answer_window_question(serial, WindowAnswer::Yes);
    assert!(r.e.window_question().is_some());
    r.e.answer_window_question(serial, WindowAnswer::No);
    assert!(r.e.window_question().is_none());
}

#[test]
fn what_a_phone_was_always_allowed_goes_with_the_phone() {
    let mut r = rig();
    let (a, b) = (r.a.clone(), r.b.clone());
    let (ann, ben) = (a.clone().unwrap(), b.clone().unwrap());
    r.open(&b);
    r.answer(WindowAnswer::Always);
    assert!(r.e.window_remote.always.contains(&ben) && r.e.phone_may_open(&b));
    // Removed at the computer.
    assert!(r.e.remove_known_phone(&ben).is_some());
    assert!(r.e.window_remote.always.is_empty() && r.e.window_remote.grants.is_empty());

    // Removed from another phone, which the editor is not told of.
    r.e.always_allow_pages(std::slice::from_ref(&ann));
    assert!(r.e.phone_may_open(&a));
    let _ = r.e.phone_store().remove_phone(&ann);
    r.tick();
    assert!(r.e.window_remote.always.is_empty());

    // Read back from the settings: nobody lumap does not remember.
    r.e.always_allow_pages(&[ann, ben, "phone-99".into()]);
    assert!(r.e.window_remote.always.is_empty());
}

#[test]
fn the_line_at_the_computer_shows_while_a_phone_may_and_the_editors_own_tick_drives_it() {
    let mut r = rig();
    assert!(r.e.window_phones().is_empty());
    r.page_on_wall();
    let ann = AllowedPhone {
        name: "Ann's phone".into(),
        pages: true,
        windows: true,
    };
    assert_eq!(r.e.window_phones(), [ann]);
    r.e.stop_window_phones();
    assert!(r.e.window_phones().is_empty());
    r.e.tick_couch_and_privacy(r.now + 0.5, 0);
    assert!((r.e.window_remote.clock - r.now - 0.5).abs() < 1e-9);
}

#[test]
fn a_film_that_will_not_fill_the_picture_is_said() {
    let mut r = rig();
    // The page asks about cookies: its title is not a film's.
    r.screens.set_windows(vec![
        FakeScreenBackend::sample_window(OWN, 7, "notepad.exe", "Notes"),
        page_window("Before you continue to YouTube"),
    ]);
    r.page_on_wall();
    r.desk.take_done();
    for _ in 0..150 {
        r.now += 1.0;
        r.tick();
    }
    assert_eq!(r.told(&None)["screens"][0]["note"], NOTE_NOT_FULL);
    let pressed = r.desk.take_done();
    assert!(
        !pressed.iter().any(|l| l.starts_with("KEYS")),
        "{pressed:?}"
    );
}

#[test]
fn a_phone_sees_the_picture_only_with_its_yes_and_when_screens_may_be_shown_and_are_uncovered() {
    let mut r = rig();
    let id = r.page_on_wall();
    let (a, b) = (r.a.clone(), r.b.clone());
    let url = format!("/api/window/picture?screen={id}");
    let look_as = |r: &mut Rig, who: &Who| -> serde_json::Value {
        let (_, body) = r.phone(who, "GET", &url, "");
        serde_json::from_str(&body).unwrap()
    };
    let look = |r: &mut Rig| look_as(r, &a);
    assert_eq!(look(&mut r)["hidden"], pictures::HIDDEN_OFF);
    r.e.cover_screens
        .set_show_screens_on_full_remote(true, true)
        .unwrap();
    // The switch is any full link's to turn on, so it is not enough by itself.
    assert_eq!(look_as(&mut r, &b)["hidden"], HIDDEN_NO_YES);
    assert_eq!(look_as(&mut r, &None)["hidden"], ERR_PAIR_FIRST);
    assert!(r.e.window_remote_state().pictures.is_empty());
    assert_eq!(look(&mut r)["wait"], true);
    // Asked again and again, as a phone does: nothing is made for one that stopped looking.
    let made = (0..2000).any(|_| {
        look(&mut r);
        r.tick();
        std::thread::sleep(Duration::from_millis(3));
        let state = r.e.window_remote_state();
        matches!(state.pictures.get(&id), Some(WindowPicture::Png { .. }))
    });
    assert!(made, "no picture came");
    assert_eq!(look_as(&mut r, &b)["hidden"], HIDDEN_NO_YES);
    let seen = look(&mut r);
    assert!(seen["png"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    r.e.computer_cover_all_screens();
    assert_eq!(look(&mut r)["hidden"], pictures::HIDDEN_COVERED);
}

#[test]
fn stopping_phones_tells_an_always_allowed_phone_once_and_leaves_others_quiet() {
    let mut r = rig();
    let (a, b) = (r.a.clone(), r.b.clone());
    r.e.window_remote.always.insert(a.clone().unwrap());
    let before = r.e.window_remote.said_count;
    assert_eq!(r.told(&a)["may_open"], true);
    assert_eq!(r.told(&b)["may_open"], false);

    r.e.stop_window_phones();

    assert_eq!(r.e.status, "No phone can use a window or open a page now.");
    assert!(r.e.window_remote.always.is_empty());
    assert_eq!(r.said(&a), Some(Err(ERR_STOPPED.into())));
    assert_eq!(r.e.window_remote.said_count, before + 1, "told once");
    assert_eq!(r.said(&b), None, "never allowed: told nothing");
    let told_a = r.told(&a);
    assert_eq!(told_a["may_open"], false);
    assert_eq!(told_a["said"]["ok"], false);
    assert_eq!(told_a["said"]["text"], ERR_STOPPED);
    assert!(r.told(&b).get("said").is_none());

    // An always-allowed phone with a live grant and pending question is still told once.
    r.open(&a);
    r.e.window_remote.always.insert(a.clone().unwrap());
    r.e.window_remote.grants.insert(
        a.clone(),
        Grant {
            pages: true,
            ..Grant::default()
        },
    );
    let before = r.e.window_remote.said_count;
    r.e.stop_window_phones();
    assert_eq!(r.said(&a), Some(Err(ERR_STOPPED.into())));
    assert_eq!(r.e.window_remote.said_count, before + 1, "told once");
}
