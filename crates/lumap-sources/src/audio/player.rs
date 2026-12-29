//! Playing a song: one `ffplay` process per song, told where to start, where to stop and how to
//! fade, and read for where it is. ffplay prints its position several times a second; the show
//! keeps its cues in step with what is heard by reading it, not by trusting how long the
//! player took to start.
//!
//! [`AudioOut`] is the seam: the app plays through it, and tests play through [`FakeOut`].

use crate::video::Tools;
use lumap_core::room_sound::Place;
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
    /// Holds the song where it is (`true`) or lets it play on from there (`false`). Returns
    /// `false` when the player cannot hold a song that plays: stop the voice, and start
    /// another one there later.
    fn set_paused(&mut self, _paused: bool) -> bool {
        false
    }
    /// Soft-pauses or soft-resumes with a short micro-fade (`fade_secs`, typically 10-15 ms) to
    /// prevent clicks/pops during A/V buffer holds. Defaults to [`Self::set_paused`].
    fn set_soft_paused(&mut self, paused: bool, _fade_secs: f64) -> bool {
        self.set_paused(paused)
    }
    /// True when the voice is currently stalled/buffering/underrunning while not paused.
    fn is_buffering(&self) -> bool {
        false
    }
    /// Moves the song to `seconds` into its file without stopping it. Returns `false` when the
    /// player cannot: stop the voice and start another one there.
    fn seek(&mut self, _seconds: f64) -> bool {
        false
    }
    /// Updates the voice's room [`Place`] live while it plays. Returns `false` if unsupported.
    fn set_place(&mut self, _place: Place) -> bool {
        false
    }
    /// Updates the voice's distance low-pass cutoff in Hz live while it plays. Returns `false`
    /// if unsupported.
    fn set_lowpass_hz(&mut self, _hz: f64) -> bool {
        false
    }
}

/// Something that plays songs.
pub trait AudioOut: Send + Sync {
    /// Starts playing a file. Dropping the voice stops it.
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String>;
    /// True when songs can be played at all (the player is there). Asked before a show, so the
    /// check before going live can say so while there is still time to put it right.
    fn available(&self) -> bool;
    /// Like [`AudioOut::available`], without waiting on the frame thread.
    fn available_now(&self) -> bool {
        self.available()
    }
    /// Why a sound started earlier cannot be heard after all, once: what `start` could not
    /// know yet because the sound is made ready after it returns (a clip decoded on a thread
    /// of its own). `None` when there is nothing new to say.
    fn take_trouble(&self) -> Option<String> {
        None
    }
    /// How loud what it plays is right now: the peak on the left and on the right, 0 to 1.
    /// `None` when it cannot tell, as with a player that runs outside lumap and reports no
    /// levels.
    fn levels(&self) -> Option<[f32; 2]> {
        None
    }
    /// How loud each frequency band of what it plays is right now (see [`crate::bands`]):
    /// `None` when it has no samples to look at, as with a player that runs outside lumap.
    fn bands(&self) -> Option<crate::bands::Bands> {
        None
    }
    /// True when a song can be changed while it plays: its level, held and let go, moved to
    /// another place. A player that runs outside lumap, one process a song, cannot; lumap's
    /// own mixer can.
    fn live(&self) -> bool {
        false
    }
    /// The names of the sound outputs it could play on instead of the default one (the
    /// operating system's names, `Speakers (Wireless Controller)`). Empty when it cannot play
    /// anywhere but the default, or cannot tell. Listing can take a second: ask from a thread.
    fn output_devices(&self) -> Vec<String> {
        Vec::new()
    }
    /// The same player sending its sound to the output called `name` (one of
    /// [`AudioOut::output_devices`]). `None` when it cannot choose an output.
    fn on_device(&self, _name: &str) -> Option<Arc<dyn AudioOut>> {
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
        start_ffplay(path, play, None)
    }

    fn available(&self) -> bool {
        // Asked once a run for each ffplay, aside from start-up on (see `player_check`).
        super::player_check::answer(&Tools::from_env())
    }

    fn available_now(&self) -> bool {
        let tools = Tools::from_env();
        super::player_check::ask_early(&tools);
        super::player_check::answered(&super::ffplay(&tools)) == Some(true)
    }

    fn output_devices(&self) -> Vec<String> {
        crate::live_input::os::audio_outputs()
    }

    fn on_device(&self, name: &str) -> Option<Arc<dyn AudioOut>> {
        Some(Arc::new(FfplayOn::new(name)))
    }
}

/// One `ffplay` playing `path`, on the output called `device` when there is one (the SDL
/// inside ffplay reads `SDL_AUDIO_DEVICE_NAME`), else on the default output.
fn start_ffplay(path: &Path, play: &Play, device: Option<&str>) -> Result<Box<dyn Voice>, String> {
    crate::local_path::check_file(path)?;
    let program = super::ffplay(&Tools::from_env());
    let mut command = crate::live_input::background(&program);
    if let Some(device) = device {
        command.env("SDL_AUDIO_DEVICE_NAME", device);
    }
    let mut child = command
        .args(arguments(play))
        .args(crate::local_path::ONLY_FILES)
        .arg(crate::local_path::as_argument(path))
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
    Ok(Box::new(FfplayVoice {
        child: Some(child),
        heard,
    }))
}

/// The real player sending its sound to one named output instead of the default one: `ffplay`
/// with `SDL_AUDIO_DEVICE_NAME` set to the output's name (the SDL inside ffplay opens that
/// output; checked with the ffmpeg 8 builds on Windows). A name no output has makes every
/// start fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfplayOn {
    /// The output's name, as [`AudioOut::output_devices`] lists it.
    pub device: String,
}

impl FfplayOn {
    /// `ffplay` on the output called `device`.
    #[must_use]
    pub fn new(device: &str) -> Self {
        Self {
            device: device.to_string(),
        }
    }
}

impl AudioOut for FfplayOn {
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
        start_ffplay(path, play, Some(&self.device))
    }

    fn available(&self) -> bool {
        Ffplay.available()
    }

    fn available_now(&self) -> bool {
        Ffplay.available_now()
    }

    fn output_devices(&self) -> Vec<String> {
        Ffplay.output_devices()
    }

    fn on_device(&self, name: &str) -> Option<Arc<dyn AudioOut>> {
        Ffplay.on_device(name)
    }
}

/// The controller's own speaker among `devices`: a `DualShock` 4 or `DualSense` plugged in by
/// USB shows up as an output named after it (`Speakers (Wireless Controller)`, `Speakers
/// (DualSense Wireless Controller)`); over Bluetooth Windows gives it none. Its speakers are
/// preferred over its headphone jack.
#[must_use]
pub fn controller_speaker(devices: &[String]) -> Option<&str> {
    let pad = |name: &&String| {
        let lower = name.to_ascii_lowercase();
        lower.contains("wireless controller") || lower.contains("dualsense")
    };
    let speakers = |name: &&String| name.to_ascii_lowercase().starts_with("speaker");
    devices
        .iter()
        .filter(pad)
        .find(speakers)
        .or_else(|| devices.iter().find(pad))
        .map(String::as_str)
}

/// Reads ffplay's status lines (separated by carriage returns) and keeps the newest position
/// with the moment it was read.
pub(super) fn follow(mut stderr: impl Read, heard: &Mutex<Option<(Instant, f64)>>) {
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
    child: Option<Child>,
    heard: Arc<Mutex<Option<(Instant, f64)>>>,
}

impl Voice for FfplayVoice {
    fn position(&self) -> Option<f64> {
        let (at, position) = (*self.heard.lock().unwrap_or_else(PoisonError::into_inner))?;
        // Between two reports the song plays on; past half a second without one it has not.
        Some(position + at.elapsed().min(Duration::from_millis(500)).as_secs_f64())
    }

    fn finished(&mut self) -> bool {
        self.child
            .as_mut()
            .is_none_or(|child| !matches!(child.try_wait(), Ok(None)))
    }
}

impl Drop for FfplayVoice {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let _ = child.kill();
        let _ = std::thread::Builder::new()
            .name("lumap-ffplay-reaper".into())
            .spawn(move || {
                let _ = child.wait();
            });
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
    /// The output it was to play on (`None`: the default one).
    pub device: Option<String>,
}

#[derive(Debug, Default)]
struct FakeState {
    now: f64,
    started: Vec<Started>,
    stopped: usize,
    volumes: Vec<f64>,
    ramps: Vec<(f64, f64)>,
    pauses: Vec<bool>,
    soft_pauses: Vec<(bool, f64)>,
    stalled: bool,
    seeks: Vec<f64>,
    places: Vec<Place>,
    lowpasses: Vec<f64>,
    levels: Option<[f32; 2]>,
    trouble: Option<String>,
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
    /// Its voices cannot be changed while they play (level, hold, place), as with a player
    /// that runs outside lumap.
    pub fixed: bool,
    /// The outputs it says it can play on ([`AudioOut::output_devices`]).
    pub devices: Vec<String>,
    /// The output this one plays on, for a fake [`AudioOut::on_device`] made.
    pub device: Option<String>,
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

    /// A fake whose voices cannot be changed while they play, like one `ffplay` a song.
    #[must_use]
    pub fn fixed(latency: f64) -> Self {
        Self {
            latency,
            fixed: true,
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

    /// Level changes asked for with a ramp ([`Voice::set_volume_over`]): the level and the
    /// seconds it takes. Their levels are among [`FakeOut::volume_changes`] too.
    #[must_use]
    pub fn ramps(&self) -> Vec<(f64, f64)> {
        self.state().ramps.clone()
    }

    /// Every hold (`true`) and let-go (`false`) its voices were asked for, in order.
    #[must_use]
    pub fn pauses(&self) -> Vec<bool> {
        self.state().pauses.clone()
    }

    /// Every soft-pause `(paused, fade_secs)` request sent via [`Voice::set_soft_paused`].
    #[must_use]
    pub fn soft_pauses(&self) -> Vec<(bool, f64)> {
        self.state().soft_pauses.clone()
    }

    /// Simulates audio buffering/underrun (`true`) or healthy playback (`false`).
    pub fn set_stalled(&self, stalled: bool) {
        self.state().stalled = stalled;
    }

    /// True while simulated audio buffering/underrun is active.
    #[must_use]
    pub fn is_stalled(&self) -> bool {
        self.state().stalled
    }

    /// Every place a voice was moved to with [`Voice::seek`], in order.
    #[must_use]
    pub fn seeks(&self) -> Vec<f64> {
        self.state().seeks.clone()
    }

    /// Every spatial [`Place`] update sent via [`Voice::set_place`], in order.
    #[must_use]
    pub fn places(&self) -> Vec<Place> {
        self.state().places.clone()
    }

    /// Every distance low-pass cutoff update sent via [`Voice::set_lowpass_hz`], in order.
    #[must_use]
    pub fn lowpasses(&self) -> Vec<f64> {
        self.state().lowpasses.clone()
    }

    /// A fake that lists these outputs and can play on each of them.
    #[must_use]
    pub fn with_devices(devices: &[&str]) -> Self {
        Self {
            devices: devices.iter().map(ToString::to_string).collect(),
            ..Self::default()
        }
    }

    /// Makes the fake report these levels, as a player with a meter does (`None`: no meter).
    pub fn set_levels(&self, levels: Option<[f32; 2]>) {
        self.state().levels = levels;
    }

    /// Makes the fake say `why` once ([`AudioOut::take_trouble`]), as the mixer does when its
    /// sound stopped reaching the speakers.
    pub fn tell_trouble(&self, why: &str) {
        self.state().trouble = Some(why.to_string());
    }
}

struct FakeVoice {
    out: FakeOut,
    play: Play,
    heard_from: f64,
    /// Where it is held, while it is.
    held: Option<f64>,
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
            device: self.device.clone(),
        });
        Ok(Box::new(FakeVoice {
            out: self.clone(),
            play: *play,
            heard_from: at + self.latency,
            held: None,
        }))
    }

    fn available(&self) -> bool {
        self.broken.is_none()
    }

    fn take_trouble(&self) -> Option<String> {
        self.state().trouble.take()
    }

    fn levels(&self) -> Option<[f32; 2]> {
        self.state().levels
    }

    fn live(&self) -> bool {
        !self.fixed
    }

    fn output_devices(&self) -> Vec<String> {
        self.devices.clone()
    }

    fn on_device(&self, name: &str) -> Option<Arc<dyn AudioOut>> {
        self.devices.iter().any(|d| d == name).then(|| {
            let on: Arc<dyn AudioOut> = Arc::new(Self {
                device: Some(name.to_string()),
                ..self.clone()
            });
            on
        })
    }
}

impl Voice for FakeVoice {
    fn position(&self) -> Option<f64> {
        if self.out.mute {
            return None;
        }
        if let Some(held) = self.held {
            return Some(held);
        }
        if self.out.state().stalled {
            return None;
        }
        let now = self.out.state().now;
        (now >= self.heard_from).then_some(self.play.from + (now - self.heard_from))
    }

    fn finished(&mut self) -> bool {
        self.out.mute || self.position().is_some_and(|p| p >= self.play.end)
    }

    fn set_volume(&mut self, volume: f64) -> bool {
        if self.out.fixed {
            return false;
        }
        self.play.volume = volume;
        self.out.state().volumes.push(volume);
        true
    }

    fn set_volume_over(&mut self, volume: f64, fade_secs: f64) -> bool {
        if self.out.fixed {
            return false;
        }
        self.play.volume = volume;
        let mut state = self.out.state();
        state.volumes.push(volume);
        state.ramps.push((volume, fade_secs));
        true
    }

    fn set_paused(&mut self, paused: bool) -> bool {
        if self.out.fixed {
            return false;
        }
        let now = self.out.state().now;
        if paused {
            if self.held.is_none() {
                self.held = Some(self.position().unwrap_or(self.play.from));
            }
        } else if let Some(at) = self.held.take() {
            // It plays on from where it was held, heard at once.
            self.play.from = at;
            self.heard_from = now;
        }
        self.out.state().pauses.push(paused);
        true
    }

    fn set_soft_paused(&mut self, paused: bool, fade_secs: f64) -> bool {
        if self.out.fixed {
            return false;
        }
        self.out.state().soft_pauses.push((paused, fade_secs));
        self.set_paused(paused)
    }

    fn is_buffering(&self) -> bool {
        !self.out.mute && self.held.is_none() && self.out.state().stalled
    }

    fn seek(&mut self, seconds: f64) -> bool {
        if self.out.fixed {
            return false;
        }
        let now = self.out.state().now;
        self.play.from = seconds;
        // The new place is heard as late as a new song is.
        self.heard_from = now + self.out.latency;
        if self.held.is_some() {
            self.held = Some(seconds);
        }
        self.out.state().seeks.push(seconds);
        true
    }

    fn set_place(&mut self, place: Place) -> bool {
        if self.out.fixed {
            return false;
        }
        self.out.state().places.push(place);
        true
    }

    fn set_lowpass_hz(&mut self, hz: f64) -> bool {
        if self.out.fixed {
            return false;
        }
        self.out.state().lowpasses.push(hz);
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
    fn the_fake_player_holds_moves_and_ramps_its_voices_unless_it_is_fixed() {
        let out = FakeOut::new(0.5);
        assert!(out.live());
        out.set_now(0.0);
        let play = Play {
            from: 0.0,
            end: 60.0,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        };
        let mut voice = out.start(Path::new("a.flac"), &play).unwrap();
        out.set_now(2.5);
        assert_eq!(voice.position(), Some(2.0));
        // Held: it stays where it is, however long; let go, it plays on from there.
        assert!(voice.set_paused(true));
        out.set_now(10.0);
        assert_eq!(voice.position(), Some(2.0));
        assert!(voice.set_paused(false));
        out.set_now(11.0);
        assert_eq!(voice.position(), Some(3.0));
        // Moved: the new place is heard after the player's latency, as a new song is.
        assert!(voice.seek(30.0));
        assert_eq!(voice.position(), None);
        out.set_now(11.5);
        assert_eq!(voice.position(), Some(30.0));
        // Moved while held: it waits at the new place.
        assert!(voice.set_paused(true));
        assert!(voice.seek(40.0));
        out.set_now(20.0);
        assert_eq!(voice.position(), Some(40.0));
        assert!(voice.set_volume_over(0.0, 0.4));
        assert_eq!(out.pauses(), [true, false, true]);
        assert_eq!(out.seeks(), [30.0, 40.0]);
        assert_eq!(out.ramps(), [(0.0, 0.4)]);
        // A fixed player can do none of it.
        let fixed = FakeOut::fixed(0.0);
        assert!(!fixed.live());
        let mut voice = fixed.start(Path::new("a.flac"), &play).unwrap();
        assert!(!voice.set_volume(0.5) && !voice.set_volume_over(0.5, 1.0));
        assert!(!voice.set_paused(true) && !voice.seek(3.0));
        assert!(!voice.set_place(Place::center()) && !voice.set_lowpass_hz(1500.0));
        assert!(fixed.volume_changes().is_empty() && fixed.pauses().is_empty());
        assert!(fixed.places().is_empty() && fixed.lowpasses().is_empty());
        // The real one-process-a-song player is not live either.
        assert!(!Ffplay.live());

        // A live fake records spatial place and low-pass updates.
        let mut live_v = out.start(Path::new("b.wav"), &play).unwrap();
        assert!(live_v.set_place(Place::at(-24.0, 0.4)));
        assert!(live_v.set_lowpass_hz(3200.0));
        assert_eq!(out.places(), [Place::at(-24.0, 0.4)]);
        assert_eq!(out.lowpasses(), [3200.0]);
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

    #[test]
    fn the_controllers_speaker_is_found_among_the_outputs() {
        let names = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        let usb_pad = names(&[
            "Speakers (Realtek(R) Audio)",
            "Headphones (Wireless Controller)",
            "Speakers (Wireless Controller)",
        ]);
        assert_eq!(
            controller_speaker(&usb_pad),
            Some("Speakers (Wireless Controller)")
        );
        let dualsense = names(&["Headset Earphone (DualSense Wireless Controller)"]);
        assert_eq!(
            controller_speaker(&dualsense),
            Some("Headset Earphone (DualSense Wireless Controller)")
        );
        // Over Bluetooth (or with no pad) there is none.
        assert_eq!(
            controller_speaker(&names(&["Speakers (Realtek(R) Audio)"])),
            None
        );
        assert_eq!(controller_speaker(&[]), None);
    }

    #[test]
    fn a_fake_lists_its_outputs_and_plays_on_the_one_asked_for() {
        let fake = FakeOut::with_devices(&["Speakers (Room)", "Speakers (Wireless Controller)"]);
        assert_eq!(
            fake.output_devices(),
            ["Speakers (Room)", "Speakers (Wireless Controller)"]
        );
        assert!(fake.on_device("Speakers (Nowhere)").is_none());
        let pad = fake.on_device("Speakers (Wireless Controller)").unwrap();
        let play = Play {
            from: 0.0,
            end: 0.2,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            volume: 1.0,
        };
        let _voice = pad.start(Path::new("beep.wav"), &play).unwrap();
        let _room = fake.start(Path::new("boop.wav"), &play).unwrap();
        // The device player shares the fake's list of what was played.
        let started = fake.started();
        assert_eq!(started.len(), 2);
        assert_eq!(
            started[0].device.as_deref(),
            Some("Speakers (Wireless Controller)")
        );
        assert_eq!(started[1].device, None);
        // A player that cannot choose an output lists none and makes no device player.
        assert!(FakeOut::new(0.0).output_devices().is_empty());
        let ffplay_on = FfplayOn::new("Speakers (Wireless Controller)");
        assert_eq!(ffplay_on.device, "Speakers (Wireless Controller)");
        assert!(Ffplay.on_device("Speakers (Wireless Controller)").is_some());
    }

    #[test]
    fn dropping_ffplay_voice_never_waits_for_the_child() {
        use crate::live_input::{
            background,
            os::{host_platform, HostPlatform},
        };
        let (prog, args): (&str, &[&str]) = if host_platform() == HostPlatform::Windows {
            ("cmd", &["/C", "ping -n 30 127.0.0.1 >nul"])
        } else {
            ("sh", &["-c", "sleep 30"])
        };
        let child = background(prog)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut voice = FfplayVoice {
            child: Some(child),
            heard: Arc::new(Mutex::new(None)),
        };
        assert!(!voice.finished());
        let start = Instant::now();
        drop(voice);
        assert!(start.elapsed() < Duration::from_millis(200));
    }
}
