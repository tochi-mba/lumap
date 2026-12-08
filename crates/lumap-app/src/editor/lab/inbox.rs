//! [`LabInbox`]: lab requests submitted in-process, from any thread, routed as the HTTP
//! server routes them.

use eframe::egui;
use lumap_control::lab::{Dispatch, Pending, Reply};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// What an inbox shares with its core.
#[derive(Default)]
pub(super) struct InboxShared {
    /// Repaints the editor when a request arrives, once the core has seen a frame.
    pub(super) waker: Option<egui::Context>,
    /// When the core last took requests, for `GET /lab/ping`.
    pub(super) drained: Option<Instant>,
}

/// Submits lab requests in-process, from any thread. Clone it freely.
#[derive(Clone)]
pub struct LabInbox {
    pub(super) tx: Sender<Pending>,
    pub(super) shared: Arc<Mutex<InboxShared>>,
}

impl LabInbox {
    /// Asks the lab, as `METHOD path` with a JSON (or empty) body would over HTTP, and returns
    /// where the reply arrives: at once for a refused request or `GET /lab/ping`, else once the
    /// editor has answered it, in this frame or a later one. [`Reply::to_wire`] gives the very
    /// bytes `lumap --lab` would send, a PNG's included. The receiver is closed without a
    /// reply when the app drops the request.
    pub fn submit(&self, method: &str, path: &str, body: &[u8]) -> Receiver<Reply> {
        let shared = || self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        match lumap_control::lab::dispatch(method, path, body) {
            Err((status, message)) => Pending::answered(Reply::Error(status, message)),
            Ok(Dispatch::Ping) => {
                Pending::answered(Reply::Json(lumap_control::lab::ping(shared().drained)))
            }
            Ok(Dispatch::App(request)) => {
                let (pending, answer) = Pending::new(request);
                let _ = self.tx.send(pending);
                if let Some(ctx) = &shared().waker {
                    ctx.request_repaint();
                }
                answer
            }
        }
    }
}
