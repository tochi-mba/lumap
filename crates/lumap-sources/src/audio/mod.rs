//! Songs: what a show's soundtrack is made of. `ffprobe` says how long a song is and what it is
//! called, `ffmpeg` decodes it for [`listen`] to find its tempo, bars and loud passages, and
//! [`player`] plays it through `ffplay`. Like video, nothing links against ffmpeg: the three
//! programs run as child processes, found the way [`Tools`] finds them.

pub mod bake;
pub mod delay;
pub mod feed;
pub mod listen;
pub mod live_ear;
pub mod mixer;
pub mod odd_speakers;
mod parts;
pub mod player;
pub mod player_check;
pub mod sink;
#[cfg(test)]
mod song_tests;
pub mod spatial_sfx;

use crate::video::{sibling, Tools};
use crate::SourceError;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The sample rate songs are decoded at for listening: plenty for beats and loudness, and a
/// ten-minute soundtrack stays a few megabytes.
pub const LISTEN_RATE: u32 = 11_025;
/// The most of one song that is listened to: two hours. Listening holds the decoded song and
/// what is heard in it, about 250 MB an hour, so a song of a whole day takes no more than this
/// much of it; past it no beats are found and the song just plays.
pub const MAX_LISTEN_SECONDS: f64 = 2.0 * 3600.0;

/// File extensions offered when songs are picked.
pub const EXTENSIONS: [&str; 9] = [
    "mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "wma", "aiff",
];

/// True for a file whose name says it is a song: its extension is one of [`EXTENSIONS`], in
/// any case. Files dropped on lumap are sorted with this: songs join the music, the rest
/// become content.
#[must_use]
pub fn is_song(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// What `ffprobe` says about a song.
#[derive(Debug, Clone, PartialEq)]
pub struct SongInfo {
    /// Length in seconds.
    pub seconds: f64,
    /// The title tag, when the file has one.
    pub title: String,
    /// The artist tag, when the file has one.
    pub artist: String,
}

impl SongInfo {
    /// Parses `ffprobe -show_entries format=duration:format_tags=title,artist -of default=nw=1`:
    /// lines of `duration=168.97`, `TAG:title=...` and `TAG:artist=...` (tag names in any case).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut info = Self {
            seconds: 0.0,
            title: String::new(),
            artist: String::new(),
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim().to_ascii_lowercase().as_str() {
                "duration" => info.seconds = value.trim().parse().unwrap_or(0.0),
                "tag:title" => info.title = value.trim().to_string(),
                "tag:artist" => info.artist = value.trim().to_string(),
                _ => {}
            }
        }
        if info.seconds.is_finite() && info.seconds > 0.0 {
            Ok(info)
        } else {
            Err("it has no length: is it an audio file?".into())
        }
    }

    /// What a song list calls it: `Title · Artist`, the title alone, or nothing when the file
    /// has no title tag (the list then shows the file's name).
    #[must_use]
    pub fn label(&self) -> String {
        match (self.title.is_empty(), self.artist.is_empty()) {
            (true, _) => String::new(),
            (false, true) => self.title.clone(),
            (false, false) => format!("{} · {}", self.title, self.artist),
        }
    }
}

/// `ffplay`: `LUMAP_FFPLAY` when set, else the one beside the ffmpeg lumap uses.
#[must_use]
pub fn ffplay(tools: &Tools) -> PathBuf {
    std::env::var_os("LUMAP_FFPLAY").map_or_else(|| sibling(&tools.ffmpeg, "ffplay"), PathBuf::from)
}

fn failed(path: &Path, why: impl Into<String>) -> SourceError {
    SourceError::Audio(path.to_path_buf(), why.into())
}

/// Runs `command` (one of `program`'s, on `path`) and collects what it writes, stopping it
/// after `timeout`: a file that hangs ffmpeg never holds up whoever waits for the answer.
///
/// # Errors
/// Why it did not run or did not end in time, in words.
pub(crate) fn run_limited(
    command: &mut std::process::Command,
    timeout: std::time::Duration,
    path: &Path,
    program: &Path,
) -> Result<std::process::Output, String> {
    crate::video::probe::run_with_timeout(command, timeout, path, program).map_err(|e| match e {
        SourceError::Video(_, why) => why,
        other => other.to_string(),
    })
}

/// Asks ffprobe how long a song is and what it is called.
pub fn probe(tools: &Tools, path: &Path) -> Result<SongInfo, SourceError> {
    crate::local_path::check_file(path).map_err(|why| failed(path, why))?;
    let mut command = crate::live_input::background(&tools.ffprobe);
    command
        .args(crate::local_path::ONLY_FILES)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:format_tags=title,artist",
            "-of",
            "default=nw=1",
        ])
        .arg(crate::local_path::as_argument(path))
        .stdin(Stdio::null());
    let out = run_limited(
        &mut command,
        crate::video::PROBE_TIMEOUT,
        path,
        &tools.ffprobe,
    )
    .map_err(|why| failed(path, why))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        return Err(failed(path, crate::local_path::plain_words(&said)));
    }
    SongInfo::parse(&String::from_utf8_lossy(&out.stdout)).map_err(|e| failed(path, e))
}

/// Decodes a song to mono samples at `rate`, for listening (not for playing): its first
/// [`MAX_LISTEN_SECONDS`].
pub fn decode(tools: &Tools, path: &Path, rate: u32) -> Result<Vec<f32>, SourceError> {
    decode_at_most(tools, path, rate, MAX_LISTEN_SECONDS)
}

/// [`decode`], of the song's first `seconds` only. The samples are kept as they come, never
/// a second copy of the whole song.
pub fn decode_at_most(
    tools: &Tools,
    path: &Path,
    rate: u32,
    seconds: f64,
) -> Result<Vec<f32>, SourceError> {
    crate::local_path::check_file(path).map_err(|why| failed(path, why))?;
    let mut child = crate::live_input::unhurried(&tools.ffmpeg)
        .args(["-v", "error", "-nostdin"])
        .args(crate::local_path::ONLY_FILES)
        .arg("-i")
        .arg(crate::local_path::as_argument(path))
        .args(["-vn", "-sn", "-ac", "1", "-ar", &rate.to_string()])
        .args(["-t", &format!("{:.3}", seconds.max(0.0))])
        .args(["-f", "f32le", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| failed(path, format!("cannot run {}: {e}", tools.ffmpeg.display())))?;
    // The samples are read as they come on a thread of their own, so a decode that hangs can be
    // stopped here after `LISTEN_DECODE_TIMEOUT`.
    let reader = child
        .stdout
        .take()
        .map(|mut out| std::thread::spawn(move || read_samples(&mut out)));
    let ended = wait_at_most(&mut child, LISTEN_DECODE_TIMEOUT);
    let read = reader.map(std::thread::JoinHandle::join);
    match (ended, read) {
        (Ok(true), Some(Ok(Ok(pcm)))) if !pcm.is_empty() => Ok(pcm),
        (Err(why), _) => Err(failed(path, why)),
        _ => Err(failed(path, "ffmpeg could not decode it")),
    }
}

/// The longest decoding a song for listening may take before ffmpeg is stopped: two hours of
/// song decode in well under a minute.
pub const LISTEN_DECODE_TIMEOUT: std::time::Duration = std::time::Duration::from_mins(3);

/// Waits for `child` to end, and stops it after `timeout`. True when it ended well.
fn wait_at_most(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
) -> Result<bool, String> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success()),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "ffmpeg took longer than {} s to decode it",
                    timeout.as_secs()
                ));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("cannot wait for ffmpeg: {e}"));
            }
        }
    }
}

/// Little-endian `f32` samples from `out` until it ends, read a piece at a time.
fn read_samples(out: &mut impl Read) -> std::io::Result<Vec<f32>> {
    let mut pcm = Vec::new();
    let mut piece = vec![0u8; 64 * 1024];
    let mut held = 0;
    loop {
        let n = match out.read(&mut piece[held..]) {
            Ok(0) => return Ok(pcm),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let filled = held + n;
        let whole = filled - filled % 4;
        pcm.extend(samples(&piece[..whole]));
        piece.copy_within(whole..filled, 0);
        held = filled - whole;
    }
}

/// Something that can say what a song is and what is in it. The app listens through this, and
/// tests listen through [`FakeEar`].
pub trait Ear: Send + Sync {
    /// How long the song is and what it is called.
    fn probe(&self, path: &Path) -> Result<SongInfo, SourceError>;
    /// Its tempo, beats, bars and how loud each bar is, how many beats make its bar, how sure
    /// listening was, and the parts of the song.
    fn hear_detail(&self, path: &Path) -> Result<listen::HeardDetail, SourceError>;

    /// Its tempo, beats, bars and how loud each bar is.
    fn hear(&self, path: &Path) -> Result<listen::Heard, SourceError> {
        self.hear_detail(path).map(|d| d.heard)
    }
}

/// The real ear: `ffprobe` and `ffmpeg`, found each time they are needed.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ffmpeg;

impl Ear for Ffmpeg {
    fn probe(&self, path: &Path) -> Result<SongInfo, SourceError> {
        probe(&Tools::from_env(), path)
    }

    fn hear_detail(&self, path: &Path) -> Result<listen::HeardDetail, SourceError> {
        let pcm = decode(&Tools::from_env(), path, LISTEN_RATE)?;
        Ok(listen::listen_detail(&pcm, LISTEN_RATE))
    }
}

/// An ear for tests: every file whose name ends in a song extension is a song of `seconds`
/// with a steady beat at `bpm`, four to the bar and heard for sure, quiet in its first and last
/// quarter and loud in between; any other file is not a song.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FakeEar {
    /// How long every song is.
    pub seconds: f64,
    /// Every song's tempo.
    pub bpm: f64,
}

impl Default for FakeEar {
    fn default() -> Self {
        Self {
            seconds: 60.0,
            bpm: 120.0,
        }
    }
}

impl Ear for FakeEar {
    fn probe(&self, path: &Path) -> Result<SongInfo, SourceError> {
        if !is_song(path) {
            return Err(failed(path, "it has no length: is it an audio file?"));
        }
        Ok(SongInfo {
            seconds: self.seconds,
            title: String::new(),
            artist: String::new(),
        })
    }

    fn hear_detail(&self, path: &Path) -> Result<listen::HeardDetail, SourceError> {
        if !is_song(path) {
            return Err(failed(path, "ffmpeg could not decode it"));
        }
        let beat = 60.0 / self.bpm.max(1.0);
        let count = (self.seconds / beat).floor() as usize;
        let beats: Vec<f64> = (0..count).map(|i| i as f64 * beat).collect();
        let bars: Vec<f64> = beats.iter().step_by(4).copied().collect();
        let energy = (0..bars.len())
            .map(|i| match i * 4 / bars.len().max(1) {
                0 | 3 => 0.25,
                _ => 1.0,
            })
            .collect();
        Ok(listen::HeardDetail {
            heard: listen::Heard {
                bpm: self.bpm,
                beats,
                bars,
                energy,
            },
            per_bar: 4,
            sure: 1.0,
            ..listen::HeardDetail::default()
        })
    }
}

/// Little-endian 32-bit floats as samples; a trailing partial sample is dropped.
#[must_use]
pub fn samples(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn ffprobe_output_is_read_whatever_the_case_of_its_tags() {
        let flac = "duration=168.971610\nTAG:TITLE=COPING MECHANISM\nTAG:ARTIST=OMAH LAY & ELMAH\n";
        let info = SongInfo::parse(flac).unwrap();
        assert_eq!(info.seconds, 168.971_61);
        assert_eq!(info.label(), "COPING MECHANISM · OMAH LAY & ELMAH");
        let mp3 = "duration=12.5\nTAG:title=A = B\n";
        let info = SongInfo::parse(mp3).unwrap();
        assert_eq!(info.title, "A = B", "only the first = splits");
        assert_eq!(info.label(), "A = B");
        let bare = SongInfo::parse("noise\nduration=3\nTAG:artist=Somebody\n").unwrap();
        assert_eq!(bare.label(), "", "no title: the list shows the file name");
        assert!(SongInfo::parse("duration=N/A\n").is_err());
        assert!(SongInfo::parse("duration=-4\n").is_err());
        assert!(SongInfo::parse("").unwrap_err().contains("audio file"));
    }

    #[test]
    fn a_song_is_known_by_its_extension_in_any_case() {
        for name in ["a.mp3", "b.WAV", "c.Flac", "d.m4a", "e.ogg", "dir/f.opus"] {
            assert!(is_song(Path::new(name)), "{name}");
        }
        for name in ["photo.png", "film.mp4", "notes", "mp3", ".flac/readme.txt"] {
            assert!(!is_song(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn raw_floats_become_samples() {
        let mut bytes = Vec::new();
        for v in [0.0f32, 0.5, -1.0] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes.push(7);
        assert_eq!(samples(&bytes), vec![0.0, 0.5, -1.0]);
        assert!(samples(&[]).is_empty());
    }

    #[test]
    fn ffplay_sits_beside_ffmpeg_and_missing_tools_are_reported() {
        let tools = Tools {
            ffmpeg: PathBuf::from("/opt/ff/ffmpeg.exe"),
            ffprobe: PathBuf::from("/opt/ff/ffprobe.exe"),
        };
        if std::env::var_os("LUMAP_FFPLAY").is_none() {
            assert_eq!(ffplay(&tools), PathBuf::from("/opt/ff/ffplay.exe"));
        }
        let missing = Tools {
            ffmpeg: PathBuf::from("/nowhere/lumap-no-ffmpeg"),
            ffprobe: PathBuf::from("/nowhere/lumap-no-ffprobe"),
        };
        let song = Path::new("song.flac");
        let err = probe(&missing, song).unwrap_err().to_string();
        assert!(
            err.contains("song.flac") && err.contains("cannot run"),
            "{err}"
        );
        let err = decode(&missing, song, LISTEN_RATE).unwrap_err().to_string();
        assert!(err.contains("cannot run"), "{err}");
    }

    #[test]
    fn the_fake_ear_hears_a_steady_song_in_any_song_file() {
        let ear = FakeEar::default();
        let song = Path::new("Songs/One.FLAC");
        assert_eq!(ear.probe(song).unwrap().seconds, 60.0);
        let heard = ear.hear(song).unwrap();
        assert_eq!(heard.bpm, 120.0);
        assert_eq!(heard.beats.len(), 120);
        assert_eq!(heard.bars.len(), 30);
        assert_eq!(heard.bars[1], 2.0);
        assert_eq!(heard.energy.len(), heard.bars.len());
        assert!(heard.energy[0] < heard.energy[15]);
        let detail = ear.hear_detail(song).unwrap();
        assert_eq!((detail.per_bar, detail.sure), (4, 1.0));
        assert_eq!(detail.heard, heard);
        let notes = Path::new("notes.txt");
        assert!(ear.probe(notes).is_err());
        assert!(ear.hear(notes).is_err());
        assert!(ear.hear_detail(notes).is_err());
        assert!(ear.probe(Path::new("no-extension")).is_err());
    }

    /// Writes a short WAV of a 100 bpm click track and reads it back through the real tools.
    #[test]
    fn a_real_file_is_probed_and_decoded_when_ffmpeg_is_here() {
        let tools = Tools::from_env();
        if !tools.available() {
            assert!(
                std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none(),
                "LUMAP_REQUIRE_FFMPEG is set but ffmpeg does not run"
            );
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clicks.wav");
        let rate = 8000u32;
        let pcm: Vec<i16> = (0..rate * 3)
            .map(|i| {
                let t = f64::from(i) / f64::from(rate);
                let in_beat = t % 0.6;
                ((t * 440.0 * std::f64::consts::TAU).sin() * (-in_beat * 30.0).exp() * 20_000.0)
                    as i16
            })
            .collect();
        std::fs::write(&path, wav(&pcm, rate)).unwrap();
        let info = probe(&tools, &path).unwrap();
        assert!((info.seconds - 3.0).abs() < 0.05, "{info:?}");
        assert_eq!(info.label(), "");
        let heard = decode(&tools, &path, LISTEN_RATE).unwrap();
        let expected = LISTEN_RATE as usize * 3;
        assert!(heard.len().abs_diff(expected) < 200, "{}", heard.len());
        assert!(heard.iter().any(|s| s.abs() > 0.3));
        let not_audio = dir.path().join("notes.txt");
        std::fs::write(&not_audio, "hello").unwrap();
        assert!(probe(&tools, &not_audio).is_err());
        assert!(decode(&tools, &not_audio, LISTEN_RATE).is_err());
        // The real ear is the same two tools.
        assert!((Ffmpeg.probe(&path).unwrap().seconds - 3.0).abs() < 0.05);
        let ear = Ffmpeg.hear(&path).unwrap();
        assert!(
            ear.bpm == 0.0 || (ear.bpm - 100.0).abs() < 4.0,
            "{}",
            ear.bpm
        );
        assert!(Ffmpeg.hear(&not_audio).is_err());
    }

    /// A playlist names other files, which on Windows can be another machine's: whatever it is
    /// called, neither tool follows it.
    #[test]
    fn a_playlist_is_never_followed_whatever_it_is_called() {
        let tools = Tools::from_env();
        if !tools.available() {
            assert!(
                std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none(),
                "LUMAP_REQUIRE_FFMPEG is set but ffmpeg does not run"
            );
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("song.wav"), wav(&[9000; 8000], 8000)).unwrap();
        assert!(probe(&tools, &dir.path().join("song.wav")).is_ok());
        let hls = "#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXTINF:1,\nsong.wav\n#EXT-X-ENDLIST\n";
        let list = "ffconcat version 1.0\nfile 'song.wav'\n";
        for (name, text) in [("a.m3u8", hls), ("a.ffconcat", list), ("b.wav", list)] {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            let said = [
                probe(&tools, &path).unwrap_err().to_string(),
                sink::decode_ffmpeg(&tools, &path).unwrap_err(),
                crate::video::probe(&tools, &path).unwrap_err().to_string(),
            ];
            for why in said {
                assert!(why.contains("it is a playlist"), "{name}: {why}");
            }
            assert!(decode(&tools, &path, LISTEN_RATE).is_err(), "{name}");
        }
    }

    #[test]
    fn samples_are_read_whole_however_the_pipe_cuts_them() {
        /// A pipe that hands over at most three bytes a read, so samples are split.
        struct Trickle(std::io::Cursor<Vec<u8>>);
        impl Read for Trickle {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let most = buf.len().min(3);
                self.0.read(&mut buf[..most])
            }
        }
        let sent = [0.5f32, -1.0, 0.25, 3.0];
        let bytes: Vec<u8> = sent.iter().flat_map(|s| s.to_le_bytes()).collect();
        let got = read_samples(&mut Trickle(std::io::Cursor::new(bytes))).unwrap();
        assert_eq!(got, sent);
    }

    #[test]
    fn listening_takes_only_the_first_part_of_a_long_song() {
        let tools = Tools::from_env();
        if !tools.available() {
            assert!(
                std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none(),
                "LUMAP_REQUIRE_FFMPEG is set but ffmpeg does not run"
            );
            return;
        }
        assert!((MAX_LISTEN_SECONDS - 7200.0).abs() < f64::EPSILON);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("three seconds.wav");
        let rate = 8000u32;
        let pcm: Vec<i16> = (0..rate * 3)
            .map(|i| ((f64::from(i) * 0.05).sin() * 10_000.0) as i16)
            .collect();
        std::fs::write(&path, wav(&pcm, rate)).unwrap();
        let one = decode_at_most(&tools, &path, LISTEN_RATE, 1.0).unwrap();
        assert!(
            one.len().abs_diff(LISTEN_RATE as usize) < 200,
            "{}",
            one.len()
        );
        let all = decode(&tools, &path, LISTEN_RATE).unwrap();
        assert!(all.len().abs_diff(LISTEN_RATE as usize * 3) < 200);
    }

    /// Listens to a real song and prints what it hears: `LUMAP_LISTEN_SONG=<file> cargo test
    /// -p lumap-sources -- --ignored listen_to_a_song --nocapture`. The tempo, the metre, how
    /// sure it was, where the first bars fall and how the tempo moves through the song, then
    /// the loudness of every four bars and the parts. With `LUMAP_LISTEN_DUMP` naming a file, every beat,
    /// bar and bar's loudness is written there too. (A learned beat model, when lumap has one,
    /// prints its answer beside this one.)
    #[test]
    #[ignore = "needs LUMAP_LISTEN_SONG to name an audio file"]
    #[allow(clippy::print_stderr)]
    fn listen_to_a_song() {
        let path = PathBuf::from(std::env::var_os("LUMAP_LISTEN_SONG").unwrap());
        let tools = Tools::from_env();
        let info = probe(&tools, &path).unwrap();
        let started = std::time::Instant::now();
        let pcm = decode(&tools, &path, LISTEN_RATE).unwrap();
        let decoded = started.elapsed();
        let detail = listen::listen_detail(&pcm, LISTEN_RATE);
        let heard = &detail.heard;
        eprintln!(
            "{} ({:.1} s): {:.2} bpm in {}, sure {:.2}{}, {} beats, {} bars, first bar at {:.2} \
             s; decoded in {:?}, heard in {:?}",
            info.label(),
            info.seconds,
            heard.bpm,
            if detail.per_bar == 3 { "3/4" } else { "4/4" },
            detail.sure,
            if heard.bpm > 0.0 {
                ""
            } else {
                " (no clear beat: scenes change by loudness)"
            },
            heard.beats.len(),
            heard.bars.len(),
            heard.bars.first().copied().unwrap_or(0.0),
            decoded,
            started.elapsed().checked_sub(decoded).unwrap_or_default()
        );
        let firsts: Vec<String> = heard
            .bars
            .iter()
            .take(8)
            .map(|b| format!("{b:.2}"))
            .collect();
        eprintln!("  first bars at {} s", firsts.join(", "));
        // The tempo through the song, every eight beats: a song that drifts shows it here.
        let tempos: Vec<String> = heard
            .beats
            .windows(9)
            .step_by(8)
            .map(|w| format!("{:.1}", 480.0 / (w[8] - w[0])))
            .collect();
        if !tempos.is_empty() {
            eprintln!("  tempo every eight beats: {}", tempos.join(" "));
        }
        for (group, chunk) in heard.energy.chunks(4).enumerate() {
            let level = chunk.iter().sum::<f64>() / chunk.len() as f64;
            eprintln!(
                "  bars {:>3}..  {:>6.1} s  {:.2} {}",
                group * 4 + 1,
                heard.bars[group * 4],
                level,
                "#".repeat((level * 40.0) as usize)
            );
        }
        for part in &detail.parts {
            eprintln!(
                "  part {:>6.1} s to {:>6.1} s  group {}  {} (sure {:.2})",
                part.from,
                part.to,
                part.group,
                part.kind.label(),
                part.sure
            );
        }
        // For content made to the song outside lumap: every beat, bar and bar's loudness.
        if let Some(dump) = std::env::var_os("LUMAP_LISTEN_DUMP") {
            let list = |v: &[f64]| {
                let all: Vec<String> = v.iter().map(|x| format!("{x:.4}")).collect();
                all.join(" ")
            };
            let text = format!(
                "seconds {:.4}\nbpm {:.4}\nbeats {}\nbars {}\nenergy {}\n",
                info.seconds,
                heard.bpm,
                list(&heard.beats),
                list(&heard.bars),
                list(&heard.energy)
            );
            std::fs::write(dump, text).unwrap();
        }
        assert!(heard.bpm > 0.0);
    }

    /// A minimal 16-bit mono WAV file.
    fn wav(pcm: &[i16], rate: u32) -> Vec<u8> {
        let data = pcm.len() as u32 * 2;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data.to_le_bytes());
        for s in pcm {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }
}
