//! A bigger picture for the film, and the usual one for everybody else.
//!
//! lumap asks every camera for [`PREFERRED_SIZE`]: scans, maps and hand tracking are measured in
//! that picture's pixels. A film is cut to the projection, so it is better made from a bigger
//! picture where the camera has one. There is one stream for everybody, so while a camera is
//! opened at its film size ([`set_film_size`]) its stream gives the recorder the whole picture
//! ([`super::CameraStream::full`]) and everybody else the same picture brought down to the usual
//! size ([`reduce`]): a scan made before still fits, and nothing that watches the room notices.
//!
//! Which size that is comes from the camera's own list of what it can do ([`parse_dshow_sizes`],
//! [`best_film_size`]); whether this computer and this camera keep up with it is measured by whoever asks
//! for it.

use super::parse::{parse_size, strip_context};
use super::{lock, CaptureSettings, PREFERRED_SIZE};
use crate::Frame;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The bigger picture a film is made from: exactly one and a half times [`PREFERRED_SIZE`] each
/// way, so that it is brought down without a blur.
pub const FILM_SIZE: (u32, u32) = (1920, 1080);
/// The pictures a second a bigger size must offer to be worth it, and that are asked for with
/// it: many webcams offer it uncompressed as well, at a few pictures a second.
const FILM_FPS: u32 = 30;

/// One line of what a camera can do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offer {
    /// Its smallest picture in this format.
    pub least: (u32, u32),
    /// Its biggest.
    pub most: (u32, u32),
    /// The most pictures a second at the biggest.
    pub fps: f64,
}

impl Offer {
    fn has(&self, (w, h): (u32, u32)) -> bool {
        (self.least.0..=self.most.0).contains(&w) && (self.least.1..=self.most.1).contains(&h)
    }
}

/// What a camera can do, from the stderr of
/// `ffmpeg -list_options true -f dshow -i video=<name>`.
///
/// A line reads `vcodec=mjpeg  min s=1920x1080 fps=5 max s=1920x1080 fps=30`; an uncompressed
/// format has `pixel_format=` in place of `vcodec=`, and newer ffmpegs add the colours in
/// brackets. Anything else is passed over.
pub fn parse_dshow_sizes(stderr: &str) -> Vec<Offer> {
    stderr
        .lines()
        .filter_map(|raw| {
            let line = strip_context(raw).trim();
            let (_, rest) = line.split_once(" min ")?;
            let (least, most) = rest.split_once(" max ")?;
            let size = |part: &str| {
                let token = part.split_whitespace().find_map(|t| t.strip_prefix("s="))?;
                parse_size(token)
            };
            let fps = most
                .split_whitespace()
                .find_map(|t| t.strip_prefix("fps="))?
                .parse()
                .ok()?;
            Some(Offer {
                least: size(least)?,
                most: size(most)?,
                fps,
            })
        })
        .collect()
}

/// The size a film is made from: [`FILM_SIZE`] where the camera sends it often enough, `None`
/// for the usual one. A camera that does not offer the usual size either is left as it is: its
/// scans are measured in a picture of another size.
pub fn best_film_size(offers: &[Offer]) -> Option<(u32, u32)> {
    let usual = offers.iter().any(|o| o.has(PREFERRED_SIZE));
    // 29.97 is thirty as television counts it.
    let quick = |o: &&Offer| o.has(FILM_SIZE) && o.fps >= f64::from(FILM_FPS) - 0.1;
    let mut big = offers.iter().filter(quick).peekable();
    (usual && big.peek().is_some()).then_some(FILM_SIZE)
}

/// The cameras to be opened at a film size, by name.
fn table() -> &'static Mutex<HashMap<String, (u32, u32)>> {
    static SIZES: OnceLock<Mutex<HashMap<String, (u32, u32)>>> = OnceLock::new();
    SIZES.get_or_init(Mutex::default)
}

/// Sets the size `device` is asked for the next time it is opened; `None` is the usual one. A
/// stream that runs keeps the size it has.
pub fn set_film_size(device: &str, size: Option<(u32, u32)>) {
    let mut table = lock(table());
    match size {
        Some(size) => {
            table.insert(device.to_string(), size);
        }
        None => {
            table.remove(device);
        }
    }
}

/// How to open `device` when its caller leaves the size open: the film's size, if one is set.
pub(super) fn film_settings(device: &str, asked: &CaptureSettings) -> Option<CaptureSettings> {
    if asked.size.is_some() {
        return None;
    }
    lock(table()).get(device).map(|size| CaptureSettings {
        size: Some(*size),
        fps: Some(FILM_FPS),
    })
}

/// `frame` brought down to [`PREFERRED_SIZE`], each pixel the mean of the area it covers. `None`
/// for a picture of any size but [`FILM_SIZE`], which is what the camera would have sent anyway.
pub(super) fn reduce(frame: &Arc<Frame>) -> Option<Frame> {
    if (frame.width, frame.height) != FILM_SIZE || !frame.is_consistent() {
        return None;
    }
    let frame = Arc::clone(frame);
    let stride = frame.width as usize * 4;
    // Three pixels become two: the first covers the first whole and half the second.
    let covers = |at: u32| {
        let block = (at / 2 * 3) as usize;
        if at.is_multiple_of(2) {
            [(block, 2u32), (block + 1, 1)]
        } else {
            [(block + 1, 1u32), (block + 2, 2)]
        }
    };
    let (w, h) = PREFERRED_SIZE;
    Some(Frame::from_fn_shared(w, h, move |x, y| {
        let mut sum = [0u32; 3];
        for (sy, down) in covers(y) {
            for (sx, across) in covers(x) {
                let i = sy * stride + sx * 4;
                for (total, v) in sum.iter_mut().zip(&frame.rgba[i..i + 3]) {
                    *total += u32::from(*v) * down * across;
                }
            }
        }
        let [r, g, b] = sum.map(|total| ((total + 4) / 9) as u8);
        [r, g, b, 255]
    }))
}

/// `crop` of a picture of the usual size, in the pixels of one of [`FILM_SIZE`].
pub(super) fn enlarge(crop: [u32; 4]) -> [u32; 4] {
    crop.map(|v| v * FILM_SIZE.0 / PREFERRED_SIZE.0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A webcam that has 1080p both ways: slow uncompressed, quick as MJPEG.
    const WEBCAM: &str = "\
[dshow @ 000001f2] DirectShow video device options (from video devices)
[dshow @ 000001f2]  Pin \"Capture\" (alternative pin name \"0\")
[dshow @ 000001f2]   pixel_format=yuyv422  min s=640x480 fps=5 max s=640x480 fps=30
[dshow @ 000001f2]   pixel_format=yuyv422  min s=1280x720 fps=5 max s=1280x720 fps=10
[dshow @ 000001f2]   pixel_format=yuyv422  min s=1920x1080 fps=5 max s=1920x1080 fps=5
[dshow @ 000001f2]   vcodec=mjpeg  min s=1280x720 fps=5 max s=1280x720 fps=30
[dshow @ 000001f2]   vcodec=mjpeg  min s=1280x720 fps=5 max s=1280x720 fps=30 (pc, bt470bg/bt709/unknown, center)
[dshow @ 000001f2]   vcodec=mjpeg  min s=1920x1080 fps=5 max s=1920x1080 fps=30
video=Webcam: Immediate exit requested
";

    #[test]
    fn a_cameras_list_of_what_it_can_do_becomes_the_right_choice() {
        let offers = parse_dshow_sizes(WEBCAM);
        assert_eq!(offers.len(), 6, "{offers:?}");
        assert_eq!(offers[5].most, (1920, 1080));
        assert_eq!(best_film_size(&offers), Some((1920, 1080)));
        // Without its MJPEG line it has 1080p at five pictures a second: the usual size.
        let slow = WEBCAM.replace(
            "vcodec=mjpeg  min s=1920x1080",
            "vcodec=mjpeg  min s=800x600",
        );
        let slow = slow.replace("max s=1920x1080 fps=30", "max s=800x600 fps=30");
        assert_eq!(best_film_size(&parse_dshow_sizes(&slow)), None);
        // A phone's virtual camera gives a range, and television's thirty.
        let phone = "[dshow @ 1]   pixel_format=nv12  min s=640x360 fps=29.97 max s=1920x1080 \
                     fps=29.97";
        assert_eq!(
            best_film_size(&parse_dshow_sizes(phone)),
            Some((1920, 1080))
        );
        // Only 1080p: its scans are in that picture's pixels already, so nothing changes.
        let only = "[dshow @ 1]   vcodec=mjpeg  min s=1920x1080 fps=30 max s=1920x1080 fps=30";
        assert_eq!(best_film_size(&parse_dshow_sizes(only)), None);
        assert_eq!(
            best_film_size(&parse_dshow_sizes("Could not find video device")),
            None
        );
        assert_eq!(best_film_size(&[]), None);
    }

    #[test]
    fn a_bigger_picture_is_brought_down_by_what_each_pixel_covers() {
        // Left half dark, right half light, with the edge in the middle of a block.
        let big = Arc::new(Frame::from_fn(1920, 1080, |x, _| {
            if x < 961 {
                [30, 60, 90, 255]
            } else {
                [120, 150, 180, 255]
            }
        }));
        let small = reduce(&big).unwrap();
        assert_eq!((small.width, small.height), PREFERRED_SIZE);
        assert_eq!(small.pixel(0, 0), [30, 60, 90, 255]);
        assert_eq!(small.pixel(1279, 719), [120, 150, 180, 255]);
        // Pixel 640 covers 960 whole (dark) and half of 961 (light): two thirds and one third.
        assert_eq!(small.pixel(640, 300), [60, 90, 120, 255]);
        // Any other size is left alone.
        assert!(reduce(&Arc::new(Frame::solid(1280, 720, [1, 2, 3, 255]))).is_none());
        assert_eq!(enlarge([388, 0, 892, 720]), [582, 0, 1338, 1080]);
    }
}
