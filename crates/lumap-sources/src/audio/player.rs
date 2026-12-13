//! Playing a song: one `ffplay` process per song, told where to start, where to stop and how to
//! fade, and read for where it is. ffplay prints its position several times a second; the show
//! keeps its cues in step with what is heard by reading it, not by trusting how long the
//! player took to start.
//!
//! [`AudioOut`] is the seam: the app plays through it, and tests play through [`FakeOut`].

use crate::video::Tools;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How one song is to be played, in seconds of the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Play {
    /// Where playing starts.
    pub from: f64,
    /// Where it stops.
    pub end: f64,
    /// A fade in over this long from the file's beginning (`0` for none).
    pub fade_in: f64,
    /// A fade out over this long, ending at `end` (`0` for none).
    pub fade_out: f64,
    /// Over and over from the start, for ever (`end` and the fade out are then ignored): an
    /// ambient sound that has been made to loop.
    pub looping: bool,
    /// Loudness, 0 to 1 (1 plays the file as it is).
    pub volume: f64,
}

/// A song that is playing.
pub trait Voice: Send {
    /// Where in the file the sound is now, in seconds; `None` until the player has said.
    fn position(&self) -> Option<f64>;
    /// True once it has played out or stopped.
    fn finished(&mut self) -> bool;
    /// Updates loudness live without restarting the voice. Returns `false` if unsupported.
    fn set_volume(&mut self, _volume: f64) -> bool {
        false
    }
    /// Smoothly ramps loudness to `volume` over `fade_secs` when supported.
    fn set_volume_over(&mut self, volume: f64, _fade_secs: f64) -> bool {
        self.set_volume(volume)
    }
}

/// Something that plays songs.
pub trait AudioOut: Send + Sync {
    /// Starts playing a file. Dropping the voice stops it.
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String>;
    /// True when songs can be played at all (the player is there). Asked before a show, so the
    /// check before going live can say so while there is still time to put it right.
    fn available(&self) -> bool;
    /// How loud what it plays is right now: the peak on the left and on the right, 0 to 1.
    /// `None` when it cannot tell, as with a player that runs outside lumap and reports no
    /// levels.
    fn levels(&self) -> Option<[f32; 2]> {
        None
    }
}

/// The arguments ffplay gets for a [`Play`], without the file.
#[must_use]
pub fn arguments(play: &Play) -> Vec<String> {
    let mut out: Vec<String> = ["-hide_banner", "-loglevel", "error", "-stats"]
        .iter()
        .chain(&["-nodisp", "-autoexit", "-vn", "-sn"])
        .map(ToString::to_string)
        .collect();
    let from = play.from.max(0.0);
    if play.looping {
        out.extend(["-loop".into(), "0".into()]);
    } else {
        if from > 0.01 {
            out.extend(["-ss".into(), format!("{from:.3}")]);
        }
        out.extend(["-t".into(), format!("{:.3}", (play.end - from).max(0.05))]);
    }
    let mut filters = Vec::new();
    if play.fade_in > 0.0 && from < play.fade_in {
        filters.push(format!("afade=t=in:st=0:d={:.3}", play.fade_in));
    }
    if (play.volume - 1.0).abs() > 1e-3 && play.volume.is_finite() {
        filters.push(format!("volume={:.4}", play.volume.clamp(0.0, 1.0)));
    }
    if play.fade_out > 0.0 && !play.looping {
        filters.push(format!(
            "afade=t=out:st={:.3}:d={:.3}",
            (play.end - play.fade_out).max(0.0),
            play.fade_out
        ));
    }
    if !filters.is_empty() {
        out.extend(["-af".into(), filters.join(",")]);
    }
    out
}

/// The position in one of ffplay's status lines (`  31.34 M-A:  0.000 fd= ...`): its first
/// number. `None` for `nan` (not started yet) and for anything that is not a status line.
#[must_use]
pub fn position_in(line: &str) -> Option<f64> {
    let first = line.split_whitespace().next()?;
    if !line.contains("aq=") {
        return None;
    }
    first.parse::<f64>().ok().filter(|p| p.is_finite())
}

/// The real player: `ffplay`, found each time a song starts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ffplay;

impl AudioOut for Ffplay {
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
        let program = super::ffplay(&Tools::from_env());
        let mut child = crate::live_input::background(&program)
            .args(arguments(play))
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!(
                    "The music cannot play: {} would not start ({e}). ffplay comes with ffmpeg; \
                     put it beside the ffmpeg lumap uses.",
                    program.display()
                )
            })?;
        let heard = Arc::new(Mutex::new(None));
        if let Some(stderr) = child.stderr.take() {
            let heard = Arc::clone(&heard);
            let _ = std::thread::Builder::new()
                .name("lumap-ffplay".into())
                .spawn(move || follow(stderr, &heard));
        }
        Ok(Box::new(FfplayVoice { child, heard }))
    }

    fn available(&self) -> bool {
        crate::live_input::background(super::ffplay(&Tools::from_env()))
            .arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
}

/// Reads ffplay's status lines (separated by carriage returns) and keeps the newest position
/// with the moment it was read.
fn follow(mut stderr: impl Read, heard: &Mutex<Option<(Instant, f64)>>) {
    let mut line = Vec::new();
    let mut buffer = [0u8; 256];
    while let Ok(n) = stderr.read(&mut buffer) {
        if n == 0 {
            break;
        }
        for &byte in &buffer[..n] {
            if byte == b'\r' || byte == b'\n' {
                if let Some(p) = position_in(&String::from_utf8_lossy(&line)) {
                    *heard.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some((Instant::now(), p));
                }
                line.clear();
            } else if line.len() < 512 {
                line.push(byte);
            }
        }
    }
}

struct FfplayVoice {
    child: Child,
    heard: Arc<Mutex<Option<(Instant, f64)>>>,
}

impl Voice for FfplayVoice {
    fn position(&self) -> Option<f64> {
        let (at, position) = (*self.heard.lock().unwrap_or_else(PoisonError::into_inner))?;
        // Between two reports the song plays on; past half a second without one it has not.
        Some(position + at.elapsed().min(Duration::from_millis(500)).as_secs_f64())
    }

    fn finished(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for FfplayVoice {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What a [`FakeOut`] was asked to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Started {
    /// The file.
    pub path: PathBuf,
    /// How.
    pub play: Play,
    /// The fake clock's time when it was asked.
    pub at: f64,
}

#[derive(Debug, Default)]
struct FakeState {
    now: f64,
    started: Vec<Started>,
    stopped: usize,
    volumes: Vec<f64>,
    levels: Option<[f32; 2]>,
}

/// A player for tests: it plays nothing, keeps a list of what it was asked to play, and its
/// voices report a position from a clock the test moves. Sound "starts" `latency` seconds
/// after a voice is asked for, as a real player's does.
#[derive(Debug, Clone, Default)]
pub struct FakeOut {
    state: Arc<Mutex<FakeState>>,
    /// Seconds between asking for a song and hearing it.
    pub latency: f64,
    /// When set, every start fails with this message.
    pub broken: Option<String>,
    /// Voices start but end at once without a sound, as a player does with a file it cannot
    /// read.
    pub mute: bool,
}

impl FakeOut {
    /// A fake whose sound starts `latency` seconds after it is asked for.
    #[must_use]
    pub fn new(latency: f64) -> Self {
        Self {
            latency,
            ..Self::default()
        }
    }

    /// A fake that cannot play: every start fails with `why`.
    #[must_use]
    pub fn broken(why: &str) -> Self {
        Self {
            broken: Some(why.to_string()),
            ..Self::default()
        }
    }

    /// A fake whose voices end at once without ever being heard.
    #[must_use]
    pub fn mute() -> Self {
        Self {
            mute: true,
            ..Self::default()
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Moves the fake clock.
    pub fn set_now(&self, now: f64) {
        self.state().now = now;
    }

    /// Everything asked for so far, in order.
    #[must_use]
    pub fn started(&self) -> Vec<Started> {
        self.state().started.clone()
    }

    /// How many voices have been dropped (stopped).
    #[must_use]
    pub fn stopped(&self) -> usize {
        self.state().stopped
    }

    /// Live volume updates sent via [`Voice::set_volume`] without restarting a voice.
    #[must_use]
    pub fn volume_changes(&self) -> Vec<f64> {
        self.state().volumes.clone()
    }

    /// Makes the fake report these levels, as a player with a meter does (`None`: no meter).
    pub fn set_levels(&self, levels: Option<[f32; 2]>) {
        self.state().levels = levels;
    }
}

struct FakeVoice {
    out: FakeOut,
    play: Play,
    heard_from: f64,
}

impl AudioOut for FakeOut {
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
        if let Some(why) = &self.broken {
            return Err(why.clone());
        }
        let mut state = self.state();
        let at = state.now;
        state.started.push(Started {
            path: path.to_path_buf(),
            play: *play,
            at,
        });
        Ok(Box::new(FakeVoice {
            out: self.clone(),
            play: *play,
            heard_from: at + self.latency,
        }))
    }

    fn available(&self) -> bool {
        self.broken.is_none()
    }

    fn levels(&self) -> Option<[f32; 2]> {
        self.state().levels
    }
}

impl Voice for FakeVoice {
    fn position(&self) -> Option<f64> {
        let now = self.out.state().now;
        (!self.out.mute && now >= self.heard_from)
            .then_some(self.play.from + (now - self.heard_from))
    }

    fn finished(&mut self) -> bool {
        self.out.mute || self.position().is_some_and(|p| p >= self.play.end)
    }

    fn set_volume(&mut self, volume: f64) -> bool {
        self.play.volume = volume;
        self.out.state().volumes.push(volume);
        true
    }
}

impl Drop for FakeVoice {
    fn drop(&mut self) {
        self.out.state().stopped += 1;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn ffplay_is_told_where_to_start_stop_and_fade() {
        let whole = arguments(&Play {
            from: 0.0,
            end: 169.0,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        });
        assert_eq!(
            whole.join(" "),
            "-hide_banner -loglevel error -stats -nodisp -autoexit -vn -sn -t 169.000"
        );
        let faded = arguments(&Play {
            from: 0.0,
            end: 100.0,
            fade_in: 4.0,
            fade_out: 6.0,
            looping: false,
            volume: 1.0,
        })
        .join(" ");
        assert!(
            faded.ends_with("-af afade=t=in:st=0:d=4.000,afade=t=out:st=94.000:d=6.000"),
            "{faded}"
        );
        let resumed = arguments(&Play {
            from: 30.5,
            end: 100.0,
            fade_in: 4.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        })
        .join(" ");
        assert!(resumed.contains("-ss 30.500 -t 69.500"), "{resumed}");
        assert!(!resumed.contains("afade"), "past the fade in, no fade");
        let odd = arguments(&Play {
            from: -3.0,
            end: -1.0,
            fade_in: 0.0,
            fade_out: 9.0,
            looping: false,
            volume: 1.0,
        })
        .join(" ");
        assert!(
            odd.contains("-t 0.050") && odd.contains("st=0.000"),
            "{odd}"
        );
    }

    #[test]
    fn positions_are_read_from_status_lines_only() {
        let line = "  31.34 M-A:  0.000 fd=   0 aq=    0KB vq=    0KB sq=    0B ";
        assert_eq!(position_in(line), Some(31.34));
        assert_eq!(
            position_in("    nan    :  0.000 fd=   0 aq=    0KB vq=    0KB sq=    0B "),
            None
        );
        assert_eq!(position_in("  2026 is not a status line"), None);
        assert_eq!(position_in(""), None);
        assert_eq!(position_in("   "), None);
    }

    #[test]
    fn the_reader_keeps_the_newest_position() {
        let heard = Mutex::new(None);
        let text = "    nan    :  0.000 fd=   0 aq=    0KB\r   1.20 M-A:  0.000 fd=   0 aq=    \
                    4KB\r   1.26 M-A: -0.000 fd=   0 aq=    4KB\rjunk\n";
        follow(text.as_bytes(), &heard);
        assert_eq!(heard.lock().unwrap().unwrap().1, 1.26);
        let none = Mutex::new(None);
        follow(&b"no status here\r\n"[..], &none);
        assert!(none.lock().unwrap().is_none());
    }

    #[test]
    fn the_fake_player_keeps_a_list_and_tells_the_time() {
        let out = FakeOut::new(0.3);
        out.set_now(10.0);
        let play = Play {
            from: 5.0,
            end: 8.0,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        };
        let mut voice = out.start(Path::new("a.flac"), &play).unwrap();
        assert_eq!(voice.position(), None, "not heard yet");
        assert!(!voice.finished());
        out.set_now(11.3);
        assert!((voice.position().unwrap() - 6.0).abs() < 1e-9);
        out.set_now(13.5);
        assert!(voice.finished());
        assert_eq!(out.started().len(), 1);
        assert_eq!(out.started()[0].at, 10.0);
        assert_eq!(out.stopped(), 0);
        drop(voice);
        assert_eq!(out.stopped(), 1);
        let broken = FakeOut::broken("no speakers");
        assert_eq!(
            broken.start(Path::new("a.flac"), &play).err().unwrap(),
            "no speakers"
        );
        assert!(out.available() && !broken.available());
        let mute = FakeOut::mute();
        let mut unheard = mute.start(Path::new("a.flac"), &play).unwrap();
        mute.set_now(99.0);
        assert!(unheard.finished());
        assert_eq!(unheard.position(), None);
    }

    #[test]
    fn a_missing_ffplay_says_what_to_do() {
        // Whatever ffplay is on this machine, a file that does not exist plays nothing: the
        // voice either fails to start or finishes at once, and never reports a position.
        let play = Play {
            from: 0.0,
            end: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        };
        match Ffplay.start(Path::new("/nowhere/lumap-no-song.flac"), &play) {
            Err(why) => {
                assert!(why.contains("ffplay"), "{why}");
                assert!(
                    !Ffplay.available(),
                    "a player that will not start is not there"
                );
            }
            Ok(mut voice) => {
                let deadline = Instant::now() + Duration::from_secs(10);
                while !voice.finished() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(voice.finished());
                assert_eq!(voice.position(), None);
            }
        }
    }
}
