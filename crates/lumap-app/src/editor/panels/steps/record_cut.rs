//! The takes browser and the beat cut, under the Show step's recording card: the show's takes
//! on disk, each take's cameras with the wide one marked, how quiet a bar must be to count as
//! quiet, a picture of the planned cut over the music's bars, and making it on a thread with
//! its progress and a cancel.

use super::super::super::record::montage::{self, Choice, Plan, Progress, Uncuttable};
use super::super::super::record::takes::{self, Listed, Sizes, Take};
use super::super::super::Editor;
use super::super::confirm_delete::{Answer, ConfirmDelete};
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::cut_plan::bars_of_score;

/// The section's header.
pub const HEADER: &str = "Takes and beat cut";
/// The button that makes the cut.
pub const MAKE: &str = "Make the beat cut";
/// The button that gives it up.
pub const CANCEL: &str = "Cancel the cut";
/// The button that lists the takes again.
pub const RESCAN: &str = "Look for takes again";
/// The slider for the quiet threshold.
pub const QUIET: &str = "Quiet below";
/// The choice to leave quiet bars out.
pub const LEAVE_OUT: &str = "Leave out quiet bars";
/// The picture of the planned cut.
pub const PREVIEW: &str = "Beat cut preview";

/// What the panel says while the recording folders are read.
pub const LOOKING: &str = "Looking for takes in the recording folders.";
/// What it says when reading them takes too long.
pub const NOT_ANSWERING: &str = "The recording folder is not answering, so the takes listed \
     may be out of date. Look for takes again to try once more.";
/// Why a take's line offers no delete yet.
pub const NOT_LISTED: &str = "lumap has not listed this take yet. Open Takes and beat cut, or \
     look for takes again, and it can be deleted once it is listed.";

/// What the panel asks of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutAsk {
    /// List the show's takes.
    Scan,
    /// Make the planned cut.
    Make,
    /// Give up the cut being made.
    Cancel,
}

/// Whether the recording folders are being read, off the frame loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reading {
    /// Nothing is being read.
    #[default]
    Idle,
    /// The takes are being looked for.
    Looking,
    /// The folders have not answered for too long.
    NotAnswering,
}

/// A confirmed delete, for the app to carry out off the frame loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Removal {
    /// The take, as the last scan listed it.
    pub take: Take,
    /// Its beat cut goes too.
    pub with_cut: bool,
    /// The files being written or read when it was confirmed.
    pub busy: Vec<std::path::PathBuf>,
}

/// The takes browser's state.
#[derive(Debug, Clone, Default)]
pub struct CutPanel {
    /// The show's takes, newest first.
    pub takes: Vec<Take>,
    /// What deleting each of them frees, measured by the scan that listed it.
    pub sizes: Vec<Sizes>,
    /// Whether the recording folders are being read now.
    pub looking: Reading,
    /// A confirmed delete the app has yet to start.
    pub remove: Option<Removal>,
    /// The takes have been looked for since the section was first opened.
    pub scanned: bool,
    /// The take chosen.
    pub selected: usize,
    /// The operator's choices.
    pub choice: Choice,
    /// The cut of the chosen take as planned, or why it cannot be cut; `None` with no take.
    pub plan: Option<Result<Plan, Uncuttable>>,
    /// How the cut being made (or the last one) is coming along.
    pub progress: Option<Progress>,
    /// What the panel asked for this frame.
    pub ask: Option<CutAsk>,
    /// A take waiting for the person to confirm its delete.
    pub delete: Option<DeleteTake>,
    /// Files deleted since the app started, so the last recording's line stops offering one.
    pub deleted: Vec<std::path::PathBuf>,
    /// How the last delete went.
    pub note: Option<String>,
    /// The plan wants making again.
    dirty: bool,
}

impl CutPanel {
    /// The takes found, in place of the last list; the same take stays chosen where it can.
    pub fn set_takes(&mut self, listed: Vec<Listed>) {
        let (takes, sizes): (Vec<Take>, Vec<Sizes>) =
            listed.into_iter().map(|l| (l.take, l.sizes)).unzip();
        self.sizes = sizes;
        let was = self.take().map(|t| (t.folder.clone(), t.number));
        self.selected = was
            .and_then(|(folder, number)| {
                takes
                    .iter()
                    .position(|t| t.folder == folder && t.number == number)
            })
            .unwrap_or(0);
        self.takes = takes;
        self.scanned = true;
        self.dirty = true;
    }

    /// The take chosen.
    pub fn take(&self) -> Option<&Take> {
        self.takes.get(self.selected)
    }

    /// The delete dialog for the listed take that `file` (one of its films, or its cut) belongs
    /// to, with the sizes its scan measured; `None` when no scan has listed it. Reads nothing
    /// from the disk.
    #[must_use]
    pub fn delete_of(&self, file: &std::path::Path) -> Option<DeleteTake> {
        let i = self.takes.iter().position(|t| {
            t.angles.iter().any(|a| a.file == file) || t.cut.as_deref() == Some(file)
        })?;
        Some(DeleteTake::of_listed(
            &self.takes[i],
            self.sizes.get(i).copied().unwrap_or_default(),
        ))
    }

    /// True while a cut is being made.
    pub fn busy(&self) -> bool {
        self.progress.as_ref().is_some_and(|p| !p.stage.over())
    }

    /// Plans the chosen take's cut again over the show's music.
    fn replan(&mut self, editor: &Editor) {
        self.dirty = false;
        let Some(take) = self.take() else {
            self.plan = None;
            return;
        };
        let score = editor.project.beatmap.score(&editor.project.soundtrack);
        let bars = bars_of_score(&score);
        let show = super::super::super::record::files::clean_name(&editor.project.name);
        self.plan = Some(montage::plan(take, &show, &bars, self.choice));
    }

    /// What the take list calls take `i`: its name, and its folder when another take has the
    /// same number.
    fn label(&self, i: usize) -> String {
        let take = &self.takes[i];
        let twin = self
            .takes
            .iter()
            .enumerate()
            .any(|(j, t)| j != i && t.number == take.number);
        if twin {
            format!("{} in {}", take.name(), takes::folder_name(take))
        } else {
            take.name()
        }
    }
}

/// A take and the dialog that asks before it is deleted.
#[derive(Debug, Clone, PartialEq)]
pub struct DeleteTake {
    /// The take.
    pub take: Take,
    /// The dialog.
    pub confirm: ConfirmDelete,
}

impl DeleteTake {
    /// Asks about `take` as a scan listed it, with what that scan measured deleting it frees.
    #[must_use]
    pub fn of_listed(take: &Take, sizes: Sizes) -> Self {
        let take = take.clone();
        let name = take.angles.first().map_or_else(String::new, |a| {
            let more = take.angles.len() - 1;
            let main = takes::file_name(&a.file);
            if more == 0 {
                main
            } else {
                format!("{main} and {more} more camera films")
            }
        });
        let mut confirm = ConfirmDelete::new(format!("Delete {}?", take.name()), name, sizes.films);
        if take.cut.is_some() {
            confirm = confirm.with_extra(DELETE_CUT_TOO, sizes.cut);
        }
        Self { take, confirm }
    }
}

/// The check box that deletes the take's beat cut with it.
pub const DELETE_CUT_TOO: &str = "Delete its beat cut too";
/// Why a take cannot be deleted now.
pub const TAKE_IN_USE: &str =
    "This take is being recorded or cut. It can be deleted when that is over.";

/// The files being written or read now: the recording under way, and the chosen take's films
/// while a cut is made from them.
fn busy_files(state: &PanelState) -> Vec<std::path::PathBuf> {
    let mut busy: Vec<std::path::PathBuf> = Vec::new();
    if state.record.active() || state.record.sounding {
        busy.extend(state.record.file.clone());
        // The music is laid under the last take's film after the recorder is off again.
        busy.extend(state.record.last.iter().flat_map(|l| l.files.clone()));
    }
    if state.cut.busy() {
        if let Some(take) = state.cut.take() {
            busy.extend(take.angles.iter().map(|a| a.file.clone()));
        }
    }
    busy
}

/// The delete dialog, while a take waits for it.
fn delete_dialog(ctx: &egui::Context, state: &mut PanelState) {
    let busy = busy_files(state);
    let Some(pending) = state.cut.delete.as_mut() else {
        return;
    };
    let refused = takes::in_use(&pending.take, &busy).then_some(TAKE_IN_USE);
    let Some(answer) = pending.confirm.show(ctx, refused) else {
        return;
    };
    let take = pending.take.clone();
    state.cut.delete = None;
    if let Answer::Delete { extra } = answer {
        // The files are removed off the frame loop, and the takes listed again after.
        state.cut.note = Some(format!("Deleting {}.", take.name()));
        state.cut.remove = Some(Removal {
            take,
            with_cut: extra,
            busy,
        });
    }
}

/// While the recording folders are read: that lumap is looking, or that they do not answer.
fn looking(ui: &mut egui::Ui, state: &PanelState) {
    let text = match state.cut.looking {
        Reading::Idle => return,
        Reading::Looking => LOOKING,
        Reading::NotAnswering => NOT_ANSWERING,
    };
    ui.label(RichText::new(text).weak().small());
}

/// The section, under the recording card.
pub fn section(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, actions: &mut Actions) {
    delete_dialog(ui.ctx(), state);
    egui::CollapsingHeader::new(HEADER)
        .id_salt("lumap-beat-cut")
        .default_open(false)
        .show(ui, |ui| {
            if !state.cut.scanned {
                state.cut.scanned = true;
                state.cut.ask = Some(CutAsk::Scan);
            }
            body(ui, editor, state, actions);
        });
}

fn body(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, actions: &mut Actions) {
    let on_air = editor.show_mode || state.record.active();
    let busy = state.cut.busy();
    if state.cut.takes.is_empty() {
        if state.cut.looking != Reading::Looking {
            ui.label(
                RichText::new(
                    "No takes of this show yet. Record now while its music plays, and its \
                     takes can be cut to the beat here.",
                )
                .weak()
                .small(),
            );
        }
        looking(ui, state);
        note(ui, state);
        rescan(ui, state, busy);
        return;
    }
    // The list found last stays while the folders are read again.
    looking(ui, state);
    note(ui, state);
    choose_take(ui, state, busy);
    film(ui, state, actions);
    cameras(ui, state, busy);
    choices(ui, state, busy);
    if state.cut.dirty {
        state.cut.replan(editor);
    }
    match &state.cut.plan {
        Some(Ok(plan)) => {
            preview(ui, plan);
            let s = plan.summary;
            ui.label(
                RichText::new(format!(
                    "{} bars ({} quiet), {} pieces, {} cuts: the cut runs {}.",
                    s.bars,
                    s.quiet,
                    s.pieces,
                    s.cuts,
                    super::super::super::record::clock(s.seconds)
                ))
                .small(),
            );
        }
        Some(Err(why)) => {
            ui.label(RichText::new(why.text()).weak().small());
        }
        None => {}
    }
    make(ui, state, on_air, busy);
    finished(ui, state, actions);
    rescan(ui, state, busy);
}

/// The take list.
fn choose_take(ui: &mut egui::Ui, state: &mut PanelState, busy: bool) {
    let cut = &mut state.cut;
    let current = cut.label(cut.selected.min(cut.takes.len() - 1));
    let mut chosen = cut.selected;
    ui.add_enabled_ui(!busy, |ui| {
        egui::ComboBox::from_label("Take")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for i in 0..cut.takes.len() {
                    ui.selectable_value(&mut chosen, i, cut.label(i));
                }
            })
            .response
            .on_hover_text("The takes of this show in the recording folders, newest first")
            .on_disabled_hover_text("The take cannot change while its cut is being made.");
    });
    if chosen != cut.selected {
        cut.selected = chosen;
        cut.dirty = true;
    }
}

/// How the last delete went.
fn note(ui: &mut egui::Ui, state: &PanelState) {
    if let Some(note) = &state.cut.note {
        ui.label(RichText::new(note).weak().small());
    }
}

/// The chosen take's film, with its menu (show it, copy its path, delete it).
fn film(ui: &mut egui::Ui, state: &mut PanelState, actions: &mut Actions) {
    let Some(file) = state
        .cut
        .take()
        .and_then(|t| t.angles.first())
        .map(|a| a.file.clone())
    else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        let line = ui.add(
            egui::Label::new(RichText::new(film_label(&file)).small()).sense(egui::Sense::click()),
        );
        super::music_menus::take_menu(ui, &line, "this take", actions, &file, state);
    });
}

/// What the chosen take's film line says.
#[must_use]
pub fn film_label(file: &std::path::Path) -> String {
    format!("Film: {}", takes::file_name(file))
}

/// Each camera of the take, with the wide one marked and, with several, how each lines up with
/// the show's camera's film (where it saw the projectors' sync flash, and its offset).
fn cameras(ui: &mut egui::Ui, state: &mut PanelState, busy: bool) {
    let cut = &mut state.cut;
    let selected = cut.selected;
    let Some(take) = cut.takes.get_mut(selected) else {
        return;
    };
    let several = take.angles.len() > 1;
    let mut wide = None;
    for (i, angle) in take.angles.iter().enumerate() {
        let mut on = angle.wide;
        ui.horizontal(|ui| {
            let response = ui
                .add_enabled(
                    several && !busy,
                    egui::Checkbox::new(&mut on, format!("Wide: {}", angle.label)),
                )
                .on_hover_text("The camera that frames the whole wall: quiet bars hold it")
                .on_disabled_hover_text(if busy {
                    "The cameras cannot change while the cut is being made."
                } else {
                    "With one camera, its film is the wide one."
                });
            if response.changed() && on {
                wide = Some(i);
            }
            if several {
                ui.label(RichText::new(angle.sync_text()).weak().small())
                    .on_hover_text(
                        "How this camera's film lines up with the show camera's: where it saw \
                         the projectors' sync flash, and how many seconds on its film runs. \
                         Its pieces of the cut are trimmed that far on.",
                    );
            }
        });
    }
    if let Some(w) = wide {
        for (i, angle) in take.angles.iter_mut().enumerate() {
            angle.wide = i == w;
        }
        cut.dirty = true;
    }
}

/// The quiet threshold and whether quiet bars are left out.
fn choices(ui: &mut egui::Ui, state: &mut PanelState, busy: bool) {
    let cut = &mut state.cut;
    let mut choice = cut.choice;
    ui.add_enabled_ui(!busy, |ui| {
        ui.add(egui::Slider::new(&mut choice.quiet, 0.0..=1.0).text(QUIET))
            .on_hover_text("Bars quieter than this hold the wide camera, or are left out")
            .on_disabled_hover_text("The threshold cannot change while the cut is being made.");
        ui.checkbox(&mut choice.leave_out_quiet, LEAVE_OUT)
            .on_hover_text("Only the loud bars: a short highlight of the show")
            .on_disabled_hover_text("This cannot change while the cut is being made.");
    });
    if choice != cut.choice {
        cut.choice = choice;
        cut.dirty = true;
    }
}

/// The button that makes the cut, or the progress of the one being made.
fn make(ui: &mut egui::Ui, state: &mut PanelState, on_air: bool, busy: bool) {
    let cut = &mut state.cut;
    if busy {
        if let Some(progress) = &cut.progress {
            ui.add(egui::ProgressBar::new(progress.share()).text(progress.text()));
        }
        if crate::theme::danger_button(ui, CANCEL)
            .on_hover_text("Gives the cut up; nothing is left of it")
            .clicked()
        {
            cut.ask = Some(CutAsk::Cancel);
        }
        return;
    }
    let why = match &cut.plan {
        _ if on_air => Some("The cut waits until the show and its recording end."),
        Some(Ok(_)) => None,
        Some(Err(why)) => Some(why.text()),
        None => Some("Choose a take first."),
    };
    if ui
        .add_enabled(why.is_none(), egui::Button::new(MAKE))
        .on_hover_text(
            "Copies the take's pieces on the bars and joins them, with the music, into \
             '<show> - take NN - cut.mp4' beside it. Nothing is encoded again.",
        )
        .on_disabled_hover_text(why.unwrap_or_default())
        .clicked()
    {
        cut.ask = Some(CutAsk::Make);
    }
}

/// How the last cut went, and the chosen take's cut when it has one.
fn finished(ui: &mut egui::Ui, state: &mut PanelState, actions: &mut Actions) {
    if let Some(progress) = state.cut.progress.as_ref().filter(|p| p.stage.over()) {
        ui.label(RichText::new(progress.text()).weak().small());
    }
    let Some(file) = state.cut.take().and_then(|t| t.cut.clone()) else {
        return;
    };
    let name = file.file_name().map_or_else(
        || file.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    ui.horizontal_wrapped(|ui| {
        let line = ui.add(
            egui::Label::new(RichText::new(format!("Cut: {name}")).small())
                .sense(egui::Sense::click()),
        );
        super::music_menus::take_menu(ui, &line, "this cut", actions, &file, state);
    });
    if ui
        .small_button("Open the cut's folder")
        .on_hover_text(file.display().to_string())
        .clicked()
    {
        actions.open_folder = file.parent().map(std::path::Path::to_path_buf);
    }
}

/// The button that lists the takes again.
fn rescan(ui: &mut egui::Ui, state: &mut PanelState, busy: bool) {
    if ui
        .add_enabled(!busy, egui::Button::new(RESCAN).small())
        .on_hover_text("Reads the recording folders again")
        .on_disabled_hover_text("The takes are listed again when the cut is made.")
        .clicked()
    {
        state.cut.ask = Some(CutAsk::Scan);
    }
}

/// The planned cut over the music: a block per bar of the film (bright for loud bars, dim for
/// quiet ones), a line under the stretches the cut keeps and a tick at every cut.
fn preview(ui: &mut egui::Ui, plan: &Plan) {
    let width = ui.available_width().max(60.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, PREVIEW));
    let (Some(first), Some(last)) = (plan.bars.first(), plan.bars.last()) else {
        return;
    };
    let (t0, t1) = (
        first.start_secs,
        last.end_secs.max(first.start_secs + 0.001),
    );
    let x = |t: f64| rect.left() + ((t - t0) / (t1 - t0)).clamp(0.0, 1.0) as f32 * rect.width();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, crate::theme::RAISED);
    let top = rect.top() + 2.0;
    let bottom = rect.bottom() - 6.0;
    for bar in &plan.bars {
        let colour = if bar.energy < plan.quiet {
            crate::theme::LINE
        } else {
            crate::theme::SIGNAL.gamma_multiply(0.35 + 0.65 * bar.energy.clamp(0.0, 1.0))
        };
        let r = egui::Rect::from_min_max(
            egui::pos2(x(bar.start_secs) + 0.5, top),
            egui::pos2(x(bar.end_secs) - 0.5, bottom),
        );
        painter.rect_filled(r, 1.0, colour);
    }
    let line = rect.bottom() - 3.0;
    // Where each piece is on the show's camera's film, where the bars are: a piece from another
    // camera is at another second of its own film.
    let spans: Vec<(f64, f64)> = if plan.timeline.len() == plan.pieces.len() {
        plan.timeline.clone()
    } else {
        plan.pieces.iter().map(|p| (p.from, p.to)).collect()
    };
    for (i, (from, to)) in spans.into_iter().enumerate() {
        painter.line_segment(
            [egui::pos2(x(from), line), egui::pos2(x(to), line)],
            egui::Stroke::new(2.0, crate::theme::TEXT),
        );
        if i > 0 {
            painter.line_segment(
                [egui::pos2(x(from), top), egui::pos2(x(from), rect.bottom())],
                egui::Stroke::new(1.0, crate::theme::TEXT),
            );
        }
    }
    let hover = format!(
        "The music's bars in the take (bright: loud, dim: quiet), the stretches the cut keeps \
         underlined and a line at each of its {} cuts",
        plan.summary.cuts
    );
    response.on_hover_text(hover);
}
