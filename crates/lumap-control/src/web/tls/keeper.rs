//! Keeps the secure door open while the remote runs, without holding up whoever asks: the
//! certificate is read or made on a thread, and the door opens (or changes to the new
//! certificate, on the same port and without dropping a phone) when it is ready. Until then,
//! and when any of it fails, there is no door and the links stay plain http.

use super::{cert, SecureDoor};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

type Made = Result<Arc<rustls::ServerConfig>, String>;

/// What the door is kept with.
pub(in crate::web) struct DoorKeeper {
    dir: PathBuf,
    port: u16,
    /// The addresses the last certificate was asked for.
    named: Option<Vec<String>>,
    making: Option<Receiver<Made>>,
}

impl DoorKeeper {
    /// A keeper of the certificate in `dir` and a door on `port`, or on a free port when that
    /// one is taken.
    pub(in crate::web) fn new(dir: PathBuf, port: u16) -> Self {
        Self {
            dir,
            port,
            named: None,
            making: None,
        }
    }

    /// Asks for a certificate when `names` holds an address the last one was not asked for, and
    /// opens `door` (or hands it the new certificate) once one is ready. Never waits. True when
    /// the door has just opened. A failure is logged once and tried again only with new names.
    pub(in crate::web) fn poll(
        &mut self,
        names: &[String],
        door: &mut Option<SecureDoor>,
        relay_port: u16,
    ) -> bool {
        let Some(rx) = &self.making else {
            let covered = self
                .named
                .as_ref()
                .is_some_and(|had| names.iter().all(|n| had.contains(n)));
            if !covered {
                self.named = Some(names.to_vec());
                self.making = self.make(names.to_vec());
            }
            return false;
        };
        let made = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("making the certificate failed".into()),
            Ok(made) => made,
        };
        self.making = None;
        let opened = made.and_then(|config| {
            if let Some(open) = door.as_ref().filter(|d| d.is_open()) {
                open.set_config(config);
                return Ok(None);
            }
            SecureDoor::open_with(self.port, Arc::clone(&config), relay_port)
                .or_else(|_| SecureDoor::open_with(0, config, relay_port))
                .map(Some)
        });
        match opened {
            Ok(Some(opened)) => {
                *door = Some(opened);
                true
            }
            Ok(None) => false,
            Err(e) => {
                log::warn!("phone remote: no https, the links stay plain http: {e}");
                false
            }
        }
    }

    fn make(&self, names: Vec<String>) -> Option<Receiver<Made>> {
        let (tx, rx) = channel();
        let dir = self.dir.clone();
        std::thread::Builder::new()
            .name("lumap-remote-cert".into())
            .spawn(move || {
                let made = cert::load_or_make(&dir, &names, crate::web::unix_secs())
                    .and_then(|(cert, _)| super::server_config(&cert));
                let _ = tx.send(made);
            })
            .map_err(|e| log::warn!("phone remote: no https: {e}"))
            .ok()
            .map(|_| rx)
    }
}
