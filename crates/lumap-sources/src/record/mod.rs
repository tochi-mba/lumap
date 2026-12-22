//! Recording frames to a video file through an external `ffmpeg` process.
//!
//! The mirror image of [`crate::video`]: raw RGBA goes into ffmpeg's stdin and an MP4 comes
//! out, so nothing links against ffmpeg and any build of it works. Which encoder is used
//! depends on that build (the one the installer ships is LGPL and has no x264), so the
//! encoders it lists are tried, best first, on a handful of frames before the first recording.
//!
//! The file is written as fragmented MP4 with every packet flushed: a recording whose ffmpeg
//! was killed, or whose computer lost power, plays up to its last two seconds. [`Encoders::tidy`]
//! then turns such a part file into an ordinary MP4 without encoding anything again.
//!
//! A recording is filmed without sound. [`Encoders::sound`] lays the show's music under a
//! finished one ([`sound`]): the pictures copied, the songs placed where they were heard.
//!
//! [`Encoders`] and [`Sink`] are traits so the recorder is tested against [`FakeEncoders`].

use crate::video::Tools;
use crate::Frame;
use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Frames per second of every recording. The camera's own rate varies (a phone over Wi-Fi
/// more than most), so the recorder repeats and skips pictures to hold this one.
pub const FPS: u32 = 30;
/// Every recording has a keyframe on each multiple of this many seconds: a piece copied from
/// it without encoding starts exactly there, which is where a beat cut cuts.
pub const KEY_SECONDS: u32 = 1;
/// Recordings are no larger than this; a bigger camera picture is scaled down to fit.
pub const MAX_SIZE: (u32, u32) = (1920, 1080);
/// What a file still being written ends in. [`Encoders::tidy`] makes the plain `.mp4`.
pub const PART_SUFFIX: &str = ".recording.mp4";
/// Lines of ffmpeg's log kept for a message.
const LOG_LINES: usize = 8;
/// The size of the frames an encoder is tried on.
const TRIAL_SIZE: (u32, u32) = (320, 240);
/// How long an encoder's trial may take, from ffmpeg's start to its end: one that takes longer
/// is stopped and passed over, as one that fails is.
pub const TRIAL_PATIENCE: Duration = Duration::from_secs(20);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A video encoder ffmpeg may carry, in the order lumap prefers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Codec {
    /// x264: the best H.264 there is, in GPL builds of ffmpeg only.
    X264,
    /// Cisco's `OpenH264`: H.264 in the LGPL build lumap ships.
    OpenH264,
    /// Windows' own H.264 encoder (Media Foundation).
    MediaFoundation,
    /// MPEG-4 part 2: in every ffmpeg, larger files, plays everywhere.
    Mpeg4,
}

impl Codec {
    /// Every encoder lumap can use, best first.
    pub const ALL: [Self; 4] = [
        Self::X264,
        Self::OpenH264,
        Self::MediaFoundation,
        Self::Mpeg4,
    ];

    /// ffmpeg's name for the encoder.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::X264 => "libx264",
            Self::OpenH264 => "libopenh264",
            Self::MediaFoundation => "h264_mf",
            Self::Mpeg4 => "mpeg4",
        }
    }

    /// The encoders an `ffmpeg -encoders` listing offers, best first.
    #[must_use]
    pub fn offered(listing: &str) -> Vec<Self> {
        let names: Vec<&str> = listing
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let flags = words.next()?;
                flags.starts_with('V').then(|| words.next()).flatten()
            })
            .collect();
        Self::ALL
            .into_iter()
            .filter(|c| names.contains(&c.name()))
            .collect()
    }

    /// The encoder's own arguments for a picture of `size`: quality where it has a quality
    /// setting, else a bit rate that grows with the picture (8 Mbit/s at 1280x720).
    #[must_use]
    pub fn quality(self, size: (u32, u32)) -> Vec<String> {
        let rate = format!("{}k", kilobits(size));
        let own: &[&str] = match self {
            Self::X264 => &["-preset", "veryfast", "-crf", "21"],
            Self::OpenH264 => &["-b:v", &rate],
            // Windows' encoder leaves the colour description out of its stream; without it a
            // player has to guess, and half of them guess the other matrix.
            Self::MediaFoundation => &[
                "-b:v",
                &rate,
                "-bsf:v",
                "h264_metadata=colour_primaries=1:transfer_characteristics=1:\
                 matrix_coefficients=1:video_full_range_flag=0",
            ],
            Self::Mpeg4 => &["-q:v", "4"],
        };
        own.iter().map(ToString::to_string).collect()
    }
}

/// The bit rate of a film of `size` in thousands of bits a second: 8 Mbit/s at 1280x720.
fn kilobits(size: (u32, u32)) -> u64 {
    let pixels = u64::from(size.0) * u64::from(size.1);
    (pixels * 8000 / 921_600).clamp(1500, 16000)
}

/// About how many bytes a minute of film of `size` takes. An encoder that goes by quality
/// takes less for a dark or quiet wall.
#[must_use]
pub fn bytes_a_minute(size: (u32, u32)) -> u64 {
    kilobits(size) * 1000 / 8 * 60
}

/// The size a camera picture of `size` is recorded at: no larger than [`MAX_SIZE`], the same
/// shape, and even in both directions (H.264 cannot store an odd one).
#[must_use]
pub fn fit(size: (u32, u32)) -> (u32, u32) {
    let (w, h) = (u64::from(size.0.max(2)), u64::from(size.1.max(2)));
    let (mw, mh) = (u64::from(MAX_SIZE.0), u64::from(MAX_SIZE.1));
    let (w, h) = if w <= mw && h <= mh {
        (w, h)
    } else if w * mh >= h * mw {
        (mw, h * mw / w)
    } else {
        (w * mh / h, mh)
    };
    let even = |v: u64| (u32::try_from(v).unwrap_or(u32::MAX) & !1).max(2);
    (even(w), even(h))
}

/// The input half of every ffmpeg run here: raw RGBA frames of `size` on stdin.
fn input_args(size: (u32, u32)) -> Vec<OsString> {
    [
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-video_size",
        &format!("{}x{}", size.0, size.1),
        "-framerate",
        &FPS.to_string(),
        "-i",
        "-",
        "-an",
    ]
    .iter()
    .map(OsString::from)
    .collect()
}

/// The picture half: BT.709 video-range 4:2:0 (what every player expects of HD video), said
/// both to the converter and in the file, and a keyframe every two seconds.
fn picture_args(codec: Codec, size: (u32, u32)) -> Vec<OsString> {
    let mut args: Vec<String> = [
        "-vf",
        "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
        "-c:v",
        codec.name(),
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    args.extend(codec.quality(size));
    args.extend(
        [
            "-g",
            &(FPS * 2).to_string(),
            // A keyframe on every whole second as well, so a beat cut copies pieces that
            // start where it asked them to (see [`KEY_SECONDS`]).
            "-force_key_frames",
            &format!("expr:gte(t,n_forced*{KEY_SECONDS})"),
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-color_range",
            "tv",
        ]
        .iter()
        .map(ToString::to_string),
    );
    args.into_iter().map(OsString::from).collect()
}

/// ffmpeg's arguments for recording frames of `size` from stdin into `out`.
#[must_use]
pub fn encode_args(codec: Codec, size: (u32, u32), title: &str, out: &Path) -> Vec<OsString> {
    let mut args = input_args(size);
    args.extend(picture_args(codec, size));
    args.extend(
        [
            // A fragment per keyframe and nothing kept back: the file plays however it ends.
            "-movflags",
            "+frag_keyframe+empty_moov+default_base_moof+write_colr",
            "-flush_packets",
            "1",
            "-metadata",
            &format!("title={title}"),
            "-f",
            "mp4",
            "-y",
        ]
        .iter()
        .map(OsString::from),
    );
    args.push(out.into());
    args
}

/// ffmpeg's arguments for trying an encoder: two frames in, nothing kept.
fn trial_args(codec: Codec) -> Vec<OsString> {
    let mut args = input_args(TRIAL_SIZE);
    args.extend(picture_args(codec, TRIAL_SIZE));
    args.extend(["-f", "null", "-"].iter().map(OsString::from));
    args
}

/// ffmpeg's arguments for turning the part file `part` into the ordinary MP4 `done`: the same
/// pictures, copied, with the index at the front so it starts playing at once.
#[must_use]
pub fn tidy_args(part: &Path, done: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["-hide_banner", "-loglevel", "error", "-nostats", "-i"]
        .iter()
        .map(OsString::from)
        .collect();
    args.push(part.into());
    args.extend(
        [
            "-c",
            "copy",
            "-movflags",
            "+faststart+write_colr",
            "-f",
            "mp4",
            "-y",
        ]
        .iter()
        .map(OsString::from),
    );
    args.push(done.into());
    args
}

/// What the system's words mean, for someone who does not read them: the usual reasons a
/// recording stops, in plain words, or the words themselves.
#[must_use]
pub fn plain(words: &str) -> String {
    known(words).unwrap_or(words).to_string()
}

/// Said when ffmpeg stopped for a reason lumap has no plain words for.
const FFMPEG_FAILED: &str = "ffmpeg stopped with an error (lumap's log has the details)";

/// The usual reasons a file cannot be written, in plain words.
fn known(words: &str) -> Option<&'static str> {
    let lower = words.to_lowercase();
    let known = [
        ("no space left", "the disk is full"),
        ("not enough space", "the disk is full"),
        ("disk full", "the disk is full"),
        (
            "permission denied",
            "lumap is not allowed to write in that folder",
        ),
        ("read-only", "that folder cannot be written to"),
        (
            "no such file or directory",
            "the folder is gone (a drive that was unplugged?)",
        ),
        (
            "file too large",
            "the file reached the largest size that drive allows",
        ),
    ];
    known
        .iter()
        .find(|(sign, _)| lower.contains(sign))
        .map(|(_, meaning)| *meaning)
}

/// Ends an encoder from another thread: for a recording whose disk stopped answering, where
/// the thread that writes is stuck in a write.
#[derive(Clone)]
pub struct Killer(Arc<dyn Fn() + Send + Sync>);

impl Killer {
    /// Ends the encoder now. What it had written stays.
    pub fn kill(&self) {
        (self.0)();
    }
}

/// Where a recording's frames go.
pub trait Sink: Send {
    /// The next frame, of the size the sink was started with. An error means the recording
    /// has ended (the disk is full, the encoder died); the file holds what came before.
    fn write(&mut self, frame: &Frame) -> Result<(), String>;
    /// No more frames: finishes the file, waiting up to `patience` for the encoder and ending
    /// it by force after that.
    fn finish(self: Box<Self>, patience: Duration) -> Result<(), String>;
    /// A handle that ends the encoder from another thread.
    fn killer(&self) -> Killer;
}

/// A way of writing video files: the real one ([`Ffmpeg`]) or a stand-in ([`FakeEncoders`]).
pub trait Encoders: Send + Sync {
    /// Starts a recording of `size` pictures into the part file `out`.
    fn start(&self, size: (u32, u32), title: &str, out: &Path) -> Result<Box<dyn Sink>, String>;
    /// Turns the part file `part` into the ordinary video `done`. `part` is left as it is.
    fn tidy(&self, part: &Path, done: &Path) -> Result<(), String>;
    /// Writes `out`: the pictures of `film` (`seconds` long), copied, with `clips` as its
    /// sound. `film` is left as it is, and nothing is left at `out` when it fails or `halt` is
    /// raised. This takes as long as reading the songs does: call it on a thread.
    fn sound(
        &self,
        film: &Path,
        clips: &[Clip],
        seconds: f64,
        out: &Path,
        halt: &Halt,
    ) -> Result<(), String>;
    /// Writes `out`: `from..to` seconds of `film`, its pictures and sound copied, not encoded
    /// again (a piece of a beat cut). Nothing is left at `out` when it fails or `halt` is
    /// raised. Call it on a thread.
    fn trim(&self, film: &Path, from: f64, to: f64, out: &Path, halt: &Halt) -> Result<(), String>;
    /// Writes `out`: the films listed in the ffmpeg concat list `list`, one after the other,
    /// copied. Nothing is left at `out` when it fails or `halt` is raised. Call it on a thread.
    fn join(&self, list: &Path, out: &Path, halt: &Halt) -> Result<(), String>;
    /// How bright each picture of the first `seconds` of `film` is, `0..=255`, at
    /// [`FPS`] pictures a second: where a camera's film shows the projectors' sync flash
    /// ([`crate::recorder::multicam::detect_flash_start_frame`]). Call it on a thread.
    fn lumas(&self, film: &Path, seconds: f64) -> Result<Vec<f64>, String> {
        let _ = (film, seconds);
        Err("these encoders cannot read a film's pictures".into())
    }
}

/// Recording through ffmpeg: the default [`Encoders`].
#[derive(Default)]
pub struct Ffmpeg {
    /// The ffmpeg to run; `None` finds it each time, so the ffmpeg path setting is followed.
    tools: Option<Tools>,
    /// The encoder that worked, per ffmpeg.
    known: Mutex<HashMap<PathBuf, Codec>>,
    /// How long each encoder's trial may take; `None` is [`TRIAL_PATIENCE`].
    trial_patience: Option<Duration>,
}

impl Ffmpeg {
    /// Recording with these binaries.
    #[must_use]
    pub fn new(tools: Tools) -> Self {
        Self {
            tools: Some(tools),
            known: Mutex::default(),
            trial_patience: None,
        }
    }

    /// Gives each encoder's trial `patience` instead of [`TRIAL_PATIENCE`].
    #[must_use]
    pub fn trying_for(mut self, patience: Duration) -> Self {
        self.trial_patience = Some(patience);
        self
    }

    fn tools(&self) -> Tools {
        self.tools.clone().unwrap_or_else(Tools::from_env)
    }

    /// The best encoder this ffmpeg really has: listed by it, and able to encode two frames
    /// here (a listed encoder may still be missing its half of the system, as Windows'
    /// encoder is on editions without Media Foundation). Asked by the recording's own thread
    /// when it opens its first file; each trial is stopped after its patience, and an encoder
    /// whose trial fails or is stopped is passed over for the next (MPEG-4, in every ffmpeg,
    /// last), the log saying why.
    pub fn codec(&self) -> Result<Codec, String> {
        let tools = self.tools();
        if let Some(codec) = lock(&self.known).get(&tools.ffmpeg) {
            return Ok(*codec);
        }
        // Stopped after a few seconds: an ffmpeg that hangs never holds up a recording's start.
        let mut command = crate::live_input::background(&tools.ffmpeg);
        command
            .args(["-hide_banner", "-encoders"])
            .stdin(Stdio::null());
        let listing = crate::audio::run_limited(
            &mut command,
            crate::video::PROBE_TIMEOUT,
            Path::new(""),
            &tools.ffmpeg,
        )?;
        let offered = Codec::offered(&String::from_utf8_lossy(&listing.stdout));
        let mut why = String::from("it has no H.264 or MPEG-4 encoder");
        for codec in offered {
            match trial(&tools, codec, self.trial_patience.unwrap_or(TRIAL_PATIENCE)) {
                Ok(()) => {
                    log::info!("recording with {}", codec.name());
                    lock(&self.known).insert(tools.ffmpeg.clone(), codec);
                    return Ok(codec);
                }
                Err(e) => {
                    log::warn!("{} cannot be used here: {e}", codec.name());
                    why = e;
                }
            }
        }
        Err(format!("this ffmpeg cannot write video: {why}"))
    }
}

/// A running ffmpeg with its log.
struct Run {
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
    log: Arc<Mutex<VecDeque<String>>>,
    drain: Option<JoinHandle<()>>,
}

impl Run {
    /// Starts ffmpeg with a pipe to write to and a thread keeping its last few log lines.
    fn start(tools: &Tools, args: Vec<OsString>) -> Result<Self, String> {
        let mut child = crate::live_input::background(&tools.ffmpeg)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run {}: {e}", tools.ffmpeg.display()))?;
        let log = Arc::new(Mutex::new(VecDeque::new()));
        let drain = child.stderr.take().and_then(|stderr| {
            let log = Arc::clone(&log);
            std::thread::Builder::new()
                .name("lumap-record-log".into())
                .spawn(move || {
                    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                        let line = line.trim().to_string();
                        if line.is_empty() {
                            continue;
                        }
                        let mut log = lock(&log);
                        if log.len() == LOG_LINES {
                            log.pop_front();
                        }
                        log.push_back(line);
                    }
                })
                .ok()
        });
        Ok(Self {
            stdin: child.stdin.take(),
            child: Arc::new(Mutex::new(child)),
            log,
            drain,
        })
    }

    /// Waits for ffmpeg to end, up to `patience`, and ends it by force after that. `Ok` when
    /// it ended by itself and well.
    fn end(&mut self, patience: Duration) -> Result<(), String> {
        self.end_unless(patience, &Halt::default())
    }

    /// [`Run::end`], given up as soon as `halt` is raised.
    fn end_unless(&mut self, patience: Duration, halt: &Halt) -> Result<(), String> {
        self.stdin = None;
        let deadline = Instant::now() + patience;
        let status = loop {
            match lock(&self.child).try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline && !halt.raised() => {}
                _ => break None,
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        if status.is_none() {
            let mut child = lock(&self.child);
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(drain) = self.drain.take() {
            let _ = drain.join();
        }
        match status {
            Some(s) if s.success() => Ok(()),
            Some(_) => Err(self.why()),
            None if halt.raised() => Err(HALTED.into()),
            None => Err(format!(
                "ffmpeg did not finish within {} s",
                patience.as_secs()
            )),
        }
    }

    /// Why ffmpeg failed, for a person: its own words go to the log.
    fn why(&self) -> String {
        let words = self.last_words();
        if words.is_empty() {
            return "ffmpeg stopped without a word".into();
        }
        log::warn!("ffmpeg failed: {words}");
        known(&words).unwrap_or(FFMPEG_FAILED).to_string()
    }

    /// The last lines ffmpeg printed, joined.
    fn last_words(&self) -> String {
        let log = lock(&self.log);
        let skip = log.len().saturating_sub(2);
        log.iter()
            .skip(skip)
            .cloned()
            .collect::<Vec<_>>()
            .join(" / ")
    }

    fn killer(&self) -> Killer {
        let child = Arc::clone(&self.child);
        Killer(Arc::new(move || {
            let _ = lock(&child).kill();
        }))
    }
}

/// Encodes two grey frames with `codec` and keeps nothing: `Ok` when this ffmpeg can within
/// `patience`. An ffmpeg that hangs, reading its frames or not, is stopped then.
fn trial(tools: &Tools, codec: Codec, patience: Duration) -> Result<(), String> {
    let mut run = Run::start(tools, trial_args(codec))?;
    let frame = Frame::solid(TRIAL_SIZE.0, TRIAL_SIZE.1, [128, 128, 128, 255]);
    // The frames are written on a thread of their own: a frame is larger than the pipe, so an
    // ffmpeg that stops reading would hold a write here for ever. Stopping ffmpeg at the
    // deadline closes the pipe, and the write ends.
    let writer = run.stdin.take().and_then(|mut stdin| {
        std::thread::Builder::new()
            .name("lumap-record-trial".into())
            .spawn(move || {
                for _ in 0..2 {
                    // An encoder that cannot start ends ffmpeg, which closes the pipe: what it
                    // said is the answer, not the write error.
                    if stdin.write_all(&frame.rgba).is_err() {
                        break;
                    }
                }
            })
            .ok()
    });
    let ended = run.end(patience).map_err(|why| {
        if why.starts_with("ffmpeg did not finish") {
            format!(
                "trying {} took longer than {} s and was stopped",
                codec.name(),
                patience.as_secs_f64()
            )
        } else {
            why
        }
    });
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    ended
}

/// A recording under way.
struct FfmpegSink {
    run: Run,
    size: (u32, u32),
}

impl Sink for FfmpegSink {
    fn write(&mut self, frame: &Frame) -> Result<(), String> {
        if (frame.width, frame.height) != self.size {
            return Err(format!(
                "a {}x{} picture in a {}x{} recording",
                frame.width, frame.height, self.size.0, self.size.1
            ));
        }
        let Some(stdin) = &mut self.run.stdin else {
            return Err("the recording has ended".into());
        };
        if stdin.write_all(&frame.rgba).is_ok() {
            return Ok(());
        }
        // The pipe closed: ffmpeg has ended, or is ending. What it said is the reason.
        Err(match self.run.end(Duration::from_secs(5)) {
            Ok(()) => "ffmpeg stopped taking pictures".to_string(),
            Err(why) => why,
        })
    }

    fn finish(mut self: Box<Self>, patience: Duration) -> Result<(), String> {
        self.run.end(patience)
    }

    fn killer(&self) -> Killer {
        self.run.killer()
    }
}

impl Encoders for Ffmpeg {
    fn start(&self, size: (u32, u32), title: &str, out: &Path) -> Result<Box<dyn Sink>, String> {
        let codec = self.codec()?;
        let run = Run::start(&self.tools(), encode_args(codec, size, title, out))?;
        Ok(Box::new(FfmpegSink { run, size }))
    }

    fn tidy(&self, part: &Path, done: &Path) -> Result<(), String> {
        // Copying is as fast as the disk: allow a slow one (a USB stick) 2 MB a second.
        let size = std::fs::metadata(part).map_or(0, |m| m.len());
        let patience = Duration::from_secs(30 + size / 2_000_000);
        let mut run = Run::start(&self.tools(), tidy_args(part, done))?;
        let result = run.end(patience);
        if result.is_err() {
            let _ = std::fs::remove_file(done);
        }
        result
    }

    fn sound(
        &self,
        film: &Path,
        clips: &[Clip],
        seconds: f64,
        out: &Path,
        halt: &Halt,
    ) -> Result<(), String> {
        let args = sound_args(film, clips, seconds, out).ok_or("no music was heard in it")?;
        if sound::command_len(&args) > sound::LONGEST_COMMAND {
            return Err("the music started and stopped too often to be put together".into());
        }
        // Reading the songs and writing AAC is many times faster than playing them: a slow
        // computer is allowed as long as the film lasts, and two minutes more.
        let patience = Duration::from_secs_f64(120.0 + seconds.clamp(0.0, 86_400.0));
        let mut run = Run::start(&self.tools(), args)?;
        let result = run.end_unless(patience, halt);
        if result.is_err() {
            let _ = std::fs::remove_file(out);
        }
        result
    }

    fn trim(&self, film: &Path, from: f64, to: f64, out: &Path, halt: &Halt) -> Result<(), String> {
        let piece = lumap_core::cut_plan::CutSegment {
            angle_index: 0,
            path: film.to_path_buf(),
            in_secs: from,
            out_secs: to,
        };
        let args = lumap_core::cut_plan::build_ffmpeg_trim_args(&piece, out);
        self.copy_run(film, args, out, halt)
    }

    fn lumas(&self, film: &Path, seconds: f64) -> Result<Vec<f64>, String> {
        // Each picture shrunk to 16 by 9 grey pixels, at the recorder's pace: enough to see a
        // flash, and a minute of film is read in a moment.
        let output = crate::live_input::background(&self.tools().ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-t"])
            .arg(format!("{:.3}", seconds.clamp(0.0, 3600.0)))
            .arg("-i")
            .arg(film)
            .args(["-an", "-vf"])
            .arg(format!("fps={FPS},scale=16:9,format=gray"))
            .args(["-f", "rawvideo", "-"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| plain(&e.to_string()))?;
        if !output.status.success() {
            return Err("ffmpeg could not read the film".into());
        }
        Ok(output
            .stdout
            .chunks_exact(16 * 9)
            .map(|grey| grey.iter().map(|&v| f64::from(v)).sum::<f64>() / (16.0 * 9.0))
            .collect())
    }

    fn join(&self, list: &Path, out: &Path, halt: &Halt) -> Result<(), String> {
        let args = lumap_core::cut_plan::build_ffmpeg_concat_args(list, out);
        // The list names the pieces: they are what is read.
        let dir = list.parent().unwrap_or(list);
        self.copy_run(dir, args, out, halt)
    }
}

impl Ffmpeg {
    /// Runs ffmpeg quietly with `args`, a run that copies what it reads (as fast as the disk:
    /// a slow one is allowed 2 MB a second of `read`, a file or a folder of them). Nothing is
    /// left at `out` when it fails or is halted.
    fn copy_run(
        &self,
        read: &Path,
        args: Vec<String>,
        out: &Path,
        halt: &Halt,
    ) -> Result<(), String> {
        let size = if read.is_dir() {
            std::fs::read_dir(read).map_or(0, |entries| {
                entries
                    .flatten()
                    .filter_map(|e| e.metadata().ok())
                    .map(|m| m.len())
                    .sum()
            })
        } else {
            std::fs::metadata(read).map_or(0, |m| m.len())
        };
        let patience = Duration::from_secs(30 + size / 2_000_000);
        let mut all: Vec<OsString> = ["-hide_banner", "-loglevel", "error", "-nostats"]
            .iter()
            .map(OsString::from)
            .collect();
        all.extend(args.into_iter().map(OsString::from));
        let mut run = Run::start(&self.tools(), all)?;
        let result = run.end_unless(patience, halt);
        if result.is_err() {
            let _ = std::fs::remove_file(out);
        }
        result
    }
}

pub mod crop;
mod fake;
pub mod sound;
#[cfg(test)]
mod sound_tests;
#[cfg(test)]
mod tests;

pub use fake::{FakeEncoders, Sounded, Trimmed, Written, FAKE_SOUND};
pub use sound::{sound_args, Clip, Halt, HALTED};
