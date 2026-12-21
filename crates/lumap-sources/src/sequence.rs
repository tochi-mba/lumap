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
/// The most pixels a picture, a GIF or one frame of a sequence may have to be opened at all:
/// 100 megapixels, twice a 48 megapixel phone photo and 400 MB once decoded, which is already
/// more than any projector shows. A bigger file is refused, read from its header before any
/// of it is decoded, with a sentence that says so, instead of taking the computer's memory.
pub const MAX_PICTURE_PIXELS: u64 = 100_000_000;
/// The most pixel memory a GIF or a folder of frames loaded whole may take (1 GB, about 290
/// frames of 720p): frames after that are left out, and the log says so.
pub const MAX_CLIP_BYTES: usize = 1024 * 1024 * 1024;

/// The sentence a picture of `w` by `h` pixels is refused with, or `None` when it may open.
#[must_use]
pub fn too_many_pixels(w: u32, h: u32) -> Option<String> {
    (u64::from(w) * u64::from(h) > MAX_PICTURE_PIXELS).then(|| {
        format!(
            "This picture is {w} by {h} pixels, too big to open: lumap opens pictures of up to \
             {} megapixels. Save a smaller copy and choose that.",
            MAX_PICTURE_PIXELS / 1_000_000
        )
    })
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
    files.sort();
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
    Ok(fit_width(into_frame(decode_oriented(path)?)))
}

/// Loads one photo (PNG or JPEG), turned upright by its EXIF orientation and, when its longest
/// side is over [`PHOTO_LONG_SIDE`], shrunk (with averaging, so it does not sparkle) until that
/// side is exactly that long, keeping its shape.
pub fn load_photo(path: &Path) -> Result<Frame, SourceError> {
    let img = decode_oriented(path)?;
    let Some((w, h)) = photo_size(img.width(), img.height()) else {
        return Ok(into_frame(img));
    };
    Ok(into_frame(img.resize_exact(
        w,
        h,
        image::imageops::FilterType::Triangle,
    )))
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

/// Decodes a PNG or JPEG and turns it upright by its EXIF orientation.
fn decode_oriented(path: &Path) -> Result<image::DynamicImage, SourceError> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?
        .with_guessed_format()
        .map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?;
    let (w, h) = decoder.dimensions();
    if let Some(why) = too_many_pixels(w, h) {
        return Err(SourceError::Image(path.to_path_buf(), why));
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(decoder)
        .map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?;
    img.apply_orientation(orientation);
    Ok(img)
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
}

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
            if let Ok(frame) = load_oriented_frame(&self.files[idx]) {
                let arc = Arc::new(frame);
                self.cache_bytes += arc.rgba.len();
                self.cache.insert(idx, arc);
            }
        }
        self.queue_ahead(idx, looping);
        if let Some(f) = self.cache.get(&idx) {
            self.last_frame = Some(Arc::clone(f));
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
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::field_reassign_with_default
)]
mod tests {
    use super::*;

    fn frame(v: u8) -> Arc<Frame> {
        Arc::new(Frame::solid(2, 2, [v, v, v, 255]))
    }

    /// Minimal JPEG with an EXIF APP1 orientation tag (`1..=8`) around a `4 x 2` asymmetric
    /// pixel pattern (top-left `[255, 0, 0]`, bottom-right `[0, 0, 255]`).
    fn jpeg_with_orientation(orientation: u16) -> Vec<u8> {
        let mut img = image::RgbImage::from_pixel(4, 2, image::Rgb([10, 200, 10]));
        img.put_pixel(0, 0, image::Rgb([255, 0, 0]));
        img.put_pixel(3, 1, image::Rgb([0, 0, 255]));
        let mut buf = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut buf);
        enc.encode_image(&image::DynamicImage::ImageRgb8(img))
            .unwrap();
        // Build EXIF APP1 segment (little-endian TIFF header + 1 IFD0 entry: tag 0x0112 Orientation).
        let mut exif = Vec::new();
        exif.extend_from_slice(b"Exif\0\0");
        exif.extend_from_slice(b"II"); // little-endian
        exif.extend_from_slice(&42u16.to_le_bytes());
        exif.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset
        exif.extend_from_slice(&1u16.to_le_bytes()); // 1 entry
        exif.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation tag
        exif.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        exif.extend_from_slice(&1u32.to_le_bytes()); // count
        exif.extend_from_slice(&orientation.to_le_bytes());
        exif.extend_from_slice(&0u16.to_le_bytes()); // padding
        exif.extend_from_slice(&0u32.to_le_bytes()); // next IFD
        let seg_len = (exif.len() + 2) as u16;
        let mut out = Vec::with_capacity(buf.len() + exif.len() + 4);
        out.extend_from_slice(&buf[..2]); // SOI 0xFF 0xD8
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&seg_len.to_be_bytes());
        out.extend_from_slice(&exif);
        out.extend_from_slice(&buf[2..]);
        out
    }

    #[test]
    fn clip_timing() {
        let c = Clip::constant_rate(vec![frame(0), frame(1), frame(2)], 10.0);
        assert_eq!(c.duration, 0.3);
        assert_eq!(c.index_at(0.0), Some(0));
        assert_eq!(c.index_at(0.15), Some(1));
        assert_eq!(c.index_at(0.29), Some(2));
        assert_eq!(c.index_at(5.0), Some(2));
        assert_eq!(
            Clip::constant_rate(vec![frame(0)], 0.0).duration,
            1.0 / 25.0,
            "bad fps falls back"
        );
        assert_eq!(Clip::constant_rate(vec![], 10.0).index_at(0.0), None);
        let d = Clip::with_delays(vec![frame(0), frame(1)], &[0.5]);
        assert_eq!(d.starts, [0.0, 0.5]);
        assert!(
            (d.duration - 0.6).abs() < 1e-9,
            "missing delays default to 0.1 s"
        );
        assert_eq!(d.index_at(0.49), Some(0));
        assert_eq!(d.index_at(0.5), Some(1));
    }

    /// CRC-32 as PNG chunks use it, to give a picture's header a size it does not have.
    fn png_crc(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[test]
    fn a_picture_too_big_to_open_is_refused_from_its_header_with_a_sentence() {
        let dir = tempfile::tempdir().unwrap();
        // A small PNG whose header says 20000 by 20000 pixels (1.6 GB once decoded).
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        png[16..20].copy_from_slice(&20_000u32.to_be_bytes());
        png[20..24].copy_from_slice(&20_000u32.to_be_bytes());
        let crc = png_crc(&png[12..29]);
        png[29..33].copy_from_slice(&crc.to_be_bytes());
        let huge = dir.path().join("huge.png");
        std::fs::write(&huge, &png).unwrap();
        let why = Frame::load(&huge).unwrap_err().to_string();
        assert!(
            why.contains("20000 by 20000 pixels, too big to open"),
            "{why}"
        );
        // The same file as a frame of a sequence is refused the same way.
        let seq = dir.path().join("seq");
        std::fs::create_dir(&seq).unwrap();
        std::fs::write(seq.join("frame_000.png"), &png).unwrap();
        let why = SequenceSource::open(&seq, 10.0, Playback::default())
            .err()
            .unwrap()
            .to_string();
        assert!(why.contains("too big to open"), "{why}");
        // A GIF whose screen is 20000 by 20000 is refused before a frame is decoded.
        let gif = dir.path().join("huge.gif");
        {
            let file = std::fs::File::create(&gif).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(file);
            let img = image::RgbaImage::from_pixel(3, 3, image::Rgba([1, 2, 3, 255]));
            enc.encode_frame(image::Frame::new(img)).unwrap();
        }
        let mut bytes = std::fs::read(&gif).unwrap();
        bytes[6..8].copy_from_slice(&20_000u16.to_le_bytes());
        bytes[8..10].copy_from_slice(&20_000u16.to_le_bytes());
        std::fs::write(&gif, &bytes).unwrap();
        let why = SequenceSource::open(&gif, 25.0, Playback::default())
            .err()
            .unwrap()
            .to_string();
        assert!(why.contains("too big to open"), "{why}");
        // Up to the limit a picture may open; past it, never.
        assert!(too_many_pixels(10_000, 10_000).is_none());
        assert!(too_many_pixels(10_000, 10_001).is_some());
        assert!(too_many_pixels(u32::MAX, u32::MAX).is_some());
    }

    #[test]
    fn a_long_gif_keeps_only_the_frames_that_fit_in_memory() {
        let mut gif = Vec::new();
        {
            let mut enc = image::codecs::gif::GifEncoder::new(&mut gif);
            for v in 0..6u8 {
                let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([v, v, v, 255]));
                enc.encode_frame(image::Frame::new(img)).unwrap();
            }
        }
        // Frames of 64 bytes against a budget of 200: four are kept (the fourth crosses it),
        // and the fifth and sixth are never decoded.
        let mut seen = 0usize;
        let clip = Clip::read_gif_within(std::io::Cursor::new(&gif), MAX_FRAMES, 200, |f| {
            seen += 1;
            f
        })
        .unwrap();
        assert_eq!(clip.frames.len(), 4);
        assert_eq!(seen, 4);
        // Within the real budget every frame stays.
        let all = Clip::read_gif(std::io::Cursor::new(&gif), MAX_FRAMES, fit_width).unwrap();
        assert_eq!(all.frames.len(), 6);
    }

    #[test]
    fn folder_and_gif_sources() {
        let dir = tempfile::tempdir().unwrap();
        let seq = dir.path().join("seq");
        std::fs::create_dir(&seq).unwrap();
        for i in 0..3 {
            image::RgbaImage::from_pixel(4, 2, image::Rgba([i * 50, 0, 0, 255]))
                .save(seq.join(format!("frame_{i:03}.png")))
                .unwrap();
        }
        std::fs::write(seq.join("notes.txt"), "ignored").unwrap();
        let mut s = SequenceSource::open(&seq, 10.0, Playback::default()).unwrap();
        assert!(s.is_live());
        assert_eq!(s.frame(0.0).unwrap().pixel(0, 0)[0], 0);
        assert_eq!(s.frame(0.15).unwrap().pixel(0, 0)[0], 50);
        assert_eq!(s.frame(0.35).unwrap().pixel(0, 0)[0], 0, "looped");
        let mut once = Playback::default();
        once.looping = false;
        s.set_playback(&once);
        assert_eq!(
            s.frame(5.0).unwrap().pixel(0, 0)[0],
            100,
            "holds the last frame"
        );
        once.restart_token = 1;
        s.set_playback(&once);
        assert_eq!(s.position(), 0.0);

        // GIF with two frames.
        let gif = dir.path().join("anim.gif");
        {
            let file = std::fs::File::create(&gif).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(file);
            enc.set_repeat(image::codecs::gif::Repeat::Infinite)
                .unwrap();
            for v in [10u8, 200u8] {
                let img = image::RgbaImage::from_pixel(3, 3, image::Rgba([v, v, v, 255]));
                let f =
                    image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(200, 1));
                enc.encode_frame(f).unwrap();
            }
        }
        let mut g = SequenceSource::open(&gif, 25.0, Playback::default()).unwrap();
        assert_eq!(g.frame(0.0).unwrap().pixel(0, 0)[0], 10);
        assert_eq!(g.frame(0.25).unwrap().pixel(0, 0)[0], 200);

        let empty = dir.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        assert!(SequenceSource::open(&empty, 25.0, Playback::default()).is_err());
        assert!(
            SequenceSource::open(&dir.path().join("missing"), 25.0, Playback::default()).is_err()
        );
        std::fs::write(dir.path().join("bad.gif"), b"GIF89a junk").unwrap();
        assert!(
            SequenceSource::open(&dir.path().join("bad.gif"), 25.0, Playback::default()).is_err()
        );
        let single = SequenceSource::new(
            Clip::constant_rate(vec![frame(1)], 1.0),
            Playback::default(),
        );
        assert!(!single.is_live());
    }

    #[test]
    fn oversized_frames_are_scaled_down() {
        let big = Frame::from_fn(4000, 1000, |x, _| [(x % 256) as u8, 0, 0, 255]);
        let small = fit_width(big);
        assert_eq!((small.width, small.height), (1920, 480));
        assert_eq!(fit_width(Frame::solid(10, 10, [0; 4])).width, 10);
    }

    #[test]
    fn parallel_folder_load_preserves_frame_order_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let seq = dir.path().join("many");
        std::fs::create_dir(&seq).unwrap();
        for i in 0..8u8 {
            image::RgbaImage::from_pixel(2, 2, image::Rgba([i * 20, i, 0, 255]))
                .save(seq.join(format!("frame_{i:03}.png")))
                .unwrap();
        }
        let mut s = SequenceSource::open(&seq, 10.0, Playback::default()).unwrap();
        for i in 0..8u8 {
            let f = s.frame(f64::from(i) * 0.1 + 0.01).unwrap();
            assert_eq!(f.pixel(0, 0), [i * 20, i, 0, 255]);
        }
        // Corrupt file in the middle reports error cleanly.
        std::fs::write(seq.join("frame_005.png"), b"not a png").unwrap();
        assert!(SequenceSource::open(&seq, 10.0, Playback::default()).is_err());
    }

    #[test]
    fn folder_sequence_applies_all_eight_exif_orientations() {
        let dir = tempfile::tempdir().unwrap();
        for orientation in 1u16..=8 {
            let p = dir.path().join(format!("o{orientation}.jpg"));
            std::fs::write(&p, jpeg_with_orientation(orientation)).unwrap();
            let f = load_oriented_frame(&p).unwrap();
            let expected_size = if orientation >= 5 { (2, 4) } else { (4, 2) };
            assert_eq!(
                (f.width, f.height),
                expected_size,
                "EXIF orientation {orientation} dimensions"
            );
        }
        // Orientation 6 (Rotate 90 CW) turns 4x2 (red at (0,0)) into 2x4 (red at top-right (1,0)).
        let p6 = dir.path().join("o6.jpg");
        let f6 = load_oriented_frame(&p6).unwrap();
        assert!(f6.pixel(1, 0)[0] > 180 && f6.pixel(0, 0)[1] > 120);
    }

    #[test]
    fn a_photo_is_upright_and_its_longest_side_is_shrunk_to_4096() {
        let dir = tempfile::tempdir().unwrap();
        // A phone photo taken upright (EXIF direction 6) stands upright, as its thumbnail does.
        let p6 = dir.path().join("o6.jpg");
        std::fs::write(&p6, jpeg_with_orientation(6)).unwrap();
        let f6 = load_photo(&p6).unwrap();
        assert_eq!((f6.width, f6.height), (2, 4));
        assert!(f6.pixel(1, 0)[0] > 180 && f6.pixel(0, 0)[1] > 120);
        // Small enough photos keep their size; sequences still stop at 1920 wide.
        assert_eq!(photo_size(4096, 3000), None);
        assert_eq!(photo_size(100, 100), None);
        // Over 4096 on the long side, upright or flat, the long side becomes 4096.
        assert_eq!(photo_size(8000, 6000), Some((4096, 3072)));
        assert_eq!(photo_size(6000, 8000), Some((3072, 4096)));
        assert_eq!(photo_size(9000, 1), Some((4096, 1)));
        // A tall photo, from a file: its height was never limited before.
        let tall = dir.path().join("tall.png");
        image::RgbaImage::from_fn(60, 5000, |_, y| {
            image::Rgba([if y < 2500 { 255 } else { 0 }, 0, 0, 255])
        })
        .save(&tall)
        .unwrap();
        let f = load_photo(&tall).unwrap();
        assert_eq!((f.width, f.height), (49, 4096));
        assert!(f.pixel(24, 100)[0] > 250 && f.pixel(24, 4000)[0] < 5);
        // The same file as a frame of a sequence keeps the sequence's rule (width only).
        let seq = load_oriented_frame(&tall).unwrap();
        assert_eq!((seq.width, seq.height), (60, 5000));
    }

    #[test]
    fn folder_sequence_keeps_budget_ahead_of_playhead_without_2000_cap() {
        let dir = tempfile::tempdir().unwrap();
        let seq = dir.path().join("streamed");
        std::fs::create_dir(&seq).unwrap();
        // Each 8x8 frame is 256 bytes; a 768-byte budget holds 3 frames ahead of the playhead.
        for i in 0..10u8 {
            image::RgbaImage::from_pixel(8, 8, image::Rgba([i * 25, 0, 0, 255]))
                .save(seq.join(format!("f_{i:03}.png")))
                .unwrap();
        }
        let mut s = SequenceSource::open_with_budget(&seq, 10.0, Playback::default(), 768).unwrap();
        if let Backing::Folder(ref f) = s.backing {
            assert!(
                f.cache_bytes <= 768,
                "initial cache {} <= 768",
                f.cache_bytes
            );
        }
        for i in 0..10u8 {
            let f = s.frame(f64::from(i) * 0.1 + 0.01).unwrap();
            assert_eq!(f.pixel(0, 0)[0], i * 25);
        }
        if let Backing::Folder(ref f) = s.backing {
            assert!(
                f.cache_bytes <= 768 + 256,
                "streaming cache {} stays bounded near budget",
                f.cache_bytes
            );
        }
    }
}
