//! Spout receiver.
//!
//! Spout shares DirectX textures between Windows applications (Resolume, `TouchDesigner`, OBS,
//! Unity and most VJ tools send it). On Windows this module drives the vendored Spout2 SDK
//! through the `spout2` crate's DirectX 11 receiver, which owns its own D3D11 device and hands
//! back CPU pixels, so no `unsafe` code and no graphics interop is needed here; the frame then
//! takes the same path as every other source. On other platforms, and in tests, the receiver
//! is a stub that never connects but keeps the same lifecycle, so the rest of the app behaves
//! identically everywhere.

use super::newest::Newest;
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

/// What the receiver thread leaves for the app.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows receiver thread makes these")
)]
enum Handoff {
    /// A new frame from the sender.
    Frame(Frame),
    /// The sender went away.
    Gone,
}

/// Spare pixel buffers kept for the receiver thread to fill, so a steady stream reuses memory.
const SPARE_BUFFERS: usize = 3;

/// Where the receiver thread leaves frames for the app: one at most, the newest, however long
/// the app goes without polling (it skips content during a scan, an align or a put-back).
/// Platform-neutral so every platform's tests drive it; only the Windows thread fills it.
#[derive(Default)]
struct Mailbox {
    newest: Newest<Handoff>,
    spares: Mutex<Vec<Vec<u8>>>,
}

impl Mailbox {
    /// Leaves `handoff` for the app; an unread frame it replaces gives its pixels to the spares.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "only the Windows receiver thread leaves frames")
    )]
    fn leave(&self, handoff: Handoff) {
        if let Some(Handoff::Frame(old)) = self.newest.put(handoff) {
            self.give_back(old.rgba);
        }
    }

    /// The newest frame or word that the sender went away, if anything came since last time.
    fn take(&self) -> Option<Handoff> {
        self.newest.take()
    }

    /// A buffer of `bytes` bytes for the next frame, reusing a spare when one is big enough.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "only the Windows receiver thread fills buffers")
    )]
    fn spare(&self, bytes: usize) -> Vec<u8> {
        let mut spares = self.spares.lock().unwrap_or_else(PoisonError::into_inner);
        while let Some(mut v) = spares.pop() {
            if v.capacity() >= bytes {
                v.resize(bytes, 0);
                return v;
            }
        }
        vec![0u8; bytes]
    }

    /// Keeps `rgba` as a spare, up to [`SPARE_BUFFERS`] of them.
    fn give_back(&self, rgba: Vec<u8>) {
        let mut spares = self.spares.lock().unwrap_or_else(PoisonError::into_inner);
        if spares.len() < SPARE_BUFFERS {
            spares.push(rgba);
        }
    }

    /// Drops the spares: the sender changed size and they no longer fit.
    #[cfg_attr(
        not(windows),
        allow(
            dead_code,
            reason = "only the Windows receiver thread sees a sender change size"
        )
    )]
    fn forget_spares(&self) {
        self.spares
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Receives frames from a named Spout sender.
pub struct SpoutReceiver {
    sender: String,
    connected: bool,
    last: Option<Arc<Frame>>,
    mailbox: Arc<Mailbox>,
    #[cfg(windows)]
    native: Option<native::Native>,
}

impl SpoutReceiver {
    /// Creates a receiver for `sender`; empty means "the active sender".
    pub fn new(sender: &str) -> Self {
        let mailbox = Arc::new(Mailbox::default());
        Self {
            sender: sender.to_string(),
            connected: false,
            last: None,
            #[cfg(windows)]
            native: native::Native::open(sender, Arc::clone(&mailbox)),
            mailbox,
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
        if let Some(prev) = self.last.replace(Arc::new(frame)) {
            if let Ok(raw) = Arc::try_unwrap(prev) {
                self.mailbox.give_back(raw.rgba);
            }
        }
    }

    /// Takes what the receiver thread left since the last poll: one frame at most.
    fn poll_mailbox(&mut self) {
        match self.mailbox.take() {
            Some(Handoff::Frame(frame)) => self.push_frame(frame),
            Some(Handoff::Gone) => self.connected = false,
            None => {}
        }
    }
}

impl FrameSource for SpoutReceiver {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        self.poll_mailbox();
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
                // An unread frame from the old sender is not shown for the new one.
                self.mailbox = Arc::new(Mailbox::default());
                #[cfg(windows)]
                {
                    // The old thread stops before the new one opens its own receiver.
                    self.native = None;
                    self.native = native::Native::open(&self.sender, Arc::clone(&self.mailbox));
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
    //! owns it from creation to drop, and leaves frames for the app in the [`Mailbox`], which
    //! keeps only the newest.
    use super::{to_rgba, Frame, Handoff, Mailbox};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    pub struct Native {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl Native {
        pub fn open(sender: &str, mailbox: Arc<Mailbox>) -> Option<Self> {
            let name = sender.trim().to_string();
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
                        let mut rgba = mailbox.spare(bytes);
                        let connected = receiver
                            .receive_image(&mut rgba, width, height, false, false)
                            .unwrap_or(false);
                        if receiver.is_updated() {
                            let (w, h) = receiver.sender_size();
                            width = w.max(1);
                            height = h.max(1);
                            mailbox.forget_spares();
                            continue;
                        }
                        if connected && receiver.is_frame_new() {
                            to_rgba(&mut rgba, receiver.sender_format());
                            mailbox.leave(Handoff::Frame(Frame {
                                width,
                                height,
                                rgba,
                            }));
                        } else {
                            mailbox.give_back(rgba);
                            if was_connected && !connected {
                                mailbox.leave(Handoff::Gone);
                            }
                        }
                        was_connected = connected;
                        std::thread::sleep(Duration::from_millis(if connected { 4 } else { 100 }));
                    }
                });
            match thread {
                Ok(thread) => Some(Self {
                    stop,
                    thread: Some(thread),
                }),
                Err(e) => {
                    log::warn!("spout: cannot start the receiver thread: {e}");
                    None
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
    fn a_thousand_unread_frames_hold_one_and_the_app_gets_the_newest() {
        let mut r = SpoutReceiver::new("Resolume");
        let mailbox = Arc::clone(&r.mailbox);
        // The receiver thread keeps making frames while the app does not poll (a scan).
        std::thread::spawn(move || {
            for n in 1..=1000u32 {
                mailbox.leave(Handoff::Frame(Frame::solid(n, 1, [0, 0, 0, 255])));
            }
        })
        .join()
        .unwrap();
        let held = r.mailbox.take();
        let Some(Handoff::Frame(newest)) = held else {
            panic!("the newest frame should wait for the app");
        };
        assert_eq!(newest.width, 1000, "the newest frame, not the oldest");
        assert!(r.mailbox.take().is_none(), "one frame was held, not 1000");
        // On Windows a real receiver thread may be borrowing a spare meanwhile, so only the
        // bound is checked here; the reuse itself is the next test's.
        let spares = r.mailbox.spares.lock().unwrap().len();
        assert!(spares <= SPARE_BUFFERS, "the spares stay bounded too");
        r.mailbox.leave(Handoff::Frame(newest));
        assert_eq!(r.frame(0.0).unwrap().width, 1000);
        assert!(r.is_connected());
        assert!(r.standby().is_none());
    }

    #[test]
    fn a_sender_that_goes_away_keeps_its_last_frame_and_retries() {
        let mut r = SpoutReceiver::new("Resolume");
        r.mailbox
            .leave(Handoff::Frame(Frame::solid(2, 2, [9, 8, 7, 255])));
        assert_eq!(r.frame(0.0).unwrap().pixel(0, 0), [9, 8, 7, 255]);
        r.mailbox
            .leave(Handoff::Frame(Frame::solid(2, 2, [1, 1, 1, 255])));
        r.mailbox.leave(Handoff::Gone);
        assert_eq!(r.frame(0.0).unwrap().pixel(0, 0), [9, 8, 7, 255]);
        assert!(!r.is_connected());
        assert!(matches!(r.standby(), Some(crate::Standby::Retrying(_))));
        assert!(r.mailbox.take().is_none());
    }

    #[test]
    fn spares_are_reused_when_big_enough_and_dropped_on_a_new_size() {
        let mailbox = Mailbox::default();
        let mut big = mailbox.spare(64);
        assert_eq!(big.len(), 64);
        big[0] = 5;
        let at = big.as_ptr();
        mailbox.give_back(big);
        let again = mailbox.spare(16);
        assert_eq!(again.len(), 16);
        assert_eq!(again.as_ptr(), at, "a big enough spare is reused");
        for _ in 0..5 {
            mailbox.give_back(vec![0; 4]);
        }
        assert_eq!(mailbox.spares.lock().unwrap().len(), SPARE_BUFFERS);
        assert_eq!(
            mailbox.spare(8).len(),
            8,
            "too small spares are passed over"
        );
        mailbox.give_back(vec![0; 4]);
        mailbox.forget_spares();
        assert!(mailbox.spares.lock().unwrap().is_empty());
    }

    #[test]
    fn a_new_sender_does_not_show_an_unread_frame_of_the_old_one() {
        let mut r = SpoutReceiver::new("Resolume");
        r.mailbox
            .leave(Handoff::Frame(Frame::solid(2, 2, [1, 2, 3, 255])));
        r.configure(&lumap_core::project::SourceKind::Spout {
            sender: "OBS".into(),
        });
        assert_eq!(r.sender(), "OBS");
        assert!(r.frame(0.0).is_none());
        assert!(matches!(r.standby(), Some(crate::Standby::Starting)));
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
