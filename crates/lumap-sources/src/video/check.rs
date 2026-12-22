//! What a film loses on the wall, asked before it goes there: its sound is never played, a
//! picture larger than full HD is shrunk, a file that was cut off ends too soon, and some films
//! cannot be read at all.
//!
//! `ffprobe` alone does not know the last one: it tells the size of a film whose pictures this
//! ffmpeg has no decoder for. So one picture is really decoded.

use super::probe::{probe, run_with_timeout, Tools, PROBE_TIMEOUT};
use crate::local_path;
use std::path::Path;
use std::process::Stdio;

/// What lumap can do with a film.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// It plays.
    Plays {
        /// It has sound, which lumap does not play with the picture.
        sound: bool,
        /// Its own width and height, turned the way it is shown.
        own: (u32, u32),
        /// The width and height lumap shows it at.
        shown: (u32, u32),
        /// Its file ends before its last picture: a copy or a download that stopped.
        cut_off: bool,
    },
    /// ffmpeg runs and gets no picture out of it.
    Unreadable,
    /// Nobody can say: ffmpeg is not there, or did not answer in time.
    Unknown,
}

impl Checked {
    /// The size it is shown at and its own, when so much is lost that it can be seen: a film a
    /// few pixels over the limit is not worth a word.
    #[must_use]
    pub fn smaller(self) -> Option<((u32, u32), (u32, u32))> {
        let Self::Plays { own, shown, .. } = self else {
            return None;
        };
        let area = |(w, h): (u32, u32)| u64::from(w) * u64::from(h);
        (area(shown) * 10 < area(own) * 9).then_some((shown, own))
    }
}

/// Looks at the film at `path`. Runs ffmpeg and ffprobe, each for at most [`PROBE_TIMEOUT`], so
/// never on the thread that draws.
#[must_use]
pub fn look_at(tools: &Tools, path: &Path) -> Checked {
    match gives_a_picture(tools, path) {
        None => Checked::Unknown,
        // An ffmpeg that cannot run at all says nothing about the film.
        Some(false) if tools.available() => Checked::Unreadable,
        Some(false) => Checked::Unknown,
        Some(true) => probe(tools, path).map_or(Checked::Unknown, |info| Checked::Plays {
            sound: crate::audio::feed::probe_audio_channels(tools, path).is_some(),
            own: (info.width, info.height),
            shown: info.decoded_size(),
            cut_off: super::whole::cut_off(path),
        }),
    }
}

/// Whether ffmpeg decodes a first picture, chosen the way playing chooses it. `None` when it
/// did not run or took too long.
fn gives_a_picture(tools: &Tools, path: &Path) -> Option<bool> {
    local_path::check_file(path).ok()?;
    let mut command = crate::live_input::background(&tools.ffmpeg);
    command
        .args(["-v", "error", "-nostdin"])
        .args(local_path::ONLY_FILES)
        .arg("-i")
        .arg(local_path::as_argument(path))
        .args(["-an", "-sn", "-frames:v", "1", "-vf", "scale=16:16"])
        .args(["-pix_fmt", "rgba", "-f", "rawvideo", "-"])
        .stdin(Stdio::null());
    let out = run_with_timeout(&mut command, PROBE_TIMEOUT, path, &tools.ffmpeg).ok()?;
    Some(!out.stdout.is_empty())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The ffmpeg of this machine; `None` when it has none and need not.
    fn tools() -> Option<Tools> {
        let tools = Tools::from_env();
        let there = tools.available();
        assert!(
            there || std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
            "LUMAP_REQUIRE_FFMPEG is set but ffmpeg does not run"
        );
        there.then_some(tools)
    }

    fn film(tools: &Tools, path: &Path, size: &str, sound: bool) {
        let mut ffmpeg = std::process::Command::new(&tools.ffmpeg);
        ffmpeg.args(["-v", "error", "-y", "-f", "lavfi", "-i"]);
        ffmpeg.arg(format!("testsrc=size={size}:rate=10:duration=0.3"));
        if sound {
            ffmpeg.args(["-f", "lavfi", "-i", "sine=duration=0.3", "-c:a", "aac"]);
        }
        ffmpeg.args(["-c:v", "mjpeg", "-pix_fmt", "yuvj420p"]);
        assert!(ffmpeg.arg(path).status().unwrap().success());
    }

    #[test]
    fn a_film_says_whether_it_has_sound_and_what_size_is_left() {
        let Some(tools) = tools() else { return };
        let dir = tempfile::tempdir().unwrap();
        let loud = dir.path().join("loud.mov");
        film(&tools, &loud, "64x36", true);
        let found = look_at(&tools, &loud);
        assert_eq!(
            found,
            Checked::Plays {
                sound: true,
                own: (64, 36),
                shown: (64, 36),
                cut_off: false,
            }
        );
        assert_eq!(found.smaller(), None);

        let large = dir.path().join("large.mov");
        film(&tools, &large, "3840x2160", false);
        let found = look_at(&tools, &large);
        assert!(matches!(found, Checked::Plays { sound: false, .. }));
        assert_eq!(found.smaller(), Some(((1920, 1080), (3840, 2160))));
    }

    /// What ffmpeg and ffprobe say of it is what they say of the whole film.
    #[test]
    fn a_film_whose_file_was_cut_off_is_found_before_it_plays() {
        let Some(tools) = tools() else { return };
        let dir = tempfile::tempdir().unwrap();
        let made = dir.path().join("made.mov");
        film(&tools, &made, "64x36", false);
        // Its length goes to the front of the file, so what is left still plays.
        let clip = dir.path().join("clip.mov");
        let status = std::process::Command::new(&tools.ffmpeg)
            .args(["-v", "error", "-y", "-i"])
            .arg(&made)
            .args(["-c", "copy", "-movflags", "+faststart"])
            .arg(&clip)
            .status();
        assert!(status.unwrap().success());
        let cut = |found: Checked| matches!(found, Checked::Plays { cut_off: true, .. });
        assert!(!cut(look_at(&tools, &clip)));
        let bytes = std::fs::read(&clip).unwrap();
        std::fs::write(&clip, &bytes[..bytes.len() - 200]).unwrap();
        assert!(cut(look_at(&tools, &clip)));
    }

    /// The film whose size ffprobe tells and whose pictures nothing can decode.
    #[test]
    fn a_film_of_an_unknown_kind_and_a_broken_one_are_unreadable() {
        let Some(tools) = tools() else { return };
        let dir = tempfile::tempdir().unwrap();
        let odd = dir.path().join("odd.mov");
        film(&tools, &odd, "64x36", true);
        let mut bytes = std::fs::read(&odd).unwrap();
        let stsd = bytes.windows(4).position(|w| w == b"stsd").unwrap();
        let kind = bytes[stsd..].windows(4).position(|w| w == b"jpeg").unwrap();
        bytes[stsd + kind..][..4].copy_from_slice(b"zzzz");
        std::fs::write(&odd, bytes).unwrap();
        assert!(probe(&tools, &odd).is_ok(), "ffprobe alone sees no fault");
        assert_eq!(look_at(&tools, &odd), Checked::Unreadable);

        let broken = dir.path().join("broken.mp4");
        std::fs::write(&broken, b"not really a film").unwrap();
        assert_eq!(look_at(&tools, &broken), Checked::Unreadable);
    }

    #[test]
    fn without_ffmpeg_nothing_is_said_of_a_film() {
        let none = Tools {
            ffmpeg: PathBuf::from("/nowhere/lumap-no-ffmpeg"),
            ffprobe: PathBuf::from("/nowhere/lumap-no-ffprobe"),
        };
        assert_eq!(look_at(&none, Path::new("clip.mp4")), Checked::Unknown);
    }

    #[test]
    fn a_few_pixels_less_are_not_worth_a_word() {
        let plays = |own, shown| Checked::Plays {
            sound: false,
            own,
            shown,
            cut_off: false,
        };
        assert_eq!(plays((1921, 1081), (1920, 1080)).smaller(), None);
        assert!(plays((2560, 1440), (1920, 1080)).smaller().is_some());
        // Pixels that are not square make it wider than its file says, never smaller.
        assert_eq!(plays((720, 576), (1024, 576)).smaller(), None);
        assert_eq!(Checked::Unreadable.smaller(), None);
    }
}
