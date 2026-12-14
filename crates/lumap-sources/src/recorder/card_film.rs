//! Fetch and flash-align 1080p30 video clips from a Sightline action camera's SD card.
//!
//! Sightline / Generalplus `GPSOCKET` action cameras expose recorded MP4 files on their microSD
//! card over a TCP socket. Opening a card download stops the live MJPEG/H.264 stream on the
//! camera, so callers plan card pulls after live recording finishes and re-align each fetched clip
//! to the projector show using [`super::multicam::SYNC_FLASH_CODE`] via
//! [`align_card_clip_by_flash`].

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::live_input::camera::actioncam::{build_gpsocket_frame, parse_gpsocket_frame};
use crate::record::{Encoders, PART_SUFFIX};

use super::angles::Sync;
use super::multicam::detect_flash_start_frame;

/// Sightline `GPSOCKET` message type for host-to-camera file/command requests.
pub const CARD_MSG_REQUEST: u16 = 0x0001;
/// Sightline `GPSOCKET` message type for camera-to-host data/reply frames.
pub const CARD_MSG_RESPONSE: u16 = 0x0002;
/// Mode byte for SD card playback / file transfer commands.
pub const CARD_MODE_PLAYBACK: u8 = 0x03;
/// Command byte requesting the SD card's list of clips (answered as [`parse_card_clip_list`]
/// reads it).
pub const CARD_CMD_LIST: u8 = 0x01;
/// Command byte requesting a specific clip payload from the SD card.
pub const CARD_CMD_GET_FILE: u8 = 0x02;
/// How much of a card clip is read for the projectors' sync flash, in seconds: the camera may
/// have been filming a while before the show's take began.
pub const CARD_FLASH_SECONDS: f64 = 60.0;

/// Metadata for a recorded video clip stored on an action camera's SD card.
#[derive(Debug, Clone, PartialEq)]
pub struct CardClip {
    /// Filename on the camera's SD card (for example `MOVI0012.MOV`).
    pub name: String,
    /// Clip size in bytes when reported by the directory listing (`0` if omitted).
    pub size_bytes: u64,
    /// Nominal recording frame rate (Sightline card clips default to `30.0` fps at 1080p).
    pub fps: f32,
}

/// Planned SD-card pull and sync alignment for a single auxiliary action camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardFetchPlan {
    /// Camera identifier from show settings.
    pub camera_id: String,
    /// Clip filename selected from the card listing.
    pub target_filename: String,
    /// Sightline cameras end their live preview stream while reading the SD card over Wi-Fi.
    pub ends_live_view: bool,
    /// Frame index where the projector's flash sync pulse begins inside the fetched clip.
    pub sync_flash_frame: Option<usize>,
}

/// Parse a `GPSOCKET` card directory payload into [`CardClip`] entries.
///
/// Accepts newline- or NUL-delimited entries formatted either as `NAME:SIZE` or `NAME` alone.
pub fn parse_card_clip_list(payload: &[u8]) -> Vec<CardClip> {
    let text = String::from_utf8_lossy(payload);
    let mut clips = Vec::new();
    for raw in text.split(['\0', '\n', '\r']) {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        let (name, size_bytes) = match entry.rsplit_once(':') {
            Some((n, sz)) => (n.trim(), sz.trim().parse::<u64>().unwrap_or(0)),
            None => (entry, 0),
        };
        if !name.is_empty() {
            clips.push(CardClip {
                name: name.to_string(),
                size_bytes,
                fps: 30.0,
            });
        }
    }
    clips
}

/// Download a clip from an action camera's SD card over `GPSOCKET` TCP.
///
/// Connecting for card playback stops the camera's live preview stream until live view is
/// re-entered; the caller should update any UI status before invoking this function.
pub fn fetch_card_clip_over_tcp(
    addr: SocketAddr,
    clip_name: &str,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let name = clip_name.trim();
    if name.is_empty() {
        return Err("clip name cannot be empty".to_string());
    }
    let out = exchange(addr, CARD_CMD_GET_FILE, name.as_bytes(), name, timeout)?;
    if out.is_empty() {
        return Err(format!("card clip {name} returned empty payload"));
    }
    Ok(out)
}

/// The clips on an action camera's SD card, over `GPSOCKET` TCP. Like a download, it stops the
/// camera's live preview stream.
pub fn list_card_clips_over_tcp(
    addr: SocketAddr,
    timeout: Duration,
) -> Result<Vec<CardClip>, String> {
    let payload = exchange(addr, CARD_CMD_LIST, &[], "the clip list", timeout)?;
    Ok(parse_card_clip_list(&payload))
}

/// Sends one card request (`cmd` with `payload`) and gathers the payloads of the replies until
/// an empty one or the end of the stream. `what` names the request in errors.
fn exchange(
    addr: SocketAddr,
    cmd: u8,
    payload: &[u8],
    what: &str,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|err| format!("connect to Sightline card socket {addr}: {err}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let req = build_gpsocket_frame(CARD_MSG_REQUEST, CARD_MODE_PLAYBACK, cmd, payload);
    stream
        .write_all(&req)
        .map_err(|err| format!("send card request for {what}: {err}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|err| format!("read card stream for {what}: {err}"))?;

    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset < raw.len() {
        let Some((msg_type, mode, got, payload)) = parse_gpsocket_frame(&raw[offset..]) else {
            return Err(format!(
                "truncated or malformed GPSOCKET frame at offset {offset}"
            ));
        };
        if msg_type != CARD_MSG_RESPONSE || mode != CARD_MODE_PLAYBACK || got != cmd {
            return Err(format!(
                "unexpected GPSOCKET header: type={msg_type:#06x} mode={mode:#04x} cmd={got:#04x}"
            ));
        }
        let frame_len = 14 + payload.len();
        offset += frame_len;
        if payload.is_empty() {
            break;
        }
        out.extend_from_slice(payload);
    }
    Ok(out)
}

/// Find the sync-flash start offset in seconds for an SD card clip's per-frame luma means.
pub fn align_card_clip_by_flash(luma_means: &[f64], fps: f64) -> Option<f64> {
    if !fps.is_finite() || fps <= 0.0 {
        return None;
    }
    let idx = detect_flash_start_frame(luma_means)?;
    Some(idx as f64 / fps)
}

/// Which card to pull and where its clip goes: beside take `take` of the show called `show`,
/// as another film of it, `<show> - take NN - <camera> card.mp4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardTarget {
    /// The camera's address as its slot has it (`192.168.100.1`, `actioncam://...`).
    pub address: String,
    /// The port its card answers on (`ACTIONCAM_GPSOCKET_PORT`).
    pub port: u16,
    /// The camera's name.
    pub camera: String,
    /// The take's folder.
    pub folder: PathBuf,
    /// The show's name.
    pub show: String,
    /// The take's number.
    pub take: u32,
}

impl CardTarget {
    /// Where the clip goes.
    #[must_use]
    pub fn file(&self) -> PathBuf {
        let camera = format!("{} card", self.camera.trim());
        self.folder.join(super::multicam::angle_filename(
            &self.show, self.take, &camera,
        ))
    }

    /// The show's camera's film of the take, which the clip is lined up with.
    #[must_use]
    pub fn main_film(&self) -> PathBuf {
        let name = super::files::clean_name(&self.show);
        self.folder
            .join(format!("{name} - take {:02}.mp4", self.take))
    }

    /// The card's socket: the camera's host (an address without its port, scheme or options)
    /// at [`CardTarget::port`].
    pub fn socket(&self) -> Result<SocketAddr, String> {
        let raw = self.address.trim().trim_start_matches("actioncam://");
        let raw = raw.split(['?', '/']).next().unwrap_or_default();
        let host = match raw.rsplit_once(':') {
            Some((host, port)) if port.parse::<u16>().is_ok() => host,
            _ => raw,
        };
        let host = if host.is_empty() {
            lumap_core::project::ACTIONCAM_ADDRESS
        } else {
            host
        };
        (host, self.port)
            .to_socket_addrs()
            .map_err(|e| format!("cannot find the camera at {host}: {e}"))?
            .next()
            .ok_or_else(|| format!("cannot find the camera at {host}"))
    }
}

/// Where a card pull stands.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PullStage {
    /// Asking the card for its clips.
    #[default]
    Listing,
    /// Copying this clip off the card.
    Fetching(String),
    /// Looking for the sync flash in the clip.
    Lining,
    /// Copied to this file, lined up as this says.
    Done(PathBuf, Sync),
    /// It could not be pulled (why).
    Failed(String),
}

impl PullStage {
    /// True once it is over, however it ended.
    #[must_use]
    pub fn over(&self) -> bool {
        matches!(self, Self::Done(..) | Self::Failed(_))
    }

    /// One line for the panel and the status bar.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Listing => "Asking the camera's card for its clips.".into(),
            Self::Fetching(clip) => format!("Copying {clip} off the camera's card."),
            Self::Lining => "Lining the card's clip up with the take.".into(),
            Self::Done(file, sync) => {
                let name = super::takes::file_name(file);
                format!("Pulled {name} off the card ({}).", sync.text())
            }
            Self::Failed(why) => format!("The card's clip could not be pulled: {why}."),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Pulls the newest clip off the card `target` names into its take's folder, telling `stage`
/// how far it has come: lists the card's clips, copies the newest (the card names them in
/// order), and lines it up with the show's camera's film by the projectors' sync flash, read
/// with `encoders`, when both show it. The clip is written under a part name and takes its own
/// only once it is whole.
pub fn pull(
    encoders: &dyn Encoders,
    target: &CardTarget,
    timeout: Duration,
    stage: &Mutex<PullStage>,
) -> Result<(PathBuf, Sync), String> {
    let set = |s: PullStage| *lock(stage) = s;
    let addr = target.socket()?;
    set(PullStage::Listing);
    let clips = list_card_clips_over_tcp(addr, timeout)?;
    let clip = clips
        .iter()
        .max_by(|a, b| a.name.cmp(&b.name))
        .ok_or("the camera's card has no clips")?;
    set(PullStage::Fetching(clip.name.clone()));
    let bytes = fetch_card_clip_over_tcp(addr, &clip.name, timeout)?;
    let file = target.file();
    std::fs::create_dir_all(&target.folder).map_err(|e| crate::record::plain(&e.to_string()))?;
    let part = part_of(&file);
    std::fs::write(&part, &bytes).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        crate::record::plain(&e.to_string())
    })?;
    std::fs::rename(&part, &file).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        crate::record::plain(&e.to_string())
    })?;
    set(PullStage::Lining);
    let flash = encoders
        .lumas(&file, CARD_FLASH_SECONDS)
        .ok()
        .and_then(|lumas| align_card_clip_by_flash(&lumas, f64::from(clip.fps)));
    let main = Sync::read(&target.main_film()).and_then(|s| s.flash);
    let sync = Sync {
        flash,
        offset: flash.zip(main).map_or(0.0, |(here, there)| here - there),
    };
    if let Err(e) = sync.write(&file) {
        log::warn!("cannot keep the sync of {}: {e}", file.display());
    }
    Ok((file, sync))
}

/// The part name a clip is written under until it is whole.
fn part_of(file: &Path) -> PathBuf {
    let stem = file
        .file_stem()
        .unwrap_or(file.as_os_str())
        .to_string_lossy();
    file.with_file_name(format!("{stem}{PART_SUFFIX}"))
}

/// A card pull on a thread of its own.
pub struct CardPull {
    stage: Arc<Mutex<PullStage>>,
    thread: Option<JoinHandle<()>>,
    /// The camera whose card it is.
    pub camera: String,
}

impl CardPull {
    /// Starts pulling the card `target` names (see [`pull`]).
    pub fn start(
        encoders: Arc<dyn Encoders>,
        target: CardTarget,
        timeout: Duration,
    ) -> std::io::Result<Self> {
        let stage = Arc::new(Mutex::new(PullStage::Listing));
        let theirs = Arc::clone(&stage);
        let camera = target.camera.clone();
        let thread = std::thread::Builder::new()
            .name("lumap-card-pull".into())
            .spawn(move || {
                let ended = match pull(&*encoders, &target, timeout, &theirs) {
                    Ok((file, sync)) => {
                        log::info!("pulled a card clip: {}", file.display());
                        PullStage::Done(file, sync)
                    }
                    Err(why) => {
                        log::warn!("the card pull failed: {why}");
                        PullStage::Failed(why)
                    }
                };
                *lock(&theirs) = ended;
            })?;
        Ok(Self {
            stage,
            thread: Some(thread),
            camera,
        })
    }

    /// Where it stands.
    #[must_use]
    pub fn stage(&self) -> PullStage {
        lock(&self.stage).clone()
    }

    /// True once its thread has ended.
    #[must_use]
    pub fn over(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn parses_directory_entries_and_fetches_clip_over_gpsocket_tcp() {
        let clips = parse_card_clip_list(b"MOVI0001.MOV:1024\nMOVI0002.MOV:4096\0");
        assert_eq!(clips.len(), 2);
        assert_eq!(clips[0].name, "MOVI0001.MOV");
        assert_eq!(clips[0].size_bytes, 1024);
        assert_eq!(clips[1].size_bytes, 4096);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut req_buf = [0u8; 64];
            let n = conn.read(&mut req_buf).unwrap();
            let (msg_type, mode, cmd, payload) = parse_gpsocket_frame(&req_buf[..n]).unwrap();
            assert_eq!(msg_type, CARD_MSG_REQUEST);
            assert_eq!(mode, CARD_MODE_PLAYBACK);
            assert_eq!(cmd, CARD_CMD_GET_FILE);
            assert_eq!(payload, b"MOVI0002.MOV");

            let part1 = build_gpsocket_frame(
                CARD_MSG_RESPONSE,
                CARD_MODE_PLAYBACK,
                CARD_CMD_GET_FILE,
                b"ftypmp42",
            );
            let part2 = build_gpsocket_frame(
                CARD_MSG_RESPONSE,
                CARD_MODE_PLAYBACK,
                CARD_CMD_GET_FILE,
                b"-1080p30-payload",
            );
            let eof = build_gpsocket_frame(
                CARD_MSG_RESPONSE,
                CARD_MODE_PLAYBACK,
                CARD_CMD_GET_FILE,
                &[],
            );
            conn.write_all(&part1).unwrap();
            conn.write_all(&part2).unwrap();
            conn.write_all(&eof).unwrap();
        });

        let downloaded =
            fetch_card_clip_over_tcp(addr, "MOVI0002.MOV", Duration::from_secs(2)).unwrap();
        server.join().unwrap();
        assert_eq!(downloaded, b"ftypmp42-1080p30-payload");

        let plan = CardFetchPlan {
            camera_id: "actioncam-0".to_string(),
            target_filename: "MOVI0002.MOV".to_string(),
            ends_live_view: true,
            sync_flash_frame: detect_flash_start_frame(&[12.0, 14.0, 13.0, 210.0, 212.0, 15.0]),
        };
        assert!(plan.ends_live_view);
        assert_eq!(plan.sync_flash_frame, Some(3));
        assert_eq!(
            align_card_clip_by_flash(&[12.0, 14.0, 13.0, 210.0, 212.0, 15.0], 30.0),
            Some(0.1)
        );
    }

    /// A camera's card on a socket of the test's own: answers `answers` connections, the
    /// list with `listing` and any clip with `clip`. Returns its port and the requests it got.
    fn card(
        listing: &'static [u8],
        clip: &'static [u8],
        answers: usize,
    ) -> (u16, JoinHandle<Vec<(u8, Vec<u8>)>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let mut asked = Vec::new();
            for _ in 0..answers {
                let (mut conn, _) = listener.accept().unwrap();
                let mut buf = [0u8; 256];
                let n = conn.read(&mut buf).unwrap();
                let (_, _, cmd, payload) = parse_gpsocket_frame(&buf[..n]).unwrap();
                asked.push((cmd, payload.to_vec()));
                let body = if cmd == CARD_CMD_LIST { listing } else { clip };
                for chunk in [body, &[][..]] {
                    let frame =
                        build_gpsocket_frame(CARD_MSG_RESPONSE, CARD_MODE_PLAYBACK, cmd, chunk);
                    conn.write_all(&frame).unwrap();
                }
            }
            asked
        });
        (port, server)
    }

    fn target(folder: &Path, port: u16) -> CardTarget {
        CardTarget {
            address: "actioncam://127.0.0.1:8080?bind=10.0.0.2".into(),
            port,
            camera: "Side".into(),
            folder: folder.to_path_buf(),
            show: "Dream".into(),
            take: 3,
        }
    }

    #[test]
    fn the_newest_card_clip_is_pulled_beside_the_take_and_lined_up_by_the_flash() {
        let dir = tempfile::tempdir().unwrap();
        let (port, server) = card(
            b"MOVI0002.MOV:9\nMOVI0010.MOV:9\nMOVI0001.MOV:9\0",
            b"1080p-mp4",
            2,
        );
        let target = target(dir.path(), port);
        assert_eq!(
            target.file(),
            dir.path().join("Dream - take 03 - Side card.mp4")
        );
        // The show's camera saw the flash 1.5 s in; the card's clip 4 s in.
        Sync {
            flash: Some(1.5),
            offset: 0.0,
        }
        .write(&target.main_film())
        .unwrap();
        let fake = crate::record::FakeEncoders::default();
        let mut lumas = vec![15.0; 300];
        lumas[120..126].fill(220.0);
        fake.read_lumas(Some(lumas));
        let pull = CardPull::start(Arc::new(fake), target.clone(), Duration::from_secs(5)).unwrap();
        assert_eq!(pull.camera, "Side");
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !pull.over() {
            assert!(std::time::Instant::now() < deadline, "the pull never ended");
            thread::sleep(Duration::from_millis(5));
        }
        let asked = server.join().unwrap();
        assert_eq!(asked[0], (CARD_CMD_LIST, Vec::new()));
        assert_eq!(asked[1], (CARD_CMD_GET_FILE, b"MOVI0010.MOV".to_vec()));
        let PullStage::Done(file, sync) = pull.stage() else {
            panic!("{:?}", pull.stage());
        };
        assert_eq!(file, target.file());
        assert_eq!(std::fs::read(&file).unwrap(), b"1080p-mp4");
        assert_eq!(sync.flash, Some(4.0));
        assert!((sync.offset - 2.5).abs() < 1e-9);
        assert_eq!(Sync::read(&file), Some(sync));
        assert!(!dir
            .path()
            .join("Dream - take 03 - Side card.recording.mp4")
            .exists());
        assert_eq!(
            pull.stage().text(),
            "Pulled Dream - take 03 - Side card.mp4 off the card (flash at 4.00 s, +2.50 s)."
        );
    }

    #[test]
    fn a_card_with_no_clips_or_no_camera_is_said_plainly() {
        let dir = tempfile::tempdir().unwrap();
        let (port, server) = card(b"", b"", 1);
        let stage = Mutex::new(PullStage::default());
        let fake = crate::record::FakeEncoders::default();
        let why = pull(
            &fake,
            &target(dir.path(), port),
            Duration::from_secs(5),
            &stage,
        )
        .unwrap_err();
        assert_eq!(why, "the camera's card has no clips");
        server.join().unwrap();
        // A clip the fake cannot read the pictures of: copied, with no flash found.
        let (port, server) = card(b"MOVI0001.MOV", b"clip", 2);
        let (file, sync) = pull(
            &fake,
            &target(dir.path(), port),
            Duration::from_secs(5),
            &stage,
        )
        .unwrap();
        server.join().unwrap();
        assert!(file.is_file());
        assert_eq!(sync, Sync::default());
        assert_eq!(sync.text(), "no flash found");
        // Nothing answers.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let why = pull(
            &fake,
            &target(dir.path(), port),
            Duration::from_secs(2),
            &stage,
        )
        .unwrap_err();
        assert!(why.starts_with("connect to Sightline card socket"), "{why}");
        assert_eq!(
            PullStage::Failed(why.clone()).text(),
            format!("The card's clip could not be pulled: {why}.")
        );
        for (stage, text) in [
            (
                PullStage::Listing,
                "Asking the camera's card for its clips.",
            ),
            (
                PullStage::Fetching("MOVI0001.MOV".into()),
                "Copying MOVI0001.MOV off the camera's card.",
            ),
            (
                PullStage::Lining,
                "Lining the card's clip up with the take.",
            ),
        ] {
            assert!(!stage.over());
            assert_eq!(stage.text(), text);
        }
        assert!(PullStage::Failed(String::new()).over());
    }

    #[test]
    fn a_card_is_reached_at_its_camera_s_host() {
        let at = |address: &str| CardTarget {
            address: address.into(),
            ..target(Path::new("takes"), 8081)
        };
        let local: SocketAddr = "127.0.0.1:8081".parse().unwrap();
        assert_eq!(at("127.0.0.1").socket().unwrap(), local);
        assert_eq!(at("127.0.0.1:8080").socket().unwrap(), local);
        assert_eq!(
            at("actioncam://127.0.0.1:8080?bind=1.2.3.4")
                .socket()
                .unwrap(),
            local
        );
        assert_eq!(
            at("").socket().unwrap(),
            "192.168.100.1:8081".parse::<SocketAddr>().unwrap()
        );
        assert!(at("not a host name at all").socket().is_err());
    }
}
