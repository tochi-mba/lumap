//! The ambient scene's sounds, playing: each piece with a sound is heard live from where it
//! is on the wall, as near or far as it is, while the scene is up and the room is not muted.
//!
//! A sound is cut to the film's loop and seam-folded once (see [`crate::audio::bake`]) into a
//! cache folder. Spatial panning, distance attenuation, and muffled cover filtering happen live
//! each frame in the mixer via [`Voice::set_place`] and [`Voice::set_lowpass_hz`]. Headless:
//! it plays through an [`AudioOut`] and makes loops through a [`Baker`], which tests fake.

use crate::audio::bake::{self, Bake};
use crate::audio::mixer::MixedAudioOut;
use crate::audio::player::{AudioOut, Ffplay, Play, Voice};
use crate::soundscape::Soundscape;
use crate::video::Tools;
use lumap_core::project::ambient_sound::{
    hearing_with_presence, place_of, track_sample, Hearing, PieceSound, TrackPoint,
};
use lumap_core::project::{Piece, Project, Surface};
use lumap_core::room_sound::Place;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Crossfade duration when swapping day parts (seconds).
const DAY_PART_CROSSFADE_SECS: f64 = 1.5;

/// A sound that dies this many times is not started again until the scene changes.
const TRIES: u32 = 3;

/// One sound to make ready (loop-cut and seam-folded).
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    /// The sound file.
    pub input: PathBuf,
    /// The made file.
    pub output: PathBuf,
    /// The loop's length; the file's own when `None`.
    pub length: Option<f64>,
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
    room_x: f64,
    center: [f64; 2],
    depth: f64,
    width: f64,
    track: Option<Vec<TrackPoint>>,
    track_length: Option<f64>,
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
    /// Last spatial place sent to `voice`.
    place: Place,
    /// Last low-pass cutoff sent to `voice`, rounded to whole Hz.
    lowpass_hz: i64,
    /// Fallback clock if the backend does not report playback cursor yet.
    started: Instant,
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
        // A fade that is not a number would end lumap at `from_secs_f64`.
        let secs = if fade_secs.is_finite() {
            fade_secs
        } else {
            1.0
        };
        let dur = Duration::from_secs_f64(secs.clamp(0.05, 5.0));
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
        let mut voice = self.out.start(&input, &play)?;
        if let Some(surface) = project.surfaces.iter().find(|s| s.id == piece.surface) {
            let centre = piece
                .zone
                .map_or_else(|| surface.warp.centre(), |z| z.warp(&surface.warp).centre());
            let x = sound.at.map_or(centre.x, |a| a[0]);
            let (place, _, lowpass_hz) = place_of(x, sound.depth, false);
            let _ = voice.set_place(place);
            let _ = voice.set_lowpass_hz(lowpass_hz);
        }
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
    /// live glitch-free volume updates, live spatial placement, and smooth day-part crossfades.
    #[allow(clippy::too_many_arguments)]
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
        // A sound decoded on a thread of its own that could not be decoded says so now.
        if let Some(why) = self.out.take_trouble() {
            self.trouble = Some(why);
        }

        let a = &project.ambient;
        let effective_mix = if blackout { 0.0 } else { mix.clamp(0.0, 1.0) };
        let pres_level = self.presence_level;
        let pres_xy = self.person_xy;
        if !a.sound || a.sound_level <= 0.0 || effective_mix <= 1e-4 || pres_level <= 1e-4 {
            if !self.sounding.is_empty() {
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
        let fade_out_secs = if !a.part_cross_minutes.is_finite() || a.part_cross_minutes <= 0.0 {
            DAY_PART_CROSSFADE_SECS
        } else {
            (a.part_cross_minutes * 60.0).clamp(DAY_PART_CROSSFADE_SECS, 3600.0)
        };
        let fade_in_secs = (fade_out_secs * 0.5).clamp(0.8, 1800.0);
        let wants = self
            .wants
            .as_ref()
            .map(|(_, w)| w.clone())
            .unwrap_or_default();
        self.update_sounding(
            &wants,
            effective_mix,
            pres_xy,
            pres_level,
            fade_out_secs,
            now,
        );
        self.start_missing(&wants, effective_mix, pres_xy, pres_level, fade_in_secs);
    }

    fn update_sounding(
        &mut self,
        wants: &[Want],
        effective_mix: f64,
        pres_xy: Option<[f64; 2]>,
        pres_level: f64,
        fade_out_secs: f64,
        now: Instant,
    ) {
        let mut died = Vec::new();
        let mut departing = Vec::new();
        let mut kept_sounding = Vec::with_capacity(self.sounding.len());
        let duck = if self.voice_ducked {
            crate::voice::DUCK_SCALE
        } else {
            1.0
        };
        for mut s in self.sounding.drain(..) {
            if let Some(w) = wants.iter().find(|w| w.piece == s.piece && w.key == s.key) {
                if s.voice.finished() {
                    died.push(s.piece);
                    continue;
                }
                let (place, adj_gain, lowpass_hz) =
                    evaluate_want(w, s.voice.position(), s.started, pres_xy, pres_level);
                let base_target = (adj_gain * effective_mix).clamp(0.0, 1.0);
                s.base_volume = base_target;
                let target = (base_target * duck).clamp(0.0, 1.0);
                let target_h = hundredths(target);
                if target_h != s.volume {
                    if s.voice.set_volume(target) {
                        s.volume = target_h;
                    } else {
                        continue;
                    }
                }
                if place_changed(s.place, place) && s.voice.set_place(place) {
                    s.place = place;
                }
                let lp_round = lowpass_hz.round() as i64;
                if lp_round != s.lowpass_hz && s.voice.set_lowpass_hz(lowpass_hz) {
                    s.lowpass_hz = lp_round;
                }
                kept_sounding.push(s);
            } else {
                departing.push(s);
            }
        }
        self.sounding = kept_sounding;
        let fade_dur = Duration::try_from_secs_f64(fade_out_secs).unwrap_or(Duration::ZERO);
        for mut s in departing {
            if s.voice.set_volume_over(0.0, fade_out_secs) {
                self.fading_out.push(FadingOut {
                    until: now + fade_dur,
                    voice: s.voice,
                });
            }
        }
        for piece in died {
            *self.died.entry(piece).or_default() += 1;
        }
    }

    fn start_missing(
        &mut self,
        wants: &[Want],
        effective_mix: f64,
        pres_xy: Option<[f64; 2]>,
        pres_level: f64,
        fade_in_secs: f64,
    ) {
        for w in wants {
            if self.sounding.iter().any(|s| s.piece == w.piece)
                || self.died.get(&w.piece).is_some_and(|n| *n >= TRIES)
            {
                continue;
            }
            if self.made(w) {
                let (place, adj_gain, lowpass_hz) =
                    evaluate_want(w, Some(0.0), Instant::now(), pres_xy, pres_level);
                let base_target = (adj_gain * effective_mix).clamp(0.0, 1.0);
                let fade_in = if self.fading_out.is_empty() {
                    0.0
                } else {
                    fade_in_secs
                };
                self.start_at(w, place, base_target, lowpass_hz, fade_in);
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

    fn start_at(
        &mut self,
        w: &Want,
        place: Place,
        base_volume: f64,
        lowpass_hz: f64,
        fade_in: f64,
    ) {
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
            Ok(mut voice) => {
                let _ = voice.set_place(place);
                let _ = voice.set_lowpass_hz(lowpass_hz);
                self.sounding.push(Sounding {
                    piece: w.piece.clone(),
                    key: w.key,
                    base_volume,
                    volume: hundredths(initial),
                    place,
                    lowpass_hz: lowpass_hz.round() as i64,
                    started: Instant::now(),
                    voice,
                });
            }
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
        let mut enabled_outputs: Vec<&lumap_core::project::Output> =
            project.outputs.iter().filter(|o| o.enabled).collect();
        enabled_outputs.sort_by(|a, b| {
            a.placement
                .as_ref()
                .map_or(0, |p| p.x)
                .cmp(&b.placement.as_ref().map_or(0, |p| p.x))
                .then_with(|| a.id.cmp(&b.id))
        });
        let width = enabled_outputs
            .iter()
            .find(|o| o.id == surface.output)
            .map_or(1920.0, |o| f64::from(o.width));
        let centre = piece
            .zone
            .map_or_else(|| surface.warp.centre(), |z| z.warp(&surface.warp).centre());
        let local_x = sound.at.map_or(centre.x, |a| a[0]);
        let x = if enabled_outputs.len() > 1 {
            if let Some(idx) = enabled_outputs.iter().position(|o| o.id == surface.output) {
                ((idx as f64) + local_x.clamp(0.0, 1.0)) / enabled_outputs.len() as f64
            } else {
                local_x
            }
        } else {
            local_x
        };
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
        let track_max = track
            .as_ref()
            .and_then(|t| t.iter().map(|p| p.t).reduce(f64::max));
        let length = sound
            .loop_seconds
            .filter(|l| l.is_finite() && *l > 0.0)
            .or(track_max);
        let mut h = DefaultHasher::new();
        input.hash(&mut h);
        built_in
            .map_or_else(|| stamp(&input), |_| None)
            .hash(&mut h);
        format!("{length:?}").hash(&mut h);
        let key = h.finish();
        let volume = (project.ambient.sound_level * sound.level * piece.opacity).clamp(0.0, 1.0);
        Some(Want {
            piece: piece.id.clone(),
            job: Job {
                input,
                output: self.cache.join(format!("{key:016x}.wav")),
                length,
                built_in,
            },
            key,
            volume,
            room_x: x,
            center: [local_x, cy],
            depth: sound.depth,
            width,
            track,
            track_length: length,
        })
    }
}

fn evaluate_want(
    w: &Want,
    pos: Option<f64>,
    started: Instant,
    pres_xy: Option<[f64; 2]>,
    pres_level: f64,
) -> (Place, f64, f64) {
    let (place_x, depth, hidden) = match &w.track {
        Some(track) => {
            let raw_t = pos.unwrap_or_else(|| started.elapsed().as_secs_f64());
            let t = match w.track_length {
                Some(len) if len > 0.0 => raw_t % len,
                _ => raw_t,
            };
            track_sample(track, w.width, t)
        }
        None => (w.room_x, w.depth, false),
    };
    let (place, dist_gain, lowpass_hz) = place_of(place_x, depth, hidden);
    let adj = hearing_with_presence(
        Hearing {
            gain: w.volume * dist_gain,
            pan: 0.0,
            lowpass_hz,
        },
        w.center,
        pres_xy,
        pres_level,
    );
    (place, adj.gain, adj.lowpass_hz)
}

fn place_changed(a: Place, b: Place) -> bool {
    (a.round - b.round).abs() > 1e-3
        || (a.far - b.far).abs() > 1e-3
        || (a.spread - b.spread).abs() > 1e-3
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
#[path = "ambient_sound_tests.rs"]
mod tests;
