//! *Pack to send...* in the Menu: the show and all it plays, put into one new folder that opens
//! on another computer (see `lumap_session::pack`). The window says what goes and what does not
//! before anything is written; the open show is not changed and does not move to the pack.
//! Looking and copying run on threads of their own, so the wall keeps drawing.

use super::super::super::{Editor, LumapApp};
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_session::pack::{self, Plan, Progress, Show};
use lumap_session::scan::unused::size_words;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

/// The menu item.
pub const MENU_ITEM: &str = "Pack to send\u{2026}";
/// The window's heading.
pub const TITLE: &str = "Pack to send";
/// The button that asks for a place and packs there.
pub const PACK: &str = "Choose where and pack\u{2026}";
/// The button that stops a pack part-way.
pub const STOP: &str = "Stop";
/// The button that opens the pack's folder.
pub const SHOW: &str = "Show in folder";
/// What the tick for the room scans begins with; their size follows.
pub const WITH_SCAN: &str = "Include the room scan";
/// Under that tick.
const SCAN_WORDS: &str = "It holds pictures of your room. Without it the show still plays, but \
     what is drawn from the scan (room effects, room views) stays empty until the room is \
     scanned on the other computer.";
/// Said when the show goes live, or another is opened, before the pack is done.
pub const CUT_SHORT: &str = "Packing was stopped, and nothing was packed.";

/// Work on a thread of its own, told to stop when nobody waits for it any more.
struct Work<T> {
    progress: Arc<Progress>,
    reply: Receiver<T>,
}

impl<T: Send + 'static> Work<T> {
    fn start(run: impl FnOnce(&Progress) -> T + Send + 'static) -> Result<Self, String> {
        let progress = Arc::new(Progress::default());
        let theirs = Arc::clone(&progress);
        let (tx, reply) = sync_channel(1);
        std::thread::Builder::new()
            .name("lumap-pack".into())
            .spawn(move || {
                let _ = tx.send(run(&theirs));
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { progress, reply })
    }
}

impl<T> Drop for Work<T> {
    fn drop(&mut self) {
        self.progress.stop.store(true, Ordering::Relaxed);
    }
}

/// How far the window is.
enum Stage {
    /// The show's files are being looked at: without its scans, and with them.
    Looking(Work<[Plan; 2]>),
    /// The person reads what goes.
    Asking,
    /// The pack is being made.
    Packing(Work<Result<PathBuf, String>>),
    /// The pack is in this folder, or why there is none.
    Done(Result<PathBuf, String>),
}

/// The window, while it is open.
pub struct Sheet {
    /// The show it was opened for.
    session: u64,
    stage: Stage,
    plans: Option<Arc<[Plan; 2]>>,
    with_scan: bool,
    /// The person asked to pack: a folder is to be chosen.
    asks_where: bool,
}

impl Sheet {
    fn open(editor: &Editor) -> Result<Self, String> {
        let show: Show = editor.show_to_send()?;
        let look = Work::start(move |_| [Plan::of(&show, false), Plan::of(&show, true)])?;
        Ok(Self {
            session: editor.session_id,
            stage: Stage::Looking(look),
            plans: None,
            with_scan: false,
            asks_where: false,
        })
    }

    /// Starts the pack in a new folder in `parent`.
    fn pack_in(&mut self, parent: PathBuf) {
        let Some(plans) = self.plans.clone() else {
            return;
        };
        let which = usize::from(self.with_scan);
        let work = Work::start(move |progress| {
            let plan = &plans[which];
            let to = plan.free_folder(&parent);
            pack::write(plan, &to, progress).map(|()| to)
        });
        self.stage = match work {
            Ok(work) => Stage::Packing(work),
            Err(e) => Stage::Done(Err(e)),
        };
    }

    /// Takes what the thread at work has sent.
    fn poll(&mut self) {
        let broke = || Stage::Done(Err("Packing stopped before it was finished.".into()));
        let next = match &self.stage {
            Stage::Looking(work) => match work.reply.try_recv() {
                Ok(plans) => {
                    self.plans = Some(Arc::new(plans));
                    Some(Stage::Asking)
                }
                Err(TryRecvError::Disconnected) => Some(broke()),
                Err(TryRecvError::Empty) => None,
            },
            Stage::Packing(work) => match work.reply.try_recv() {
                Ok(done) => Some(Stage::Done(done)),
                Err(TryRecvError::Disconnected) => Some(broke()),
                Err(TryRecvError::Empty) => None,
            },
            Stage::Asking | Stage::Done(_) => None,
        };
        if let Some(next) = next {
            self.stage = next;
        }
    }
}

/// The menu item. True when it was chosen.
pub fn way_in(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState) -> bool {
    let chosen = ui
        .button(MENU_ITEM)
        .on_hover_text(
            "Put this show and the pictures, films and songs it plays into one new folder, to \
             open on another computer",
        )
        .clicked();
    if chosen {
        match Sheet::open(editor) {
            Ok(sheet) => state.pack = Some(sheet),
            Err(why) => state.error = Some(why),
        }
    }
    chosen
}

/// The window, while there is something in `open`. A show that goes live, or another show,
/// ends it.
pub fn sheet(
    ctx: &egui::Context,
    editor: &mut Editor,
    open: &mut Option<Sheet>,
    actions: &mut Actions,
) {
    let Some(sheet) = open.as_mut() else {
        return;
    };
    sheet.poll();
    if editor.show_mode || editor.session_id != sheet.session {
        if matches!(sheet.stage, Stage::Packing(_)) {
            editor.status = CUT_SHORT.into();
        }
        *open = None;
        return;
    }
    if matches!(sheet.stage, Stage::Looking(_) | Stage::Packing(_)) {
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    let screen = ctx.content_rect();
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-pack-to-send"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width((screen.width() - 48.0).clamp(280.0, 480.0));
            ui.heading(TITLE);
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height((screen.height() - 220.0).max(80.0))
                .show(ui, |ui| close = page(ui, sheet, actions));
        });
    // A click beside the window does not throw away a pack that is half made: Stop does.
    if close || (modal.should_close() && !matches!(sheet.stage, Stage::Packing(_))) {
        *open = None;
    }
}

/// What the window says now. True when it is to close.
fn page(ui: &mut egui::Ui, sheet: &mut Sheet, actions: &mut Actions) -> bool {
    match (&sheet.stage, sheet.plans.clone()) {
        (Stage::Looking(_), _) => {
            ui.label("Looking at the show's files\u{2026}");
            ui.add_space(10.0);
            ui.button("Cancel").clicked()
        }
        (Stage::Packing(work), plans) => {
            let whole = plans.map_or(1, |p| p[usize::from(sheet.with_scan)].bytes().max(1));
            let done = work.progress.done.load(Ordering::Relaxed);
            ui.label(format!(
                "Packing: {} of {}",
                size_words(done),
                size_words(whole)
            ));
            ui.add(egui::ProgressBar::new((done as f64 / whole as f64) as f32));
            ui.add_space(10.0);
            if ui.button(STOP).clicked() {
                // The thread says so once what it wrote is gone again.
                work.progress.stop.store(true, Ordering::Relaxed);
            }
            false
        }
        (Stage::Done(done), _) => finished(ui, done, actions),
        (Stage::Asking, Some(plans)) => asking(ui, sheet, &plans),
        (Stage::Asking, None) => true,
    }
}

/// What goes and what does not. True when the window is to close.
fn asking(ui: &mut egui::Ui, sheet: &mut Sheet, plans: &[Plan; 2]) -> bool {
    let plan = &plans[usize::from(sheet.with_scan)];
    ui.label(RichText::new(plan.summary()).strong());
    if let Some(missing) = plan.missing_words() {
        crate::theme::notice(ui, &missing, crate::theme::DANGER);
    }
    for sentence in &plan.left_out {
        ui.label(sentence);
    }
    if let Some(bytes) = plan.scan_bytes {
        ui.add_space(4.0);
        let words = format!("{WITH_SCAN} ({})", size_words(bytes));
        ui.checkbox(&mut sheet.with_scan, words);
        ui.label(RichText::new(SCAN_WORDS).weak().small());
    }
    if !plan.files.is_empty() {
        ui.collapsing("What goes", |ui| {
            for file in &plan.files {
                ui.label(RichText::new(file.from.display().to_string()).small());
            }
        });
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new("Your show stays as it is and where it is. The pack is a copy.")
            .weak()
            .small(),
    );
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        sheet.asks_where |= crate::theme::primary_button(ui, PACK).clicked();
        ui.button("Cancel").clicked()
    })
    .inner
}

/// Where the pack is, or why there is none. True when the window is to close.
fn finished(ui: &mut egui::Ui, done: &Result<PathBuf, String>, actions: &mut Actions) -> bool {
    let made: Option<&Path> = match done {
        Ok(to) => {
            let said = format!("Packed to {}.", to.display());
            crate::theme::notice(ui, &said, crate::theme::SIGNAL);
            Some(to)
        }
        Err(why) => {
            crate::theme::notice(ui, why, crate::theme::DANGER);
            None
        }
    };
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        if let Some(to) = made {
            if crate::theme::primary_button(ui, SHOW).clicked() {
                actions.open_folder = Some(to.to_path_buf());
            }
        }
        ui.button("Close").clicked()
    })
    .inner
}

impl LumapApp {
    /// Asks where the pack goes, once its window wants to know, and packs there.
    pub(in crate::editor) fn choose_pack_place(&mut self) {
        let sheet = self.panels.pack.as_mut();
        if !sheet.is_some_and(|s| std::mem::take(&mut s.asks_where)) {
            return;
        }
        self.choose(
            |dialogs| dialogs.pick_folder(),
            |app, answer| {
                if let (Some(parent), Some(sheet)) = (answer, &mut app.panels.pack) {
                    if matches!(sheet.stage, Stage::Asking) {
                        sheet.pack_in(parent);
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Sheet, Stage, Work, CUT_SHORT, STOP};
    use crate::editor::ui_tests::{click, harness, settings_guard, settle};
    use crate::editor::Editor;
    use lumap_core::project::demo_project;
    use lumap_session::pack::{Progress, STOPPED};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    /// The window over a pack that goes on until it is told to stop, and whether it was.
    fn packing(session: u64) -> (Sheet, Arc<AtomicBool>) {
        let stopped = Arc::new(AtomicBool::new(false));
        let told = Arc::clone(&stopped);
        let forever = move |progress: &Progress| -> Result<PathBuf, String> {
            for _ in 0..5000 {
                if progress.stop.load(Ordering::Relaxed) {
                    told.store(true, Ordering::Relaxed);
                    return Err(STOPPED.into());
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Err("never told to stop".into())
        };
        let sheet = Sheet {
            session,
            stage: Work::start(forever).map_or_else(|e| Stage::Done(Err(e)), Stage::Packing),
            plans: None,
            with_scan: false,
            asks_where: false,
        };
        (sheet, stopped)
    }

    fn wait(until: impl Fn() -> bool) -> bool {
        (0..1000).any(|_| {
            std::thread::sleep(Duration::from_millis(2));
            until()
        })
    }

    #[test]
    fn stop_stops_a_pack_and_so_does_going_live() {
        use egui_kittest::kittest::Queryable as _;
        let _settings = settings_guard();
        let mut h = harness(Editor::new(demo_project(), None));
        let session = h.state().editor.session_id;

        let (sheet, stopped) = packing(session);
        h.state_mut().panels.pack = Some(sheet);
        settle(&mut h);
        // Escape does not throw it away.
        h.key_press(eframe::egui::Key::Escape);
        settle(&mut h);
        assert!(h.state().panels.pack.is_some() && !stopped.load(Ordering::Relaxed));
        click(&mut h, STOP);
        assert!(wait(|| stopped.load(Ordering::Relaxed)));
        let said = (0..500).any(|_| {
            h.step();
            h.query_by_label(STOPPED).is_some()
        });
        assert!(said, "the window does not say it stopped");
        click(&mut h, "Close");
        assert!(h.state().panels.pack.is_none());

        let (sheet, stopped) = packing(session);
        h.state_mut().panels.pack = Some(sheet);
        h.state_mut().editor.enter_show_mode();
        settle(&mut h);
        assert!(h.state().panels.pack.is_none());
        assert_eq!(h.state().editor.status, CUT_SHORT);
        assert!(wait(|| stopped.load(Ordering::Relaxed)));
    }
}
