//! An RTSP camera that sends its caller on to another address.
//!
//! ffmpeg follows such an answer by itself and takes the password along, and it has no option
//! against it. So before ffmpeg is given a password lumap asks the camera once, without it,
//! what it has, and hands ffmpeg nothing when the answer points elsewhere. A camera that says so
//! only after the password is one ffmpeg still follows.

use super::actioncam_connect;
use super::actioncam_wire::RtspConn;
use super::netcam_wakeup::{parse_camera_url, resolve_socket_addr};
use std::time::{Duration, Instant};

/// Said of a camera that sends its caller elsewhere.
pub(super) const SENT_ON_MSG: &str =
    "The camera sends lumap on to another address. lumap does not follow it, so that the \
     camera's password goes nowhere else. Type the address of the picture itself";

/// How long the camera may take to connect, and to answer. One that does not answer is ffmpeg's
/// to wait for.
const PATIENCE: Duration = Duration::from_millis(1500);

/// Asks the camera at `url` whether its picture is there. The request holds no password.
///
/// # Errors
/// [`SENT_ON_MSG`] when it points elsewhere. An `rtsps` camera cannot be asked here.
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
        Ok((head, _)) if (300..400).contains(&head.status) => Err(SENT_ON_MSG.to_string()),
        _ => Ok(()),
    }
}
