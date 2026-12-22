//! The wall loops follow the show and the room. Which loops sound, and how loud, is worked
//! out from what the show's placed loops are (with the sounds its pieces offer them), where they
//! are (their surfaces and the outputs those are on), the custom sounds decoded so far, and the
//! room's audio environment (show mode, sleep, wind-down, Focus, the room's volume). Every frame
//! [`Editor::keep_wall_loops_in_step`] compares those with what the voices were last set from,
//! and sets them again only when one has changed. So going live, a show ending, the room going
//! to sleep, undo and redo, a surface or output moved, a custom sound that has just been decoded,
//! and a show taken in by the playlist, the demo or a saved spot are all heard the same way,
//! without a call at each of them.
//!
//! A custom loop sound (one a piece offers, `custom:<path>`) is decoded on a thread of its own
//! with the ffmpeg tools lumap finds, once for each file at a time, and its loop is silent until
//! it is ready. One that cannot be decoded (or whose file is not there) is said once on the
//! status line and stays silent: it never plays another sound in its place.

use super::{with_audio_rt, with_audio_rt_mut, Editor};
use crate::state::soundboard::{built_in_loop_clip, WallSoundLoop, SOUNDBOARD_LOOPS_KEY};
use lumap_core::project::Project;
use lumap_core::warp::WarpKind;
use lumap_sources::audio::mixer::{ClipDecoder, PcmClip};
use lumap_sources::audio::spatial_sfx::try_load_custom_sfx;
use lumap_sources::soundscape::{Soundscape, RATE as SOUNDSCAPE_RATE};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The longest stretch of a custom sound a wall loop repeats, in seconds.
const CUSTOM_LOOP_SECS: f32 = 12.0;

/// What a show's wall loop voices were last set from.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WallLoopsKey {
    /// The show's placed loops, as saved.
    loops: Option<toml::Value>,
    /// The custom sounds its pieces offer the loops.
    sounds: u64,
    /// Where the loops are: their surfaces' corners and the outputs ([`loop_places`]).
    places: u64,
    /// How many custom sound decodes had landed ([`LoopDecodes::landed`]).
    decoded: u64,
    /// The room's part of every loop's level ([`Editor::wall_loops_gain`]).
    gain: u32,
}

/// Decodes handed back by their threads and not taken in yet: the clip id, and the clip or the
/// sentence that says why there is none.
type Landed = Vec<(String, Result<PcmClip, String>)>;

/// The custom loop sounds of one show: decoding, decoded, and those that cannot be. It lives in
/// the show's room audio, so ending the show's sound ([`Editor::end_room_audio`]) lets go of it
/// and a decode still running then hands its sound to nobody.
#[derive(Default)]
pub(super) struct LoopDecodes {
    /// Clip ids being decoded now: one decode for each file at a time.
    pending: HashSet<String>,
    /// Decoded custom sounds, by clip id; only those a placed loop plays are kept.
    ready: HashMap<String, PcmClip>,
    /// Clip ids that could not be decoded: said once, silent, not tried again while placed.
    failed: HashSet<String>,
    /// Where the decode threads hand their sounds back.
    handed: Arc<Mutex<Landed>>,
    /// How many decodes have been handed back, counted after each is in `handed`.
    landed: Arc<AtomicU64>,
    /// The decoder (`None`: the real one, with the ffmpeg tools lumap finds); a test holds one.
    decoder: Option<ClipDecoder>,
}

/// The custom sounds the show's pieces offer the soundboard, folded into a number.
fn custom_sounds(project: &Project) -> u64 {
    let mut h = DefaultHasher::new();
    for sound in project
        .ambient
        .pieces
        .iter()
        .filter_map(|p| p.sound.as_ref())
    {
        sound.path.hash(&mut h);
    }
    h.finish()
}

/// Where the loops are heard from, folded into a number: the corners of each loop's surface
/// and the output it is on, and the outputs that share the room (see `room_x_across_outputs`).
/// Reads the saved loops in place: it runs every frame and allocates nothing.
fn loop_places(project: &Project) -> u64 {
    let mut h = DefaultHasher::new();
    for o in &project.outputs {
        o.id.hash(&mut h);
        o.enabled.hash(&mut h);
        o.placement.as_ref().map(|p| p.x).hash(&mut h);
    }
    let surfaces = project
        .extra
        .get(SOUNDBOARD_LOOPS_KEY)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|l| l.get("surface_id")?.as_str());
    for id in surfaces {
        let Some(surface) = project.surface(id) else {
            0_u8.hash(&mut h);
            continue;
        };
        surface.output.hash(&mut h);
        let corners: &[lumap_core::geom::Vec2] = match &surface.warp {
            WarpKind::Quad(q) => &q.corners,
            WarpKind::Bezier(b) => &b.control_points,
        };
        for p in corners {
            p.x.to_bits().hash(&mut h);
            p.y.to_bits().hash(&mut h);
        }
    }
    h.finish()
}

/// The decoder a show uses when no test gave it one: a WAV is read as it is, any other sound
/// through ffmpeg (found on the decoding thread, never the frame's).
fn real_decoder() -> ClipDecoder {
    Arc::new(|path: &Path| {
        let tools = lumap_sources::video::Tools::from_env();
        try_load_custom_sfx(Some(&tools), path, CUSTOM_LOOP_SECS)
    })
}

/// A built-in soundscape's loop at the mixer's rate (each of its frames twice).
fn soundscape_clip(scape: Soundscape) -> PcmClip {
    let times = (lumap_sources::audio::mixer::SAMPLE_RATE / SOUNDSCAPE_RATE).max(1);
    let frames = scape.frames();
    let mut samples = Vec::with_capacity(frames.len() * 2 * usize::try_from(times).unwrap_or(1));
    for [l, r] in frames {
        for _ in 0..times {
            samples.push(l);
            samples.push(r);
        }
    }
    PcmClip::from_stereo(samples)
}

/// The plain sentence for a loop sound that could not be decoded.
fn silent_sentence(file: &Path) -> String {
    let name = file.file_name().map_or_else(
        || file.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    if file.is_file() {
        format!("The sound file {name} could not be played, so its wall loop is silent.")
    } else {
        format!("The sound file {name} was not found, so its wall loop is silent.")
    }
}

/// How one custom sound is made ready on its thread.
enum Job {
    /// A file, decoded by the show's decoder.
    File(PathBuf, ClipDecoder),
    /// A built-in soundscape, made in code.
    Soundscape(Soundscape),
}

impl Job {
    fn run(self) -> Result<PcmClip, String> {
        match self {
            Self::Soundscape(scape) => Ok(soundscape_clip(scape)),
            Self::File(file, decoder) => decoder(&file)
                .and_then(|clip| {
                    if clip.frames() == 0 {
                        Err("it holds no sound".to_string())
                    } else {
                        Ok(clip)
                    }
                })
                .map_err(|why| {
                    log::warn!(
                        "the loop sound {} could not be decoded: {why}",
                        file.display()
                    );
                    silent_sentence(&file)
                }),
        }
    }
}

/// Hands one decode's result back and counts it, in that order, so a frame that sees the count
/// finds the result.
fn hand_back(handed: &Mutex<Landed>, landed: &AtomicU64, id: String, r: Result<PcmClip, String>) {
    handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((id, r));
    landed.fetch_add(1, Ordering::AcqRel);
}

/// Runs `job` on a thread of its own and hands its sound back as clip `id`.
fn decode_aside(id: String, job: Job, handed: Arc<Mutex<Landed>>, landed: Arc<AtomicU64>) {
    let (handed2, landed2, id2) = (Arc::clone(&handed), Arc::clone(&landed), id.clone());
    let spawned = std::thread::Builder::new()
        .name("lumap-loop-decode".into())
        .spawn(move || hand_back(&handed, &landed, id, job.run()));
    if let Err(e) = spawned {
        log::warn!("a loop sound could not be made ready: {e}");
        let why = "A wall loop's sound could not be made ready, so its loop is silent.";
        hand_back(&handed2, &landed2, id2, Err(why.into()));
    }
}

/// Takes in the decodes handed back: each sound into `ready`, each failure into `failed`.
/// Forgets the sounds and failures no placed loop plays. The sentences of new failures a placed
/// loop plays, to be said.
fn take_in(d: &mut LoopDecodes, placed: &HashSet<&str>) -> Vec<String> {
    let handed = std::mem::take(&mut *d.handed.lock().unwrap_or_else(PoisonError::into_inner));
    let mut said = Vec::new();
    for (id, result) in handed {
        d.pending.remove(&id);
        match result {
            Ok(clip) => {
                d.ready.insert(id, clip);
            }
            Err(why) => {
                if placed.contains(id.as_str()) && d.failed.insert(id) {
                    said.push(why);
                }
            }
        }
    }
    d.ready.retain(|id, _| placed.contains(id.as_str()));
    d.failed.retain(|id| placed.contains(id.as_str()));
    said
}

impl Editor {
    /// The room's part of a wall loop's level: the audio environment (0 while a show has the
    /// room or the room sleeps, lower in the wind-down, 0 in Focus) times the room's volume (0
    /// when its sound is off).
    pub(crate) fn wall_loops_gain(&self) -> f32 {
        let env = self.effective_audio_env().room_gain_scale(true);
        let master = if self.project.ambient.sound {
            (self.project.ambient.sound_level as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        env * master
    }

    fn wall_loops_key(&self, decoded: u64) -> WallLoopsKey {
        WallLoopsKey {
            loops: self.project.extra.get(SOUNDBOARD_LOOPS_KEY).cloned(),
            sounds: custom_sounds(&self.project),
            places: loop_places(&self.project),
            decoded,
            gain: self.wall_loops_gain().to_bits(),
        }
    }

    /// Whether the voices were last set from what the show and the room are now. Copies
    /// nothing: it runs every frame.
    fn wall_loops_in_step(&self) -> bool {
        let loops = self.project.extra.get(SOUNDBOARD_LOOPS_KEY);
        let sounds = custom_sounds(&self.project);
        let places = loop_places(&self.project);
        let gain = self.wall_loops_gain().to_bits();
        with_audio_rt(self.session_id, |rt| {
            let decoded = rt.loop_decodes.landed.load(Ordering::Acquire);
            rt.loops_synced_to.as_ref().is_some_and(|k| {
                k.loops.as_ref() == loops
                    && k.sounds == sounds
                    && k.places == places
                    && k.decoded == decoded
                    && k.gain == gain
            })
        })
    }

    /// Remembers that the voices were set from what the show and the room are now, with
    /// `decoded` the decodes counted before the ones handed back were taken in.
    pub(crate) fn note_wall_loops_synced(&self, decoded: u64) {
        let key = self.wall_loops_key(decoded);
        with_audio_rt_mut(self.session_id, |rt| rt.loops_synced_to = Some(key));
    }

    /// The sound each of `loops` plays, in order: a built-in one at once, a custom one once it
    /// is decoded (`None` until then, and for one that cannot be). Starts the decodes not
    /// started yet, never waits for one, and says each sound that cannot be decoded once. Also
    /// the decodes counted before those handed back were taken in, for
    /// [`Self::note_wall_loops_synced`].
    pub(crate) fn wall_loop_clips(
        &mut self,
        loops: &[WallSoundLoop],
    ) -> (u64, Vec<Option<PcmClip>>) {
        let placed: HashSet<&str> = loops.iter().map(|l| l.clip_id.as_str()).collect();
        let base = self.base_dir();
        let (decoded, said, clips) = with_audio_rt_mut(self.session_id, |rt| {
            let d = &mut rt.loop_decodes;
            // Counted first: a decode handed back after this is seen by the next frame.
            let decoded = d.landed.load(Ordering::Acquire);
            let said = take_in(d, &placed);
            let mut starts = Vec::new();
            let clips: Vec<Option<PcmClip>> = loops
                .iter()
                .map(|l| {
                    let id = l.clip_id.as_str();
                    if let Some(clip) = built_in_loop_clip(id).or_else(|| d.ready.get(id).cloned())
                    {
                        return Some(clip);
                    }
                    if !d.failed.contains(id) && d.pending.insert(id.to_string()) {
                        let raw = id.strip_prefix("custom:").unwrap_or(id).trim();
                        let job = match Soundscape::of(Path::new(raw)) {
                            Some(scape) => Job::Soundscape(scape),
                            None => Job::File(
                                lumap_sources::resolve(raw, &base),
                                d.decoder.clone().unwrap_or_else(real_decoder),
                            ),
                        };
                        starts.push((id.to_string(), job));
                    }
                    None
                })
                .collect();
            for (id, job) in starts {
                decode_aside(id, job, Arc::clone(&d.handed), Arc::clone(&d.landed));
            }
            (decoded, said, clips)
        });
        for sentence in said {
            self.say_after_status(&sentence);
        }
        (decoded, clips)
    }

    /// Says `sentence` after what the status line already says, never instead of it.
    fn say_after_status(&mut self, sentence: &str) {
        self.status = match self.status.trim_end() {
            "" | "ready" => sentence.to_string(),
            said if said.ends_with(['.', '!', '?']) => format!("{said} {sentence}"),
            said => format!("{said}. {sentence}"),
        };
    }

    /// Sets the wall loop voices again when the show's loops, where they are, a custom sound
    /// decoded or the room's audio environment changed since they were last set. The frame
    /// calls it (from `tick_ambient`).
    pub(crate) fn keep_wall_loops_in_step(&mut self) {
        if !self.wall_loops_in_step() {
            self.sync_soundboard_audio();
        }
    }

    /// How many wall notes' timers [`Editor::tick_piece_and_widget_audio`] rings at `utc`, asked
    /// just before it: due, and not rung yet.
    pub(in crate::state) fn timers_about_to_ring(&self, utc: f64) -> usize {
        let now = utc.max(0.0) as u64;
        let pins = self.project.memory_pins.pins.iter();
        pins.filter(|pin| !pin.dismissed)
            .filter_map(|pin| Some((&pin.id, pin.timer_due_unix.filter(|due| *due <= now)?)))
            .filter(|(id, due)| {
                with_audio_rt(self.session_id, |rt| rt.fired_pins.get(*id) != Some(due))
            })
            .count()
    }

    /// Decodes this show's custom loop sounds with `decoder` (a held or stand-in one in tests).
    #[cfg(test)]
    pub(crate) fn use_loop_decoder(&self, decoder: ClipDecoder) {
        with_audio_rt_mut(self.session_id, |rt| {
            rt.loop_decodes.decoder = Some(decoder);
        });
    }

    /// How many of this show's custom loop sound decodes have been handed back.
    #[cfg(test)]
    pub(crate) fn loop_decodes_landed(&self) -> u64 {
        with_audio_rt(self.session_id, |rt| {
            rt.loop_decodes.landed.load(Ordering::Acquire)
        })
    }
}
