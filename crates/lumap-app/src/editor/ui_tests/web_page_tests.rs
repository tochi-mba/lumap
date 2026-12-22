//! A link from the phone, through the real web server, the real question and its real buttons.
//! The browser, the desktop and the network are fakes: nothing opens and no mouse moves.

use super::*;
use egui_kittest::kittest::NodeT;
use lumap_control::lab::{LabRequest, UiEvent};
use lumap_core::project::Placement;
use lumap_session::state::window_remote::{WindowAnswer, WindowRemote};
use lumap_sources::live_input::input_inject::OsInputInjector;
use lumap_sources::live_input::screens::{FakeScreenBackend, ScreenBackend, ScreenRuntime};
use lumap_sources::live_input::web_page::{
    Browser, FakeBrowser, FakeDesktop, FakeNet, FakeWindow, PageOpener, WindowHand,
};
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

const PAGE: u64 = 21;

type Ui = Harness<'static, LumapApp>;

fn rig() -> (Ui, FakeDesktop, Arc<FakeBrowser>) {
    let mut project = demo_project();
    for out in &mut project.outputs {
        out.placement = Some(Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
    }
    let screens: Arc<dyn ScreenBackend> = Arc::new(FakeScreenBackend::new(
        vec![FakeScreenBackend::sample_window(
            PAGE,
            5,
            "msedge.exe",
            "Cats - YouTube",
        )],
        vec![FakeScreenBackend::sample_display(1, "DISPLAY1", 0, true)],
    ));
    let (sources, _) = lumap_sources::SourceSet::open_with_screens(
        &project,
        std::path::Path::new("."),
        &lumap_sources::live_input::camera::backend(),
        &ScreenRuntime::new(screens),
    );
    let mut editor = Editor::new(project, None);
    editor.sources = sources;
    let desk = FakeDesktop::default();
    let browser = Arc::new(FakeBrowser::new(&desk, vec![FakeWindow::new(PAGE, 5)]));
    let started: Arc<dyn Browser> = Arc::<FakeBrowser>::clone(&browser);
    editor.window_remote = WindowRemote::with(
        PageOpener::new(Some(desk.starter()), Arc::new(FakeNet::default()), started)
            .with_wait(Duration::from_millis(400)),
        WindowHand::new(Some(desk.starter())),
    );
    (harness(editor), desk, browser)
}

fn shows_a_page(h: &Ui) -> bool {
    let p = &h.state().editor.project;
    p.source(&p.surfaces[0].source)
        .is_some_and(|s| matches!(s.kind, lumap_core::project::SourceKind::Screen(_)))
}

fn wait(h: &mut Ui, what: &str, f: impl Fn(&Ui) -> bool) {
    for _ in 0..1000 {
        h.step();
        if f(h) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never came: {what}");
}

/// Starts the remote with a phone list of its own and gives the key of a phone paired with a
/// PIN for the Full remote.
fn paired_phone(h: &mut Ui, phones: &std::path::Path) -> String {
    let editor = &mut h.state_mut().editor;
    editor.use_phone_store_dir(phones);
    editor.start_ephemeral_remote();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let store = editor.phone_store();
    let pin = store.issue_role_pin(lumap_control::web::RemoteRole::Full, now);
    let from = lumap_control::web::phones::PinFrom::new([192, 0, 2, 1].into(), None);
    let (_, key, _) = store
        .redeem_pin(from, &pin.pin, Some("Ann's phone"), now, false)
        .unwrap();
    settle(h);
    key
}

/// Asks for `url` on the first surface with `key`, or with the plain full link.
fn ask_to_open(h: &mut Ui, key: Option<&str>, url: &str) {
    ask_to_open_now(h, key, url);
    settle(h);
}

/// The same, with the request there and no frame drawn yet.
fn ask_to_open_now(h: &Ui, key: Option<&str>, url: &str) {
    let surface = h.state().editor.project.surfaces[0].id.clone();
    let open = format!(r#"{{"url":"{url}","surface":"{surface}"}}"#);
    let answer = http(h, key, "POST", "/api/page/open", &open);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
}

fn enabled(h: &Ui, label: &str) -> bool {
    !h.get_by_label(label).accesskit_node().is_disabled()
}

/// Presses `label` once the question takes an answer.
fn press_when_ready(h: &mut Ui, label: &str) {
    wait(h, label, |h| {
        h.query_by_label(label).is_some() && enabled(h, label)
    });
    h.get_by_label(label).click();
    settle(h);
}

/// Sends a request to the remote's real server, as the phone with `key` or as somebody with the
/// plain full link, and gives its answer.
fn http(h: &Ui, key: Option<&str>, method: &str, path: &str, body: &str) -> String {
    let (addr, token) = {
        let remote = h.state().editor.remote.as_ref().unwrap();
        let port = remote.addr().port();
        (
            std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            key.unwrap_or_else(|| remote.token()).to_string(),
        )
    };
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn a_link_from_a_phone_is_asked_about_once_and_one_press_stops_the_phone() {
    let _settings = settings_guard();
    let (mut h, desk, browser) = rig();
    let phones = tempfile::tempdir().unwrap();
    let key = paired_phone(&mut h, phones.path());
    let ann = Some(key.as_str());
    let film = "https://youtu.be/dQw4w9WgXcQ";

    ask_to_open_now(&h, ann, film);
    wait(&mut h, "the question", |h| {
        h.query_by_label("Open it").is_some()
    });
    assert!(h
        .query_by_label("Ann's phone wants to open this web page on the wall:")
        .is_some());
    assert!(h.query_by_label("youtube.com").is_some());
    for more in [
        "Open it and let this phone work it",
        "Always let this phone open web pages",
    ] {
        assert!(h.query_by_label(more).is_some(), "{more}");
    }
    assert!(
        browser.started().is_empty(),
        "opened before anybody said yes"
    );

    // Not under a click that was on its way when the question came up.
    assert!(!enabled(&h, "Open it"));
    press_when_ready(&mut h, "Open it");
    assert!(h.query_by_label("Open it").is_none());
    wait(&mut h, "the page on the wall", shows_a_page);
    assert_eq!(browser.started().len(), 1);

    // It says so while the phone may, and one press ends it.
    let line = "Ann's phone can open web pages here: stop";
    wait(&mut h, "the line", |h| h.query_by_label(line).is_some());
    h.get_by_label(line).click();
    settle(&mut h);
    assert!(h.query_by_label(line).is_none());
    ask_to_open(&mut h, ann, film);
    wait(&mut h, "being asked again", |h| {
        h.query_by_label("No, not now").is_some()
    });
    h.get_by_label("No, not now").click();
    settle(&mut h);
    assert_eq!(browser.started().len(), 1, "opened after a no");

    // Undo takes the page off, and its window goes with it.
    assert!(h.state_mut().editor.undo());
    wait(&mut h, "the window closed", |_| !desk.has(PAGE));
}

#[test]
fn each_question_waits_before_it_takes_a_yes_and_shows_the_whole_site() {
    let _settings = settings_guard();
    let (mut h, _desk, browser) = rig();
    let phones = tempfile::tempdir().unwrap();
    let key = paired_phone(&mut h, phones.path());
    // Somebody with the plain link: one page, and nothing else is offered.
    let long = "youtube.com.watch.video.player.of.the.evening.evil.example";
    ask_to_open(&mut h, None, &format!("https://{long}/"));
    wait(&mut h, "the question", |h| h.query_by_label(long).is_some());
    assert!(h
        .query_by_label("Always let this phone open web pages")
        .is_none());
    assert!(h
        .query_by_label("Open it and let this phone work it")
        .is_none());
    wait(&mut h, "the first question to be ready", |h| {
        enabled(h, "Open it")
    });

    // That one goes and another comes with no frame between them, as a phone that asks again
    // and again can do: the button under the finger is not ready any more.
    let first = h.state().editor.window_question().unwrap().serial;
    h.state_mut()
        .editor
        .answer_window_question(first, WindowAnswer::No);
    ask_to_open_now(&h, Some(&key), "https://example.org/");
    h.step();
    let second = h.state().editor.window_question().unwrap().serial;
    assert_ne!(first, second);
    assert!(!enabled(&h, "Open it"), "ready before it was read");
    h.get_by_label("Open it").click();
    h.step();
    h.step();
    assert!(h.state().editor.window_question().is_some());
    press_when_ready(&mut h, "Open it");
    wait(&mut h, "the page on the wall", shows_a_page);
    let started = browser.started();
    assert_eq!(started.len(), 1);
    let page = started[0].last().unwrap().to_string_lossy().into_owned();
    assert_eq!(page, "--app=https://example.org/");
}

#[test]
fn a_phone_that_has_the_pointer_cannot_press_the_yes_to_its_own_question() {
    let _settings = settings_guard();
    let (mut h, _desk, browser) = rig();
    // No real mouse: the pointer's helper is a fake one.
    let pointer = FakeDesktop::default();
    let editor = &mut h.state_mut().editor;
    editor.input_injector = OsInputInjector::with_helper(pointer.starter());
    editor.set_allow_phone_pointer(true);
    let phones = tempfile::tempdir().unwrap();
    let key = paired_phone(&mut h, phones.path());
    ask_to_open(&mut h, Some(&key), "https://example.org/");
    wait(&mut h, "the question to be ready", |h| {
        h.query_by_label("Open it").is_some() && enabled(h, "Open it")
    });

    let tap = r#"{"client_id":"ann","seq":1,"tap_click":true}"#;
    let answer = http(&h, Some(&key), "POST", "/api/trackpad", tap);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    // Its click comes to the window like any other.
    h.get_by_label("Open it").click();
    h.step();
    h.step();
    assert!(h.state().editor.window_question().is_some(), "it said yes");
    assert!(!enabled(&h, "Open it") && enabled(&h, "No, not now"));
    assert!(h
        .query_by_label_contains("A phone used this computer a moment ago")
        .is_some());
    assert!(browser.started().is_empty());

    // A person a moment later.
    press_when_ready(&mut h, "Open it");
    wait(&mut h, "the page on the wall", shows_a_page);
}

#[test]
fn a_phone_that_has_the_pointer_cannot_answer_for_what_a_show_may_call() {
    use crate::editor::panels::steps::smart_home_calls::{SAVE, TITLE};
    use lumap_session::state::private_here::Say;
    const GARDEN: &str = "http://192.0.2.7/video";
    let _settings = settings_guard();
    let (mut h, _desk, _) = rig();
    let computer = tempfile::tempdir().unwrap();
    let pointer = FakeDesktop::default();
    let editor = &mut h.state_mut().editor;
    editor.use_this_computer_in(computer.path());
    editor.input_injector = OsInputInjector::with_helper(pointer.starter());
    editor.set_allow_phone_pointer(true);
    assert!(editor.edit(|p| {
        p.sources.push(lumap_core::project::Source {
            id: "Garden".into(),
            kind: lumap_core::project::SourceKind::Camera {
                device: GARDEN.into(),
            },
        });
    }));
    let phones = tempfile::tempdir().unwrap();
    let key = paired_phone(&mut h, phones.path());
    wait(&mut h, "the show's question", |h| {
        h.query_by_label(TITLE).is_some() && enabled(h, SAVE)
    });
    // The person ticks it, and the phone's click lands on the button.
    h.get_by_label_contains("Open the camera Garden").click();
    settle(&mut h);
    let tap = r#"{"client_id":"ann","seq":1,"tap_click":true}"#;
    let answer = http(&h, Some(&key), "POST", "/api/trackpad", tap);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    h.get_by_label(SAVE).click();
    h.step();
    h.step();
    let say = |h: &Ui| h.state().editor.camera_say(GARDEN);
    assert_eq!(say(&h), Some(Say::Unanswered), "it said yes");
    assert!(!enabled(&h, SAVE));
    assert!(h
        .query_by_label_contains("A phone used this computer a moment ago")
        .is_some());
    // A moment later it is the person's to press again. (Not pressed: that would call it.)
    wait(&mut h, "the phone's hands off", |h| enabled(h, SAVE));
    assert_eq!(say(&h), Some(Say::Unanswered));
}

#[test]
fn a_phone_stopped_in_show_mode_is_out_of_the_settings_too() {
    let _settings = settings_guard();
    let (mut h, _desk, _) = rig();
    h.state_mut().settings_applied = true;
    let phones = tempfile::tempdir().unwrap();
    let key = paired_phone(&mut h, phones.path());
    ask_to_open(&mut h, Some(&key), "https://example.org/");
    press_when_ready(&mut h, "Always let this phone open web pages");
    wait(&mut h, "the page on the wall", shows_a_page);
    assert_eq!(h.state().settings.window_phones.len(), 1);

    h.state_mut().editor.show_mode = true;
    h.run_steps(3);
    let line = "Ann's phone can open web pages here: stop";
    h.get_by_label(line).click();
    h.run_steps(3);
    assert!(h.query_by_label(line).is_none());
    assert!(h.state().settings.window_phones.is_empty(), "still kept");
}

#[test]
fn the_lab_can_neither_answer_a_phones_question_nor_open_a_page() {
    let _settings = settings_guard();
    let (mut h, _desk, browser) = rig();
    let phones = tempfile::tempdir().unwrap();
    let key = paired_phone(&mut h, phones.path());
    let click = |label: &str| {
        LabRequest::UiInput(UiEvent::Click {
            label: label.into(),
            nth: None,
        })
    };
    // The lab listens, and its tree is there to click in.
    let tree = h.state_mut().lab.submit(LabRequest::UiTree);
    h.run_steps(8);
    assert!(tree.try_recv().is_ok());

    // What it had waiting when the question came up is never done.
    ask_to_open_now(&h, Some(&key), "https://example.org/");
    let shared = h.state().lab.plugin_handle();
    for _ in 0..50 {
        let mut s = shared.lock().unwrap();
        s.queue.push_back(vec![egui::Event::Text("x".into())]);
    }
    h.step();
    h.step();
    assert!(h.state().editor.window_question().is_some());
    assert!(shared.lock().unwrap().queue.is_empty());

    // Nor can it press anything while the question is up, ready or not.
    wait(&mut h, "the question to be ready", |h| {
        enabled(h, "Open it")
    });
    let answers: Vec<_> = ["Open it", "Always let this phone open web pages"]
        .map(|label| h.state_mut().lab.submit(click(label)))
        .into();
    h.run_steps(8);
    for answer in answers {
        assert!(answer.try_recv().is_err(), "the lab was not held up");
    }
    assert!(h.state().editor.window_question().is_some());
    assert!(browser.started().is_empty());
    // A person's no lets the lab go on; what it then clicks is not there any more.
    h.get_by_label("No, not now").click();
    h.run_steps(8);
    assert!(h.state().editor.window_question().is_none());
    assert!(browser.started().is_empty());

    // Putting a page on a surface is a person's too.
    let surface = h.state().editor.project.surfaces[0].id.clone();
    let editor = &mut h.state_mut().editor;
    editor.open_screen_picker(vec![surface.clone()], None, None);
    editor.screens.picker.web_address = "https://example.org/".into();
    settle(&mut h);
    let put = format!("Put web page on {surface}");
    let pressed = h.state_mut().lab.submit(click(&put));
    h.run_steps(12);
    assert!(pressed.try_recv().is_ok());
    assert!(browser.started().is_empty() && h.state().editor.page_opening().is_none());
    assert!(h.state().editor.screens.picker.error.is_some());
    // The same button under a person's hand.
    h.get_by_label(&put).click();
    settle(&mut h);
    wait(&mut h, "the page on the wall", shows_a_page);
}

#[test]
fn a_page_goes_on_a_surface_from_the_picker_with_no_phone_at_all() {
    let _settings = settings_guard();
    let (mut h, _desk, browser) = rig();
    let surface = h.state().editor.project.surfaces[0].id.clone();
    h.state_mut()
        .editor
        .open_screen_picker(vec![surface.clone()], None, None);
    settle(&mut h);
    let put = format!("Put web page on {surface}");
    assert!(h.get_by_label(&put).accesskit_node().is_disabled());

    // An address at home is refused in the picker, which stays.
    let type_in = |h: &mut Ui, text: &str| {
        h.state_mut().editor.screens.picker.web_address = text.into();
        settle(h);
        h.get_by_label(&put).click();
        settle(h);
    };
    type_in(&mut h, "http://192.168.1.1/");
    assert!(h.state().editor.screens.picker.open);
    assert!(h.state().editor.screens.picker.error.is_some());

    type_in(&mut h, "https://example.com/menu");
    assert!(!h.state().editor.screens.picker.open);
    wait(&mut h, "the page on the wall", shows_a_page);
    assert_eq!(browser.started().len(), 1);
    assert!(h.query_by_label("Open it").is_none(), "it asked");
}

#[test]
fn a_page_that_cannot_open_offers_the_qr_code() {
    let _settings = settings_guard();
    let (mut h, desk, _) = rig();
    let nothing: Arc<dyn Browser> = Arc::new(FakeBrowser::new(&desk, Vec::new()));
    let net = Arc::new(FakeNet::default());
    h.state_mut().editor.window_remote.opener =
        PageOpener::new(Some(desk.starter()), net, nothing).with_wait(Duration::from_millis(40));
    let surface = h.state().editor.project.surfaces[0].id.clone();
    h.state_mut()
        .editor
        .open_page_here("https://example.com/menu", &[surface])
        .unwrap();
    let qr = "Show the link as a QR code";
    wait(&mut h, "the offer", |h| h.query_by_label(qr).is_some());
    // The window finds its size and its place in its first frames.
    settle(&mut h);
    h.get_by_label(qr).click();
    settle(&mut h);
    assert!(h.query_by_label(qr).is_none());
    assert!(h.state().editor.status.contains("QR code"));
}
