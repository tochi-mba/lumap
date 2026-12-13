//! Headless automation server, request queue, scheduled dark-hour previews, and ambient linter.

pub mod guard;
pub mod lint;
pub mod scheduled_preview;
pub mod warm;

use lumap_control::lab::{LabRequest, LabServer, Pending, Reply};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// The lab's folder: `%LOCALAPPDATA%\lumap\lab` (or the platform's data folder).
pub fn lab_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("lumap")
        .join("lab")
}

/// Headless lab automation core owning the optional HTTP [`LabServer`], request inbox, and
/// scheduled preview queue without any UI/egui dependency.
pub struct LabCore {
    /// Embedded HTTP lab control server when enabled.
    pub server: Option<LabServer>,
    /// Queued HTTP requests waiting to be serviced on the session tick.
    pub inbox: Vec<Pending>,
    /// Queued dark-hour scheduled previews (`POST /lab/preview/schedule`).
    pub scheduled_previews: scheduled_preview::ScheduledPreviewQueue,
    /// Scratch/state folder for lab artifacts and logs.
    pub dir: PathBuf,
    /// The cameras whose names lab answers hide, as last told to the server.
    pub cameras: Vec<(String, String)>,
    /// Wait window before returning `409` while the person at the editor is busy.
    pub busy_timeout: Duration,
}

impl Default for LabCore {
    fn default() -> Self {
        Self::new()
    }
}

impl LabCore {
    /// Creates an in-process headless lab core with no HTTP server bound.
    #[must_use]
    pub fn new() -> Self {
        Self {
            server: None,
            inbox: Vec::new(),
            scheduled_previews: scheduled_preview::ScheduledPreviewQueue::default(),
            dir: lab_dir(),
            cameras: Vec::new(),
            busy_timeout: guard::BUSY_WAIT,
        }
    }

    /// Binds an HTTP [`LabServer`] on `port` (`0` = any free port), installs an optional wake
    /// callback (for example to wake the UI event loop), and writes the session file in `dir`.
    pub fn attach_server_in(
        &mut self,
        port: u16,
        dir: PathBuf,
        waker: impl Fn() + Send + Sync + 'static,
    ) -> Result<String, String> {
        let server = LabServer::bind(port)?;
        server.set_waker(waker);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let session = server.write_session(&dir).map_err(|e| e.to_string())?;
        let url = format!("http://{}", server.addr());
        // The token stays in the session file; logs get shared in bug reports.
        log::info!("lab: {url} (token in {})", session.display());
        self.dir = dir;
        self.server = Some(server);
        Ok(url)
    }

    /// True when the local HTTP lab server is attached (`--lab`).
    #[must_use]
    pub fn has_server(&self) -> bool {
        self.server.is_some()
    }

    /// Submits a [`LabRequest`] directly in-process, returning the channel receiving its [`Reply`].
    pub fn submit(&mut self, request: LabRequest) -> Receiver<Reply> {
        let (pending, rx) = Pending::new(request);
        self.inbox.push(pending);
        rx
    }

    /// Drains incoming HTTP server requests and in-process inbox requests.
    pub fn drain_requests(&mut self) -> Vec<Pending> {
        let mut requests = Vec::new();
        if let Some(s) = &self.server {
            requests.extend(s.drain());
        }
        requests.append(&mut self.inbox);
        requests
    }

    /// Updates the camera list hidden in lab responses when it has changed.
    pub fn set_cameras(&mut self, listed: &[(String, String)]) {
        if self.cameras != listed {
            lumap_control::lab::alias::set_cameras(
                listed.iter().map(|(n, i)| (n.as_str(), i.as_str())),
            );
            self.cameras = listed.to_vec();
        }
    }
}
