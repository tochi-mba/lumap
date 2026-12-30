//! A picture or files that were copied in another program, for Ctrl+V.
//!
//! The window library hands lumap no picture and no copied files, so they are read from the
//! system here, always on a thread of its own ([`read_aside`]): on Windows through a hidden
//! `PowerShell`, which takes a second or two, on the Mac through `osascript`, and on Linux through
//! `wl-paste` or `xclip` (`linux.rs`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, Mutex, PoisonError};

// Built everywhere, so that its tests run everywhere.
#[cfg_attr(
    any(target_os = "windows", target_os = "macos"),
    allow(dead_code, reason = "only Linux reads what was copied this way")
)]
mod linux;

/// Said when what was copied is neither a picture nor files.
pub const NOTHING: &str = "There is no picture or file to paste. Copy one first.";

/// Said when the system would not say what was copied.
pub const UNREAD: &str =
    "lumap could not read what was copied. Copy it again, or drag the file onto a surface.";

/// Said when files were copied, but none of them is on this computer.
const ELSEWHERE: &str =
    "What you copied is not on this computer. Save it here first, then copy it again.";

/// What was copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copied {
    /// Files, copied in a folder window.
    Files(Vec<PathBuf>),
    /// A picture, now kept in this file.
    Picture(PathBuf),
}

/// Reads what was copied last in any program.
pub trait Clipboard: Send + Sync {
    /// The files, or the picture, which is saved as a PNG in the folder `keep`.
    ///
    /// # Errors
    /// A sentence for the person: there is nothing to paste, or it cannot be read.
    fn read(&self, keep: &Path) -> Result<Copied, String>;
}

/// The system's own.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClipboard;

impl Clipboard for SystemClipboard {
    fn read(&self, keep: &Path) -> Result<Copied, String> {
        system_read(keep)
    }
}

/// One a test fills by hand.
#[derive(Debug, Default)]
pub struct FakeClipboard(Mutex<Option<Copied>>);

impl FakeClipboard {
    /// Copies `what`; `None` empties it.
    pub fn copy(&self, what: Option<Copied>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = what;
    }
}

impl Clipboard for FakeClipboard {
    fn read(&self, _keep: &Path) -> Result<Copied, String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| NOTHING.into())
    }
}

/// Reads `clipboard` on a thread of its own: the answer comes through what is returned.
#[must_use]
pub fn read_aside(
    clipboard: Arc<dyn Clipboard>,
    keep: PathBuf,
) -> Receiver<Result<Copied, String>> {
    let (tell, told) = sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("lumap-paste".into())
        .spawn(move || {
            let _ = tell.send(clipboard.read(&keep));
        });
    if let Err(e) = spawned {
        // The channel is closed: whoever waits hears that nothing came.
        log::warn!("no thread to read what was copied: {e}");
    }
    told
}

/// The first free `pasted.png`, `pasted-2.png`, ... in `dir`.
fn free_name(dir: &Path) -> PathBuf {
    std::iter::once("pasted.png".to_string())
        .chain((2..=9999).map(|n| format!("pasted-{n}.png")))
        .map(|name| dir.join(name))
        .find(|path| !path.exists())
        .unwrap_or_else(|| dir.join("pasted.png"))
}

/// The path in a `file://` address, `None` for anything that is not a file on this computer: the
/// address comes from another program, and lumap never fetches one.
fn local_file(address: &str) -> Option<PathBuf> {
    let (scheme, rest) = address.split_once("://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let here = host.is_empty() || host.eq_ignore_ascii_case("localhost");
    if !scheme.eq_ignore_ascii_case("file") || !here {
        return None;
    }
    let path = unescape(path);
    (!path.contains('\0')).then(|| path.into())
}

/// `%20` and the like as the bytes they stand for. A `%` that begins no such pair stays.
fn unescape(text: &str) -> String {
    let hex = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        rest = after;
        if let (b'%', [high, low, beyond @ ..]) = (first, after) {
            if let (Some(high), Some(low)) = (hex(*high), hex(*low)) {
                bytes.push(high * 16 + low);
                rest = beyond;
                continue;
            }
        }
        bytes.push(*first);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What the reader printed: a line `F <path>` or `U <file address>` for each file, or `P` once the
/// picture is saved.
#[cfg_attr(
    not(any(test, target_os = "windows", target_os = "macos")),
    allow(dead_code, reason = "only the Windows and Mac readers print this")
)]
fn parse(printed: &str, saved: PathBuf) -> Result<Copied, String> {
    let files: Vec<PathBuf> = printed
        .lines()
        .map(str::trim_end)
        .filter_map(|line| match line.strip_prefix("U ") {
            Some(address) => local_file(address),
            None => line.strip_prefix("F ").map(PathBuf::from),
        })
        .collect();
    if !files.is_empty() {
        return Ok(Copied::Files(files));
    }
    match printed.trim() {
        "P" => Ok(Copied::Picture(saved)),
        "N" => Err(NOTHING.into()),
        addresses if addresses.starts_with("U ") => Err(ELSEWHERE.into()),
        _ => Err(UNREAD.into()),
    }
}

/// Makes the folder `keep` for a pasted picture.
fn make(keep: &Path) -> Result<(), String> {
    std::fs::create_dir_all(keep).map_err(|e| not_kept(keep, &e))
}

/// Said when a pasted picture cannot be written.
fn not_kept(keep: &Path, e: &std::io::Error) -> String {
    format!(
        "lumap could not keep the pasted picture in {}: {e}",
        keep.display()
    )
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn system_read(keep: &Path) -> Result<Copied, String> {
    linux::read(keep)
}

/// Copied files win over a picture, as on Windows. Each item's address is asked for the path it
/// stands for: Finder copies some files as a number, not a name. A picture may be there as TIFF
/// only (a screenshot from Preview), so that is made a PNG.
#[cfg(target_os = "macos")]
fn system_read(keep: &Path) -> Result<Copied, String> {
    /// The path goes in through the environment, so nothing in it is ever run.
    const READ: &str = r"ObjC.import('AppKit');
function run() {
  const board = $.NSPasteboard.generalPasteboard;
  const files = [];
  for (const item of board.pasteboardItems.js || []) {
    const address = item.stringForType('public.file-url');
    if (address.isNil()) continue;
    const named = $.NSURL.URLWithString(address).filePathURL;
    files.push('U ' + (named.isNil() ? address : named.absoluteString).js);
  }
  if (files.length) return files.join('\n');
  let picture = board.dataForType('public.png');
  if (picture.isNil()) {
    const tiff = board.dataForType('public.tiff');
    if (tiff.isNil()) return 'N';
    const png = 4;
    picture = $.NSBitmapImageRep.imageRepWithData(tiff).representationUsingTypeProperties(png, $({}));
  }
  const keep = $.NSProcessInfo.processInfo.environment.objectForKey('LUMAP_PASTE');
  return picture.writeToFileAtomically(keep, true) ? 'P' : 'not written';
}";
    run_script("osascript", &["-l", "JavaScript", "-e", READ], keep)
}

/// Copied files win over a picture: a program that copies a file may add a picture of it.
#[cfg(target_os = "windows")]
fn system_read(keep: &Path) -> Result<Copied, String> {
    /// The path goes in through the environment, so nothing in it is ever run.
    const READ: &str = "\
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$files = [System.Windows.Forms.Clipboard]::GetFileDropList()
if ($files.Count -gt 0) { foreach ($f in $files) { 'F ' + $f }; exit }
$picture = [System.Windows.Forms.Clipboard]::GetImage()
if ($picture) { $picture.Save($env:LUMAP_PASTE, [System.Drawing.Imaging.ImageFormat]::Png); 'P'; exit }
'N'";
    run_script(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-STA", "-Command", READ],
        keep,
    )
}

/// Runs the system's own reader. It saves a picture where `LUMAP_PASTE` says, and prints what
/// [`parse`] reads.
#[cfg(any(target_os = "windows", target_os = "macos"))]
fn run_script(program: &str, args: &[&str], keep: &Path) -> Result<Copied, String> {
    make(keep)?;
    let saved = free_name(keep);
    let mut cmd = super::background(program);
    cmd.args(args)
        .env("LUMAP_PASTE", &saved)
        .stdin(std::process::Stdio::null());
    let out =
        super::run_with_timeout(&mut cmd, std::time::Duration::from_secs(10)).map_err(|e| {
            log::warn!("the copied picture could not be read: {e}");
            UNREAD.to_string()
        })?;
    if !out.status.success() {
        log::warn!(
            "the copied picture could not be read: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    parse(&String::from_utf8_lossy(&out.stdout), saved)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn what_the_reader_prints_is_files_a_picture_or_nothing() {
        let saved = PathBuf::from("pasted.png");
        assert_eq!(
            parse("F C:\\a b.jpg\r\nF C:\\F é.png\r\n", saved.clone()),
            Ok(Copied::Files(vec![
                "C:\\a b.jpg".into(),
                "C:\\F é.png".into()
            ]))
        );
        assert_eq!(
            parse("P\r\n", saved.clone()),
            Ok(Copied::Picture(saved.clone()))
        );
        assert_eq!(parse("N\r\n", saved.clone()), Err(NOTHING.into()));
        assert_eq!(parse("", saved), Err(UNREAD.into()));
    }

    #[test]
    fn an_address_is_only_ever_a_file_on_this_computer() {
        let path = |address: &str| local_file(address).map(|p| p.to_string_lossy().into_owned());
        for (address, file) in [
            ("file:///home/me/a.png", "/home/me/a.png"),
            ("FILE://LocalHost/home/me/a.png", "/home/me/a.png"),
            (
                "file:///my%20photos/caf%C3%A9%23%31.jpg",
                "/my photos/café#1.jpg",
            ),
            ("file:///my photos/café.jpg", "/my photos/café.jpg"),
            ("file:///100%25.png", "/100%.png"),
            // Not a pair of hex digits: a program that forgot to escape its `%`.
            ("file:///100%/a%zz%4", "/100%/a%zz%4"),
        ] {
            assert_eq!(path(address).as_deref(), Some(file), "{address}");
        }
        for address in [
            "https://example.com/a.png",
            "smb://nas/films/a.mp4",
            "file://nas/films/a.mp4",
            "file://localhost.example.com/a.png",
            "file://",
            "file:///a%00.png",
            "/home/me/a.png",
            "",
        ] {
            assert_eq!(path(address), None, "{address}");
        }
    }

    #[test]
    fn the_macs_reader_prints_addresses() {
        let read = |printed: &str| parse(printed, "pasted.png".into());
        assert_eq!(
            read("U file:///Users/me/a%20b.jpg\nU file:///Users/me/c.mp4\n"),
            Ok(Copied::Files(vec![
                "/Users/me/a b.jpg".into(),
                "/Users/me/c.mp4".into()
            ]))
        );
        assert_eq!(read("U file://nas/c.mp4\n"), Err(ELSEWHERE.into()));
        assert_eq!(read("not written\n"), Err(UNREAD.into()));
    }

    #[test]
    fn a_second_picture_never_writes_over_the_first() {
        let dir = tempfile::tempdir().unwrap();
        assert!(free_name(dir.path()).ends_with("pasted.png"));
        std::fs::write(dir.path().join("pasted.png"), b"one").unwrap();
        assert!(free_name(dir.path()).ends_with("pasted-2.png"));
    }

    #[test]
    fn it_is_read_on_a_thread_and_the_answer_comes_later() {
        let copied = Arc::new(FakeClipboard::default());
        let ask = || read_aside(Arc::clone(&copied) as Arc<dyn Clipboard>, PathBuf::new());
        assert_eq!(ask().recv().unwrap(), Err(NOTHING.into()));
        let photo = Copied::Picture("a.png".into());
        copied.copy(Some(photo.clone()));
        assert_eq!(ask().recv().unwrap(), Ok(photo));
    }
}
