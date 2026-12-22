//! The film an action camera made on its own card, copied beside a take.
//!
//! The camera films better onto its card than it streams, so after a take its newest clip can be
//! copied off ([`crate::live_input::camera::actioncam::open_card`]) and lined up with the take by
//! the projectors' sync flash ([`super::multicam::SYNC_FLASH_CODE`], [`align_card_clip_by_flash`]).
//! Reading the card ends the camera's live picture, and that picture does not come back until its
//! battery has been out, so whoever offers this says so first.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::live_input::camera::actioncam::{open_card, Card, CardFile};
use crate::record::Encoders;

use super::angles::Sync;
use super::multicam::detect_flash_start_frame;

/// How much of a card clip is read for the projectors' sync flash, in seconds: the camera may
/// have been filming a while before the show's take began.
pub const CARD_FLASH_SECONDS: f64 = 60.0;
/// The pictures a second the camera films onto its card at.
const CARD_FPS: f64 = 30.0;
/// What a clip ends in while it is copied. Not a recording's part name: half a clip copied off a
/// card is no film to finish, and [`super::files::leftovers`] must never take it for one.
const COPYING_SUFFIX: &str = ".card.tmp";

/// Find the sync-flash start offset in seconds for an SD card clip's per-frame luma means.
pub fn align_card_clip_by_flash(luma_means: &[f64], fps: f64) -> Option<f64> {
    if !fps.is_finite() || fps <= 0.0 {
        return None;
    }
    let idx = detect_flash_start_frame(luma_means)?;
    Some(idx as f64 / fps)
}

/// Which card to pull and where its clip goes: beside take `take` of the show called `show`,
/// as another film of it, `<show> - take NN - <camera> card`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardTarget {
    /// The key the camera's picture is opened by (`CameraSlot::hub_key`, `actioncam://...`), so
    /// its card is read down the channel its picture has.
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
    /// Where the clip goes, when it is an MP4. One the camera filmed as AVI keeps that ending.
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
/// how far it has come: lists the card's files, copies the newest film (the card numbers them in
/// order), and lines it up with the show's camera's film by the projectors' sync flash, read
/// with `encoders`, when both show it. The clip is written under a part name as it comes and
/// takes its own only once it is whole. `timeout` is how long the camera may say nothing.
pub fn pull(
    encoders: &dyn Encoders,
    target: &CardTarget,
    timeout: Duration,
    stage: &Mutex<PullStage>,
) -> Result<(PathBuf, Sync), String> {
    let set = |s: PullStage| *lock(stage) = s;
    set(PullStage::Listing);
    let mut card = open_card(&target.address, target.port, timeout)?;
    let clip = card
        .files()?
        .into_iter()
        .filter(CardFile::is_film)
        .max_by_key(|f| f.index)
        .ok_or("the camera's card has no clips")?;
    set(PullStage::Fetching(clip.name()));
    std::fs::create_dir_all(&target.folder).map_err(|e| crate::record::plain(&e.to_string()))?;
    let part = part_of(&target.file());
    let file = copy(&mut card, &clip, &part)
        .and_then(|avi| {
            let file = if avi {
                target.file().with_extension("avi")
            } else {
                target.file()
            };
            std::fs::rename(&part, &file)
                .map(|()| file)
                .map_err(|e| crate::record::plain(&e.to_string()))
        })
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })?;
    // The camera can go back to filming while the clip is looked at.
    drop(card);
    set(PullStage::Lining);
    let flash = encoders
        .lumas(&file, CARD_FLASH_SECONDS)
        .ok()
        .and_then(|lumas| align_card_clip_by_flash(&lumas, CARD_FPS));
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

/// Copies `clip` into the file `part` as it comes: a clip is too big to hold. True when it is an
/// AVI, which is what the measured camera films; nothing in the card's list says.
fn copy(card: &mut Card, clip: &CardFile, part: &Path) -> Result<bool, String> {
    let said = |e: std::io::Error| crate::record::plain(&e.to_string());
    let mut file = File::create(part).map_err(said)?;
    let mut start: Vec<u8> = Vec::new();
    card.copy(clip.index, &mut |bytes| {
        if start.len() < 12 {
            start.extend(bytes.iter().take(12 - start.len()));
        }
        file.write_all(bytes).map_err(said)
    })?;
    file.flush().map_err(said)?;
    if start.is_empty() {
        return Err(format!("{} is empty", clip.name()));
    }
    Ok(start.starts_with(b"RIFF") && start.ends_with(b"AVI "))
}

/// The part name a clip is written under until it is whole.
fn part_of(file: &Path) -> PathBuf {
    let stem = file
        .file_stem()
        .unwrap_or(file.as_os_str())
        .to_string_lossy();
    file.with_file_name(format!("{stem}{COPYING_SUFFIX}"))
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
    use crate::live_input::camera::actioncam::{
        GP_FILE_COUNT, GP_FILE_DATA, GP_FILE_LIST, GP_SET_MODE,
    };
    use crate::live_input::camera::actioncam_fake::{FakeControl, FakeFile};
    use std::thread;

    #[test]
    fn the_flash_is_found_in_seconds_of_the_clip() {
        let lumas = [12.0, 14.0, 13.0, 210.0, 212.0, 15.0];
        assert_eq!(align_card_clip_by_flash(&lumas, 30.0), Some(0.1));
        assert_eq!(align_card_clip_by_flash(&lumas, 0.0), None);
    }

    fn target(folder: &Path, port: u16) -> CardTarget {
        CardTarget {
            address: "actioncam://127.0.0.1:8080?bind=127.0.0.1".into(),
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
        // Longer than one answer holds, and the list longer than one page.
        let film: Vec<u8> = (0..5000u16).map(|n| n as u8).collect();
        let mut files: Vec<FakeFile> = (1..=6).map(|n| FakeFile::film(n, b"older")).collect();
        files.push(FakeFile::film(300, &film));
        files.push(FakeFile {
            code: b'J',
            index: 301,
            bytes: b"a photo".to_vec(),
        });
        let camera = FakeControl::start(files).unwrap();
        let target = target(dir.path(), camera.port);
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
        let PullStage::Done(file, sync) = pull.stage() else {
            panic!("{:?}", pull.stage());
        };
        // Browse mode first, the list page by page from the last file seen, then the film by its
        // number, and back to recording.
        assert_eq!(
            camera.asked(),
            [
                (GP_SET_MODE, vec![2]),
                (GP_FILE_COUNT, vec![]),
                (GP_FILE_LIST, vec![1, 0, 0]),
                (GP_FILE_LIST, vec![0, 3, 0]),
                (GP_FILE_LIST, vec![0, 6, 0]),
                (GP_FILE_DATA, vec![44, 1]),
                (GP_SET_MODE, vec![0]),
            ]
        );
        assert_eq!(file, target.file());
        assert_eq!(std::fs::read(&file).unwrap(), film);
        assert_eq!(sync.flash, Some(4.0));
        assert!((sync.offset - 2.5).abs() < 1e-9);
        assert_eq!(Sync::read(&file), Some(sync));
        assert!(!part_of(&file).exists());
        assert_eq!(
            pull.stage().text(),
            "Pulled Dream - take 03 - Side card.mp4 off the card (flash at 4.00 s, +2.50 s)."
        );
    }

    #[test]
    fn a_clip_the_camera_filmed_as_avi_is_named_so_and_still_belongs_to_its_take() {
        let dir = tempfile::tempdir().unwrap();
        let camera =
            FakeControl::start(vec![FakeFile::film(1, b"RIFF\x10\0\0\0AVI LIST")]).unwrap();
        let fake = crate::record::FakeEncoders::default();
        let target = target(dir.path(), camera.port);
        let stage = Mutex::new(PullStage::default());
        let (file, sync) = pull(&fake, &target, Duration::from_secs(5), &stage).unwrap();
        let name = "Dream - take 03 - Side card.avi";
        assert_eq!(file, dir.path().join(name));
        // The fake cannot read its pictures: copied all the same, with no flash found.
        assert_eq!(sync, Sync::default());
        assert_eq!(sync.text(), "no flash found");
        assert_eq!(
            super::super::takes::parse(name, "Dream"),
            Some((3, Some("Side card".to_string())))
        );
    }

    #[test]
    fn a_card_with_no_clips_or_no_camera_is_said_plainly() {
        let dir = tempfile::tempdir().unwrap();
        let fake = crate::record::FakeEncoders::default();
        let stage = Mutex::new(PullStage::default());
        let why = |files: Vec<FakeFile>| {
            let camera = FakeControl::start(files).unwrap();
            let target = target(dir.path(), camera.port);
            pull(&fake, &target, Duration::from_secs(5), &stage).unwrap_err()
        };
        assert_eq!(why(vec![]), "the camera's card has no clips");
        let photo = FakeFile {
            code: b'J',
            index: 4,
            bytes: b"a photo".to_vec(),
        };
        assert_eq!(why(vec![photo]), "the camera's card has no clips");
        // A film with nothing in it leaves nothing behind.
        assert_eq!(why(vec![FakeFile::film(7, b"")]), "MOVI0007 is empty");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        // Nothing answers.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let why = pull(
            &fake,
            &target(dir.path(), port),
            Duration::from_secs(2),
            &stage,
        )
        .unwrap_err();
        assert!(why.contains("is not on the action camera's Wi-Fi"), "{why}");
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
                PullStage::Fetching("MOVI0001".into()),
                "Copying MOVI0001 off the camera's card.",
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
}
