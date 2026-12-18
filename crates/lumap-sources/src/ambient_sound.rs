//! The ambient scene's sounds, playing: each piece with a sound is heard from where it is on
//! the wall, as near or far as it is, while the scene is up and the room is not muted.
//!
//! A sound is made ready once (see [`crate::audio::bake`]): placed, moved along its
//! track and cut to the film's loop, into a file in a cache folder. That file then loops in a
//! player of its own. A change to the piece, its surface or the level makes a new one. Headless:
//! it plays through an [`AudioOut`] and makes sounds through a [`Baker`], which tests fake.

use crate::audio::bake::{self, Bake};
use crate::audio::mixer::MixedAudioOut;
use crate::audio::player::{AudioOut, Ffplay, Play, Voice};
use crate::soundscape::Soundscape;
use crate::video::Tools;
use lumap_core::project::ambient_sound::{
    along, commands, hearing, hearing_with_presence, Hearing, PieceSound, TrackPoint, NEAREST_HZ,
};
use lumap_core::project::{Piece, Project, Surface};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Crossfade duration when swapping day parts (seconds).
const DAY_PART_CROSSFADE_SECS: f64 = 1.5;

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
    /// The built-in soundscape `input` is the loop of: it is written there first.
    pub built_in: Option<Soundscape>,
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
    center: [f64; 2],
}

enum Ready {
    Making(mpsc::Receiver<Result<(), String>>),
    Made,
    Failed,
}

struct Sounding {
    piece: String,
    key: u64,
    /// Un-ducked target volume (`0..=1`) used when voice ducking ramps back up.
    base_volume: f64,
    /// The volume it was started or last ramped at, in hundredths.
    volume: i64,
    voice: Box<dyn Voice>,
}

struct FadingOut {
    until: Instant,
    voice: Box<dyn Voice>,
}

/// Plays the ambient scene's sounds.
pub struct AmbientSound {
    out: Arc<dyn AudioOut>,
    baker: Baker,
    cache: PathBuf,
    ready: HashMap<u64, Ready>,
    sounding: Vec<Sounding>,
    fading_out: Vec<FadingOut>,
    died: HashMap<String, u32>,
    /// What was wanted, and from what: read again only when the scene changes.
    wants: Option<(u64, Vec<Want>)>,
    /// One-shot play-once preview started from the Ambient card.
    preview: Option<Box<dyn Voice>>,
    /// Why a sound does not play, once, for the status line.
    pub trouble: Option<String>,
    /// Current presence brightness scale (`0..=1`) and normalized room position `person_xy`.
    presence_level: f64,
    person_xy: Option<[f64; 2]>,
    /// Ducked to [`crate::voice::DUCK_SCALE`] while companion speech is playing.
    voice_ducked: bool,
    /// Whether the player is there, once asked.
    able: std::sync::OnceLock<bool>,
}

impl Default for AmbientSound {
    fn default() -> Self {
        let out: Arc<dyn AudioOut> = if cfg!(test) {
            Arc::new(Ffplay)
        } else {
            let mixed = MixedAudioOut::open_system();
            if mixed.available() {
                Arc::new(mixed)
            } else {
                Arc::new(Ffplay)
            }
        };
        Self::new(
            out,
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
            fading_out: Vec::new(),
            died: HashMap::new(),
            wants: None,
            preview: None,
            trouble: None,
            presence_level: 1.0,
            person_xy: None,
            voice_ducked: false,
            able: std::sync::OnceLock::new(),
        }
    }

    /// Ducks active ambient sounds down to 35% while the companion speaks, ramping back over 0.6 s.
    pub fn set_voice_duck(&mut self, ducked: bool) {
        if ducked == self.voice_ducked {
            return;
        }
        self.voice_ducked = ducked;
        let scale = if ducked {
            crate::voice::DUCK_SCALE
        } else {
            1.0
        };
        let secs = if ducked {
            0.08
        } else {
            crate::voice::DUCK_RETURN_SECS
        };
        for s in &mut self.sounding {
            let target = (s.base_volume * scale).clamp(0.0, 1.0);
            if s.voice.set_volume_over(target, secs) {
                s.volume = hundredths(target);
            }
        }
    }

    /// True when the room's sounds can be played at all: the player is there. Asked once and
    /// remembered, so the check before going live can ask every frame.
    pub fn can_play(&self) -> bool {
        *self.able.get_or_init(|| self.out.available())
    }

    /// How loud the room's sounds are right now, left and right, 0 to 1: `None` when the
    /// player has no meter to read.
    pub fn levels(&self) -> Option<[f32; 2]> {
        self.out.levels()
    }

    /// How loud each frequency band of the room's sounds is right now: `None` when the
    /// player has no samples to look at.
    pub fn bands(&self) -> Option<crate::bands::Bands> {
        self.out.bands()
    }

    /// Updates room-presence attenuation (`level` in `0..=1`) and optional nearby person coords.
    pub fn set_presence(&mut self, level: f64, person_xy: Option<[f64; 2]>) {
        self.presence_level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.person_xy = person_xy;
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
        self.fading_out.clear();
        self.preview = None;
    }

    /// Smoothly fades out active ambient sounds over `fade_secs` before dropping them.
    pub fn fade_out_all(&mut self, fade_secs: f64) {
        let now = Instant::now();
        let dur = Duration::from_secs_f64(fade_secs.clamp(0.05, 5.0));
        for mut s in self.sounding.drain(..) {
            if s.voice.set_volume_over(0.0, dur.as_secs_f64()) {
                self.fading_out.push(FadingOut {
                    until: now + dur,
                    voice: s.voice,
                });
            }
        }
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
        let input = match Soundscape::of(&sound.path) {
            Some(scape) => {
                let made = self.cache.join(scape.file_name());
                scape.write_to(&made)?;
                made
            }
            None => crate::resolve(&sound.path.to_string_lossy(), base),
        };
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
        let mix = if heard { 1.0 } else { 0.0 };
        self.tick_mix(
            project,
            base,
            mix,
            false,
            project.ambient.leave_seconds(),
            hour,
            today,
        );
    }

    /// Ticks ambient audio with continuous visual `mix` (fading in/out with GO and blackout),
    /// live glitch-free volume updates, and smooth day-part crossfades.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub fn tick_mix(
        &mut self,
        project: &Project,
        base: &Path,
        mix: f64,
        blackout: bool,
        leave_secs: f64,
        hour: Option<f64>,
        today: Option<lumap_core::sun::SunTimes>,
    ) {
        let now = Instant::now();
        self.fading_out
            .retain_mut(|f| now < f.until && !f.voice.finished());

        let a = &project.ambient;
        let effective_mix = if blackout { 0.0 } else { mix.clamp(0.0, 1.0) };
        let pres_level = self.presence_level;
        let pres_xy = self.person_xy;
        if !a.sound || a.sound_level <= 0.0 || effective_mix <= 1e-4 || pres_level <= 1e-4 {
            if self.sounding.iter().any(|_| true) {
                self.fade_out_all(leave_secs);
            }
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
        let mut departing = Vec::new();
        let mut kept_sounding = Vec::with_capacity(self.sounding.len());
        for mut s in self.sounding.drain(..) {
            if let Some(w) = wants.iter().find(|w| w.piece == s.piece && w.key == s.key) {
                if s.voice.finished() {
                    died.push(s.piece);
                    continue;
                }
                let adj = hearing_with_presence(
                    Hearing {
                        gain: w.volume,
                        pan: 0.0,
                        lowpass_hz: NEAREST_HZ,
                    },
                    w.center,
                    pres_xy,
                    pres_level,
                );
                let base_target = (adj.gain * effective_mix).clamp(0.0, 1.0);
                s.base_volume = base_target;
                let duck = if self.voice_ducked {
                    crate::voice::DUCK_SCALE
                } else {
                    1.0
                };
                let target = (base_target * duck).clamp(0.0, 1.0);
                let target_h = hundredths(target);
                if target_h != s.volume {
                    if s.voice.set_volume(target) {
                        s.volume = target_h;
                    } else {
                        // Fall back to voice restart only when backend lacks live volume control.
                        continue;
                    }
                }
                kept_sounding.push(s);
            } else {
                departing.push(s);
            }
        }
        self.sounding = kept_sounding;
        let fade_dur = Duration::from_secs_f64(DAY_PART_CROSSFADE_SECS);
        for mut s in departing {
            if s.voice.set_volume_over(0.0, DAY_PART_CROSSFADE_SECS) {
                self.fading_out.push(FadingOut {
                    until: now + fade_dur,
                    voice: s.voice,
                });
            }
        }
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
                let adj = hearing_with_presence(
                    Hearing {
                        gain: w.volume,
                        pan: 0.0,
                        lowpass_hz: NEAREST_HZ,
                    },
                    w.center,
                    pres_xy,
                    pres_level,
                );
                let base_target = (adj.gain * effective_mix).clamp(0.0, 1.0);
                self.start_at(
                    w,
                    base_target,
                    if self.fading_out.is_empty() { 0.0 } else { 0.8 },
                );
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
                // A built-in soundscape is computed where its file would be, then placed in
                // the room like any other.
                let written = job.built_in.map_or(Ok(()), |s| s.write_to(&job.input));
                let _ = tx.send(written.and_then(|()| baker(&job)));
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

    fn start_at(&mut self, w: &Want, base_volume: f64, fade_in: f64) {
        let duck = if self.voice_ducked {
            crate::voice::DUCK_SCALE
        } else {
            1.0
        };
        let initial = (base_volume * duck).clamp(0.0, 1.0);
        let play = Play {
            from: 0.0,
            end: f64::INFINITY,
            fade_in,
            fade_out: 0.0,
            looping: true,
            volume: initial,
        };
        match self.out.start(&w.job.output, &play) {
            Ok(voice) => self.sounding.push(Sounding {
                piece: w.piece.clone(),
                key: w.key,
                base_volume,
                volume: hundredths(initial),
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
        let built_in = Soundscape::of(&sound.path);
        let input = built_in.map_or_else(
            || crate::resolve(&sound.path.to_string_lossy(), base),
            |scape| self.cache.join(scape.file_name()),
        );
        let width = project
            .outputs
            .iter()
            .find(|o| o.id == surface.output)
            .map_or(1920.0, |o| f64::from(o.width));
        // Heard from where the piece is: its zone of the surface when it has one.
        let centre = piece
            .zone
            .map_or_else(|| surface.warp.centre(), |z| z.warp(&surface.warp).centre());
        let x = sound.at.map_or(centre.x, |a| a[0]);
        let cy = sound.at.map_or(centre.y, |a| a[1]);
        let track = sound.track.as_ref().and_then(|t| {
            let path = crate::resolve(&t.to_string_lossy(), base);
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
        // A file is made again when it changes; a soundscape's loop is named by its version.
        built_in
            .map_or_else(|| stamp(&input), |_| None)
            .hash(&mut h);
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
                built_in,
            },
            key,
            volume,
            center: [x, cy],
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
                "{} {} {} {sound:?} {:?} {:?} {}",
                p.id,
                p.opacity,
                p.visible,
                s.warp.centre(),
                p.zone,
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
    fn it_says_whether_it_can_play_and_reads_the_meter_of_a_player_that_has_one() {
        // A player with no meter: nothing to read, but it can play.
        let plain = AmbientSound::new(
            Arc::new(FakeOut::default()),
            Arc::new(|_| Ok(())),
            PathBuf::from("."),
        );
        assert!(plain.can_play());
        assert_eq!(plain.levels(), None);
        // The mixer has one.
        let mixed = AmbientSound::new(
            Arc::new(MixedAudioOut::headless(Arc::new(|_| {
                Err("nothing to decode".to_string())
            }))),
            Arc::new(|_| Ok(())),
            PathBuf::from("."),
        );
        assert!(mixed.can_play());
        assert_eq!(mixed.levels(), Some([0.0, 0.0]));
        // A player that is not there.
        let none = AmbientSound::new(
            Arc::new(crate::audio::player::FakeOut::broken("no ffplay")),
            Arc::new(|_| Ok(())),
            PathBuf::from("."),
        );
        assert!(!none.can_play());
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

    #[test]
    fn live_level_changes_without_restart_and_go_fades_out_smoothly() {
        let out = Arc::new(crate::audio::player::FakeOut::default());
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("loop.wav");
        std::fs::write(&wav, b"RIFF").unwrap();
        let mut mgr = AmbientSound::new(
            out.clone(),
            Arc::new(|j| {
                std::fs::create_dir_all(j.output.parent().unwrap()).unwrap();
                std::fs::write(&j.output, b"RIFF").unwrap();
                Ok(())
            }),
            dir.path().join("cache"),
        );
        let mut p = demo_project();
        p.ambient.sound_level = 0.8;
        let sid = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        let mut piece = Piece::new("bird", &sid, &src);
        let mut ps = PieceSound::new(wav.to_string_lossy().as_ref());
        ps.level = 1.0;
        piece.sound = Some(ps);
        p.ambient.put(piece);

        // First tick starts bake; poll briefly until Ready::Making finishes & starts 1 voice.
        mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        for _ in 0..50 {
            if !out.started().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        }
        assert_eq!(out.started().len(), 1);
        assert_eq!(mgr.sounding(), vec!["bird"]);

        // Changing room sound_level updates volume live without starting a second voice!
        p.ambient.sound_level = 0.35;
        mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        assert_eq!(out.started().len(), 1);
        assert!(out
            .volume_changes()
            .iter()
            .any(|v| (*v - 0.35).abs() < 1e-4));

        // GO sets visual mix -> 0.0: fades out smoothly rather than cutting dead immediately.
        mgr.tick_mix(&p, dir.path(), 0.0, false, 0.5, None, None);
        assert!(mgr.sounding().is_empty());
        assert_eq!(out.stopped(), 0);
        assert!(out.volume_changes().contains(&0.0));
    }

    #[test]
    fn a_built_in_soundscape_is_computed_into_the_cache_then_placed_and_played() {
        let out = Arc::new(crate::audio::player::FakeOut::default());
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let jobs: Arc<Mutex<Vec<Job>>> = Arc::default();
        let seen = Arc::clone(&jobs);
        let mut mgr = AmbientSound::new(
            out.clone(),
            Arc::new(move |j| {
                // Its loop is on the disk before it is placed in the room.
                if !j.input.is_file() {
                    return Err("the loop was not written first".to_string());
                }
                seen.lock().unwrap().push(j.clone());
                std::fs::write(&j.output, b"RIFF").map_err(|e| e.to_string())
            }),
            cache.clone(),
        );
        let mut p = demo_project();
        let sid = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        let mut piece = Piece::new("fire", &sid, &src);
        piece.sound = Some(PieceSound::new(Soundscape::Hearth.path()));
        p.ambient.put(piece);

        // No file of the show's is read: the base folder does not even exist.
        let base = dir.path().join("no-such-folder");
        mgr.tick_mix(&p, &base, 1.0, false, 1.0, None, None);
        for _ in 0..1500 {
            if !out.started().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            mgr.tick_mix(&p, &base, 1.0, false, 1.0, None, None);
        }
        assert_eq!(out.started().len(), 1);
        assert_eq!(mgr.sounding(), vec!["fire"]);
        {
            let jobs = jobs.lock().unwrap();
            assert_eq!(jobs.len(), 1);
            assert_eq!(jobs[0].built_in, Some(Soundscape::Hearth));
            assert_eq!(jobs[0].input, cache.join(Soundscape::Hearth.file_name()));
            assert!(jobs[0].output.starts_with(&cache));
        }
        // Looked at again it is the same sound: its name does not hang on its file's date.
        mgr.tick_mix(&p, &base, 1.0, false, 1.0, None, None);
        assert_eq!(jobs.lock().unwrap().len(), 1);
        assert_eq!(out.started().len(), 1);

        // Heard once from the Customize drawer: the loop itself, no file of the show's.
        mgr.preview_once(&p, "fire", &base).unwrap();
        assert_eq!(out.started().len(), 2);
    }

    #[test]
    fn presence_proximity_lifts_volume_live_and_empty_room_fades_out() {
        let out = Arc::new(crate::audio::player::FakeOut::default());
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("purr.wav");
        std::fs::write(&wav, b"RIFF").unwrap();
        let mut mgr = AmbientSound::new(
            out.clone(),
            Arc::new(|j| {
                std::fs::create_dir_all(j.output.parent().unwrap()).unwrap();
                std::fs::write(&j.output, b"RIFF").unwrap();
                Ok(())
            }),
            dir.path().join("cache"),
        );
        let mut p = demo_project();
        p.ambient.sound_level = 0.6;
        let sid = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        let c = p.surfaces[0].warp.centre();
        let mut piece = Piece::new("mote", &sid, &src);
        let mut ps = PieceSound::new(wav.to_string_lossy().as_ref());
        ps.level = 1.0;
        piece.sound = Some(ps);
        p.ambient.put(piece);

        mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        for _ in 0..50 {
            if !out.started().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        }
        assert_eq!(out.started().len(), 1);

        // Standing next to Mote raises its live volume above baseline 0.6 without restarting.
        mgr.set_presence(1.0, Some([c.x, c.y]));
        mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        assert_eq!(out.started().len(), 1);
        assert!(
            out.volume_changes().iter().any(|v| *v > 0.7),
            "{:?}",
            out.volume_changes()
        );

        // Extended empty room fades audio cleanly out.
        mgr.set_presence(0.0, None);
        mgr.tick_mix(&p, dir.path(), 1.0, false, 0.5, None, None);
        assert!(mgr.sounding().is_empty());
        assert!(out.volume_changes().contains(&0.0));
    }

    #[test]
    fn voice_ducking_attenuates_ambient_to_35_percent_and_returns_smoothly() {
        let out = Arc::new(crate::audio::player::FakeOut::default());
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("rain.wav");
        std::fs::write(&wav, b"RIFF").unwrap();
        let mut mgr = AmbientSound::new(
            out.clone(),
            Arc::new(|j| {
                std::fs::create_dir_all(j.output.parent().unwrap()).unwrap();
                std::fs::write(&j.output, b"RIFF").unwrap();
                Ok(())
            }),
            dir.path().join("cache"),
        );
        let mut p = demo_project();
        p.ambient.sound_level = 1.0;
        let sid = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        let mut piece = Piece::new("rain", &sid, &src);
        let mut ps = PieceSound::new(wav.to_string_lossy().as_ref());
        ps.level = 1.0;
        piece.sound = Some(ps);
        p.ambient.put(piece);

        mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        for _ in 0..50 {
            if !out.started().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        }
        assert_eq!(out.started().len(), 1);
        mgr.set_voice_duck(true);
        assert!(
            out.volume_changes()
                .iter()
                .any(|v| (*v - crate::voice::DUCK_SCALE).abs() < 0.02),
            "{:?}",
            out.volume_changes()
        );
        mgr.set_voice_duck(false);
        assert!(
            out.volume_changes().iter().any(|v| (*v - 1.0).abs() < 0.02),
            "{:?}",
            out.volume_changes()
        );
    }
}
