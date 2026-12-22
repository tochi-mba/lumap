//! A scan that keeps its photos, and one that is read again from them (see `scan::tape`).
//!
//! While it runs, every photo is handed to the writer (`scan::tape_writer`) as it was taken,
//! with what the projector showed and what was done to it. The scan notes which photo it read
//! each pattern from, so reading them again gives the same readings, bit for bit, as long as
//! lumap reads photos the same way; and better ones once it reads them better.

use super::workers::{landed, read, save_whole, Reading};
use super::{Kind, Phase, Purpose, ScanSession};
use crate::scan::tape::{self, End, Head, Photo, Tape};
use crate::scan::tape_writer::{Disk, Shared, Writer};
use crate::scan::{folders, reorient, ScanData, Way};
use crate::state::Editor;
use lumap_vision::graycode::{Decoder, GrayCode, PatternFrame};
use lumap_vision::{Gray, Rgba};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Said when the camera's picture is set upright in a way the photos cannot be turned to.
const TURNED: &str = "The camera has been turned since these photos were taken, and they do not \
     show all of what it sees now. Scan again.";

/// Said when photos are read again during a show.
pub const SHOW_RUNNING: &str = "Leave show mode to read a scan again: it can move surfaces.";

/// The photos of the scan that runs.
#[derive(Default)]
pub(super) struct Taping {
    /// The person asked for them to be kept.
    on: bool,
    /// Where they are written.
    pub(super) disk: Disk,
    /// Those of the projector being photographed, and the folder its scan is written in.
    now: Option<(Writer, PathBuf)>,
    /// The round the projector being photographed is in, from 1.
    round: u32,
    /// The last photo of each pattern in this round.
    last: Vec<(PatternFrame, String)>,
    /// The photo each pattern is read from.
    read: Vec<(PatternFrame, String)>,
    /// What became of each projector's photos.
    told: Vec<(String, Arc<Shared>)>,
    /// This scan is read from photos kept before: it has no projector and no camera.
    again: bool,
}

/// Puts `file` as the one for `pattern`.
fn put(files: &mut Vec<(PatternFrame, String)>, pattern: PatternFrame, file: String) {
    files.retain(|(p, _)| *p != pattern);
    files.push((pattern, file));
}

/// A projector's photos on their way from the scan to the thread that reads it.
pub(super) struct Taken {
    writer: Writer,
    end: End,
}

impl Taken {
    /// When the photos were done, in seconds since 1970.
    pub(super) fn when(&self) -> u64 {
        self.end.taken
    }

    /// Ends the list, with whether the scan was laid over the one before. Waits for the disk.
    pub(super) fn keep(mut self, merged: bool) {
        self.end.merged = merged;
        self.writer.finish(self.end);
    }

    /// Removes the photos of a scan that was not read. Waits for the disk.
    pub(super) fn discard(self) {
        self.writer.discard();
    }
}

/// How keeping the photos of the projector being scanned goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keeping {
    /// Photos on the disk.
    pub photos: usize,
    /// What they take there.
    pub bytes: u64,
    /// Why they are not kept after all, in words.
    pub lost: Option<String>,
}

impl ScanSession {
    /// Keeps the photos this scan is read from beside it, to be read again later (see
    /// `scan::tape`). A drift check and a walkaround spot keep none.
    #[must_use]
    pub fn keeping_photos(mut self, on: bool) -> Self {
        self.taping.on = on;
        self
    }

    /// How keeping the photos goes, for a scan that was asked to: of the projector being
    /// photographed, or the last one.
    pub fn photos_kept(&self) -> Option<Keeping> {
        let (_, shared) = self.taping.told.last()?;
        let (photos, bytes) = shared.written();
        Some(Keeping {
            photos,
            bytes,
            lost: shared.lost(),
        })
    }

    /// Whether this scan can have photos kept: a drift check and a walkaround spot have none.
    fn has_photos(&self) -> bool {
        self.taping.on && self.kind != Kind::Drift && self.purpose == Purpose::Room
    }

    /// Whether every photo is kept, from before the first is taken: false once they were given
    /// up for the last projector and every one before it.
    pub fn keeps_every_photo(&self) -> bool {
        let more = self.current + 1 < self.projectors.len();
        let told = &self.taping.told;
        self.has_photos()
            && (more || told.is_empty() || told.iter().any(|(_, s)| s.lost().is_none()))
    }

    /// Whether this is a reading of photos kept before, with no projector and no camera.
    pub fn rereading(&self) -> bool {
        self.taping.again
    }

    /// The projector `id` is photographed from white: its first round, or one more.
    pub(super) fn tape_round(&mut self, id: &str, size: (u32, u32)) {
        self.taping.last.clear();
        self.taping.read.clear();
        if self.taping.now.is_some() {
            self.taping.round += 1;
            return;
        }
        if !self.has_photos() {
            return;
        }
        let Some(home) = folders::folder_of(&self.root, id) else {
            return;
        };
        let folder = self.write_beside(&home);
        let (view, raw_size) = self.upright;
        let head = Head {
            raw_size,
            view,
            ..Head::new(id, size, &self.camera)
        };
        let disk = self.taping.disk.clone();
        let writer = Writer::start(folder.clone(), self.root.clone(), head, disk);
        self.taping.told.push((id.to_string(), writer.shared()));
        self.taping.now = Some((writer, folder));
        self.taping.round = 1;
    }

    /// Whether photos of the projector being scanned are kept already, from a round before.
    pub(super) fn tape_running(&self) -> bool {
        self.taping.now.is_some()
    }

    /// Hands a photo of `pattern` to the disk.
    pub(super) fn tape_photo(&mut self, pattern: PatternFrame, pixels: &Arc<Rgba>, now: Instant) {
        if self.taping.now.is_none() {
            return;
        }
        let after = self.story.verify.closing_wb.is_some();
        let (dx, dy) = self.story.verify.camera_shift;
        let (settings, auto) = self.camera_set.values();
        let photo = Photo {
            file: String::new(),
            pattern: tape::word(pattern),
            round: self.taping.round,
            light: self.dimming.level(),
            shown_ms: u64::try_from(now.duration_since(self.shown_at).as_millis())
                .unwrap_or(u64::MAX >> 1),
            frames: self.collected.len(),
            moved: [dx, dy],
            after,
            auto,
            settings,
        };
        let Some((writer, _)) = &mut self.taping.now else {
            return;
        };
        let file = writer.photo(pixels, photo);
        if !after {
            put(&mut self.taping.last, pattern, file);
        }
    }

    /// The scan reads `pattern` from the last photo of it.
    pub(super) fn tape_read(&mut self, pattern: PatternFrame) {
        let last = self.taping.last.iter().find(|(p, _)| *p == pattern);
        if let Some((_, file)) = last.cloned() {
            put(&mut self.taping.read, pattern, file);
        }
    }

    /// This projector's photos, complete, and the folder its scan is written in.
    pub(super) fn tape_taken(&mut self) -> Option<(Taken, PathBuf)> {
        let (writer, folder) = self.taping.now.take()?;
        let code = self.code.as_ref();
        let read = code.map_or(&[][..], GrayCode::frames).iter();
        let read = read
            .filter_map(|p| self.taping.read.iter().find(|(q, _)| q == p))
            .map(|(_, file)| file.clone())
            .collect();
        let taken = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let end = End {
            photos: 0,
            taken,
            careful: self.careful,
            merged: false,
            read,
        };
        Some((Taken { writer, end }, folder))
    }

    /// The projector being photographed is given up: its photos go.
    pub(super) fn tape_gone(&mut self) {
        self.taping.now = None;
    }

    /// Says which projectors' photos were not kept, and why, beside the scan's result.
    pub(super) fn note_lost_photos(&mut self) {
        let lost: Vec<(String, String)> = self
            .taping
            .told
            .iter()
            .filter_map(|(id, shared)| Some((id.clone(), shared.lost()?)))
            .collect();
        for (id, why) in lost {
            self.note_of(&id, why);
        }
    }

    /// Reads the photos kept with projector `id`'s scan again: a new scan, made without the
    /// projector and the camera, that is taken in or put away like any other. Refused in words
    /// when there are none, they are damaged, the projector has another size now, or a show runs.
    pub fn read_again(editor: &Editor, id: &str, now: Instant) -> Result<Self, String> {
        if editor.show_mode {
            return Err(SHOW_RUNNING.into());
        }
        let output = editor
            .project
            .output(id)
            .ok_or_else(|| format!("There is no projector called {id} in this show."))?;
        let scan = tape::scan_of(&editor.project, &editor.base_dir(), id)
            .ok_or_else(|| tape::NONE.to_string())?;
        let tape = Tape::open(&scan)?;
        let (w, h) = tape.head.projector_size;
        if (output.width, output.height) != (w, h) {
            return Err(format!(
                "{id} was {w}x{h} when these photos were taken and is {}x{} now, so they do not \
                 fit it. Set it back, or scan again.",
                output.width, output.height
            ));
        }
        let root = editor.scan_root();
        let home = folders::folder_of(&root, id).ok_or_else(|| folders::odd_id(id))?;
        let camera = tape.head.camera.clone();
        let ids = [id.to_string()];
        let mut session = Self::start(Kind::Full, editor, &ids, &camera, root, now);
        session.taping.again = true;
        session.phase = Phase::Decoding;
        let folder = session.write_beside(&home);
        let leave = Some((folder.clone(), session.root.clone()));
        let earlier = editor.scans.get(id).or_else(|| editor.scans.as_taken(id));
        let id = id.to_string();
        let (tx, rx) = channel();
        session.workers.push(rx);
        std::thread::spawn(move || {
            let result = read_tape(&tape, id, folder, earlier);
            super::workers::hand_back(&tx, result.map(landed), leave);
        });
        Ok(session)
    }
}

/// The pattern photos `tape` was read from, put to a decoder as the scan put them, and the
/// white photo in colour.
fn photos_of(tape: &Tape) -> Result<(Decoder, Rgba), String> {
    let (w, h) = tape.head.projector_size;
    let code = if tape.end.careful {
        lumap_vision::careful::code(w, h)
    } else {
        GrayCode::new(w, h)
    };
    let damaged = || tape::DAMAGED.to_string();
    if code.frames().len() != tape.end.read.len() {
        return Err(damaged());
    }
    let mut decoder: Option<Decoder> = None;
    let mut color = None;
    for (i, (pattern, file)) in code.frames().iter().zip(&tape.end.read).enumerate() {
        let photo = tape.find(file).ok_or_else(damaged)?;
        if photo.pattern != tape::word(*pattern) {
            return Err(damaged());
        }
        let pixels = tape.load(photo)?;
        let [dx, dy] = photo.moved;
        let gray = super::verify::shift_back(&Gray::from_rgba(&pixels), dx, dy);
        let decoder =
            decoder.get_or_insert_with(|| Decoder::new(&code, pixels.width, pixels.height));
        if !decoder.fits(&gray) {
            return Err(damaged());
        }
        decoder.add(i, &gray);
        if *pattern == PatternFrame::White {
            color = Some(super::dimming::shifted_back(&pixels, dx, dy));
        }
    }
    decoder.zip(color).ok_or_else(damaged)
}

/// Reads `tape` into a new scan of `id` in `folder`, beside `earlier`, the scan the show has.
fn read_tape(
    tape: &Tape,
    id: String,
    folder: PathBuf,
    earlier: Option<Arc<ScanData>>,
) -> Result<ScanData, String> {
    let moves = tape.moves()?;
    let (decoder, color) = photos_of(tape)?;
    // Only the photos of the main camera are kept: what others saw is taken over.
    let views = earlier.as_ref().map(|e| e.views.clone());
    let view = earlier.as_ref().map_or(tape.head.view, |e| e.stats.view);
    let mut data = read(Reading {
        id,
        folder,
        camera: tape.head.camera.clone(),
        decoder,
        color: &color,
        upright: (tape.head.view, tape.head.raw_size),
        careful: tape.end.careful,
        earlier: earlier.filter(|_| tape.end.merged),
    })?;
    data.views = views.unwrap_or_default();
    data.stats.taken = tape.end.taken;
    save_whole(&data, &color, false)?;
    // The scan the show has was moved along when the camera was nudged or turned. So is this.
    for step in moves {
        // Moved as it was taken: what was cut off then is still there.
        let way = Way::to(&data, step.view, None).ok_or(TURNED)?;
        let (dx, dy) = way.shift((step.by[0], step.by[1]));
        data = data.shifted(dx, dy)?;
    }
    // It is turned as the camera is now when it is taken in, like any scan.
    if !reorient::can_be_seen_as(&data, view) {
        return Err(TURNED.into());
    }
    keep_with(tape, &data.folder);
    folders::sync_files(&data.folder).map_err(|e| e.to_string())?;
    Ok(data)
}

/// The new scan has the photos too, so it can be read again. Without them it is still a scan.
fn keep_with(tape: &Tape, folder: &Path) {
    if let Err(e) = tape.copy_to(folder) {
        log::warn!(target: "lumap::scan", "the photos were not kept with the new scan: {e}");
        let _ = folders::remove_inside(&folder.join(tape::FOLDER), folder);
    }
}

#[cfg(test)]
#[path = "taping_tests.rs"]
mod tests;
