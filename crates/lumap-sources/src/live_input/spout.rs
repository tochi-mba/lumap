//! Spout receiver.
//!
//! Spout shares DirectX textures between Windows applications (Resolume, `TouchDesigner`, OBS,
//! Unity and most VJ tools send it). On Windows this module drives the vendored Spout2 SDK
//! through the `spout2` crate's DirectX 11 receiver, which owns its own D3D11 device and hands
//! back CPU pixels, so no `unsafe` code and no graphics interop is needed here; the frame then
//! takes the same path as every other source. On other platforms, and in tests, the receiver
//! is a stub that never connects but keeps the same lifecycle, so the rest of the app behaves
//! identically everywhere.

use crate::{Frame, FrameSource};
use std::sync::{Arc, Mutex, PoisonError};

/// The Spout senders a running receiver last saw on this machine, newest list first.
static SENDERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The names of the Spout senders on this machine, as a running receiver last listed them
/// (about once a second); empty when no receiver runs or on platforms without Spout.
#[must_use]
pub fn senders() -> Vec<String> {
    SENDERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Records the senders a receiver listed (the native receiver does; tests may too).
pub fn publish_senders(mut names: Vec<String>) {
    names.retain(|n| !n.trim().is_empty());
    names.sort();
    names.dedup();
    *SENDERS.lock().unwrap_or_else(PoisonError::into_inner) = names;
}

/// Receives frames from a named Spout sender.
pub struct SpoutReceiver {
    sender: String,
    connected: bool,
    last: Option<Arc<Frame>>,
    #[cfg(windows)]
    free_bufs: Arc<Mutex<Vec<Vec<u8>>>>,
    #[cfg(windows)]
    native: Option<native::Native>,
}

impl SpoutReceiver {
    /// Creates a receiver for `sender`; empty means "the active sender".
    pub fn new(sender: &str) -> Self {
        #[cfg(windows)]
        let free_bufs = Arc::new(Mutex::new(Vec::new()));
        Self {
            sender: sender.to_string(),
            connected: false,
            last: None,
            #[cfg(windows)]
            native: native::Native::open(sender, Arc::clone(&free_bufs)),
            #[cfg(windows)]
            free_bufs,
        }
    }

    /// Sender name this receiver follows.
    pub fn sender(&self) -> &str {
        &self.sender
    }

    /// True once a sender has been found.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Injects a frame as if it arrived from the sender. Used by tests and by the native
    /// receiver's copy path.
    pub fn push_frame(&mut self, frame: Frame) {
        self.connected = true;
        #[cfg(windows)]
        if let Some(prev) = self.last.replace(Arc::new(frame)) {
            if let Ok(raw) = Arc::try_unwrap(prev) {
                if let Ok(mut pool) = self.free_bufs.lock() {
                    if pool.len() < 3 {
                        pool.push(raw.rgba);
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            self.last = Some(Arc::new(frame));
        }
    }

    /// Polls the native receiver.
    #[cfg(windows)]
    fn poll_native(&mut self) {
        if let Some(n) = &mut self.native {
            match n.poll() {
                native::Polled::Frame(frame) => self.push_frame(frame),
                native::Polled::Nothing => {}
                native::Polled::Gone => self.connected = false,
            }
        }
    }

    /// No native receiver on this platform.
    #[cfg(not(windows))]
    fn poll_native(&mut self) {
        let _ = &self.connected;
    }
}

impl FrameSource for SpoutReceiver {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        self.poll_native();
        self.last.clone()
    }
    fn is_live(&self) -> bool {
        true
    }
    fn configure(&mut self, kind: &lumap_core::project::SourceKind) {
        if let lumap_core::project::SourceKind::Spout { sender } = kind {
            let next = sender.trim();
            if next != self.sender.trim() {
                self.sender = next.to_string();
                self.connected = false;
                self.last = None;
                #[cfg(windows)]
                {
                    self.native = native::Native::open(&self.sender, Arc::clone(&self.free_bufs));
                }
            }
        }
    }
    fn standby(&self) -> Option<crate::Standby> {
        if self.connected {
            None
        } else if self.last.is_some() {
            Some(crate::Standby::Retrying("Spout sender disconnected".into()))
        } else {
            Some(crate::Standby::Starting)
        }
    }
}

/// DXGI format codes a sender can use; anything else is treated as BGRA, Spout's default.
const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
const DXGI_FORMAT_R8G8B8A8_UNORM_SRGB: u32 = 29;

/// Converts the pixels Spout copies out of its staging texture into straight RGBA.
///
/// Spout copies the sender's texture bytes as they are, and most senders use
/// `DXGI_FORMAT_B8G8R8A8_UNORM`, so red and blue are swapped unless the sender's format says
/// it is already RGBA.
pub fn to_rgba(pixels: &mut [u8], sender_format: u32) {
    if matches!(
        sender_format,
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
    ) {
        return;
    }
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
}

#[cfg(windows)]
mod native {
    //! The Windows receiver. Never compiled in this repository's Linux CI beyond `cargo check`
    //! on the stub crate, so keep it small and obviously correct.
    //!
    //! `spout2::dx::Receiver` holds a raw pointer and is not `Send`, while every
    //! [`crate::FrameSource`] must be. The receiver therefore lives on its own thread, which
    //! owns it from creation to drop, and frames cross to the app over a channel.
    use super::{to_rgba, Frame};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{channel, Receiver, TryRecvError};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    enum Msg {
        Frame(Frame),
        Disconnected,
    }

    pub struct Native {
        rx: Receiver<Msg>,
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    /// What one poll of the receiver thread found.
    pub enum Polled {
        /// The newest frame since the last poll.
        Frame(Frame),
        /// Nothing new arrived.
        Nothing,
        /// The sender went away.
        Gone,
    }

    fn take_rgba(free: &Arc<Mutex<Vec<Vec<u8>>>>, bytes: usize) -> Vec<u8> {
        if let Ok(mut pool) = free.lock() {
            while let Some(mut v) = pool.pop() {
                if v.len() == bytes || v.capacity() >= bytes {
                    v.resize(bytes, 0);
                    return v;
                }
            }
        }
        vec![0u8; bytes]
    }

    fn return_rgba(free: &Arc<Mutex<Vec<Vec<u8>>>>, v: Vec<u8>) {
        if let Ok(mut pool) = free.lock() {
            if pool.len() < 3 {
                pool.push(v);
            }
        }
    }

    impl Native {
        pub fn open(sender: &str, free_bufs: Arc<Mutex<Vec<Vec<u8>>>>) -> Option<Self> {
            let name = sender.trim().to_string();
            let (tx, rx) = channel();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_in_thread = Arc::clone(&stop);
            let thread = std::thread::Builder::new()
                .name(format!("spout:{name}"))
                .spawn(move || {
                    let receiver =
                        spout2::dx::Receiver::new((!name.is_empty()).then_some(name.as_str()));
                    let mut receiver = match receiver {
                        Ok(r) => r,
                        Err(e) => {
                            log::warn!("spout: {e}");
                            return;
                        }
                    };
                    let (mut width, mut height) = (64u32, 64u32);
                    let mut was_connected = false;
                    let mut listed_at: Option<Instant> = None;
                    while !stop_in_thread.load(Ordering::Relaxed) {
                        if listed_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
                            listed_at = Some(Instant::now());
                            super::publish_senders(receiver.sender_list());
                        }
                        let bytes = (width as usize) * (height as usize) * 4;
                        let mut rgba = take_rgba(&free_bufs, bytes);
                        let connected = receiver
                            .receive_image(&mut rgba, width, height, false, false)
                            .unwrap_or(false);
                        if receiver.is_updated() {
                            let (w, h) = receiver.sender_size();
                            width = w.max(1);
                            height = h.max(1);
                            if let Ok(mut pool) = free_bufs.lock() {
                                pool.clear();
                            }
                            continue;
                        }
                        if connected && receiver.is_frame_new() {
                            to_rgba(&mut rgba, receiver.sender_format());
                            if tx
                                .send(Msg::Frame(Frame {
                                    width,
                                    height,
                                    rgba,
                                }))
                                .is_err()
                            {
                                return;
                            }
                        } else {
                            return_rgba(&free_bufs, rgba);
                            if was_connected && !connected && tx.send(Msg::Disconnected).is_err() {
                                return;
                            }
                        }
                        was_connected = connected;
                        std::thread::sleep(Duration::from_millis(if connected { 4 } else { 100 }));
                    }
                });
            match thread {
                Ok(thread) => Some(Self {
                    rx,
                    stop,
                    thread: Some(thread),
                }),
                Err(e) => {
                    log::warn!("spout: cannot start the receiver thread: {e}");
                    None
                }
            }
        }

        /// The newest frame since the last poll, nothing new, or the sender went away.
        pub fn poll(&mut self) -> Polled {
            let mut latest = Polled::Nothing;
            loop {
                match self.rx.try_recv() {
                    Ok(Msg::Frame(f)) => latest = Polled::Frame(f),
                    Ok(Msg::Disconnected) => latest = Polled::Gone,
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => return latest,
                }
            }
        }
    }

    impl Drop for Native {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle() {
        let mut r = SpoutReceiver::new("Resolume");
        assert_eq!(r.sender(), "Resolume");
        assert!(!r.is_connected());
        assert!(r.frame(0.0).is_none());
        assert!(r.is_live());
        r.push_frame(Frame::solid(2, 2, [1, 2, 3, 4]));
        assert!(r.is_connected());
        assert_eq!(r.frame(0.0).unwrap().pixel(0, 0), [1, 2, 3, 4]);
        let mut active = SpoutReceiver::new("");
        assert_eq!(active.sender(), "");
        assert!(active.frame(0.0).is_none());
    }

    #[test]
    fn published_senders_are_sorted_without_blanks_or_repeats() {
        publish_senders(vec![
            "unity-game".into(),
            " ".into(),
            "Resolume".into(),
            "unity-game".into(),
        ]);
        let listed = senders();
        // Another receiver's thread may publish meanwhile; when it has not, the list is ours.
        if listed.iter().any(|n| n == "unity-game") {
            assert_eq!(
                listed,
                vec!["Resolume".to_string(), "unity-game".to_string()]
            );
        }
    }

    #[test]
    fn bgra_senders_are_swapped_and_rgba_senders_are_not() {
        let mut px = [1, 2, 3, 4, 5, 6, 7, 8];
        to_rgba(&mut px, DXGI_FORMAT_R8G8B8A8_UNORM);
        assert_eq!(px, [1, 2, 3, 4, 5, 6, 7, 8]);
        to_rgba(&mut px, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB);
        assert_eq!(px, [1, 2, 3, 4, 5, 6, 7, 8]);
        to_rgba(&mut px, 87);
        assert_eq!(px, [3, 2, 1, 4, 7, 6, 5, 8]);
        to_rgba(&mut px, 0);
        assert_eq!(px, [1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
