//! Redirect protection for HTTP and RTSP camera streams.
//!
//! ffmpeg follows an RTSP redirect by itself and takes the password along, and it has no option
//! against it. So before ffmpeg is given a password lumap asks the camera once, without it,
//! what it has, and hands ffmpeg nothing when the answer points elsewhere. A camera that says so
//! only after the password is one ffmpeg still follows.
//!
//! Pure-Rust HTTP readers and the loopback HTTP proxy never follow `3xx` redirects either, and
//! report [`REDIRECT_REFUSED_MSG`] with the redacted target address so a person can inspect it.

use super::actioncam_connect;
use super::actioncam_wire::RtspConn;
use super::netcam::redact_url;
use super::netcam_wakeup::{parse_camera_url, resolve_socket_addr};
use std::time::{Duration, Instant};

/// Said whenever a camera redirects lumap to another address and the password is withheld.
pub const REDIRECT_REFUSED_MSG: &str =
    "The camera sent lumap to another address, so the password was not sent.";

/// Said of an RTSP camera that sends its caller elsewhere.
pub(super) const SENT_ON_MSG: &str =
    "The camera sent lumap to another address, so the password was not sent. lumap does not \
     follow it. Type the address of the picture itself";

/// Sanitizes a redirect `Location` header value by stripping control characters and redacting
/// userinfo in both full URLs (`scheme://...`) and scheme-relative URLs (`//user:pass@host/...`).
fn redact_location(location: Option<&str>) -> Option<String> {
    let safe: String = location
        .map(str::trim)
        .filter(|loc| !loc.is_empty())?
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if safe.is_empty() {
        return None;
    }
    if safe.contains("://") {
        Some(redact_url(&safe))
    } else if safe.starts_with("//") {
        let with_scheme = format!("http:{safe}");
        let redacted = redact_url(&with_scheme);
        Some(
            redacted
                .strip_prefix("http:")
                .unwrap_or(&redacted)
                .to_string(),
        )
    } else {
        Some(safe)
    }
}

/// Builds a redaction-safe redirect refusal message containing [`REDIRECT_REFUSED_MSG`], the
/// HTTP/RTSP status code, and (when present) the redacted `Location` address.
#[must_use]
pub(super) fn redirect_refused_message(status: u16, location: Option<&str>) -> String {
    match redact_location(location) {
        Some(target) => format!(
            "{REDIRECT_REFUSED_MSG} (HTTP {status} -> {target}) Show the address in the \
             camera's settings to check it."
        ),
        None => format!(
            "{REDIRECT_REFUSED_MSG} (HTTP {status}) Show the address in the camera's settings \
             to check it."
        ),
    }
}

/// How long the camera may take to connect, and to answer. One that does not answer is ffmpeg's
/// to wait for.
const PATIENCE: Duration = Duration::from_millis(1500);

/// Asks the camera at `url` whether its picture is there. The request holds no password.
///
/// # Errors
/// [`SENT_ON_MSG`] (with redacted `Location` when sent) when it points elsewhere. An `rtsps`
/// camera cannot be asked here.
pub(super) fn stays_there(url: &str) -> Result<(), String> {
    let target = parse_camera_url(url)?;
    if target.scheme != "rtsp" {
        return Ok(());
    }
    let Ok(addr) = resolve_socket_addr(&target.host, target.port, false) else {
        return Ok(());
    };
    let Ok(stream) = actioncam_connect::connect(addr, None, PATIENCE) else {
        return Ok(());
    };
    let mut conn = RtspConn::new(stream);
    let headers = [("Accept", "application/sdp")];
    match conn.ask("DESCRIBE", url, &headers, Instant::now() + PATIENCE) {
        Ok((head, _)) if (300..400).contains(&head.status) => {
            match redact_location(head.location.as_deref()) {
                Some(target) => Err(format!(
                    "{SENT_ON_MSG} (RTSP {} -> {target}). Show the address in the camera's \
                     settings to check it.",
                    head.status
                )),
                None => Err(format!(
                    "{SENT_ON_MSG} (RTSP {}). Show the address in the camera's settings to \
                     check it.",
                    head.status
                )),
            }
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_location_masks_full_and_scheme_relative_userinfo() {
        let full = redact_location(Some("https://admin:hunter2@192.0.2.5/live\r\n"));
        assert_eq!(full.as_deref(), Some("https://admin:***@192.0.2.5/live"));

        let rel = redact_location(Some("//admin:hunter2@192.0.2.5:8080/shot.jpg"));
        assert_eq!(rel.as_deref(), Some("//admin:***@192.0.2.5:8080/shot.jpg"));

        let path = redact_location(Some("/other/path"));
        assert_eq!(path.as_deref(), Some("/other/path"));

        assert_eq!(redact_location(Some("  \r\n ")), None);
        assert_eq!(redact_location(None), None);
    }
}
