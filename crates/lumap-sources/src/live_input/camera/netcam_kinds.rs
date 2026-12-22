//! What a network camera's address says of the camera: whether it is reached over RTSP, whether it
//! gives a playlist, and whether its picture is where the camera says it is once woken.

use super::NetCamTarget;
use lumap_core::project::WifiCamProtocol;

/// Said of an address that gives a playlist: what is wrong with it, and what to give instead.
pub(super) const PLAYLIST_MSG: &str = "This address gives a playlist (HLS or DASH). A \
    playlist can send lumap to any other address, so lumap does not play one. In the camera's \
    own app or manual, look for its rtsp:// address, or its MJPEG address, and give lumap that \
    instead";
/// Said of a camera set to an RTSP kind whose address is a web address.
pub(super) const NOT_RTSP_MSG: &str = "This camera is set to a kind that is reached by an \
    rtsp:// address, and its address is not one. Give its rtsp:// address, or choose the kind \
    Auto for it";

/// True for an address `ffmpeg` reaches over RTSP.
pub(super) fn is_rtsp(url: &str) -> bool {
    let starts = |scheme: &str| {
        url.get(..scheme.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(scheme))
    };
    starts("rtsp://") || starts("rtsps://")
}

/// True for a web address whose file is a playlist by its name.
pub(super) fn names_a_playlist(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    !is_rtsp(url)
        && [".m3u8", ".m3u", ".mpd"]
            .iter()
            .any(|end| path.ends_with(end))
}

/// Whether the picture of a camera set up as `target` is where the camera says it is once woken.
pub(super) fn should_adopt_discovered_rtsp(target: &NetCamTarget) -> bool {
    if matches!(
        target.protocol,
        WifiCamProtocol::HttpMjpeg | WifiCamProtocol::HttpSnapshot
    ) {
        // Its picture is the web address it is set to.
        return false;
    }
    let lower = target.url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return true;
    }
    target.protocol == WifiCamProtocol::ViidureRtsp && url_has_root_path(&target.url)
}

fn url_has_root_path(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    match rest.find('/') {
        Some(idx) => rest[idx..] == *"/",
        None => true,
    }
}
