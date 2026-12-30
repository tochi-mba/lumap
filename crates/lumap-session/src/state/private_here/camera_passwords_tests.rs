//! A camera's password typed once: remembered by this computer, written nowhere else, and given
//! up when a person says so. The store is a stand-in, the camera a real socket on this
//! computer, and every password is made up.

use super::*;
use crate::this_computer::{ThisComputer, FILE_NAME};
use lumap_core::project::{CameraKind, CameraRole, Project, Source, SourceKind, WifiCamProtocol};
use lumap_sources::live_input::camera::{
    name_of, place_of, ActionCamBackend, CameraBackend, CompositeCameraBackend, FakeCamera,
};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MADE_UP: &str = "made-up-plum-7";
/// `ann:` and [`MADE_UP`] as a camera hears them.
const HEARD: &str = "Authorization: Basic YW5uOm1hZGUtdXAtcGx1bS03";

#[derive(Default)]
struct Drawer {
    kept: Mutex<BTreeMap<String, String>>,
    refuses: AtomicBool,
    /// It refuses what has this in its name.
    refuses_at: Mutex<Option<String>>,
}

impl Drawer {
    fn works(&self) -> Result<(), String> {
        let stuck = self.refuses.load(Ordering::Acquire);
        (!stuck).then_some(()).ok_or("the drawer is stuck".into())
    }
}

impl PasswordStore for Drawer {
    fn save(&self, name: &str, secret: &str) -> Result<(), String> {
        self.works()?;
        let at = self.refuses_at.lock().unwrap().clone();
        if at.is_some_and(|at| name.contains(&at)) {
            return Err("the drawer is stuck".into());
        }
        let mut kept = self.kept.lock().unwrap();
        kept.insert(name.into(), secret.into());
        Ok(())
    }
    fn load(&self, name: &str) -> Result<Option<String>, String> {
        self.works()?;
        Ok(self.kept.lock().unwrap().get(name).cloned())
    }
    fn forget(&self, name: &str) -> Result<(), String> {
        self.works()?;
        self.kept.lock().unwrap().remove(name);
        Ok(())
    }
}

/// A computer: its settings folder, its password store, and lumap started on it. Each start
/// has cameras of its own, so nothing of the last one is in memory.
struct Computer {
    dir: tempfile::TempDir,
    drawer: Arc<Drawer>,
}

impl Computer {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            drawer: Arc::default(),
        }
    }

    fn show(&self, url: &str) -> PathBuf {
        let mut p = Project::default();
        p.sources.push(Source {
            id: "Garden".into(),
            kind: SourceKind::Camera { device: url.into() },
        });
        let path = self.dir.path().join("mine.lumap.toml");
        p.save(&path).unwrap();
        path
    }

    fn start(&self, show: &Path) -> Editor {
        let desk = FakeCamera::solid("Desk Cam (passwords test)", 8, 8, [1, 2, 3, 255]);
        let cameras: Arc<dyn CameraBackend> = Arc::new(CompositeCameraBackend::new(
            Box::new(desk),
            ActionCamBackend::default(),
        ));
        use_store(cameras.scope(), Arc::<Drawer>::clone(&self.drawer));
        let settings = self.dir.path().join("computer");
        Editor::open_in(show, cameras, Some(settings)).unwrap()
    }

    fn places(&self) -> BTreeSet<String> {
        let dir = self.dir.path().join("computer");
        ThisComputer::load(&dir).0.camera_passwords
    }

    /// Everything lumap wrote on this computer.
    fn written(&self) -> String {
        let file = self.dir.path().join("computer").join(FILE_NAME);
        std::fs::read_to_string(file).unwrap_or_default()
            + &std::fs::read_to_string(self.dir.path().join("mine.lumap.toml")).unwrap()
    }
}

/// A camera that wants a password, and what it was told.
fn camera() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/shot.jpg", listener.local_addr().unwrap());
    let heard: Arc<Mutex<Vec<String>>> = Arc::default();
    let hears = Arc::clone(&heard);
    std::thread::spawn(move || {
        for sock in listener.incoming() {
            let Ok(mut sock) = sock else { break };
            let mut buf = [0_u8; 2048];
            let n = sock.read(&mut buf).unwrap_or(0);
            let said = String::from_utf8_lossy(&buf[..n]).into_owned();
            hears.lock().unwrap().push(said);
            let _ = sock.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
        }
    });
    (url, heard)
}

fn creds() -> CameraCredentials {
    CameraCredentials {
        username: "ann".into(),
        password: MADE_UP.into(),
    }
}

/// Draws `e` until `done`, as the frame loop does.
fn until(e: &mut Editor, what: &str, mut done: impl FnMut(&Editor) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done(e) {
        assert!(Instant::now() < deadline, "never: {what}: {}", e.status);
        e.say_held_call();
        e.poll_sources(true);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Puts the camera at `url` on the show's list of cameras.
fn list(p: &mut Project, url: &str) {
    p.camera.views.push(CameraSlot {
        id: "garden".into(),
        name: "Garden".into(),
        kind: CameraKind::WifiCam {
            url: url.into(),
            protocol: WifiCamProtocol::Auto,
            adapter: None,
            wakeup_url: None,
            username: None,
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
}

fn yes(e: &mut Editor, url: &str) {
    let asked = e.asked_camera(url).unwrap();
    assert!(e.allow_address(&asked));
}

#[test]
fn a_password_typed_once_is_there_the_next_time_and_written_nowhere() {
    let pc = Computer::new();
    let (url, heard) = camera();
    let show = pc.show(&url);
    let mut e = pc.start(&show);
    yes(&mut e, &url);
    e.type_camera_password(&url, "Garden", creds(), true);
    until(&mut e, "remembered", |e| {
        e.status == "The password of Garden is remembered on this computer."
    });
    assert!(e.camera_password(&url).remembered && !e.camera_password_is_for_now(&url));
    e.save().unwrap();
    drop(e);
    let place = place_of(&url).unwrap();
    assert_eq!(pc.places(), BTreeSet::from([place.clone()]));
    let kept = pc.drawer.kept.lock().unwrap().clone();
    assert!(kept[&name_of(&place)].contains(MADE_UP));
    assert!(!pc.written().contains("plum"));

    // The room starts with the computer: nobody types anything.
    let before = heard.lock().unwrap().len();
    let mut e = pc.start(&show);
    until(&mut e, "the camera is told", |_| {
        heard.lock().unwrap()[before..]
            .iter()
            .any(|r| r.contains(HEARD))
    });
    assert!(!format!("{:?} {}", e.project, e.status).contains("plum"));
}

#[test]
fn a_camera_waiting_for_a_yes_has_no_password_remembered() {
    let pc = Computer::new();
    let (url, heard) = camera();
    let mut e = pc.start(&pc.show(&url));
    e.type_camera_password(&url, "Garden", creds(), true);
    assert!(e.status.contains("allow its address first"), "{}", e.status);
    assert!(e.camera_password_is_for_now(&url));
    assert!(pc.places().is_empty() && heard.lock().unwrap().is_empty());
    drop_from_session(&url);
}

#[test]
fn a_store_that_refuses_leaves_the_password_for_this_session_and_says_so() {
    let pc = Computer::new();
    let (url, _heard) = camera();
    let mut e = pc.start(&pc.show(&url));
    yes(&mut e, &url);
    pc.drawer.refuses.store(true, Ordering::Release);
    e.type_camera_password(&url, "Garden", creds(), true);
    until(&mut e, "refused", |e| e.status.contains("did not take"));
    assert!(e.status.contains("Garden") && !e.status.contains("stuck"));
    assert!(e.camera_password_is_for_now(&url));
    assert!(pc.places().is_empty());
    // Once more, now that the store works, with nothing to type.
    pc.drawer.refuses.store(false, Ordering::Release);
    e.remember_camera_password(&url, "Garden");
    until(&mut e, "remembered", |e| {
        e.status.contains("is remembered on")
    });
    assert_eq!(pc.places().len(), 1);
}

#[test]
fn forgetting_takes_it_out_of_the_store_or_says_it_is_still_there() {
    let pc = Computer::new();
    let (url, _heard) = camera();
    let mut e = pc.start(&pc.show(&url));
    yes(&mut e, &url);
    e.type_camera_password(&url, "Garden", creds(), true);
    until(&mut e, "remembered", |e| {
        e.status.contains("is remembered on")
    });
    pc.drawer.refuses.store(true, Ordering::Release);
    e.forget_camera_password(&url, "Garden");
    until(&mut e, "not let go", |e| {
        e.status.contains("did not let go")
    });
    assert!(e.camera_password(&url).remembered && pc.places().len() == 1);

    pc.drawer.refuses.store(false, Ordering::Release);
    e.forget_camera_password(&url, "Garden");
    until(&mut e, "forgotten", |e| {
        e.status == "lumap forgot the password of Garden."
    });
    assert_eq!(e.camera_password(&url), PasswordState::default());
    assert!(!e.camera_password_is_for_now(&url));
    assert!(pc.places().is_empty() && pc.drawer.kept.lock().unwrap().is_empty());
}

#[test]
fn a_new_password_not_to_be_remembered_takes_the_old_one_away() {
    let pc = Computer::new();
    let (url, _heard) = camera();
    let mut e = pc.start(&pc.show(&url));
    yes(&mut e, &url);
    e.type_camera_password(&url, "Garden", creds(), true);
    e.type_camera_password(&url, "Garden", creds(), false);
    until(&mut e, "forgotten", |e| {
        e.status.contains("remembered before is forgotten")
    });
    assert!(e.camera_password_is_for_now(&url));
    assert!(pc.places().is_empty() && pc.drawer.kept.lock().unwrap().is_empty());
    drop_from_session(&url);
}

#[test]
fn a_camera_taken_off_the_show_leaves_its_password_to_be_found_and_undo_has_it_back() {
    let pc = Computer::new();
    let (url, _heard) = camera();
    let mut e = pc.start(&pc.show(&url));
    yes(&mut e, &url);
    e.type_camera_password(&url, "Garden", creds(), true);
    until(&mut e, "remembered", |e| {
        e.status.contains("is remembered on")
    });
    let place = place_of(&url).unwrap();
    // Content has no row with a Forget button, so it is found under the list.
    assert_eq!(e.camera_passwords_elsewhere(), std::slice::from_ref(&place));
    assert!(e.edit(|p| list(p, &url)));
    assert!(e.camera_passwords_elsewhere().is_empty());
    assert!(e.edit(|p| p.camera.views.clear()));
    assert_eq!(e.camera_passwords_elsewhere(), std::slice::from_ref(&place));
    assert!(e.undo());
    assert!(e.camera_password(&url).remembered && e.camera_passwords_elsewhere().is_empty());
    assert!(e.redo());
    e.forget_camera_password_at(&place);
    until(&mut e, "forgotten", |e| e.status.contains("lumap forgot"));
    assert!(!e.status.contains("127.0.0.1"), "{}", e.status);
    assert!(pc.places().is_empty() && e.camera_passwords_elsewhere().is_empty());
}

#[test]
fn a_camera_whose_yes_was_taken_back_still_has_its_password_to_be_found() {
    let pc = Computer::new();
    let (url, _heard) = camera();
    let mut e = pc.start(&pc.show(&url));
    assert!(e.edit(|p| list(p, &url)));
    yes(&mut e, &url);
    e.type_camera_password(&url, "Garden", creds(), true);
    until(&mut e, "remembered", |e| {
        e.status.contains("is remembered on")
    });
    assert!(e.camera_passwords_elsewhere().is_empty());
    let asked = e.asked_camera(&url).unwrap();
    assert!(e.refuse_address(&asked));
    assert_eq!(e.camera_passwords_elsewhere(), [place_of(&url).unwrap()]);
}

#[test]
fn a_password_kept_for_half_of_a_camera_is_not_kept_at_all() {
    // The call that wakes it is one place and its picture another; the store takes the second.
    let pc = Computer::new();
    let gone = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = gone.local_addr().unwrap().port();
    drop(gone);
    let (wakes, _heard) = camera();
    let device = CameraKind::WifiCam {
        url: format!("rtsp://127.0.0.1:{port}/live"),
        protocol: WifiCamProtocol::Rtsp,
        adapter: None,
        wakeup_url: Some(wakes),
        username: None,
    }
    .stream_key();
    let mut e = pc.start(&pc.show(&device));
    yes(&mut e, &device);
    *pc.drawer.refuses_at.lock().unwrap() = Some("http://".into());
    e.type_camera_password(&device, "Garden", creds(), true);
    assert_eq!(pc.places().len(), 2);
    until(&mut e, "refused", |e| e.status.contains("did not take"));
    until(&mut e, "all of it gone", |_| {
        pc.places().is_empty() && pc.drawer.kept.lock().unwrap().is_empty()
    });
    assert!(e.camera_password_is_for_now(&device));
    drop_from_session(&device);
}

#[test]
fn an_answer_of_the_store_reaches_the_list_whoever_asked() {
    // The show was opened again before the store answered: nobody waits for it any more.
    let pc = Computer::new();
    let (url, _heard) = camera();
    let mut e = pc.start(&pc.show(&url));
    yes(&mut e, &url);
    pc.drawer.refuses.store(true, Ordering::Release);
    e.type_camera_password(&url, "Garden", creds(), true);
    e.here.passwords_asked.clear();
    until(&mut e, "off the list", |_| pc.places().is_empty());
}
