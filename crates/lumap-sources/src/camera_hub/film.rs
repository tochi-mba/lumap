//! What a film asks of a camera beyond its picture: which bigger picture it can send, to be
//! opened again at another size, and the settings window its driver brings.

use super::frozen::Stuck;
use super::CameraHub;
use crate::live_input::camera::{best_film_size, gives_picture_once, set_film_size};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

/// What a stream stopped to be opened at another size says of itself.
pub const RESIZED: &str = "the camera is starting again with another picture size";

impl CameraHub {
    /// Asks, on a thread, for the size a film is best made from through `device`: `None` for the
    /// usual one. The answer comes once, or never when the camera does not say what it can do.
    pub fn ask_film_size(&self, device: &str) -> Receiver<Option<(u32, u32)>> {
        let (tell, told) = channel();
        let (backend, device) = (Arc::clone(&self.backend), device.to_string());
        // A thread that does not start drops `tell`, which reads as no answer.
        let _ = std::thread::Builder::new()
            .name("lumap-camera-sizes".into())
            .spawn(move || {
                let offers = backend.offers(&device);
                if !offers.is_empty() {
                    let _ = tell.send(best_film_size(&offers));
                }
            });
        told
    }

    /// Opens `device` at `size` from now on (`None` is the usual one). A stream that runs at
    /// another size is stopped and opened again at once: everybody who uses the camera waits for
    /// its next picture. Never done to a camera that gives its picture once. False when nothing
    /// had to be opened again.
    pub fn set_film_size(&mut self, device: &str, size: Option<(u32, u32)>) -> bool {
        if gives_picture_once(device) {
            return false;
        }
        set_film_size(device, size);
        let Some(w) = self.wanted.iter_mut().find(|w| w.camera.device() == device) else {
            return false;
        };
        if !w.camera.stream().is_some_and(|s| s.error().is_none()) {
            return false;
        }
        w.camera.stop(RESIZED);
        w.stuck = Stuck::default();
        true
    }

    /// Opens the settings window of `device`'s own driver, beside lumap. False when it has none
    /// that lumap can open.
    pub fn open_settings_window(&self, device: &str) -> bool {
        let Some(mut command) = self.backend.settings_window(device) else {
            return false;
        };
        command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        // Waited for on a thread: it stays for as long as the person has the window open.
        std::thread::Builder::new()
            .name("lumap-camera-window".into())
            .spawn(move || {
                if let Err(e) = command.status() {
                    log::warn!("the camera's settings window did not open: {e}");
                }
            })
            .is_ok()
    }

    /// Whether [`CameraHub::open_settings_window`] has a window to open for `device`.
    #[must_use]
    pub fn has_settings_window(&self, device: &str) -> bool {
        self.backend.settings_window(device).is_some()
    }
}
