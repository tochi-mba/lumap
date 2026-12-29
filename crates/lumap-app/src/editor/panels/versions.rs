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
/// Why a version cannot be put back while the list is being read again.
const READING: &str = "Updating the list\u{2026}";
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
    /// What was read, or why nothing was; `None` until the first read arrives.
    rows: Option<Result<Vec<Row>, String>>,
    /// True while a background read is in flight (keeps existing rows visible).
    reading: bool,
    /// The pictures drawn so far. `None` for one that cannot be.
    pictures: BTreeMap<PathBuf, Option<egui::TextureHandle>>,
    /// What the last button did, or why it did nothing.
    said: Option<Result<String, String>>,
    /// A scan ran when they were read: nothing is put back under one.
    scanning: bool,
    /// Test hook to hold back background news until released.
    #[cfg(test)]
    pub(crate) hold_news: std::sync::Arc<std::sync::atomic::AtomicBool>,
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
    let id = egui::Id::unique("lumap-earlier-versions");
    let top = ((ctx.content_rect().height() - (max_h + 180.0)) * 0.5).max(24.0);
    let area = egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, top));
    let modal = egui::Modal::new(id)
        .area(area)
        .frame(theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_width(max_w);
            ui.heading(TITLE);
            ui.add_space(6.0);
            // Keep Close and Undo above the list so they never jump when rows arrive or vanish.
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
            ui.add_space(6.0);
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
                .show(ui, |ui| window.list(ui, actions));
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
            hold_news: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        window.read(editor, ctx);
        window
    }

    /// Reads them again, compared with the show as it is now. Existing rows and pictures stay
    /// visible until the new rows arrive so the list never collapses under the pointer.
    fn read(&mut self, editor: &Editor, ctx: &egui::Context) {
        let Some(show) = editor.path.clone() else {
            self.reader = None;
            self.reading = false;
            self.rows = Some(Err(NOT_SAVED.into()));
            return;
        };
        self.folder = Store::of(&show).folder().to_path_buf();
        self.reading = true;
        let wake = ctx.clone();
        self.reader = Some(Reader::start(show, editor.as_saved_now(), move || {
            wake.request_repaint();
        }));
    }

    /// Whether a background read is still in flight.
    #[cfg(test)]
    pub(crate) fn reading(&self) -> bool {
        self.reading
    }

    /// Drains background reader messages without stepping egui's simulated frame clock.
    #[cfg(test)]
    pub(crate) fn poll_news(&mut self, ctx: &egui::Context) {
        self.take_news(ctx);
    }

    /// Takes in what the thread has read since the last frame.
    fn take_news(&mut self, ctx: &egui::Context) {
        #[cfg(test)]
        if self.hold_news.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        for news in self.reader.iter().flat_map(Reader::news) {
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
            theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.row(ui, row, actions);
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
                ui.vertical(|ui| words(ui, row, self.scanning, self.reading, actions));
            });
        } else {
            self.picture(ui, row, size);
            words(ui, row, self.scanning, self.reading, actions);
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

/// When a version is from, what it is and what it changes, and its button.
fn words(ui: &mut egui::Ui, row: &Row, scanning: bool, reading: bool, actions: &mut Actions) {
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
    let why_not = if scanning {
        SCANNING
    } else if reading {
        READING
    } else {
        IS_OPEN
    };
    let can = !scanning && !reading && !row.same;
    let button = theme::primary_button_enabled(ui, can, PUT_BACK, why_not);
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
