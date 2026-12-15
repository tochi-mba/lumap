//! An action camera's control channel for tests, on a loopback port: it takes requests and
//! answers them the way the measured camera does, and nothing it is asked leaves this computer.
//!
//! Its habits are the ones the code has to live with: a request carries no length, so one that
//! does is read as rubbish; it answers one client at a time, and a second one waits in silence;
//! its card can only be read in browse mode; a refusal has its reason where an answer has its
//! size; and an empty card is refused the way no card is.

use super::actioncam::{
    build_gpsocket_frame, GP_FILE_COUNT, GP_FILE_DATA, GP_FILE_LIST, GP_GET_DEVICE_STATUS,
    GP_MENU_GET, GP_MENU_SET, GP_RESTART_STREAMING, GP_SET_MODE,
};
use super::lock;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// How many files a page of the list holds.
const PAGE: usize = 3;
/// How much of a file goes in one answer.
const CHUNK: usize = 1000;

/// One file on the fake camera's card.
#[derive(Debug, Clone)]
pub struct FakeFile {
    /// The camera's letter for its kind (`A` a video, `J` a photo).
    pub code: u8,
    /// Its number.
    pub index: u16,
    /// What is in it.
    pub bytes: Vec<u8>,
}

impl FakeFile {
    /// A video numbered `index`.
    #[must_use]
    pub fn film(index: u16, bytes: &[u8]) -> Self {
        Self {
            code: b'A',
            index,
            bytes: bytes.to_vec(),
        }
    }
}

/// A request it was sent: the command and its payload.
pub type Request = (u16, Vec<u8>);

/// The fake camera's control channel. Dropping it switches the camera off.
pub struct FakeControl {
    /// The loopback port it answers on.
    pub port: u16,
    asked: Arc<Mutex<Vec<Request>>>,
    off: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl FakeControl {
    /// Switches on a camera whose card holds `files`.
    pub fn start(files: Vec<FakeFile>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let off = Arc::new(AtomicBool::new(false));
        let mut camera = Camera {
            files,
            mode: 0,
            exposure: 6,
            asked: Arc::clone(&asked),
        };
        let stop = Arc::clone(&off);
        let thread = std::thread::Builder::new()
            .name("fake-actioncam".into())
            .spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((client, _)) => camera.serve(client, &stop),
                        Err(_) => std::thread::sleep(Duration::from_millis(5)),
                    }
                }
            })?;
        Ok(Self {
            port,
            asked,
            off,
            thread: Some(thread),
        })
    }

    /// Everything it was asked, in order, without the status requests that only keep the
    /// channel in use.
    #[must_use]
    pub fn asked(&self) -> Vec<Request> {
        let mut asked = lock(&self.asked).clone();
        asked.retain(|(command, _)| *command != GP_GET_DEVICE_STATUS);
        asked
    }
}

impl Drop for FakeControl {
    fn drop(&mut self) {
        self.off.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Camera {
    files: Vec<FakeFile>,
    mode: u8,
    /// The value of its one setting, as its menu has it.
    exposure: u8,
    asked: Arc<Mutex<Vec<Request>>>,
}

/// How many bytes follow a command. The camera knows this; the request does not say.
fn payload_of(command: u16) -> usize {
    match command {
        GP_SET_MODE => 1,
        GP_FILE_LIST => 3,
        GP_FILE_DATA => 2,
        GP_MENU_GET => 4,
        // The setting's number, the size of the value, and a value of one byte.
        GP_MENU_SET => 6,
        _ => 0,
    }
}

fn ack(command: u16, payload: &[u8]) -> Vec<u8> {
    let [mode, cmd] = command.to_be_bytes();
    build_gpsocket_frame(2, mode, cmd, payload)
}

fn nak(command: u16, reason: i16) -> Vec<u8> {
    let [mode, cmd] = command.to_be_bytes();
    let mut frame = build_gpsocket_frame(3, mode, cmd, &[]);
    frame.truncate(12);
    frame.extend_from_slice(&reason.to_le_bytes());
    frame
}

impl Camera {
    /// Serves one client until it leaves. Nobody else is answered meanwhile.
    fn serve(&mut self, mut client: TcpStream, off: &AtomicBool) {
        let _ = client.set_nonblocking(false);
        let _ = client.set_read_timeout(Some(Duration::from_millis(20)));
        let mut pending = Vec::new();
        let mut chunk = [0u8; 256];
        while !off.load(Ordering::Acquire) {
            match client.read(&mut chunk) {
                Ok(0) => return,
                Ok(n) => pending.extend_from_slice(&chunk[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return,
            }
            while pending.len() >= 12 {
                if !pending.starts_with(b"GPSOCKET") {
                    // Dropped without a word, as on the camera.
                    pending.clear();
                    break;
                }
                let command = u16::from_be_bytes([pending[10], pending[11]]);
                let end = 12 + payload_of(command);
                if pending.len() < end {
                    break;
                }
                let payload = pending[12..end].to_vec();
                pending.drain(..end);
                lock(&self.asked).push((command, payload.clone()));
                for answer in self.answers(command, &payload) {
                    if client.write_all(&answer).is_err() {
                        return;
                    }
                }
            }
        }
    }

    fn answers(&mut self, command: u16, payload: &[u8]) -> Vec<Vec<u8>> {
        let browsing = self.mode == 2;
        match command {
            GP_SET_MODE => {
                self.mode = payload[0];
                vec![ack(command, &[])]
            }
            GP_RESTART_STREAMING => vec![ack(command, &[])],
            GP_MENU_SET => {
                self.exposure = payload[5];
                vec![ack(command, &[])]
            }
            GP_MENU_GET => vec![ack(command, &[self.exposure])],
            GP_GET_DEVICE_STATUS => {
                let mut status = [0u8; 16];
                status[0] = self.mode;
                vec![ack(command, &status)]
            }
            GP_FILE_COUNT | GP_FILE_LIST | GP_FILE_DATA if !browsing => vec![nak(command, -1)],
            GP_FILE_COUNT if self.files.is_empty() => vec![nak(command, -5)],
            GP_FILE_COUNT => vec![ack(command, &(self.files.len() as u16).to_le_bytes())],
            GP_FILE_LIST => vec![ack(command, &self.page(payload))],
            GP_FILE_DATA => {
                let index = u16::from_le_bytes([payload[0], payload[1]]);
                let Some(file) = self.files.iter().find(|f| f.index == index) else {
                    return vec![nak(command, -2)];
                };
                let mut answers: Vec<_> =
                    file.bytes.chunks(CHUNK).map(|c| ack(command, c)).collect();
                answers.push(ack(command, &[]));
                answers
            }
            _ => vec![nak(command, -2)],
        }
    }

    fn page(&self, payload: &[u8]) -> Vec<u8> {
        let after = u16::from_le_bytes([payload[1], payload[2]]);
        let files: Vec<_> = self
            .files
            .iter()
            .filter(|f| payload[0] == 1 || f.index > after)
            .take(PAGE)
            .collect();
        let mut page = vec![files.len() as u8];
        for file in files {
            page.push(file.code);
            page.extend_from_slice(&file.index.to_le_bytes());
            page.extend_from_slice(&[26, 12, 15, 12, 0, 0]);
            page.extend_from_slice(&(file.bytes.len().div_ceil(1024) as u32).to_le_bytes());
        }
        page
    }
}
