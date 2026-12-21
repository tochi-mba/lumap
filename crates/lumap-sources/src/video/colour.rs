//! What ffmpeg is asked to do with a film's colours, size and rate, and which decoder reads it.

use super::probe::{Tools, VideoInfo};
use std::path::Path;

/// The light of white in an HDR film (ITU-R BT.2408), in candela per square metre. It lands
/// near full white on the wall; ffmpeg's usual 100 with a curve made for screens that go
/// brighter leaves it at about half the projector's light.
const HDR_WHITE: u32 = 203;

/// The `-vf` filters: the exact rate, the size, and the colours turned to sRGB RGBA.
pub(super) fn filter_chain(tools: &Tools, info: &VideoInfo, size: (u32, u32)) -> String {
    let fps = info.fps_filter();
    let (w, h) = size;
    if let Some(hdr) = info.hdr {
        if tools.supports_tonemap() {
            // `mobius` leaves everything up to 0.8 of white as it is and rolls the highlights
            // off above it; `peak` is the brightest it makes room for, 5 times white (about
            // 1000 candela), said outright so it does not change from one film to the next.
            return format!(
                "{fps},zscale=w={w}:h={h}:tin={}:min={}:pin={}:t=linear:npl={HDR_WHITE},\
                 format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=mobius:param=0.8:desat=0:peak=5,\
                 zscale=t=bt709:m=bt709:r=tv,format=rgba",
                hdr.transfer.as_str(),
                hdr.matrix,
                hdr.primaries
            );
        }
    } else if info.untagged_hd {
        return format!("{fps},scale={w}:{h}:in_color_matrix=bt709");
    }
    format!("{fps},scale={w}:{h}")
}

/// The decoder to ask for by name, when ffmpeg's own choice would lose something: the
/// transparency of a VP8 or VP9 film.
pub(super) fn decoder(tools: &Tools, info: &VideoInfo) -> Option<&'static str> {
    info.clear_vpx
        .filter(|_| tools.supports_clear_vpx())
        .map(super::ClearVpx::decoder)
}

/// What a person is told when this ffmpeg cannot show the film as it was made.
pub(super) fn warning(tools: &Tools, path: &Path, info: &VideoInfo) -> Option<String> {
    let why = if info.hdr.is_some() && !tools.supports_tonemap() {
        "HDR film: colours may look pale"
    } else if info.clear_vpx.is_some() && !tools.supports_clear_vpx() {
        "This film is see-through in places, but this ffmpeg shows those places solid"
    } else {
        return None;
    };
    log::warn!("{}: {why}", path.display());
    Some(why.into())
}
