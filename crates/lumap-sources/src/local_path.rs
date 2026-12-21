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
    /// A network share (`\\host\share`, `//host/share`, `\\?\UNC\host\share`).
    Share,
    /// A Windows device path (`\\.\pipe\x`, `\\?\GLOBALROOT\...`).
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
        ] {
            assert_eq!(remote(path), Some(want), "{path}");
        }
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
