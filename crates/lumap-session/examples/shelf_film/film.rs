//! What is filmed, how the film is made to loop, and what is written.
//!
//! A thing is the folder `shelf/<id>/`. Its `thing.toml` has a `version` and may say what its
//! film shows:
//!
//! ```toml
//! version = "1.0"
//!
//! [film]
//! effect = "fireflies"      # a room effect by the name a show file gives it, or
//! # look = "Plasma"         # a look by its name in the Library
//! color = [1.0, 0.8, 0.5]   # its own colour when left out
//! from = 3.0                # the second of it the film starts at
//! seconds = 8.0             # 6 to 12
//! ```
//!
//! Without a `[film]` it shows the effect or look that is called as the folder is.
//! `poster.jpg`, `clip.mp4` and `film.json` are written beside it; `film.json` keeps the version
//! that was filmed, and `cargo xtask check-shelf-films` says when it is no longer the thing's.

use crate::flash;
use crate::wall::{Picture, Room};
use anyhow::{bail, Context, Result};
use lumap_core::looks::{self, Look, LOOKS};
use lumap_core::project::{RoomEffect, SourceKind, PHOTOSAFE_FLASHES_PER_SECOND};
use lumap_session::room_stage::{Run, Scene, Stage, FPS};
use lumap_sources::generator::GeneratorSource;
use lumap_sources::video::Tools;
use lumap_sources::{AudioPulse, Frame, FrameSource, SongPlace};
use serde::Deserialize;
use std::cell::OnceCell;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// The size of every film.
pub(crate) const SIZE: (u32, u32) = (1280, 720);
/// The most a clip and a poster may weigh, in bytes (the Shelf's to-do: the site must stay far
/// under what GitHub Pages holds). `xtask/src/shelf_film.rs` checks the same two.
pub(crate) const CLIP_MOST: usize = 1_500_000;
pub(crate) const POSTER_MOST: usize = 80_000;
/// How long a film may be, how long it is, and where in the thing it starts, in seconds,
/// unless the thing says otherwise. Three seconds in, an effect has got going.
const LONG: std::ops::RangeInclusive<f64> = 6.0..=12.0;
const SECONDS: f64 = 8.0;
const FROM: f64 = 3.0;
/// The pictures at a film's end that turn back into its beginning: half a second, one beat.
const TURN: usize = 15;
/// Seconds between two beats of the music, the same as the stage's (120 a minute).
const BEAT: f64 = 0.5;

/// What a `thing.toml` says that a film needs. The rest of it is the Shelf's.
#[derive(Deserialize)]
struct ThingFile {
    version: Option<toml::Value>,
    #[serde(default)]
    film: Shot,
}

/// Its `[film]`.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Shot {
    effect: Option<String>,
    look: Option<String>,
    color: Option<[f32; 3]>,
    from: Option<f64>,
    seconds: Option<f64>,
}

/// What a film shows.
#[derive(Clone, Copy)]
enum Show {
    Effect(RoomEffect),
    Look(&'static Look),
}

fn effect(name: &str) -> Option<Show> {
    let called = |e: &RoomEffect| serde_json::to_value(e).is_ok_and(|v| v == name);
    RoomEffect::ALL.into_iter().find(called).map(Show::Effect)
}

/// A look by its name, or by its name as an id ("Northern lights" is `northern-lights`).
fn look(name: &str) -> Option<Show> {
    let called = |l: &&Look| l.source_id().strip_prefix("look-") == Some(name);
    looks::find(name)
        .or_else(|| LOOKS.iter().find(called))
        .map(Show::Look)
}

impl Shot {
    /// What to film for the thing called `id`.
    fn show(&self, id: &str) -> Result<Show> {
        match (&self.effect, &self.look) {
            (Some(_), Some(_)) => bail!("[film] names both an effect and a look; keep one"),
            (Some(name), None) => {
                effect(name).with_context(|| format!("no room effect is called {name}"))
            }
            (None, Some(name)) => look(name).with_context(|| format!("no look is called {name}")),
            (None, None) => effect(id).or_else(|| look(id)).with_context(|| {
                format!("nothing built in is called {id}: name an effect or a look under [film]")
            }),
        }
    }
}

/// The thing as it runs, a picture at a time.
enum Running {
    Effect(Box<Run>),
    Look(Box<GeneratorSource>, u32),
}

impl Running {
    /// `show` from its first picture, with music at 120 beats a minute.
    fn start(show: Show, color: Option<[f32; 3]>, stage: &OnceCell<Stage>) -> Result<Self> {
        let color = color.map(|[r, g, b]| [r, g, b, 1.0]);
        match show {
            Show::Effect(effect) => {
                let stage = stage.get_or_init(Stage::new);
                Ok(Self::Effect(Box::new(Run::new(
                    stage,
                    effect,
                    Scene::Beat,
                    color,
                ))))
            }
            Show::Look(look) => {
                let SourceKind::Generator {
                    pattern,
                    speed,
                    color: own,
                    audio_reactive,
                    beats_per_cycle,
                    ..
                } = look.source_kind()
                else {
                    bail!("{} is not drawn by a generator", look.name);
                };
                let mut source = GeneratorSource::new(pattern, speed, color.unwrap_or(own))
                    .with_audio_reactive(audio_reactive)
                    .with_beats_per_cycle(beats_per_cycle);
                source.set_shown_aspect(Some(f64::from(SIZE.0) / f64::from(SIZE.1)));
                Ok(Self::Look(Box::new(source), 0))
            }
        }
    }

    /// What the projector throws a thirtieth of a second on.
    fn draw(&mut self) -> Result<Picture> {
        match self {
            Self::Effect(run) => Ok(Picture::of(&run.next_frame())),
            Self::Look(source, frame) => {
                let t = f64::from(*frame) / f64::from(FPS);
                *frame += 1;
                let since = t % BEAT;
                let hit = (-since / 0.15).exp() as f32;
                source.set_audio_pulse(AudioPulse {
                    env: 0.3 + 0.5 * hit,
                    bass: 0.6,
                    beat_phase: (since / BEAT) as f32,
                    beat_hit: hit,
                });
                source.set_song_place(Some(SongPlace {
                    beats: t / BEAT,
                    bpm: 60.0 / BEAT,
                }));
                let drawn = source.frame(t).context("the look drew nothing")?;
                Ok(Picture::of(&drawn))
            }
        }
    }
}

/// Hands `take` the `count` pictures of a film that loops: the last [`TURN`] of them turn into
/// what came just before the first, so the end runs on into the beginning.
fn round(
    count: usize,
    mut draw: impl FnMut() -> Result<Picture>,
    mut take: impl FnMut(usize, &Picture) -> Result<()>,
) -> Result<()> {
    let before = (0..TURN).map(|_| draw()).collect::<Result<Vec<_>>>()?;
    let plain = count.saturating_sub(TURN);
    for i in 0..plain {
        take(i, &draw()?)?;
    }
    for (i, first) in before.iter().enumerate().take(count) {
        let share = (i + 1) as f32 / (TURN + 1) as f32;
        take(plain + i, &draw()?.mixed(first, share))?;
    }
    Ok(())
}

/// Starts `ffmpeg` on pictures sent to it, kept without loss until the clip is made of them.
fn keep(ffmpeg: &Path, file: &Path) -> Result<Child> {
    Command::new(ffmpeg)
        .args(["-loglevel", "error", "-y", "-f", "rawvideo"])
        .args(["-pix_fmt", "rgb24", "-s"])
        .arg(format!("{}x{}", SIZE.0, SIZE.1))
        .args(["-r", &FPS.to_string(), "-i", "-"])
        .args(["-c:v", "ffv1", "-pix_fmt", "bgr0"])
        .arg(file)
        .stdin(Stdio::piped())
        .spawn()
        .context("ffmpeg did not start")
}

/// Makes the clip at `to`, as fine as fits in [`CLIP_MOST`]. Its size in bytes.
fn clip(ffmpeg: &Path, kept: &Path, to: &Path) -> Result<usize> {
    // The colours browsers take a film this size to be in.
    let colors = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p";
    for crf in ["21", "25", "29", "33", "37"] {
        let made = Command::new(ffmpeg)
            .args(["-loglevel", "error", "-y", "-i"])
            .arg(kept)
            .args(["-vf", colors, "-colorspace", "bt709"])
            .args(["-color_primaries", "bt709", "-color_trc", "bt709"])
            .args(["-c:v", "libx264", "-preset", "slow", "-crf", crf])
            // The film starts to play before all of it has come.
            .args(["-r", &FPS.to_string(), "-an", "-map_metadata", "-1", "-movflags", "+faststart"])
            .arg(to)
            .stdin(Stdio::null())
            .status()
            .context("ffmpeg did not start")?;
        if !made.success() {
            bail!("ffmpeg could not make the clip (it needs the libx264 encoder)");
        }
        let bytes = std::fs::metadata(to)?.len() as usize;
        if bytes <= CLIP_MOST {
            return Ok(bytes);
        }
    }
    bail!("the clip is over {CLIP_MOST} bytes however small its pictures are pressed");
}

/// `rgb` as a JPEG, as fine as fits in [`POSTER_MOST`].
fn poster(rgb: &[u8]) -> Result<Vec<u8>> {
    for quality in (30..=90).rev().step_by(10) {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode(
            rgb,
            SIZE.0,
            SIZE.1,
            image::ExtendedColorType::Rgb8,
        )?;
        if out.len() <= POSTER_MOST {
            return Ok(out);
        }
    }
    bail!("the poster is over {POSTER_MOST} bytes however hard it is pressed");
}

/// The red, green and blue of a picture that has nothing see-through in it.
fn rgb(frame: &Frame) -> Vec<u8> {
    let color = |p: &[u8]| [p[0], p[1], p[2]];
    frame.rgba.chunks_exact(4).flat_map(color).collect()
}

/// The thing called `id`, and the folder its film goes in.
fn found(asked: &Asked, id: &str) -> Result<(ThingFile, PathBuf)> {
    let home = asked.shelf.join(id);
    let words = home.join("thing.toml");
    if words.is_file() {
        let text = std::fs::read_to_string(&words)?;
        let thing: ThingFile =
            toml::from_str(&text).with_context(|| format!("reading {}", words.display()))?;
        Ok((thing, asked.out.as_ref().map_or(home, |out| out.join(id))))
    } else {
        let out = asked.out.as_ref().with_context(|| {
            format!(
                "{} is not there; name a folder with --out to film a built-in one",
                words.display()
            )
        })?;
        // One that lumap has built in is as old as lumap.
        let thing = ThingFile {
            version: Some(env!("CARGO_PKG_VERSION").into()),
            film: Shot::default(),
        };
        Ok((thing, out.join(id)))
    }
}

/// Films the thing called `id`. What was made, in a line.
fn film(asked: &Asked, room: &OnceCell<Room>, stage: &OnceCell<Stage>, id: &str) -> Result<String> {
    let (thing, folder) = found(asked, id)?;
    let version = thing.version.context("its thing.toml has no version")?;
    let version = version
        .as_str()
        .map_or_else(|| version.to_string(), str::to_string);
    let show = thing.film.show(id)?;
    let seconds = thing.film.seconds.unwrap_or(SECONDS);
    if !LONG.contains(&seconds) {
        bail!("a film is 6 to 12 seconds, not {seconds}");
    }
    let from = thing.film.from.unwrap_or(FROM);
    if !(0.0..=60.0).contains(&from) {
        bail!("a film starts from 0 to 60 seconds in, not {from}");
    }
    // To whole beats, or the loop would jump off the music.
    let beats = |s: f64| (s / BEAT).round() * BEAT;
    let (seconds, from) = (beats(asked.seconds.unwrap_or(seconds)), beats(from));
    let count = (seconds * f64::from(FPS)).round() as usize;

    let ffmpeg = Tools::from_env().ffmpeg;
    let room = room.get_or_init(|| Room::new(SIZE.0, SIZE.1));
    let work = tempfile::tempdir()?;
    let (kept, made) = (work.path().join("kept.nut"), work.path().join("clip.mp4"));
    let mut running = Running::start(show, thing.film.color, stage)?;
    for _ in 0..(from * f64::from(FPS)).round() as usize {
        running.draw()?;
    }
    let mut child = keep(&ffmpeg, &kept)?;
    let mut pipe = child.stdin.take().context("ffmpeg takes no pictures")?;
    // The light itself and the room it lands in, for how often each flashes.
    let (mut thrown, mut seen) = (Vec::new(), Vec::new());
    let mut best: Option<(f64, Vec<u8>)> = None;
    round(
        count,
        || running.draw(),
        |i, light| {
            let picture = room.picture(light, i as f64 / f64::from(FPS), seconds);
            let bytes = rgb(&picture);
            pipe.write_all(&bytes).context("ffmpeg stopped")?;
            let places = flash::places(&Picture::of(&picture));
            let bright: f64 = places.iter().sum();
            thrown.push(flash::places(light));
            seen.push(places);
            // The poster is the brightest moment.
            if best.as_ref().is_none_or(|(b, _)| bright > *b) {
                best = Some((bright, bytes));
            }
            Ok(())
        },
    )?;
    drop(pipe);
    if !child.wait()?.success() {
        bail!("ffmpeg could not keep the pictures");
    }
    let still = poster(&best.context("the film has no pictures")?.1)?;
    let clip_bytes = clip(&ffmpeg, &kept, &made)?;
    let rate = FPS as usize;
    let a_second = flash::a_second(&thrown, rate).max(flash::a_second(&seen, rate));
    let flashes = a_second > PHOTOSAFE_FLASHES_PER_SECOND as usize;

    std::fs::create_dir_all(&folder)?;
    // The note goes first and comes back last: a film that is only half there has none.
    let note = folder.join("film.json");
    if note.exists() {
        std::fs::remove_file(&note)?;
    }
    std::fs::write(folder.join("poster.jpg"), &still)?;
    std::fs::copy(&made, folder.join("clip.mp4"))?;
    let said = serde_json::json!({
        "thing": id,
        "version": version,
        "seconds": seconds,
        "frames": count,
        "width": SIZE.0,
        "height": SIZE.1,
        "flashes": flashes,
        "flashes_a_second": a_second,
    });
    std::fs::write(&note, format!("{}\n", serde_json::to_string_pretty(&said)?))?;
    let mark = if flashes { ", MARKED: it flashes" } else { "" };
    Ok(format!(
        "{}: {seconds} s, clip {} KB, poster {} KB, {a_second} flashes a second at most{mark}",
        folder.display(),
        clip_bytes / 1000,
        still.len() / 1000,
    ))
}

/// What the command line asks for.
struct Asked {
    shelf: PathBuf,
    ids: Vec<String>,
    out: Option<PathBuf>,
    seconds: Option<f64>,
}

/// The things in `shelf`, by name.
fn all(shelf: &Path) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for entry in std::fs::read_dir(shelf).with_context(|| format!("reading {}", shelf.display()))? {
        let path = entry?.path();
        if path.join("thing.toml").is_file() {
            ids.extend(path.file_name().map(|n| n.to_string_lossy().to_string()));
        }
    }
    ids.sort();
    Ok(ids)
}

fn asked(mut args: impl Iterator<Item = String>) -> Result<Asked> {
    let mut out = Asked {
        shelf: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shelf"),
        ids: Vec::new(),
        out: None,
        seconds: None,
    };
    let mut every = false;
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--all" => every = true,
            "--out" => out.out = Some(value()?.into()),
            "--shelf" => out.shelf = value()?.into(),
            // For a quick look, and for the test: shorter than a film on the Shelf may be.
            "--seconds" => out.seconds = Some(value()?.parse::<f64>()?.clamp(1.0, *LONG.end())),
            id if id.starts_with(|c: char| c.is_ascii_alphanumeric())
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
            {
                out.ids.push(id.to_string());
            }
            other => bail!("{other} is not the name of a thing"),
        }
    }
    if every {
        out.ids = all(&out.shelf)?;
    }
    if out.ids.is_empty() {
        bail!("usage: shelf-film <id>...|--all [--out FOLDER] [--seconds N] [--shelf FOLDER]");
    }
    Ok(out)
}

/// The whole command: films every thing asked for, says a line for each, and fails at the end
/// when one could not be filmed.
pub(crate) fn run(args: impl Iterator<Item = String>, say: &mut dyn FnMut(String)) -> Result<()> {
    let asked = asked(args)?;
    // Each is a few seconds' work, done once and only when there is something to film.
    let room = OnceCell::new();
    let stage = OnceCell::new();
    let mut failed = Vec::new();
    for id in &asked.ids {
        match film(&asked, &room, &stage, id) {
            Ok(line) => say(line),
            Err(e) => failed.push(format!("{id}: {e:#}")),
        }
    }
    if !failed.is_empty() {
        bail!("{}", failed.join("\n"));
    }
    Ok(())
}
