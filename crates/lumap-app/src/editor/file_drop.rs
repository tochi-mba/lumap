//! Files dragged onto lumap, picked in the file dialog or pasted: the place under the pointer,
//! and what is on the way to it.
//!
//! Windows does not tell a window where the pointer is while a file is dragged over it from
//! another program, only that one is. lumap asks the system for the pointer's place itself (the
//! helper that also works a shared window, [`OsInputInjector`]), and when a file was let go
//! before the first answer it waits for that answer, or for the pointer to move, a moment.
//!
//! [`OsInputInjector`]: lumap_sources::live_input::input_inject::OsInputInjector

use super::canvas::CanvasState;
use super::handles::{contains, Mapping};
use super::{panels, Editor, LumapApp, Selection};
use eframe::egui::{self, Pos2, Rect};
use lumap_core::geom::Vec2;
use lumap_core::project::SourceKind;
use lumap_core::words::count;
use lumap_session::state::dropped::{Handed, Place, Several, LIVE};
use lumap_session::state::source_kind_for;
use lumap_sources::live_input::clipboard::{
    read_aside, Clipboard, Copied, SystemClipboard, UNREAD,
};
use lumap_sources::video::drop_check::{
    self, ConvertProgress, DropAction, DropProbe, DropVerdict,
};
use lumap_sources::video::probe::probe_drop;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long files that were let go wait for the pointer's place.
const WAIT: Duration = Duration::from_secs(3);
/// How often a frame is drawn while files are over a window or on their way.
const LOOK: Duration = Duration::from_millis(30);
/// Added to what is said when the place never came.
const NOT_SEEN: &str = "lumap could not see where you let go, so what is selected decided.";

/// Which window files are over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Window {
    /// The editor.
    Main,
    /// This projector's.
    Projector(String),
}

/// What is dragged over a window now.
struct Hover {
    window: Window,
    paths: Vec<PathBuf>,
    /// The same, sorted: files are looked into once, not every frame.
    handed: Handed,
    since: Instant,
    place: Option<Place>,
}

/// Files that were let go and whose place is not known yet.
struct Waiting {
    window: Window,
    media: Vec<PathBuf>,
    since: Instant,
}

/// Several files that wait for what to do with them.
pub struct Ask {
    /// The files.
    pub files: Vec<PathBuf>,
    /// Where they were let go.
    pub place: Place,
}

/// A dropped film waiting for confirmation or action before being placed on the wall.
#[derive(Debug, Clone)]
pub struct PendingFilmDrop {
    /// Dropped film path.
    pub path: PathBuf,
    /// Probed duration in seconds (passed to conversion progress parsing).
    pub duration_secs: Option<f64>,
    /// Drop-time verdict describing what was lost or why it cannot play as-is.
    pub verdict: DropVerdict,
    /// Where the film should be placed if the user proceeds or converts.
    pub place: Place,
}

enum ConvertEvent {
    Progress(f32),
    Done(Result<PathBuf, String>),
}

struct ConvertingFilm {
    label: String,
    output_path: PathBuf,
    place: Place,
    progress: f32,
    cancel: Arc<AtomicBool>,
    rx: Receiver<ConvertEvent>,
}

/// Type alias for the drop-time `ffprobe` hook (swappable in tests).
pub(super) type DropProber = Arc<dyn Fn(&Path) -> Option<DropProbe> + Send + Sync>;

/// What a projector's window knows of files: filled while it is drawn, read after it.
#[derive(Debug, Default)]
pub struct WindowFiles {
    hovering: Vec<PathBuf>,
    dropped: Vec<PathBuf>,
    /// The projector's picture in the window.
    rect: Option<Rect>,
    /// The pointer, where the window itself knows it.
    pointer: Option<Pos2>,
    /// The window's corner on the desktop, in points, and the pixels in a point.
    corner: Option<(Pos2, f32)>,
    /// The surface to light up.
    lit: Option<String>,
}

impl WindowFiles {
    /// Reads what is dragged over the window that `ui` draws in; its picture is `rect`.
    pub fn read(&mut self, ui: &egui::Ui, rect: Rect) {
        ui.input(|i| {
            self.hovering = hovering(i);
            self.dropped.extend(dropped(i));
            self.pointer = i.pointer.latest_pos();
            self.corner = i
                .viewport()
                .inner_rect
                .map(|inner| (inner.min, i.pixels_per_point()));
        });
        self.rect = Some(rect);
    }

    /// Lights up the surface the files over the window would go on; never in a live show.
    pub fn light(&self, painter: &egui::Painter, editor: &Editor, rect: Rect) {
        let lit = self.lit.as_ref().and_then(|id| editor.project.surface(id));
        if let Some(s) = lit.filter(|_| !editor.show_mode) {
            panels::file_sheet::light_up(painter, &Mapping { rect }, &s.warp);
        }
    }
}

fn hovering(i: &egui::InputState) -> Vec<PathBuf> {
    (i.raw.hovered_files.iter())
        .filter_map(|f| f.path.clone())
        .collect()
}

fn dropped(i: &egui::InputState) -> Vec<PathBuf> {
    (i.raw.dropped_files.iter())
        .map(|f| f.path().to_path_buf())
        .collect()
}

/// Hears Ctrl+V. The window library answers it from its own clipboard and otherwise swallows
/// the press, so a V that is let go and was never pressed is one too.
#[derive(Debug, Default)]
pub struct PasteKeys {
    /// The press of the V that is down now was heard.
    pressed: bool,
    /// When Ctrl was last seen down: it is often let go before the V.
    command: Option<Instant>,
}

impl PasteKeys {
    /// True once for each Ctrl+V in this frame's input.
    pub fn heard(&mut self, i: &egui::InputState, now: Instant) -> bool {
        const TOGETHER: Duration = Duration::from_secs(1);
        if i.modifiers.command {
            self.command = Some(now);
        }
        let with_command = (self.command).is_some_and(|at| now.duration_since(at) < TOGETHER);
        let mut paste = false;
        for event in &i.events {
            match event {
                egui::Event::Paste(_) | egui::Event::PasteImage(_) => {
                    self.pressed = true;
                    paste = true;
                }
                egui::Event::Key {
                    key: egui::Key::V,
                    pressed,
                    modifiers,
                    ..
                } => {
                    // A press, or a release whose press was swallowed.
                    paste |= !self.pressed && (with_command || modifiers.command);
                    self.pressed = *pressed;
                }
                _ => {}
            }
        }
        paste
    }
}

/// A paste that is being read.
type Pasting = Receiver<Result<Copied, String>>;

/// Everything about files that are being handed over.
pub struct FileDrop {
    hover: Option<Hover>,
    waiting: Option<Waiting>,
    /// The question about several files, while it is open.
    pub ask: Option<Ask>,
    /// Dropped films held before reaching the wall with plain-English loss or convert notices.
    pub drop_notices: Vec<PendingFilmDrop>,
    /// Cached drop-time `ffprobe` results so hovering then dropping asks `ffprobe` once.
    drop_cache: HashMap<PathBuf, (Option<f64>, DropVerdict)>,
    /// Drop-time `ffprobe` callback (uses bundled/configured `ffprobe` by default).
    pub(super) drop_prober: DropProber,
    /// Active background `ffmpeg` conversion job.
    converting: Option<ConvertingFilm>,
    pasting: Option<Pasting>,
    /// What was copied in other programs (tests bring their own).
    pub clipboard: Arc<dyn Clipboard>,
    /// Where the canvas was drawn in this frame, without the rails round it.
    pub canvas: Option<Rect>,
    /// What the overlay says, while files are over the window.
    pub says: String,
    /// Ctrl+V.
    pub paste_keys: PasteKeys,
    /// The system was asked for the pointer's place before.
    warm: bool,
}

impl Default for FileDrop {
    fn default() -> Self {
        Self {
            hover: None,
            waiting: None,
            ask: None,
            drop_notices: Vec::new(),
            drop_cache: HashMap::new(),
            drop_prober: Arc::new(|path| {
                let tools = lumap_sources::video::Tools::from_env();
                probe_drop(&tools, path)
            }),
            converting: None,
            pasting: None,
            clipboard: Arc::new(SystemClipboard),
            canvas: None,
            says: String::new(),
            paste_keys: PasteKeys::default(),
            warm: false,
        }
    }
}

impl FileDrop {
    /// True while files are over one of lumap's windows.
    #[must_use]
    pub fn hovering(&self) -> bool {
        self.hover.is_some()
    }

    /// Probes a video file once (cached across hover and drop) and returns its verdict.
    pub(super) fn film_verdict(&mut self, path: &Path) -> Option<(Option<f64>, DropVerdict)> {
        if !matches!(source_kind_for(path), Some(SourceKind::Video { .. })) {
            return None;
        }
        if let Some(cached) = self.drop_cache.get(path) {
            return Some(cached.clone());
        }
        let probe = (self.drop_prober)(path)?;
        let dur = probe.duration_secs;
        let verdict = drop_check::evaluate_drop(path, &probe);
        self.drop_cache
            .insert(path.to_path_buf(), (dur, verdict.clone()));
        Some((dur, verdict))
    }

    /// Notes what is over a window now, or that nothing is.
    fn note(&mut self, over: Option<(Window, Vec<PathBuf>)>, now: Instant) {
        let Some((window, paths)) = over else {
            self.hover = None;
            return;
        };
        let same = (self.hover.as_ref()).is_some_and(|h| h.window == window && h.paths == paths);
        if !same {
            let handed = Handed::sort(&paths);
            for path in &handed.media {
                let _ = self.film_verdict(path);
            }
            self.hover = Some(Hover {
                window,
                handed,
                paths,
                since: now,
                place: None,
            });
        }
    }
}

/// The surface at `at` (normalised) on projector `output` that files can go on: the topmost.
fn surface_under(editor: &Editor, output: &str, at: Vec2) -> Option<String> {
    (editor.project.surfaces_for_output(output).iter().rev())
        .find(|s| s.visible && editor.takes_files(s) && contains(&s.warp, at))
        .map(|s| s.id.clone())
}

/// The place at `pos` on projector `output`, whose whole picture is `rect` on the screen;
/// `None` beside the picture.
fn on_picture(editor: &Editor, output: &str, rect: Rect, pos: Pos2) -> Option<Place> {
    if !rect.contains(pos) {
        return None;
    }
    let at = Mapping { rect }.to_norm(pos);
    Some(surface_under(editor, output, at).map_or_else(
        || Place::Between {
            output: output.to_string(),
            at,
        },
        Place::Surface,
    ))
}

/// The place at `pos` in the editor's window, whose canvas was drawn in `area`.
fn on_canvas(editor: &Editor, canvas: &CanvasState, area: Option<Rect>, pos: Pos2) -> Place {
    let found = || {
        let rect = canvas.last_rect?;
        if !area?.contains(pos) {
            return None;
        }
        if canvas.is_room() {
            let c = Mapping { rect }.to_norm(pos);
            return super::room_canvas::surface_at_in_view(editor, &canvas.seen_from, c)
                .filter(|id| (editor.project.surface(id)).is_some_and(|s| editor.takes_files(s)))
                .map(Place::Surface);
        }
        if canvas.is_stage() {
            return (canvas.stage_rects.iter().rev())
                .find_map(|(output, rect)| on_picture(editor, output, *rect, pos));
        }
        let output = panels::steps::map::current_projector(editor, canvas)?;
        on_picture(editor, &output, rect, pos)
    };
    found().unwrap_or(Place::Selected)
}

/// What files are, in a few words: the name of one, or how many.
fn what(files: &[PathBuf]) -> String {
    match files {
        [one] => one
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        many => count(many.len(), "file"),
    }
}

impl LumapApp {
    /// Files dropped onto any lumap window, and those on their way to a surface.
    pub(super) fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let (over, mut let_go) = ctx.input(|i| (hovering(i), dropped(i)));
        let mut window = Window::Main;
        let mut over = (!over.is_empty()).then_some((Window::Main, over));
        for (id, w) in &mut self.wall {
            // Taken, so a window that has closed since holds nothing over the wall.
            let on_wall = std::mem::take(&mut w.files.hovering);
            if over.is_none() && !on_wall.is_empty() {
                over = Some((Window::Projector(id.clone()), on_wall));
            }
            if let_go.is_empty() && !w.files.dropped.is_empty() {
                let_go = std::mem::take(&mut w.files.dropped);
                window = Window::Projector(id.clone());
            }
        }
        self.files.note(over, now);
        self.warm_up(ctx);
        self.look_where(ctx);
        if !let_go.is_empty() {
            self.take_dropped(&let_go, window, now);
        }
        self.settle_files(ctx, now);
        self.settle_paste(ctx);
        self.poll_film_convert(ctx);
        self.show_film_drop_notice(ctx);
        if self.files.hovering()
            || self.files.waiting.is_some()
            || self.files.pasting.is_some()
            || self.files.converting.is_some()
        {
            ctx.request_repaint_after(LOOK);
        }
    }

    /// Asks for the pointer once when somebody leaves lumap for another window, perhaps to
    /// fetch a file: the first answer takes seconds, the later ones none.
    fn warm_up(&mut self, ctx: &egui::Context) {
        let away = !self.editor.show_mode && ctx.input(|i| !i.focused);
        if away && !self.files.warm {
            self.files.warm = true;
            let _ = self.editor.input_injector.pointer_pixel();
        }
    }

    /// The pointer in `window`, in its points, read no earlier than `since`. While files are
    /// dragged from another program only the system knows it.
    fn pointer_in(&self, ctx: &egui::Context, window: &Window, since: Instant) -> Option<Pos2> {
        let (own, corner) = match window {
            Window::Main => ctx.input(|i| {
                let corner = i.viewport().inner_rect.map(|r| r.min);
                (
                    i.pointer.latest_pos(),
                    corner.map(|c| (c, i.pixels_per_point())),
                )
            }),
            Window::Projector(id) => {
                let files = &self.wall.get(id)?.files;
                (files.pointer, files.corner)
            }
        };
        own.or_else(|| {
            let ((x, y), read) = self.editor.input_injector.pointer_pixel()?;
            let (corner, scale) = corner?;
            (read >= since).then(|| Pos2::new(x as f32, y as f32) / scale - corner.to_vec2())
        })
    }

    /// The place in `window` at its pointer.
    fn place_in(&self, window: &Window, pos: Pos2) -> Place {
        match window {
            Window::Main if self.panels.home => Place::Selected,
            Window::Main => on_canvas(&self.editor, &self.canvas, self.files.canvas, pos),
            Window::Projector(id) => (self.wall.get(id).and_then(|w| w.files.rect))
                .and_then(|rect| on_picture(&self.editor, id, rect, pos))
                .unwrap_or(Place::Selected),
        }
    }

    /// Finds the place under the files that are over a window, and what to say about it.
    fn look_where(&mut self, ctx: &egui::Context) {
        let place = self.files.hover.as_ref().and_then(|h| {
            let pos = self.pointer_in(ctx, &h.window, h.since)?;
            Some(self.place_in(&h.window, pos))
        });
        let lit = match (&place, &self.files.hover) {
            (Some(Place::Surface(id)), Some(h)) if !h.handed.media.is_empty() => {
                Some((h.window.clone(), id.clone()))
            }
            _ => None,
        };
        for (id, w) in &mut self.wall {
            w.files.lit = lit.as_ref().and_then(|(window, surface)| {
                (*window == Window::Projector(id.clone())).then(|| surface.clone())
            });
        }
        let says = match &self.files.hover {
            None => String::new(),
            Some(_) if self.editor.show_mode => LIVE.to_string(),
            Some(h) if !h.handed.media.is_empty() => {
                let what = what(&h.handed.media);
                let note = h.handed.media.iter().find_map(|p| {
                    self.files
                        .drop_cache
                        .get(p)
                        .and_then(|(_, v)| v.warning_line())
                });
                match (&place, note) {
                    (_, Some(line)) => format!("{what}: {line}"),
                    _ if self.panels.home => format!("Drop {what} to add it to the show"),
                    (Some(place), None) => format!("{what} {}", self.editor.would_go(place)),
                    (None, None) => format!("Drop {what} on a surface"),
                }
            }
            Some(h) if !h.handed.songs.is_empty() => {
                format!("{} into the show's music", what(&h.handed.songs))
            }
            Some(h) if h.paths.iter().any(|p| crate::mappings::is_mapping_file(p)) => {
                "Drop it to use this mapping of a room".into()
            }
            Some(h) => (h.handed.left_out()).unwrap_or_else(|| "Drop it to add it".into()),
        };
        self.files.says = says;
        if let Some(h) = &mut self.files.hover {
            h.place = place;
        }
    }

    /// Takes what was let go: a mapping is applied, songs join the music, and what goes on the
    /// wall waits for its place.
    fn take_dropped(&mut self, paths: &[PathBuf], window: Window, now: Instant) {
        self.files.hover = None;
        self.files.says.clear();
        let Some(media) = self.sort_out(paths) else {
            return;
        };
        match &mut self.files.waiting {
            // Let go right after others: they go together.
            Some(waiting) => waiting.media.extend(media),
            None => {
                self.files.waiting = Some(Waiting {
                    window,
                    media,
                    since: now,
                });
            }
        }
    }

    /// Deals with everything in `paths` that does not go on the wall, and hands back what does.
    fn sort_out(&mut self, paths: &[PathBuf]) -> Option<Vec<PathBuf>> {
        if !self.editor.may_take_files() {
            return None;
        }
        let (maps, rest): (Vec<PathBuf>, Vec<PathBuf>) =
            (paths.iter().cloned()).partition(|p| crate::mappings::is_mapping_file(p));
        for path in &maps {
            match self.editor.apply_mapping_file(path) {
                Ok(_) => {
                    self.panels.home = false;
                    self.panels.workspace = panels::shell::Workspace::Design;
                    self.panels.design_tab = panels::DesignTab::Surfaces;
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        let handed = Handed::sort(&rest);
        if let Some(why) = handed.left_out() {
            self.editor.problem(why);
        }
        if self.editor.add_songs(&handed.songs) > 0 {
            self.panels.home = false;
            if handed.media.is_empty() {
                // The songs land on the Music card: show it.
                self.panels.workspace = panels::shell::Workspace::Perform;
                self.panels.show_tab = panels::steps::controllers::ShowTab::Show;
            }
        }
        let mut ready = Vec::new();
        for path in handed.media {
            match self.files.film_verdict(&path) {
                Some((dur, verdict)) if verdict != DropVerdict::Clean => {
                    if let Some(line) = verdict.warning_line() {
                        self.editor.status = line.to_string();
                    }
                    self.files.drop_notices.push(PendingFilmDrop {
                        path,
                        duration_secs: dur,
                        verdict,
                        place: Place::Selected,
                    });
                }
                _ => ready.push(path),
            }
        }
        (!ready.is_empty()).then_some(ready)
    }

    /// Puts what was let go where the pointer is, once that is known.
    fn settle_files(&mut self, ctx: &egui::Context, now: Instant) {
        if self.editor.show_mode {
            self.files.ask = None;
        }
        let Some(waiting) = &self.files.waiting else {
            return;
        };
        let place = (self.pointer_in(ctx, &waiting.window, waiting.since))
            .map(|pos| self.place_in(&waiting.window, pos));
        if place.is_none() && now.duration_since(waiting.since) < WAIT {
            return;
        }
        if let Some(waiting) = self.files.waiting.take() {
            let seen = place.is_some();
            self.editor.status.clear();
            self.hand_over(waiting.media, place.unwrap_or(Place::Selected));
            if !seen {
                let said = std::mem::take(&mut self.editor.status);
                self.editor.status = format!("{said} {NOT_SEEN}").trim_start().to_string();
            }
        }
    }

    /// Puts one file at `place`, and asks what several should do.
    fn hand_over(&mut self, media: Vec<PathBuf>, place: Place) {
        if std::mem::take(&mut self.panels.home) {
            let untouched = self.editor.path.is_none() && !self.editor.dirty;
            if untouched && self.editor.selection == Selection::None {
                // The first photo in lumap, over the demo: big, where nobody has mapped yet.
                if let Some(first) = self.editor.project.outputs.first() {
                    self.editor.selection = Selection::Output(first.id.clone());
                }
            }
        }
        if let Some(ask) = &mut self.files.ask {
            // More files while lumap still asks about the first ones: it asks about them all.
            ask.files.extend(media);
        } else if media.len() > 1 {
            self.files.ask = Some(Ask {
                files: media,
                place,
            });
        } else {
            self.editor
                .put_files(&media, &place, Several::OneAfterAnother);
        }
    }

    /// Takes files that were picked or pasted: they go on what is selected.
    pub(super) fn take_picked(&mut self, paths: &[PathBuf]) {
        if let Some(media) = self.sort_out(paths) {
            self.hand_over(media, Place::Selected);
        }
    }

    /// Reads what was copied in another program, on a thread, to put it on what is selected.
    pub(super) fn paste(&mut self) {
        if self.files.pasting.is_some() || !self.editor.may_take_files() {
            return;
        }
        let clipboard = Arc::clone(&self.files.clipboard);
        self.files.pasting = Some(read_aside(clipboard, self.editor.pasted_dir()));
        self.editor.status = "Pasting what you copied...".into();
    }

    fn settle_paste(&mut self, ctx: &egui::Context) {
        let Some(pasting) = &self.files.pasting else {
            return;
        };
        let copied = match pasting.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(UNREAD.to_string()),
            Ok(copied) => copied,
        };
        self.files.pasting = None;
        ctx.request_repaint();
        match copied {
            Ok(Copied::Files(files)) => self.take_picked(&files),
            Ok(Copied::Picture(file)) => self.take_picked(&[file]),
            Err(why) => self.editor.problem(why),
        }
    }

    /// While files are over the editor: where they would go, lit up and in words.
    pub(super) fn file_overlay(&self, ctx: &egui::Context) {
        let Some(h) = &self.files.hover else {
            return;
        };
        let here = h.window == Window::Main;
        let pos = (here && h.place.is_some())
            .then(|| self.pointer_in(ctx, &h.window, h.since))
            .flatten();
        panels::file_sheet::overlay(ctx, &self.files.says, pos, |painter| {
            if !here || self.panels.home || self.editor.show_mode || h.handed.media.is_empty() {
                return;
            }
            self.light_place(painter, h.place.as_ref());
        });
    }

    /// Outlines `place` on the canvas, where the canvas shows projectors' pictures. In the
    /// whole-room view the words by the pointer say which surface it is.
    fn light_place(&self, painter: &egui::Painter, place: Option<&Place>) {
        let (Some(area), Some(place)) = (self.files.canvas, place) else {
            return;
        };
        if self.canvas.is_room() {
            return;
        }
        let picture = |output: &str| {
            if self.canvas.is_stage() {
                (self.canvas.stage_rects.iter())
                    .find(|(id, _)| id == output)
                    .map(|(_, rect)| *rect)
            } else {
                panels::steps::map::current_projector(&self.editor, &self.canvas)
                    .filter(|shown| shown == output)
                    .and(self.canvas.last_rect)
            }
        };
        let painter = painter.with_clip_rect(area);
        let project = &self.editor.project;
        let light = |output: &str, warp: &lumap_core::warp::WarpKind| {
            if let Some(rect) = picture(output) {
                panels::file_sheet::light_up(&painter, &Mapping { rect }, warp);
            }
        };
        match place {
            Place::Surface(id) => {
                if let Some(s) = project.surface(id) {
                    light(&s.output, &s.warp);
                }
            }
            Place::Between { output, at } => {
                if let Some(warp) = self.editor.new_surface_at(output, *at) {
                    light(output, &warp);
                }
            }
            Place::Selected => {
                for id in self.editor.selected_surfaces() {
                    let taking = project.surface(&id).filter(|s| self.editor.takes_files(s));
                    if let Some(s) = taking {
                        light(&s.output, &s.warp);
                    }
                }
            }
        }
    }
}

/// Starts a background `ffmpeg` conversion respecting cancel and reporting `-progress pipe:1`.
fn spawn_film_convert(
    input_path: PathBuf,
    output_path: PathBuf,
    duration_secs: Option<f64>,
    place: Place,
) -> Result<ConvertingFilm, String> {
    let tools = lumap_sources::video::Tools::from_env();
    let cmd = drop_check::build_convert_command(&tools.ffmpeg, &input_path, &output_path)
        .map_err(|e| format!("Cannot convert this film: {e:?}"))?;
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_thread = Arc::clone(&cancel);
    let (tx, rx) = mpsc::channel();
    let out_for_thread = output_path.clone();
    let label = input_path.file_name().map_or_else(
        || input_path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    std::thread::Builder::new()
        .name("lumap-film-convert".into())
        .spawn(move || {
            let mut proc_cmd = lumap_sources::live_input::background(&cmd.program);
            proc_cmd
                .args(&cmd.args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            let mut child = match proc_cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(ConvertEvent::Done(Err(format!("ffmpeg failed: {e}"))));
                    return;
                }
            };
            if let Some(stdout) = child.stdout.take() {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if cancel_thread.load(Ordering::Relaxed) {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = std::fs::remove_file(&out_for_thread);
                        let _ = tx.send(ConvertEvent::Done(Err("Conversion cancelled.".into())));
                        return;
                    }
                    match drop_check::parse_ffmpeg_progress_line(&line, duration_secs) {
                        Some(ConvertProgress::Fraction(f)) => {
                            let _ = tx.send(ConvertEvent::Progress(f));
                        }
                        Some(ConvertProgress::Done) => {
                            let _ = tx.send(ConvertEvent::Progress(1.0));
                        }
                        None => {}
                    }
                }
            }
            let ok = child.wait().is_ok_and(|s| s.success());
            if cancel_thread.load(Ordering::Relaxed) {
                let _ = std::fs::remove_file(&out_for_thread);
                let _ = tx.send(ConvertEvent::Done(Err("Conversion cancelled.".into())));
            } else if ok {
                let _ = tx.send(ConvertEvent::Done(Ok(out_for_thread)));
            } else {
                let _ = tx.send(ConvertEvent::Done(Err(
                    "ffmpeg could not convert this film.".into(),
                )));
            }
        })
        .map_err(|e| format!("Cannot start converter: {e}"))?;
    Ok(ConvertingFilm {
        label,
        output_path,
        place,
        progress: 0.0,
        cancel,
        rx,
    })
}

impl LumapApp {
    fn poll_film_convert(&mut self, ctx: &egui::Context) {
        let Some(job) = self.files.converting.as_mut() else {
            return;
        };
        let mut finished = None;
        while let Ok(ev) = job.rx.try_recv() {
            match ev {
                ConvertEvent::Progress(p) => job.progress = p.clamp(0.0, 1.0),
                ConvertEvent::Done(res) => {
                    finished = Some((res, job.place.clone()));
                    break;
                }
            }
        }
        if let Some((result, place)) = finished {
            self.files.converting = None;
            match result {
                Ok(out_path) => {
                    self.editor
                        .put_files(&[out_path], &place, Several::OneAfterAnother);
                }
                Err(msg) => {
                    self.editor.problem(msg);
                }
            }
            ctx.request_repaint();
        }
    }

    fn show_film_drop_notice(&mut self, ctx: &egui::Context) {
        if self.files.converting.is_some() {
            self.show_film_convert_modal(ctx);
            return;
        }
        let Some(pending) = self.files.drop_notices.first().cloned() else {
            return;
        };
        let choice = draw_verdict_modal(ctx, &pending);
        if let Some(song_path) = choice.add_song {
            if self.editor.add_songs(&[song_path]) > 0 {
                self.editor.status = "Added the film's sound as a song.".into();
            }
        }
        if choice.put_now {
            self.files.drop_notices.remove(0);
            self.editor
                .put_files(&[pending.path], &pending.place, Several::OneAfterAnother);
        } else if let Some((input_path, output_path)) = choice.start_convert {
            self.files.drop_notices.remove(0);
            match spawn_film_convert(
                input_path,
                output_path,
                pending.duration_secs,
                pending.place,
            ) {
                Ok(job) => self.files.converting = Some(job),
                Err(msg) => self.editor.problem(msg),
            }
        } else if choice.dismiss {
            self.files.drop_notices.remove(0);
        }
    }

    fn show_film_convert_modal(&mut self, ctx: &egui::Context) {
        let Some(job) = self.files.converting.as_ref() else {
            return;
        };
        let mut cancel = false;
        egui::Modal::new(egui::Id::unique("lumap-film-convert-modal"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.heading("Converting film");
                ui.label(&job.label);
                ui.add(egui::ProgressBar::new(job.progress).show_percentage());
                ui.label(
                    egui::RichText::new(job.output_path.display().to_string())
                        .weak()
                        .small(),
                );
                if ui.button(drop_check::CANCEL_LABEL).clicked() {
                    cancel = true;
                }
            });
        if cancel {
            if let Some(job) = self.files.converting.take() {
                job.cancel.store(true, Ordering::Relaxed);
            }
            self.editor.status = "Conversion cancelled.".into();
        }
    }
}

#[derive(Default)]
struct VerdictChoice {
    dismiss: bool,
    put_now: bool,
    add_song: Option<PathBuf>,
    start_convert: Option<(PathBuf, PathBuf)>,
}

fn draw_verdict_modal(ctx: &egui::Context, pending: &PendingFilmDrop) -> VerdictChoice {
    let file_name = pending.path.file_name().map_or_else(
        || pending.path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let mut choice = VerdictChoice::default();
    egui::Modal::new(egui::Id::unique("lumap-film-drop-verdict"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.heading(&file_name);
            if let Some(line) = pending.verdict.warning_line() {
                ui.label(line);
            }
            if let DropVerdict::Blocked {
                codec_detail: Some(detail),
                ..
            } = &pending.verdict
            {
                ui.label(egui::RichText::new(detail).weak().small());
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| match &pending.verdict {
                DropVerdict::Notice { actions, .. } => {
                    for action in actions {
                        if let DropAction::AddAsSong { label, source_path } = action {
                            if ui.button(*label).clicked() {
                                choice.add_song = Some(source_path.clone());
                            }
                        }
                    }
                    if crate::theme::primary_button(ui, "Put on the wall").clicked() {
                        choice.put_now = true;
                    }
                    if ui.button(drop_check::CANCEL_LABEL).clicked() {
                        choice.dismiss = true;
                    }
                }
                DropVerdict::Blocked { actions, .. } => {
                    for action in actions {
                        match action {
                            DropAction::Convert {
                                label,
                                input_path,
                                output_path,
                            } => {
                                if crate::theme::primary_button(ui, *label).clicked() {
                                    choice.start_convert =
                                        Some((input_path.clone(), output_path.clone()));
                                }
                            }
                            DropAction::Cancel { label } => {
                                if ui.button(*label).clicked() {
                                    choice.dismiss = true;
                                }
                            }
                            DropAction::AddAsSong { .. } => {}
                        }
                    }
                }
                DropVerdict::Clean => {
                    choice.dismiss = true;
                }
            });
        });
    choice
}
