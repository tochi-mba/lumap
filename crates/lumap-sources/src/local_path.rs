//! Keeping the files a show names on this computer.
//!
//! A show file can come from anyone. The paths in it name pictures, films and songs, and lumap
//! hands them to its own file reading and to `ffmpeg`, `ffprobe` and `ffplay`. Read as they
//! are, some of them would reach past this computer: `http://...` (or any `name:...` that
//! ffmpeg reads as a protocol) fetches from the network, and `\\host\share\...` or
//! `//host/share/...` opens a network share, which on Windows also sends the person's sign-in
//! to that machine. This module says which paths are like that, so they are refused before
//! anything opens them, and gives ffmpeg the options that keep it on files and pipes, and on
//! files that are media themselves: a playlist is a list of other places, any of which may be a
//! share or an address, so it is refused whatever the file is called.

use crate::SourceError;
use std::path::{Path, PathBuf};

/// The `ffmpeg`, `ffprobe` and `ffplay` input option that lets them read only local files and
/// pipes, never the network, whatever the path says. It goes before the input it guards (before
/// each `-i`, or before the file for `ffprobe` and `ffplay`).
///
/// It also names the kinds of file they may read ([`MEDIA_ONLY`]): with the network closed, a
/// playlist called `clip.m3u8` could still name `\\host\share\a.ts`, which is a file to ffmpeg
/// and, on Windows, a sign-in to that machine.
pub const ONLY_FILES: [&str; 4] = [
    "-protocol_whitelist",
    "file,pipe",
    "-format_whitelist",
    MEDIA_ONLY,
];

/// The kinds of file ffmpeg may read for a show: those that hold their pictures and sound
/// themselves. Every kind that names other files or addresses is left out (`hls`, `dash`,
/// `concat`, `imf`, `sdp`, `rtsp`, `vapoursynth`, `webm_dash_manifest`, `svg_pipe`). A name
/// ffmpeg does not know does no harm, and one name of a family (`mov` of `mov,mp4,m4a`) stands
/// for it.
pub const MEDIA_ONLY: &str = "mov,matroska,webm,avi,asf,asf_o,flv,live_flv,mpegts,mpeg,mpegvideo,\
    m4v,h261,h263,h264,hevc,vvc,av1,obu,ivf,vc1,dirac,dnxhd,mjpeg,mjpeg_2000,mpjpeg,mxf,gxf,nut,dv,rm,\
    wtv,nsv,nuv,bink,smk,roq,swf,yuv4mpegpipe,rawvideo,\
    mp3,wav,w64,flac,ogg,aac,ac3,ac4,eac3,dts,dtshd,truehd,mlp,aiff,au,caf,amr,amrnb,amrwb,ape,\
    wv,tta,tak,mpc,mpc8,shn,voc,dsf,iff,xa,gsm,oma,act,s16le,s16be,s24le,s32le,f32le,f64le,u8,\
    gif,gif_pipe,apng,image2,image2pipe,ico,bmp_pipe,dds_pipe,dpx_pipe,exr_pipe,hdr_pipe,\
    j2k_pipe,jpeg_pipe,jpegls_pipe,jpegxl_pipe,jpegxl_anim,pam_pipe,pbm_pipe,pcx_pipe,pgm_pipe,\
    pgmyuv_pipe,png_pipe,ppm_pipe,psd_pipe,qoi_pipe,sgi_pipe,sunrast_pipe,tiff_pipe,webp_pipe,\
    xbm_pipe,xpm_pipe,xwd_pipe";

/// What ffmpeg or ffprobe said of a file it would not read, for a person: that it is no media
/// of its own is said in words, not as the list of what would have been.
#[must_use]
pub fn plain_words(said: &str) -> String {
    let said = said.trim();
    if said.contains("not on whitelist") {
        "it is a playlist or another kind of file lumap does not play. Choose the film or song \
         itself"
            .into()
    } else {
        said.to_string()
    }
}

/// Why a path is not a file on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remote {
    /// A web address or another protocol (`http://`, `rtsp://`, `concat:`).
    Address,
    /// A network share (`\\host\share`, `//host/share`, `\\?\UNC\host\share`,
    /// `\??\UNC\host\share`).
    Share,
    /// A Windows device path (`\\.\pipe\x`, `\\?\GLOBALROOT\...`, `\\?\Volume{...}\`), a prefixed
    /// path that climbs with `..`, or a device's own name (`CON`, `COM1`).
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
///
/// A plain path may climb with `..`: Windows stops at the drive, and nothing above it is another
/// machine. A prefixed one may not, see `verbatim`.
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
    if scheme(path) {
        return Some(Remote::Address);
    }
    device_name(path).then_some(Remote::Device)
}

/// What a `\\?\` or `\\.\` path is, from what follows the prefix: a folder or file on a drive
/// (`C:\...`) is local, the drive itself (`\\.\C:`) is a device.
///
/// Windows folds `..` in such a path past the drive, which is only one more part to it:
/// `\\.\C:\..\UNC\host\share` opens the share. So none that climbs is local.
fn verbatim(rest: &str) -> Option<Remote> {
    let mut chars = rest.chars();
    let drive = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.next() == Some(':')
        && chars.next().is_some_and(|c| c == '\\' || c == '/');
    let climbs = rest.split(['\\', '/']).any(|part| {
        // Windows drops the spaces after a part's name, so they do not make `..` another name.
        let part = part.trim();
        part.len() >= 2 && part.chars().all(|c| c == '.')
    });
    if drive && !climbs {
        return device_name(rest).then_some(Remote::Device);
    }
    let unc = rest.get(..4).is_some_and(|head| {
        head.eq_ignore_ascii_case("UNC\\") || head.eq_ignore_ascii_case("UNC/")
    });
    Some(if unc { Remote::Share } else { Remote::Device })
}

/// True when the last part of `path` is a Windows device's name (`CON`, `PRN`, `AUX`, `NUL`,
/// `CONIN$`, `CONOUT$`, `COM0` to `COM9`, `LPT0` to `LPT9`), with or without an extension and in
/// any case. Windows opens the device whatever folder it is named in, and reading one can wait
/// for ever. Refused on every system: a file called `con.txt` is refused on Linux too, the price
/// of one rule everywhere.
pub(crate) fn device_name(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    // `C:CON` is the console too.
    let name = match name.char_indices().nth(1) {
        Some((at, ':')) => &name[at + 1..],
        _ => name,
    };
    let stem = name.split(['.', ':']).next().unwrap_or("");
    let stem = stem.trim().to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix).is_some_and(|n| {
            // Windows reads the raised digits as digits.
            let mut digits = n.chars();
            digits
                .next()
                .is_some_and(|c| c.is_ascii_digit() || "\u{b9}\u{b2}\u{b3}".contains(c))
                && digits.next().is_none()
        })
    };
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered("COM")
        || numbered("LPT")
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
            // A plain path that climbs stops at its drive.
            "..\\..\\clips\\a.mp4",
            "../../UNC/host/share/a.mp4",
            "C:\\shows\\..\\..\\UNC\\host\\a.mp4",
            // Dots inside a name climb nowhere.
            "\\\\?\\C:\\shows\\a..b\\...mp4",
            "console.png",
            "C:\\shows\\com10.wav",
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
            // Windows folds `..` past the drive of a prefixed path, onto the share.
            ("\\\\.\\C:\\..\\UNC\\203.0.113.9\\x\\a.png", Remote::Device),
            ("//?/C:/../UNC/203.0.113.9/x/a.png", Remote::Device),
            ("//./C:/a/b/../../../UNC/h/x/a.png", Remote::Device),
            ("\\\\?\\C:/..\\UNC/h/x/a.png", Remote::Device),
            ("\\??\\C:\\..\\UNC\\h\\x\\a.png", Remote::Device),
            ("/\\.\\C:\\.. \\UNC\\h\\x\\a.png", Remote::Device),
            ("\\\\.\\C:\\shows\\..", Remote::Device),
            // The drive itself, not a file on it.
            ("\\\\.\\C:", Remote::Device),
            ("\\\\.\\PhysicalDrive0", Remote::Device),
            ("CON", Remote::Device),
            ("clips\\nul.png", Remote::Device),
            ("C:/shows/COM1 .wav", Remote::Device),
            ("COM\u{b9}", Remote::Device),
            ("c:con", Remote::Device),
            ("\\\\?\\C:\\shows\\aux.mp4", Remote::Device),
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
    fn a_playlist_is_no_media_whatever_ffmpeg_is_asked_to_read() {
        assert_eq!(ONLY_FILES[..2], ["-protocol_whitelist", "file,pipe"]);
        assert_eq!(ONLY_FILES[2], "-format_whitelist");
        let kinds: Vec<&str> = ONLY_FILES[3].split(',').collect();
        for kind in [
            "mov", "matroska", "mp3", "wav", "flac", "ogg", "gif", "png_pipe",
        ] {
            assert!(kinds.contains(&kind), "{kind}");
        }
        for list in [
            "hls",
            "dash",
            "concat",
            "imf",
            "sdp",
            "rtsp",
            "rtp",
            "sap",
            "vapoursynth",
            "webm_dash_manifest",
            "svg_pipe",
            "ffmetadata",
        ] {
            assert!(!kinds.contains(&list), "{list} names other places");
        }
        assert!(
            kinds.iter().all(|k| *k == k.trim() && !k.is_empty()),
            "{kinds:?}"
        );
        let said = format!("[in#0] Format not on whitelist '{MEDIA_ONLY}'");
        assert!(plain_words(&said).starts_with("it is a playlist"));
        assert_eq!(plain_words(" no such file\n"), "no such file");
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
