//! Which running streams the camera hub watches.
//!
//! A camera runs one stream however many things show it ([`super::shared`]): the camera hub,
//! and through it the recorder and the vision worker, and camera content on a surface. The hub
//! watches its streams for a picture that freezes or stops ([`crate::camera_hub::frozen`]), with
//! its own pauses and its own rule for cameras that must never be opened afresh. So that one
//! stream never has two watches stopping it on two clocks, the hub holds a [`Watch`] on each
//! stream it keeps, and camera content leaves a stream it finds [`by_hub`] to the hub.

use super::{lock, CameraStream};
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// Every stream a [`Watch`] is held on, once for each watch.
fn watched() -> &'static Mutex<Vec<Weak<dyn CameraStream>>> {
    static WATCHED: OnceLock<Mutex<Vec<Weak<dyn CameraStream>>>> = OnceLock::new();
    WATCHED.get_or_init(Mutex::default)
}

/// The camera hub watching one stream, for as long as this is held. The stream is kept alive
/// with it, so no other stream can take its place in memory and be taken for it.
pub(crate) struct Watch {
    stream: Arc<dyn CameraStream>,
}

impl Watch {
    /// Watches `stream` until the watch is dropped.
    pub(crate) fn new(stream: &Arc<dyn CameraStream>) -> Self {
        lock(watched()).push(Arc::downgrade(stream));
        Self {
            stream: Arc::clone(stream),
        }
    }

    /// True when this is the watch on `stream`.
    pub(crate) fn on(&self, stream: &Arc<dyn CameraStream>) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.stream), Arc::as_ptr(stream))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut all = lock(watched());
        let mine = Arc::as_ptr(&self.stream);
        if let Some(at) = all.iter().position(|w| std::ptr::addr_eq(w.as_ptr(), mine)) {
            all.swap_remove(at);
        }
    }
}

/// True while the camera hub watches `stream`: whatever else shows it then leaves a stream that
/// freezes or goes quiet to the hub.
pub(crate) fn by_hub(stream: &Arc<dyn CameraStream>) -> bool {
    let mine = Arc::as_ptr(stream);
    lock(watched())
        .iter()
        .any(|w| std::ptr::addr_eq(w.as_ptr(), mine))
}
