//! A show someone sent that calls addresses by itself: what is asked, what an answer reaches,
//! and that nobody hears from this computer before it. Asked of real sockets on this computer.

use super::*;
use crate::this_computer::ThisComputer;
use lumap_core::project::{CameraRole, CameraSlot, Source, WifiCamProtocol};
use lumap_sources::live_input::camera::{
    refusal, ActionCamBackend, CameraBackend, CompositeCameraBackend, FakeCamera,
};
use lumap_sources::Standby;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A computer: its settings folder, its cameras, and a folder of shows.
struct Computer {
    dir: tempfile::TempDir,
    cameras: Arc<dyn CameraBackend>,
}

impl Computer {
    fn new() -> Self {
        let desk = FakeCamera::solid("Desk Cam (addresses test)", 8, 8, [1, 2, 3, 255]);
        Self {
            dir: tempfile::tempdir().unwrap(),
            cameras: Arc::new(CompositeCameraBackend::new(
                Box::new(desk),
                ActionCamBackend::default(),
            )),
        }
    }

    fn write(&self, name: &str, project: &Project) -> PathBuf {
        let path = self.dir.path().join(format!("{name}.lumap.toml"));
        project.save(&path).unwrap();
        path
    }

    fn open(&self, show: &Path) -> Editor {
        let computer = self.dir.path().join("computer");
        Editor::open_in(show, Arc::clone(&self.cameras), Some(computer)).unwrap()
    }

    fn book(&self) -> ThisComputer {
        ThisComputer::load(&self.dir.path().join("computer")).0
    }

    fn waits(&self, device: &str) -> bool {
        refusal(self.cameras.scope(), device).is_some()
    }
}

/// Somebody's device in the home, who notices being called.
fn device() -> (TcpListener, String) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/video", listener.local_addr().unwrap());
    (listener, url)
}

/// A show whose camera content is at `url`.
fn sent(url: &str) -> Project {
    let mut p = Project::default();
    p.sources.push(Source {
        id: "Garden".into(),
        kind: SourceKind::Camera { device: url.into() },
    });
    p
}

fn slot(name: &str, kind: CameraKind) -> CameraSlot {
    CameraSlot {
        id: name.to_lowercase(),
        name: name.into(),
        kind,
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    }
}

/// Draws `e` for a while, as the frame loop does.
fn draw(e: &mut Editor, during: Duration) {
    let until = Instant::now() + during;
    while Instant::now() < until {
        e.say_held_call();
        e.poll_sources(true);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Draws `e` until somebody calls `l`.
fn is_called(e: &mut Editor, l: &TcpListener) {
    let until = Instant::now() + Duration::from_secs(10);
    while l.accept().is_err() {
        assert!(Instant::now() < until, "nobody called");
        draw(e, Duration::from_millis(10));
    }
}

fn yes_to_all(e: &mut Editor) {
    let asked = e.here_questions();
    let yes = asked.addresses.iter().map(|a| a.key.clone()).collect();
    assert!(e.answer_here(&asked, &yes));
}

#[test]
fn a_sent_show_s_camera_is_called_only_after_the_yes_and_then_in_every_show() {
    let pc = Computer::new();
    let (listener, url) = device();
    let first = pc.write("first", &sent(&url));
    let mut e = pc.open(&first);
    draw(&mut e, Duration::from_millis(400));
    assert!(listener.accept().is_err(), "opening the show called it");
    assert_eq!(e.sources.standby("Garden"), Some(Standby::WaitingForYou));
    let asked = e.here_questions().addresses;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].does, "Open the camera Garden");
    assert!(asked[0].explains.contains("/video"), "{asked:?}");
    assert!(e.preflight_here().is_some(), "the checks say it");

    yes_to_all(&mut e);
    assert!(e.here_questions().is_empty());
    is_called(&mut e, &listener);
    drop(e);

    // A room that starts with this computer, and another show with the same camera: nobody is
    // asked, and it opens by itself.
    let second = pc.write("second", &sent(&url));
    for show in [&first, &second] {
        let mut e = pc.open(show);
        assert!(e.here_questions().is_empty());
        assert_eq!(e.camera_say(&url), Some(Say::Yes));
        is_called(&mut e, &listener);
    }
}

#[test]
fn a_no_is_kept_and_changed_later() {
    let pc = Computer::new();
    let (listener, url) = device();
    let show = pc.write("sent", &sent(&url));
    let mut e = pc.open(&show);
    let asked = e.here_questions();
    assert!(e.answer_here(&asked, &BTreeSet::new()));
    drop(e);
    let mut e = pc.open(&show);
    assert!(e.here_questions().is_empty(), "asked once");
    assert_eq!(e.show_addresses()[0].say, Say::No);
    draw(&mut e, Duration::from_millis(300));
    assert!(listener.accept().is_err());

    let camera = e.asked_camera(&url).unwrap();
    assert!(e.allow_address(&camera));
    is_called(&mut e, &listener);
    assert!(e.refuse_address(&camera));
    assert_eq!(e.camera_say(&url), Some(Say::No));
    assert!(pc.waits(&url));
    assert!(pc.book().addresses.is_empty());
}

#[test]
fn typing_an_address_here_is_a_yes_and_an_edit_by_anybody_else_is_not() {
    let pc = Computer::new();
    let mut e = pc.open(&pc.write("mine", &Project::default()));
    let typed = CameraKind::WifiCam {
        url: "rtsp://192.0.2.7:554/live".into(),
        protocol: WifiCamProtocol::ViidureRtsp,
        adapter: None,
        wakeup_url: None,
        username: None,
    };
    e.camera_typed_here(&typed);
    let mine = slot("Sofa", typed.clone());
    assert!(e.edit(|p| p.camera.views.push(mine)));
    assert!(e.here_questions().is_empty());
    assert!(!pc.waits(&typed.stream_key()));
    assert_eq!(pc.book().addresses.len(), 2, "the one that wakes it too");

    // The lab, the assistant, undo: only the address differs, by its port.
    let moved = |p: &mut Project| {
        if let CameraKind::WifiCam { url, .. } = &mut p.camera.views[0].kind {
            *url = "rtsp://192.0.2.7:555/live".into();
        }
    };
    assert!(e.edit(moved));
    let asked = e.here_questions().addresses;
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].does, "Open the camera Sofa");
    assert!(pc.waits(&e.project.camera.views[0].hub_key()));
    assert!(e.undo());
    assert!(e.here_questions().is_empty());
    assert!(e.redo());
    assert_eq!(e.here_questions().addresses.len(), 1);
}

#[test]
fn the_answers_never_travel_in_the_show() {
    let pc = Computer::new();
    let show = pc.write("sent", &sent("http://192.0.2.7:8080/video"));
    let mut e = pc.open(&show);
    yes_to_all(&mut e);
    assert!(e.edit(|p| p.name = "mine".into()));
    e.save().unwrap();
    let copy = pc.dir.path().join("copy.lumap.toml");
    e.save_as(&copy).unwrap();
    for file in [&show, &copy] {
        let text = std::fs::read_to_string(file).unwrap();
        assert_eq!(text.matches("192.0.2.7").count(), 1, "{text}");
        assert!(!text.contains("addresses"), "{text}");
    }
    // A show that says it was answered is not believed.
    let forged = std::fs::read_to_string(&copy).unwrap()
        + "\n[this_computer]\naddresses = [\"http://192.0.2.7:8080/video\"]\n";
    let sent_on = pc.dir.path().join("sent-on.lumap.toml");
    std::fs::write(&sent_on, forged).unwrap();
    let friend = Computer::new();
    if let Ok(e) = Editor::open_in(
        &sent_on,
        Arc::clone(&friend.cameras),
        Some(friend.dir.path().join("computer")),
    ) {
        assert_eq!(e.here_questions().addresses.len(), 1);
        assert!(friend.waits("http://192.0.2.7:8080/video"));
    }
}

#[test]
fn a_password_in_an_address_is_not_read_out() {
    let pc = Computer::new();
    let e = pc.open(&pc.write("sent", &sent("http://192.0.2.7/snap?pwd=hunter2&door=1")));
    let asked = &e.here_questions().addresses[0];
    assert!(asked.explains.contains("door=1"), "{asked:?}");
    assert!(!asked.explains.contains("hunter2"), "{}", asked.explains);
}

#[test]
fn nothing_is_asked_over_a_live_show_and_the_camera_waits() {
    let pc = Computer::new();
    let (listener, url) = device();
    let mut e = pc.open(&pc.write("sent", &sent(&url)));
    e.show_mode = true;
    draw(&mut e, Duration::from_millis(300));
    assert!(e.here_questions().is_empty());
    assert_eq!(e.unanswered().addresses.len(), 1);
    assert!(listener.accept().is_err());
    e.show_mode = false;
    assert_eq!(e.here_questions().addresses.len(), 1);
}

#[test]
fn a_yes_taken_back_in_another_window_reaches_this_one() {
    let pc = Computer::new();
    let camera = "http://192.0.2.7:8080/video";
    let show = pc.write("sent", &sent(camera));
    let mut e = pc.open(&show);
    e.camera_typed_here(&CameraKind::Device {
        device: camera.into(),
    });
    assert!(!pc.waits(camera));
    ThisComputer::change(&pc.dir.path().join("computer"), |c| c.addresses.clear()).unwrap();
    // What was read of the file is old.
    e.here.read_at = None;
    e.say_held_call();
    assert!(pc.waits(camera));
    assert_eq!(e.show_addresses()[0].say, Say::Unanswered);
}

#[test]
fn opening_another_show_drops_what_only_the_last_one_was_told() {
    let pc = Computer::new();
    let stream = "rtsp://192.0.2.7:554/live";
    // No settings folder: a yes counts for this window's show and is kept nowhere.
    let mut e = Editor::open_in(
        &pc.write("mine", &Project::default()),
        Arc::clone(&pc.cameras),
        None,
    )
    .unwrap();
    e.camera_typed_here(&CameraKind::Device {
        device: stream.into(),
    });
    assert!(!pc.waits(stream));
    let e = pc.open(&pc.write("sent", &sent(stream)));
    assert!(pc.waits(stream));
    assert_eq!(e.here_questions().addresses.len(), 1);
}

#[test]
fn every_camera_the_show_names_is_asked_about_once() {
    let pc = Computer::new();
    let mut p = sent("http://192.0.2.7/video");
    p.camera.device = "http://192.0.2.7/video".into();
    p.camera.draw_device = "rtsp://192.0.2.8/live".into();
    let action = CameraKind::ActionCam {
        address: "192.0.2.9".into(),
        adapter: None,
        exposure: None,
    };
    let webcam = CameraKind::Device {
        device: "Desk Cam (addresses test)".into(),
    };
    p.camera.views = vec![slot("Head", action), slot("Desk", webcam)];
    let e = pc.open(&pc.write("sent", &p));
    let asked = e.here_questions().addresses;
    let keys: BTreeSet<&str> = asked.iter().map(|a| a.key.as_str()).collect();
    assert_eq!(keys.len(), asked.len(), "{asked:#?}");
    for key in [
        "http://192.0.2.7:80/video",
        "rtsp://192.0.2.8:554/live",
        "actioncam://192.0.2.9:8080",
    ] {
        assert!(keys.contains(key), "{key}: {asked:#?}");
    }
    assert_eq!(asked.len(), 3, "{asked:#?}");
}

#[test]
fn a_game_s_messages_ask_before_sending_even_on_this_computer() {
    let pc = Computer::new();
    let mut p = Project::default();
    p.game.enabled = true;
    p.game.osc_port = 0;
    p.game.osc_host = "127.0.0.1".into();
    let e = pc.open(&pc.write("off", &p));
    assert!(e.game_messages_may_go(), "port 0 sends nowhere");
    assert!(e.here_questions().is_empty());

    p.game.osc_port = 9001;
    for (home, expected) in [
        ("127.0.0.1", "osc://127.0.0.1:9001"),
        ("localhost", "osc://127.0.0.1:9001"),
        (" LOCALHOST ", "osc://127.0.0.1:9001"),
        ("::1", "osc://[::1]:9001"),
        ("[::1]", "osc://[::1]:9001"),
    ] {
        p.game.osc_host = home.into();
        let e = pc.open(&pc.write("home", &p));
        assert!(!e.game_messages_may_go(), "{home} must ask first");
        let asked = e.asked_game().unwrap();
        assert_eq!(asked.key, expected, "{home}");
        assert_eq!(
            asked.does,
            "Send the game's messages to a program on this computer"
        );
        assert_eq!(e.here_questions().addresses.len(), 1, "{home}");
    }

    // Allowing localhost:9001 consents for normalised 127.0.0.1:9001, not port 9002.
    p.game.osc_host = "localhost".into();
    let mut e = pc.open(&pc.write("home-yes", &p));
    yes_to_all(&mut e);
    assert!(e.game_messages_may_go());
    e.game_settings(|g| g.osc_host = "127.0.0.1".into());
    assert!(
        e.game_messages_may_go(),
        "normalised loopback shares consent"
    );
    e.game_settings(|g| g.osc_port = 9002);
    assert!(!e.game_messages_may_go(), "another port is another yes");

    p.game.osc_host = "Collector.example.invalid".into();
    let mut e = pc.open(&pc.write("sent", &p));
    assert!(!e.game_messages_may_go());
    let asked = e.asked_game().unwrap();
    assert_eq!(asked.key, "osc://collector.example.invalid:9001");
    assert_eq!(asked.does, "Send the game's messages to another computer");
    assert_eq!(e.here_questions().addresses.len(), 1);
    yes_to_all(&mut e);
    assert!(e.game_messages_may_go());
    e.game_settings(|g| g.osc_port = 9002);
    assert!(!e.game_messages_may_go(), "another port is another yes");
}

#[test]
fn a_yes_that_cannot_be_written_opens_the_camera_until_the_show_is_closed() {
    let pc = Computer::new();
    let (listener, url) = device();
    let show = pc.write("sent", &sent(&url));
    let mut e = pc.open(&show);
    let folder = pc.dir.path().join("computer");
    std::fs::create_dir_all(&folder).unwrap();
    let held = crate::folders::hold_lock(&folder.join(crate::this_computer::LOCK_FILE)).unwrap();
    let asked = e.here_questions();
    let yes = asked.addresses.iter().map(|a| a.key.clone()).collect();
    assert!(!e.answer_here(&asked, &yes));
    assert!(
        e.status.contains("until you close this show"),
        "{}",
        e.status
    );
    assert!(e.here_questions().is_empty(), "the window closes");
    is_called(&mut e, &listener);
    // Reading the file again does not take it away.
    e.here.read_at = None;
    e.say_held_call();
    assert_eq!(e.camera_say(&url), Some(Say::Yes));
    drop(e);
    drop(held);
    let e = pc.open(&show);
    assert!(pc.waits(&url));
    assert_eq!(e.here_questions().addresses.len(), 1, "asked again");
}

#[test]
fn where_a_woken_camera_says_its_picture_is_is_asked_about_and_a_no_lasts() {
    let calls = |last: &str| -> Vec<String> {
        let all = ["http://192.0.2.7:80/", "http://192.0.2.7:80/wake", last];
        all.map(str::to_string).to_vec()
    };
    let named = calls("rtsp://192.0.2.7:9000/off");
    assert!(camera_named_the_last(&named));
    assert!(!camera_named_the_last(&named[..2]));
    assert!(!camera_named_the_last(
        &["rtsp://192.0.2.7:554/live".into()]
    ));
    // What the camera said is not known after a restart: the no is to the camera all the same.
    let refused = refused_as(&named);
    assert_eq!(refused, [named.join(" "), named[..2].join(" ")]);
    assert_eq!(refused_as(&named[..2]), [named[..2].join(" ")]);

    let mut here = Here {
        cameras_scope: u64::MAX,
        ..Here::default()
    };
    here.answer_addresses(vec![(named[..2].to_vec(), true)]);
    assert_eq!(here.say_of(&named[..2]), Say::Yes);
    assert_eq!(here.say_of(&named), Say::Unanswered);
    here.answer_addresses(vec![(named.clone(), false)]);
    assert_eq!(here.say_of(&named[..2]), Say::No);
    here.answer_addresses(vec![(named.clone(), true)]);
    assert_eq!(here.say_of(&named), Say::Yes);
    assert!(here.book.addresses_refused.is_empty());
}

#[test]
fn a_room_that_starts_by_itself_names_the_camera_that_waits_and_not_its_address() {
    let pc = Computer::new();
    let (listener, url) = device();
    let show = pc.write("sent", &sent(&url));
    let mut e = pc.open(&show);
    e.start_up();
    e.tell_what_waits_live();
    let said = e.problem.clone().unwrap();
    assert!(said.starts_with(super::super::WAITS_LIVE), "{said}");
    assert!(said.contains("Open the camera Garden"), "{said}");
    assert!(!said.contains("127.0.0.1"), "{said}");
    draw(&mut e, Duration::from_millis(200));
    assert!(listener.accept().is_err(), "it was called");
}
