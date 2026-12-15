//! The memory card of an action camera, read over the control channel (Sightline's
//! `docs/PROTOCOL.md` and `GpSockConnection.cs`; listing and downloading were measured there on
//! the real camera).
//!
//! The camera answers one control client at a time, so the card is read down the same channel
//! the live picture needed: [`open_card`] takes it over from the running stream. The card can
//! only be read in browse mode, and going there makes the camera hang up its live picture, which
//! then does not come back until its battery has been out. So taking the channel over ends the
//! picture first, and says so to whoever was watching.

use super::{camera_key, cameras, connect, ActionCamBackend, Session, ACTIONCAM_AWAY_MSG};
use crate::live_input::camera::actioncam_wire::{gp_refusal, AskError, Control};
use crate::live_input::camera::lock;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// `SetMode`: one byte, the mode to go to.
pub const GP_SET_MODE: u16 = 0x0000;
/// `PlaybackGetFileCount`: how many files the card holds, a 16-bit count.
pub const GP_FILE_COUNT: u16 = 0x0302;
/// `PlaybackGetFileList`: a page of the list. Asked with a first-page flag and the index of the
/// last file seen.
pub const GP_FILE_LIST: u16 = 0x0303;
/// `PlaybackGetRawData`: a file's bytes in chunks, asked by its 16-bit index.
pub const GP_FILE_DATA: u16 = 0x0305;
/// The mode the camera starts in.
const MODE_RECORD: u8 = 0;
/// The mode its card is read in.
const MODE_BROWSE: u8 = 2;
/// The refusal for "no card", which is also what an empty card answers.
const NO_STORAGE: i16 = -5;
/// How long the camera is given to go back to recording.
const BACK: Duration = Duration::from_secs(2);
/// The fewest bytes an entry of the list has.
const ENTRY: usize = 13;

/// Why a live picture ended when a card was read.
pub(super) const CARD_ENDED_IT: &str = "Reading the camera's card ended its live picture.";
/// Said to whoever asks for the picture while the card is read.
pub(crate) const CARD_IN_USE: &str = "lumap is copying a film off this camera's card: it gives \
    no picture meanwhile";

/// One file on the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardFile {
    /// The camera's letter for its kind (`A` a video, `J` a photo, ...).
    pub code: u8,
    /// The number every request for it takes.
    pub index: u16,
    /// Its size as the camera gives it, in kilobytes.
    pub kilobytes: u32,
}

impl CardFile {
    /// True for a film of any kind: plain, protected from loop recording, or saved by a jolt.
    #[must_use]
    pub fn is_film(&self) -> bool {
        matches!(self.code, b'A' | b'V' | b'L' | b'K' | b'S' | b'O')
    }

    /// A name in the camera's own style. The list carries none, so it is made of its kind and
    /// number.
    #[must_use]
    pub fn name(&self) -> String {
        let kind = match self.code {
            b'J' => "PICT",
            b'A' | b'V' => "MOVI",
            b'L' | b'K' => "LOCK",
            b'S' | b'O' => "SOS",
            _ => "FILE",
        };
        format!("{kind}{:04}", self.index)
    }
}

/// Reads one page of the file list: a count, then that many entries of one size, each a kind
/// letter, a 16-bit index, six bytes of date and time, and a 32-bit size in kilobytes.
pub fn parse_file_page(page: &[u8]) -> Result<Vec<CardFile>, String> {
    let Some((&count, entries)) = page.split_first().filter(|(count, _)| **count > 0) else {
        return Ok(Vec::new());
    };
    let count = usize::from(count);
    let size = entries.len() / count;
    if size * count != entries.len() || size < ENTRY {
        return Err(format!(
            "a page of {count} files cannot be {} bytes long",
            entries.len()
        ));
    }
    Ok(entries
        .chunks_exact(size)
        .map(|e| CardFile {
            code: e[0],
            index: u16::from_le_bytes([e[1], e[2]]),
            kilobytes: u32::from_le_bytes([e[9], e[10], e[11], e[12]]),
        })
        .collect())
}

/// Keeps the camera from being asked for its picture while its card is read.
struct InUse(Arc<AtomicBool>);

impl Drop for InUse {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// A camera's card, open for reading. Dropping it lets the camera go back to recording.
pub struct Card {
    control: Control,
    patience: Duration,
    _in_use: InUse,
}

/// Opens the card of the camera `device` names (its `actioncam://` key or its address), whose
/// control channel is on `control_port`. Waits no longer than `patience` at any one step, and is
/// for a thread of its own. Ends the camera's live picture.
pub fn open_card(device: &str, control_port: u16, patience: Duration) -> Result<Card, String> {
    let mut cfg = ActionCamBackend::default().resolve_target(device);
    cfg.gpsocket_port = control_port;
    let host: Ipv4Addr = cfg
        .host
        .parse()
        .map_err(|_| format!("{:?} is not a camera's address", cfg.host))?;
    let camera = Arc::clone(lock(cameras()).entry(camera_key(&cfg, host)).or_default());
    let (in_use, handed) = {
        let known = lock(&camera);
        if known.card.swap(true, Ordering::AcqRel) {
            return Err("its card is being read already".into());
        }
        let in_use = InUse(Arc::clone(&known.card));
        let running = known
            .session
            .as_ref()
            .filter(|s| s.slot.error().is_none())
            .map(|session| ask_for_channel(session));
        (in_use, running)
    };
    let control = match handed.map(|channel| channel.recv_timeout(patience)) {
        Some(Ok(control)) => control,
        Some(Err(RecvTimeoutError::Timeout)) => {
            return Err("its live picture did not let go of the camera".into())
        }
        // Nothing runs, or what ran had lost its channel: this is then the only client.
        Some(Err(RecvTimeoutError::Disconnected)) | None => {
            let addr = SocketAddr::V4(SocketAddrV4::new(host, control_port));
            cfg.find_adapter()?;
            Control::new(
                connect(addr, cfg.bind_addr)
                    .map_err(|e| format!("{ACTIONCAM_AWAY_MSG}. Nothing answered: {e}"))?,
            )
        }
    };
    let mut card = Card {
        control,
        patience,
        _in_use: in_use,
    };
    card.ask(GP_SET_MODE, &[MODE_BROWSE])
        .map_err(|e| format!("it would not show its card: {}", told(e)))?;
    Ok(card)
}

/// Asks a running stream to end and hand over its control channel.
fn ask_for_channel(session: &Session) -> Receiver<Control> {
    let (give, take) = sync_channel(1);
    *lock(&session.hand_over) = Some(give);
    if session.slot.error().is_some() {
        // It ended meanwhile, and may have looked for this already.
        drop(lock(&session.hand_over).take());
    }
    take
}

fn told(error: AskError) -> String {
    match error {
        AskError::Refused(reason) => gp_refusal(reason),
        AskError::Silent(why) => why,
    }
}

impl Card {
    fn ask(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>, AskError> {
        self.control
            .ask(command, payload, Instant::now() + self.patience)
    }

    /// Every file on the card. An empty card and no card at all are the same to the camera.
    pub fn files(&mut self) -> Result<Vec<CardFile>, String> {
        let count = match self.ask(GP_FILE_COUNT, &[]) {
            Ok(n) if n.len() >= 2 => usize::from(u16::from_le_bytes([n[0], n[1]])),
            Ok(_) | Err(AskError::Refused(NO_STORAGE)) => 0,
            Err(e) => return Err(format!("it would not count its files: {}", told(e))),
        };
        let mut files: Vec<CardFile> = Vec::new();
        while files.len() < count {
            let last = files.last().map_or(0, |f| f.index).to_le_bytes();
            let request = [u8::from(files.is_empty()), last[0], last[1]];
            let page = self
                .ask(GP_FILE_LIST, &request)
                .map_err(|e| format!("it would not list its files: {}", told(e)))?;
            let before = files.len();
            for file in parse_file_page(&page)? {
                if !files.iter().any(|f| f.index == file.index) {
                    files.push(file);
                }
            }
            // A camera that repeats itself must not keep lumap here for ever.
            if files.len() == before {
                break;
            }
        }
        Ok(files)
    }

    /// Copies the file numbered `index`, giving its bytes to `take` as they come. An error from
    /// `take` ends it, and the card with it: the camera is still sending.
    pub fn copy(
        &mut self,
        index: u16,
        take: &mut dyn FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<(), String> {
        self.control
            .ask_in_chunks(GP_FILE_DATA, &index.to_le_bytes(), self.patience, take)
            .map_err(told)
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        // Waited for a little, so the channel is not closed on a request still on its way.
        let until = Instant::now() + BACK.min(self.patience);
        let _ = self.control.ask(GP_SET_MODE, &[MODE_RECORD], until);
    }
}
