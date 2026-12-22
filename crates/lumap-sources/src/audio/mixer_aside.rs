//! The slow work of starting a sound, kept off the thread that asks for it.
//!
//! The frame loop starts the room's ambient sounds and a show's songs. Decoding a sound whole
//! with ffmpeg, or asking ffprobe how many channels a song has (which a surround rig does at
//! every song start and every move), takes from a moment to for ever on a file that hangs
//! ffmpeg, and it used to happen right there, holding up the picture. Now:
//!
//! - a clip (`MixedAudioOut::start` of a sound that is not a song) is decoded on a thread of
//!   its own: its voice exists at once, silent, and sounds as soon as the clip is decoded. A
//!   sound that cannot be decoded ends, as one that played out would, and says why in the log
//!   and, once for each file, to whoever asks [`MixedAudioOut::take_decode_trouble`] (the
//!   ambient sounds put it on the status line, as they did when decoding held up the frame);
//! - a surround song's channel count is asked on its decoding thread (see
//!   [`FfmpegFeed::open_choosing`]), once for each file, and remembered.

use super::super::feed::{ChannelChooser, FfmpegFeed, PcmFeed, SongOpener};
use super::{MixedAudioOut, MixerEngine, PcmClip, Play, Voice, CHANNELS};
use crate::video::Tools;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Asks how many channels a song's first audio stream has (`None` when it cannot tell).
pub type ChannelProber = Arc<dyn Fn(&Path) -> Option<usize> + Send + Sync>;

/// Why sounds decoded aside could not be decoded: said once for each file, so a sound tried
/// again (an ambient piece is, a few times) does not say it again.
#[derive(Default)]
pub(super) struct DecodeTroubles {
    /// The files already said.
    told: HashSet<PathBuf>,
    /// The latest not yet taken.
    pending: Option<String>,
}

impl DecodeTroubles {
    /// Keeps `why` for `file` to be said, unless that file was said before.
    fn tell(&mut self, file: &Path, why: String) {
        if self.told.insert(file.to_path_buf()) {
            self.pending = Some(why);
        }
    }
}

impl MixerEngine {
    /// Adds a front-stereo clip that is still being decoded: it waits, silent, until
    /// [`Self::fill_clip`].
    fn add_waiting_clip(&mut self, looping: bool, target_gain: f32, fade_in_secs: f64) -> u64 {
        self.push_clip(
            PcmClip::from_stereo(Vec::new()),
            looping,
            target_gain,
            fade_in_secs,
            None,
        )
    }

    /// Gives waiting clip `id` its decoded sound, or ends it when it could not be decoded.
    /// False when nobody waits for it any more.
    fn fill_clip(&mut self, id: u64, clip: Result<PcmClip, String>) -> bool {
        let Some(ch) = self.channels.iter_mut().find(|c| c.id == id && !c.finished) else {
            return false;
        };
        match clip {
            Ok(clip) if clip.frames() > 0 => ch.clip = clip,
            _ => ch.finished = true,
        }
        true
    }

    /// Keeps `why` the sound stopped reaching the speakers for whoever asks next
    /// ([`MixedAudioOut::take_decode_trouble`]); the mixer's thread says it once a loss.
    pub(crate) fn tell_sound_lost(&mut self, why: &str) {
        self.decode_troubles.pending = Some(why.to_string());
    }
}

impl MixedAudioOut {
    /// [`MixedAudioOut::available`] without waiting, for a caller on the frame: true only once
    /// the `ffplay` check asked aside at start-up has said yes (a headless mixer always is).
    /// Until then it is false, and a sound asked for in that moment is not played.
    #[must_use]
    pub fn available_now(&self) -> bool {
        self.ffplay
            .as_deref()
            .is_none_or(|program| super::super::player_check::answered(program) == Some(true))
    }

    /// Starts the clip at `path` and decodes it on a thread of its own. Never waits for the
    /// decoder.
    pub(super) fn start_clip_aside(
        &self,
        path: &Path,
        play: &Play,
    ) -> Result<Box<dyn Voice>, String> {
        crate::local_path::check_file(path)?;
        let id = self
            .engine()
            .add_waiting_clip(play.looping, play.volume as f32, play.fade_in);
        let (engine, decoder) = (Arc::clone(&self.engine), Arc::clone(&self.decoder));
        let file = path.to_path_buf();
        let spawned = std::thread::Builder::new()
            .name("lumap-clip-decode".into())
            .spawn(move || {
                let clip = decoder(&file);
                let why = clip.as_ref().err().cloned();
                if let Some(why) = &why {
                    log::warn!("the sound {} could not be decoded: {why}", file.display());
                }
                let mut engine = engine.lock().unwrap_or_else(PoisonError::into_inner);
                // Said in the same words `start` gave when it decoded the sound itself.
                if engine.fill_clip(id, clip) {
                    if let Some(why) = why {
                        engine.decode_troubles.tell(&file, why);
                    }
                }
            });
        if let Err(e) = spawned {
            let _ = self.engine().fill_clip(id, Err(String::new()));
            return Err(format!("The sound could not be made ready: {e}"));
        }
        Ok(self.voice_handle(id, None))
    }

    /// Decodes clips on a thread of their own, as the system mixer does.
    #[must_use]
    pub fn decoding_aside(mut self) -> Self {
        self.decode_aside = true;
        self
    }

    /// Why a sound started earlier could not be decoded, once for each file and once taken:
    /// found out on its decoding thread, after `start` had returned. Also that the sound
    /// stopped reaching the speakers ([`super::super::sink::SOUND_LOST`]) or never could
    /// ([`super::super::sink::NO_SPEAKERS`]), once a loss.
    pub fn take_decode_trouble(&self) -> Option<String> {
        self.engine().decode_troubles.pending.take()
    }
}

/// Opens a show's songs for the mixer through ffmpeg: stereo on a stereo rig, and on a surround
/// rig with every channel of a song that has more than two. `probe` is asked on the song's
/// decoding thread, never by the opener, and once for each file.
pub(super) fn songs_opener(
    tools: Tools,
    engine: Arc<Mutex<MixerEngine>>,
    probe: ChannelProber,
) -> SongOpener {
    let known: Arc<Mutex<HashMap<PathBuf, Option<usize>>>> = Arc::default();
    Arc::new(move |path: &Path, from: f64| {
        let target = engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .output_channels();
        let feed: Box<dyn PcmFeed> = if target > 2 {
            let choose = chooser(path, target, Arc::clone(&known), Arc::clone(&probe));
            Box::new(FfmpegFeed::open_choosing(&tools, path, from, choose))
        } else {
            Box::new(FfmpegFeed::open_channels(&tools, path, from, CHANNELS))
        };
        Ok(feed)
    })
}

/// Chooses `target` channels for a song that has more than two, else stereo, asking `probe`
/// only for a file not asked before.
fn chooser(
    path: &Path,
    target: usize,
    known: Arc<Mutex<HashMap<PathBuf, Option<usize>>>>,
    probe: ChannelProber,
) -> ChannelChooser {
    let file = path.to_path_buf();
    Box::new(move || {
        let remembered = known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&file)
            .copied();
        let channels = remembered.unwrap_or_else(|| {
            let asked = probe(&file);
            known
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(file, asked);
            asked
        });
        if channels.is_some_and(|c| c > 2) {
            target
        } else {
            CHANNELS
        }
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::feed::Fed;
    use super::super::super::player::AudioOut;
    use super::super::ClipDecoder;
    use super::*;
    use lumap_core::room_sound::{SpeakerSetup, SpeakerTopology};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, Instant};

    /// Asks `look` until it is true (the other thread answers in its own time).
    fn until(what: &str, mut look: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !look() {
            assert!(Instant::now() < deadline, "{what} never happened");
            std::thread::yield_now();
        }
    }

    fn held(rx: Receiver<()>) -> Arc<Mutex<Receiver<()>>> {
        Arc::new(Mutex::new(rx))
    }

    #[test]
    fn a_sound_starts_without_waiting_for_its_decoder_and_sounds_once_decoded() {
        let (release, wait) = channel::<()>();
        let wait = held(wait);
        // A decoder that cannot finish until the test lets it.
        let decoder: ClipDecoder = Arc::new(move |_| {
            wait.lock().unwrap().recv().map_err(|e| e.to_string())?;
            Ok(PcmClip::from_stereo(vec![0.5; 4800 * 2]))
        });
        let out = MixedAudioOut::headless(decoder).decoding_aside();
        let play = Play {
            from: 0.0,
            end: f64::INFINITY,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: true,
            volume: 1.0,
        };
        // The decoder is held, so this returns before decoding has ended.
        let mut voice = out.start(Path::new("sounds/birds.wav"), &play).unwrap();
        assert!(!voice.finished(), "a sound being decoded has not ended");
        assert!(
            out.render_block(512).iter().all(|&s| s == 0),
            "silent until decoded"
        );
        release.send(()).unwrap();
        until("the decoded sound being heard", || {
            out.render_block(512).iter().any(|&s| s != 0)
        });
        assert!(!voice.finished(), "a looping sound plays on");
    }

    #[test]
    fn a_sound_that_cannot_be_decoded_ends_and_one_let_go_while_decoding_is_dropped() {
        let (release, wait) = channel::<()>();
        let wait = held(wait);
        let decoder: ClipDecoder = Arc::new(move |_| {
            wait.lock().unwrap().recv().map_err(|e| e.to_string())?;
            Err("not a sound".to_string())
        });
        let out = MixedAudioOut::headless(decoder).decoding_aside();
        let play = Play {
            from: 0.0,
            end: f64::INFINITY,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: true,
            volume: 1.0,
        };
        let mut broken = out.start(Path::new("sounds/broken.wav"), &play).unwrap();
        let dropped = out.start(Path::new("sounds/gone.wav"), &play).unwrap();
        drop(dropped);
        let _ = out.render_block(512);
        assert_eq!(out.active_channels(), 1, "the sound let go is gone at once");
        // Both decoders may finish now (the one let go has nobody to give its sound to).
        release.send(()).unwrap();
        release.send(()).unwrap();
        until("the broken sound ending", || broken.finished());
        // A path that is not a file on this computer is refused before anything starts.
        assert!(out
            .start(Path::new("http://example.com/a.wav"), &play)
            .is_err());
    }

    #[test]
    fn a_surround_song_opens_without_waiting_for_ffprobe_and_is_asked_once() {
        let (release, wait) = channel::<()>();
        let wait = held(wait);
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        // A prober that cannot answer until the test lets it, and answers only once.
        let probe: ChannelProber = Arc::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
            wait.lock().unwrap().recv().ok().map(|()| 6)
        });
        let mut engine = MixerEngine::default();
        engine.set_speaker_setup(Some(SpeakerSetup::from_topology(
            SpeakerTopology::Surround51,
        )));
        let engine = Arc::new(Mutex::new(engine));
        let tools = Tools {
            ffmpeg: PathBuf::from("/nowhere/lumap-no-ffmpeg"),
            ffprobe: PathBuf::from("/nowhere/lumap-no-ffprobe"),
        };
        let open = songs_opener(tools, engine, probe);
        // The prober is held, so this returns before it has answered.
        let mut feed = open(Path::new("songs/surround.flac"), 0.0).unwrap();
        let mut out = vec![0.0_f32; 64 * 6];
        assert_eq!(feed.channels(), 2, "stereo until the channels are known");
        assert_eq!(
            feed.read_channels(&mut out[..64 * 2]),
            Fed {
                frames: 0,
                ended: false
            },
            "nothing to hand over yet, and not over"
        );
        release.send(()).unwrap();
        until("the song's six channels being known", || {
            let width = feed.channels();
            let _ = feed.read_channels(&mut out[..64 * width]);
            feed.channels() == 6
        });
        // The same file again (a move in the song): remembered, ffprobe is not asked.
        let mut again = open(Path::new("songs/surround.flac"), 30.0).unwrap();
        until("the remembered channels being used", || {
            let width = again.channels();
            let _ = again.read_channels(&mut out[..64 * width]);
            again.channels() == 6
        });
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_mixer_asked_on_the_frame_never_waits_for_the_ffplay_check() {
        let program = PathBuf::from(format!("/test/lumap-slow-ffplay-{}", std::process::id()));
        let (release, wait) = channel::<()>();
        // A check that cannot finish until the test lets it, as a slow `ffplay -version` is.
        super::super::super::player_check::ask_early_with(&program, move |_| wait.recv().is_ok());
        let decoder: ClipDecoder = Arc::new(|_| Err("no sound here".to_string()));
        let mut out = MixedAudioOut::headless(Arc::clone(&decoder));
        out.ffplay = Some(program);
        // Asked while the check runs: "not yet", at once (a wait would hang this test).
        assert!(!out.available_now());
        release.send(()).unwrap();
        until("the check's yes being heard", || out.available_now());
        assert!(out.available());
        // A headless mixer plays at once.
        assert!(MixedAudioOut::headless(decoder).available_now());
    }
}
