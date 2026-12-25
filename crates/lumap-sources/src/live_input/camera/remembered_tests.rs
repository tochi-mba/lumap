//! A camera's remembered password goes to the one address it was kept for, after its yes, and
//! once. Every "nobody was told" is asked of a real socket on this computer. All passwords here
//! are made up.

use super::super::netcam_moves::REDIRECT_REFUSED_MSG;
use super::super::{
    allow_only, camera_error, shared, ActionCamBackend, CameraBackend, CaptureSettings,
    CompositeCameraBackend, FakeCamera, WAITING_FOR_YOU,
};
use super::*;
use lumap_core::project::CameraKind;
use std::io::{Read, Write as _};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MADE_UP: &str = "made-up \"plum\" \\ 7";

/// `admin:` and [`MADE_UP`] as a camera hears them.
const HEARD: &str = "Authorization: Basic YWRtaW46bWFkZS11cCAicGx1bSIgXCA3";

/// A password store in memory, which can be made to refuse.
#[derive(Default)]
struct Drawer {
    kept: Mutex<HashMap<String, String>>,
    refuses: AtomicBool,
    /// It keeps what it is given and says it did not.
    muddled: AtomicBool,
    asked: Mutex<Vec<String>>,
}

impl Drawer {
    fn open(&self, name: &str) -> Result<(), String> {
        lock(&self.asked).push(name.to_string());
        if self.refuses.load(Ordering::Acquire) {
            return Err("the drawer is stuck".into());
        }
        Ok(())
    }
}

impl PasswordStore for Drawer {
    fn save(&self, name: &str, secret: &str) -> Result<(), String> {
        self.open(name)?;
        lock(&self.kept).insert(name.into(), secret.into());
        if self.muddled.load(Ordering::Acquire) {
            return Err("the drawer is not sure".into());
        }
        Ok(())
    }
    fn load(&self, name: &str) -> Result<Option<String>, String> {
        self.open(name)?;
        Ok(lock(&self.kept).get(name).cloned())
    }
    fn forget(&self, name: &str) -> Result<(), String> {
        self.open(name)?;
        lock(&self.kept).remove(name);
        Ok(())
    }
}

/// A camera at a real address of this computer. It answers what `answer` makes of each request,
/// and every request is written down.
struct Cam {
    port: u16,
    heard: Arc<Mutex<Vec<String>>>,
    end: Arc<AtomicBool>,
}

impl Cam {
    fn new(answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let heard: Arc<Mutex<Vec<String>>> = Arc::default();
        let end = Arc::new(AtomicBool::new(false));
        let (hears, ends) = (Arc::clone(&heard), Arc::clone(&end));
        std::thread::spawn(move || {
            while !ends.load(Ordering::Acquire) {
                let Ok((mut sock, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                let _ = sock.set_nonblocking(false);
                let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
                let mut buf = [0_u8; 2048];
                while let Ok(n) = sock.read(&mut buf) {
                    if n == 0 || ends.load(Ordering::Acquire) {
                        break;
                    }
                    let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let reply = answer(&request);
                    lock(&hears).push(request);
                    if sock.write_all(&reply).is_err() {
                        break;
                    }
                }
            }
        });
        Self { port, heard, end }
    }

    /// One that shows its picture to whoever says [`HEARD`].
    fn locked() -> Self {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode_image(&image::RgbImage::from_pixel(16, 16, image::Rgb([9, 90, 9])))
            .unwrap();
        Self::new(move |request| {
            if !request.contains(HEARD) {
                return b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n".to_vec();
            }
            let head = "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: ";
            let mut reply = format!("{head}{}\r\n\r\n", jpeg.len()).into_bytes();
            reply.extend(&jpeg);
            reply
        })
    }

    fn url(&self) -> String {
        format!("http://127.0.0.1:{}/shot.jpg", self.port)
    }

    fn heard(&self) -> Vec<String> {
        lock(&self.heard).clone()
    }

    fn told_a_password(&self) -> bool {
        self.heard().iter().any(|r| r.contains("Authorization"))
    }
}

impl Drop for Cam {
    fn drop(&mut self) {
        self.end.store(true, Ordering::Release);
    }
}

/// Everything lumap opens cameras with, in a scope of its own with a store of its own.
fn room() -> (CompositeCameraBackend, Arc<Drawer>) {
    let desk = FakeCamera::solid("Desk Cam (remembered test)", 8, 8, [1, 2, 3, 255]);
    let all = CompositeCameraBackend::new(Box::new(desk), ActionCamBackend::default());
    let drawer = Arc::new(Drawer::default());
    use_store(all.scope(), Arc::<Drawer>::clone(&drawer));
    (all, drawer)
}

fn key(url: &str, wakeup_url: Option<String>) -> String {
    CameraKind::WifiCam {
        url: url.to_string(),
        protocol: WifiCamProtocol::HttpSnapshot,
        adapter: None,
        wakeup_url,
        username: None,
    }
    .stream_key()
}

fn made_up() -> CameraCredentials {
    CameraCredentials {
        username: "admin".into(),
        password: MADE_UP.into(),
    }
}

fn wrong() -> CameraCredentials {
    CameraCredentials {
        password: "made-up-and-wrong".into(),
        ..made_up()
    }
}

fn why(room: &CompositeCameraBackend, device: &str) -> String {
    let opened = shared(room, device, &CaptureSettings::default());
    opened.err().expect("it opened").to_string()
}

fn news(scope: u64, many: usize) -> Vec<PasswordNews> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut all = Vec::new();
    while all.len() < many {
        assert!(Instant::now() < deadline, "only {all:?}");
        all.extend(password_news(scope));
        std::thread::sleep(Duration::from_millis(5));
    }
    all
}

/// Keeps a password for `device` and starts the computer again: only the store and the list of
/// places are left of it.
fn kept_and_restarted(scope: u64, device: &str, creds: &CameraCredentials) -> BTreeSet<String> {
    let places = places_of(scope, device);
    keep_password(scope, &places, creds);
    let kept = |n: &PasswordNews| matches!(n, PasswordNews::Kept(_));
    assert!(news(scope, places.len()).iter().all(kept));
    kept_places(scope, &BTreeSet::new());
    kept_places(scope, &places);
    places
}

#[test]
fn a_place_is_a_scheme_a_host_and_a_port() {
    let same = Some("rtsp://cam.lan:554".to_string());
    assert_eq!(place_of("rtsp://cam.lan/live"), same);
    assert_eq!(place_of("RTSP://admin:x@Cam.LAN.:554/other?a=1"), same);
    for other in [
        "rtsps://cam.lan:554/live",
        "http://cam.lan:554/live",
        "rtsp://cam.lan:8554/live",
        "rtsp://cam2.lan/live",
    ] {
        assert!(place_of(other).is_some() && place_of(other) != same);
    }
    assert_eq!(
        place_of("http://[FE80::1]/a").as_deref(),
        Some("http://[fe80::1]:80")
    );
    for no in ["", "cam", "ftp://cam.lan/", "http://a\"b/", "http://a$(b)/"] {
        assert_eq!(place_of(no), None, "{no}");
    }
}

#[test]
fn what_the_store_gets_is_one_plain_line_and_comes_back_whole() {
    let odd = CameraCredentials {
        username: "ann\u{e9}".into(),
        password: "a\"b\\c\n\u{1f511} $(x) %PATH%".into(),
    };
    let packed = pack(&odd);
    assert!(packed.chars().all(|c| (' '..='~').contains(&c)), "{packed}");
    assert_eq!(unpack(&packed), Some(odd));
    for no in ["", "x", "{}", r#"{"username":"a","password":""}"#] {
        assert_eq!(unpack(no), None);
    }
}

#[test]
fn a_room_that_starts_again_has_its_camera() {
    let ((room, drawer), cam) = (room(), Cam::locked());
    let device = key(&cam.url(), None);
    assert!(why(&room, &device).contains(AUTH_REQUIRED_MSG));
    let places = kept_and_restarted(room.scope(), &device, &made_up());
    let name = name_of(places.first().unwrap());
    assert_eq!(name, format!("lumap/camera/http://127.0.0.1:{}", cam.port));
    assert!(lock(&drawer.kept).contains_key(&name));

    let stream = shared(&room, &device, &CaptureSettings::default()).unwrap();
    assert_eq!(stream.size(), (16, 16));
    assert!(cam.told_a_password());
    assert_eq!(
        password_state(room.scope(), &device),
        PasswordState {
            remembered: true,
            ..PasswordState::default()
        }
    );
}

#[test]
fn a_remembered_password_goes_to_its_own_address_only() {
    let ((room, drawer), own, other) = (room(), Cam::locked(), Cam::locked());
    let device = key(&own.url(), None);
    kept_and_restarted(room.scope(), &device, &made_up());
    lock(&drawer.asked).clear();
    // Another port of the same host, and a wake-up there.
    assert!(why(&room, &key(&other.url(), None)).contains(AUTH_REQUIRED_MSG));
    assert!(lock(&drawer.asked).is_empty());
    let _ = shared(
        &room,
        &key(&own.url(), Some(other.url())),
        &CaptureSettings::default(),
    )
    .unwrap();
    assert!(own.told_a_password());
    assert!(other.heard().len() >= 2 && !other.told_a_password());
}

#[test]
fn nothing_is_sent_or_read_before_the_yes() {
    let ((room, drawer), cam) = (room(), Cam::locked());
    let device = key(&cam.url(), None);
    kept_and_restarted(room.scope(), &device, &made_up());
    lock(&drawer.asked).clear();
    allow_only(room.scope(), &BTreeSet::new());
    assert!(why(&room, &device).contains(WAITING_FOR_YOU));
    let report = probe_remembered(room.scope(), &cam.url(), None, |_| {});
    assert!(report.working_candidate.is_none());
    assert!(!cam.told_a_password() && lock(&drawer.asked).is_empty());

    let yes = addresses_of(&device).unwrap().into_iter().collect();
    allow_only(room.scope(), &yes);
    let report = probe_remembered(room.scope(), &cam.url(), None, |_| {});
    assert!(report.working_candidate.is_some(), "{report:?}");
    assert!(!format!("{report:?}").contains("plum"));
}

#[test]
fn a_refused_password_is_sent_once_and_waits_for_a_person() {
    let ((room, _drawer), cam) = (room(), Cam::locked());
    let scope = room.scope();
    let device = key(&cam.url(), None);
    kept_and_restarted(scope, &device, &wrong());
    for _ in 0..4 {
        let said = why(&room, &device);
        assert!(said.contains(PASSWORD_REFUSED_MSG), "{said}");
        assert!(!said.contains("made-up"), "{said}");
    }
    assert_eq!(cam.heard().len(), 1, "a camera locks after a few");
    assert!(password_state(scope, &device).refused);
    // Another try, asked for by a person, is one more.
    try_password_again(scope, &device);
    assert!(!password_state(scope, &device).refused);
    for _ in 0..2 {
        let _ = why(&room, &device);
    }
    assert_eq!(cam.heard().len(), 2);
    // The right one goes at once, with nothing to clear first.
    keep_password(scope, &places_of(scope, &device), &made_up());
    assert!(shared(&room, &device, &CaptureSettings::default()).is_ok());
}

#[test]
fn cameras_of_one_recorder_that_start_together_send_a_wrong_password_once() {
    let (room, drawer) = room();
    let cam = Cam::new(|_| {
        std::thread::sleep(Duration::from_millis(200));
        b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n".to_vec()
    });
    let url = cam.url();
    let one = |n: usize| key(&url.replace("shot", &format!("shot{n}")), None);
    kept_and_restarted(room.scope(), &one(0), &wrong());
    lock(&drawer.asked).clear();
    let start = std::sync::Barrier::new(4);
    std::thread::scope(|all| {
        for n in 0..4 {
            let (device, room, start) = (one(n), &room, &start);
            all.spawn(move || {
                start.wait();
                assert!(why(room, &device).contains(PASSWORD_REFUSED_MSG));
            });
        }
    });
    assert_eq!(cam.heard().len(), 1, "one try for the four of them");
    assert_eq!(lock(&drawer.asked).len(), 1);
}

#[test]
fn the_call_that_wakes_a_camera_sends_a_refused_password_once() {
    let ((room, _drawer), wakes) = (room(), Cam::locked());
    // Nobody is where its picture is: it never woke.
    let gone = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = gone.local_addr().unwrap().port();
    drop(gone);
    let device = CameraKind::WifiCam {
        url: format!("rtsp://127.0.0.1:{port}/live"),
        protocol: WifiCamProtocol::Rtsp,
        adapter: None,
        wakeup_url: Some(wakes.url()),
        username: None,
    }
    .stream_key();
    super::super::set_stream_credentials(&device, wrong());
    let told = || {
        let heard = wakes.heard();
        heard.iter().filter(|r| r.contains("Authorization")).count()
    };
    for _ in 0..3 {
        let said = why(&room, &device);
        assert!(said.contains(PASSWORD_REFUSED_MSG), "{said}");
    }
    assert!(wakes.heard().len() == 3 && told() == 1, "still woken");
    try_password_again(room.scope(), &device);
    let _ = why(&room, &device);
    assert_eq!(told(), 2);
    super::super::clear_stream_credentials(&device);
}

#[test]
fn a_password_for_an_encrypted_address_never_goes_in_the_clear() {
    let ((room, _drawer), wakes) = (room(), Cam::locked());
    let scope = room.scope();
    let device = key("https://127.0.0.1:9/live", Some(wakes.url()));
    let own = BTreeSet::from(["https://127.0.0.1:9".to_string()]);
    assert_eq!(places_of(scope, &device), own);
    // Typed for this session, or remembered.
    super::super::set_stream_credentials(&device, made_up());
    let _ = why(&room, &device);
    super::super::clear_stream_credentials(&device);
    kept_and_restarted(scope, &device, &made_up());
    let _ = why(&room, &device);
    assert!(wakes.heard().len() == 2 && !wakes.told_a_password());
    // A plain camera and the plain call that wakes it are one camera.
    let plain = "rtsp://127.0.0.1:9/live";
    let plain = key(plain, Some(wakes.url()));
    assert_eq!(places_of(scope, &plain).len(), 2);
}

#[test]
fn testing_a_camera_does_not_send_a_refused_password_again_nor_look_at_other_ports() {
    let ((room, _drawer), cam) = (room(), Cam::locked());
    let scope = room.scope();
    let device = key(&cam.url(), None);
    kept_and_restarted(scope, &device, &wrong());
    let told = || {
        let heard = cam.heard();
        heard.iter().filter(|r| r.contains("Authorization")).count()
    };
    let report = probe_remembered(scope, &cam.url(), None, |_| {});
    assert!(report.needs_auth && report.port_checks.len() == 1);
    assert_eq!(told(), 1);
    assert!(why(&room, &device).contains(PASSWORD_REFUSED_MSG));
    let _ = probe_remembered(scope, &cam.url(), None, |_| {});
    assert_eq!(told(), 1);
}

#[test]
fn a_store_that_is_not_sure_it_kept_a_password_is_left_without_it() {
    let (room, drawer) = room();
    let places = BTreeSet::from(["http://cam.lan:80".to_string()]);
    drawer.muddled.store(true, Ordering::Release);
    keep_password(room.scope(), &places, &made_up());
    let said = news(room.scope(), 1);
    assert!(matches!(said[..], [PasswordNews::NotKept(_)]));
    assert!(lock(&drawer.kept).is_empty(), "nothing lists it any more");
}

#[test]
fn a_camera_turned_off_does_not_say_the_password_in_its_address() {
    let (room, _drawer) = room();
    super::super::turn_off(room.scope(), true);
    let said = why(&room, "rtsp://ann:made-up-plum@127.0.0.1:9/live");
    assert!(
        said.contains("127.0.0.1") && !said.contains("plum"),
        "{said}"
    );
}

#[test]
fn a_password_typed_for_this_session_is_sent_once_too() {
    let ((room, _drawer), cam) = (room(), Cam::locked());
    let device = key(&cam.url(), None);
    super::super::set_stream_credentials(&device, wrong());
    for _ in 0..3 {
        assert!(why(&room, &device).contains(PASSWORD_REFUSED_MSG));
    }
    assert_eq!(cam.heard().len(), 1);
    super::super::set_stream_credentials(&device, made_up());
    assert!(shared(&room, &device, &CaptureSettings::default()).is_ok());
    super::super::clear_stream_credentials(&device);
}

#[test]
fn two_cameras_of_one_recorder_do_not_send_their_wrong_passwords_in_turn() {
    let ((room, _drawer), cam) = (room(), Cam::locked());
    let one = key(&cam.url(), None);
    let two = key(&cam.url().replace("shot", "shot2"), None);
    let other = CameraCredentials {
        password: "made-up-and-wrong-too".into(),
        ..made_up()
    };
    super::super::set_stream_credentials(&one, wrong());
    super::super::set_stream_credentials(&two, other);
    for device in [&one, &two, &one, &two] {
        assert!(why(&room, device).contains(PASSWORD_REFUSED_MSG));
    }
    assert_eq!(cam.heard().len(), 2, "each once");
    // The right one for the first says nothing against it, and the second still waits.
    super::super::set_stream_credentials(&one, made_up());
    assert!(!password_state(room.scope(), &one).refused);
    assert!(password_state(room.scope(), &two).refused);
    super::super::clear_stream_credentials(&one);
    super::super::clear_stream_credentials(&two);
}

#[test]
fn a_password_that_is_a_word_of_the_message_does_not_hide_it() {
    let ((room, _drawer), cam) = (room(), Cam::locked());
    let device = key(&cam.url(), None);
    let creds = CameraCredentials {
        password: "camera".into(),
        ..made_up()
    };
    super::super::set_stream_credentials(&device, creds);
    assert!(why(&room, &device).contains(PASSWORD_REFUSED_MSG));
    super::super::clear_stream_credentials(&device);
}

#[test]
fn a_store_that_does_not_answer_is_not_asked_of_the_camera() {
    let ((room, drawer), cam) = (room(), Cam::locked());
    let device = key(&cam.url(), None);
    kept_and_restarted(room.scope(), &device, &made_up());
    drawer.refuses.store(true, Ordering::Release);
    let said = why(&room, &device);
    assert!(said.contains(STORE_SILENT_MSG), "{said}");
    assert!(!said.contains("stuck"), "the store's own words: {said}");
    assert!(cam.heard().is_empty());
    // It may ask the person to unlock it: not again at every try, a few seconds apart.
    lock(&drawer.asked).clear();
    for _ in 0..3 {
        assert!(why(&room, &device).contains(STORE_SILENT_MSG));
    }
    assert!(lock(&drawer.asked).is_empty());
    drawer.refuses.store(false, Ordering::Release);
    ask_store_again(room.scope(), &device);
    assert!(shared(&room, &device, &CaptureSettings::default()).is_ok());
}

#[test]
fn a_store_that_refuses_says_so_and_a_forgotten_password_is_gone() {
    let ((room, drawer), cam) = (room(), Cam::locked());
    let scope = room.scope();
    let device = key(&cam.url(), None);
    let places = places_of(scope, &device);
    let place = places.first().unwrap().clone();
    drawer.refuses.store(true, Ordering::Release);
    keep_password(scope, &places, &made_up());
    assert_eq!(news(scope, 1), [PasswordNews::NotKept(place.clone())]);
    drawer.refuses.store(false, Ordering::Release);
    // In the order asked for, however fast they come.
    keep_password(scope, &places, &made_up());
    forget_password(scope, &places);
    assert_eq!(
        news(scope, 2),
        [
            PasswordNews::Kept(place.clone()),
            PasswordNews::Forgotten(place)
        ]
    );
    assert!(lock(&drawer.kept).is_empty());
    assert!(!password_state(scope, &device).remembered);
    assert!(why(&room, &device).contains(AUTH_REQUIRED_MSG));
    assert!(!cam.told_a_password());
    // Without a store nothing is kept, and that is said.
    let bare = FakeCamera::solid("No store (remembered test)", 8, 8, [0, 0, 0, 255]).scope();
    keep_password(bare, &places, &made_up());
    assert!(matches!(news(bare, 1)[..], [PasswordNews::NotKept(_)]));
}

#[test]
fn an_rtsp_camera_that_sends_lumap_on_is_told_no_password() {
    let elsewhere = Cam::new(|_| b"RTSP/1.0 200 OK\r\nCSeq: 1\r\n\r\n".to_vec());
    let to = elsewhere.port;
    let cam = Cam::new(move |_| {
        format!("RTSP/1.0 302 Found\r\nCSeq: 1\r\nLocation: rtsp://127.0.0.1:{to}/\r\n\r\n")
            .into_bytes()
    });
    let (room, _drawer) = room();
    let device = format!("rtsp://127.0.0.1:{}/live", cam.port);
    kept_and_restarted(room.scope(), &device, &made_up());
    let said = why(&room, &device);
    assert!(said.contains(REDIRECT_REFUSED_MSG), "{said}");
    assert!(said.contains("does not follow it"), "{said}");
    assert!(said.contains(&format!("127.0.0.1:{to}")), "{said}");
    assert!(cam.heard().len() == 1 && !cam.told_a_password());
    assert!(elsewhere.heard().is_empty());
}

/// A password store that hangs until `release` is set (simulating a frozen OS keychain).
struct HangingStore {
    release: Arc<AtomicBool>,
}

impl HangingStore {
    fn stall(&self) {
        while !self.release.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for HangingStore {
    fn drop(&mut self) {
        self.release.store(true, Ordering::Release);
    }
}

impl PasswordStore for HangingStore {
    fn save(&self, _name: &str, _secret: &str) -> Result<(), String> {
        self.stall();
        Ok(())
    }
    fn load(&self, _name: &str) -> Result<Option<String>, String> {
        self.stall();
        Ok(None)
    }
    fn forget(&self, _name: &str) -> Result<(), String> {
        self.stall();
        Ok(())
    }
}

#[test]
fn a_password_store_that_never_answers_times_out_within_two_seconds() {
    assert_eq!(STORE_TIMEOUT, Duration::from_secs(2));
    let (room, _drawer) = room();
    let scope = room.scope();
    let cam = Cam::locked();
    let device = key(&cam.url(), None);
    let places = places_of(scope, &device);
    kept_places(scope, &places);

    let hanging = Arc::new(HangingStore {
        release: Arc::new(AtomicBool::new(false)),
    });
    use_store(scope, Arc::<HangingStore>::clone(&hanging));

    let started = Instant::now();
    let said = why(&room, &device);
    let elapsed = started.elapsed();

    assert!(
        elapsed >= Duration::from_millis(1800) && elapsed < Duration::from_secs(3),
        "expected ~2 s timeout, got {elapsed:?}"
    );
    assert!(said.contains(STORE_TIMEOUT_MSG), "{said}");
    assert!(said.contains(STORE_SILENT_MSG), "{said}");
    assert!(
        cam.heard().is_empty(),
        "camera must not be called when store timed out"
    );
    assert_eq!(
        crate::camera_hub::Reason::of(&said),
        crate::camera_hub::Reason::PasswordNotGiven
    );
    // Subsequent keep/forget calls while the previous call is still hung return Timeout
    // immediately without spawning extra detached threads, and mark the place silent.
    let save_start = Instant::now();
    keep_password(scope, &places, &made_up());
    let news = news(scope, 1);
    assert!(
        save_start.elapsed() < Duration::from_secs(1),
        "in-flight guard should fail fast, got {:?}",
        save_start.elapsed()
    );
    assert!(matches!(news[..], [PasswordNews::NotKept(_)]));
    assert!(
        with(scope, |k| k.silent.contains_key(places.first().unwrap())),
        "timed-out keep must mark place silent"
    );
}

#[test]
fn a_failed_login_never_exposes_the_password_in_errors_or_debug() {
    let secret = "quasar-violet-9472";
    let creds = CameraCredentials {
        username: "operator".into(),
        password: secret.into(),
    };
    let encoded = super::super::netcam::encode_userinfo(secret);
    let b64 = super::super::netcam_wakeup::base64_encode(
        format!("{}:{}", creds.username, creds.password).as_bytes(),
    );

    let (room, _drawer) = room();
    let cam = Cam::locked();
    let device = key(&cam.url(), None);
    kept_and_restarted(room.scope(), &device, &creds);

    let opened_err = shared(&room, &device, &CaptureSettings::default())
        .err()
        .expect("wrong password must fail");
    let state = password_state(room.scope(), &device);
    let news = password_news(room.scope());

    for text in [
        opened_err.to_string(),
        format!("{opened_err:?}"),
        format!("{creds:?}"),
        format!("{state:?}"),
        format!("{news:?}"),
    ] {
        assert!(!text.contains(secret), "leaked password: {text}");
        assert!(!text.contains(&encoded), "leaked encoded password: {text}");
        assert!(!text.contains(&b64), "leaked base64 password: {text}");
    }
}

#[test]
fn no_message_and_no_debug_text_holds_a_password() {
    let job = PasswordNews::NotKept("http://cam.lan:80".into());
    assert!(format!("{job:?} {:?}", made_up()).contains("***"));
    assert!(!format!("{:?}", made_up()).contains("plum"));
    let told = camera_error("x", PASSWORD_REFUSED_MSG).to_string();
    assert!(told.is_ascii());
}
