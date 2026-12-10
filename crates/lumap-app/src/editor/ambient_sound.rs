//! The ambient scene's sounds, playing: each piece with a sound is heard from where it is on
//! the wall, as near or far as it is, while the scene is up and the room is not muted.
//!
//! A sound is made ready once (see [`lumap_sources::audio::bake`]): placed, moved along its
//! track and cut to the film's loop, into a file in a cache folder. That file then loops in a
//! player of its own. A change to the piece, its surface or the level makes a new one. Headless:
//! it plays through an [`AudioOut`] and makes sounds through a [`Baker`], which tests fake.

use lumap_core::project::ambient_sound::{
    along, commands, hearing, Hearing, PieceSound, TrackPoint,
};
use lumap_core::project::{Piece, Project, Surface};
use lumap_sources::audio::bake::{self, Bake};
use lumap_sources::audio::player::{AudioOut, Ffplay, Play, Voice};
use lumap_sources::video::Tools;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

/// How often along a track a moving sound's place is updated, in seconds.
const STEP: f64 = 0.1;
/// A sound that dies this many times is not started again until the scene changes.
const TRIES: u32 = 3;

/// One sound to make ready.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    /// The sound file.
    pub input: PathBuf,
    /// The made file.
    pub output: PathBuf,
    /// The loop's length; the file's own when `None`.
    pub length: Option<f64>,
    /// Where it is heard from at the start (all the time, for one that stays put).
    pub at: Hearing,
    /// Its moves along a track.
    pub commands: Option<String>,
}

/// Makes a sound ready: `ffmpeg` in the app, a fake in tests.
pub type Baker = Arc<dyn Fn(&Job) -> Result<(), String> + Send + Sync>;

/// The real baker.
fn ffmpeg() -> Baker {
    Arc::new(|job: &Job| {
        bake::bake(
            &Tools::from_env(),
            &Bake {
                input: &job.input,
                output: &job.output,
                length: job.length,
                gain: job.at.gain,
                pan: job.at.pan,
                lowpass_hz: job.at.lowpass_hz,
                commands: job.commands.as_deref(),
            },
        )
    })
}

/// A piece's sound as it should be heard now.
#[derive(Debug, Clone)]
struct Want {
    piece: String,
    job: Job,
    /// The made file's name, from everything that goes into it.
    key: u64,
    volume: f64,
}

enum Ready {
    Making(mpsc::Receiver<Result<(), String>>),
    Made,
    Failed,
}

struct Sounding {
    piece: String,
    key: u64,
    /// The volume it was started at, in hundredths: another level starts it again.
    volume: i64,
    voice: Box<dyn Voice>,
}

/// Plays the ambient scene's sounds.
pub struct AmbientSound {
    out: Arc<dyn AudioOut>,
    baker: Baker,
    cache: PathBuf,
    ready: HashMap<u64, Ready>,
    sounding: Vec<Sounding>,
    died: HashMap<String, u32>,
    /// What was wanted, and from what: read again only when the scene changes.
    wants: Option<(u64, Vec<Want>)>,
    /// One-shot play-once preview started from the Ambient card.
    preview: Option<Box<dyn Voice>>,
    /// Why a sound does not play, once, for the status line.
    pub trouble: Option<String>,
}

impl Default for AmbientSound {
    fn default() -> Self {
        Self::new(
            Arc::new(Ffplay),
            ffmpeg(),
            std::env::temp_dir().join("lumap-ambient-sound"),
        )
    }
}

impl AmbientSound {
    /// Plays through `out`, makes sounds ready with `baker` into `cache`.
    pub fn new(out: Arc<dyn AudioOut>, baker: Baker, cache: PathBuf) -> Self {
        Self {
            out,
            baker,
            cache,
            ready: HashMap::new(),
            sounding: Vec::new(),
            died: HashMap::new(),
            wants: None,
            preview: None,
            trouble: None,
        }
    }

    /// The pieces being heard now.
    pub fn sounding(&self) -> Vec<&str> {
        self.sounding.iter().map(|s| s.piece.as_str()).collect()
    }

    /// The pieces whose sounds are still being made ready.
    pub fn making(&self) -> usize {
        self.ready
            .values()
            .filter(|r| matches!(r, Ready::Making(_)))
            .count()
    }

    /// Silence, at once.
    pub fn stop(&mut self) {
        self.sounding.clear();
        self.preview = None;
    }

    /// Plays `piece_id`'s sound once (non-looping) at its piece level scaled by room sound level.
    pub fn preview_once(
        &mut self,
        project: &Project,
        piece_id: &str,
        base: &Path,
    ) -> Result<(), String> {
        let piece = project
            .ambient
            .piece(piece_id)
            .ok_or_else(|| format!("Piece {piece_id} not found."))?;
        let sound = piece
            .sound
            .as_ref()
            .ok_or_else(|| format!("Piece {piece_id} has no sound."))?;
        let input = lumap_sources::resolve(&sound.path.to_string_lossy(), base);
        let play = Play {
            from: 0.0,
            end: f64::INFINITY,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: (sound.level * project.ambient.sound_level.max(0.25)).clamp(0.0, 1.0),
        };
        let voice = self.out.start(&input, &play)?;
        self.preview = Some(voice);
        Ok(())
    }

    /// Plays what should be heard: every drawn piece's sound while `heard` (the scene is up)
    /// and the room is not muted, nothing otherwise. `base` is the show file's folder.
    pub fn tick(&mut self, project: &Project, base: &Path, heard: bool, hour: Option<f64>) {
        self.tick_with_sun(project, base, heard, hour, None);
    }

    /// Like [`Self::tick`], resolving solar day parts against `today`.
    pub fn tick_with_sun(
        &mut self,
        project: &Project,
        base: &Path,
        heard: bool,
        hour: Option<f64>,
        today: Option<lumap_core::sun::SunTimes>,
    ) {
        let a = &project.ambient;
        if !heard || !a.sound || a.sound_level <= 0.0 {
            self.stop();
            return;
        }
        let pieces = project.ambient_pieces_at_with_sun(hour, today);
        let scene = scene_key(project, &pieces, base);
        if self.wants.as_ref().is_none_or(|(k, _)| *k != scene) {
            let mut trouble = None;
            let wants = pieces
                .iter()
                .filter_map(|(p, s)| self.want(project, p, s, base, &mut trouble))
                .collect();
            self.trouble = self.trouble.take().or(trouble);
            self.wants = Some((scene, wants));
            self.died.clear();
        }
        let wants = self
            .wants
            .as_ref()
            .map(|(_, w)| w.clone())
            .unwrap_or_default();
        let mut died = Vec::new();
        self.sounding.retain_mut(|s| {
            let kept = wants
                .iter()
                .any(|w| w.piece == s.piece && w.key == s.key && hundredths(w.volume) == s.volume);
            if kept && s.voice.finished() {
                died.push(s.piece.clone());
                return false;
            }
            kept
        });
        for piece in died {
            *self.died.entry(piece).or_default() += 1;
        }
        for w in &wants {
            if self.sounding.iter().any(|s| s.piece == w.piece)
                || self.died.get(&w.piece).is_some_and(|n| *n >= TRIES)
            {
                continue;
            }
            if self.made(w) {
                self.start(w);
            }
        }
    }

    /// Whether `w`'s file is ready, asking for it when it is not.
    fn made(&mut self, w: &Want) -> bool {
        match self.ready.get(&w.key) {
            Some(Ready::Made) => return true,
            Some(Ready::Failed) => return false,
            Some(Ready::Making(rx)) => {
                let now = match rx.try_recv() {
                    Ok(Ok(())) => Ready::Made,
                    Ok(Err(why)) => {
                        self.trouble = Some(why);
                        Ready::Failed
                    }
                    Err(mpsc::TryRecvError::Empty) => return false,
                    Err(mpsc::TryRecvError::Disconnected) => Ready::Failed,
                };
                let made = matches!(now, Ready::Made);
                self.ready.insert(w.key, now);
                return made;
            }
            None => {}
        }
        if w.job.output.is_file() {
            self.ready.insert(w.key, Ready::Made);
            return true;
        }
        let (tx, rx) = mpsc::channel();
        let (baker, job) = (Arc::clone(&self.baker), w.job.clone());
        let spawned = std::thread::Builder::new()
            .name("lumap-ambient-sound".into())
            .spawn(move || {
                let _ = tx.send(baker(&job));
            });
        self.ready.insert(
            w.key,
            if spawned.is_ok() {
                Ready::Making(rx)
            } else {
                Ready::Failed
            },
        );
        false
    }

    fn start(&mut self, w: &Want) {
        let play = Play {
            from: 0.0,
            end: f64::INFINITY,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: true,
            volume: w.volume,
        };
        match self.out.start(&w.job.output, &play) {
            Ok(voice) => self.sounding.push(Sounding {
                piece: w.piece.clone(),
                key: w.key,
                volume: hundredths(w.volume),
                voice,
            }),
            Err(why) => {
                *self.died.entry(w.piece.clone()).or_default() += TRIES;
                self.trouble = Some(why);
            }
        }
    }

    /// What one piece's sound needs, reading its track; `None` for a piece without a sound.
    fn want(
        &self,
        project: &Project,
        piece: &Piece,
        surface: &Surface,
        base: &Path,
        trouble: &mut Option<String>,
    ) -> Option<Want> {
        let sound = piece
            .sound
            .as_ref()
            .filter(|_| piece.visible && piece.opacity > 0.0)?;
        let input = lumap_sources::resolve(&sound.path.to_string_lossy(), base);
        let width = project
            .outputs
            .iter()
            .find(|o| o.id == surface.output)
            .map_or(1920.0, |o| f64::from(o.width));
        let x = sound.at.map_or_else(|| surface.warp.centre().x, |a| a[0]);
        let track = sound.track.as_ref().and_then(|t| {
            let path = lumap_sources::resolve(&t.to_string_lossy(), base);
            match read_track(&path) {
                Ok(points) => Some(points),
                Err(why) => {
                    trouble.get_or_insert(why);
                    None
                }
            }
        });
        let length = sound
            .loop_seconds
            .filter(|l| l.is_finite() && *l > 0.0)
            .or_else(|| {
                track
                    .as_ref()
                    .and_then(|t| t.iter().map(|p| p.t).reduce(f64::max))
            });
        let (at, cmds) = match &track {
            Some(points) => {
                let moments = along(points, width, STEP, length.unwrap_or(0.0));
                let first = moments
                    .first()
                    .map_or(hearing(x, sound.depth, false), |m| m.1);
                (first, Some(commands(&moments)))
            }
            None => (hearing(x, sound.depth, false), None),
        };
        let mut h = DefaultHasher::new();
        input.hash(&mut h);
        stamp(&input).hash(&mut h);
        format!("{length:?} {at:?}").hash(&mut h);
        cmds.hash(&mut h);
        let key = h.finish();
        let volume = (project.ambient.sound_level * sound.level * piece.opacity).clamp(0.0, 1.0);
        Some(Want {
            piece: piece.id.clone(),
            job: Job {
                input,
                output: self.cache.join(format!("{key:016x}.wav")),
                length,
                at,
                commands: cmds,
            },
            key,
            volume,
        })
    }
}

/// Everything about the scene that changes what is heard, without reading a file.
fn scene_key(project: &Project, pieces: &[(&Piece, &Surface)], base: &Path) -> u64 {
    let mut h = DefaultHasher::new();
    base.hash(&mut h);
    format!("{}", project.ambient.sound_level).hash(&mut h);
    for (p, s) in pieces {
        if let Some(sound) = &p.sound {
            format!(
                "{} {} {} {sound:?} {:?} {}",
                p.id,
                p.opacity,
                p.visible,
                s.warp.centre(),
                s.output
            )
            .hash(&mut h);
        }
    }
    h.finish()
}

/// When a file last changed and how long it is, so an edited sound is made again.
fn stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn hundredths(v: f64) -> i64 {
    (v * 100.0).round() as i64
}

/// Reads a track file: a JSON list of `{t, x, y, scale, visible}`.
fn read_track(path: &Path) -> Result<Vec<TrackPoint>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("The sound's track {} cannot be read: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| {
        format!(
            "The sound's track {} is not a list of moments: {e}",
            path.display()
        )
    })
}

/// A piece's sound for the lab and the panel: what it plays and from where.
pub fn describe(sound: &PieceSound) -> serde_json::Value {
    serde_json::to_value(sound).unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeOut(Mutex<Vec<(PathBuf, Play)>>);
    struct FakeVoice;
    impl Voice for FakeVoice {
        fn position(&self) -> Option<f64> {
            None
        }
        fn finished(&mut self) -> bool {
            false
        }
    }
    impl AudioOut for FakeOut {
        fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
            self.0.lock().unwrap().push((path.to_path_buf(), *play));
            Ok(Box::new(FakeVoice))
        }
        fn available(&self) -> bool {
            true
        }
    }

    #[test]
    fn preview_once_plays_at_piece_and_room_level() {
        let out = Arc::new(FakeOut::default());
        let mut mgr = AmbientSound::new(out.clone(), Arc::new(|_| Ok(())), PathBuf::from("."));
        let mut p = demo_project();
        p.ambient.sound_level = 0.5;
        let sid = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        let mut piece = Piece::new("bird", &sid, &src);
        let mut ps = PieceSound::new("sounds/chirp.wav");
        ps.level = 0.8;
        piece.sound = Some(ps);
        p.ambient.put(piece);

        mgr.preview_once(&p, "bird", Path::new("/show")).unwrap();
        let started = out.0.lock().unwrap();
        assert_eq!(started.len(), 1);
        assert!(!started[0].1.looping);
        assert!((started[0].1.volume - 0.4).abs() < 1e-6);
        assert!(started[0].0.ends_with("chirp.wav"));
    }
}
