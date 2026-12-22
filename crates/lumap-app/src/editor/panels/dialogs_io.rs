//! Native file dialogs (`rfd`) and headless fake dialogs for UI tests.

use super::super::state::MEDIA_EXTENSIONS;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::mpsc::{sync_channel, Sender};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use std::time::Duration;

/// Something a worker has the drawing thread do at its next frame. It must not wait. It is given
/// the editor's own window, which a box belongs to (none in a test).
pub type FrameJob = Box<dyn FnOnce(Option<&eframe::Frame>) + Send>;
/// Where a worker leaves its [`FrameJob`]s.
pub type FrameDoor = Sender<FrameJob>;

/// Native file dialogs, behind a trait so tests can script them.
pub trait FileDialogs {
    /// Boxes of the same kind for a thread of their own, so the projector windows keep drawing
    /// while somebody picks a file. What only the drawing thread may do goes through `door`.
    /// `None` asks on the drawing thread: for scripted boxes, which answer at once.
    fn worker(&self, _door: &FrameDoor) -> Option<Box<dyn FileDialogs + Send>> {
        None
    }

    /// Choose a project to open.
    fn pick_project(&mut self) -> Option<PathBuf>;
    /// Choose where to save a project.
    fn save_project(&mut self, suggested: Option<&Path>) -> Option<PathBuf>;
    /// Choose media files to add as sources.
    fn pick_media(&mut self) -> Vec<PathBuf>;
    /// Choose a folder of image frames.
    fn pick_folder(&mut self) -> Option<PathBuf>;
    /// Choose songs for the show's music.
    fn pick_songs(&mut self) -> Vec<PathBuf>;
    /// Choose a `.lumap-map.toml` room mapping to import.
    fn pick_mapping(&mut self) -> Option<PathBuf>;
    /// Choose where to export a `.lumap-map.toml` room mapping.
    fn save_mapping(&mut self, suggested_name: &str) -> Option<PathBuf>;
    /// Choose an audio file for an ambient piece.
    fn pick_sound(&mut self) -> Option<PathBuf>;
    /// Choose a JSON track file for an ambient piece's moving sound.
    fn pick_track(&mut self) -> Option<PathBuf>;
    /// Choose a text file (`.txt`, `.md`) for a widget such as To-do list.
    fn pick_text_file(&mut self) -> Option<PathBuf> {
        None
    }
    /// Choose an `ffmpeg` executable.
    fn pick_ffmpeg(&mut self) -> Option<PathBuf> {
        None
    }
    /// Choose a `.lumap-setlist.toml` setlist to open.
    fn pick_setlist(&mut self) -> Option<PathBuf> {
        None
    }
    /// Choose where to save a setlist, offering `suggested_name`.
    fn save_setlist(&mut self, _suggested_name: &str) -> Option<PathBuf> {
        None
    }
    /// Choose a film, a picture or a markers file made elsewhere for this show's surfaces.
    fn pick_creator_film(&mut self) -> Option<PathBuf> {
        None
    }
}

/// What a box is opened with.
#[derive(Default)]
struct Ask {
    /// The kind of file it shows: what it is called, and its extensions.
    filter: Option<(&'static str, Vec<&'static str>)>,
    folder: Option<PathBuf>,
    name: Option<String>,
}

impl Ask {
    fn files(called: &'static str, extensions: &[&'static str]) -> Self {
        Self {
            filter: Some((called, extensions.to_vec())),
            ..Self::default()
        }
    }

    fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// What a box is for.
#[derive(Clone, Copy)]
enum Kind {
    File,
    Files,
    Folder,
    Save,
}

/// Tells `$dialog` (either of rfd's two builders, which share these calls) what `$ask` says.
macro_rules! told {
    ($dialog:expr, $ask:expr) => {{
        let (mut dialog, ask) = ($dialog, $ask);
        if let Some((called, extensions)) = &ask.filter {
            dialog = dialog.add_filter(*called, extensions);
        }
        if let Some(folder) = &ask.folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(name) = ask.name {
            dialog = dialog.set_file_name(name);
        }
        dialog
    }};
}

/// Opens a box on this thread and waits here for its answer.
fn open_here(kind: Kind, ask: Ask) -> Vec<PathBuf> {
    let dialog = told!(rfd::FileDialog::new(), ask);
    match kind {
        Kind::File => dialog.pick_file().into_iter().collect(),
        Kind::Files => dialog.pick_files().unwrap_or_default(),
        Kind::Folder => dialog.pick_folder().into_iter().collect(),
        Kind::Save => dialog.save_file().into_iter().collect(),
    }
}

/// Opens a box and returns at once; its answer comes later. On macOS this must be called on the
/// drawing thread, with the window's event loop running. The box belongs to the `editor`'s
/// window: with none given the system may hang it on a projector's.
fn open_now(kind: Kind, ask: Ask, editor: Option<&eframe::Frame>) -> Answer {
    fn one(file: impl Future<Output = Option<rfd::FileHandle>> + Send + 'static) -> Answer {
        Box::pin(async move {
            let file = file.await;
            file.iter().map(|f| f.path().to_path_buf()).collect()
        })
    }
    let mut dialog = told!(rfd::AsyncFileDialog::new(), ask);
    if let Some(editor) = editor {
        dialog = dialog.set_parent(editor);
    }
    match kind {
        Kind::File => one(dialog.pick_file()),
        Kind::Folder => one(dialog.pick_folder()),
        Kind::Save => one(dialog.save_file()),
        Kind::Files => {
            let files = dialog.pick_files();
            Box::pin(async move {
                let files = files.await.unwrap_or_default();
                files.iter().map(|f| f.path().to_path_buf()).collect()
            })
        }
    }
}

/// The files a box was answered with, none when it was cancelled.
pub(in crate::editor) type Answer = Pin<Box<dyn Future<Output = Vec<PathBuf>> + Send>>;

/// Has the drawing thread open a box with `open`, which must not wait, and waits on this thread
/// for its answer. None when the drawing thread would not open it (a show went live).
pub(in crate::editor) fn opened_by_the_frame(
    door: &FrameDoor,
    open: impl FnOnce(Option<&eframe::Frame>) -> Answer + Send + 'static,
) -> Vec<PathBuf> {
    let (tx, rx) = sync_channel(1);
    let job = move |editor: Option<&eframe::Frame>| {
        // It returns at once, unless the system falls back to a box that waits: a person is
        // being waited for then, and nothing hangs.
        let _waiting = crate::watchdog::ForAPerson::wait();
        let _ = tx.send(open(editor));
    };
    if door.send(Box::new(job)).is_err() {
        return Vec::new();
    }
    rx.recv().map_or_else(|_| Vec::new(), wait_for)
}

/// How often a waiting thread looks at its box again, should the word that it was answered be
/// lost.
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// Wakes the thread that waits for a box.
struct Bell(Thread);

impl Wake for Bell {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Waits on this thread, never the drawing one, until the box is answered.
fn wait_for(mut answer: Answer) -> Vec<PathBuf> {
    let waker = Waker::from(Arc::new(Bell(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    loop {
        match answer.as_mut().poll(&mut context) {
            Poll::Ready(files) => return files,
            Poll::Pending => std::thread::park_timeout(LOOK_AGAIN),
        }
    }
}

/// The system's own boxes, never on the drawing thread: a worker (see [`FileDialogs::worker`])
/// waits for the person on its own thread. Where the system opens boxes on the drawing thread
/// only (macOS), the worker has the next frame open it, without waiting.
#[derive(Debug, Default)]
pub struct NativeDialogs {
    /// Set on a worker whose boxes the drawing thread must open.
    door: Option<FrameDoor>,
}

impl NativeDialogs {
    fn open(&self, kind: Kind, ask: Ask) -> Vec<PathBuf> {
        match &self.door {
            Some(door) => opened_by_the_frame(door, move |editor| open_now(kind, ask, editor)),
            None => open_here(kind, ask),
        }
    }

    fn one(&self, kind: Kind, ask: Ask) -> Option<PathBuf> {
        self.open(kind, ask).into_iter().next()
    }
}

impl FileDialogs for NativeDialogs {
    fn worker(&self, door: &FrameDoor) -> Option<Box<dyn FileDialogs + Send>> {
        let by_the_frame = lumap_sources::live_input::os::file_dialogs_require_main_thread();
        Some(Box::new(Self {
            door: by_the_frame.then(|| door.clone()),
        }))
    }
    fn pick_project(&mut self) -> Option<PathBuf> {
        self.one(Kind::File, Ask::files("lumap project", &["toml"]))
    }
    fn save_project(&mut self, suggested: Option<&Path>) -> Option<PathBuf> {
        let mut ask = Ask::files("lumap project", &["toml"]);
        if let Some(p) = suggested {
            ask.folder = p.parent().map(Path::to_path_buf);
            ask.name = p.file_name().map(|n| n.to_string_lossy().into_owned());
        } else {
            ask = ask.named("show.lumap.toml");
        }
        self.one(Kind::Save, ask)
    }
    fn pick_media(&mut self) -> Vec<PathBuf> {
        self.open(Kind::Files, Ask::files("media", MEDIA_EXTENSIONS))
    }
    fn pick_folder(&mut self) -> Option<PathBuf> {
        self.one(Kind::Folder, Ask::default())
    }
    fn pick_songs(&mut self) -> Vec<PathBuf> {
        let songs = Ask::files("songs", &lumap_sources::audio::EXTENSIONS);
        self.open(Kind::Files, songs)
    }
    fn pick_mapping(&mut self) -> Option<PathBuf> {
        self.one(Kind::File, Ask::files("lumap mapping", &["toml"]))
    }
    fn save_mapping(&mut self, suggested_name: &str) -> Option<PathBuf> {
        let slug = crate::mappings::slugify(suggested_name);
        let ask = Ask::files("lumap mapping", &["toml"]).named(format!("{slug}.lumap-map.toml"));
        self.one(Kind::Save, ask)
    }
    fn pick_sound(&mut self) -> Option<PathBuf> {
        let sound = Ask::files("sound", &lumap_sources::audio::EXTENSIONS);
        self.one(Kind::File, sound)
    }
    fn pick_track(&mut self) -> Option<PathBuf> {
        self.one(Kind::File, Ask::files("track json", &["json"]))
    }
    fn pick_text_file(&mut self) -> Option<PathBuf> {
        let words = ["txt", "md", "ics", "lrc"];
        self.one(Kind::File, Ask::files("text, calendar or lyrics", &words))
    }
    fn pick_ffmpeg(&mut self) -> Option<PathBuf> {
        self.one(Kind::File, Ask::default())
    }
    fn pick_setlist(&mut self) -> Option<PathBuf> {
        self.one(Kind::File, Ask::files("lumap setlist", &["toml"]))
    }
    fn save_setlist(&mut self, suggested_name: &str) -> Option<PathBuf> {
        let ask = Ask::files("lumap setlist", &["toml"]).named(suggested_name);
        self.one(Kind::Save, ask)
    }
    fn pick_creator_film(&mut self) -> Option<PathBuf> {
        let mut extensions = MEDIA_EXTENSIONS.to_vec();
        extensions.push("json");
        self.one(
            Kind::File,
            Ask::files("Creator film or markers", &extensions),
        )
    }
}

/// Scripted dialogs for tests.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct FakeDialogs {
    /// Returned by the next `pick_project`.
    pub project: Option<PathBuf>,
    /// Returned by the next `save_project`.
    pub save: Option<PathBuf>,
    /// Returned by the next `pick_media`.
    pub media: Vec<PathBuf>,
    /// Returned by the next `pick_folder`.
    pub folder: Option<PathBuf>,
    /// Returned by the next `pick_songs`.
    pub songs: Vec<PathBuf>,
    /// Returned by the next `pick_mapping`.
    pub mapping_open: Option<PathBuf>,
    /// Returned by the next `save_mapping`.
    pub mapping_save: Option<PathBuf>,
    /// Returned by the next `pick_sound`.
    pub sound: Option<PathBuf>,
    /// Returned by the next `pick_track`.
    pub track: Option<PathBuf>,
    /// Returned by the next `pick_text_file`.
    pub text_file: Option<PathBuf>,
    /// Returned by the next `pick_setlist`.
    pub setlist_open: Option<PathBuf>,
    /// Returned by the next `save_setlist`.
    pub setlist_save: Option<PathBuf>,
    /// Returned by the next `pick_creator_film`.
    pub creator_film: Option<PathBuf>,
}

#[cfg(test)]
impl FileDialogs for FakeDialogs {
    fn pick_project(&mut self) -> Option<PathBuf> {
        self.project.take()
    }
    fn save_project(&mut self, _suggested: Option<&Path>) -> Option<PathBuf> {
        self.save.take()
    }
    fn pick_media(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.media)
    }
    fn pick_folder(&mut self) -> Option<PathBuf> {
        self.folder.take()
    }
    fn pick_songs(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.songs)
    }
    fn pick_mapping(&mut self) -> Option<PathBuf> {
        self.mapping_open.take()
    }
    fn save_mapping(&mut self, _suggested_name: &str) -> Option<PathBuf> {
        self.mapping_save.take()
    }
    fn pick_sound(&mut self) -> Option<PathBuf> {
        self.sound.take()
    }
    fn pick_track(&mut self) -> Option<PathBuf> {
        self.track.take()
    }
    fn pick_text_file(&mut self) -> Option<PathBuf> {
        self.text_file.take()
    }
    fn pick_setlist(&mut self) -> Option<PathBuf> {
        self.setlist_open.take()
    }
    fn save_setlist(&mut self, _suggested_name: &str) -> Option<PathBuf> {
        self.setlist_save.take()
    }
    fn pick_creator_film(&mut self) -> Option<PathBuf> {
        self.creator_film.take()
    }
}
