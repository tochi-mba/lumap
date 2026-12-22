//! A show someone sent names cameras at addresses: nothing at any of them hears from lumap
//! before a yes. Every "nobody was called" is asked of a real socket on this computer.

use super::super::{
    open_source_with, shared, ActionCamBackend, CameraBackend, CameraInfo, CaptureSettings,
    CompositeCameraBackend, FakeCamera,
};
use super::*;
use crate::{FrameSource, SourceError, Standby};
use lumap_core::project::CameraKind;
use std::net::TcpListener;
use std::time::{Duration, Instant};

/// Long enough for a call to this computer that was made to be seen.
const HEARD_BY: Duration = Duration::from_millis(400);

/// Everything lumap opens cameras with, in a scope of its own that nothing is allowed for.
fn told_nothing() -> CompositeCameraBackend {
    let desk = FakeCamera::solid("Desk Cam (allowed test)", 8, 8, [1, 2, 3, 255]);
    let all = CompositeCameraBackend::new(Box::new(desk), ActionCamBackend::default());
    allow_only(all.scope(), &BTreeSet::new());
    all
}

/// Somebody's device in the home, who notices being called.
fn device() -> (TcpListener, u16) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

fn wifi(url: String, wakeup_url: Option<String>) -> String {
    CameraKind::WifiCam {
        url,
        protocol: WifiCamProtocol::HttpMjpeg,
        adapter: None,
        wakeup_url,
        username: None,
    }
    .stream_key()
}

fn set(addresses: &[String]) -> BTreeSet<String> {
    addresses.iter().cloned().collect()
}

fn waits(scope: u64, device: &str) -> bool {
    refusal(scope, device).as_deref() == Some(WAITING_FOR_YOU)
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn nothing_at_an_address_hears_from_lumap_before_a_yes() {
    let all = told_nothing();
    let (stream, at) = device();
    let (wakes, wakes_at) = device();
    let (controls, controls_at) = device();
    for camera in [
        format!("http://127.0.0.1:{at}/video"),
        format!("http://127.0.0.1:{at}/shot.jpg"),
        format!("rtsp://127.0.0.1:{at}/live"),
        wifi(
            format!("http://127.0.0.1:{at}/video"),
            Some(format!("http://127.0.0.1:{wakes_at}/reboot?now=1")),
        ),
        format!("actioncam://127.0.0.1:{at}?gpsocket={controls_at}"),
    ] {
        let Err(why) = shared(&all, &camera, &CaptureSettings::default()) else {
            panic!("{camera} was opened");
        };
        assert!(why.to_string().contains(WAITING_FOR_YOU), "{why}");
    }
    std::thread::sleep(HEARD_BY);
    for listener in [&stream, &wakes, &controls] {
        assert!(listener.accept().is_err(), "it was called");
    }
}

#[test]
fn the_computer_s_real_cameras_call_nobody_until_somebody_says_who() {
    // Whoever opens one without having told the gate anything: nothing in this test program does.
    let (listener, at) = device();
    let camera = format!("http://127.0.0.1:{at}/video");
    let real = super::super::backend();
    assert_eq!(real.scope(), 0);
    assert!(shared(real.as_ref(), &camera, &CaptureSettings::default()).is_err());
    std::thread::sleep(HEARD_BY);
    assert!(listener.accept().is_err(), "it was called");
    // A webcam has no address, so nothing is asked about it.
    assert_eq!(refusal(0, "Desk Cam (allowed test)"), None);
    assert_eq!(refusal(0, ""), None);
}

#[test]
fn camera_content_says_that_it_waits_and_opens_by_itself_after_the_yes() {
    let all: Arc<dyn CameraBackend> = Arc::new(told_nothing());
    let (listener, at) = device();
    let camera = format!("http://127.0.0.1:{at}/video");
    let mut content = open_source_with(Arc::clone(&all), &camera);
    until("it says that it waits", || {
        content.frame(0.0);
        content.standby() == Some(Standby::WaitingForYou)
    });
    std::thread::sleep(HEARD_BY);
    let shown = content.frame(1.0).expect("the wall has something to show");
    let dark = |f: &crate::Frame| f.rgba.chunks_exact(4).all(|p| p == [0, 0, 0, 255]);
    assert_eq!(shown, super::super::waiting_card::card());
    assert!(!dark(&shown), "nobody at the wall can tell why it is dark");
    // Told no, nothing asks for it any more.
    refused(
        all.scope(),
        &set(&[addresses_of(&camera).unwrap().join(" ")]),
    );
    assert!(content.frame(1.0).is_some_and(|f| dark(&f)));
    assert!(listener.accept().is_err(), "it was called");

    allow_only(all.scope(), &set(&addresses_of(&camera).unwrap()));
    until("the camera is called", || {
        content.frame(2.0);
        listener.accept().is_ok()
    });
}

#[test]
fn a_yes_is_to_one_address_and_to_what_wakes_it() {
    let scope = told_nothing().scope();
    let camera = "http://192.0.2.7:81/video?x=1";
    allow_only(scope, &set(&addresses_of(camera).unwrap()));
    // The same place however it is written, and whoever signs in to it.
    for same in [
        camera,
        "HTTP://192.0.2.7:81/video?x=1",
        "http://someone:secret@192.0.2.7:81/video?x=1",
    ] {
        assert_eq!(refusal(scope, same), None, "{same}");
    }
    for other in [
        "http://192.0.2.7:82/video?x=1",
        "http://192.0.2.7/video?x=1",
        "http://192.0.2.7:81/video?x=2",
        "http://192.0.2.7:81/video",
        "http://192.0.2.7:81/video/reboot?x=1",
        "http://192.0.2.8:81/video?x=1",
        "https://192.0.2.7:81/video?x=1",
        "rtsp://192.0.2.7:81/video?x=1",
        "actioncam://192.0.2.7:81",
    ] {
        assert!(waits(scope, other), "{other}");
    }
    // The stream was allowed, what is called first to wake it was not.
    let woken = wifi(camera.into(), Some("http://192.0.2.7/reboot".into()));
    assert!(waits(scope, &woken));
    allow_only(scope, &set(&addresses_of(&woken).unwrap()));
    assert_eq!(refusal(scope, &woken), None);
}

#[test]
fn a_yes_taken_back_ends_the_picture_and_no_other_camera_s() {
    let (allowed, desk) = ("http://192.0.2.7/video", "Desk Cam (taken back test)");
    let rig = super::super::FakeRig::new(vec![
        FakeCamera::solid(allowed, 8, 8, [200, 0, 0, 255]),
        FakeCamera::solid(desk, 8, 8, [0, 200, 0, 255]),
    ]);
    let rig: Arc<dyn CameraBackend> = Arc::new(rig);
    allow_only(rig.scope(), &set(&addresses_of(allowed).unwrap()));
    let mut content = open_source_with(Arc::clone(&rig), allowed);
    let mut webcam = open_source_with(Arc::clone(&rig), desk);
    let red = |f: &crate::Frame| f.rgba[..4] == [200, 0, 0, 255];
    until("both give a picture", || {
        let (one, other) = (content.frame(0.0), webcam.frame(0.0));
        one.is_some_and(|f| red(&f)) && other.is_some_and(|f| f.rgba[1] == 200)
    });

    allow_only(rig.scope(), &BTreeSet::new());
    until("its picture is gone from the wall", || {
        content.frame(1.0).is_some_and(|f| !red(&f))
    });
    assert_eq!(content.standby(), Some(Standby::WaitingForYou));
    assert!(webcam.frame(1.0).is_some_and(|f| f.rgba[1] == 200));
    assert_eq!(webcam.standby(), None);
}

#[test]
fn every_address_a_camera_calls_is_named_whole() {
    let of = |device: &str| addresses_of(device).unwrap();
    assert!(of("Desk Cam (allowed test)").is_empty());
    assert_eq!(of("rtsp://192.0.2.7/live"), ["rtsp://192.0.2.7:554/live"]);
    let kind = |protocol, wakeup_url: Option<&str>| {
        CameraKind::WifiCam {
            url: "rtsp://admin:secret@192.0.2.7:5000/live".into(),
            protocol,
            adapter: Some("Wi-Fi 2".into()),
            wakeup_url: wakeup_url.map(str::to_string),
            username: Some("admin".into()),
        }
        .stream_key()
    };
    // What lumap calls by its own choice to wake a camera is named too.
    let viidure = of(&kind(WifiCamProtocol::ViidureRtsp, None));
    assert_eq!(viidure[0], "rtsp://192.0.2.7:5000/live");
    assert_eq!(viidure[1], "http://192.0.2.7:80/app/getmediainfo");
    let own = of(&kind(
        WifiCamProtocol::ViidureRtsp,
        Some("http://192.0.2.99/unlock?door=1"),
    ));
    assert_eq!(own[1], "http://192.0.2.99:80/unlock?door=1");
    assert_eq!(of(&kind(WifiCamProtocol::Rtsp, None)).len(), 1);
    assert!(own.iter().all(|a| !a.contains("secret")), "{own:?}");
    // The Wi-Fi adapter is this computer's business, not another address.
    assert_eq!(
        of("actioncam://192.0.2.7:8080?bind=192.0.2.30"),
        of("actioncam://192.0.2.7:8080")
    );
    assert_ne!(
        of("actioncam://192.0.2.7:8080?gpsocket=22"),
        of("actioncam://192.0.2.7:8080")
    );
}

/// A camera whose yes is taken back while it is being opened.
struct TakenBack {
    rig: super::super::FakeRig,
    opened: Mutex<Option<Arc<dyn CameraStream>>>,
}

impl CameraBackend for TakenBack {
    fn scope(&self) -> u64 {
        self.rig.scope()
    }

    fn list(&self) -> Vec<CameraInfo> {
        self.rig.list()
    }

    fn open(
        &self,
        device: &str,
        settings: &CaptureSettings,
    ) -> Result<Arc<dyn CameraStream>, SourceError> {
        let stream = self.rig.open(device, settings)?;
        *lock(&self.opened) = Some(Arc::clone(&stream));
        allow_only(self.scope(), &BTreeSet::new());
        Ok(stream)
    }
}

#[test]
fn a_yes_taken_back_while_the_camera_opens_ends_it_before_anybody_has_it() {
    let camera = "http://192.0.2.7/slow";
    let slow = TakenBack {
        rig: super::super::FakeRig::new(vec![FakeCamera::solid(camera, 8, 8, [9, 9, 9, 255])]),
        opened: Mutex::default(),
    };
    allow_only(slow.scope(), &set(&addresses_of(camera).unwrap()));
    let Err(why) = shared(&slow, camera, &CaptureSettings::default()) else {
        panic!("it was handed out after the no");
    };
    assert!(why.to_string().contains(WAITING_FOR_YOU), "{why}");
    let stream = lock(&slow.opened).take().expect("it had been opened");
    assert!(stream.error().is_some(), "it runs on");
}

#[test]
fn where_a_woken_camera_says_its_picture_is_waits_for_a_yes_of_its_own() {
    use std::io::{Read as _, Write as _};
    // Another device at the same host: the camera names its port.
    let (other, other_at) = device();
    let wakes = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let wakes_at = wakes.local_addr().unwrap().port();
    let body = format!("{{\"rtsp\":\"rtsp://127.0.0.1:{other_at}/off?now=1\"}}");
    let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&woken);
    std::thread::spawn(move || {
        for mut sock in wakes.incoming().flatten() {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let _ = sock.read(&mut [0; 1024]);
            let _ = write!(
                sock,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let missing = std::path::PathBuf::from("lumap-test-no-such-ffmpeg");
    let all = CompositeCameraBackend::with_netcam(
        Box::new(FakeCamera::solid("Desk Cam (woken test)", 8, 8, [0; 4])),
        ActionCamBackend::default(),
        super::super::NetCamBackend::with_tools(
            super::super::NetCamConfig::default(),
            crate::video::Tools {
                ffmpeg: missing.clone(),
                ffprobe: missing,
            },
        ),
    );
    let camera = CameraKind::WifiCam {
        url: format!("http://127.0.0.1:{wakes_at}/"),
        protocol: WifiCamProtocol::ViidureRtsp,
        adapter: None,
        wakeup_url: Some(format!("http://127.0.0.1:{wakes_at}/app/getmediainfo")),
        username: None,
    }
    .stream_key();
    let named = addresses_of(&camera).unwrap();
    allow_only(all.scope(), &set(&named));
    let open = || {
        let Err(why) = shared(&all, &camera, &CaptureSettings::default()) else {
            panic!("no ffmpeg is there to open it");
        };
        why.to_string()
    };
    let calls = || woken.load(std::sync::atomic::Ordering::SeqCst);

    assert!(open().contains(WAITING_FOR_YOU));
    assert_eq!(calls(), 1);
    // It is asked about as this camera's, and until then the camera is not even woken.
    let asked = addresses_with_announced(all.scope(), &camera).unwrap();
    assert_eq!(asked[..named.len()], named);
    let place = format!("rtsp://127.0.0.1:{other_at}/off?now=1");
    assert_eq!(asked[named.len()..], [place]);
    assert!(waits(all.scope(), &camera));
    assert!(open().contains(WAITING_FOR_YOU));
    assert_eq!(calls(), 1);
    std::thread::sleep(HEARD_BY);
    assert!(other.accept().is_err(), "it was called");

    // With a yes to that too it goes on to the picture, which here has nobody to fetch it.
    allow_only(all.scope(), &set(&asked));
    let why = open();
    assert!(why.contains("no-such-ffmpeg"), "{why}");
    assert_eq!(calls(), 2);
}
