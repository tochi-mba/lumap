//! Put back: the scans Remove unused scans moved away (see `scan::unused_removed`), listed with
//! their size and when they were removed, and moved back whole into the show's scan folder.
//!
//! A marker is a file anybody may have edited, so it only ever gives a scan's name, never a
//! place: a scan is moved from its own folder in `.lumap-removed` to the scan folder it was found
//! in, wherever the show lies now, and nowhere else. The path the marker keeps is not used.
//! Putting back is one rename on the same disk: it needs no room, and when it fails nothing has
//! changed. It never writes over a scan and never deletes one. Only lumap's own marker goes, and
//! its folder when nothing else is in it.

use super::unused::{linked, measure, size_words, NOT_SAVED, SCANNING, SHOW_RUNNING};
use super::unused_removed::{
    inside_removed, marked_at, removed_folder, safe_name, EARLIEST, MARKER,
};
use super::{folders, scan_root};
use crate::state::Editor;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Whether a removed scan can go back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Back {
    /// Under its own name.
    AsItWas,
    /// A scan of that name is there now: it can go back under this one.
    Renamed(String),
    /// Not at all, and why, as part of a sentence.
    No(String),
}

/// A scan Remove unused scans moved away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// Its folder in `.lumap-removed` (the marker and the scan).
    pub hold: PathBuf,
    /// The scan's name.
    pub name: String,
    /// Every byte in it.
    pub bytes: u64,
    /// When it was moved away, in seconds since 1970, as its marker says.
    pub moved_at: u64,
    /// Whether it can go back.
    pub back: Back,
}

impl Removed {
    /// One line for a person: `left.take-1a2b (340 MB, removed 3 days ago)`.
    #[must_use]
    pub fn line(&self, now: u64) -> String {
        let when = if self.moved_at < EARLIEST || self.moved_at > now {
            "removed on a day lumap cannot tell".to_string()
        } else {
            match (now - self.moved_at) / 86_400 {
                0 => "removed today".to_string(),
                1 => "removed yesterday".to_string(),
                n => format!("removed {n} days ago"),
            }
        };
        format!("{} ({}, {when})", self.name, size_words(self.bytes))
    }
}

/// The scans in a show's `.lumap-removed` folder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Away {
    /// The scans, the last removed first.
    pub scans: Vec<Removed>,
    /// Folders in there that lumap cannot tell are scans it moved. They are left alone.
    pub unknown: Vec<PathBuf>,
}

/// What was put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutBack {
    /// The name it had.
    pub name: String,
    /// Where it is now.
    pub folder: PathBuf,
    /// The open show names it, so it is in use again.
    pub in_use: bool,
}

impl PutBack {
    /// The sentence that says what happened.
    #[must_use]
    pub fn said(&self) -> String {
        let now = self.folder.file_name().unwrap_or_default();
        let mut out = format!("Put {} back in the show's scan folder", self.name);
        if now.to_string_lossy() != self.name {
            let _ = write!(out, " as {}", now.to_string_lossy());
        }
        out.push_str(if self.in_use {
            ". The show uses it again."
        } else {
            ". No projector of this show uses it now, so it is on the list of unused scans again."
        });
        out
    }
}

/// True when something stands where a scan called `name` would go. An older scan a stopped swap
/// set aside (`<name>.going`) counts: `folders::mend_swap` removes it once `name` is there.
fn taken(root: &Path, name: &str) -> bool {
    let to = root.join(name);
    to.symlink_metadata().is_ok() || folders::beside(&to, ".going").symlink_metadata().is_ok()
}

/// A name nothing in `root` has, for the scan `name` of the same projector.
fn free_name(root: &Path, name: &str) -> Option<String> {
    let projector = folders::take_of(name).unwrap_or(name);
    (1..1000)
        .map(|n| match n {
            1 => format!("{projector}{}back", folders::TAKE),
            n => format!("{projector}{}back-{n}", folders::TAKE),
        })
        .find(|free| !taken(root, free))
}

/// The scan `name` inside `hold`, when it is a whole scan: `Err` with the reason when not.
fn whole(hold: &Path, name: &str) -> Result<PathBuf, String> {
    let scan = hold.join(name);
    let meta = scan
        .symlink_metadata()
        .map_err(|_| "its folder is no longer there".to_string())?;
    if meta.file_type().is_symlink() {
        return Err("a link stands where the scan was".into());
    }
    if !meta.is_dir() {
        return Err("a file stands where the scan was".into());
    }
    folders::strictly_inside(&scan, hold).map_err(|e| e.to_string())?;
    let list = scan.join("scan.toml").symlink_metadata();
    if !list.is_ok_and(|m| m.is_file()) {
        return Err("part of it is gone: its scan.toml is not there".into());
    }
    Ok(scan)
}

/// The scans Remove unused scans moved away from the show saved at `show`, whatever their age.
/// Changes nothing. An empty list when there are none.
pub fn away(show: &Path) -> Result<Away, String> {
    let show = std::path::absolute(show).map_err(|e| e.to_string())?;
    let root = scan_root(&show);
    let mut found = Away::default();
    match root.symlink_metadata() {
        Err(_) => return Ok(found),
        Ok(meta) if meta.file_type().is_symlink() => return Err(linked(&root)),
        Ok(meta) if !meta.is_dir() => return Ok(found),
        Ok(_) => {}
    }
    let Some(removed) = removed_folder(&root)? else {
        return Ok(found);
    };
    for entry in std::fs::read_dir(&removed).map_err(|e| e.to_string())? {
        let hold = entry.map_err(|e| e.to_string())?.path();
        if !hold.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let marked = marked_at(&hold).filter(|_| inside_removed(&hold, &removed));
        let Some((moved_at, name)) = marked else {
            found.unknown.push(hold);
            continue;
        };
        if hold.join(&name).symlink_metadata().is_err() {
            // Moved back by hand, as lumap once asked for: only its marker is left.
            if !only_the_marker(&hold) {
                found.unknown.push(hold);
            }
            continue;
        }
        let back = match whole(&hold, &name) {
            Err(why) => Back::No(why),
            Ok(_) if !taken(&root, &name) => Back::AsItWas,
            Ok(_) => free_name(&root, &name).map_or_else(
                || Back::No("lumap found no free name for it".into()),
                Back::Renamed,
            ),
        };
        let bytes = measure(&hold.join(&name)).map_or(0, |(bytes, _)| bytes);
        found.scans.push(Removed {
            hold,
            name,
            bytes,
            moved_at,
            back,
        });
    }
    found
        .scans
        .sort_by(|a, b| (b.moved_at, &a.name).cmp(&(a.moved_at, &b.name)));
    found.unknown.sort();
    Ok(found)
}

/// True when nothing but lumap's marker is in `hold`.
fn only_the_marker(hold: &Path) -> bool {
    std::fs::read_dir(hold).is_ok_and(|entries| {
        entries
            .into_iter()
            .all(|e| e.is_ok_and(|e| e.file_name() == MARKER))
    })
}

/// Moves the removed scan in `hold` back into the scan folder of the show saved at `show`, as
/// `called` or, when that is `None`, under its own name. Everything is looked at again first.
/// Refuses when something of that name is there. Returns its name and where it is now.
pub fn put_back_in(
    show: &Path,
    hold: &Path,
    called: Option<&str>,
) -> Result<(String, PathBuf), String> {
    let found = away(show)?;
    let scan = found
        .scans
        .iter()
        .find(|s| s.hold == hold)
        .ok_or("That scan is no longer where lumap put it. Look at the list again.")?;
    let name = called.unwrap_or(&scan.name);
    if !safe_name(name) {
        return Err(format!("{name:?} cannot be the name of a scan."));
    }
    let from =
        whole(hold, &scan.name).map_err(|why| format!("{} was not put back: {why}.", scan.name))?;
    let show = std::path::absolute(show).map_err(|e| e.to_string())?;
    let root = scan_root(&show);
    if taken(&root, name) {
        return Err(format!(
            "{} was not put back: there is a scan called {name} now, and lumap never writes over \
             one. Look at the list again to put it back under another name.",
            scan.name
        ));
    }
    let to = root.join(name);
    std::fs::rename(&from, &to).map_err(|e| {
        format!(
            "{} was not put back: {e}. Nothing was changed. If one of its files is open in \
             another program, close it there and try again. It is still at {}.",
            scan.name,
            from.display()
        )
    })?;
    log::info!(
        "put the removed scan {} back at {}",
        scan.name,
        to.display()
    );
    // The scan is back whatever happens to these: lumap's own marker, and its folder only when
    // nothing else is in it.
    let cleared = std::fs::remove_file(hold.join(MARKER)).and_then(|()| std::fs::remove_dir(hold));
    if let Err(e) = cleared {
        log::info!("{} stays: {e}", hold.display());
    }
    Ok((scan.name.clone(), to))
}

/// The removed scans of the show open in `editor` (see [`away`]). None for a show never saved.
pub fn away_of(editor: &Editor) -> Result<Away, String> {
    editor
        .path
        .as_deref()
        .map_or_else(|| Ok(Away::default()), away)
}

/// Puts the removed scan in `hold` back for the show open in `editor` (see [`put_back_in`]),
/// and loads it at once when a projector names it. Refused during a show and while a scan runs
/// (`scanning`, or a pattern is up), which may be making a folder of that name.
pub fn put_back(
    editor: &mut Editor,
    scanning: bool,
    hold: &Path,
    called: Option<&str>,
) -> Result<PutBack, String> {
    if editor.show_mode {
        return Err(SHOW_RUNNING.into());
    }
    if scanning || (editor.scan_pattern.is_some() && !editor.tool_stage_active()) {
        return Err(SCANNING.into());
    }
    let show = editor.path.clone().ok_or(NOT_SAVED)?;
    let (name, folder) = put_back_in(&show, hold, called)?;
    let base = editor.base_dir();
    let in_use = editor
        .project
        .outputs
        .iter()
        .filter_map(|o| o.scan.as_deref())
        .any(|s| folders::holds(&folder, &lumap_sources::resolve(s, &base)));
    if in_use {
        editor.scans.look_again();
        editor.scans.sync(&editor.project, &base);
    }
    Ok(PutBack {
        name,
        folder,
        in_use,
    })
}
