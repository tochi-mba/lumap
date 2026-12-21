//! Keeping the files a show names on this computer.
//!
//! A show file can come from anyone. The paths in it name pictures, films and songs, and lumap
//! hands them to its own file reading and to `ffmpeg`, `ffprobe` and `ffplay`. Read as they
//! are, some of them would reach past this computer: `http://...` (or any `name:...` that
//! ffmpeg reads as a protocol) fetches from the network, and `\\host\share\...` or
//! `//host/share/...` opens a network share, which on Windows also sends the person's sign-in
//! to that machine. This module says which paths are like that, so they are refused before
//! anything opens them, and gives ffmpeg the option that keeps it on files and pipes.

use crate::SourceError;
use std::path::{Path, PathBuf};

/// The `ffmpeg`, `ffprobe` and `ffplay` input option that lets them read only local files and
/// pipes, never the network, whatever the path says. It goes before the input it guards (before
/// each `-i`, or before the file for `ffprobe` and `ffplay`).
pub const ONLY_FILES: [&str; 2] = ["-protocol_whitelist", "file,pipe"];

/// Why a path is not a file on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remote {
    /// A web address or another protocol (`http://`, `rtsp://`, `concat:`).
    Address,
    /// A network share (`\\host\share`, `//host/share`, `\\?\UNC\host\share`,
    /// `\??\UNC\host\share`).
    Share,
    /// A Windows device path (`\\.\pipe\x`, `\\?\GLOBALROOT\...`, `\\?\Volume{...}\`).
    Device,
}

impl Remote {
    /// What the path is, in words that end a sentence.
    #[must_use]
    pub fn what(self) -> &'static str {
        match self {
            Self::Address => "a web address, not a file on this computer",
            Self::Share => "a network share, not a file on this computer",
            Self::Device => "a Windows device path, not a file on this computer",
        }
    }
}

/// The kind of place `path` reaches when it is not a file on this computer, or `None` for an
/// ordinary local path (relative, `C:\...`, `/home/...`, or the `\\?\C:\...` form Windows gives
/// a canonical local path).
#[must_use]
pub fn remote(path: &str) -> Option<Remote> {
    let path = path.trim_start();
    let slash = |c: char| c == '\\' || c == '/';
    // `\??\` is the NT object-manager prefix: Windows hands a path that starts with it to the
    // kernel unchanged, so `\??\UNC\host\share` opens a share and `\??\C:\` a drive, exactly
    // like the `\\?\` form.
    let mut head = path.chars();
    if head.next().is_some_and(slash)
        && head.next() == Some('?')
        && head.next() == Some('?')
        && head.next().is_some_and(slash)
    {
        return verbatim(&path[4..]);
    }
    let mut chars = path.chars();
    if chars.next().is_some_and(slash) && chars.next().is_some_and(slash) {
        let rest = &path[2..];
        return match rest.chars().next() {
            Some('?' | '.') if rest[1..].starts_with(slash) => verbatim(&rest[2..]),
            _ => Some(Remote::Share),
        };
    }
    scheme(path).then_some(Remote::Address)
}

/// What a `\\?\` or `\\.\` path is, from what follows the prefix: a drive (`C:\`) is local.
fn verbatim(rest: &str) -> Option<Remote> {
    let mut chars = rest.chars();
    let drive = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.next() == Some(':')
        && chars.next().is_none_or(|c| c == '\\' || c == '/');
    if drive {
        return None;
    }
    let unc = rest.get(..4).is_some_and(|head| {
        head.eq_ignore_ascii_case("UNC\\") || head.eq_ignore_ascii_case("UNC/")
    });
    Some(if unc { Remote::Share } else { Remote::Device })
}

/// True when `path` starts the way ffmpeg recognises a protocol: two or more letters, digits,
/// `+`, `-` or `.` and then a colon. One letter and a colon is a Windows drive.
fn scheme(path: &str) -> bool {
    path.split_once(':').is_some_and(|(name, _)| {
        name.len() >= 2
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

/// True when `path` is an ordinary local path (see [`remote`]).
#[must_use]
pub fn is_local(path: &str) -> bool {
    remote(path).is_none()
}

/// Refuses a media path the show names for the source `source` when it is not a file on this
/// computer, with a sentence that says which source and why.
///
/// # Errors
/// [`SourceError::NotLocal`] when the path reaches past this computer.
pub fn check(source: &str, path: &str) -> Result<(), SourceError> {
    match remote(path) {
        None => Ok(()),
        Some(why) => Err(SourceError::NotLocal {
            id: source.to_string(),
            path: path.to_string(),
            what: why.what(),
        }),
    }
}

/// Refuses a song the show names when it is not a file on this computer, with the sentence
/// the music panel shows.
///
/// # Errors
/// The sentence, when the path reaches past this computer.
pub fn check_song(path: &str) -> Result<(), String> {
    match remote(path) {
        None => Ok(()),
        Some(why) => Err(format!(
            "The show names the song \"{path}\", which is {}, so lumap did not play it.",
            why.what()
        )),
    }
}

/// Refuses a resolved path before a program is started on it: the same test as [`remote`],
/// as the sentence a song or sound error carries.
///
/// # Errors
/// The sentence, when the path is not a file on this computer.
pub fn check_file(path: &Path) -> Result<(), String> {
    match remote(&path.to_string_lossy()) {
        None => Ok(()),
        Some(why) => Err(format!(
            "{} is {}, so lumap did not open it.",
            path.display(),
            why.what()
        )),
    }
}

/// Opens a picture a show names (a companion avatar, an avatar rig's layer) only when the path
/// is a file on this computer: a network share, device path or web address is refused before
/// anything touches it, with the sentence the error carries.
///
/// # Errors
/// The refusal sentence, or the decoder's error for a local file that does not open.
pub fn open_image(path: &str) -> Result<image::DynamicImage, String> {
    if let Some(why) = remote(path) {
        return Err(format!(
            "The show names the picture \"{path}\", which is {}, so lumap did not open it.",
            why.what()
        ));
    }
    image::open(path).map_err(|e| e.to_string())
}

/// The folder a show's relative paths resolve against: the folder of the show file at `show`, or
/// the folder lumap was started in for a show not saved yet or named by its bare file name. Made
/// absolute (when the working folder can be read), so every resolved media path is absolute and
/// none is read by `ffmpeg`, `ffprobe` or `ffplay` as an option or by Windows another way.
#[must_use]
pub fn show_folder(show: Option<&Path>) -> PathBuf {
    let dir = show
        .and_then(Path::parent)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// `path` as a program argument that cannot be read as an option: made absolute (or `./` put
/// before it when the working folder cannot be read), so a media name such as `-report.mp4`
/// handed to `ffprobe` or `ffplay`, which take the file positionally, is a file to them.
#[must_use]
pub fn as_argument(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::path::absolute(path).unwrap_or_else(|_| Path::new(".").join(path))
}

/// The name [`crate::resolve`] gives a path it refuses: a file in the show's folder that is not
/// there, so whatever looks for it finds nothing and nothing reaches the network.
pub const REFUSED: &str = "lumap-refused-a-path-not-on-this-computer";

/// `path` resolved against `base_dir`, or [`REFUSED`] in `base_dir` when `path` is not a file
/// on this computer (see [`crate::resolve`]).
pub(crate) fn resolve(path: &str, base_dir: &Path) -> PathBuf {
    if remote(path).is_some() {
        return base_dir.join(REFUSED);
    }
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn local_paths_pass() {
        for path in [
            "clips/a.mp4",
            "a.mp4",
            "C:\\shows\\a.mp4",
            "C:/shows/a.mp4",
            "c:a.mp4",
            "/home/someone/a.mp4",
            "\\\\?\\C:\\Users\\someone\\a.mp4",
            "//?/d:/a.mp4",
            "\\\\.\\C:\\a.mp4",
            "\\??\\C:\\shows\\a.mp4",
            "\\shows\\a.mp4",
            "my clip: the long one.mp4",
            "",
        ] {
            assert_eq!(remote(path), None, "{path}");
        }
    }

    #[test]
    fn addresses_shares_and_devices_are_refused() {
        for (path, want) in [
            ("http://example.invalid/a.mp4", Remote::Address),
            ("HTTPS://example.invalid/a.mp4", Remote::Address),
            ("rtsp://10.0.0.9/live", Remote::Address),
            ("concat:a.mp4|b.mp4", Remote::Address),
            ("  ftp://x/a.mp4", Remote::Address),
            ("\\\\host\\share\\a.mp4", Remote::Share),
            ("//host/share/a.mp4", Remote::Share),
            ("\\/host/share/a.mp4", Remote::Share),
            ("\\\\?\\UNC\\host\\share\\a.mp4", Remote::Share),
            ("\\\\?\\unc/host/share/a.mp4", Remote::Share),
            ("\\\\.\\pipe\\x", Remote::Device),
            ("\\\\?\\GLOBALROOT\\Device\\x", Remote::Device),
            ("\\??\\UNC\\203.0.113.9\\x\\a.png", Remote::Share),
            ("/??/UNC/host/share/a.png", Remote::Share),
            ("\\??/unc\\host\\share\\a.png", Remote::Share),
            ("\\??\\GLOBALROOT\\Device\\Mup\\host\\a.png", Remote::Device),
            ("\\??\\pipe\\x", Remote::Device),
            (
                "\\\\?\\Volume{6b29fc40-ca47-1067-b31d-00dd010662da}\\a.png",
                Remote::Device,
            ),
            ("//?/GLOBALROOT/Device/x", Remote::Device),
            ("/\\?\\UNC\\host\\share\\a.png", Remote::Share),
            ("\\/./UNC/host/share", Remote::Share),
        ] {
            assert_eq!(remote(path), Some(want), "{path}");
        }
    }

    #[test]
    fn a_show_named_by_its_bare_file_name_resolves_against_an_absolute_folder() {
        let here = std::path::absolute(".").unwrap();
        assert_eq!(show_folder(Some(Path::new("show.lumap.toml"))), here);
        assert_eq!(show_folder(None), here);
        let media = resolve(
            "-report.mp4",
            &show_folder(Some(Path::new("show.lumap.toml"))),
        );
        assert!(media.is_absolute(), "{media:?}");
        assert!(!media.to_string_lossy().starts_with('-'), "{media:?}");
        let arg = as_argument(Path::new("-report.mp4"));
        assert!(arg.is_absolute(), "{arg:?}");
        assert!(!arg.to_string_lossy().starts_with('-'), "{arg:?}");
        assert_eq!(as_argument(&here), here);
    }

    #[test]
    fn a_refused_path_resolves_to_nothing_in_the_show_folder() {
        let base = Path::new("/shows/lounge");
        assert_eq!(resolve("\\\\host\\share\\a.mp4", base), base.join(REFUSED));
        assert_eq!(resolve("http://x/a.mp4", base), base.join(REFUSED));
        assert_eq!(resolve("clips/a.mp4", base), base.join("clips/a.mp4"));
        assert!(check_file(Path::new("//host/share/a.mp3"))
            .unwrap_err()
            .contains("a network share, not a file on this computer"));
        assert_eq!(check_file(Path::new("/shows/a.mp3")), Ok(()));
    }
}
