//! Guided Wi-Fi camera UI tests: rename, 2-tab switching, already-connected fast path,
//! likely-camera grouping + filterable Other Wi-Fi, WPA2 12345678 join & auth retry,
//! probe preview -> Add Wi-Fi camera (including Main), proprietary-port failure card,
//! ONVIF LAN discovery, session-only passwords, and + Add camera / Edit & Re-test.

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::camera_wifi::{Found, WifiSetupTab, WifiTools};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, CameraKind, CameraRole, WifiCamProtocol};
use lumap_sources::live_input::actioncam_wifi::{
    parse_all_netsh_networks, parse_netsh_interfaces, WifiAdapter,
};
use lumap_sources::live_input::camera::{
    CameraCredentials, DiscoveredLanCamera, FakeCamera, PortCheck, PortState, ProbeCandidate,
    ProbePreview, ProbeReport,
};
use std::net::Ipv4Addr;
use std::sync::Mutex;

static LAST_JOIN_PASS: Mutex<Option<String>> = Mutex::new(None);

const HOTSPOT_NETS: &str = "\
SSID 1 : ZC_M11_10651999fd36
    Authentication         : WPA2-Personal
    Encryption             : CCMP
    BSSID 1                : 10:65:19:99:fd:36
         Signal            : 94%

SSID 2 : CafeGuestWiFi
    Authentication         : WPA2-Personal
    Encryption             : CCMP
    BSSID 1                : aa:bb:cc:dd:ee:01
         Signal            : 70%

SSID 3 : NeighborRouter
    Authentication         : WPA2-Personal
    Encryption             : CCMP
    BSSID 1                : aa:bb:cc:dd:ee:02
         Signal            : 45%
";

const TWO_ADAPTERS_CONNECTED_OFFICE: &str = "\
    Name                   : Wi-Fi
    State                  : connected
    SSID                   : StudioPhoneAP

    Name                   : Wi-Fi 2
    State                  : connected
    SSID                   : OfficeNet
";

// Match the Wi-Fi adapter enumeration callback signature.
#[allow(clippy::unnecessary_wraps)]
fn adapters_already_on_zc() -> Result<Vec<WifiAdapter>, String> {
    Ok(vec![WifiAdapter {
        name: "Wi-Fi 2".into(),
        description: "USB Wi-Fi".into(),
        state: "connected".into(),
        ssid: Some("ZC_M11_10651999fd36".into()),
        ipv4: Some(Ipv4Addr::new(192, 168, 169, 2)),
        gateway: Some(Ipv4Addr::new(192, 168, 169, 1)),
    }])
}

#[allow(clippy::unnecessary_wraps)]
fn no_adapters() -> Result<Vec<WifiAdapter>, String> {
    Ok(Vec::new())
}

#[allow(clippy::unnecessary_wraps)]
fn find_zc_hotspot() -> Found {
    Ok((
        parse_netsh_interfaces(TWO_ADAPTERS_CONNECTED_OFFICE),
        parse_all_netsh_networks(HOTSPOT_NETS),
    ))
}

fn join_requiring_12345678(
    adapter: &str,
    ssid: &str,
    password: Option<&str>,
) -> Result<String, String> {
    *LAST_JOIN_PASS.lock().unwrap() = password.map(str::to_string);
    if password == Some("12345678") {
        Ok(format!("Connected {adapter:?} to {ssid:?}"))
    } else {
        Err("authentication failed".into())
    }
}

fn probe_viidure_success(
    target: &str,
    _bind: Option<Ipv4Addr>,
    _creds: Option<&CameraCredentials>,
    on_step: &mut dyn FnMut(&str),
) -> ProbeReport {
    on_step(&format!("Checking gateway {target}..."));
    on_step(&format!("Testing RTSP / HTTP streams on {target}..."));
    ProbeReport {
        host: target.to_string(),
        working_candidate: Some(ProbeCandidate {
            url: format!("rtsp://{target}:5000/live"),
            protocol: WifiCamProtocol::ViidureRtsp,
            wakeup_url: Some(format!("http://{target}/app/getmediainfo")),
            size: Some((1280, 720)),
            preview: Some(ProbePreview {
                rgba: vec![200; 8 * 6 * 4],
                jpeg: None,
                size: (8, 6),
            }),
            summary: "Viidure RTSP 1280x720".into(),
        }),
        needs_auth: false,
        auth_urls: Vec::new(),
        open_ports: vec![80, 5000],
        port_checks: vec![
            PortCheck {
                port: 80,
                state: PortState::Open,
                note: "HTTP / CGI".into(),
            },
            PortCheck {
                port: 5000,
                state: PortState::Open,
                note: "RTSP (Viidure / bodycam)".into(),
            },
        ],
        tried_endpoints: vec!["5000/RTSP /live: 200 OK".into()],
        diagnostic_text: format!("Target: {target}\nWorking stream: rtsp://{target}:5000/live"),
        advice: format!("Found Viidure RTSP camera at rtsp://{target}:5000/live (1280x720)."),
    }
}

fn probe_proprietary_8899(
    target: &str,
    _bind: Option<Ipv4Addr>,
    _creds: Option<&CameraCredentials>,
    on_step: &mut dyn FnMut(&str),
) -> ProbeReport {
    on_step(&format!("Scanning ports on {target}..."));
    ProbeReport {
        host: target.to_string(),
        working_candidate: None,
        needs_auth: false,
        auth_urls: Vec::new(),
        open_ports: vec![8899],
        port_checks: vec![PortCheck {
            port: 8899,
            state: PortState::Open,
            note: "likely proprietary UDP/P2P app protocol".into(),
        }],
        tried_endpoints: vec!["8899/TCP: open (likely proprietary UDP/P2P app protocol)".into()],
        diagnostic_text: format!(
            "Target: {target}\nOpen ports: 8899/TCP: open (likely proprietary UDP/P2P app protocol)"
        ),
        advice: format!(
            "Camera at {target} has port 8899 open (likely proprietary UDP/P2P app protocol such as V720/Hopeway)."
        ),
    }
}

#[allow(clippy::unnecessary_wraps)]
fn discover_one_onvif(_bind: Option<Ipv4Addr>) -> Result<Vec<DiscoveredLanCamera>, String> {
    Ok(vec![DiscoveredLanCamera {
        name: "Hallway PTZ".into(),
        host: "192.168.1.77".into(),
        xaddr: "http://192.168.1.77/onvif/device_service".into(),
        stream_url: Some("rtsp://192.168.1.77:554/stream1".into()),
        needs_auth: false,
    }])
}

fn rig_with_fake_cam() -> Harness<'static, LumapApp> {
    let cam = FakeCamera::solid("Rig Cam (wifi ui test)", 64, 36, [40, 40, 40, 255]);
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().camera = listed(CameraHub::new(std::sync::Arc::new(cam)));
    workspace(&mut h, "Rig");
    h.run_steps(2);
    h
}

#[test]
fn wifi_cameras_tabs_likely_grouping_filter_and_wpa2_12345678_flow() {
    let _settings = settings_guard();
    let mut h = rig_with_fake_cam();
    h.state_mut().panels.cameras_ui.wifi.tools = WifiTools {
        find: find_zc_hotspot,
        list_adapters: no_adapters,
        join: join_requiring_12345678,
        probe: probe_viidure_success,
        discover_lan: discover_one_onvif,
    };

    assert!(h.query_by_label_contains("Action camera Wi-Fi").is_none());
    click(&mut h, "Wi-Fi cameras (Rig)");
    assert!(h.query_by_label("Camera hotspot (Wi-Fi)").is_some());
    assert!(h.query_by_label("Network camera / URL").is_some());

    // Tab switching works cleanly.
    click(&mut h, "Network camera / URL");
    assert_eq!(h.state().panels.cameras_ui.wifi.tab, WifiSetupTab::Network);
    assert!(h.query_by_label("Find cameras on this network").is_some());
    click(&mut h, "Camera hotspot (Wi-Fi)");
    assert_eq!(h.state().panels.cameras_ui.wifi.tab, WifiSetupTab::Hotspot);

    // Scan shows ZC_M11_* in Likely cameras with badge, and non-camera SSIDs in collapsible Other.
    click(&mut h, "Scan nearby Wi-Fi");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.found.is_some()
    }));
    settle(&mut h);
    assert!(h
        .query_by_label("ZC_M11_10651999fd36 (94% signal)")
        .is_some());
    assert!(h.query_by_label("Body / Action cam").is_some());
    assert!(h.query_by_label("Other nearby Wi-Fi (2)").is_some());
    assert!(h.query_by_label_contains("CafeGuestWiFi").is_none());

    // Expanding Other nearby Wi-Fi and filtering narrows down to matching SSID.
    click(&mut h, "Other nearby Wi-Fi (2)");
    assert!(h.query_by_label("CafeGuestWiFi (70% signal)").is_some());
    assert!(h.query_by_label("NeighborRouter (45% signal)").is_some());
    let filter_box = h.get_by_role_and_label(Role::TextInput, "Filter Wi-Fi");
    filter_box.focus();
    filter_box.type_text("cafe");
    settle(&mut h);
    assert!(h.query_by_label("CafeGuestWiFi (70% signal)").is_some());
    assert!(h.query_by_label("NeighborRouter (45% signal)").is_none());

    // Joining without a password fails -> keeps drawer open with friendly password prompt.
    click(&mut h, "Join ZC_M11_10651999fd36");
    click(&mut h, "Connect");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.join_drawer_note.is_some()
    }));
    settle(&mut h);
    assert!(h
        .query_by_label_contains("Needs the Wi-Fi password printed on the camera")
        .is_some());

    // 1-click "Use 12345678" fills masked password and Connect succeeds + auto-probes.
    click(&mut h, "Use 12345678");
    assert_eq!(h.state().panels.cameras_ui.wifi.join_password, "12345678");
    click(&mut h, "Connect");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.probe_report.is_some()
    }));
    settle(&mut h);
    assert_eq!(LAST_JOIN_PASS.lock().unwrap().as_deref(), Some("12345678"));
    assert!(h.query_by_label("Detected camera preview").is_some());
    assert!(h.query_by_label("Viidure RTSP 1280x720").is_some());

    // Add Wi-Fi camera with Role = Main makes it the show's main camera.
    h.state_mut().panels.cameras_ui.wifi.probe_role = CameraRole::Main;
    settle(&mut h);
    click(&mut h, "Add Wi-Fi camera");
    settle(&mut h);
    let views = &h.state().editor.project.camera.views;
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].name, "ZC_M11_10651999fd36");
    assert_eq!(views[0].role, CameraRole::Main);
    assert!(matches!(
        &views[0].kind,
        CameraKind::WifiCam {
            protocol: WifiCamProtocol::ViidureRtsp,
            adapter: Some(ad),
            ..
        } if ad == "Wi-Fi 2"
    ));
}

#[test]
fn fast_path_connected_hotspot_and_proprietary_8899_failure_card() {
    let _settings = settings_guard();
    let mut h = rig_with_fake_cam();
    h.state_mut().panels.cameras_ui.wifi.tools = WifiTools {
        find: find_zc_hotspot,
        list_adapters: adapters_already_on_zc,
        join: join_requiring_12345678,
        probe: probe_proprietary_8899,
        discover_lan: discover_one_onvif,
    };

    click(&mut h, "Wi-Fi cameras (Rig)");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.adapters_snapshot.is_some()
    }));
    settle(&mut h);
    assert!(h
        .query_by_label("Connected to ZC_M11_10651999fd36 on Wi-Fi 2 (gateway 192.168.169.1)")
        .is_some());

    click(&mut h, "Detect & connect stream");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.probe_report.is_some()
    }));
    settle(&mut h);

    assert!(h
        .query_by_label("Camera didn't expose a standard stream")
        .is_some());
    assert!(h
        .query_by_label("Port 8899: likely proprietary UDP/P2P app protocol")
        .is_some());
    assert!(h.query_by_label("Copy probe report").is_some());
    assert!(h
        .query_by_label_contains("USB PC-Cam/Webcam mode")
        .is_some());

    click(&mut h, "Enter custom RTSP/HTTP URL manually");
    settle(&mut h);
    assert_eq!(h.state().panels.cameras_ui.wifi.tab, WifiSetupTab::Network);
    assert_eq!(
        h.state().panels.cameras_ui.wifi.net_url,
        "rtsp://192.168.169.1/"
    );
}

#[test]
fn network_tab_onvif_discovery_session_password_and_add_camera_rename() {
    let _settings = settings_guard();
    let mut h = rig_with_fake_cam();
    h.state_mut().panels.cameras_ui.wifi.tools = WifiTools {
        find: find_zc_hotspot,
        list_adapters: no_adapters,
        join: join_requiring_12345678,
        probe: probe_viidure_success,
        discover_lan: discover_one_onvif,
    };

    // + Add camera uses "Wi-Fi camera" (not "Action camera (Wi-Fi)").
    click(&mut h, "+ Add camera");
    click(&mut h, "Device");
    assert!(h.query_by_label("Action camera (Wi-Fi)").is_none());
    click(&mut h, "Wi-Fi camera");
    settle(&mut h);
    assert!(h.query_by_label("Stream URL").is_some());
    assert!(h.query_by_label("Protocol").is_some());
    click(&mut h, "Cancel camera");

    // Tab 2: ONVIF discovery -> Use this -> enter session password -> Add camera.
    click(&mut h, "Wi-Fi cameras (Rig)");
    click(&mut h, "Network camera / URL");
    click(&mut h, "Find cameras on this network");
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.cameras_ui.wifi.lan_cameras.is_some()
    }));
    settle(&mut h);
    assert!(h.query_by_label("Hallway PTZ").is_some());
    click(&mut h, "Use this");
    settle(&mut h);
    assert_eq!(
        h.state().panels.cameras_ui.wifi.net_url,
        "rtsp://192.168.1.77:554/stream1"
    );

    h.state_mut().panels.cameras_ui.wifi.net_username = "camuser".into();
    h.state_mut().panels.cameras_ui.wifi.net_password = "super-secret-password".into();
    click(&mut h, "Add camera");
    settle(&mut h);

    // Password is cleared from UI form and NEVER persisted in serialized TOML.
    assert!(h.state().panels.cameras_ui.wifi.net_password.is_empty());
    let toml_text = toml::to_string(&h.state().editor.project).unwrap();
    assert!(!toml_text.contains("super-secret-password"));
    assert!(toml_text.contains("rtsp://192.168.1.77:554/stream1"));

    // No battery-pull text anywhere for WifiCam.
    assert!(h.query_by_label_contains("battery").is_none());
}
