//! "Earlier versions..." in the Menu, and beside *Recover*: the copies lumap keeps of the open
//! show by itself (see `lumap_session::versions`), newest first, each with its picture, when it
//! is from, that it was played live and what putting it back changes. One click puts one back,
//! as one undo step; the window stays, says what was done and has the button that undoes it.
//!
//! The copies are read and their pictures drawn on a thread. Nothing is put back during a show
//! or while a scan runs, and the window goes when a show starts.

use super::Actions;
use crate::theme;
use eframe::egui::{self, RichText};
use lumap_session::state::{no_scan_words, Editor, PUT_BACK_STEP};
use lumap_session::versions::reader::{News, Reader, Row};
use lumap_session::versions::{Store, Why, NOT_SAVED};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The menu item, and the button beside *Recover*.
pub const MENU_ITEM: &str = "Earlier versions\u{2026}";
/// The window's heading.
pub const TITLE: &str = "Earlier versions";
/// The button that puts a version back.
pub const PUT_BACK: &str = "Put this one back";
/// The button that undoes it.
pub const UNDO: &str = "Undo putting it back";
/// The button that closes the window, and what Escape does.
pub const CLOSE: &str = "Close";
/// Said of a version that went live.
pub const PLAYED: &str = "Played live";
/// Said while there is none.
pub const NONE_YET: &str = "There is no earlier version of this show yet. lumap keeps one each \
     time you save over the show, and one each time you go live.";
/// Said after putting one back was undone.
pub const UNDONE: &str = "Undone: the show is as it was before.";

/// Why a version cannot be put back while a scan runs.
const SCANNING: &str = "A scan is running. Wait for it to finish, or stop it.";
/// Why no version can be put back while the list is read again: what it says is of the show as
/// it was before.
const READING: &str = "The list is being read again. Wait a moment.";
/// Why the version that is the show as it is now has nothing to put back.
const IS_OPEN: &str = "This is the show as it is now.";
/// The heading over the versions of the show the file held before.
const FORMER: &str = "Of the show this file held before";

/// The window, while it is open.
pub struct Open {
    /// Reads the versions; `None` for a show without a file.
    reader: Option<Reader>,
    /// The folder they are in.
    folder: PathBuf,
    /// What was read last, or why nothing was; `None` until it is.
    rows: Option<Result<Vec<Row>, String>>,
    /// They are being read, the first time or again: until then nothing is put back.
    reading: bool,
    /// The pictures drawn so far. `None` for one that cannot be.
    pictures: BTreeMap<PathBuf, Option<egui::TextureHandle>>,
    /// What the last button did, or why it did nothing.
    said: Option<Result<String, String>>,
    /// A scan ran when they were read: nothing is put back under one.
    scanning: bool,
    /// Set by a test, so that what the thread has read waits in `held`.
    #[cfg(test)]
    pub(in crate::editor) hold: bool,
    /// What a test keeps from the window.
    #[cfg(test)]
    pub(in crate::editor) held: Vec<News>,
}

/// What the panels ask the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Read the versions and open the window.
    List,
    /// Put the version in this file back; it is from then, in words.
    PutBack(PathBuf, String),
    /// Undo that.
    Undo,
}

/// What the button that puts back the version from `when` is called for a screen reader.
pub fn put_back_name(when: &str) -> String {
    format!("{PUT_BACK}: {when}")
}

/// The way in, for the Menu and the *Recover autosave?* question.
pub fn way_in(ui: &mut egui::Ui, actions: &mut Actions) -> bool {
    let clicked = ui
        .button(MENU_ITEM)
        .on_hover_text(
            "The copies lumap keeps of this show by itself, each with a picture. One click puts \
             one back.",
        )
        .clicked();
    if clicked {
        actions.versions = Some(Do::List);
    }
    clicked
}

/// The window, while there is something in `open`.
pub fn sheet(ctx: &egui::Context, editor: &Editor, open: &mut Option<Open>, actions: &mut Actions) {
    let Some(window) = open.as_mut() else {
        return;
    };
    window.take_news(ctx);
    let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 660.0);
    let max_h = (ctx.content_rect().height() - 260.0).clamp(120.0, 560.0);
    let undoable = editor
        .history
        .undo_label()
        .is_some_and(|step| step.starts_with(PUT_BACK_STEP));
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-earlier-versions"))
        .frame(theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(TITLE);
            ui.add_space(4.0);
            match &window.said {
                Some(Ok(done)) => {
                    theme::notice(ui, done, theme::SIGNAL);
                }
                Some(Err(why)) => {
                    theme::notice(ui, why, theme::DANGER);
                }
                None => {}
            }
            egui::ScrollArea::vertical()
                .max_height(max_h)
                .min_scrolled_height(max_h)
                .auto_shrink([false, !window.lists()])
                .show(ui, |ui| window.list(ui, actions));
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let shut = ui.button(CLOSE);
                if ui.memory(|m| m.focused().is_none()) {
                    shut.request_focus();
                }
                close = shut.clicked();
                if undoable && ui.button(UNDO).clicked() {
                    actions.versions = Some(Do::Undo);
                }
            });
        });
    if close || modal.should_close() {
        *open = None;
    }
}

impl Open {
    /// Starts reading the versions of the show open in `editor`.
    fn of(editor: &Editor, scanning: bool, ctx: &egui::Context) -> Self {
        let mut window = Self {
            reader: None,
            folder: PathBuf::new(),
            rows: None,
            reading: false,
            pictures: BTreeMap::new(),
            said: None,
            scanning,
            #[cfg(test)]
            hold: false,
            #[cfg(test)]
            held: Vec::new(),
        };
        window.read(editor, ctx);
        window
    }

    /// Reads them again, compared with the show as it is now. What was read before stays
    /// until then, and the pictures stay.
    fn read(&mut self, editor: &Editor, ctx: &egui::Context) {
        self.reading = editor.path.is_some();
        let Some(show) = editor.path.clone() else {
            self.reader = None;
            self.rows = Some(Err(NOT_SAVED.into()));
            return;
        };
        self.folder = Store::of(&show).folder().to_path_buf();
        let wake = ctx.clone();
        self.reader = Some(Reader::start(show, editor.as_saved_now(), move || {
            wake.request_repaint();
        }));
    }

    /// Takes in what the thread has read since the last frame.
    fn take_news(&mut self, ctx: &egui::Context) {
        let news: Vec<News> = self.reader.iter().flat_map(Reader::news).collect();
        #[cfg(test)]
        let news = self.held_back(news);
        for news in news {
            match news {
                News::Rows(rows) => {
                    self.rows = Some(rows);
                    self.reading = false;
                }
                News::Picture(file, drawn) => {
                    let texture = drawn.map(|picture| {
                        let size = [picture.width() as usize, picture.height() as usize];
                        let image = egui::ColorImage::from_rgba_unmultiplied(size, &picture);
                        ctx.load_texture("earlier-version", image, egui::TextureOptions::LINEAR)
                    });
                    self.pictures.insert(file, texture);
                }
            }
        }
    }

    /// `news` and what was held before it, or nothing while a test holds it.
    #[cfg(test)]
    fn held_back(&mut self, news: Vec<News>) -> Vec<News> {
        self.held.extend(news);
        if self.hold {
            Vec::new()
        } else {
            std::mem::take(&mut self.held)
        }
    }

    /// True while there are versions to list, or may be. The list is then as high as it can be,
    /// so the buttons under it stay where they are when it gains or loses one.
    fn lists(&self) -> bool {
        match &self.rows {
            None => true,
            Some(Ok(rows)) => !rows.is_empty(),
            Some(Err(_)) => false,
        }
    }

    /// Why no version at all can be put back just now.
    fn wait(&self) -> Option<&'static str> {
        if self.scanning {
            Some(SCANNING)
        } else {
            self.reading.then_some(READING)
        }
    }

    fn list(&self, ui: &mut egui::Ui, actions: &mut Actions) {
        let rows = match &self.rows {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Looking for earlier versions\u{2026}");
                });
                return;
            }
            Some(Err(why)) => {
                ui.label(why.as_str());
                return;
            }
            Some(Ok(rows)) if rows.is_empty() => {
                ui.label(NONE_YET);
                return;
            }
            Some(Ok(rows)) => rows,
        };
        ui.label(
            RichText::new(format!(
                "lumap keeps these by itself: the last {}, and one a day for {} days. They are \
                 in {}. Whoever you give that folder to can open them too.",
                lumap_session::versions::rule::LAST,
                lumap_session::versions::rule::DAYS,
                self.folder.display()
            ))
            .weak(),
        );
        let mut former = false;
        for row in rows {
            if row.former && !former {
                former = true;
                ui.add_space(8.0);
                ui.strong(FORMER);
                ui.label("Another show was saved over it. Putting one back puts that show here.");
            }
            ui.add_space(6.0);
            // By its file, so a press is never taken for one on the version that comes to stand
            // in its place.
            ui.push_id(&row.file, |ui| {
                theme::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.row(ui, row, actions);
                });
            });
        }
    }

    fn row(&self, ui: &mut egui::Ui, row: &Row, actions: &mut Actions) {
        // Beside the words where there is room for both, above them in a narrow window.
        let wide = ui.available_width() >= 420.0;
        let size = egui::vec2(160.0, 90.0);
        if wide {
            ui.horizontal_top(|ui| {
                self.picture(ui, row, size);
                ui.vertical(|ui| words(ui, row, self.wait(), actions));
            });
        } else {
            self.picture(ui, row, size);
            words(ui, row, self.wait(), actions);
        }
    }

    fn picture(&self, ui: &mut egui::Ui, row: &Row, size: egui::Vec2) {
        if let Some(Some(texture)) = self.pictures.get(&row.file) {
            let image = egui::Image::new((texture.id(), size));
            ui.add(image.alt_text(format!("The show from {}", row.when)));
            return;
        }
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, theme::TOKENS.radius_sm, theme::INK);
        let says = if self.pictures.contains_key(&row.file) || row.broken.is_some() {
            "No picture"
        } else {
            "Drawing\u{2026}"
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            says,
            egui::TextStyle::Small.resolve(ui.style()),
            theme::MUTED,
        );
    }
}

/// When a version is from, what it is and what it changes, and its button, greyed out while
/// there is something to `wait` for.
fn words(ui: &mut egui::Ui, row: &Row, wait: Option<&str>, actions: &mut Actions) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(row.when.as_str());
        if row.why == Why::Played {
            theme::pill(ui, PLAYED, true);
        }
    });
    if row.why == Why::PutBack {
        ui.label("What was open before an earlier version was put back.");
    }
    if let Some(why) = &row.broken {
        ui.label(why.as_str());
        return;
    }
    ui.label(row.what.as_str());
    if !row.no_scan.is_empty() {
        ui.colored_label(theme::WARNING, no_scan_words(&row.no_scan));
    }
    let why_not = wait.or(row.same.then_some(IS_OPEN));
    let can = why_not.is_none();
    let button = theme::primary_button_enabled(ui, can, PUT_BACK, why_not.unwrap_or_default());
    let name = put_back_name(&row.when);
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can, name.as_str()));
    if button.clicked() {
        actions.versions = Some(Do::PutBack(row.file.clone(), row.when.clone()));
    }
}

impl crate::editor::LumapApp {
    /// Runs what the window asked for: opens it, puts a version back or undoes that, and reads
    /// the list again after it.
    pub(in crate::editor) fn run_versions(&mut self, what: Do, ctx: &egui::Context) {
        let said = match what {
            Do::List => {
                self.panels.versions = Some(Open::of(&self.editor, self.scan.is_some(), ctx));
                return;
            }
            Do::PutBack(..) if self.scan.is_some() => Err(SCANNING.to_string()),
            Do::PutBack(file, when) => self
                .editor
                .put_back_version(&file, &when)
                .map(|()| self.editor.status.clone()),
            Do::Undo => {
                self.editor.undo();
                self.editor.status = UNDONE.into();
                Ok(UNDONE.into())
            }
        };
        if let Some(window) = &mut self.panels.versions {
            window.said = Some(said);
            window.scanning = self.scan.is_some();
            window.read(&self.editor, ctx);
        }
    }
}
