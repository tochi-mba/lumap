//! A network camera's password in the editor: typed on its row or as it is added, remembered on
//! this computer, asked for once when the camera did not take it, and forgotten. The store is a
//! stand-in, the camera a socket on this computer, and every password is made up.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::camera_password::{FORGET, REMEMBER, USE};
use crate::editor::panels::steps::camera_wifi::{WifiSetupTab, WifiTools};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot, WifiCamProtocol};
use lumap_sources::live_input::camera::{
    shared, use_store, ActionCamBackend, CameraBackend, CameraCredentials, CaptureSettings,
    CompositeCameraBackend, DiscoveredLanCamera, FakeCamera, PasswordStore,
};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const RIGHT: &str = "made-up-plum-7";
const WRONG: &str = "made-up-pear-8";
/// `ann:` and [`RIGHT`] as a camera hears them.
const HEARD: &str = "Authorization: Basic YW5uOm1hZGUtdXAtcGx1bS03";

#[derive(Default)]
struct Drawer(Mutex<BTreeMap<String, String>>);

impl Drawer {
    fn text(&self) -> String {
        format!("{:?}", self.0.lock().unwrap())
    }
}

impl PasswordStore for Drawer {
    fn save(&self, name: &str, secret: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(name.into(), secret.into());
        Ok(())
    }
    fn load(&self, name: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }
    fn forget(&self, name: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

/// A camera that refuses every password but the right one, for which it has no picture just now.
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
            let answer = if said.contains(HEARD) {
                "503 Service Unavailable"
            } else {
                "401 Unauthorized"
            };
            hears.lock().unwrap().push(said);
            let _ = sock
                .write_all(format!("HTTP/1.1 {answer}\r\nContent-Length: 0\r\n\r\n").as_bytes());
        }
    });
    (url, heard)
}

fn kind(url: &str) -> CameraKind {
    CameraKind::WifiCam {
        url: url.into(),
        protocol: WifiCamProtocol::HttpSnapshot,
        adapter: None,
        wakeup_url: None,
        username: Some("ann".into()),
    }
}

/// Rig, with a password store of its own and the camera Porch at `url` when there is one.
fn rig(url: Option<&str>) -> (Harness<'static, LumapApp>, Arc<Drawer>) {
    let desk = FakeCamera::solid("Rig Cam (password ui test)", 64, 36, [40, 40, 40, 255]);
    let cameras: Arc<dyn CameraBackend> = Arc::new(CompositeCameraBackend::new(
        Box::new(desk),
        ActionCamBackend::default(),
    ));
    let drawer = Arc::new(Drawer::default());
    use_store(cameras.scope(), Arc::<Drawer>::clone(&drawer));
    let mut editor = Editor::with_cameras(demo_project(), None, Arc::clone(&cameras));
    if let Some(url) = url {
        editor.camera_typed_here(&kind(url));
        editor.project.camera.views.push(CameraSlot {
            id: "porch".into(),
            name: "Porch".into(),
            kind: kind(url),
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
    }
    let mut h = harness(editor);
    // The harness gives every editor a stand-in camera of its own: these are the ones whose
    // addresses were said yes to and whose passwords the store above keeps.
    h.state_mut().editor.cameras = Arc::clone(&cameras);
    h.state_mut().camera = listed(CameraHub::new(cameras));
    workspace(&mut h, "Rig");
    h.run_steps(3);
    (h, drawer)
}

fn creds(password: &str) -> CameraCredentials {
    CameraCredentials {
        username: "ann".into(),
        password: password.into(),
    }
}

fn until(h: &mut Harness<'static, LumapApp>, what: &str, done: impl Fn(&LumapApp) -> bool) {
    let came = eventually(|| {
        h.run_steps(1);
        done(h.state())
    });
    assert!(came, "never: {what}: {}", h.state().editor.status);
}

#[test]
fn a_refused_password_is_asked_for_once_and_the_right_one_is_remembered_and_forgotten() {
    let _settings = settings_guard();
    let (url, heard) = camera();
    let (mut h, drawer) = rig(Some(&url));
    let key = kind(&url).stream_key();
    let editor = &mut h.state_mut().editor;
    editor.type_camera_password(&key, "Porch", creds(WRONG), false);
    for _ in 0..3 {
        let opened = shared(&*editor.cameras, &key, &CaptureSettings::default());
        assert!(opened.is_err());
    }
    assert_eq!(heard.lock().unwrap().len(), 1, "sent once");
    settle(&mut h);
    let said = "did not take the username and password";
    assert_eq!(h.query_all_by_label_contains(said).count(), 1);
    assert!(h.query_by_label("Password for Porch").is_some());

    let use_it = format!("{USE}: Porch");
    let drafts = &mut h.state_mut().panels.cameras_ui.passwords;
    let draft = drafts.get_mut("porch").unwrap();
    assert!(draft.password.is_empty() && !draft.remember, "off at first");
    draft.password = RIGHT.into();
    settle(&mut h);
    click(&mut h, &format!("{REMEMBER}: Porch"));
    click(&mut h, &use_it);
    until(&mut h, "remembered", |app| {
        app.editor.status.contains("is remembered on this computer")
    });
    assert!(drawer.text().contains(RIGHT));
    assert_eq!(h.query_all_by_label_contains(said).count(), 0);
    assert!(h.state().panels.cameras_ui.passwords.is_empty());
    let project = toml::to_string(&h.state().editor.project).unwrap();
    assert!(!project.contains("made-up"));

    click(&mut h, &format!("{FORGET}: Porch"));
    until(&mut h, "forgotten", |app| {
        app.editor.status == "lumap forgot the password of Porch."
    });
    assert!(!drawer.text().contains("made-up"));
}

#[test]
fn a_password_typed_for_one_camera_is_not_taken_along_to_one_just_found() {
    let _settings = settings_guard();
    let (mut h, _drawer) = rig(None);
    let wifi = &mut h.state_mut().panels.cameras_ui.wifi;
    wifi.tools = WifiTools {
        list_adapters: || Ok(Vec::new()),
        ..WifiTools::default()
    };
    wifi.open_requested = true;
    wifi.tab = WifiSetupTab::Network;
    wifi.net_url = "rtsp://192.0.2.7/live".into();
    wifi.net_password = RIGHT.into();
    wifi.net_remember = true;
    wifi.lan_cameras = Some(Ok(vec![DiscoveredLanCamera {
        name: "Hall".into(),
        host: "192.0.2.8".into(),
        xaddr: "http://192.0.2.8/onvif/device_service".into(),
        stream_url: Some("rtsp://192.0.2.8/live".into()),
        needs_auth: true,
    }]));
    settle(&mut h);
    assert!(h.state().panels.cameras_ui.wifi.net_remember);
    click(&mut h, "Use this");
    settle(&mut h);
    let wifi = &mut h.state_mut().panels.cameras_ui.wifi;
    assert_eq!(wifi.net_url, "rtsp://192.0.2.8/live");
    assert!(wifi.net_password.is_empty() && !wifi.net_remember);

    // Chosen first and typed after, it stays; taken out again, its tick goes with it.
    wifi.net_password = RIGHT.into();
    wifi.net_remember = true;
    click(&mut h, "Use this");
    settle(&mut h);
    let wifi = &mut h.state_mut().panels.cameras_ui.wifi;
    assert!(wifi.net_password == RIGHT && wifi.net_remember);
    wifi.net_password.clear();
    settle(&mut h);
    assert!(!h.state().panels.cameras_ui.wifi.net_remember);
}

#[test]
fn a_camera_added_with_the_tick_is_remembered_and_its_fields_never_show_the_password() {
    let _settings = settings_guard();
    let (url, _heard) = camera();
    let (mut h, drawer) = rig(None);
    let wifi = &mut h.state_mut().panels.cameras_ui.wifi;
    wifi.tools = WifiTools {
        list_adapters: || Ok(Vec::new()),
        ..WifiTools::default()
    };
    wifi.open_requested = true;
    wifi.tab = WifiSetupTab::Network;
    wifi.net_url.clone_from(&url);
    wifi.net_name = "Porch".into();
    wifi.net_username = "ann".into();
    wifi.net_password = RIGHT.into();
    assert!(!wifi.net_remember, "off at first");
    settle(&mut h);
    click(&mut h, REMEMBER);
    click(&mut h, "Add camera");
    until(&mut h, "remembered", |app| {
        app.editor.status == "The password of Porch is remembered on this computer."
    });
    assert!(drawer.text().contains(RIGHT));
    let wifi = &h.state().panels.cameras_ui.wifi;
    assert!(wifi.net_password.is_empty() && !wifi.net_remember);

    click(&mut h, "Edit or re-test Porch");
    settle(&mut h);
    let edit = h
        .state_mut()
        .panels
        .cameras_ui
        .editing_wifi
        .as_mut()
        .unwrap();
    assert!(edit.password.is_empty(), "what is kept is not put in a box");
    assert!(edit.remember);
    edit.url = "http://127.0.0.1:9/shot.jpg".into();
    settle(&mut h);
    assert!(h
        .query_by_label_contains("is for the address before")
        .is_some());
    click(&mut h, "Cancel");

    // Off the show, it is still there to be forgotten.
    let slot = h.state().editor.project.camera.views[0].clone();
    crate::editor::panels::steps::camera_slots::remove(&mut h.state_mut().editor, &slot);
    let status = h.state().editor.status.clone();
    assert!(status.contains("still remembers its password"), "{status}");
    settle(&mut h);
    click(&mut h, "Remembered for other cameras (1)");
    h.run_steps(20);
    let place = url.trim_end_matches("/shot.jpg");
    click(&mut h, &format!("{FORGET}: {place}"));
    until(&mut h, "forgotten", |app| {
        app.editor.camera_passwords_elsewhere().is_empty()
            && app.editor.status.contains("lumap forgot")
    });
    assert!(!drawer.text().contains("made-up"));
}
