//! Extra cameras through the real UI: each turns, mirrors and shows its lag and picture in
//! Setup like the main camera; Place by light really lights the main camera's blind spots;
//! and the action camera Wi-Fi joins only on a click, after saying what it cuts off.
//! No real camera and no real Wi-Fi: fake cameras, and literal `netsh` text.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::camera_light::USE_ITS_PICTURE;
use crate::editor::panels::steps::camera_wifi::{Found, WifiTools};
use crate::editor::scan::times::How;
use crate::editor::scan::{placement, ScanData};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::camview::CameraView;
use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot, WifiCamProtocol};
use lumap_sources::live_input::actioncam_wifi::{parse_all_netsh_networks, parse_netsh_interfaces};
use lumap_sources::live_input::camera::{
    CameraCredentials, DiscoveredLanCamera, FakeCamera, FakeRig, PortCheck, PortState,
    ProbeCandidate, ProbePreview, ProbeReport,
};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::{Gray, Rgba};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// An editor with one extra camera, `id`, on the fake camera `device` (each test its own: the
/// cameras that run are shared by name across the process).
fn with_extra(id: &str, device: &str, colour: [u8; 4]) -> Harness<'static, LumapApp> {
    let rig = Arc::new(FakeRig::new(vec![FakeCamera::solid(
        device, 64, 36, colour,
    )]));
    let mut editor = Editor::new(demo_project(), None);
    editor.project.camera.views.push(CameraSlot {
        id: id.into(),
        name: format!("{id} camera"),
        kind: CameraKind::Device {
            device: device.into(),
        },
        role: CameraRole::SecondView,
        view: CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    // An action camera's address, as if typed here: nothing is asked about it.
    let kind = editor.project.camera.views[0].kind.clone();
    editor.camera_typed_here(&kind);
    let mut h = harness(editor);
    h.state_mut().editor.cameras = Arc::clone(&rig) as Arc<_>;
    h.state_mut().camera = listed(CameraHub::new(rig as Arc<_>));
    workspace(&mut h, "Rig");
    h.run_steps(2);
    h
}

#[test]
fn every_extra_camera_turns_mirrors_and_shows_its_lag_and_picture_in_setup() {
    let _settings = settings_guard();
    let mut h = with_extra("sofa", "Sofa Cam (setup test)", [40, 40, 40, 255]);
    click(&mut h, "Rotate sofa right");
    click(&mut h, "Rotate sofa right");
    click(&mut h, "Rotate sofa left");
    assert_eq!(h.state().editor.project.camera.views[0].view.degrees(), 90);
    click(&mut h, "Mirror sofa");
    assert!(h.state().editor.project.camera.views[0].view.mirror);
    // Undo takes the mirror back, like any edit.
    assert!(h.state_mut().editor.undo());
    assert!(!h.state().editor.project.camera.views[0].view.mirror);

    // The main camera says the same, so there are two.
    assert!(h
        .query_all_by_label_contains("Lag not measured yet")
        .next()
        .is_some());
    h.state_mut().editor.scans.note_lag(
        "Sofa Cam (setup test)",
        Duration::from_millis(640),
        How::Scan,
    );
    settle(&mut h);
    // The row says it and so does the picture's caption.
    assert!(h
        .query_all_by_label("Runs 640 ms behind the projectors (measured by the last scan).")
        .next()
        .is_some());

    click(&mut h, "Look through sofa");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("sofa camera picture").is_some()
    }));
}

/// A scan of the demo's first projector that reached only the left half of it.
fn half_scan(editor: &mut Editor) -> (String, Correspondence) {
    let out = editor.project.outputs[0].id.clone();
    let (w, h) = (32u32, 24u32);
    let mut proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
    for y in 0..h {
        for x in 0..16 {
            proj[(y * w + x) as usize] = [x as f32, y as f32];
        }
    }
    let corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj,
        confidence: vec![220; (w * h) as usize],
        band: Vec::new(),
    };
    // The show names the scan's folder, as a saved scan does: the store forgets every scan
    // the show does not name, on the next frame.
    let folder = std::env::temp_dir().join("lumap-place-by-light-test");
    editor.project.outputs[0].scan = Some(folder.to_string_lossy().into_owned());
    let scan = ScanData::build(
        &out,
        folder,
        "Main Cam",
        corr,
        Gray::from_fn(w, h, |_, _| 200),
        Gray::from_fn(w, h, |_, _| 20),
        &Rgba::new(w, h),
        &lumap_vision::graycode::ScanStats::default(),
    );
    // A scan is kept only while the camera is set upright the way it was taken.
    editor.project.camera.view = scan.stats.view;
    let corr = scan.corr.clone();
    editor.scans.put(scan);
    (out, corr)
}

#[test]
fn place_by_light_projects_the_blind_spots_and_watches_the_new_camera() {
    let _settings = settings_guard();
    // The new camera sees nothing but the signal colour.
    let mut h = with_extra("side", "Side Cam (place test)", [215, 255, 63, 255]);
    let (out, corr) = half_scan(&mut h.state_mut().editor);
    let was_open = h.state().editor.open_outputs.contains(&out);

    // The new camera's picture arrives a few frames late and moves the row: click until the
    // patches are up (the button is a toggle, so only while they are not).
    for _ in 0..4 {
        click(&mut h, "Place by light");
        if h.state().editor.scan_pattern.is_some() {
            break;
        }
    }
    assert!(
        h.state().editor.scan_pattern.is_some(),
        "no patches: active {}, problem {:?}, scans {}; {}",
        h.state().panels.place_by_light.active,
        h.state().panels.place_by_light.problem,
        h.state().editor.scans.ready().len(),
        whereabouts(&h, &["Place by light", "Resize panel"])
    );
    let (shown_on, frame) = h.state().editor.scan_pattern.clone().unwrap();
    assert_eq!(shown_on, out);
    assert_eq!(*frame, placement::signal_frame(&corr));
    assert!(h.state().editor.open_outputs.contains(&out));
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label_contains("sees the lit patches over 100%")
            .is_some()
    }));

    click(&mut h, "Cancel placing");
    assert!(h.state().editor.scan_pattern.is_none());
    assert_eq!(h.state().editor.open_outputs.contains(&out), was_open);

    click(&mut h, "Place by light");
    assert!(h.state().editor.scan_pattern.is_some());
    click(&mut h, "Done placing");
    // The patches are off, and a quick check with every camera is under way to judge it.
    assert!(!h.state().panels.place_by_light.active);
    assert!(h.state().panels.place_by_light.check.is_some());
    assert!(h
        .state()
        .editor
        .scan_pattern
        .as_ref()
        .is_none_or(|(_, f)| **f != placement::signal_frame(&corr)));
}

const TWO_ADAPTERS: &str = "\
    Name                   : Wi-Fi
    State                  : connected
    SSID                   : StudioPhoneAP

    Name                   : Wi-Fi 2
    State                  : connected
    SSID                   : OfficeNet
";

const ONE_ADAPTER: &str = "\
    Name                   : Wi-Fi
    State                  : connected
    SSID                   : StudioPhoneAP
";

const NETWORKS: &str = "\
SSID 1 : HomeWifi
    Signal             : 90%

SSID 2 : ActionCam_7B12
    BSSID 1            : aa:bb:cc:dd:ee:01
         Signal        : 88%
";

static JOINS: AtomicUsize = AtomicUsize::new(0);

#[allow(clippy::unnecessary_wraps)] // the shape `WifiTools` takes
fn two_adapters() -> Found {
    Ok((
        parse_netsh_interfaces(TWO_ADAPTERS),
        parse_all_netsh_networks(NETWORKS),
    ))
}

#[allow(clippy::unnecessary_wraps)] // the shape `WifiTools` takes
fn one_adapter() -> Found {
    Ok((
        parse_netsh_interfaces(ONE_ADAPTER),
        parse_all_netsh_networks(NETWORKS),
    ))
}

#[allow(clippy::unnecessary_wraps)] // the shape `WifiTools` takes
fn fake_join(adapter: &str, ssid: &str, _password: Option<&str>) -> Result<String, String> {
    JOINS.fetch_add(1, Ordering::SeqCst);
    Ok(format!("Joined {ssid} on {adapter}."))
}

#[allow(clippy::unnecessary_wraps)]
fn no_adapters() -> Result<Vec<lumap_sources::live_input::actioncam_wifi::WifiAdapter>, String> {
    Ok(Vec::new())
}

fn fake_actioncam_probe(
    target: &str,
    _bind: Option<Ipv4Addr>,
    _creds: Option<&CameraCredentials>,
    on_step: &mut dyn FnMut(&str),
) -> ProbeReport {
    on_step(&format!("Checking gateway {target}..."));
    ProbeReport {
        host: target.to_string(),
        working_candidate: Some(ProbeCandidate {
            url: format!("rtsp://{target}:8080/?action=stream"),
            protocol: WifiCamProtocol::Generalplus,
            wakeup_url: None,
            size: Some((640, 360)),
            preview: Some(ProbePreview {
                rgba: vec![120; 4 * 4 * 4],
                jpeg: None,
                size: (4, 4),
            }),
            summary: "Generalplus GPSOCKET + RTSP ready".into(),
        }),
        needs_auth: false,
        auth_urls: Vec::new(),
        open_ports: vec![8080, 8081],
        port_checks: vec![PortCheck {
            port: 8080,
            state: PortState::Open,
            note: "HTTP / RTSP (ActionCam)".into(),
        }],
        tried_endpoints: vec!["8080/RTSP: 200 OK".into()],
        diagnostic_text: format!("Target: {target}"),
        advice: format!("Found Generalplus camera at {target}."),
    }
}

#[allow(clippy::unnecessary_wraps)]
fn no_lan_cams(_bind: Option<Ipv4Addr>) -> Result<Vec<DiscoveredLanCamera>, String> {
    Ok(Vec::new())
}

/// Opens the Wi-Fi section with `find` as the computer's Wi-Fi, and looks.
fn look(h: &mut Harness<'static, LumapApp>, find: fn() -> Found) {
    h.state_mut().panels.cameras_ui.wifi.tools = WifiTools {
        find,
        list_adapters: no_adapters,
        join: fake_join,
        probe: fake_actioncam_probe,
        discover_lan: no_lan_cams,
        ..WifiTools::default()
    };
    click(h, "Wi-Fi cameras (Rig)");
    click(h, "Scan nearby Wi-Fi");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.found.is_some()
    }));
    settle(h);
}

#[test]
fn an_action_camera_is_joined_only_on_a_click_after_saying_what_it_cuts_off() {
    let _settings = settings_guard();
    let mut h = with_extra("desk", "Desk Cam (wifi test)", [40, 40, 40, 255]);
    look(&mut h, two_adapters);
    let joins = JOINS.load(Ordering::SeqCst);
    assert!(h.query_by_label("ActionCam_7B12 (88% signal)").is_some());
    assert!(h.query_by_label_contains("HomeWifi").is_none());

    // The second adapter carries the internet: the first click opens the drawer and warns first.
    click(&mut h, "Join ActionCam_7B12");
    assert_eq!(JOINS.load(Ordering::SeqCst), joins, "nothing joined yet");
    assert!(h
        .query_by_label_contains("disconnects it from \"OfficeNet\"")
        .is_some());
    click(&mut h, "Cancel");
    assert!(h.state().panels.cameras_ui.wifi.confirm.is_none());
    assert_eq!(JOINS.load(Ordering::SeqCst), joins);

    // Not while a projector window is open.
    let out = h.state().editor.project.outputs[0].id.clone();
    h.state_mut().editor.open_outputs.push(out);
    settle(&mut h);
    click(&mut h, "Join ActionCam_7B12");
    assert!(h.state().panels.cameras_ui.wifi.confirm.is_none());
    h.state_mut().editor.open_outputs.clear();
    settle(&mut h);

    click(&mut h, "Join ActionCam_7B12");
    click(&mut h, "Connect");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.joined.is_some()
            && h.state().panels.cameras_ui.wifi.probe_report.is_some()
    }));
    assert_eq!(JOINS.load(Ordering::SeqCst), joins + 1);
    settle(&mut h);
    click(&mut h, "Add Wi-Fi camera");
    let added = h
        .state()
        .editor
        .project
        .camera
        .views
        .last()
        .unwrap()
        .clone();
    assert_eq!(added.name, "ActionCam_7B12");
    // Under the adapter it was joined on, which is all that tells two of them apart.
    let used = match &added.kind {
        CameraKind::ActionCam { adapter, .. } | CameraKind::WifiCam { adapter, .. } => {
            adapter.clone()
        }
        CameraKind::Device { .. } => None,
    };
    assert_eq!(used.as_deref(), Some("Wi-Fi 2"));
}

#[test]
fn with_one_wifi_adapter_no_join_is_offered_and_a_second_adapter_is_recommended() {
    let _settings = settings_guard();
    let mut h = with_extra("door", "Door Cam (wifi test)", [40, 40, 40, 255]);
    look(&mut h, one_adapter);
    assert!(h.query_by_label("ActionCam_7B12 (88% signal)").is_some());
    assert!(h.query_by_label("Join ActionCam_7B12").is_none());
    assert!(h.query_by_label_contains("only Wi-Fi adapter").is_some());
    assert!(h
        .query_by_label("Recommended: a second (USB) Wi-Fi adapter for the Wi-Fi camera.")
        .is_some());
}

#[test]
fn an_action_camera_s_card_says_what_its_picture_costs_and_when_it_needs_restarting() {
    use lumap_sources::live_input::camera::actioncam::{
        ACTIONCAM_AWAY_MSG, ACTIONCAM_COST, ACTIONCAM_KEEP, ACTIONCAM_SPENT_ADVICE,
    };
    let _settings = settings_guard();
    let kind = CameraKind::ActionCam {
        // An address of this machine nothing answers at: the camera is a fake.
        address: "127.0.0.9".into(),
        adapter: None,
        exposure: None,
    };
    let key = kind.stream_key();
    let mut h = with_extra("sofa", &key, [40, 40, 40, 255]);
    let rig = Arc::new(FakeCamera::solid(&key, 64, 36, [40, 40, 40, 255]));
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
    h.state_mut()
        .editor
        .edit(move |p| p.camera.views[0].kind = kind);
    settle(&mut h);
    // Before anybody looks: what looking costs, while it can still be decided.
    assert!(h.query_by_label(ACTIONCAM_COST).is_some());

    // The press asks before it uses the picture, and takes no for an answer.
    click(&mut h, "Look through sofa");
    h.run_steps(5);
    assert!(h.query_by_label(USE_ITS_PICTURE).is_some());
    click(&mut h, "Keep the picture of sofa camera");
    h.run_steps(5);
    assert!(h.query_by_label(USE_ITS_PICTURE).is_none());
    assert_eq!(rig.opens(), 0, "nothing was asked of the camera");
    click(&mut h, "Look through sofa");
    click(&mut h, "Use the picture of sofa camera now");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("sofa camera picture").is_some()
    }));
    h.run_steps(2);
    assert!(h.query_by_label(ACTIONCAM_KEEP).is_some());
    assert!(h.query_by_label(ACTIONCAM_COST).is_none());

    // Put away and looked through again: it was asked once, and is not asked again.
    click(&mut h, "Stop looking through sofa");
    h.run_steps(2);
    assert!(h.query_by_label("sofa camera picture").is_none());
    click(&mut h, "Look through sofa");
    assert!(h.query_by_label(USE_ITS_PICTURE).is_none());
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("sofa camera picture").is_some()
    }));

    // It ends: the pill is its own, and nothing promises it will come back by itself.
    let told = format!("The camera ended its live picture. {ACTIONCAM_SPENT_ADVICE}");
    rig.fail_for_good(&told);
    let status = h.state().camera.status_for(&key);
    assert!(
        matches!(&status, crate::editor::camera::CameraStatus::NeedsRestart(why) if *why == told),
        "{status:?}"
    );
    // What is left on screen is not taken for the room as it is now.
    h.run_steps(2);
    assert!(h.query_by_label("sofa camera picture").is_none());
    assert!(h
        .query_by_label_contains("sofa camera picture, not live. Last picture")
        .is_some());

    // A camera out of reach is said to be that.
    assert!(lumap_sources::live_input::camera::actioncam::out_of_reach(
        &format!("cannot play video {key}: {ACTIONCAM_AWAY_MSG}. Nothing answered")
    ));
}

#[test]
fn an_action_camera_s_exposure_is_chosen_on_its_card_and_kept_in_the_show() {
    use crate::editor::panels::steps::camera_slots::exposure_words;
    let words: Vec<String> = [6, 4, 1, 0, -2, -3, -5].map(exposure_words).to_vec();
    assert_eq!(words, ["+2", "+1 1/3", "+1/3", "0", "-2/3", "-1", "-1 2/3"]);

    let _settings = settings_guard();
    let kind = CameraKind::ActionCam {
        address: "127.0.0.8".into(),
        adapter: None,
        exposure: None,
    };
    let key = kind.stream_key();
    let mut h = with_extra("den", &key, [40, 40, 40, 255]);
    h.state_mut()
        .editor
        .edit(move |p| p.camera.views[0].kind = kind);
    settle(&mut h);
    let said = "Asked of the camera when its picture starts.";
    assert!(h.query_by_label(said).is_none());
    click(&mut h, "Exposure of den");
    click(&mut h, "-1 1/3 stops");
    settle(&mut h);
    let CameraKind::ActionCam { exposure, .. } = h.state().editor.project.camera.views[0].kind
    else {
        panic!("still an action camera")
    };
    assert_eq!(exposure, Some(-4));
    // Nothing is claimed for a camera that has not been asked.
    assert!(h.query_by_label(said).is_some());

    // Taken off the list, it says how to have it back, and that works.
    click(&mut h, "Remove den");
    assert!(h.state().editor.project.camera.views.is_empty());
    assert!(h.state().editor.status.contains("Undo brings it back"));
    assert!(h.state_mut().editor.undo());
    assert_eq!(h.state().editor.project.camera.views.len(), 1);
    // It is an edit like any other.
    h.state_mut().editor.undo();
    settle(&mut h);
    assert!(h.query_by_label(said).is_none());
}

#[test]
fn opening_the_checks_does_not_spend_an_action_camera_s_one_picture() {
    use crate::editor::panels::steps::camera::CHECK_AND_FINE_TUNE;
    let _settings = settings_guard();
    let kind = CameraKind::ActionCam {
        address: "127.0.0.7".into(),
        adapter: None,
        exposure: None,
    };
    let key = kind.stream_key();
    let grey = [40, 40, 40, 255];
    let mut h = with_extra("loft", "Loft webcam (checks test)", grey);
    let rig = Arc::new(FakeRig::new(vec![
        FakeCamera::solid("Loft webcam (checks test)", 64, 36, grey),
        FakeCamera::solid(&key, 64, 36, grey),
    ]));
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
    h.state_mut().editor.camera_typed_here(&kind);
    h.state_mut().editor.edit(move |p| {
        p.camera.views.push(CameraSlot {
            id: "den".into(),
            name: "Den camera".into(),
            kind,
            role: CameraRole::SecondView,
            view: CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
    });
    click(&mut h, CHECK_AND_FINE_TUNE);
    // The webcam wakes by itself; the action camera is only shown as not asked.
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("loft camera: ready").is_some()
    }));
    assert!(h.query_by_label("Den camera: not asked yet").is_some());
    assert_eq!(rig.camera(1).opens(), 0);

    click(&mut h, "Start Den camera");
    assert_eq!(rig.camera(1).opens(), 0, "it asks first");
    click(&mut h, "Use the picture of Den camera now");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Den camera: ready").is_some()
    }));
    assert_eq!(rig.camera(1).opens(), 1);
}

#[test]
fn an_action_camera_lumap_is_opening_says_so_and_is_not_asked_again() {
    use lumap_sources::live_input::camera::actioncam::{
        ActionCamBackend, ACTIONCAM_COST, ACTIONCAM_OPENING,
    };
    use lumap_sources::live_input::camera::actioncam_fake::FakeControl;
    use lumap_sources::live_input::camera::{CameraBackend, CaptureSettings};
    let _settings = settings_guard();
    // A camera still thinking over lumap's first request: its picture port takes the
    // connection and says nothing, which holds lumap's start open.
    let pictures = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    pictures.set_nonblocking(true).unwrap();
    let control = FakeControl::start(Vec::new()).unwrap();
    let port = pictures.local_addr().unwrap().port();
    let kind = CameraKind::ActionCam {
        address: format!("127.0.0.1:{port}?gpsocket={}", control.port),
        adapter: None,
        exposure: None,
    };
    let key = kind.stream_key();
    let grey = [40, 40, 40, 255];
    let mut h = with_extra("attic", &key, grey);
    let rig = Arc::new(FakeCamera::solid(&key, 64, 36, grey));
    h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
    h.state_mut()
        .editor
        .edit(move |p| p.camera.views[0].kind = kind);
    settle(&mut h);
    assert!(h.query_by_label(ACTIONCAM_COST).is_some());

    // Something else in lumap opens the very camera this card is, on its own thread.
    let asked = key.clone();
    let opener = std::thread::spawn(move || {
        ActionCamBackend::default()
            .open(&asked, &CaptureSettings::default())
            .map(|_| ())
            .map_err(|e| e.to_string())
    });
    let mut held = None;
    assert!(
        eventually_long(|| {
            held = held.take().or_else(|| pictures.accept().ok());
            held.is_some()
        }),
        "the opener never reached the picture port"
    );
    h.run_steps(2);
    // The card says it is opening, not what asking would cost.
    assert!(h.query_by_label(ACTIONCAM_OPENING).is_some());
    assert!(h.query_by_label(ACTIONCAM_COST).is_none());
    // A press neither offers to ask it nor asks it.
    click(&mut h, "Look through attic");
    h.run_steps(5);
    assert!(h.query_by_label(USE_ITS_PICTURE).is_none());
    assert_eq!(rig.opens(), 0, "nothing asked the camera a second time");

    // The camera goes away: the opening ends, and the card stops saying it.
    drop(held);
    drop(pictures);
    assert!(opener.join().unwrap().is_err());
    h.run_steps(2);
    assert!(h.query_by_label(ACTIONCAM_OPENING).is_none());
    assert_eq!(rig.opens(), 0);
}

/// [`eventually`], for something that waits on a real connection.
fn eventually_long(mut what: impl FnMut() -> bool) -> bool {
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < until {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}
