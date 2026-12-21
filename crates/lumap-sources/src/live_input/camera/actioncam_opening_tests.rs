//! A probe of an action camera's address while lumap is asking the camera for its picture: the
//! camera answers one client and gives one picture each time it is switched on, so the probe
//! must answer from what lumap knows and not connect at all.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::actioncam::{life, opening, ActionCamBackend, Life};
use super::actioncam_fake::FakeControl;
use super::netcam_probe::{probe_camera_with_config, ProbeConfig, ACTION_CAMERA_OPENING};
use super::{CameraBackend, CaptureSettings};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A picture port that takes every connection, counts it, and never says a word: a camera
/// still thinking over lumap's first request, which holds lumap's start open.
struct SilentPictures {
    port: u16,
    connections: Arc<AtomicUsize>,
    off: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl SilentPictures {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(AtomicUsize::new(0));
        let off = Arc::new(AtomicBool::new(false));
        let (count, stop) = (Arc::clone(&connections), Arc::clone(&off));
        let thread = std::thread::spawn(move || {
            let mut held: Vec<TcpStream> = Vec::new();
            while !stop.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        count.fetch_add(1, Ordering::AcqRel);
                        held.push(stream);
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Self {
            port,
            connections,
            off,
            thread,
        }
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::Acquire)
    }

    /// Switches the camera off: every connection it held closes.
    fn stop(self) {
        self.off.store(true, Ordering::Release);
        self.thread.join().unwrap();
    }
}

#[test]
fn a_probe_while_lumap_opens_an_action_camera_asks_it_nothing() {
    let pictures = SilentPictures::start();
    let control = FakeControl::start(Vec::new()).unwrap();
    let key = format!(
        "actioncam://127.0.0.1:{}?gpsocket={}",
        pictures.port, control.port
    );
    let asked = key.clone();
    let lumap = std::thread::spawn(move || {
        ActionCamBackend::default()
            .open(&asked, &CaptureSettings::default())
            .map(|_| ())
            .map_err(|e| e.to_string())
    });
    // lumap has asked for streaming and opened the picture port: it is in the middle of its
    // start, holding the camera.
    let until = Instant::now() + Duration::from_secs(10);
    while pictures.connections() == 0 {
        assert!(
            Instant::now() < until,
            "lumap never reached the picture port"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(opening(&key), "lumap says it is opening the camera");
    assert_eq!(life(&key), Life::NotAsked, "which life alone cannot tell");

    let config = ProbeConfig {
        scan_ports: vec![pictures.port, control.port],
        rtsp_ports: vec![pictures.port],
        http_ports: vec![pictures.port, control.port],
        generalplus_ports: (pictures.port, control.port),
        try_ffmpeg_rtsp_preview: false,
        ..ProbeConfig::default()
    };
    let report = probe_camera_with_config("127.0.0.1", None, None, &config, |_| {});
    // Answered without a connection: no port scan, no OPTIONS, no second picture connection.
    assert!(report.port_checks.is_empty(), "{:?}", report.port_checks);
    assert_eq!(pictures.connections(), 1, "only lumap's own connection");
    let found = report
        .working_candidate
        .expect("the camera lumap is opening");
    assert_eq!(found.summary, ACTION_CAMERA_OPENING);
    assert!(
        report.advice.contains(ACTION_CAMERA_OPENING),
        "{}",
        report.advice
    );

    // The camera goes away; lumap's attempt ends, and with it the opening.
    pictures.stop();
    let ended = lumap.join().unwrap();
    assert!(
        ended.is_err(),
        "a camera that never answered gave no picture"
    );
    assert!(!opening(&key));
    drop(control);
}

#[test]
fn a_camera_nobody_is_opening_is_not_said_to_be() {
    assert!(!opening("actioncam://127.0.0.1:1?gpsocket=2"));
    assert!(!opening("actioncam://not an address:1"));
}
