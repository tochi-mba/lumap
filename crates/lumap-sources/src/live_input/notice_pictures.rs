//! The picture a notification carries: a message's photo or GIF.
//!
//! A Windows toast names its pictures in its XML: `<image placement="hero" src=...>` for the big
//! one (Phone Link puts a message's picture there, as a `file:///` path inside its own package
//! folder), plain `<image src=...>` for inline ones, and `placement="appLogoOverride"` for the
//! app's or the contact's small round logo, which is left out: it is no part of the message.
//! The file may still be empty when the toast arrives (the phone is still sending it), so it
//! is waited for, on a thread of its own, until it is whole and stops growing, for at most
//! [`WAIT`]. Then it is decoded (PNG, JPEG or GIF, every frame), no longer side than
//! [`LONGEST`] and no more than [`BUDGET`] bytes of pixels. Nothing about it is ever logged.
//!
//! The files are reached through [`Files`], so tests use a fake and never the disk.

use super::notice_colour::{self, Character};
use crate::sequence::Clip;
use crate::Frame;
use image::ImageDecoder;
use std::io::Cursor;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The longest side of a decoded picture, in pixels.
pub const LONGEST: u32 = 512;
/// The most bytes of pixels one picture keeps, all its frames together.
pub const BUDGET: usize = 8 << 20;
/// The most frames one animated picture keeps.
pub const MOST_FRAMES: usize = 150;
/// The largest file read.
pub const FILE_MOST: u64 = 24 << 20;
/// The widest or tallest picture decoded at all (anything larger is refused unread).
const DECODE_MOST: u32 = 8192;
/// How long a notification waits for its picture's file to be written.
pub const WAIT: Duration = Duration::from_secs(10);
/// How often the file is looked at while it is waited for.
pub const STEP: Duration = Duration::from_millis(250);

/// The tallest a picture is ever drawn: the notifications band's whole height. Its drawing
/// copy is made this tall at most (and never enlarged), so a picture is drawn at about its own
/// size rather than blown up from a small thumbnail.
pub const THUMB: u32 = crate::banner::HEIGHT;
/// The widest a picture's drawing copy is, times [`THUMB`]: a wider one is fitted whole, a
/// little shorter, never cropped.
pub const THUMB_WIDE: u32 = 3;

/// A decoded picture: one frame, or a GIF's frames with their timing; its drawing copy for the
/// band and what its colours are like, both made with it (off the frame thread). Cheap to clone.
#[derive(Debug, Clone)]
pub struct Picture(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    clip: Clip,
    thumb: Clip,
    character: Character,
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Picture {}

impl Picture {
    /// Its frames and their timing.
    #[must_use]
    pub fn clip(&self) -> &Clip {
        &self.0.clip
    }

    /// Its drawing copy: its whole picture in its own shape, at most [`THUMB`] tall and
    /// [`THUMB_WIDE`] times that wide, in its true colours with a gentle contrast lift for a grey
    /// wall (see [`notice_colour::lift`]). Same timing. The banner draws it smoothly at the
    /// size it is shown and rounds its corners as it does.
    #[must_use]
    pub fn thumb(&self) -> &Clip {
        &self.0.thumb
    }

    /// Its drawing copy's size in pixels.
    #[must_use]
    pub fn thumb_size(&self) -> (u32, u32) {
        self.thumb()
            .frames
            .first()
            .map_or((1, 1), |f| (f.width.max(1), f.height.max(1)))
    }

    /// What its colours are like: its palette, accent and edge, for its frame.
    #[must_use]
    pub fn character(&self) -> &Character {
        &self.0.character
    }

    /// Its size in pixels (every frame's).
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        self.clip()
            .frames
            .first()
            .map_or((1, 1), |f| (f.width.max(1), f.height.max(1)))
    }

    /// Whether it moves.
    #[must_use]
    pub fn animated(&self) -> bool {
        self.clip().frames.len() > 1
    }

    /// A picture from frames already decoded, its drawing copy and character made from them.
    #[must_use]
    pub fn from_clip(clip: Clip) -> Self {
        let thumb = thumbnail(&clip);
        let character = thumb.frames.first().map_or_else(
            || notice_colour::palette(&[], 1, 1),
            |f| notice_colour::palette(&f.rgba, f.width, f.height),
        );
        Self(Arc::new(Inner {
            clip,
            thumb,
            character,
        }))
    }
}

/// The drawing copy's size for a picture `w` by `h`: its own shape, no taller than [`THUMB`],
/// no wider than [`THUMB_WIDE`] times that, never larger than it is.
fn thumb_size(w: u32, h: u32) -> (u32, u32) {
    let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let k = (f64::from(THUMB) / h)
        .min(f64::from(THUMB * THUMB_WIDE) / w)
        .min(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let size = (
        ((w * k).round() as u32).max(1),
        ((h * k).round() as u32).max(1),
    );
    size
}

/// See [`Picture::thumb`]. Every frame's lift is about the first frame's mean lightness, so a
/// GIF does not flicker.
fn thumbnail(clip: &Clip) -> Clip {
    let mut frames: Vec<Frame> = clip.frames.iter().map(|f| thumb_frame(f)).collect();
    let mean = frames
        .first()
        .map_or(0.5, |f| notice_colour::mean_lightness(&f.rgba));
    for f in &mut frames {
        notice_colour::lift(&mut f.rgba, mean);
    }
    Clip {
        frames: frames.into_iter().map(Arc::new).collect(),
        starts: clip.starts.clone(),
        duration: clip.duration,
    }
}

fn thumb_frame(f: &Frame) -> Frame {
    let (tw, th) = thumb_size(f.width, f.height);
    if (tw, th) == (f.width, f.height) {
        return f.clone();
    }
    let Some(img) = image::RgbaImage::from_raw(f.width, f.height, f.rgba.clone()) else {
        return Frame::solid(tw, th, [0; 4]);
    };
    let small = image::imageops::resize(&img, tw, th, image::imageops::FilterType::Triangle);
    Frame {
        width: tw,
        height: th,
        rgba: small.into_raw(),
    }
}

/// Decodes a PNG, JPEG or GIF; `None` for anything else, a broken file, or one too large.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<Picture> {
    let format = image::guess_format(bytes).ok()?;
    match format {
        image::ImageFormat::Gif => {
            let (w, h) = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
                .ok()?
                .dimensions();
            if w == 0 || h == 0 || w > DECODE_MOST || h > DECODE_MOST {
                return None;
            }
            let (fw, fh) = fitted(w, h);
            let each = (fw as usize * fh as usize * 4).max(1);
            let most = (BUDGET / each).clamp(1, MOST_FRAMES);
            Clip::read_gif(Cursor::new(bytes), most, fit)
                .ok()
                .map(Picture::from_clip)
        }
        image::ImageFormat::Png | image::ImageFormat::Jpeg => {
            let reader = image::ImageReader::with_format(Cursor::new(bytes), format);
            let (w, h) = reader.into_dimensions().ok()?;
            if w == 0 || h == 0 || w > DECODE_MOST || h > DECODE_MOST {
                return None;
            }
            let img = image::load_from_memory_with_format(bytes, format)
                .ok()?
                .to_rgba8();
            let frame = fit(Frame {
                width: img.width(),
                height: img.height(),
                rgba: img.into_raw(),
            });
            Some(Picture::from_clip(Clip::with_delays(
                vec![Arc::new(frame)],
                &[1.0],
            )))
        }
        _ => None,
    }
}

/// The size `w` by `h` is shrunk to so its longest side is at most [`LONGEST`].
fn fitted(w: u32, h: u32) -> (u32, u32) {
    let long = w.max(h);
    if long <= LONGEST {
        return (w.max(1), h.max(1));
    }
    let scale = |v: u32| (u64::from(v) * u64::from(LONGEST) / u64::from(long)).max(1);
    #[allow(clippy::cast_possible_truncation)]
    let out = (scale(w) as u32, scale(h) as u32);
    out
}

/// Shrinks a frame to [`fitted`]'s size, smoothly.
fn fit(frame: Frame) -> Frame {
    let (w, h) = fitted(frame.width, frame.height);
    if (w, h) == (frame.width, frame.height) {
        return frame;
    }
    let Some(img) = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba) else {
        return Frame::solid(w, h, [0; 4]);
    };
    let small = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
    Frame {
        width: w,
        height: h,
        rgba: small.into_raw(),
    }
}

/// The picture a toast's XML names, as written: the hero image, else the first inline one.
/// The app's logo is never it.
#[must_use]
pub fn toast_image(xml: &str) -> Option<String> {
    let mut inline = None;
    let mut rest = xml;
    while let Some(open) = rest.find("<image") {
        let after = &rest[open + 6..];
        let Some(end) = after.find('>') else {
            break;
        };
        rest = &after[end..];
        if !after.starts_with([' ', '\t', '\r', '\n']) {
            continue;
        }
        let tag = &after[..end];
        let Some(src) = attr(tag, "src").filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        match attr(tag, "placement").as_deref() {
            Some("hero") => return Some(src),
            None | Some("inline") if inline.is_none() => inline = Some(src),
            _ => {}
        }
    }
    inline
}

/// An attribute's value in a tag, unescaped.
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before = rest[..at].chars().last();
        let after = rest[at + name.len()..].trim_start();
        rest = &rest[at + name.len()..];
        if !before.is_some_and(char::is_whitespace) {
            continue;
        }
        let Some(value) = after.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let value = &value[1..];
        let close = value.find(quote)?;
        return Some(unescape(&value[..close]));
    }
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Where on disk a picture's `src` is, for the app whose id is `app_id`
/// (`Publisher.App_hash!Entry` for a packaged app), with `local_app_data` the user's
/// `%LOCALAPPDATA%`. `file:///` and plain absolute paths are taken as they are; `ms-appdata`
/// is the app's own package folder. Web and `ms-appx` pictures are not fetched: `None`.
#[must_use]
pub fn resolve(src: &str, app_id: &str, local_app_data: Option<&Path>) -> Option<PathBuf> {
    let src = src.trim();
    let path = if let Some(rest) = strip_prefix_ci(src, "file:///") {
        PathBuf::from(percent_decode(rest)?)
    } else if let Some(rest) = strip_prefix_ci(src, "ms-appdata:///") {
        let (place, rest) = rest.split_once('/')?;
        let folder = match place.to_ascii_lowercase().as_str() {
            "local" => "LocalState",
            "roaming" => "RoamingState",
            "temp" => "TempState",
            _ => return None,
        };
        let family = app_id.split('!').next()?;
        if family.is_empty() || family.contains(['/', '\\', ':']) || family.starts_with('.') {
            return None;
        }
        let mut path = local_app_data?.join("Packages").join(family).join(folder);
        for part in percent_decode(rest.split(['?', '#']).next()?)?.split(['/', '\\']) {
            if !part.is_empty() {
                path.push(part);
            }
        }
        path
    } else if src.contains("://") || src.starts_with("ms-") {
        return None;
    } else {
        PathBuf::from(src)
    };
    let plain = path
        .components()
        .all(|c| !matches!(c, Component::ParentDir | Component::CurDir));
    (plain && path_is_absolute(&path)).then_some(path)
}

/// Absolute here or as Windows writes it (`C:\` or `C:/`), whichever system reads it.
fn path_is_absolute(path: &Path) -> bool {
    if path.is_absolute() {
        return true;
    }
    let s = path.to_string_lossy();
    let b = s.as_bytes();
    b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\')
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

/// `%20` and the like as the bytes they stand for; `None` if that is not text.
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// How a picture's file is looked at: the disk, or a fake in tests.
pub trait Files: Send + Sync {
    /// The file's length, if it is there.
    fn len(&self, path: &Path) -> Option<u64>;
    /// The whole file.
    fn read(&self, path: &Path) -> Option<Vec<u8>>;
}

/// The real disk.
pub struct Disk;

impl Files for Disk {
    fn len(&self, path: &Path) -> Option<u64> {
        std::fs::metadata(path)
            .ok()
            .filter(std::fs::Metadata::is_file)
            .map(|m| m.len())
    }
    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
}

/// Waits up to `wait` for the file at `path` to be whole (not empty, the same length two looks
/// running, no larger than [`FILE_MOST`]) and decodes it; looks every `step`.
#[must_use]
pub fn fetch(files: &dyn Files, path: &Path, wait: Duration, step: Duration) -> Option<Picture> {
    let deadline = Instant::now() + wait;
    let mut last = None;
    loop {
        let len = files.len(path).filter(|n| *n > 0 && *n <= FILE_MOST);
        if len.is_some() && len == last {
            if let Some(p) = files.read(path).and_then(|b| decode(&b)) {
                return Some(p);
            }
            // Read while still being written: look again.
            last = None;
        } else {
            last = len;
        }
        if Instant::now() + step > deadline {
            return None;
        }
        std::thread::sleep(step);
    }
}

/// [`fetch`] on a thread of its own, given up on after `wait` and a little more even if the
/// disk never answers.
#[must_use]
pub fn fetch_bounded(files: Arc<dyn Files>, path: PathBuf, wait: Duration) -> Option<Picture> {
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("lumap-notice-picture".into())
        .spawn(move || {
            let _ = tx.send(fetch(files.as_ref(), &path, wait, STEP));
        });
    if spawned.is_err() {
        return None;
    }
    rx.recv_timeout(wait + Duration::from_secs(2))
        .ok()
        .flatten()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    fn png(w: u32, h: u32, v: u8) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([v, v, v, 255]));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    fn gif(frames: &[u8], w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = image::codecs::gif::GifEncoder::new(&mut out);
            enc.set_repeat(image::codecs::gif::Repeat::Infinite)
                .unwrap();
            for v in frames {
                let img = image::RgbaImage::from_pixel(w, h, image::Rgba([*v, 0, 0, 255]));
                enc.encode_frame(image::Frame::from_parts(
                    img,
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(100, 1),
                ))
                .unwrap();
            }
        }
        out
    }

    #[test]
    fn pictures_are_decoded_and_kept_small() {
        let big = decode(&png(1200, 600, 200)).unwrap();
        assert_eq!(big.size(), (LONGEST, LONGEST / 2));
        assert!(!big.animated());
        let small = decode(&png(40, 30, 10)).unwrap();
        assert_eq!(small.size(), (40, 30), "small ones are left as they are");
        let mut jpeg = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            700,
            900,
            image::Rgb([1, 2, 3]),
        ))
        .write_to(&mut Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .unwrap();
        let j = decode(&jpeg).unwrap();
        assert_eq!(j.size().1, LONGEST);
        assert!(decode(b"not a picture").is_none());
        // The drawing copy is the whole picture in its own shape, as tall as the band at most
        // and never enlarged; a very wide one is fitted, not cropped.
        assert_eq!(big.thumb_size(), (2 * THUMB, THUMB));
        let t = &big.thumb().frames[0];
        assert!(t.rgba.chunks(4).all(|p| p[3] == 255), "no corner is cut");
        assert_eq!(small.thumb_size(), (40, 30), "a small one is not blown up");
        let tall = decode(&png(10, 100, 50)).unwrap();
        assert_eq!(tall.thumb_size(), (10, 100));
        assert_eq!(thumb_size(100, 1000), (THUMB / 10, THUMB));
        assert_eq!(
            thumb_size(5000, 500),
            (THUMB * THUMB_WIDE, THUMB * THUMB_WIDE / 10)
        );
        // In its own colours: a grey stays grey (no tint), only its contrast is lifted.
        let p = &small.thumb().frames[0].rgba;
        assert!(p[0] == p[1] && p[1] == p[2]);
        assert_eq!(small.character().palette.len(), 1);
        assert!(decode(b"GIF89a broken").is_none());
    }

    #[test]
    fn a_gif_keeps_its_frames_within_the_budget() {
        let g = decode(&gif(&[10, 120, 240], 8, 6)).unwrap();
        assert!(g.animated());
        assert_eq!(g.clip().frames.len(), 3);
        assert!((g.clip().duration - 0.3).abs() < 1e-9);
        assert_eq!(g.thumb().frames.len(), 3);
        assert_eq!(g.thumb().starts, g.clip().starts);
        // A big GIF keeps no more frames than the budget holds.
        let many: Vec<u8> = (0..10).map(|i| i * 20).collect();
        let big = decode(&gif(&many, 1024, 1024)).unwrap();
        assert_eq!(big.size(), (LONGEST, LONGEST));
        let frame = (LONGEST * LONGEST * 4) as usize;
        assert!(big.clip().frames.len() * frame <= BUDGET);
        assert_eq!(big.clip().frames.len(), BUDGET / frame);
    }

    #[test]
    fn the_hero_is_the_picture_and_the_logo_never_is() {
        let xml = "<toast><visual><binding template=\"ToastGeneric\">\
                   <image placement=\"appLogoOverride\" hint-crop=\"circle\" src=\"ms-appx:///logo.png\"/>\
                   <text>Hi</text><image src='file:///C:/inline.png'/>\
                   <image placement=\"hero\" src=\"file:///C:/pics/a%20b.gif?x=1&amp;y=2\"/>\
                   </binding></visual></toast>";
        assert_eq!(
            toast_image(xml).as_deref(),
            Some("file:///C:/pics/a%20b.gif?x=1&y=2")
        );
        let inline = "<toast><image placement=\"appLogoOverride\" src=\"x.png\"/>\
                      <image id=\"1\" src=\"file:///C:/one.png\"/><image src=\"file:///C:/two.png\"/></toast>";
        assert_eq!(toast_image(inline).as_deref(), Some("file:///C:/one.png"));
        let logo_only =
            "<toast><image placement=\"appLogoOverride\" src=\"x.png\"/><images/></toast>";
        assert_eq!(toast_image(logo_only), None);
        assert_eq!(toast_image("<toast><text>no picture</text></toast>"), None);
    }

    #[test]
    fn sources_resolve_to_files_and_nothing_else() {
        let local = Path::new("C:/Users/someone/AppData/Local");
        let app = "Example.Phone_abcdefghij123!App";
        let file = resolve("file:///C:/Users/someone/pic%201.gif", app, Some(local)).unwrap();
        assert_eq!(file, PathBuf::from("C:/Users/someone/pic 1.gif"));
        let data = resolve("ms-appdata:///local/Images/one.png", app, Some(local)).unwrap();
        assert_eq!(
            data,
            local
                .join("Packages")
                .join("Example.Phone_abcdefghij123")
                .join("LocalState")
                .join("Images")
                .join("one.png")
        );
        assert!(resolve("ms-appdata:///temp/a.png", app, Some(local))
            .unwrap()
            .to_string_lossy()
            .contains("TempState"));
        assert!(resolve("ms-appdata:///local/a.png", app, None).is_none());
        assert!(resolve("ms-appdata:///local/a.png", "..!App", Some(local)).is_none());
        assert!(resolve("ms-appdata:///other/a.png", app, Some(local)).is_none());
        assert!(resolve("ms-appx:///Assets/logo.png", app, Some(local)).is_none());
        assert!(resolve("https://example.com/a.png", app, Some(local)).is_none());
        assert!(resolve("file:///C:/a/../b.png", app, Some(local)).is_none());
        assert!(resolve("relative.png", app, Some(local)).is_none());
        assert_eq!(
            resolve("C:\\pics\\x.png", app, None),
            Some(PathBuf::from("C:\\pics\\x.png"))
        );
        assert_eq!(percent_decode("a%2"), Some("a%2".into()));
        assert_eq!(percent_decode("%41%zz"), Some("A%zz".into()));
    }

    /// A file that is empty for a few looks, then written.
    struct Growing {
        looks: Mutex<u32>,
        empty_for: u32,
        bytes: Vec<u8>,
    }

    impl Files for Growing {
        fn len(&self, _: &Path) -> Option<u64> {
            let mut n = self.looks.lock().unwrap();
            *n += 1;
            Some(if *n <= self.empty_for {
                0
            } else {
                self.bytes.len() as u64
            })
        }
        fn read(&self, _: &Path) -> Option<Vec<u8>> {
            Some(self.bytes.clone())
        }
    }

    struct Fake(HashMap<PathBuf, Vec<u8>>);

    impl Files for Fake {
        fn len(&self, path: &Path) -> Option<u64> {
            self.0.get(path).map(|b| b.len() as u64)
        }
        fn read(&self, path: &Path) -> Option<Vec<u8>> {
            self.0.get(path).cloned()
        }
    }

    #[test]
    fn a_picture_still_being_written_is_waited_for() {
        let step = Duration::from_millis(1);
        let late = Growing {
            looks: Mutex::new(0),
            empty_for: 3,
            bytes: png(4, 4, 9),
        };
        let p = fetch(&late, Path::new("x"), Duration::from_secs(5), step).unwrap();
        assert_eq!(p.size(), (4, 4));
        assert!(
            *late.looks.lock().unwrap() >= 5,
            "looked until it was whole"
        );
        let never = Growing {
            looks: Mutex::new(0),
            empty_for: u32::MAX,
            bytes: Vec::new(),
        };
        assert!(fetch(&never, Path::new("x"), Duration::from_millis(20), step).is_none());
        let fake = Fake(HashMap::from([(PathBuf::from("a.png"), png(2, 2, 1))]));
        let fake: Arc<dyn Files> = Arc::new(fake);
        assert!(fetch_bounded(fake.clone(), "a.png".into(), Duration::from_secs(2)).is_some());
        assert!(fetch_bounded(fake, "b.png".into(), Duration::from_millis(10)).is_none());
    }
}
