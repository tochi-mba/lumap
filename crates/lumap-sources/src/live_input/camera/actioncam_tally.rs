//! What an action camera's one stream came to, for the log: how long it ran, what it carried,
//! and whether the camera still answered on its control channel near the end. A camera that ends
//! its picture by itself says nothing of why, and it cannot be asked again.

use super::actioncam_wire::{GpAnswer, GpReply, GP_GET_DEVICE_STATUS};
use std::fmt::Write;
use std::time::Instant;

/// A running count of one stream.
pub(super) struct Tally {
    began: Instant,
    last: Option<Instant>,
    bytes: u64,
    pictures: u64,
    /// When the camera last answered a status request, and the bytes it answered with.
    status: Option<(Instant, Vec<u8>)>,
    control_closed: Option<Instant>,
}

impl Tally {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            began: now,
            last: None,
            bytes: 0,
            pictures: 0,
            status: None,
            control_closed: None,
        }
    }

    pub(super) fn read(&mut self, bytes: usize) {
        self.bytes += bytes as u64;
        self.last = Some(Instant::now());
    }

    pub(super) fn picture(&mut self) {
        self.pictures += 1;
    }

    pub(super) fn heard(&mut self, replies: &[GpReply], now: Instant) {
        for reply in replies {
            if let (GP_GET_DEVICE_STATUS, GpAnswer::Ack(status)) = (reply.command, &reply.answer) {
                self.status = Some((now, status.clone()));
            }
        }
    }

    pub(super) fn control_closed(&mut self, now: Instant) {
        self.control_closed = Some(now);
    }

    /// The stream in one line. The status bytes are the camera's own sixteen (mode, recording,
    /// what the card holds): they name nobody.
    pub(super) fn line(&self, now: Instant) -> String {
        let since = |at: Instant| now.saturating_duration_since(at).as_secs_f64();
        let mut line = format!(
            "its picture ran {:.1} s: {} pictures in {} bytes, the last bytes {:.1} s ago",
            since(self.began),
            self.pictures,
            self.bytes,
            since(self.last.unwrap_or(self.began)),
        );
        match self.control_closed {
            Some(at) => {
                let _ = write!(line, "; its control channel closed {:.1} s ago", since(at));
            }
            None => line.push_str("; its control channel was still open"),
        }
        match &self.status {
            Some((at, status)) => {
                let _ = write!(line, ", last answering {:.1} s ago with ", since(*at));
                for byte in status {
                    let _ = write!(line, "{byte:02x}");
                }
            }
            None => line.push_str(" and never answered a status request"),
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_stream_that_ended_is_told_in_one_line() {
        let began = Instant::now();
        let at = |s: u64| began + Duration::from_secs(s);
        let mut tally = Tally::new(began);
        assert!(tally
            .line(at(4))
            .ends_with("still open and never answered a status request"));
        tally.read(1000);
        tally.read(24);
        tally.picture();
        let reply = |command, answer| GpReply { command, answer };
        tally.heard(
            &[
                reply(GP_GET_DEVICE_STATUS, GpAnswer::Ack(vec![0, 2, 0x80])),
                reply(0x0401, GpAnswer::Ack(vec![9])),
                reply(GP_GET_DEVICE_STATUS, GpAnswer::Nak(-1)),
            ],
            at(60),
        );
        let line = tally.line(at(62));
        assert!(
            line.starts_with("its picture ran 62.0 s: 1 pictures in 1024 bytes, "),
            "{line}"
        );
        assert!(
            line.ends_with("still open, last answering 2.0 s ago with 000280"),
            "{line}"
        );
        tally.control_closed(at(61));
        assert!(tally
            .line(at(62))
            .contains("its control channel closed 1.0 s ago, last answering"));
    }
}
