//! What was copied, on Linux: asked of `wl-paste` on a Wayland desktop and of `xclip` on an X11
//! one. Neither comes with every system, so a missing one is named.

use super::{free_name, local_file, make, not_kept, Copied, ELSEWHERE, NOTHING, UNREAD};
use std::io::{Cursor, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{sync_channel, Receiver};
use std::time::{Duration, Instant};

const NO_WL_PASTE: &str = "To paste here, lumap needs the free program wl-paste. Install the \
     package wl-clipboard, or drag the file onto a surface.";
const NO_XCLIP: &str = "To paste here, lumap needs the free program xclip. Install the package \
     xclip, or drag the file onto a surface.";
const TOO_BIG: &str =
    "What you copied is too big to paste. Save it as a file and drag that onto a surface.";
const OTHER_KIND: &str = "lumap cannot paste this kind of picture. Save it as PNG or JPEG and \
     drag that onto a surface.";

/// What the helpers say when nothing was copied. They end the same way when they fail.
const EMPTY: [&str; 3] = ["Nothing is copied", "No selection", "not available"];

const FILES: &str = "text/uri-list";
const PICTURE: &str = "image/png";

/// The most a list of kinds or of files may take: thousands of files, and a drop takes 20.
const MOST_LISTED: u64 = 4 * 1024 * 1024;
/// The most a copied picture may take: a byte for each pixel of the biggest photo lumap opens.
/// How many pixels it has is checked where dropped files are.
const MOST_PICTURE: u64 = crate::sequence::MAX_PHOTO_PIXELS;
/// The most a helper may say of what went wrong: as much as a pipe holds.
const MOST_SAID: u64 = 64 * 1024;
/// How long a helper may take, until it has ended. The program the picture was copied from has to answer it, and may
/// hang. Chosen, not measured.
const PATIENCE: Duration = Duration::from_secs(10);

/// How a helper ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ran {
    /// Well, with this printed.
    Printed(Vec<u8>),
    /// Badly, with this said.
    Failed(String),
    /// Stopped: it printed more than it may.
    TooBig,
    /// It is not on this computer.
    Missing,
}

/// Runs a program with arguments and a limit on what it prints: [`run`], or a test's stand-in.
type Run<'a> = &'a dyn Fn(&str, &[&str], u64) -> Ran;

/// A program that prints what was copied.
struct Helper {
    program: &'static str,
    /// The arguments that list the kinds it was copied as, one a line.
    kinds: &'static [&'static str],
    /// The arguments that print one kind, whose name follows them.
    one: &'static [&'static str],
    missing: &'static str,
}

const WL_PASTE: Helper = Helper {
    program: "wl-paste",
    kinds: &["--list-types"],
    one: &["--no-newline", "--type"],
    missing: NO_WL_PASTE,
};

const XCLIP: Helper = Helper {
    program: "xclip",
    kinds: &["-selection", "clipboard", "-o", "-t", "TARGETS"],
    one: &["-selection", "clipboard", "-o", "-t"],
    missing: NO_XCLIP,
};

impl Helper {
    fn ask(&self, run: Run<'_>, args: &[&str], most: u64) -> Result<Vec<u8>, String> {
        match run(self.program, args, most) {
            Ran::Printed(printed) => Ok(printed),
            Ran::Missing => Err(self.missing.into()),
            Ran::TooBig => Err(TOO_BIG.into()),
            Ran::Failed(why) if EMPTY.iter().any(|said| why.contains(said)) => Err(NOTHING.into()),
            Ran::Failed(why) => {
                log::warn!("{} could not read what was copied: {why}", self.program);
                Err(UNREAD.into())
            }
        }
    }

    fn one(&self, run: Run<'_>, kind: &str, most: u64) -> Result<Vec<u8>, String> {
        self.ask(run, &[self.one, &[kind]].concat(), most)
    }
}

/// What was copied, from this desktop's helper.
pub(super) fn read(keep: &Path) -> Result<Copied, String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty());
    read_with(&run, if wayland { &WL_PASTE } else { &XCLIP }, keep)
}

/// Copied files win over a picture, as on Windows.
fn read_with(run: Run<'_>, helper: &Helper, keep: &Path) -> Result<Copied, String> {
    let kinds = helper.ask(run, helper.kinds, MOST_LISTED)?;
    let kinds = String::from_utf8_lossy(&kinds);
    let has = |kind: &str| kinds.lines().any(|line| line.trim() == kind);
    let mut why = NOTHING;
    if has(FILES) {
        let list = helper.one(run, FILES, MOST_LISTED)?;
        let files = local_files(&String::from_utf8_lossy(&list));
        if !files.is_empty() {
            return Ok(Copied::Files(files));
        }
        why = ELSEWHERE;
    }
    if has(PICTURE) {
        return keep_picture(&helper.one(run, PICTURE, MOST_PICTURE)?, keep);
    }
    if kinds.lines().any(|line| line.starts_with("image/")) {
        why = OTHER_KIND;
    }
    Err(why.into())
}

/// The files on this computer in a `text/uri-list`: an address a line, `#` before a comment.
fn local_files(list: &str) -> Vec<PathBuf> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(local_file)
        .collect()
}

/// Writes a copied picture into the folder `keep`, once it proves to be a PNG.
fn keep_picture(png: &[u8], keep: &Path) -> Result<Copied, String> {
    let picture = image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png);
    if let Err(e) = picture.into_dimensions() {
        log::warn!("the copied picture is not a PNG: {e}");
        return Err(UNREAD.into());
    }
    make(keep)?;
    let path = free_name(keep);
    std::fs::File::create_new(&path)
        .and_then(|mut file| {
            file.write_all(png).inspect_err(|_| {
                // Half a picture is of no use to anyone.
                let _ = std::fs::remove_file(&path);
            })
        })
        .map_err(|e| not_kept(keep, &e))?;
    Ok(Copied::Picture(path))
}

/// Runs `program` without a shell and reads what it prints, up to `most` bytes.
fn run(program: &str, args: &[&str], most: u64) -> Ran {
    let started = crate::live_input::background(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ran::Missing,
        Err(e) => return Ran::Failed(e.to_string()),
    };
    let ends = Instant::now() + PATIENCE;
    let left = || ends.saturating_duration_since(Instant::now());
    let late = || Ran::Failed("it did not answer in time".into());
    let out = read_apart(child.stdout.take(), most + 1);
    let err = read_apart(child.stderr.take(), MOST_SAID);
    let printed = match out.recv_timeout(left()) {
        Ok(Ok(printed)) if printed.len() as u64 <= most => Ok(printed),
        Ok(Ok(_)) => Err(Ran::TooBig),
        Ok(Err(e)) => Err(Ran::Failed(e.to_string())),
        Err(_) => Err(late()),
    };
    // It may close what it prints to and still not end.
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if printed.is_ok() && !left().is_zero() => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    match (printed, status) {
        (Err(why), _) => why,
        (Ok(_), None) => late(),
        (Ok(printed), Some(status)) if status.success() => Ran::Printed(printed),
        (Ok(_), Some(_)) => Ran::Failed(match err.recv_timeout(left()) {
            Ok(Ok(said)) => String::from_utf8_lossy(&said).trim().to_string(),
            _ => String::new(),
        }),
    }
}

/// Reads up to `most` bytes of `pipe` on a thread, so that waiting for them can end. The thread is
/// never joined: wl-paste has a child of its own that may hold the pipe after it is stopped.
fn read_apart(
    pipe: Option<impl Read + Send + 'static>,
    most: u64,
) -> Receiver<std::io::Result<Vec<u8>>> {
    let (tell, told) = sync_channel(1);
    if let Some(pipe) = pipe {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = pipe.take(most).read_to_end(&mut bytes);
            let _ = tell.send(read.map(|_| bytes));
        });
    }
    told
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Copied as `kinds`, each with what the helper prints for it. Nothing real is run.
    fn copied(helper: &Helper, kinds: &[(&str, Ran)], keep: &Path) -> Result<Copied, String> {
        let run = |program: &str, args: &[&str], _most: u64| {
            assert_eq!(program, helper.program);
            if args == helper.kinds {
                let names: Vec<&str> = kinds.iter().map(|(kind, _)| *kind).collect();
                return Ran::Printed(names.join("\n").into_bytes());
            }
            let (kind, before) = args.split_last().unwrap();
            assert_eq!(before, helper.one);
            let (_, ran) = kinds.iter().find(|(name, _)| name == kind).unwrap();
            ran.clone()
        };
        read_with(&run, helper, keep)
    }

    fn printed(text: &str) -> Ran {
        Ran::Printed(text.into())
    }

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(4, 3, image::Rgba([90, 60, 30, 255]))
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn copied_files_win_over_a_picture_on_linux() {
        let dir = tempfile::tempdir().unwrap();
        let keep = dir.path().join("pasted");
        let list = "# two files\r\nfile:///home/me/my%20photo.jpg\r\nhttps://example.com/a.png\r\n\
                    file:///home/me/caf%C3%A9.mp4\r\n";
        for helper in [&WL_PASTE, &XCLIP] {
            let kinds = [
                ("TARGETS", printed("")),
                (PICTURE, Ran::Printed(png())),
                (FILES, printed(list)),
            ];
            assert_eq!(
                copied(helper, &kinds, &keep),
                Ok(Copied::Files(vec![
                    "/home/me/my photo.jpg".into(),
                    "/home/me/café.mp4".into()
                ]))
            );
        }
        assert!(!keep.exists(), "no picture was kept");
    }

    #[test]
    fn a_copied_picture_is_kept_as_it_came() {
        let dir = tempfile::tempdir().unwrap();
        let keep = dir.path().join("pasted");
        // A browser may add the picture's web address: it is not fetched, the picture is taken.
        let kinds = [
            (FILES, printed("https://example.com/a.png\r\n")),
            (PICTURE, Ran::Printed(png())),
        ];
        for name in ["pasted.png", "pasted-2.png"] {
            let path = keep.join(name);
            assert_eq!(
                copied(&WL_PASTE, &kinds, &keep),
                Ok(Copied::Picture(path.clone()))
            );
            assert_eq!(std::fs::read(path).unwrap(), png());
        }
    }

    #[test]
    fn what_cannot_be_pasted_says_why_and_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let keep = dir.path().join("pasted");
        let picture = |ran: Ran| vec![(PICTURE, ran)];
        for (kinds, why) in [
            (vec![("text/plain", printed("hello"))], NOTHING),
            (vec![], NOTHING),
            (vec![(FILES, printed("smb://nas/film.mp4\r\n"))], ELSEWHERE),
            (vec![("image/webp", printed("RIFF"))], OTHER_KIND),
            (picture(printed("<html>")), UNREAD),
            (picture(Ran::TooBig), TOO_BIG),
            (picture(Ran::Failed(String::new())), UNREAD),
        ] {
            assert_eq!(copied(&XCLIP, &kinds, &keep), Err(why.into()), "{kinds:?}");
        }
        assert!(!keep.exists());
    }

    #[test]
    fn a_missing_helper_is_named_and_an_empty_clipboard_is_no_fault() {
        let asked = RefCell::new(Vec::new());
        let ends = |helper: &Helper, ran: Ran| {
            let run = |program: &str, _: &[&str], _: u64| {
                asked.borrow_mut().push(program.to_string());
                ran.clone()
            };
            read_with(&run, helper, Path::new("unused")).unwrap_err()
        };
        let said = |why: &str| Ran::Failed(why.into());
        assert!(ends(&WL_PASTE, Ran::Missing).contains("wl-clipboard"));
        assert!(ends(&XCLIP, Ran::Missing).contains("xclip"));
        assert_eq!(ends(&WL_PASTE, said("Nothing is copied")), NOTHING);
        let none = "Error: target TARGETS not available";
        assert_eq!(ends(&XCLIP, said(none)), NOTHING);
        assert_eq!(
            ends(&XCLIP, said("Error: Can't open display: (null)")),
            UNREAD
        );
        // The first answer decides: nothing more is asked.
        assert_eq!(
            *asked.borrow(),
            ["wl-paste", "xclip", "wl-paste", "xclip", "xclip"]
        );
    }

    /// The program run is this test itself, listing its tests: never a real helper.
    #[test]
    fn a_helper_is_run_up_to_its_limit() {
        assert_eq!(run("lumap-no-such-helper", &[], 10), Ran::Missing);
        let exe = std::env::current_exe().unwrap();
        let exe = exe.to_str().unwrap();
        let Ran::Printed(list) = run(exe, &["--list"], MOST_LISTED) else {
            panic!("the list was not read");
        };
        assert!(String::from_utf8_lossy(&list).contains("a_helper_is_run_up_to_its_limit"));
        assert_eq!(run(exe, &["--list"], 10), Ran::TooBig);
        assert!(matches!(
            run(exe, &["--no-such-option"], MOST_LISTED),
            Ran::Failed(why) if !why.is_empty()
        ));
    }
}
