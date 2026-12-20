//! Native file dialogs (`rfd`) and headless fake dialogs for UI tests.

use std::path::{Path, PathBuf};

/// Native file dialogs, behind a trait so tests can script them.
pub trait FileDialogs {
    /// A box of the same kind to open on a thread of its own, so the projector windows keep
    /// drawing while somebody picks a file; `None` opens it on the drawing thread (scripted
    /// boxes answer at once, and some systems open boxes on that thread only).
    fn worker(&self) -> Option<Box<dyn FileDialogs + Send>> {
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
}

/// Runs a native file dialog, telling the stall guard we are waiting for a person when the OS
/// requires the dialog to block the main thread.
fn run_native<T>(open: impl FnOnce() -> T) -> T {
    let _waiting = lumap_sources::live_input::os::file_dialogs_require_main_thread()
        .then(crate::watchdog::ForAPerson::wait);
    open()
}

/// Native picker used on a worker thread (or on the main thread when the OS requires it).
#[derive(Debug, Default)]
pub struct NativeDialogs;

impl FileDialogs for NativeDialogs {
    fn worker(&self) -> Option<Box<dyn FileDialogs + Send>> {
        let on_a_thread = !lumap_sources::live_input::os::file_dialogs_require_main_thread();
        on_a_thread.then(|| Box::new(NativeDialogs) as Box<dyn FileDialogs + Send>)
    }
    fn pick_project(&mut self) -> Option<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("lumap project", &["toml"])
                .pick_file()
        })
    }
    fn save_project(&mut self, suggested: Option<&Path>) -> Option<PathBuf> {
        run_native(|| {
            let mut d = rfd::FileDialog::new().add_filter("lumap project", &["toml"]);
            if let Some(p) = suggested {
                if let Some(dir) = p.parent() {
                    d = d.set_directory(dir);
                }
                if let Some(name) = p.file_name() {
                    d = d.set_file_name(name.to_string_lossy());
                }
            } else {
                d = d.set_file_name("show.lumap.toml");
            }
            d.save_file()
        })
    }
    fn pick_media(&mut self) -> Vec<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("media", super::super::state::MEDIA_EXTENSIONS)
                .pick_files()
                .unwrap_or_default()
        })
    }
    fn pick_folder(&mut self) -> Option<PathBuf> {
        run_native(|| rfd::FileDialog::new().pick_folder())
    }
    fn pick_songs(&mut self) -> Vec<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("songs", &lumap_sources::audio::EXTENSIONS)
                .pick_files()
                .unwrap_or_default()
        })
    }
    fn pick_mapping(&mut self) -> Option<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("lumap mapping", &["toml"])
                .pick_file()
        })
    }
    fn save_mapping(&mut self, suggested_name: &str) -> Option<PathBuf> {
        let slug = crate::mappings::slugify(suggested_name);
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("lumap mapping", &["toml"])
                .set_file_name(format!("{slug}.lumap-map.toml"))
                .save_file()
        })
    }
    fn pick_sound(&mut self) -> Option<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("sound", &lumap_sources::audio::EXTENSIONS)
                .pick_file()
        })
    }
    fn pick_track(&mut self) -> Option<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("track json", &["json"])
                .pick_file()
        })
    }
    fn pick_text_file(&mut self) -> Option<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("text, calendar or lyrics", &["txt", "md", "ics", "lrc"])
                .pick_file()
        })
    }
    fn pick_ffmpeg(&mut self) -> Option<PathBuf> {
        run_native(|| rfd::FileDialog::new().pick_file())
    }
    fn pick_setlist(&mut self) -> Option<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("lumap setlist", &["toml"])
                .pick_file()
        })
    }
    fn save_setlist(&mut self, suggested_name: &str) -> Option<PathBuf> {
        run_native(|| {
            rfd::FileDialog::new()
                .add_filter("lumap setlist", &["toml"])
                .set_file_name(suggested_name)
                .save_file()
        })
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
}
