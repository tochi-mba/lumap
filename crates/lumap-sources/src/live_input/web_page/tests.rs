#![allow(clippy::unwrap_used)]

use super::opener::{ERR_NOT_CHECKED, ERR_NO_BROWSER, ERR_NO_WINDOW, ERR_TWO_WINDOWS};
use super::*;
use lumap_core::web_page::{PageAddress, ERR_LOCAL};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn on(hwnd: u64, act: Act) -> ActOn {
    ActOn {
        hwnd,
        pid: 7,
        frame: (640, 360),
        act,
    }
}

const fn tap(x: f64, y: f64) -> Act {
    Act::Tap {
        x,
        y,
        right: false,
        double: false,
    }
}

/// Does one act and waits for what came of it.
fn done(hand: &WindowHand, on: ActOn) -> Result<(), String> {
    let ticket = hand.ask(on).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(a) = hand.poll().into_iter().find(|a| a.ticket == ticket) {
            return a.result;
        }
        assert!(Instant::now() < until, "no answer");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_tap_lands_on_the_same_place_of_the_real_window() {
    let desk = FakeDesktop::new(vec![FakeWindow::new(10, 7)]);
    let hand = WindowHand::new(Some(desk.starter()));
    done(&hand, on(10, tap(0.5, 0.25))).unwrap();
    done(
        &hand,
        on(
            10,
            Act::Scroll {
                x: 0.5,
                y: 0.5,
                dx: 0,
                dy: -3,
            },
        ),
    )
    .unwrap();
    done(&hand, on(10, Act::Text("h\u{e9}".into()))).unwrap();
    done(&hand, on(10, Act::Keys(vec![vec![16, 78], vec![13]]))).unwrap();
    done(&hand, on(10, Act::Volume(0xAF))).unwrap();
    assert_eq!(
        desk.take_done(),
        [
            "TAP 10 7 1280 720 640 180 L 1",
            "WHEEL 10 7 1280 720 640 360 0 -3",
            "TEXT 10 7 0068,00e9",
            "KEYS 10 7 16+78,13",
            "VOL 175",
        ]
    );
    // What was typed is in no debug text.
    assert_eq!(format!("{:?}", Act::Text("secret".into())), "Text");
}

#[test]
fn nothing_is_pressed_when_the_window_is_not_the_one_or_not_reachable() {
    let desk = FakeDesktop::new(vec![FakeWindow::new(10, 7), FakeWindow::new(11, 8)]);
    let hand = WindowHand::new(Some(desk.starter()));
    let refused = |hwnd, act| done(&hand, on(hwnd, act)).unwrap_err();
    // Another program's window with that number, and one that is gone.
    assert_eq!(refused(11, tap(0.5, 0.5)), ERR_GONE);
    assert_eq!(refused(99, tap(0.5, 0.5)), ERR_GONE);
    desk.change(10, |w| w.covered = true);
    assert_eq!(refused(10, tap(0.5, 0.5)), ERR_COVERED);
    desk.change(10, |w| {
        w.covered = false;
        w.stuck_behind = true;
    });
    assert_eq!(refused(10, Act::Text("x".into())), ERR_BEHIND);
    // A tall window in a wide picture: the right of the picture is black.
    desk.change(10, |w| w.size = (360, 720));
    assert_eq!(refused(10, tap(0.9, 0.5)), ERR_OUTSIDE);
    desk.set_hands(true);
    assert_eq!(refused(10, tap(0.1, 0.5)), ERR_HANDS);
    desk.set_hands(false);
    desk.set_locked(true);
    assert_eq!(refused(10, tap(0.1, 0.5)), ERR_LOCKED);
    desk.set_locked(false);
    desk.change(10, |w| w.admin = true);
    assert_eq!(refused(10, tap(0.1, 0.5)), ERR_ADMIN);
    assert!(desk.take_done().is_empty(), "something was pressed");
}

#[test]
fn a_helper_that_will_not_start_is_said_and_tried_again() {
    let desk = FakeDesktop::new(vec![FakeWindow::new(10, 7)]);
    desk.set_dead(true);
    let hand = WindowHand::new(Some(desk.starter()));
    assert_eq!(done(&hand, on(10, tap(0.5, 0.5))).unwrap_err(), ERR_HELPER);
    desk.set_dead(false);
    assert_eq!(done(&hand, on(10, tap(0.5, 0.5))), Ok(()));
    let none = WindowHand::new(None);
    assert!(!none.supported());
    assert_eq!(none.ask(on(10, Act::Close)).unwrap_err(), ERR_WINDOWS_ONLY);
}

#[test]
fn calling_off_ends_what_waits_and_what_has_only_looked_but_never_a_close() {
    let desk = FakeDesktop::new(vec![FakeWindow::new(10, 7), FakeWindow::new(11, 7)]);
    // Each look takes a while, so the first act has looked and not pressed when the call comes.
    desk.slow_down("LOOK", Duration::from_millis(300));
    let hand = WindowHand::new(Some(desk.starter()));
    let mut tickets: Vec<u64> = (0..5)
        .map(|_| hand.ask(on(10, tap(0.5, 0.5))).unwrap())
        .collect();
    tickets.push(hand.ask(on(10, Act::Volume(0xAD))).unwrap());
    let close = hand.ask(on(11, Act::Close)).unwrap();
    tickets.push(close);
    std::thread::sleep(Duration::from_millis(80));
    hand.call_off();
    let answers = hand.finish(tickets, Duration::from_secs(10));
    assert_eq!(answers.len(), 7);
    for a in answers {
        let expected = if a.ticket == close {
            Ok(())
        } else {
            Err(ERR_CALLED_OFF.to_string())
        };
        assert_eq!(a.result, expected);
    }
    assert_eq!(desk.take_done(), ["CLOSE 11 7"]);
    // What is asked after it is done as ever.
    assert_eq!(done(&hand, on(10, tap(0.5, 0.5))), Ok(()));
}

fn ask(url: &str, dir: &std::path::Path) -> OpenAsk {
    OpenAsk {
        page: PageAddress::read(url).unwrap(),
        place: (100, 50, 1280, 720),
        profile: dir.join("browser"),
    }
}

fn open(opener: &PageOpener, ask: OpenAsk) -> Result<OpenedWindow, String> {
    opener
        .open(ask)
        .wait(Duration::from_secs(20))
        .expect("no answer")
}

fn opener(desk: &FakeDesktop, net: FakeNet, browser: &Arc<FakeBrowser>) -> PageOpener {
    let browser: Arc<dyn Browser> = Arc::<FakeBrowser>::clone(browser);
    PageOpener::new(Some(desk.starter()), Arc::new(net), browser)
        .with_wait(Duration::from_millis(400))
}

#[test]
fn a_page_opens_in_lumaps_own_browser_and_only_its_new_window_is_taken() {
    let dir = tempfile::tempdir().unwrap();
    // The person's own window, and a page lumap opened before.
    let old = FakeWindow {
        ours: true,
        ..FakeWindow::new(20, 5)
    };
    let desk = FakeDesktop::new(vec![FakeWindow::new(10, 7), old]);
    let browser = Arc::new(FakeBrowser::new(&desk, vec![FakeWindow::new(21, 5)]));
    let got = open(
        &opener(&desk, FakeNet::default(), &browser),
        ask("https://youtu.be/dQw4w9WgXcQ", dir.path()),
    );
    assert_eq!(got, Ok(OpenedWindow { hwnd: 21, pid: 5 }));
    assert_eq!(desk.take_done(), ["PLACE 21 5 100 50 1280 720"]);

    let started = browser.started();
    assert_eq!(started.len(), 1);
    let args: Vec<String> = started[0]
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args.last().unwrap(),
        "--app=https://www.youtube.com/watch?v=dQw4w9WgXcQ"
    );
    assert!(args[0].starts_with("--user-data-dir="));
    // Nothing that opens a door into the browser or weakens it.
    for bad in [
        "remote-debugging",
        "disable-web-security",
        "no-sandbox",
        "ignore-certificate",
        "host-resolver-rules",
        "allow-file-access",
        "load-extension",
    ] {
        assert!(!args.iter().any(|a| a.contains(bad)), "{bad}");
    }
}

#[test]
fn an_address_that_leads_home_never_starts_the_browser() {
    let dir = tempfile::tempdir().unwrap();
    let desk = FakeDesktop::default();
    let router: IpAddr = [192, 168, 1, 1].into();
    let public: IpAddr = "2a00:1:2:3::9".parse().unwrap();
    let browser = Arc::new(FakeBrowser::new(&desk, vec![FakeWindow::new(1, 1)]));
    let nets = [
        // A public name with a number at home, also when only one of its numbers is.
        FakeNet::default().name("example.com", &[[8, 8, 8, 8].into(), router]),
        // A device at home with a public IPv6 number.
        FakeNet::default()
            .name("example.com", &[public])
            .here("2a00:1:2:3::5".parse().unwrap()),
        // A server that sends on to the router, by its number and by a name.
        FakeNet::default().sends_on("https://example.com/", "http://192.168.1.1/admin"),
        FakeNet::default()
            .sends_on("https://example.com/", "https://inside.example.org/")
            .name("inside.example.org", &[router]),
    ];
    for net in nets {
        let got = open(
            &opener(&desk, net, &browser),
            ask("https://example.com/", dir.path()),
        );
        assert_eq!(got.unwrap_err(), ERR_LOCAL);
    }
    // A name nobody has, and a server that sends round in a ring.
    let lost = FakeNet::default().name("example.com", &[]);
    let ring = FakeNet::default().sends_on("https://example.com/", "https://example.com/");
    for net in [lost, ring] {
        assert!(open(
            &opener(&desk, net, &browser),
            ask("https://example.com/", dir.path())
        )
        .is_err());
    }
    // A server that cannot be heard out, at the first hop and at the second.
    for net in [
        FakeNet::default().silent("https://example.com/"),
        FakeNet::default()
            .sends_on("https://example.com/", "https://example.org/")
            .silent("https://example.org/"),
    ] {
        let got = open(
            &opener(&desk, net, &browser),
            ask("https://example.com/", dir.path()),
        );
        assert_eq!(got.unwrap_err(), ERR_NOT_CHECKED);
    }
    assert!(browser.started().is_empty(), "the browser was started");
}

#[test]
fn no_browser_no_window_and_two_windows_are_each_said() {
    let dir = tempfile::tempdir().unwrap();
    let page = || ask("https://example.com/", dir.path());
    let desk = FakeDesktop::default();
    let missing = Arc::new(FakeBrowser::missing());
    let none = opener(&desk, FakeNet::default(), &missing);
    assert_eq!(none.ready().unwrap_err(), ERR_NO_BROWSER);
    assert_eq!(open(&none, page()).unwrap_err(), ERR_NO_BROWSER);

    let silent = Arc::new(FakeBrowser::new(&desk, Vec::new()));
    let quiet = opener(&desk, FakeNet::default(), &silent);
    assert_eq!(quiet.ready(), Ok(()));
    assert_eq!(open(&quiet, page()).unwrap_err(), ERR_NO_WINDOW);

    let desk = FakeDesktop::default();
    let pair = vec![FakeWindow::new(31, 5), FakeWindow::new(32, 5)];
    let two = Arc::new(FakeBrowser::new(&desk, pair));
    let got = open(&opener(&desk, FakeNet::default(), &two), page());
    assert_eq!(got.unwrap_err(), ERR_TWO_WINDOWS);
    assert!(!desk.has(31) && !desk.has(32), "they were left open");

    let elsewhere = PageOpener::new(None, Arc::new(FakeNet::default()), two);
    assert_eq!(elsewhere.ready().unwrap_err(), ERR_WINDOWS_ONLY);
}

#[test]
fn a_window_that_comes_after_the_page_was_given_up_is_closed_and_is_not_the_next_page() {
    let dir = tempfile::tempdir().unwrap();
    let page = || ask("https://example.com/", dir.path());
    let ours = |hwnd| FakeWindow {
        ours: true,
        ..FakeWindow::new(hwnd, 5)
    };
    let desk = FakeDesktop::new(vec![FakeWindow::new(10, 7), ours(20)]);
    let slow = Arc::new(FakeBrowser::new(&desk, Vec::new()));
    let opener = opener(&desk, FakeNet::default(), &slow).with_wait(Duration::from_secs(1));
    assert_eq!(open(&opener, page()).unwrap_err(), ERR_NO_WINDOW);
    // The answer came at once, and the window only now.
    desk.add(ours(21));
    let next = opener.open(page());
    let until = Instant::now() + Duration::from_secs(10);
    while desk.has(21) {
        assert!(Instant::now() < until, "the late window was left open");
        std::thread::sleep(Duration::from_millis(5));
    }
    // It was not taken for the page asked for since, and no other window was touched.
    let got = next.wait(Duration::from_secs(20)).expect("no answer");
    assert_eq!(got.unwrap_err(), ERR_NO_WINDOW);
    assert!(desk.has(10) && desk.has(20));
    assert_eq!(desk.take_done(), ["CLOSE 21 5"]);
}

#[test]
fn a_helper_that_hangs_is_ended_and_the_next_page_opens() {
    let dir = tempfile::tempdir().unwrap();
    let page = || ask("https://example.com/", dir.path());
    let desk = FakeDesktop::default();
    let browser = Arc::new(FakeBrowser::new(&desk, vec![FakeWindow::new(21, 5)]));
    let opener =
        opener(&desk, FakeNet::default(), &browser).with_line_wait(Duration::from_millis(150));
    desk.hang_on(Some("WINS"));
    assert_eq!(open(&opener, page()).unwrap_err(), ERR_HELPER);
    assert!(browser.started().is_empty());
    // Hung after the window came: it is not left open.
    desk.hang_on(Some("PLACE"));
    assert_eq!(open(&opener, page()).unwrap_err(), ERR_HELPER);
    assert!(!desk.has(21), "the window was left open");
    desk.hang_on(None);
    assert_eq!(open(&opener, page()), Ok(OpenedWindow { hwnd: 21, pid: 5 }));
}

#[test]
fn a_page_stopped_on_its_way_never_stays_and_never_becomes_the_next_page() {
    let dir = tempfile::tempdir().unwrap();
    let page = || ask("https://example.com/", dir.path());
    let desk = FakeDesktop::default();
    let browser = Arc::new(FakeBrowser::new(&desk, vec![FakeWindow::new(21, 5)]));
    let opener = opener(&desk, FakeNet::default(), &browser);
    // Stopped while the browser starts: the window that comes all the same is closed again.
    let coming = opener.open(page());
    let until = Instant::now() + Duration::from_secs(10);
    while browser.started().is_empty() {
        assert!(Instant::now() < until, "the browser never started");
        std::thread::sleep(Duration::from_millis(1));
    }
    if let Some(came) = coming.stop() {
        // It came first: then whoever stops it closes it.
        desk.starter()()
            .unwrap()
            .exchange(&format!("CLOSE {} {}", came.hwnd, came.pid))
            .unwrap();
    }
    while desk.has(21) {
        assert!(Instant::now() < until, "the window was left open");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(coming.take().is_none());
    // The next one waits for that, and gets a window of its own.
    assert!(open(&opener, page()).is_ok());
    assert!(desk.has(21));
}
