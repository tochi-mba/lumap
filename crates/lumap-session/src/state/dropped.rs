//! Files handed to lumap: dragged from a folder, picked in the file dialog or pasted. Which of
//! them lumap can show, and which surface each one goes on.
//!
//! The window says where they were let go ([`Place`]); everything else is decided here, so a
//! drop, *Add media* and a paste do the same thing and say the same thing.

use super::{source_kind_for, Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::project::turns::TURN_SECONDS;
use lumap_core::project::{Output, Project, Source, SourceKind, Surface, Turns};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::words::count;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The most files taken in one go: each photo is kept whole in memory.
pub const MOST: usize = 20;

/// A folder of pictures with this many numbered in a row is a film made of frames, a second or
/// more of it. Fewer are photos: a handful of holiday pictures played as frames would flash.
const FRAMES_FROM: usize = 25;

/// What is said when files are handed over during a live show.
pub const LIVE: &str =
    "The show is live, so nothing on the wall changed. Leave the show to add files.";

/// How far a new surface reaches from the place a file was let go, across the picture.
const HALF_WIDE: f64 = 0.17;

/// Where files were let go.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// Over this surface.
    Surface(String),
    /// Over a projector's picture, between its surfaces, at this normalised point.
    Between {
        /// The projector.
        output: String,
        /// Where.
        at: Vec2,
    },
    /// Nowhere in the picture: what is selected decides, as it does for *Add media*.
    Selected,
}

/// What several files do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Several {
    /// They take turns in one place.
    OneAfterAnother,
    /// Each gets a surface of its own ([`Editor::one_on_each`]).
    OneOnEach,
}

/// Files sorted by what lumap does with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Handed {
    /// Songs, for the music.
    pub songs: Vec<PathBuf>,
    /// Photos, films and folders of frames, for the wall. At most [`MOST`].
    pub media: Vec<PathBuf>,
    /// The name of each file lumap cannot use, and why, in words that follow it.
    pub refused: Vec<(String, String)>,
    /// How many usable files past [`MOST`] were left.
    pub too_many: usize,
}

impl Handed {
    /// Sorts `paths`. Only the start of a file is read here, so a huge one costs nothing.
    #[must_use]
    pub fn sort(paths: &[PathBuf]) -> Self {
        let mut to = Self::default();
        for path in paths {
            if let Some(remote) = lumap_sources::local_path::remote(&path.to_string_lossy()) {
                let why = format!(
                    "is {}. Copy it to this computer first and drop the copy.",
                    remote.what()
                );
                to.refused.push((name(path), why));
            } else if path.is_dir() {
                to.folder(path);
            } else if lumap_sources::audio::is_song(path) {
                to.songs.push(path.clone());
            } else {
                to.file(path);
            }
        }
        to.too_many = to.media.len().saturating_sub(MOST);
        to.media.truncate(MOST);
        to
    }

    fn file(&mut self, path: &Path) {
        match unusable(path) {
            None => self.media.push(path.to_path_buf()),
            Some(why) => self.refused.push((name(path), why)),
        }
    }

    /// A folder is a film made of frames, or stands for the photos and films in it.
    fn folder(&mut self, dir: &Path) {
        let mut inside: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| !p.is_dir() && source_kind_for(p).is_some())
            .collect();
        inside.sort();
        if inside.is_empty() {
            let why = "is a folder with no pictures or films in it.";
            self.refused.push((name(dir), why.into()));
        } else if are_frames(&inside) {
            self.media.push(dir.to_path_buf());
        } else {
            for path in &inside {
                self.file(path);
            }
        }
    }

    /// What was left out and why, as sentences; `None` when nothing was.
    #[must_use]
    pub fn left_out(&self) -> Option<String> {
        const NAMED: usize = 3;
        let mut said: Vec<String> = self
            .refused
            .iter()
            .take(NAMED)
            .map(|(name, why)| format!("\"{name}\" {why}"))
            .collect();
        let more = self.refused.len().saturating_sub(NAMED);
        if more > 0 {
            let was = if more == 1 { "was" } else { "were" };
            said.push(format!("{} {was} left out too.", count(more, "other file")));
        }
        if self.too_many > 0 {
            said.push(format!(
                "lumap took the first {MOST} files and left {}. Add those in another go.",
                self.too_many
            ));
        }
        (!said.is_empty()).then(|| said.join(" "))
    }
}

/// A path's own name, as a folder shows it.
fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into(),
    )
}

/// Why `path` cannot be shown, in words that follow its name; `None` when it can.
fn unusable(path: &Path) -> Option<String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let Some(kind) = source_kind_for(path) else {
        return Some(
            match ext.as_str() {
                "heic" | "heif" | "webp" | "avif" | "tif" | "tiff" | "bmp" | "jxl" | "psd"
                | "raw" | "dng" | "svg" => {
                    "is a kind of picture lumap cannot show. Save it as JPEG or PNG and drop that."
                }
                "toml" | "lumap" => "is a show, not a picture. Choose Open in the menu for it.",
                _ => {
                    "is not a kind of file lumap can show. It shows PNG, JPEG and GIF pictures, \
                     and MP4, MOV, MKV, WebM, AVI, MPEG and WMV films."
                }
            }
            .into(),
        );
    };
    match std::fs::File::open(path).and_then(|f| f.metadata()) {
        Err(_) => {
            return Some(
                "could not be opened. Is it still there, and has it finished downloading?".into(),
            )
        }
        Ok(about) if about.len() == 0 => return Some("is an empty file.".into()),
        Ok(_) => {}
    }
    if !matches!(kind, SourceKind::Image { .. }) {
        return None;
    }
    match lumap_sources::sequence::photo_dimensions(path) {
        Err(_) => Some(
            "does not hold a picture lumap can read. Open it in another program and save it \
             again as JPEG."
                .into(),
        ),
        Ok((w, h)) => {
            lumap_sources::sequence::photo_too_big(w, h).map(|why| format!("was left out. {why}"))
        }
    }
}

/// True for pictures numbered in a row under one name, enough of them to be a film.
fn are_frames(files: &[PathBuf]) -> bool {
    if files.len() < FRAMES_FROM {
        return false;
    }
    let numbered = |path: &PathBuf| {
        let stem = path.file_stem()?.to_string_lossy().into_owned();
        let text = stem.trim_end_matches(|c: char| c.is_ascii_digit());
        let number: u64 = stem[text.len()..].parse().ok()?;
        let still = matches!(source_kind_for(path), Some(SourceKind::Image { .. }));
        still.then(|| (text.to_string(), number))
    };
    let Some(mut all) = files.iter().map(numbered).collect::<Option<Vec<_>>>() else {
        return false;
    };
    all.sort_by_key(|(_, number)| *number);
    all.windows(2)
        .all(|w| w[0].0 == w[1].0 && w[0].1 + 1 == w[1].1)
}

/// The corners of a new surface around `at` on `output`, kept inside its picture. It has the
/// shape of a photo (4 to 3) on the wall, whatever the projector's.
#[must_use]
pub fn around(at: Vec2, output: &Output) -> [Vec2; 4] {
    let shape = f64::from(output.width.max(1)) / f64::from(output.height.max(1));
    let half = Vec2::new(HALF_WIDE, (HALF_WIDE * shape * 0.75).min(0.5));
    let c = Vec2::new(
        at.x.clamp(half.x, 1.0 - half.x),
        at.y.clamp(half.y, 1.0 - half.y),
    );
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, y)| Vec2::new(c.x + x * half.x, c.y + y * half.y))
}

/// Where one piece of content ends up.
#[derive(Debug, Clone)]
enum Goes {
    /// On these surfaces.
    On(Vec<String>),
    /// On a new surface of this projector: this shape, or all of its picture.
    New(String, Option<[Vec2; 4]>),
    /// In the Library, on nothing.
    Library,
}

impl Editor {
    /// Whether files may change the show now, saying why not when a show is live.
    pub fn may_take_files(&mut self) -> bool {
        if self.show_mode {
            self.problem(LIVE);
        }
        !self.show_mode
    }

    /// True for a surface files can go on: one that shows content of its own, and is no light
    /// that lumap keeps on another surface.
    #[must_use]
    pub fn takes_files(&self, surface: &Surface) -> bool {
        !crate::room::whole::is_hidden_strip_source(&self.project, &surface.source)
            && !lumap_core::snow_dome::is_snow_dome_source(&self.project, &surface.source)
    }

    /// The surfaces several files would go on, one each, for [`Several::OneOnEach`]: the one
    /// they were let go on (or the selected ones) first, then the others that show on the same
    /// projector, from left to right.
    #[must_use]
    pub fn one_on_each(&self, place: &Place) -> Vec<String> {
        let mut on = match self.goes(place) {
            Goes::On(ids) => ids,
            Goes::New(..) | Goes::Library => Vec::new(),
        };
        let output = match place {
            Place::Between { output, .. } => Some(output.clone()),
            _ => on
                .first()
                .and_then(|id| self.project.surface(id))
                .map(|s| s.output.clone())
                .or_else(|| self.projector_for_files()),
        };
        let mut others: Vec<&Surface> = self
            .project
            .surfaces
            .iter()
            .filter(|s| Some(&s.output) == output.as_ref() && s.visible)
            .filter(|s| !on.contains(&s.id) && self.takes_files(s))
            .collect();
        others.sort_by(|a, b| a.warp.centre().x.total_cmp(&b.warp.centre().x));
        on.extend(others.into_iter().map(|s| s.id.clone()));
        on
    }

    /// The projector that is selected, or the first.
    fn projector_for_files(&self) -> Option<String> {
        match &self.selection {
            Selection::Output(id) if self.project.output(id).is_some() => Some(id.clone()),
            _ => self.project.outputs.first().map(|o| o.id.clone()),
        }
    }

    fn goes(&self, place: &Place) -> Goes {
        let whole_if_bare = |output: String| {
            if self.project.surfaces_for_output(&output).is_empty() {
                Goes::New(output, None)
            } else {
                Goes::Library
            }
        };
        match place {
            Place::Surface(id) if self.project.surface(id).is_some() => Goes::On(vec![id.clone()]),
            Place::Between { output, at } => match self.project.output(output) {
                Some(o) if !self.project.surfaces_for_output(output).is_empty() => {
                    Goes::New(output.clone(), Some(around(*at, o)))
                }
                Some(_) => Goes::New(output.clone(), None),
                None => Goes::Library,
            },
            Place::Surface(_) | Place::Selected => {
                let mut on = self.selected_surfaces();
                on.retain(|id| {
                    self.project
                        .surface(id)
                        .is_some_and(|s| self.takes_files(s))
                });
                if !on.is_empty() {
                    return Goes::On(on);
                }
                match (&self.selection, self.projector_for_files()) {
                    // A projector that was picked by hand is a place too: all of its picture.
                    (Selection::Output(_), Some(output)) => Goes::New(output, None),
                    (_, Some(output)) => whole_if_bare(output),
                    (_, None) => Goes::Library,
                }
            }
        }
    }

    /// Where files let go at `place` would go, in words that follow what they are: `onto door`.
    #[must_use]
    pub fn would_go(&self, place: &Place) -> String {
        match self.goes(place) {
            Goes::On(ids) => format!("onto {}", ids.join(", ")),
            Goes::New(_, Some(_)) => "onto a new surface here".into(),
            Goes::New(output, None) => format!("over all of {output}"),
            Goes::Library => "into the Library".into(),
        }
    }

    /// The shape of the new surface that a file let go at `at` on projector `output` would make.
    #[must_use]
    pub fn new_surface_at(&self, output: &str, at: Vec2) -> Option<WarpKind> {
        let place = Place::Between {
            output: output.to_string(),
            at,
        };
        match self.goes(&place) {
            Goes::New(_, corners) => Some(warp_of(corners)),
            Goes::On(_) | Goes::Library => None,
        }
    }

    /// The folder pasted pictures are kept in: `pasted` beside the show, or beside lumap's
    /// settings for a show that was never saved.
    #[must_use]
    pub fn pasted_dir(&self) -> PathBuf {
        self.path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| {
                crate::settings::settings_path().and_then(|p| p.parent().map(Path::to_path_buf))
            })
            .unwrap_or_else(std::env::temp_dir)
            .join("pasted")
    }

    /// Puts `files` ([`Handed::media`]) into the show at `place`, as one undo step, and says
    /// where they went. What a surface showed before stays in the Library. Returns how many
    /// files were taken: none during a live show, which says so.
    pub fn put_files(&mut self, files: &[PathBuf], place: &Place, how: Several) -> usize {
        if !self.may_take_files() {
            return 0;
        }
        let content: Vec<(String, SourceKind)> =
            files.iter().filter_map(|f| self.content_of(f)).collect();
        let taken = content.len();
        if taken == 0 {
            return 0;
        }
        let each = how == Several::OneOnEach && taken > 1;
        let places: Vec<Goes> = if each {
            let mut on = self.one_on_each(place).into_iter();
            (0..taken)
                .map(|_| on.next().map_or(Goes::Library, |id| Goes::On(vec![id])))
                .collect()
        } else {
            vec![self.goes(place)]
        };
        let instead = match places.as_slice() {
            [Goes::On(ids)] if ids.len() == 1 => self
                .project
                .surface(&ids[0])
                .map(|s| s.source.clone())
                .filter(|id| self.project.source(id).is_some()),
            _ => None,
        };
        let from = self.sources.time();
        let mut put = Vec::new();
        let mut shown = String::new();
        self.yield_stage_for_content("your files");
        let label = format!("Add {}", count(taken, "file"));
        let ok = self.edit_named(label, |p| {
            let mut ids: Vec<String> = content
                .into_iter()
                .map(|(stem, kind)| add_source(p, &stem, kind))
                .collect();
            if !each && ids.len() > 1 {
                let name = format!("{}-and-{}-more", ids[0], ids.len() - 1);
                let turns = SourceKind::Turns(Turns::new(ids, TURN_SECONDS, from));
                ids = vec![add_source(p, &name, turns)];
            }
            for (id, place) in ids.iter().zip(places) {
                put.extend(put_at(p, id, place));
            }
            shown.clone_from(&ids[0]);
        });
        if !ok {
            return 0;
        }
        if let Some(first) = put.first() {
            self.selection = Selection::Surface {
                id: first.clone(),
                mask: None,
            };
            self.extra_selected = if each { Vec::new() } else { put[1..].to_vec() };
        } else {
            self.selection = Selection::Source(shown.clone());
        }
        self.status = self.where_they_went(taken, each, &shown, &put, instead.as_deref());
        taken
    }

    /// Makes a surface around `at` on projector `output` (over all of a picture that has none
    /// yet) and lets `fill` put content on it, as one undo step named `label`: what a Library
    /// tile let go between surfaces does. `name` starts the surface's id. Selects the surface
    /// and returns its id; `None`, with nothing changed, in a live show (which says so), without
    /// that projector, or when `fill` returns false.
    pub fn put_on_new_surface(
        &mut self,
        label: impl Into<String>,
        name: &str,
        (output, at): (&str, Vec2),
        fill: impl FnOnce(&mut Project, &str) -> bool,
    ) -> Option<String> {
        if !self.may_take_files() {
            return None;
        }
        let warp = self.new_surface_at(output, at)?;
        let mut made = None;
        self.edit_named(label, |p| {
            let before = p.clone();
            let id = super::objects_layout::surface_for(p, name, output, warp);
            if fill(p, &id) {
                made = Some(id);
            } else {
                *p = before;
            }
        });
        let id = made?;
        self.selection = Selection::Surface {
            id: id.clone(),
            mask: None,
        };
        self.extra_selected.clear();
        Some(id)
    }

    /// Where files that were just put in went, and why the wall does not show them when it
    /// does not.
    fn where_they_went(
        &self,
        taken: usize,
        each: bool,
        shown: &str,
        put: &[String],
        instead: Option<&str>,
    ) -> String {
        let what = if taken == 1 {
            format!("{shown} is")
        } else {
            format!("{} are", count(taken, "file"))
        };
        let Some(first) = put.first() else {
            return format!("{what} in the Library. Drag from there onto a surface.");
        };
        let mut said = if each {
            // One file to a surface: as many files are up as surfaces show them.
            let up = put.len();
            let are = if up == 1 { "is" } else { "are" };
            let mut said = format!("{} {are} on {}.", count(up, "file"), count(up, "surface"));
            let rest = taken - up;
            match rest {
                0 => {}
                1 => said += " The other one is in the Library.",
                _ => {
                    let _ = write!(said, " The other {rest} are in the Library.");
                }
            }
            said
        } else {
            let on = put.join(", ");
            if taken == 1 {
                format!("{what} on {on}")
            } else {
                format!("{what} on {on}, one after another")
            }
        };
        if !each {
            said += &instead.map_or_else(
                || ".".to_string(),
                |old| format!(", in place of {old}. Undo brings that back."),
            );
        }
        if let Some(why) = self.why_not_on_the_wall(first) {
            let _ = write!(said, " {why}");
        }
        said
    }

    /// Why what is on surface `id` is not on the wall, in a sentence, when it is not.
    #[must_use]
    pub fn why_not_on_the_wall(&self, id: &str) -> Option<String> {
        let s = self.project.surface(id)?;
        if !s.visible || s.opacity <= 0.0 {
            return Some(format!("{id} is hidden, so the wall does not show it yet."));
        }
        let off = self.project.output(&s.output).is_some_and(|o| !o.enabled);
        off.then(|| {
            format!(
                "The projector {} is switched off, so the wall does not show it yet.",
                s.output
            )
        })
    }

    /// Points source `id` at another file, which may be another kind of file: a photo becomes a
    /// film. Playback set by hand stays. False, saying why, when lumap cannot use the file.
    pub fn relink(&mut self, id: &str, path: &Path) -> bool {
        if !self.may_take_files() {
            return false;
        }
        // A folder is taken as frames here, however few: it was picked as that.
        if !path.is_dir() {
            if let Some(why) = unusable(path) {
                self.problem(format!("\"{}\" {why}", name(path)));
                return false;
            }
        }
        let Some((_, mut new)) = self.content_of(path) else {
            return false;
        };
        let done = self.edit_source(id, |kind| {
            if let (Some(to), Some(from)) = (new.playback_mut(), kind.playback()) {
                *to = *from;
            }
            if let (SourceKind::Sequence { fps: to, .. }, SourceKind::Sequence { fps: from, .. }) =
                (&mut new, &*kind)
            {
                *to = *from;
            }
            *kind = new;
        });
        if done {
            self.status = format!("{id} now plays {}.", name(path));
        }
        done
    }
}

/// A new surface's shape: these corners, or all of the picture.
fn warp_of(corners: Option<[Vec2; 4]>) -> WarpKind {
    corners.map_or_else(WarpKind::default, |corners| {
        WarpKind::Quad(Quad { corners })
    })
}

fn add_source(p: &mut Project, name: &str, kind: SourceKind) -> String {
    let id = p.fresh_id(name);
    p.sources.push(Source {
        id: id.clone(),
        kind,
    });
    id
}

/// Puts source `id` where it goes, and says which surfaces show it.
fn put_at(p: &mut Project, id: &str, place: Goes) -> Vec<String> {
    match place {
        Goes::On(surfaces) => surfaces
            .into_iter()
            .filter(|surface| p.put_on(surface, id))
            .collect(),
        Goes::New(output, corners) => {
            let warp = warp_of(corners);
            vec![super::objects_layout::surface_for(p, id, &output, warp)]
        }
        Goes::Library => Vec::new(),
    }
}

#[cfg(test)]
#[path = "dropped_tests.rs"]
#[allow(clippy::unwrap_used)]
mod tests;
