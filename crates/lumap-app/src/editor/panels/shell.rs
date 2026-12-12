//! The frame every step shares: the top bar with the four step tabs, the coach line that says
//! what to do next, the canvas toolbar and the toasts.

use super::super::canvas::CanvasState;
use super::super::state::Readiness;
use super::super::Editor;
use super::{param_slider, Actions, PanelState};
use crate::settings::Settings;
use eframe::egui::{self, Color32, RichText};
use std::time::{Duration, Instant};

/// The four steps of making a show, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    /// Projectors: create, place, identify, blend, calibrate.
    #[default]
    Setup,
    /// Surfaces: draw them and drag their corners onto the wall.
    Map,
    /// What each surface shows: looks, media, live inputs.
    Content,
    /// Cues, controllers, going live.
    Show,
}

impl Step {
    /// Every step, in order.
    pub const ALL: [Self; 4] = [Self::Setup, Self::Map, Self::Content, Self::Show];

    /// 1 to 4.
    pub fn number(self) -> usize {
        match self {
            Self::Setup => 1,
            Self::Map => 2,
            Self::Content => 3,
            Self::Show => 4,
        }
    }

    /// The tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Setup => "Setup",
            Self::Map => "Map",
            Self::Content => "Content",
            Self::Show => "Show",
        }
    }

    /// The step after this one.
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Setup => Some(Self::Map),
            Self::Map => Some(Self::Content),
            Self::Content => Some(Self::Show),
            Self::Show => None,
        }
    }

    /// Whether the show has what this step is for.
    pub fn done(self, r: &Readiness) -> bool {
        match self {
            Self::Setup => r.setup_done(),
            Self::Map => r.map_done(),
            Self::Content => r.content_done(),
            Self::Show => r.show_done(),
        }
    }

    /// The first step that still needs doing, or Show when everything is.
    pub fn first_open(r: &Readiness) -> Self {
        Self::ALL
            .into_iter()
            .find(|s| !s.done(r))
            .unwrap_or(Self::Show)
    }

    /// One sentence on what to do in this step, given how far the show has got.
    pub fn coach(self, r: &Readiness) -> &'static str {
        match (self, self.done(r)) {
            (Self::Setup, false) => "Plug in your projectors and create one for each display. Identify flashes every projector's name on its wall.",
            (Self::Setup, true) => "Projectors are ready. Place each one on its display, blend the overlaps, then draw your surfaces.",
            (Self::Map, false) => "Add a surface for each thing you want to light, then drag its corners onto it, here or on the wall itself.",
            (Self::Map, true) => "Surfaces mapped. Drag corners to fine-tune: G shows a grid, S snaps, arrows nudge.",
            (Self::Content, false) => "Give every surface something to show: pick a look, or add your own video, images or a live input.",
            (Self::Content, true) => "Every surface has something to show. Store the looks you like as cues next.",
            (Self::Show, false) => "Store this look as a cue, change something, store another. Space fades between them. Go live when ready.",
            (Self::Show, true) => "Space fades to the next cue. Go live locks the show; press Escape twice to leave it.",
        }
    }
}

/// The top bar: brand, show name, step tabs, the menu, undo, identify, blackout, master and Go
/// live.
pub fn top_bar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    settings: &Settings,
    readiness: &crate::editor::state::Readiness,
    actions: &mut Actions,
) {
    egui::Panel::top("lumap-top").show(ui, |ui| {
        let width_id = ui.scope_id().with("lumap-top-controls-width");
        let needed = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(width_id))
            .unwrap_or(0.0)
            + ui.spacing().item_spacing.x * 2.0;
        let mut fits = false;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("lumap")
                    .size(16.0)
                    .family(crate::theme::strong_family())
                    .color(crate::theme::SIGNAL),
            );
            let label = ui.label(RichText::new("Show").weak().small());
            let current = editor.project.name.clone();
            let (r, done) = super::draft_field(
                ui,
                &mut state.draft,
                "show-name",
                &current,
                130.0,
                "Untitled show",
            );
            r.labelled_by(label.id).on_hover_text("The show's name");
            if let Some(name) = done {
                editor.edit(|p| p.name = name.trim().to_string());
            }
            ui.add_space(6.0);
            for step in Step::ALL {
                let current = state.step == step;
                if crate::theme::step_tab(
                    ui,
                    step.number(),
                    step.label(),
                    current,
                    step.done(readiness),
                )
                .on_hover_text(format!("Press {} to come here", step.number()))
                .clicked()
                {
                    state.step = step;
                }
            }
            // The controls on the right share this row only when they fit; otherwise they wrap
            // cleanly onto the second row so they never draw off-screen or over the step tabs.
            if ui.available_width() >= needed {
                let inner =
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        top_controls_items(ui, editor, state, settings, actions);
                        ui.min_rect().width()
                    });
                let width = inner.inner;
                let known = ui.ctx().data(|d| d.get_temp::<f32>(width_id));
                if known.is_none_or(|w| (w - width).abs() > 4.0) {
                    ui.ctx().data_mut(|d| d.insert_temp(width_id, width));
                    ui.ctx().request_repaint();
                }
                fits = true;
            }
        });
        if !fits {
            ui.horizontal_wrapped(|ui| {
                top_controls_items(ui, editor, state, settings, actions);
            });
        }
        ui.add_space(4.0);
    });
}

fn top_controls_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    settings: &Settings,
    actions: &mut Actions,
) {
    super::lab_pill::pill_and_popover(ui, state, Instant::now());
    if crate::theme::primary_button(ui, "Go live")
        .on_hover_text(
            "Check the show, then lock editing and open every projector. F10 goes live \
                 without the check.",
        )
        .clicked()
    {
        state.golive = true;
    }
    param_slider(ui, editor, "Master", "/show/master", 0.0..=1.0);
    if let Some(pill) = state.record.pill() {
        crate::theme::pill(ui, &pill, true);
    }
    super::steps::ambient::sound_toggle(ui, editor);
    let blackout = editor.project.blackout;
    if ui
        .add(
            egui::Button::new(if blackout {
                RichText::new("BLACKOUT").color(crate::theme::LIVE)
            } else {
                RichText::new("Blackout")
            })
            .fill(if blackout {
                crate::theme::LIVE.linear_multiply(0.2)
            } else {
                Color32::TRANSPARENT
            }),
        )
        .on_hover_text("Every projector black (B)")
        .clicked()
    {
        let now = editor.sources.time();
        editor.toggle_blackout(now);
    }
    if ui
        .button("Identify")
        .on_hover_text("Flash each projector's name on its wall (I)")
        .clicked()
    {
        editor.identify(Instant::now());
    }
    let projecting = !editor.open_outputs.is_empty();
    if projecting {
        let held = editor.stage.wall_held;
        if held
            && crate::theme::primary_button(ui, "Push to wall")
                .on_hover_text("Publish live canvas edits onto held projector outputs")
                .clicked()
        {
            editor.push_to_wall();
        }
        let hold_btn = egui::Button::new(if held {
            RichText::new("Wall held").color(crate::theme::LIVE)
        } else {
            RichText::new("Hold wall")
        })
        .fill(if held {
            crate::theme::LIVE.linear_multiply(0.18)
        } else {
            Color32::TRANSPARENT
        });
        if ui
            .add(hold_btn)
            .on_hover_text(if held {
                "Projectors are frozen on your last snapshot; click to resume live wall updates"
            } else {
                "Freeze live projector output so canvas edits stay private until Push to wall"
            })
            .clicked()
        {
            editor.set_wall_held(!held);
        }
    }
    let proj_btn = egui::Button::new(if projecting {
        RichText::new("Projector on").color(crate::theme::SIGNAL)
    } else {
        RichText::new("Show on wall")
    })
    .fill(if projecting {
        crate::theme::SIGNAL.linear_multiply(0.16)
    } else {
        Color32::TRANSPARENT
    });
    if ui
            .add(proj_btn)
            .on_hover_text(if projecting {
                "Your workspace preview is live on the projector(s). Click to close projector window(s)."
            } else {
                "Show your live workspace preview on the projector while editing (without locking Show mode)."
            })
            .clicked()
        {
            actions.toggle_projectors = true;
        }
    let redo_hover = editor.history.redo_label().map_or_else(
        || "Ctrl+Y or Ctrl+Shift+Z".to_string(),
        |label| format!("Redo: {label} (Ctrl+Y or Ctrl+Shift+Z)"),
    );
    if ui
        .add_enabled(editor.history.can_redo(), egui::Button::new("Redo"))
        .on_hover_text(redo_hover)
        .clicked()
    {
        editor.redo();
    }
    let undo_hover = editor.history.undo_label().map_or_else(
        || "Ctrl+Z".to_string(),
        |label| format!("Undo: {label} (Ctrl+Z)"),
    );
    if ui
        .add_enabled(editor.history.can_undo(), egui::Button::new("Undo"))
        .on_hover_text(undo_hover)
        .clicked()
    {
        editor.undo();
    }
    if ui.ctx().content_rect().width() >= 1120.0
        && ui
            .button("Ctrl+K")
            .on_hover_text("Command palette: jump to any tool, card, surface, cue, or spot")
            .clicked()
    {
        state.palette.open_fresh();
    }
    menu(ui, &editor.project.name, state, settings, actions);
}

/// The one menu: home, files, settings, shortcuts, updates.
fn menu(
    ui: &mut egui::Ui,
    project_name: &str,
    state: &mut PanelState,
    settings: &Settings,
    actions: &mut Actions,
) {
    ui.menu_button("Menu", |ui| {
        if ui.button("Home").clicked() {
            state.home = true;
            ui.close();
        }
        ui.separator();
        if ui.button("New show").on_hover_text("Ctrl+N").clicked() {
            actions.new = true;
            ui.close();
        }
        if ui
            .button("New show, keep the projectors")
            .on_hover_text("Start an empty show while keeping your projectors, scans, and camera")
            .clicked()
        {
            actions.new_keep_outputs = true;
            ui.close();
        }
        if ui.button("Open…").on_hover_text("Ctrl+O").clicked() {
            actions.open = true;
            ui.close();
        }
        let recent = cached_existing_recent(ui.ctx(), settings);
        ui.add_enabled_ui(!recent.is_empty(), |ui| {
            ui.menu_button("Recent shows", |ui| {
                for p in recent.iter().take(8) {
                    let name = p.file_name().map_or_else(
                        || p.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    if ui
                        .button(name)
                        .on_hover_text(p.display().to_string())
                        .clicked()
                    {
                        actions.open_path = Some(p.clone());
                        ui.close();
                    }
                }
            });
        });
        if ui.button("Save").on_hover_text("Ctrl+S").clicked() {
            actions.save = true;
            ui.close();
        }
        if ui
            .button("Save as…")
            .on_hover_text("Ctrl+Shift+S")
            .clicked()
        {
            actions.save_as = true;
            ui.close();
        }
        ui.separator();
        mappings_menu(ui, project_name, state, actions);
        ui.separator();
        if ui.button("Add media…").clicked() {
            actions.add_media = true;
            ui.close();
        }
        ui.separator();
        if ui.button("Settings…").clicked() {
            state.settings_open = true;
            ui.close();
        }
        if ui.button("Assistant").clicked() {
            actions.assistant_toggle = true;
            ui.close();
        }
        if ui
            .button("Command palette…")
            .on_hover_text("Ctrl+K")
            .clicked()
        {
            state.palette.open_fresh();
            ui.close();
        }
        if ui
            .button(if state.coach_dismissed {
                "Show coach bar"
            } else {
                "Hide coach bar"
            })
            .clicked()
        {
            state.coach_dismissed = !state.coach_dismissed;
            ui.close();
        }
        if ui.button("Keyboard shortcuts").on_hover_text("?").clicked() {
            state.help = true;
            ui.close();
        }
        if ui.button("Check for updates").clicked() {
            actions.update = Some(crate::update::Request::CheckNow);
            ui.close();
        }
    });
}

/// Shared room-spots & mapping backup actions rendered identically across Menu, Map toolbar,
/// and Map left panel.
pub(in crate::editor::panels) fn room_spots_menu_items(
    ui: &mut egui::Ui,
    project_name: &str,
    state: &mut PanelState,
    actions: &mut Actions,
    close_on_pick: bool,
) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Save current spot…")
            .on_hover_text("Remember where the projector sits and all surface shapes for later")
            .clicked()
        {
            state.open_save_mapping(project_name);
            if close_on_pick {
                ui.close();
            }
        }
        if ui
            .button("Export mapping…")
            .on_hover_text("Save a portable .lumap-map.toml (+ scan) bundle to a chosen file")
            .clicked()
        {
            actions.export_mapping = true;
            if close_on_pick {
                ui.close();
            }
        }
        if ui
            .button("Import mapping…")
            .on_hover_text("Load a .lumap-map.toml onto this show without replacing your content")
            .clicked()
        {
            actions.import_mapping = true;
            if close_on_pick {
                ui.close();
            }
        }
    });
    if state.saved_mappings.is_empty() {
        ui.label(
            RichText::new("No saved spots yet. Save one before moving the projector.")
                .small()
                .weak(),
        );
        return;
    }
    ui.separator();
    ui.label(RichText::new("Saved room spots").small().weak());
    for m in &state.saved_mappings {
        ui.horizontal(|ui| {
            let txt = if m.has_scan {
                format!("{} ({}p · {}s + scan)", m.name, m.outputs, m.surfaces)
            } else {
                format!("{} ({}p · {}s)", m.name, m.outputs, m.surfaces)
            };
            let mut btn = ui.button(txt);
            if !m.note.is_empty() {
                btn = btn.on_hover_text(&m.note);
            }
            if btn.clicked() {
                actions.apply_mapping = Some(m.path.clone());
                if close_on_pick {
                    ui.close();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.push_id(("rm-spot", &m.slug), |ui| {
                    let del = ui
                        .small_button("×")
                        .on_hover_text(format!("Remove saved spot {}", m.name));
                    let lbl = format!("Remove saved spot {}", m.name);
                    del.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, lbl.clone())
                    });
                    if del.clicked() {
                        actions.delete_mapping = Some(m.slug.clone());
                        if close_on_pick {
                            ui.close();
                        }
                    }
                });
            });
        });
    }
}

/// Saved room spots + portable mapping file export/import submenu.
fn mappings_menu(
    ui: &mut egui::Ui,
    project_name: &str,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.menu_button("Room mappings", |ui| {
        room_spots_menu_items(ui, project_name, state, actions, true);
    });
}

/// Cached recent-shows lookup (2 s TTL) so open menus/start pages do not `stat()` every frame.
pub(in crate::editor::panels) fn cached_existing_recent(
    ctx: &egui::Context,
    settings: &Settings,
) -> Vec<std::path::PathBuf> {
    #[derive(Clone)]
    struct Cached {
        at: std::time::Instant,
        raw: Vec<std::path::PathBuf>,
        existing: Vec<std::path::PathBuf>,
    }
    let key = egui::Id::NULL.with("lumap-existing-recent-cache");
    let now = std::time::Instant::now();
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(key)) {
        if c.raw == settings.recent
            && now.saturating_duration_since(c.at) < std::time::Duration::from_secs(2)
        {
            return c.existing;
        }
    }
    let existing = settings.existing_recent();
    ctx.data_mut(|d| {
        d.insert_temp(
            key,
            Cached {
                at: now,
                raw: settings.recent.clone(),
                existing: existing.clone(),
            },
        );
    });
    existing
}

/// The coach line under the top bar: what to do now, a shortcut for the first thing to do,
/// and the way on to the next step once this one is done.
pub fn coach(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    r: &crate::editor::state::Readiness,
    monitors: usize,
    actions: &mut Actions,
) {
    if state.coach_dismissed {
        return;
    }
    let step = state.step;
    egui::Panel::top("lumap-coach")
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::symmetric(12, 6)),
        )
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Step {} of 4", step.number()))
                        .small()
                        .color(crate::theme::SIGNAL),
                );
                ui.add(egui::Label::new(RichText::new(step.coach(r)).weak()).wrap());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let hide = ui
                        .small_button("×")
                        .on_hover_text("Hide tips bar (re-open via Menu → Show coach bar)");
                    hide.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, "Hide coach bar")
                    });
                    if hide.clicked() {
                        state.coach_dismissed = true;
                    }
                    if step.done(r) {
                        if let Some(next) = step.next() {
                            if crate::theme::primary_button(ui, &format!("Next: {}", next.label()))
                                .clicked()
                            {
                                state.step = next;
                            }
                        }
                        return;
                    }
                    match step {
                        Step::Setup if monitors > 1 => {
                            if ui.button("One projector per display").clicked() {
                                actions.create_outputs = true;
                            }
                        }
                        Step::Setup => {
                            if ui.button("Add projector").clicked() {
                                editor.add_output();
                            }
                        }
                        Step::Map => {
                            if let Some(first) =
                                editor.project.outputs.first().map(|o| o.id.clone())
                            {
                                if ui.button("Add your first surface").clicked() {
                                    editor.add_surface(&first);
                                }
                            }
                        }
                        Step::Content => {
                            if ui.button("Add your media…").clicked() {
                                actions.add_media = true;
                            }
                        }
                        Step::Show => {}
                    }
                });
            });
        });
}

/// The toolbar above the canvas: unified projector/room/stage view bar across every step,
/// plus a high-contrast Active Wall Mode Bar whenever Game Mode, Ambient, or Blackout owns the wall.
pub fn canvas_toolbar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    step: Step,
) {
    super::steps::map::toolbar(ui, editor, canvas, state, actions, step);
    active_wall_mode_bar(ui, editor);
}

fn active_wall_mode_bar(ui: &mut egui::Ui, editor: &mut Editor) {
    use crate::editor::state::stage::WallOwner;
    let stage = editor.stage_state();
    let show_bar = matches!(
        stage.owner,
        WallOwner::Arcade | WallOwner::SpoutGame | WallOwner::Ambient
    ) || stage.wall_held
        || stage.blackout;
    if !show_bar {
        return;
    }
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if stage.owner == WallOwner::Arcade {
                    crate::theme::pill_tone(ui, "Room Breaker", crate::theme::PillTone::Signal);
                    if let Some(hud) = editor.builtin_game_hud() {
                        ui.label(
                            RichText::new(format!(
                                "{} pts · W{} · {} lives",
                                hud.score, hud.wave, hud.lives
                            ))
                            .small(),
                        );
                        if hud.waiting_launch
                            && crate::theme::primary_button(ui, "Launch")
                                .on_hover_text("Launch the ball from the paddle (Space or Enter)")
                                .clicked()
                        {
                            if let Some(fid) = ui.ctx().memory(|m| m.focused()) {
                                ui.ctx().memory_mut(|m| m.surrender_focus(fid));
                            }
                            editor.launch_builtin_game();
                        }
                    }
                    if ui
                        .small_button("Restart")
                        .on_hover_text("Reset Room Breaker to Wave 1 (R)")
                        .clicked()
                    {
                        editor.restart_builtin_game();
                    }
                    if ui
                        .small_button("Exit game")
                        .on_hover_text("Leave Room Breaker and return to normal surfaces (Esc)")
                        .clicked()
                    {
                        editor.stop_builtin_game();
                    }
                    ui.label(
                        RichText::new("Space/Enter launch · A/D or Arrows steer · Esc stop")
                            .weak()
                            .small(),
                    );
                } else if stage.owner == WallOwner::SpoutGame || editor.project.game.enabled {
                    crate::theme::pill_tone(
                        ui,
                        "Game Mode (Spout)",
                        crate::theme::PillTone::Signal,
                    );
                    if ui
                        .small_button("Stop game mode")
                        .on_hover_text("Leave external Spout Game Mode and show normal surfaces")
                        .clicked()
                    {
                        editor.toggle_game_mode(false);
                    }
                }
                if stage.owner == WallOwner::Ambient {
                    crate::theme::pill_tone(ui, "Ambient on wall", crate::theme::PillTone::Signal);
                    if ui
                        .small_button("Hide ambient")
                        .on_hover_text("Dismiss the ambient preview so edited surfaces show (A)")
                        .clicked()
                    {
                        editor.ambient_show(false);
                    }
                }
                if stage.wall_held {
                    crate::theme::pill_tone(ui, "Wall held", crate::theme::PillTone::Live);
                    if crate::theme::primary_button(ui, "Push to wall")
                        .on_hover_text("Publish your latest canvas edits onto the projector")
                        .clicked()
                    {
                        editor.push_to_wall();
                    }
                    if ui
                        .small_button("Resume live")
                        .on_hover_text("Release Hold Wall so canvas edits stream live")
                        .clicked()
                    {
                        editor.set_wall_held(false);
                    }
                }
                if stage.blackout {
                    crate::theme::pill_tone(ui, "BLACKOUT", crate::theme::PillTone::Live);
                    if ui
                        .small_button("Exit blackout")
                        .on_hover_text("Restore projector output (B)")
                        .clicked()
                    {
                        let now = editor.sources.time();
                        editor.toggle_blackout(now);
                    }
                }
            });
        });
}

/// A message in the corner.
#[derive(Debug, Clone)]
pub struct Toast {
    /// What it says.
    pub text: String,
    /// When it appeared.
    pub born: Instant,
}

/// How long an information toast stays.
pub const TOAST_LIFE: Duration = Duration::from_secs(4);

/// Turns status changes into toasts, drops expired ones, and draws them with the error (which
/// stays until dismissed) at the bottom.
pub fn toasts(ctx: &egui::Context, editor: &Editor, state: &mut PanelState, now: Instant) {
    if !state.status_seen {
        state.last_status.clone_from(&editor.status);
        state.status_seen = true;
    } else if editor.status != state.last_status {
        state.last_status.clone_from(&editor.status);
        if !editor.status.is_empty() {
            state.toasts.push(Toast {
                text: editor.status.clone(),
                born: now,
            });
        }
    }
    state
        .toasts
        .retain(|t| now.duration_since(t.born) < TOAST_LIFE);
    let excess = state.toasts.len().saturating_sub(3);
    state.toasts.drain(..excess);
    if state.toasts.is_empty() && state.error.is_none() {
        return;
    }
    let max_toast_w = (ctx.content_rect().width() - 32.0).clamp(220.0, 400.0);
    egui::Area::new(egui::Id::unique("lumap-toasts"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -40.0))
        .interactable(state.error.is_some())
        .show(ctx, |ui| {
            ui.set_max_width(max_toast_w);
            if let Some(e) = state.error.clone() {
                crate::theme::toast_frame(true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::theme::pill_tone(ui, "Error", crate::theme::PillTone::Live);
                        if ui.small_button("Dismiss").clicked() {
                            state.error = None;
                        }
                    });
                    ui.add(egui::Label::new(RichText::new(&e).color(crate::theme::LIVE)).wrap());
                });
                ui.add_space(6.0);
            }
            for t in &state.toasts {
                crate::theme::toast_frame(false).show(ui, |ui| {
                    ui.add(egui::Label::new(&t.text).wrap());
                });
                ui.add_space(6.0);
            }
        });
    if !state.toasts.is_empty() {
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_number_name_and_chain() {
        assert_eq!(Step::ALL.map(Step::number), [1, 2, 3, 4]);
        assert_eq!(
            Step::ALL.map(Step::label),
            ["Setup", "Map", "Content", "Show"]
        );
        assert_eq!(Step::Setup.next(), Some(Step::Map));
        assert_eq!(Step::Content.next(), Some(Step::Show));
        assert_eq!(Step::Show.next(), None);
        assert_eq!(Step::default(), Step::Setup);
    }

    #[test]
    fn the_first_open_step_follows_readiness_and_every_step_coaches_both_ways() {
        let none = Readiness::default();
        assert_eq!(Step::first_open(&none), Step::Setup);
        let mapped = Readiness {
            projectors: 1,
            surfaces: 2,
            surfaces_with_content: 1,
            ..Readiness::default()
        };
        assert_eq!(Step::first_open(&mapped), Step::Content);
        let all = Readiness {
            projectors: 1,
            projectors_open: 1,
            surfaces: 1,
            surfaces_with_content: 1,
            cues: 1,
        };
        assert_eq!(Step::first_open(&all), Step::Show);
        for step in Step::ALL {
            assert!(!step.done(&none));
            assert!(step.done(&all));
            assert_ne!(step.coach(&none), step.coach(&all), "{step:?}");
        }
    }
}
