//! A picture or files that were copied in another program, for Ctrl+V.
//!
//! The window library hands lumap no picture and no copied files, so they are read from the
//! system here: on Windows through a hidden `PowerShell`, which takes a second or two, always on
//! a thread of its own ([`read_aside`]). Elsewhere it says that it cannot.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, Mutex, PoisonError};

/// Said where lumap cannot read what was copied.
pub const ONLY_WINDOWS: &str =
    "Pasting a picture works on Windows only for now. Drag the file onto a surface instead.";

/// Said when what was copied is neither a picture nor files.
pub const NOTHING: &str = "There is no picture or file to paste. Copy one first.";

/// Said when the system would not say what was copied.
pub const UNREAD: &str =
    "lumap could not read what was copied. Copy it again, or drag the file onto a surface.";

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
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
fn free_name(dir: &Path) -> PathBuf {
    std::iter::once("pasted.png".to_string())
        .chain((2..=9999).map(|n| format!("pasted-{n}.png")))
        .map(|name| dir.join(name))
        .find(|path| !path.exists())
        .unwrap_or_else(|| dir.join("pasted.png"))
}

/// What the reader printed: a line `F <path>` for each file, or `P` once the picture is saved.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
fn parse(printed: &str, saved: PathBuf) -> Result<Copied, String> {
    let files: Vec<PathBuf> = printed
        .lines()
        .filter_map(|line| line.trim_end().strip_prefix("F "))
        .map(PathBuf::from)
        .collect();
    if !files.is_empty() {
        return Ok(Copied::Files(files));
    }
    match printed.trim() {
        "P" => Ok(Copied::Picture(saved)),
        "N" => Err(NOTHING.into()),
        _ => Err(UNREAD.into()),
    }
}

#[cfg(not(target_os = "windows"))]
fn system_read(_keep: &Path) -> Result<Copied, String> {
    Err(ONLY_WINDOWS.into())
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
    std::fs::create_dir_all(keep).map_err(|e| {
        format!(
            "lumap could not keep the pasted picture in {}: {e}",
            keep.display()
        )
    })?;
    let saved = free_name(keep);
    let out = super::background("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", READ])
        .env("LUMAP_PASTE", &saved)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| {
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
