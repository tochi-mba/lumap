//! Frame sources: where the pixels a surface samples come from.
//!
//! A [`Frame`] is a plain RGBA8 bitmap. Sources produce frames; the renderers consume them.
//! Keeping this crate GPU-free means every source, including the live inputs, has a mockable,
//! testable interface. Platform-specific protocols live behind [`live_input`]; nothing else in
//! the workspace mentions a platform.

#![forbid(unsafe_code)]

pub mod audio;
pub mod banner;
pub mod clock;
pub mod companion;
pub mod generator;
pub mod instep;
pub mod live_input;
pub mod notice_glow;
pub mod now_playing;
pub mod overlay;
pub mod pattern;
pub mod record;
pub mod room_edges;
pub mod sequence;
#[cfg(feature = "spout")]
pub mod spout;
pub mod status;
pub mod timepiece;
pub mod video;

use live_input::camera::CameraBackend;
use lumap_core::project::{Playback, Project, Source, SourceKind};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An RGBA8 bitmap, straight (non-premultiplied) alpha, rows top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// The fewest pixels worth sharing out between threads: under this, starting the threads costs
/// more than they save.
const SHARE_FROM_PIXELS: u32 = 128 * 128;

/// The most threads one picture is shared between.
const MOST_WORKERS: usize = 4;

/// How many threads draw a picture of this size: one for a small picture or a computer with
/// one processor, else as many as it has, up to [`MOST_WORKERS`].
fn workers_for(width: u32, height: u32) -> usize {
    static PROCESSORS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    if width.saturating_mul(height) < SHARE_FROM_PIXELS {
        return 1;
    }
    let processors = *PROCESSORS.get_or_init(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    processors.min(MOST_WORKERS).min(height as usize)
}

/// Fills whole rows of RGBA pixels, `width` wide, the first of them row `first` of the picture.
fn fill_rows(rows: &mut [u8], width: u32, first: u32, f: &impl Fn(u32, u32) -> [u8; 4]) {
    let row = width as usize * 4;
    for (y, line) in (first..).zip(rows.chunks_exact_mut(row)) {
        for (x, pixel) in (0..width).zip(line.chunks_exact_mut(4)) {
            pixel.copy_from_slice(&f(x, y));
        }
    }
}

impl Frame {
    /// Creates a frame filled with one colour.
    pub fn solid(width: u32, height: u32, rgba: [u8; 4]) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        Self {
            width: w,
            height: h,
            rgba: rgba.repeat((w * h) as usize),
        }
    }

    /// Builds a frame from a per-pixel function.
    pub fn from_fn(width: u32, height: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        let mut rgba = vec![0; (w * h * 4) as usize];
        fill_rows(&mut rgba, w, 0, &f);
        Self {
            width: w,
            height: h,
            rgba,
        }
    }

    /// Builds a frame from a per-pixel function with its rows shared out between a few
    /// threads: the same picture as [`Frame::from_fn`], sooner. For pictures drawn again every
    /// frame of a show, where the time they take is time the show does not have.
    pub fn from_fn_shared(width: u32, height: u32, f: impl Fn(u32, u32) -> [u8; 4] + Sync) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        let workers = workers_for(w, h);
        if workers < 2 {
            return Self::from_fn(w, h, f);
        }
        let mut rgba = vec![0; (w * h * 4) as usize];
        let rows = (h as usize).div_ceil(workers);
        let band = rows * w as usize * 4;
        std::thread::scope(|scope| {
            let mut bands = rgba.chunks_mut(band).enumerate();
            // The first band is drawn here, so a frame costs one thread fewer.
            let first = bands.next();
            for (i, part) in bands {
                let f = &f;
                scope.spawn(move || fill_rows(part, w, (i * rows) as u32, f));
            }
            if let Some((_, part)) = first {
                fill_rows(part, w, 0, &f);
            }
        });
        Self {
            width: w,
            height: h,
            rgba,
        }
    }

    /// Pixel at integer coordinates, clamped to the edge.
    pub fn pixel(&self, x: i64, y: i64) -> [u8; 4] {
        let x = x.clamp(0, i64::from(self.width) - 1) as usize;
        let y = y.clamp(0, i64::from(self.height) - 1) as usize;
        let i = (y * self.width as usize + x) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Bilinear sample at normalised `(u, v)`, clamped to the edge, returning `[0,1]` floats.
    pub fn sample_bilinear(&self, u: f64, v: f64) -> [f64; 4] {
        let fx = u.clamp(0.0, 1.0) * f64::from(self.width) - 0.5;
        let fy = v.clamp(0.0, 1.0) * f64::from(self.height) - 0.5;
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = fx - x0;
        let ty = fy - y0;
        let (x0, y0) = (x0 as i64, y0 as i64);
        let p00 = self.pixel(x0, y0);
        let p10 = self.pixel(x0 + 1, y0);
        let p01 = self.pixel(x0, y0 + 1);
        let p11 = self.pixel(x0 + 1, y0 + 1);
        let mut out = [0.0; 4];
        for c in 0..4 {
            let top = f64::from(p00[c]) * (1.0 - tx) + f64::from(p10[c]) * tx;
            let bottom = f64::from(p01[c]) * (1.0 - tx) + f64::from(p11[c]) * tx;
            out[c] = (top * (1.0 - ty) + bottom * ty) / 255.0;
        }
        out
    }

    /// True when dimensions and buffer length agree.
    pub fn is_consistent(&self) -> bool {
        self.rgba.len() == (self.width as usize) * (self.height as usize) * 4
    }

    /// Loads a PNG or JPEG from disk.
    pub fn load(path: &Path) -> Result<Self, SourceError> {
        let img =
            image::open(path).map_err(|e| SourceError::Image(path.to_path_buf(), e.to_string()))?;
        let rgba = img.to_rgba8();
        Ok(Self {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        })
    }
}

/// Errors from resolving sources.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// An image could not be read or decoded.
    #[error("cannot load image {0}: {1}")]
    Image(PathBuf, String),
    /// The source kind is not available on this platform or build.
    #[error("source {0:?} needs the {1} feature, which this build lacks")]
    Unavailable(String, &'static str),
    /// A video could not be probed or decoded.
    #[error("cannot play video {0}: {1}")]
    Video(PathBuf, String),
    /// A song could not be probed or decoded.
    #[error("cannot use the song {0}: {1}")]
    Audio(PathBuf, String),
}

/// Anything that can produce frames over time.
pub trait FrameSource: Send {
    /// The frame to show at frame-clock time `t` (seconds since the show started), or `None`
    /// while nothing is available yet (a Spout sender that has not started, for instance).
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>>;
    /// True when the source changes between calls, so the renderer should re-upload.
    fn is_live(&self) -> bool {
        false
    }
    /// Adopts new transport settings. Static sources ignore this.
    fn set_playback(&mut self, _playback: &Playback) {}
    /// Adopts changed settings that do not need the file reopened (generator speed and
    /// colour). Other sources ignore this.
    fn configure(&mut self, _kind: &SourceKind) {}
    /// Why the source shows a stand-in instead of a picture of its own, while it does. Only
    /// sources that open in the background (cameras) ever say.
    fn standby(&self) -> Option<Standby> {
        None
    }
    /// True when the source loses nothing by not being asked for a frame while nothing shows
    /// it: its picture depends on the time alone (a generator), it makes its pictures by
    /// itself, or it can find its place again (a film, which seeks to where its clock says
    /// when it is shown again). A camera and a Spout sender must be kept going, so they say
    /// no.
    fn rests(&self) -> bool {
        false
    }
    /// Told, in place of [`frame`](Self::frame), that nothing shows it at frame-clock time `t`
    /// while it rests. A source that keeps something running can let it go here.
    fn rest(&mut self, _t: f64) {}
    /// How late its picture is, in seconds: how far what it shows is behind where it should
    /// be by its own clock. Only a source that plays a file ever falls behind.
    fn behind(&self) -> f64 {
        0.0
    }
    /// Moves the playhead to `seconds` (kept inside the file) and returns where it went; the
    /// picture there follows within a frame or two, paused or not. `None` for a source that
    /// cannot seek.
    fn seek(&mut self, _seconds: f64) -> Option<f64> {
        None
    }
    /// The playhead and the length of the file, in seconds, for a source that can seek.
    fn playhead(&self) -> Option<(f64, Option<f64>)> {
        None
    }
}

/// Why a live source shows a stand-in (black, or its last picture) instead of its own picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standby {
    /// It is being opened and nothing has gone wrong: its picture is a moment away.
    Starting,
    /// It would not open, or it stopped, and is tried again by itself. The message says why.
    Retrying(String),
}

/// A source that always returns the same frame.
pub struct StaticSource(pub Arc<Frame>);

impl FrameSource for StaticSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(Arc::clone(&self.0))
    }
}

/// Resolves a project-relative path.
pub fn resolve(path: &str, base_dir: &Path) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

/// Resolution used for generated patterns and solids.
pub const PATTERN_SIZE: (u32, u32) = (1024, 1024);

/// Builds the frame source for one project source.
///
/// `base_dir` resolves relative image paths; it should be the project file's folder.
pub fn open_source(source: &Source, base_dir: &Path) -> Result<Box<dyn FrameSource>, SourceError> {
    open_source_with(source, base_dir, &live_input::camera::backend())
}

/// [`open_source`] with cameras reached through `cameras` instead of the platform's own.
///
/// A camera is never opened here: its source returns at once and starts the camera on a thread
/// of its own when it is first polled (see [`live_input::camera::open_source`]). A camera
/// source that names no camera is the first camera here, where no show is known;
/// [`SourceSet`] gives it the show's camera.
// One arm per kind of source: longer, not harder to read.
#[allow(clippy::too_many_lines)]
pub fn open_source_with(
    source: &Source,
    base_dir: &Path,
    cameras: &Arc<dyn CameraBackend>,
) -> Result<Box<dyn FrameSource>, SourceError> {
    let (w, h) = PATTERN_SIZE;
    match &source.kind {
        SourceKind::TestPattern { pattern } => Ok(Box::new(StaticSource(Arc::new(
            pattern::generate(*pattern, w, h),
        )))),
        SourceKind::Solid { color } => {
            let c = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            Ok(Box::new(StaticSource(Arc::new(Frame::solid(16, 16, c)))))
        }
        SourceKind::Image { path } => Ok(Box::new(StaticSource(Arc::new(Frame::load(&resolve(
            path, base_dir,
        ))?)))),
        SourceKind::Spout { sender } => {
            live_input::open(&source.id, live_input::Provider::Spout, sender)
        }
        SourceKind::Camera { device } => Ok(live_input::camera::open_source_with(
            Arc::clone(cameras),
            device,
        )),
        SourceKind::Room { .. }
        | SourceKind::Paint { .. }
        | SourceKind::RoomView { .. }
        | SourceKind::RoomEdges { .. } => Ok(Box::new(StaticSource(Arc::new(Frame::solid(
            16,
            16,
            [0, 0, 0, 0],
        ))))),
        SourceKind::Video { path, playback } => Ok(Box::new(video::VideoSource::open(
            video::Tools::from_env(),
            &resolve(path, base_dir),
            *playback,
        )?)),
        SourceKind::Sequence {
            path,
            fps,
            playback,
        } => Ok(Box::new(sequence::SequenceSource::open(
            &resolve(path, base_dir),
            *fps,
            *playback,
        )?)),
        SourceKind::Generator {
            pattern,
            speed,
            color,
        } => Ok(Box::new(generator::GeneratorSource::new(
            *pattern, *speed, *color,
        ))),
        SourceKind::Clock {
            face,
            seconds,
            hours24,
            color,
            glow,
            wide,
        } => Ok(Box::new(timepiece::ClockSource::new(
            timepiece::Look {
                face: *face,
                seconds: *seconds,
                hours24: *hours24,
                color: *color,
                glow: *glow,
                wide: *wide,
            },
            timepiece::wall_clock(),
        ))),
        kind @ SourceKind::Notifications { .. } => Ok(Box::new(banner::BannerSource::new(
            banner::Look::of(kind).unwrap_or_default(),
        ))),
        kind @ SourceKind::NoticeGlow { .. } => Ok(Box::new(notice_glow::NoticeGlowSource::new(
            notice_glow::Look::of(kind).unwrap_or_default(),
        ))),
        SourceKind::DeviceStatus(look) => {
            Ok(Box::new(status::DeviceStatusSource::new(look.clone())))
        }
        SourceKind::NowPlaying(look) => {
            Ok(Box::new(now_playing::NowPlayingSource::new(look.clone())))
        }
    }
}

/// All of a project's sources, opened and ready to be polled each frame.
pub struct SourceSet {
    sources: HashMap<String, Box<dyn FrameSource>>,
    cache: HashMap<String, Arc<Frame>>,
    time: f64,
    /// The camera each camera source shows, by source id.
    cameras: HashMap<String, String>,
    /// Where cameras are reached, for a camera source that has to change camera.
    backend: Arc<dyn CameraBackend>,
    /// Each scanned projector's share of the room view, by output id (see
    /// [`SourceSet::set_room_mesh`]).
    room_meshes: HashMap<String, Arc<lumap_core::warp::WarpMesh>>,
    /// Smoothed frame-render time in milliseconds per source id.
    source_ms: HashMap<String, f32>,
}

/// The camera a camera source shows: the one it names, or the show's camera when it names none
/// (the camera chosen in Setup). Still empty when the show has chosen none either, which opens
/// the first camera the system lists.
fn camera_shown<'a>(project: &'a Project, device: &'a str) -> &'a str {
    if device.is_empty() {
        &project.camera.device
    } else {
        device
    }
}

impl SourceSet {
    /// Opens every source in the project. Sources that fail to open are reported and
    /// replaced with a magenta "missing" frame so the show keeps running.
    ///
    /// Cameras are the exception: one can take seconds to answer, so it is opened on a thread
    /// of its own once the set is polled, shows black until its first picture arrives, and is
    /// tried again by itself for as long as it will not open. It is never reported here. A
    /// camera source that names no camera shows the show's camera (`project.camera.device`),
    /// and [`SourceSet::sync`] moves it along when the show chooses another.
    pub fn open(project: &Project, base_dir: &Path) -> (Self, Vec<SourceError>) {
        Self::open_with(project, base_dir, &live_input::camera::backend())
    }

    /// [`SourceSet::open`] with cameras reached through `cameras` instead of the platform's own.
    pub fn open_with(
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
    ) -> (Self, Vec<SourceError>) {
        let mut sources: HashMap<String, Box<dyn FrameSource>> = HashMap::new();
        let mut errors = Vec::new();
        let mut shown = HashMap::new();
        for s in &project.sources {
            let opened = if let SourceKind::Camera { device } = &s.kind {
                let device = camera_shown(project, device);
                shown.insert(s.id.clone(), device.to_string());
                Ok(live_input::camera::open_source_with(
                    Arc::clone(cameras),
                    device,
                ))
            } else {
                open_source_with(s, base_dir, cameras)
            };
            match opened {
                Ok(src) => {
                    sources.insert(s.id.clone(), src);
                }
                Err(e) => {
                    log::warn!("source {:?}: {e}", s.id);
                    errors.push(e);
                    sources.insert(
                        s.id.clone(),
                        Box::new(StaticSource(Arc::new(missing_frame()))),
                    );
                }
            }
        }
        (
            Self {
                sources,
                cache: HashMap::new(),
                time: 0.0,
                cameras: shown,
                backend: Arc::clone(cameras),
                room_meshes: HashMap::new(),
                source_ms: HashMap::new(),
            },
            errors,
        )
    }

    /// Takes over from `old`, the set this one replaces, every camera source this set shows the
    /// same way (same source id, same camera): its running stream and its last picture move
    /// across, so reopening a show's sources after an edit elsewhere does not restart a camera
    /// that is already sending pictures.
    pub fn keep_cameras(&mut self, old: &mut Self) {
        for (id, device) in &self.cameras {
            if old.cameras.get(id) != Some(device) {
                continue;
            }
            if let Some(source) = old.sources.remove(id) {
                old.cameras.remove(id);
                self.sources.insert(id.clone(), source);
                if let Some(frame) = old.cache.remove(id) {
                    self.cache.insert(id.clone(), frame);
                }
            }
        }
    }

    /// Why a source shows a stand-in instead of its own picture: a camera that is still
    /// starting, or one that is away and being tried again. `None` for every source that has
    /// its picture, and for unknown ids.
    pub fn standby(&self, id: &str) -> Option<Standby> {
        self.sources.get(id).and_then(|s| s.standby())
    }

    /// How late a source's picture is, in seconds (see [`FrameSource::behind`]); zero for
    /// unknown ids.
    pub fn behind(&self, id: &str) -> f64 {
        self.sources.get(id).map_or(0.0, |s| s.behind())
    }

    /// Sources whose picture is more than [`instep::LATE`] seconds behind their clock, sorted
    /// worst-first as `(id, behind_seconds)`.
    #[must_use]
    pub fn lagging_videos(&self) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = self
            .sources
            .iter()
            .filter_map(|(id, src)| {
                let behind = src.behind();
                (behind > instep::LATE).then(|| (id.clone(), behind))
            })
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Moves a source's playhead (see [`FrameSource::seek`]); `None` for an unknown id or a
    /// source that cannot seek.
    pub fn seek(&mut self, id: &str, seconds: f64) -> Option<f64> {
        if !seconds.is_finite() {
            return None;
        }
        self.sources.get_mut(id)?.seek(seconds)
    }

    /// A source's playhead and length, in seconds (see [`FrameSource::playhead`]).
    pub fn playhead(&self, id: &str) -> Option<(f64, Option<f64>)> {
        self.sources.get(id)?.playhead()
    }

    /// Sets the frame-clock time (seconds) that the next poll renders at.
    pub fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    /// Frame-clock time of the last poll.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Polls every source once; call at the start of each rendered frame.
    pub fn poll(&mut self) {
        self.poll_shown(|_| true);
    }

    /// Polls the sources `shown` says are on show, and every source that has to be kept going
    /// whether it is seen or not, or has no picture yet. A source that
    /// [rests](FrameSource::rests) while nothing shows it keeps its last picture: a show with
    /// dozens of looks stacked dark on a surface only pays for the ones that are lit.
    pub fn poll_shown(&mut self, shown: impl Fn(&str) -> bool) {
        for (id, src) in &mut self.sources {
            if src.rests() && self.cache.contains_key(id) && !shown(id) {
                src.rest(self.time);
                self.source_ms.remove(id);
                continue;
            }
            let started = std::time::Instant::now();
            if let Some(f) = src.frame(self.time) {
                let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
                self.source_ms
                    .entry(id.clone())
                    .and_modify(|prev| *prev = *prev * 0.8 + elapsed_ms * 0.2)
                    .or_insert(elapsed_ms);
                self.cache.insert(id.clone(), f);
            }
        }
    }

    /// Returns the heaviest polled sources `(id, ms_per_frame)` sorted slowest-first (minimum
    /// `0.5 ms` so trivial static/resting sources stay quiet).
    #[must_use]
    pub fn heaviest_sources(&self, limit: usize) -> Vec<(&str, f32)> {
        let mut ranked: Vec<(&str, f32)> = self
            .source_ms
            .iter()
            .filter_map(|(id, &ms)| (ms >= 0.5).then_some((id.as_str(), ms)))
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        ranked.truncate(limit);
        ranked
    }

    /// Advances the clock to `t` and polls.
    pub fn poll_at(&mut self, t: f64) {
        self.set_time(t);
        self.poll();
    }

    /// Pushes the project's current transport and generator settings into every live
    /// source, so inspector, OSC and cue changes take effect without reopening files.
    ///
    /// Camera content follows its camera here too: when the show chooses another camera (or
    /// the source names another), the source lets the old one go and starts the new one, on a
    /// thread of its own like any camera, black until its first picture arrives.
    pub fn sync(&mut self, project: &Project) {
        for s in &project.sources {
            if let SourceKind::Camera { device } = &s.kind {
                let device = camera_shown(project, device);
                if self.cameras.get(&s.id).is_some_and(|shown| shown != device) {
                    self.cameras.insert(s.id.clone(), device.to_string());
                    self.sources.insert(
                        s.id.clone(),
                        live_input::camera::open_source_with(Arc::clone(&self.backend), device),
                    );
                }
                continue;
            }
            if let Some(src) = self.sources.get_mut(&s.id) {
                if let Some(pb) = s.kind.playback() {
                    src.set_playback(pb);
                }
                src.configure(&s.kind);
            }
        }
    }

    /// Latest frame for a source id, if it has produced one.
    pub fn frame(&self, id: &str) -> Option<&Arc<Frame>> {
        self.cache.get(id)
    }

    /// Ids of sources that change over time.
    pub fn live_ids(&self) -> Vec<String> {
        self.sources
            .iter()
            .filter(|(_, s)| s.is_live())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Zero-allocation check for whether any open source changes over time.
    #[must_use]
    pub fn has_live(&self) -> bool {
        self.sources.values().any(|s| s.is_live())
    }

    /// True when the source exists in this set.
    pub fn contains(&self, id: &str) -> bool {
        self.sources.contains_key(id)
    }

    /// Sets the mesh a room view draws through on output `output`: projector positions with
    /// camera texture coordinates, built from that projector's scan. `None` forgets it, and a
    /// room view then shows nothing there.
    pub fn set_room_mesh(&mut self, output: &str, mesh: Option<Arc<lumap_core::warp::WarpMesh>>) {
        match mesh {
            Some(m) => {
                self.room_meshes.insert(output.to_string(), m);
            }
            None => {
                self.room_meshes.remove(output);
            }
        }
    }

    /// The mesh a room view draws through on output `output`, once its scan is in.
    pub fn room_mesh(&self, output: &str) -> Option<&Arc<lumap_core::warp::WarpMesh>> {
        self.room_meshes.get(output)
    }

    /// Replaces or adds a source at runtime (used by the editor when a source is edited).
    pub fn insert(&mut self, id: String, source: Box<dyn FrameSource>) {
        self.cache.remove(&id);
        self.cameras.remove(&id);
        self.source_ms.remove(&id);
        self.sources.insert(id, source);
    }
}

/// The frame shown for a source that failed to open: an unmistakable magenta/black checker.
pub fn missing_frame() -> Frame {
    Frame::from_fn(64, 64, |x, y| {
        if ((x / 8) + (y / 8)) % 2 == 0 {
            [255, 0, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    })
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::TestPattern;

    #[test]
    fn solid_and_from_fn() {
        let f = Frame::solid(2, 2, [1, 2, 3, 4]);
        assert!(f.is_consistent());
        assert_eq!(f.pixel(1, 1), [1, 2, 3, 4]);
        assert_eq!(f.pixel(-5, 99), [1, 2, 3, 4], "clamped");
        let g = Frame::from_fn(3, 1, |x, _| [x as u8, 0, 0, 255]);
        assert_eq!(g.pixel(2, 0), [2, 0, 0, 255]);
        assert_eq!(Frame::solid(0, 0, [0; 4]).width, 1);
        let mut bad = Frame::solid(2, 2, [0; 4]);
        bad.rgba.pop();
        assert!(!bad.is_consistent());
    }

    #[test]
    fn rows_shared_between_threads_make_the_same_picture() {
        let pixel = |x: u32, y: u32| [x as u8, y as u8, (x ^ y) as u8, 255];
        // Too small to share, a size the looks use, and rows that do not divide evenly.
        for (w, h) in [(0, 0), (3, 1), (5, 7), (256, 256), (300, 131), (128, 129)] {
            let shared = Frame::from_fn_shared(w, h, pixel);
            assert_eq!(shared, Frame::from_fn(w, h, pixel), "{w}x{h}");
            assert!(shared.is_consistent());
        }
        assert_eq!(
            workers_for(64, 64),
            1,
            "a small picture is not worth the threads"
        );
        assert!((1..=MOST_WORKERS).contains(&workers_for(256, 256)));
        assert_eq!(workers_for(40_000, 1), 1, "never more threads than rows");
    }

    #[test]
    fn bilinear_sampling_interpolates_and_clamps() {
        let f = Frame::from_fn(2, 1, |x, _| {
            if x == 0 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        let mid = f.sample_bilinear(0.5, 0.5);
        assert!((mid[0] - 0.5).abs() < 1e-9);
        assert_eq!(f.sample_bilinear(0.0, 0.5)[0], 0.0);
        assert_eq!(f.sample_bilinear(1.0, 0.5)[0], 1.0);
        assert_eq!(f.sample_bilinear(-3.0, 9.0)[0], 0.0);
        assert_eq!(
            f.sample_bilinear(0.25, 0.5)[0],
            0.0,
            "pixel centre of the first texel"
        );
        assert!((f.sample_bilinear(0.375, 0.5)[0] - 0.25).abs() < 1e-9);
    }

    #[test]
    fn image_round_trip_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("img.png");
        let img = image::RgbaImage::from_fn(4, 3, |x, y| {
            image::Rgba([x as u8 * 10, y as u8 * 10, 7, 255])
        });
        img.save(&path).unwrap();
        let f = Frame::load(&path).unwrap();
        assert_eq!((f.width, f.height), (4, 3));
        assert_eq!(f.pixel(3, 2), [30, 20, 7, 255]);
        let err = Frame::load(&dir.path().join("nope.png")).unwrap_err();
        assert!(err.to_string().contains("cannot load image"));
        std::fs::write(dir.path().join("junk.png"), b"not a png").unwrap();
        assert!(Frame::load(&dir.path().join("junk.png")).is_err());

        // open_source resolves relative paths against base_dir.
        let src = Source {
            id: "i".into(),
            kind: SourceKind::Image {
                path: "img.png".into(),
            },
        };
        let mut s = open_source(&src, dir.path()).unwrap();
        assert_eq!(s.frame(0.0).unwrap().width, 4);
        assert!(!s.is_live());
        let abs = Source {
            id: "i".into(),
            kind: SourceKind::Image {
                path: path.to_string_lossy().into(),
            },
        };
        assert!(open_source(&abs, Path::new("/elsewhere")).is_ok());
    }

    #[test]
    fn open_source_kinds() {
        let pat = Source {
            id: "p".into(),
            kind: SourceKind::TestPattern {
                pattern: TestPattern::Grid,
            },
        };
        let mut s = open_source(&pat, Path::new(".")).unwrap();
        assert_eq!(s.frame(0.0).unwrap().width, PATTERN_SIZE.0);
        let solid = Source {
            id: "s".into(),
            kind: SourceKind::Solid {
                color: [1.0, 0.5, 0.0, 2.0],
            },
        };
        let mut s = open_source(&solid, Path::new(".")).unwrap();
        assert_eq!(s.frame(0.0).unwrap().pixel(0, 0), [255, 128, 0, 255]);
        let spout = Source {
            id: "sp".into(),
            kind: SourceKind::Spout {
                sender: String::new(),
            },
        };
        let r = open_source(&spout, Path::new("."));
        if cfg!(feature = "spout") {
            assert!(r.is_ok());
        } else {
            let e = r.err().unwrap();
            assert!(matches!(e, SourceError::Unavailable(_, "spout")));
            assert!(e.to_string().contains("spout"));
        }
    }

    #[test]
    fn new_kinds_open_and_playback_syncs() {
        let dir = tempfile::tempdir().unwrap();
        let seq = dir.path().join("frames");
        std::fs::create_dir(&seq).unwrap();
        for i in 0..2 {
            image::RgbaImage::from_pixel(2, 2, image::Rgba([i * 100, 0, 0, 255]))
                .save(seq.join(format!("{i}.png")))
                .unwrap();
        }
        let mut p = Project::default();
        p.sources.push(Source {
            id: "seq".into(),
            kind: SourceKind::Sequence {
                path: "frames".into(),
                fps: 10.0,
                playback: Playback::default(),
            },
        });
        p.sources.push(Source {
            id: "gen".into(),
            kind: SourceKind::Generator {
                pattern: lumap_core::project::GeneratorKind::Plasma,
                speed: 1.0,
                color: [1.0; 4],
            },
        });
        p.sources.push(Source {
            id: "vid".into(),
            kind: SourceKind::Video {
                path: "missing.mp4".into(),
                playback: Playback::default(),
            },
        });
        let (mut set, errors) = SourceSet::open(&p, dir.path());
        assert_eq!(errors.len(), 1, "the missing video fails: {errors:?}");
        assert!(errors[0].to_string().contains("missing.mp4"));
        assert!(set.contains("seq") && set.contains("gen") && !set.contains("nope"));
        set.poll_at(0.0);
        assert_eq!(set.time(), 0.0);
        assert_eq!(set.frame("seq").unwrap().pixel(0, 0)[0], 0);
        set.poll_at(0.15);
        assert_eq!(set.frame("seq").unwrap().pixel(0, 0)[0], 100);
        let g0 = Arc::clone(set.frame("gen").unwrap());
        set.poll_at(0.5);
        assert!(
            !Arc::ptr_eq(&g0, set.frame("gen").unwrap()),
            "generators animate"
        );
        assert_eq!(
            set.live_ids().len(),
            2,
            "sequence and generator are live, the fallback is not"
        );
        p.sources[0].kind.playback_mut().unwrap().paused = true;
        set.sync(&p);
        set.poll_at(1.0);
        let held = set.frame("seq").unwrap().pixel(0, 0)[0];
        set.poll_at(1.5);
        assert_eq!(set.frame("seq").unwrap().pixel(0, 0)[0], held);
        assert_eq!(
            resolve("/abs/x.png", Path::new("/base")),
            PathBuf::from("/abs/x.png")
        );
        assert_eq!(
            resolve("rel.png", Path::new("/base")),
            PathBuf::from("/base/rel.png")
        );
    }

    #[test]
    fn source_set_falls_back_and_polls() {
        let mut p = Project::default();
        p.sources.push(Source {
            id: "ok".into(),
            kind: SourceKind::Solid {
                color: [0.0, 0.0, 1.0, 1.0],
            },
        });
        p.sources.push(Source {
            id: "bad".into(),
            kind: SourceKind::Image {
                path: "missing.png".into(),
            },
        });
        let (mut set, errors) = SourceSet::open(&p, Path::new("."));
        assert_eq!(errors.len(), 1);
        assert!(set.frame("ok").is_none(), "nothing cached before poll");
        set.poll();
        assert_eq!(set.frame("ok").unwrap().pixel(0, 0), [0, 0, 255, 255]);
        assert_eq!(
            set.frame("bad").unwrap().pixel(0, 0),
            [255, 0, 255, 255],
            "magenta fallback"
        );
        assert!(set.frame("ghost").is_none());
        assert!(set.live_ids().is_empty());
        set.insert(
            "ok".into(),
            Box::new(StaticSource(Arc::new(Frame::solid(1, 1, [9; 4])))),
        );
        assert!(set.frame("ok").is_none(), "cache cleared on insert");
        set.poll();
        assert_eq!(set.frame("ok").unwrap().pixel(0, 0), [9; 4]);
        assert!(missing_frame().is_consistent());
    }

    /// Counts what it is asked: a picture, or to rest.
    struct Counted(Arc<std::sync::Mutex<(u32, Vec<f64>)>>);

    impl FrameSource for Counted {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            self.0.lock().unwrap().0 += 1;
            Some(Arc::new(Frame::solid(1, 1, [1; 4])))
        }
        fn rests(&self) -> bool {
            true
        }
        fn rest(&mut self, t: f64) {
            self.0.lock().unwrap().1.push(t);
        }
    }

    #[test]
    fn a_resting_source_is_told_so_instead_of_asked_for_a_picture() {
        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        let asked = Arc::new(std::sync::Mutex::new((0, Vec::new())));
        set.insert("film".into(), Box::new(Counted(Arc::clone(&asked))));
        set.set_time(1.0);
        set.poll_shown(|_| false);
        assert_eq!(
            asked.lock().unwrap().0,
            1,
            "polled once for a first picture"
        );
        for t in [2.0, 3.0] {
            set.set_time(t);
            set.poll_shown(|_| false);
        }
        assert_eq!(*asked.lock().unwrap(), (1, vec![2.0, 3.0]));
        set.poll_shown(|id| id == "film");
        assert_eq!(asked.lock().unwrap().0, 2, "shown again, asked again");
    }

    #[test]
    fn a_look_nobody_shows_rests_and_one_with_no_picture_is_polled_once() {
        use lumap_core::project::GeneratorKind;
        let mut p = Project::default();
        for id in ["lit", "dark"] {
            p.sources.push(Source {
                id: id.into(),
                kind: SourceKind::Generator {
                    pattern: GeneratorKind::Plasma,
                    speed: 1.0,
                    color: [1.0; 4],
                },
            });
        }
        p.sources.push(Source {
            id: "flat".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        let (mut set, _) = SourceSet::open(&p, Path::new("."));
        let lit = |id: &str| id == "lit";
        set.set_time(1.0);
        set.poll_shown(lit);
        let first: Vec<Arc<Frame>> = ["lit", "dark", "flat"]
            .iter()
            .map(|id| Arc::clone(set.frame(id).unwrap()))
            .collect();
        set.set_time(2.0);
        set.poll_shown(lit);
        assert!(
            !Arc::ptr_eq(set.frame("lit").unwrap(), &first[0]),
            "drawn again"
        );
        assert!(Arc::ptr_eq(set.frame("dark").unwrap(), &first[1]), "rested");
        assert!(
            set.frame("flat").is_some(),
            "a source that cannot rest is polled"
        );
        set.set_time(3.0);
        set.poll();
        assert!(
            !Arc::ptr_eq(set.frame("dark").unwrap(), &first[1]),
            "poll is everything"
        );
    }
}
