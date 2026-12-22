//! Image sequences: a folder of numbered frames, or an animated GIF.

use crate::clock::Transport;
use crate::{Frame, FrameSource, SourceError};
use image::{AnimationDecoder, ImageDecoder};
use lumap_core::project::Playback;
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

/// Most frames loaded eagerly for a GIF or [`Clip::load_folder`].
pub const MAX_FRAMES: usize = 2000;
/// Frames of a sequence wider than this are scaled down on load.
pub const MAX_WIDTH: u32 = 1920;
/// A photo's longest side is shrunk to this on load (see [`load_photo`]): sharp on any
/// projector, a quarter of a 48 megapixel phone photo's memory, and a texture every card takes.
pub const PHOTO_LONG_SIDE: u32 = 4096;
/// Pixel memory kept ahead of the playhead for folder sequences (64 MB).
pub const CACHE_BUDGET_BYTES: usize = 64 * 1024 * 1024;
/// The most pixels a GIF or one frame of a sequence may have to be opened at all: 100
/// megapixels, 400 MB once decoded, which is already more than any projector shows, and many
/// frames multiply it. A bigger file is refused, read from its header before any of it is
/// decoded, with a sentence that says so, instead of taking the computer's memory.
pub const MAX_PICTURE_PIXELS: u64 = 100_000_000;
/// The most pixels a single still photo may have to be opened: 256 megapixels, so the 108 and
/// 200 megapixel photos of today's phones open. A photo is decoded once and shrunk straight
/// to [`PHOTO_LONG_SIDE`] before it is turned upright, so the most it holds at once is the
/// decoded file (a 200 megapixel JPEG is 600 MB; 256 megapixels with transparency, 1 GB) and
/// a 50 MB copy, and only for the moment it opens. Bigger is refused with a sentence.
pub const MAX_PHOTO_PIXELS: u64 = 256_000_000;
/// The decoder's memory allowance for a still photo: [`MAX_PHOTO_PIXELS`] at four bytes a
/// pixel, rounded up to 1 GiB. (The image crate's own default, 512 MiB, would refuse a
/// 200 megapixel PNG.)
const PHOTO_DECODE_BYTES: u64 = 1 << 30;
/// The most pixel memory a GIF or a folder of frames loaded whole may take (1 GB, about 290
/// frames of 720p): frames after that are left out, and the log says so.
pub const MAX_CLIP_BYTES: usize = 1024 * 1024 * 1024;

/// The sentence a frame of a GIF or a sequence of `w` by `h` pixels is refused with, or
/// `None` when it may open (up to [`MAX_PICTURE_PIXELS`]).
#[must_use]
pub fn too_many_pixels(w: u32, h: u32) -> Option<String> {
    pixels_over(w, h, MAX_PICTURE_PIXELS)
}

/// The sentence a still photo of `w` by `h` pixels is refused with, or `None` when it may
/// open (up to [`MAX_PHOTO_PIXELS`]).
#[must_use]
pub fn photo_too_big(w: u32, h: u32) -> Option<String> {
    pixels_over(w, h, MAX_PHOTO_PIXELS)
}

fn pixels_over(w: u32, h: u32, most: u64) -> Option<String> {
    (u64::from(w) * u64::from(h) > most).then(|| {
        format!(
            "This picture is {w} by {h} pixels, too big to open: lumap opens pictures of up to \
             {} megapixels. Save a smaller copy and choose that.",
            most / 1_000_000
        )
    })
}

/// The width and height of the PNG or JPEG at `path`, read from its start: nothing is decoded.
pub fn photo_dimensions(path: &Path) -> Result<(u32, u32), SourceError> {
    let fail = |e: String| SourceError::Image(path.to_path_buf(), e);
    image::ImageReader::open(path)
        .map_err(|e| fail(e.to_string()))?
        .with_guessed_format()
        .map_err(|e| fail(e.to_string()))?
        .into_dimensions()
        .map_err(|e| fail(e.to_string()))
}

/// Frames plus the time each one starts at.
#[derive(Debug, Clone)]
pub struct Clip {
    /// Frames in order.
    pub frames: Vec<Arc<Frame>>,
    /// Start time of each frame in seconds; same length as `frames`.
    pub starts: Vec<f64>,
    /// Total duration in seconds.
    pub duration: f64,
}

impl Clip {
    /// Frames at a constant rate.
    pub fn constant_rate(frames: Vec<Arc<Frame>>, fps: f64) -> Self {
        let fps = sanitize_fps(fps);
        let starts = (0..frames.len()).map(|i| i as f64 / fps).collect();
        let duration = frames.len() as f64 / fps;
        Self {
            frames,
            starts,
            duration,
        }
    }

    /// Recomputes constant-rate timestamps after a live `fps` change without reloading frames.
    pub fn set_constant_fps(&mut self, fps: f64) {
        let fps = sanitize_fps(fps);
        self.starts = (0..self.frames.len()).map(|i| i as f64 / fps).collect();
        self.duration = self.frames.len() as f64 / fps;
    }

    /// Frames with explicit per-frame delays in seconds.
    pub fn with_delays(frames: Vec<Arc<Frame>>, delays: &[f64]) -> Self {
        let mut starts = Vec::with_capacity(frames.len());
        let mut t = 0.0;
        for (i, _) in frames.iter().enumerate() {
            starts.push(t);
            t += delays.get(i).copied().unwrap_or(0.1).max(0.001);
        }
        Self {
            frames,
            starts,
            duration: t,
        }
    }

    /// Index of the frame showing at `position` seconds.
    pub fn index_at(&self, position: f64) -> Option<usize> {
        if self.frames.is_empty() {
            return None;
        }
        let i = self.starts.partition_point(|s| *s <= position);
        Some(i.saturating_sub(1).min(self.frames.len() - 1))
    }

    /// Loads a GIF with its own frame timing.
    pub fn load_gif(path: &Path) -> Result<Self, SourceError> {
        let file = std::fs::File::open(path)
            .map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?;
        Self::read_gif(std::io::BufReader::new(file), MAX_FRAMES, fit_width)
            .map_err(|e| SourceError::Image(path.to_path_buf(), e))
    }

    /// Decodes a GIF from `reader`, each frame passed through `fit` as it comes, stopping after
    /// `most` frames: the one GIF decoder behind image sequences and notification pictures.
    pub fn read_gif<R: std::io::BufRead + std::io::Seek>(
        reader: R,
        most: usize,
        fit: impl FnMut(Frame) -> Frame,
    ) -> Result<Self, String> {
        Self::read_gif_within(reader, most, MAX_CLIP_BYTES, fit)
    }

    /// [`Clip::read_gif`], keeping frames only until they take `budget` bytes. A GIF whose
    /// screen is over [`MAX_PICTURE_PIXELS`] is refused before any frame is decoded.
    pub fn read_gif_within<R: std::io::BufRead + std::io::Seek>(
        reader: R,
        most: usize,
        budget: usize,
        mut fit: impl FnMut(Frame) -> Frame,
    ) -> Result<Self, String> {
        let decoder = image::codecs::gif::GifDecoder::new(reader).map_err(|e| e.to_string())?;
        let (w, h) = decoder.dimensions();
        if let Some(why) = too_many_pixels(w, h) {
            return Err(why);
        }
        let mut frames = Vec::new();
        let mut delays = Vec::new();
        let mut bytes = 0usize;
        for f in decoder.into_frames() {
            if frames.len() >= most {
                break;
            }
            if bytes >= budget {
                log::warn!(
                    "a GIF is too long to keep whole: only its first {} frames are used",
                    frames.len()
                );
                break;
            }
            let f = f.map_err(|e| e.to_string())?;
            let (num, den) = f.delay().numer_denom_ms();
            delays.push(f64::from(num) / f64::from(den.max(1)) / 1000.0);
            let buf = f.into_buffer();
            let frame = fit(Frame {
                width: buf.width(),
                height: buf.height(),
                rgba: buf.into_raw(),
            });
            bytes = bytes.saturating_add(frame.rgba.len());
            frames.push(Arc::new(frame));
        }
        if frames.is_empty() {
            return Err("GIF has no frames".into());
        }
        Ok(Self::with_delays(frames, &delays))
    }

    /// Loads every PNG/JPEG in a folder, sorted by name, at a constant rate (up to [`MAX_FRAMES`]).
    pub fn load_folder(dir: &Path, fps: f64) -> Result<Self, SourceError> {
        let mut files = scan_folder(dir)?;
        if files.len() > MAX_FRAMES {
            log::warn!(
                "{}: only the first {MAX_FRAMES} of {} frames are used",
                dir.display(),
                files.len()
            );
            files.truncate(MAX_FRAMES);
        }
        // Frames of a sequence are alike: the first one's header says what each will take.
        if let Ok((w, h)) = image::image_dimensions(&files[0]) {
            let each = fitted_bytes(w, h).max(1);
            let most = (MAX_CLIP_BYTES / each).max(1);
            if files.len() > most {
                log::warn!(
                    "{}: only the first {most} of {} frames fit in memory",
                    dir.display(),
                    files.len()
                );
                files.truncate(most);
            }
        }
        let frames = decode_folder_frames(&files)?;
        Ok(Self::constant_rate(frames, fps))
    }
}

fn sanitize_fps(fps: f64) -> f64 {
    if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        25.0
    }
}

/// How two files of one folder come after each other: by name, letter by letter, with the numbers
/// in the names compared as numbers, so `frame_9.png` is before `frame_10.png`. Names that differ
/// only in leading zeros (`1.png` and `01.png`) keep the plain order of their letters.
pub(crate) fn numbered_order(a: &Path, b: &Path) -> std::cmp::Ordering {
    let mut x = a.as_os_str().as_encoded_bytes();
    let mut y = b.as_os_str().as_encoded_bytes();
    while let (Some(p), Some(q)) = (x.first(), y.first()) {
        let order = if p.is_ascii_digit() && q.is_ascii_digit() {
            let (m, after_m) = leading_number(x);
            let (n, after_n) = leading_number(y);
            (x, y) = (after_m, after_n);
            // Without leading zeros the longer number is the bigger one, however long it is.
            m.len().cmp(&n.len()).then_with(|| m.cmp(n))
        } else {
            (x, y) = (&x[1..], &y[1..]);
            p.cmp(q)
        };
        if order.is_ne() {
            return order;
        }
    }
    x.len().cmp(&y.len()).then_with(|| a.cmp(b))
}

/// The digits `name` starts with, without their leading zeros, and what comes after them.
fn leading_number(name: &[u8]) -> (&[u8], &[u8]) {
    let end = name.iter().take_while(|c| c.is_ascii_digit()).count();
    let zeros = name[..end].iter().take_while(|c| **c == b'0').count();
    (&name[zeros..end], &name[end..])
}

/// The PNG and JPEG files of `dir` in the order they play ([`numbered_order`]).
fn scan_folder(dir: &Path) -> Result<Vec<PathBuf>, SourceError> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| SourceError::Image(dir.to_path_buf(), e.to_string()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|e| {
                matches!(
                    e.to_string_lossy().to_ascii_lowercase().as_str(),
                    "png" | "jpg" | "jpeg"
                )
            })
        })
        .collect();
    files.sort_by(|a, b| numbered_order(a, b));
    if files.is_empty() {
        return Err(SourceError::Image(
            dir.to_path_buf(),
            "folder has no PNG or JPEG frames".into(),
        ));
    }
    Ok(files)
}

/// Loads one PNG or JPEG, applying its EXIF orientation and scaling down to [`MAX_WIDTH`].
pub fn load_oriented_frame(path: &Path) -> Result<Frame, SourceError> {
    let (mut img, orientation) = decode(path, Decoding::Frame)?;
    img.apply_orientation(orientation);
    Ok(fit_width(into_frame(img)))
}

/// Loads one photo (PNG or JPEG, up to [`MAX_PHOTO_PIXELS`]), turned upright by its EXIF
/// orientation and, when its longest side is over [`PHOTO_LONG_SIDE`], shrunk (with
/// averaging, so it does not sparkle) until that side is exactly that long, keeping its shape.
/// It is shrunk before it is turned, so a big photo is never copied whole.
pub fn load_photo(path: &Path) -> Result<Frame, SourceError> {
    let (img, orientation) = decode(path, Decoding::Photo)?;
    let mut img = match photo_size(img.width(), img.height()) {
        None => img,
        // Far bigger than it is shown: a box average straight to the size, which needs no
        // working copy of the whole photo (the 108 and 200 megapixel phone photos).
        Some((w, h)) if img.width().max(img.height()) > 2 * PHOTO_LONG_SIDE => {
            img.thumbnail_exact(w, h)
        }
        Some((w, h)) => img.resize_exact(w, h, image::imageops::FilterType::Triangle),
    };
    img.apply_orientation(orientation);
    Ok(into_frame(img))
}

/// The size a `w` by `h` photo is shrunk to, or `None` when its longest side already fits
/// within [`PHOTO_LONG_SIDE`].
#[must_use]
pub fn photo_size(w: u32, h: u32) -> Option<(u32, u32)> {
    let long = w.max(h);
    if long <= PHOTO_LONG_SIDE {
        return None;
    }
    let short = |side: u32| {
        ((u64::from(side) * u64::from(PHOTO_LONG_SIDE) + u64::from(long) / 2) / u64::from(long))
            .max(1) as u32
    };
    Some(if w >= h {
        (PHOTO_LONG_SIDE, short(h))
    } else {
        (short(w), PHOTO_LONG_SIDE)
    })
}

fn into_frame(img: image::DynamicImage) -> Frame {
    let rgba = img.into_rgba8();
    Frame {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }
}

/// What a picture is decoded as, which sets how big it may be.
#[derive(Clone, Copy)]
enum Decoding {
    /// One frame of a sequence: up to [`MAX_PICTURE_PIXELS`], with the decoder's own limits.
    Frame,
    /// A single still photo: up to [`MAX_PHOTO_PIXELS`].
    Photo,
}

/// Decodes a PNG or JPEG, refusing one too big for `what` from its header, and says how its
/// EXIF orientation turns it upright.
fn decode(
    path: &Path,
    what: Decoding,
) -> Result<(image::DynamicImage, image::metadata::Orientation), SourceError> {
    let fail = |e: image::ImageError| SourceError::Image(path.to_path_buf(), e.to_string());
    let mut reader = image::ImageReader::open(path)
        .map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?
        .with_guessed_format()
        .map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?;
    if matches!(what, Decoding::Photo) {
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(PHOTO_DECODE_BYTES);
        reader.limits(limits);
    }
    let mut decoder = reader.into_decoder().map_err(fail)?;
    let (w, h) = decoder.dimensions();
    let refused = match what {
        Decoding::Frame => too_many_pixels(w, h),
        Decoding::Photo => photo_too_big(w, h),
    };
    if let Some(why) = refused {
        return Err(SourceError::Image(path.to_path_buf(), why));
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let img = image::DynamicImage::from_decoder(decoder).map_err(|e| match e {
        // Within the pixels but not the memory (a 16-bit picture, say): the same plain words.
        image::ImageError::Limits(_) => SourceError::Image(
            path.to_path_buf(),
            format!(
                "This picture is {w} by {h} pixels and needs more memory than lumap gives one \
                 picture. Save a smaller copy and choose that."
            ),
        ),
        other => fail(other),
    })?;
    Ok((img, orientation))
}

fn decode_folder_frames(files: &[PathBuf]) -> Result<Vec<Arc<Frame>>, SourceError> {
    if files.len() <= 4 {
        let mut frames = Vec::with_capacity(files.len());
        for f in files {
            frames.push(Arc::new(load_oriented_frame(f)?));
        }
        return Ok(frames);
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .min(crate::MOST_WORKERS)
        .min(files.len());
    if workers < 2 {
        let mut frames = Vec::with_capacity(files.len());
        for f in files {
            frames.push(Arc::new(load_oriented_frame(f)?));
        }
        return Ok(frames);
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut slots: Vec<Option<Result<Arc<Frame>, SourceError>>> =
        (0..files.len()).map(|_| None).collect();
    let slots_ref = std::sync::Mutex::new(&mut slots);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if idx >= files.len() {
                    break;
                }
                let res = load_oriented_frame(&files[idx]).map(Arc::new);
                if let Ok(mut guard) = slots_ref.lock() {
                    guard[idx] = Some(res);
                }
            });
        }
    });
    let mut frames = Vec::with_capacity(files.len());
    for res in slots.into_iter().flatten() {
        frames.push(res?);
    }
    Ok(frames)
}

/// The bytes a `w` by `h` frame takes once [`fit_width`] has scaled it.
fn fitted_bytes(w: u32, h: u32) -> usize {
    let (w, h) = if w <= MAX_WIDTH {
        (w, h)
    } else {
        let h = (u64::from(h) * u64::from(MAX_WIDTH) / u64::from(w)).max(1);
        (MAX_WIDTH, u32::try_from(h).unwrap_or(u32::MAX))
    };
    (w as usize).saturating_mul(h as usize).saturating_mul(4)
}

/// Scales a frame down to at most [`MAX_WIDTH`] wide (nearest neighbour; frames this large
/// are already far above projector resolution).
pub fn fit_width(frame: Frame) -> Frame {
    if frame.width <= MAX_WIDTH {
        return frame;
    }
    let w = MAX_WIDTH;
    let h = (u64::from(frame.height) * u64::from(w) / u64::from(frame.width)).max(1) as u32;
    Frame::from_fn(w, h, |x, y| {
        let sx = i64::from(x) * i64::from(frame.width) / i64::from(w);
        let sy = i64::from(y) * i64::from(frame.height) / i64::from(h);
        frame.pixel(sx, sy)
    })
}

struct FolderStream {
    files: Vec<PathBuf>,
    fps: f64,
    duration: f64,
    cache: BTreeMap<usize, Arc<Frame>>,
    cache_bytes: usize,
    budget_bytes: usize,
    last_frame: Option<Arc<Frame>>,
    req_tx: Sender<(usize, PathBuf)>,
    res_rx: Receiver<(usize, Result<Arc<Frame>, SourceError>)>,
    in_flight: VecDeque<usize>,
    /// The picture that last would not open, how many have not in a row, and why.
    lost: (Option<usize>, u32, String),
}

/// How many pictures in a row a folder may fail to give before it counts as gone: a third of a
/// second at 30 a second. One bad picture among good ones is only passed over.
const LOST_PICTURES: u32 = 10;

impl FolderStream {
    fn open(dir: &Path, fps: f64, budget_bytes: usize) -> Result<Self, SourceError> {
        let files = scan_folder(dir)?;
        let fps = sanitize_fps(fps);
        let duration = files.len() as f64 / fps;
        let budget_bytes = budget_bytes.max(1);
        let first = Arc::new(load_oriented_frame(&files[0])?);
        let frame_bytes = first.rgba.len().max(1);
        let initial_count = (budget_bytes / frame_bytes).clamp(1, files.len());
        let mut cache = BTreeMap::new();
        let mut cache_bytes = first.rgba.len();
        cache.insert(0, Arc::clone(&first));
        if initial_count > 1 {
            let rest = decode_folder_frames(&files[1..initial_count])?;
            for (offset, frame) in rest.into_iter().enumerate() {
                cache_bytes += frame.rgba.len();
                cache.insert(offset + 1, frame);
            }
        }
        let (req_tx, req_rx) = mpsc::channel::<(usize, PathBuf)>();
        let (res_tx, res_rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("lumap-seq-prefetch".into())
            .spawn(move || {
                while let Ok((idx, path)) = req_rx.recv() {
                    let res = load_oriented_frame(&path).map(Arc::new);
                    if res_tx.send((idx, res)).is_err() {
                        break;
                    }
                }
            });
        Ok(Self {
            files,
            fps,
            duration,
            cache,
            cache_bytes,
            budget_bytes,
            last_frame: Some(first),
            req_tx,
            res_rx,
            in_flight: VecDeque::new(),
            lost: (None, 0, String::new()),
        })
    }

    fn drain_prefetched(&mut self) {
        while let Ok((idx, res)) = self.res_rx.try_recv() {
            self.in_flight.retain(|&i| i != idx);
            if let Ok(frame) = res {
                let bytes = frame.rgba.len();
                if let Some(old) = self.cache.insert(idx, frame) {
                    self.cache_bytes = self.cache_bytes.saturating_sub(old.rgba.len());
                }
                self.cache_bytes += bytes;
            }
        }
    }

    fn evict_behind(&mut self, idx: usize, looping: bool) {
        if self.cache.len() <= 1 {
            return;
        }
        let keep_window = self.files.len().min(
            (self.budget_bytes
                / self
                    .cache
                    .values()
                    .next()
                    .map_or(1, |f| f.rgba.len().max(1)))
            .max(1),
        );
        let in_window = |k: usize| {
            let dist = if k >= idx {
                k - idx
            } else if looping {
                self.files.len() - idx + k
            } else {
                usize::MAX
            };
            dist < keep_window
        };
        let drop_keys: Vec<usize> = self
            .cache
            .keys()
            .copied()
            .filter(|&k| !in_window(k))
            .collect();
        for k in drop_keys {
            if let Some(old) = self.cache.remove(&k) {
                self.cache_bytes = self.cache_bytes.saturating_sub(old.rgba.len());
            }
        }
    }

    fn queue_ahead(&mut self, idx: usize, looping: bool) {
        let avg_bytes = self
            .cache
            .values()
            .next()
            .map_or(1, |f| f.rgba.len().max(1));
        let mut projected = self.cache_bytes + self.in_flight.len() * avg_bytes;
        let max_ahead = self.files.len();
        for step in 1..max_ahead {
            if projected + avg_bytes > self.budget_bytes {
                break;
            }
            let next = if looping {
                (idx + step) % self.files.len()
            } else if idx + step < self.files.len() {
                idx + step
            } else {
                break;
            };
            if self.cache.contains_key(&next) || self.in_flight.contains(&next) {
                continue;
            }
            if self.req_tx.send((next, self.files[next].clone())).is_ok() {
                self.in_flight.push_back(next);
                projected += avg_bytes;
            }
        }
    }

    fn frame_at(&mut self, position: f64, looping: bool) -> Option<Arc<Frame>> {
        self.drain_prefetched();
        let idx = ((position * self.fps).floor() as usize).min(self.files.len() - 1);
        self.evict_behind(idx, looping);
        if !self.cache.contains_key(&idx) {
            match load_oriented_frame(&self.files[idx]) {
                Ok(frame) => {
                    let arc = Arc::new(frame);
                    self.cache_bytes += arc.rgba.len();
                    self.cache.insert(idx, arc);
                }
                Err(e) if self.lost.0 != Some(idx) => {
                    self.lost = (Some(idx), self.lost.1 + 1, e.to_string());
                }
                Err(_) => {}
            }
        }
        self.queue_ahead(idx, looping);
        if let Some(f) = self.cache.get(&idx) {
            self.last_frame = Some(Arc::clone(f));
            self.lost.0 = None;
            self.lost.1 = 0;
        }
        self.last_frame.clone()
    }

    fn set_fps(&mut self, fps: f64) {
        self.fps = sanitize_fps(fps);
        self.duration = self.files.len() as f64 / self.fps;
    }
}

enum Backing {
    Clip(Clip),
    Folder(FolderStream),
}

/// A clip or folder sequence played through a transport.
pub struct SequenceSource {
    backing: Backing,
    transport: Transport,
    is_gif: bool,
    fps: f64,
}

impl SequenceSource {
    /// Wraps a loaded clip.
    pub fn new(clip: Clip, playback: Playback) -> Self {
        let fps = if clip.duration > 0.0 && !clip.frames.is_empty() {
            clip.frames.len() as f64 / clip.duration
        } else {
            25.0
        };
        Self {
            backing: Backing::Clip(clip),
            transport: Transport::new(playback),
            is_gif: false,
            fps,
        }
    }

    /// Opens a folder (keeping up to [`CACHE_BUDGET_BYTES`] ahead of the playhead) or a `.gif`.
    pub fn open(path: &Path, fps: f64, playback: Playback) -> Result<Self, SourceError> {
        Self::open_with_budget(path, fps, playback, CACHE_BUDGET_BYTES)
    }

    /// Opens a folder with a caller-chosen lookahead memory budget (used by tests), or a `.gif`.
    pub fn open_with_budget(
        path: &Path,
        fps: f64,
        playback: Playback,
        budget_bytes: usize,
    ) -> Result<Self, SourceError> {
        let is_gif = !path.is_dir();
        if is_gif {
            let clip = Clip::load_gif(path)?;
            let mut src = Self::new(clip, playback);
            src.is_gif = true;
            src.fps = fps;
            return Ok(src);
        }
        let folder = FolderStream::open(path, fps, budget_bytes)?;
        Ok(Self {
            backing: Backing::Folder(folder),
            transport: Transport::new(playback),
            is_gif: false,
            fps: sanitize_fps(fps),
        })
    }

    /// Current playhead in seconds.
    pub fn position(&self) -> f64 {
        self.transport.position
    }

    fn duration(&self) -> f64 {
        match &self.backing {
            Backing::Clip(c) => c.duration,
            Backing::Folder(f) => f.duration,
        }
    }

    fn frame_count(&self) -> usize {
        match &self.backing {
            Backing::Clip(c) => c.frames.len(),
            Backing::Folder(f) => f.files.len(),
        }
    }
}

impl FrameSource for SequenceSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.transport.advance(t);
        let dur = self.duration();
        self.transport.wrap(dur);
        let pos = self.transport.position;
        let looping = self.transport.playback.looping;
        match &mut self.backing {
            Backing::Clip(c) => c.index_at(pos).map(|i| Arc::clone(&c.frames[i])),
            Backing::Folder(f) => f.frame_at(pos, looping),
        }
    }
    fn is_live(&self) -> bool {
        self.frame_count() > 1
    }
    fn rests(&self) -> bool {
        true
    }
    fn set_playback(&mut self, playback: &Playback) {
        self.transport.set_playback(*playback);
    }
    fn configure(&mut self, kind: &lumap_core::project::SourceKind) {
        if let lumap_core::project::SourceKind::Sequence { fps, .. } = kind {
            if !self.is_gif && fps.is_finite() && *fps > 0.0 && (*fps - self.fps).abs() > 1e-6 {
                let old_dur = self.duration();
                let frac = if old_dur > 0.0 {
                    (self.transport.position / old_dur).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                match &mut self.backing {
                    Backing::Clip(c) => c.set_constant_fps(*fps),
                    Backing::Folder(f) => f.set_fps(*fps),
                }
                self.fps = *fps;
                let new_dur = self.duration();
                self.transport.position = (frac * new_dur).clamp(0.0, (new_dur - 1e-6).max(0.0));
            }
        }
    }
    fn seek(&mut self, seconds: f64) -> Option<f64> {
        let max_pos = (self.duration() - 1e-6).max(0.0);
        let pos = seconds.clamp(0.0, max_pos);
        self.transport.position = pos;
        Some(pos)
    }
    fn playhead(&self) -> Option<(f64, Option<f64>)> {
        Some((self.transport.position, Some(self.duration())))
    }
    /// A folder whose pictures have stopped opening: a drive that went away while it played.
    /// The last picture that did stays up.
    fn buffer_error(&self) -> Option<&str> {
        match &self.backing {
            Backing::Folder(f) if f.lost.1 >= LOST_PICTURES => Some(&f.lost.2),
            _ => None,
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::field_reassign_with_default
)]
#[path = "sequence_tests.rs"]
mod tests;
