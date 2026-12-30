//! Frame sources: where the pixels a surface samples come from.
//!
//! A [`Frame`] is a plain RGBA8 bitmap. Sources produce frames; the renderers consume them.
//! Keeping this crate GPU-free means every source, including the live inputs, has a mockable,
//! testable interface. Platform-specific protocols live behind [`live_input`]; nothing else in
//! the workspace mentions a platform.

#![forbid(unsafe_code)]

pub mod ambient_post;
pub mod ambient_sound;
pub mod audio;
pub mod bands;
pub mod banner;
pub mod borrow_colour_src;
pub mod camera_hub;
pub mod cards;
pub mod clock;
pub mod companion;
pub mod companion_rig;
pub mod content_thread;
pub mod game_sfx;
pub mod generator;
pub mod glyphs;
pub mod illusion;
pub mod instep;
pub mod jukebox;
pub mod last_light_src;
pub mod light_shapes;
pub mod live_input;
pub mod local_path;
pub mod notice_glow;
pub mod now_playing;
pub mod overlay;
pub mod pattern;
pub mod pet;
pub mod pet_draw;
pub mod phase;
mod pool;
mod pulse;
pub use pulse::AudioPulse;
pub use song_lock::SongPlace;
mod hour;
pub use hour::ShowHour;
pub mod record;
pub mod recorder;
pub mod room_edges;
pub mod room_light;
pub mod room_note;
pub mod sequence;
pub mod sequence_late;
pub mod showcase;
pub mod showmaker;
pub mod solid_soft;
mod song_lock;
pub mod soundscape;
pub mod spatial_menu;
#[cfg(feature = "spout")]
pub use live_input::spout;
mod late;
mod mend;
pub mod status;
pub mod still;
pub mod style_pack;
pub use late::Hold;
pub mod text_mask;
pub mod timepiece;
mod turns_src;
pub mod video;
pub mod voice;
pub mod widget;

use live_input::camera::CameraBackend;
use lumap_core::project::{Playback, Project, Source, SourceKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Acquires a [`std::sync::Mutex`], recovering from poisoning rather than panicking.
pub(crate) fn lock_unpoison<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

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

    /// Builds a frame from a per-pixel function with its rows shared across a persistent worker
    /// pool: the same picture as [`Frame::from_fn`], sooner.
    pub fn from_fn_shared(
        width: u32,
        height: u32,
        f: impl Fn(u32, u32) -> [u8; 4] + Send + Sync + 'static,
    ) -> Self {
        let (w, h) = (width.max(1), height.max(1));
        let workers = workers_for(w, h);
        let mut rgba = Vec::new();
        pool::fill_shared_into(&mut rgba, w, h, workers, f);
        Self {
            width: w,
            height: h,
            rgba,
        }
    }

    /// Reuses an existing RGBA buffer `rgba` with the persistent worker pool.
    pub fn from_fn_shared_into(
        rgba: &mut Vec<u8>,
        width: u32,
        height: u32,
        f: impl Fn(u32, u32) -> [u8; 4] + Send + Sync + 'static,
    ) {
        let (w, h) = (width.max(1), height.max(1));
        let workers = workers_for(w, h);
        pool::fill_shared_into(rgba, w, h, workers, f);
    }

    /// Scoped parallel variant of [`Frame::from_fn`] for closures borrowing non-`'static` slices.
    pub fn from_fn_scoped(width: u32, height: u32, f: impl Fn(u32, u32) -> [u8; 4] + Sync) -> Self {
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

    /// Pixel at integer coordinates, clamped to the edge. Transparent black for a frame with
    /// no pixels or whose buffer is shorter than its size says, never a panic.
    pub fn pixel(&self, x: i64, y: i64) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0; 4];
        }
        let x = x.clamp(0, i64::from(self.width) - 1) as usize;
        let y = y.clamp(0, i64::from(self.height) - 1) as usize;
        let i = (y * self.width as usize + x) * 4;
        match self.rgba.get(i..i + 4) {
            Some(p) => [p[0], p[1], p[2], p[3]],
            None => [0; 4],
        }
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

    /// Loads a photo (PNG or JPEG) from disk, upright by its EXIF orientation and no longer
    /// than [`sequence::PHOTO_LONG_SIDE`] on its longest side (see [`sequence::load_photo`]).
    pub fn load(path: &Path) -> Result<Self, SourceError> {
        sequence::load_photo(path)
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
    /// The show names, for a source, a path that is not a file on this computer (a web
    /// address, a network share or a device), so it was not opened (see [`local_path`]).
    #[error(
        "The show asks \"{id}\" to play \"{path}\", which is {what}, so lumap did not open it."
    )]
    NotLocal {
        /// The source's id.
        id: String,
        /// The path as the show wrote it.
        path: String,
        /// What the path is instead of a local file.
        what: &'static str,
    },
}

/// Anything that can produce frames over time.
pub trait FrameSource: Send {
    /// The frame to show at frame-clock time `t` (seconds since the show started), or `None`
    /// while nothing is available yet (a Spout sender that has not started, for instance).
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>>;
    /// Describes this source for the graphics card at frame-clock time `t` and requested size
    /// `width` by `height`, or `None` when the processor must draw it.
    fn look_picture(
        &mut self,
        _t: f64,
        _width: u32,
        _height: u32,
    ) -> Option<generator::LookPicture> {
        None
    }
    /// True when the source changes between calls, so the renderer should re-upload.
    fn is_live(&self) -> bool {
        false
    }
    /// Adopts new transport settings. Static sources ignore this.
    fn set_playback(&mut self, _playback: &Playback) {}
    /// Adopts changed settings that do not need the file reopened (generator speed and
    /// colour). Other sources ignore this.
    fn configure(&mut self, _kind: &SourceKind) {}
    /// Updates project-level state that sources such as [`illusion::IllusionSource`] read.
    fn configure_project(&mut self, _project: &Project) {}
    /// Updates project-level state and reports whether cached static frames must be redrawn.
    fn configure_project_changed(&mut self, project: &Project) -> bool {
        self.configure_project(project);
        false
    }
    /// Told how many times as wide as it is tall the place it is shown in is (see
    /// [`shown_aspect`]; `None` when nothing shows it). A source that can draw its picture at
    /// any shape (a generator, the alignment grid) draws it at this one, and says `true` when
    /// that changes the picture it gives. Every other source ignores it.
    fn set_shown_aspect(&mut self, _aspect: Option<f64>) -> bool {
        false
    }
    /// Updates the source’s display location and reports whether it changed.
    fn set_shown_place(&mut self, place: Option<ShownPlace>) -> bool {
        self.set_shown_aspect(place.map(|p| p.aspect))
    }
    /// Told how a person chose that pictures sit on the place it is shown in (`None` when
    /// nobody has: automatic). A tall scene obeys the choice instead of fitting itself; every
    /// other source ignores it. Returns `true` when that changes the picture it gives.
    fn set_shown_fit(&mut self, _fit: Option<lumap_core::project::FitMode>) -> bool {
        false
    }
    /// Told its own id in the show and whether the place it is shown in is round ([`shown_round`]).
    /// Only *Sing to the door* listens: it asks for what is sung and plucked under that id, and
    /// a round table has other figures than a door. Every other source ignores it.
    fn set_place(&mut self, _id: &str, _round: bool) {}
    /// Applies room-light visual adaptation (bright-room boldness vs night dimming). Other
    /// sources ignore this; [`SourceSet`] also adapts ambient widget outputs when active.
    fn set_room_light(&mut self, _adapt: Option<room_light::LightAdaptation>) {}
    /// Told what the music is doing this frame ([`AudioPulse::QUIET`] while nothing plays). A
    /// generator whose `audio_reactive` switch is on moves with it; every other source ignores
    /// it.
    fn set_audio_pulse(&mut self, _pulse: AudioPulse) {}
    /// Told where the song that is heard is, in beats (`None` while none with known beats is).
    /// A generator with `beats_per_cycle` takes its place from it; every other source ignores
    /// it.
    fn set_song_place(&mut self, _place: Option<SongPlace>) {}
    /// Told what time it is in the show (`None` while nothing has said: a render, a
    /// preview). A look that knows the hour draws for it; every other source ignores it.
    fn set_hour(&mut self, _hour: Option<ShowHour>) {}
    /// Told what Last Light reads of the room: how long nobody has been seen and the scan
    /// each Last Light source is shown on (see [`last_light_src::LastLightRoom`]). Last Light
    /// draws from it; every other source ignores it.
    fn set_last_light_room(&mut self, _room: &Arc<last_light_src::LastLightRoom>) {}
    /// Told what the lights read of the room: the evening's warmth and reduced motion (see
    /// [`light_shapes::LightRoom`]). A light draws from it; every other source ignores it.
    fn set_light_room(&mut self, _room: light_shapes::LightRoom) {}
    /// How loud the computer's own sound output is (`0..=1`) as the operating system meters
    /// it, for a source that already reads that meter (the Now Playing widget) while it is
    /// being drawn; `None` for every other source and while it rests. It lets music played
    /// outside lumap move the beat bus (see [`SourceSet::outside_peak`]) without a second
    /// reader.
    fn outside_peak(&self) -> Option<f32> {
        None
    }
    /// Told how loud each frequency band of the music is this frame, when lumap's own mixer
    /// plays it (`None` while only a level meter is known, or nothing plays). The Audio scope
    /// draws its spectrum from it; every other source ignores it.
    fn set_audio_bands(&mut self, _bands: Option<bands::Bands>) {}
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
    /// True when the source is actively trying to play (probing, starting a decoder, or waiting
    /// for the next frame) and is not ready yet. Non-blocking.
    fn is_buffering(&self) -> bool {
        false
    }
    /// Fatal playback or probe error message when the source cannot deliver frames.
    fn buffer_error(&self) -> Option<&str> {
        None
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
    /// It is at an address nobody at this computer has said yes to, so it is not called.
    WaitingForYou,
}

/// A source that always returns the same frame.
pub struct StaticSource(pub Arc<Frame>);

impl FrameSource for StaticSource {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        Some(Arc::clone(&self.0))
    }

    fn configure(&mut self, kind: &SourceKind) {
        match kind {
            SourceKind::TestPattern { pattern } => {
                let (w, h) = PATTERN_SIZE;
                self.0 = Arc::new(pattern::generate(*pattern, w, h));
            }
            SourceKind::Solid { color } => {
                let c = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                self.0 = Arc::new(Frame::solid(16, 16, c));
            }
            _ => {}
        }
    }
}

/// Resolves a project-relative path.
///
/// A path that is not a file on this computer (a web address, a network share, a device; see
/// [`local_path::remote`]) resolves to [`local_path::REFUSED`] in `base_dir`, a file that is not
/// there, so nothing that looks for it reaches the network. The places that open sources and
/// songs refuse such a path first, with a sentence that says why.
pub fn resolve(path: &str, base_dir: &Path) -> PathBuf {
    local_path::resolve(path, base_dir)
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
pub fn open_source_with(
    source: &Source,
    base_dir: &Path,
    cameras: &Arc<dyn CameraBackend>,
) -> Result<Box<dyn FrameSource>, SourceError> {
    if let Some(path) = source.kind.path() {
        local_path::check(&source.id, path)?;
    }
    match &source.kind {
        SourceKind::TestPattern { pattern } => Ok(Box::new(pattern::PatternSource::new(*pattern))),
        SourceKind::Solid { color } => Ok(Box::new(solid_soft::SoftSolidSource::new(
            source.id.clone(),
            *color,
        ))),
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
        | SourceKind::RoomEdges { .. }
        | SourceKind::BringToLife(_) => Ok(Box::new(StaticSource(Arc::new(Frame::solid(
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
            audio_reactive,
            beats_per_cycle,
            dial,
            restart_token,
            own,
        } => Ok(Box::new(
            generator::GeneratorSource::new(*pattern, *speed, *color)
                .with_audio_reactive(*audio_reactive)
                .with_beats_per_cycle(*beats_per_cycle)
                .with_dial(*dial, *restart_token)
                .with_moment(own.moment_token),
        )),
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
        SourceKind::Pet(cfg) => Ok(Box::new(pet::PetSource::new(cfg.clone()))),
        SourceKind::Illusion(cfg) => Ok(Box::new(illusion::IllusionSource::new(cfg.clone()))),
        SourceKind::Widget(cfg) => Ok(Box::new(widget::WidgetSource::new(cfg.clone()))),
        SourceKind::Screen(share) => Ok(live_input::screens::open_source_with(
            live_input::screens::runtime(),
            &source.id,
            share.clone(),
        )),
        SourceKind::Turns(_) => Ok(Box::new(turns_src::TurnsSource::new())),
    }
}

mod shape;
pub use shape::{
    chosen_fit, pixels_across, shown_aspect, shown_place, shown_round, size_at_aspect,
    stretched_on, surface_aspect, ShownPlace,
};
mod source_set;
mod source_set_late;
mod source_set_sync;
pub use source_set::{missing_frame, SourceSet};

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod live_sync_tests;
#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
#[path = "tests.rs"]
mod tests;
