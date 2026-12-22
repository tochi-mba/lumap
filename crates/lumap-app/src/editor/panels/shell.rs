//! The invariant five-workspace studio shell: fixed 40px single-row top bar (`Rig | Design |
//! Ambient | Interactive | Perform`), additive `Starter | Studio` disclosure, `Menu` overflow,
//! and quick live controls.

use super::super::state::Readiness;
use super::super::{Editor, MonitorInfo};
pub use super::shell_chrome::{
    canvas_toolbar, coach, live_error, toasts, tool_line, wall_line, Toast,
};
use super::{hint_on_hover, param_slider, Actions, PanelState};
use crate::settings::{Settings, UiMode};
use eframe::egui::{self, Color32, RichText};
use std::time::Instant;

/// Why Undo is greyed out.
pub const NOTHING_TO_UNDO: &str = "Nothing to undo yet.";
/// Why Redo is greyed out.
pub const NOTHING_TO_REDO: &str = "Nothing to redo: Redo brings back what Undo took away.";
/// Why Menu > Recent shows is greyed out.
pub const NO_RECENT_SHOWS: &str = "No recent shows yet: shows you open or save are listed here.";

/// The five non-linear studio workspaces replacing the old 4-step wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Workspace {
    /// Projectors, cameras, room scans, controller beacons, and calibration.
    Rig,
    /// Surfaces, warping/masks, looks, media, and room-aware presets.
    #[default]
    Design,
    /// What the room shows between shows: the ambient scene, its rules and the controller lamp.
    Ambient,
    /// Companion app / phone remote, built-in gameplay triggers, and reactive rules.
    Interactive,
    /// Cues, MIDI/OSC/gamepad controls, show playback, recording, and Go Live.
    Perform,
}

impl Workspace {
    /// Every workspace, in left-to-right top-bar order.
    pub const ALL: [Self; 5] = [
        Self::Rig,
        Self::Design,
        Self::Ambient,
        Self::Interactive,
        Self::Perform,
    ];

    /// 1-based shortcut index (`1..=5`, or `Ctrl+1..=5`).
    pub fn number(self) -> usize {
        match self {
            Self::Rig => 1,
            Self::Design => 2,
            Self::Ambient => 3,
            Self::Interactive => 4,
            Self::Perform => 5,
        }
    }

    /// The workspace tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Rig => "Rig",
            Self::Design => "Design",
            Self::Ambient => "Ambient",
            Self::Interactive => "Interactive",
            Self::Perform => "Perform",
        }
    }

    /// Short description displayed in the bottom Info View on hover.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Rig => {
                "Rig (1): Projectors, camera, room scans, controller beacons, and calibration."
            }
            Self::Design => {
                "Design (2): Draw surfaces, assign looks/media/effects, and refine corners."
            }
            Self::Ambient => {
                "Ambient (3): What the wall shows between shows, rules by time and sun, and the controller lamp."
            }
            Self::Interactive => {
                "Interactive (4): Built-in room games, phone remote companion, and triggers."
            }
            Self::Perform => {
                "Perform (5): Cues, live controller bindings, show timer, and recording."
            }
        }
    }

    /// The workspace after this one, if any.
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Rig => Some(Self::Design),
            Self::Design => Some(Self::Ambient),
            Self::Ambient => Some(Self::Interactive),
            Self::Interactive => Some(Self::Perform),
            Self::Perform => None,
        }
    }

    /// Whether the foundational state for this workspace is ready.
    pub fn done(self, r: &Readiness) -> bool {
        match self {
            Self::Rig => r.rig_done(),
            Self::Design => r.map_done() && r.content_done(),
            Self::Ambient | Self::Interactive => false,
            Self::Perform => r.show_done(),
        }
    }

    /// Starting workspace when opening a project (`Rig` until a projector is ready, then `Design`).
    pub fn initial(r: &Readiness) -> Self {
        if r.setup_done() {
            Self::Design
        } else {
            Self::Rig
        }
    }

    /// One-sentence guidance for this workspace, given project readiness.
    pub fn coach(self, r: &Readiness) -> &'static str {
        match (self, self.done(r)) {
            (Self::Rig, false) => "Plug in your projectors and create one for each display. Identify flashes every projector's name on its wall.",
            (Self::Rig, true) => "Projectors are ready. Arrange your stage or run a room scan, then switch to Design.",
            (Self::Design, false) if !r.map_done() => "Add a surface for each thing you want to light, then drag its corners onto it here or on the wall.",
            (Self::Design, false) => "Switch the left rail to Library to drop looks, media, clocks, or room effects onto any surface.",
            (Self::Design, true) => "Surfaces and content ready. Fine-tune corners (G grid, S snap, arrows nudge), or go on.",
            (Self::Ambient, _) => "Choose what the wall shows between shows, the controller lamp's colors, and quiet times. All of it is optional.",
            (Self::Interactive, _) => "Play built-in room games, or let phones and creatures join in. All of it is optional.",
            (Self::Perform, false) => "Store cues (C), bind controllers/MIDI/OSC, and press Space to crossfade or Go live when ready.",
            (Self::Perform, true) => "Space fades to the next cue. Go live locks editing onto all projectors; press Escape twice to exit.",
        }
    }
}

/// Fixed 40px single-row studio header: wordmark, 5 workspace tabs, `Starter | Studio` disclosure,
/// `Co-Pilot` drawer toggle, wall preview / Go live CTAs, and progressive right-side controls.
pub fn top_bar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    settings: &Settings,
    readiness: &Readiness,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    actions: &mut Actions,
) {
    let vp_w = ui.ctx().content_rect().width();
    egui::Panel::top("lumap-top")
        .exact_size(crate::theme::TOKENS.top_bar_height)
        .frame(
            egui::Frame::new()
                .fill(crate::theme::PANEL)
                .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
                .inner_margin(egui::Margin::symmetric(10, 4)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = if vp_w < 960.0 { 3.0 } else { 6.0 };
                if vp_w < 960.0 {
                    ui.spacing_mut().button_padding.x = 5.0;
                }
                if vp_w >= crate::theme::TIGHT_BAR {
                    ui.label(
                        RichText::new("lumap")
                            .size(17.0)
                            .family(crate::theme::strong_family())
                            .color(crate::theme::SIGNAL),
                    );
                    ui.add_space(4.0);
                }
                if vp_w >= crate::theme::TIGHT_BAR {
                    workspace_tabs(ui, state, readiness);
                    super::dialogs::help_topics::workspace_help_button(
                        ui,
                        state.workspace,
                        editor.show_mode,
                        !editor.open_outputs.is_empty(),
                    );
                } else {
                    // The tabs give way to the live buttons, and scroll. Help is in the Menu.
                    let room = ui.available_width() - live_room(ui, vp_w, editor, monitors);
                    egui::ScrollArea::horizontal()
                        .id_salt("lumap-top-tabs")
                        .max_width(room.max(64.0))
                        .show(ui, |ui| workspace_tabs(ui, state, readiness));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // The controls fill from the right towards the tabs. Nothing they draw
                    // may reach past their own strip onto a tab, whatever the window's width.
                    let strip = ui.clip_rect().intersect(ui.max_rect());
                    ui.set_clip_rect(strip);
                    top_controls_items(
                        ui,
                        vp_w,
                        editor,
                        state,
                        settings,
                        monitors,
                        editor_monitor,
                        actions,
                    );
                });
            });
        });
}

/// The five workspace tabs.
fn workspace_tabs(ui: &mut egui::Ui, state: &mut PanelState, readiness: &Readiness) {
    for ws in Workspace::ALL {
        let current = state.workspace == ws;
        let done = ws.done(readiness);
        let extra = if done {
            format!(
                "Press {} or Ctrl+{} to open {}. Set up.",
                ws.number(),
                ws.number(),
                ws.label()
            )
        } else {
            format!(
                "Press {} or Ctrl+{} to open {}.",
                ws.number(),
                ws.number(),
                ws.label()
            )
        };
        let r = super::with_term_extra(
            crate::theme::workspace_tab(ui, ws.label(), current, done),
            ws.label(),
            &extra,
        );
        hint_on_hover(&mut state.info_hint, &r, ws.hint());
        if r.clicked() {
            state.workspace = ws;
        }
    }
}

/// What a narrow bar keeps whole beside its tabs: the Menu, Go live, what is on the wall, and
/// Blackout.
fn live_room(ui: &egui::Ui, vp_w: f32, editor: &Editor, monitors: &[MonitorInfo]) -> f32 {
    let blackout = if editor.project.blackout {
        END_BLACKOUT
    } else {
        "Blackout"
    };
    let status = super::output_pill::classify(editor, monitors);
    let pill = super::output_pill::pill_words(&status, vp_w);
    let labels = ["Menu", "Go live", blackout, pill.as_str()];
    labels.iter().map(|label| button_room(ui, label)).sum()
}

/// The width a button with this label takes in the bar, with the gap to the next item.
fn button_room(ui: &egui::Ui, label: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE)
        .size()
        .x;
    text + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
}

/// Whether the strip still has room for buttons with these labels before it reaches the tabs.
/// The window's width alone cannot say: a recording pill, the lab's pill, Push to wall and a
/// long projector name all take room that a fixed threshold never counted.
fn fits(ui: &egui::Ui, labels: &[&str]) -> bool {
    let need: f32 = labels.iter().map(|label| button_room(ui, label)).sum();
    ui.available_width() >= need
}

/// Whether the strip still has room for a slider with this label and its value box.
fn slider_fits(ui: &egui::Ui, label: &str) -> bool {
    let spacing = ui.spacing();
    let need = button_room(ui, label)
        + spacing.slider_width
        + spacing.interact_size.x
        + 2.0 * spacing.item_spacing.x;
    ui.available_width() >= need
}

/// What the Blackout button says while the wall is black.
pub const END_BLACKOUT: &str = "End blackout";

/// True when the Co-Pilot drawer was open on the previous pass.
pub(crate) fn copilot_open(ctx: &egui::Context) -> bool {
    let drawer = egui::Id::NULL.with("lumap-copilot-drawer");
    ctx.memory(|m| m.areas().visible_layer_ids().iter().any(|l| l.id == drawer))
}

#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn top_controls_items(
    ui: &mut egui::Ui,
    vp_w: f32,
    editor: &mut Editor,
    state: &mut PanelState,
    settings: &Settings,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    actions: &mut Actions,
) {
    menu(ui, editor, state, settings, actions);
    let next = super::steps::soundtrack::next_step(editor);
    let go = if state.workspace == Workspace::Perform
        && next != super::steps::soundtrack::NextStep::GoLive
    {
        ui.button("Go live")
    } else {
        crate::theme::primary_button(ui, "Go live")
    };
    let go = go.on_hover_text(
        "Check the show, then lock editing and open every projector. F10 opens the same check; F10 again goes live.",
    );
    hint_on_hover(
        &mut state.info_hint,
        &go,
        "Go live: check the show, then lock the Perform console for the show (F10).",
    );
    if go.clicked() {
        state.golive = true;
    }

    super::output_pill::pill_and_popover(
        ui,
        vp_w,
        editor,
        state,
        monitors,
        editor_monitor,
        actions,
    );

    let push_to_wall =
        !state.output_popover_open && !editor.open_outputs.is_empty() && editor.stage.wall_held;
    let safety: &[&str] = if push_to_wall {
        &[super::output_pill::PUSH, END_BLACKOUT]
    } else {
        &[END_BLACKOUT]
    };
    {
        if push_to_wall
            && fits(ui, safety)
            && crate::theme::primary_button(ui, super::output_pill::PUSH)
                .on_hover_text("Publish live canvas edits onto held projector outputs")
                .clicked()
        {
            editor.push_to_wall();
        }
        let blackout = editor.project.blackout;
        let bo_btn = if blackout {
            egui::Button::new(
                RichText::new(END_BLACKOUT)
                    .strong()
                    .color(crate::theme::INK),
            )
            .fill(crate::theme::DANGER)
            .stroke(egui::Stroke::NONE)
        } else {
            egui::Button::new(RichText::new("Blackout").color(crate::theme::DANGER_FG))
                .fill(crate::theme::RAISED)
                .stroke(egui::Stroke::new(1.0, crate::theme::DANGER))
        };
        let bo_r = ui.add(bo_btn).on_hover_text(if blackout {
            "The picture comes back on every projector (B)"
        } else {
            "Every projector black (B)"
        });
        hint_on_hover(
            &mut state.info_hint,
            &bo_r,
            "Mute every projector to black immediately (B).",
        );
        if bo_r.clicked() {
            let now = editor.sources.time();
            editor.toggle_blackout(now);
        }
        super::param_menu::blackout_menu(&bo_r, editor);
    }

    super::camera_pill::pill_and_popover(ui, state, actions, false);
    // What stops a phone and covers a shared screen has its place before anything rarer: at the
    // end of the strip there was no room left for it, and a click on it missed.
    crate::editor::batch7_sync::top_bar_privacy_and_pointer(ui, editor);
    if vp_w < 960.0 {
        ui.spacing_mut().button_padding.x = 5.0;
    }
    // The Menu has it where the bar has no room left.
    if vp_w >= crate::theme::TIGHT_BAR {
        ui_mode_switch(ui, vp_w, state, actions);
    }

    if vp_w >= 1040.0 && ui.available_width() >= button_room(ui, "Co-Pilot") + 18.0 {
        let open = copilot_open(ui.ctx());
        let copilot_r = ui
            .add(crate::theme::Switch::toggle(open, "Co-Pilot"))
            .on_hover_text("Open slide-over Lumap Co-Pilot drawer (AI room & show helper)");
        hint_on_hover(
            &mut state.info_hint,
            &copilot_r,
            "Toggle Lumap Co-Pilot drawer without resizing your center canvas.",
        );
        if copilot_r.clicked() {
            actions.assistant_toggle = true;
        }
    }

    if vp_w >= 1220.0 && fits(ui, &["Identify", "Redo", "Undo"]) {
        if ui
            .button("Identify")
            .on_hover_text("Flash each projector's name on its wall (I)")
            .clicked()
        {
            editor.identify(Instant::now());
        }
        let redo_hover = editor.history.redo_label().map_or_else(
            || "Ctrl+Y or Ctrl+Shift+Z".to_string(),
            |label| format!("Redo: {label} (Ctrl+Y or Ctrl+Shift+Z)"),
        );
        if ui
            .add_enabled(editor.history.can_redo(), egui::Button::new("Redo"))
            .on_hover_text(redo_hover)
            .on_disabled_hover_text(NOTHING_TO_REDO)
            .clicked()
        {
            editor.redo();
        }
        let undo_hover = editor.undo_name().map_or_else(
            || "Ctrl+Z".to_string(),
            |label| format!("Undo: {label} (Ctrl+Z)"),
        );
        if ui
            .add_enabled(editor.can_undo(), egui::Button::new("Undo"))
            .on_hover_text(undo_hover)
            .on_disabled_hover_text(NOTHING_TO_UNDO)
            .clicked()
        {
            editor.undo();
        }
    }

    if vp_w >= 1340.0
        && fits(ui, &["Ctrl+K"])
        && ui
            .button("Ctrl+K")
            .on_hover_text("Command palette: jump to any tool, card, surface, cue, or spot")
            .clicked()
    {
        state.palette.open_fresh();
    }

    super::steps::record::pill(ui, &state.record);
    super::lab_pill::pill_and_popover(ui, state, Instant::now());

    if vp_w >= 1520.0 {
        // Perform has Master on its safety bus, right under this bar: one fader, not two.
        if state.workspace != Workspace::Perform && slider_fits(ui, "Master") {
            param_slider(ui, editor, "Master", "/show/master", 0.0..=1.0);
        }
        if fits(ui, &["Ambient sound"]) {
            super::steps::ambient::sound_toggle(ui, editor);
        }
    }
    if ui.available_width() >= 64.0 {
        let name = editor.project.name.trim();
        let name = if name.is_empty() {
            "Untitled show"
        } else {
            name
        };
        let title = if editor.dirty {
            format!("* {name}")
        } else {
            name.to_owned()
        };
        ui.add(egui::Label::new(RichText::new(title).small()).truncate())
            .on_hover_text(if editor.dirty {
                format!("{name} has unsaved changes")
            } else {
                name.to_owned()
            });
    }
}

/// The mode that is not `now`.
fn other_mode(now: UiMode) -> UiMode {
    match now {
        UiMode::Starter => UiMode::Studio,
        UiMode::Studio => UiMode::Starter,
    }
}

/// What the one button of a narrow window does when pressed, for whoever is in mode `now`.
fn tools_words(now: UiMode) -> &'static str {
    match now {
        UiMode::Starter => "Show more tools",
        UiMode::Studio => "Show fewer tools",
    }
}

fn ui_mode_switch(ui: &mut egui::Ui, vp_w: f32, state: &mut PanelState, actions: &mut Actions) {
    if vp_w < 900.0 {
        let current = state.ui_mode;
        let next = other_mode(current);
        let fg = if current.is_studio() {
            crate::theme::SIGNAL
        } else {
            crate::theme::TEXT
        };
        let stroke = if current.is_studio() {
            egui::Stroke::new(1.0, crate::theme::SIGNAL)
        } else {
            egui::Stroke::new(1.0, crate::theme::LINE)
        };
        let r = ui
            .add(
                egui::Button::new(RichText::new(tools_words(current)).small().color(fg))
                    .fill(crate::theme::RAISED)
                    .stroke(stroke),
            )
            .on_hover_text("Starter shows what a first show needs; Studio shows every setting");
        hint_on_hover(
            &mut state.info_hint,
            &r,
            "Starter hides rare calibration controls; Studio reveals full parameter disclosure.",
        );
        if r.clicked() {
            state.ui_mode = next;
            actions.set_ui_mode = Some(next);
        }
        return;
    }
    let mut picked = None;
    for mode in [UiMode::Studio, UiMode::Starter] {
        let active = state.ui_mode == mode;
        let r = crate::theme::choice(ui, active, mode.label()).on_hover_text(match mode {
            UiMode::Starter => "Starter mode: streamlined essentials for quick room setup",
            UiMode::Studio => "Studio mode: expose advanced calibration, OSC, and tuning inline",
        });
        hint_on_hover(
            &mut state.info_hint,
            &r,
            "Starter hides rare calibration controls; Studio reveals full parameter disclosure.",
        );
        if r.clicked() && !active {
            picked = Some(mode);
        }
    }
    if let Some(mode) = picked {
        state.ui_mode = mode;
        actions.set_ui_mode = Some(mode);
    }
}

/// The one menu: show name, home, files, mode, quick actions (including overflowed top-bar tools),
/// settings, shortcuts, updates.
fn menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    settings: &Settings,
    actions: &mut Actions,
) {
    let project_name = editor.project.name.clone();
    ui.menu_button("Menu", |ui| {
        let mut rename_done = None;
        ui.horizontal(|ui| {
            let lbl = ui.label(RichText::new("Show").weak().small());
            let (r, done) = super::draft_field(
                ui,
                &mut state.draft,
                "show-name",
                &project_name,
                140.0,
                "Untitled show",
            );
            r.labelled_by(lbl.id).on_hover_text("The show's name");
            rename_done = done;
        });
        if let Some(name) = rename_done {
            editor.edit(|p| p.name = name.trim().to_string());
        }
        ui.separator();
        // Longer than a small window is high: what does not fit is scrolled to.
        let room = ui.ctx().content_rect().height() - crate::theme::TOKENS.top_bar_height - 72.0;
        let room = room.max(160.0);
        egui::ScrollArea::vertical()
            .id_salt("lumap-menu-scroll")
            .min_scrolled_height(room)
            .max_height(room)
            .show(ui, |ui| {
                if ui.button("Home").clicked() {
                    state.home = true;
                    ui.close();
                }
                ui.separator();
                menu_undo_redo(ui, editor);
                ui.separator();
                menu_files(ui, editor, &project_name, state, settings, actions);
                ui.separator();
                menu_help(ui, editor, state);
                menu_tool_items(ui, state, actions);
            });
    });
}

fn menu_undo_redo(ui: &mut egui::Ui, editor: &mut Editor) {
    let undo_hover = editor.undo_name().map_or_else(
        || "Ctrl+Z".to_string(),
        |label| format!("Undo: {label} (Ctrl+Z)"),
    );
    if ui
        .add_enabled(editor.can_undo(), egui::Button::new("Undo"))
        .on_hover_text(undo_hover)
        .on_disabled_hover_text(NOTHING_TO_UNDO)
        .clicked()
    {
        editor.undo();
        ui.close();
    }
    let redo_hover = editor.history.redo_label().map_or_else(
        || "Ctrl+Y or Ctrl+Shift+Z".to_string(),
        |label| format!("Redo: {label} (Ctrl+Y or Ctrl+Shift+Z)"),
    );
    if ui
        .add_enabled(editor.history.can_redo(), egui::Button::new("Redo"))
        .on_hover_text(redo_hover)
        .on_disabled_hover_text(NOTHING_TO_REDO)
        .clicked()
    {
        editor.redo();
        ui.close();
    }
}

fn menu_files(
    ui: &mut egui::Ui,
    editor: &Editor,
    project_name: &str,
    state: &mut PanelState,
    settings: &Settings,
    actions: &mut Actions,
) {
    if ui.button("New show").on_hover_text("Ctrl+N").clicked() {
        actions.new = true;
        ui.close();
    }
    if ui
        .button(super::first_light::words::START)
        .on_hover_text(
            "The guided way to a new show. It begins with a light on the display lumap is not on",
        )
        .clicked()
    {
        actions.first_light = true;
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
        })
        .response
        .on_disabled_hover_text(NO_RECENT_SHOWS);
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
    if super::versions::way_in(ui, actions) {
        ui.close();
    }
    ui.separator();
    mappings_menu(ui, project_name, state, actions);
    ui.separator();
    let goes = super::file_sheet::goes_where(editor);
    if ui.button("Add media…").on_hover_text(goes).clicked() {
        actions.add_media = true;
        ui.close();
    }
    if ui
        .button(super::file_sheet::PASTE)
        .on_hover_text(
            "Ctrl+V. What you copied last in another program goes on the selected surface.",
        )
        .clicked()
    {
        actions.paste = true;
        ui.close();
    }
}

fn menu_help(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState) {
    let show_mode = editor.show_mode;
    let outputs_open = !editor.open_outputs.is_empty();
    ui.menu_button("Help", |ui| {
        let ws_target = super::dialogs::help_topics::workspace_target(state.workspace);
        if super::dialogs::help_topics::help_link_button(
            ui,
            &format!("Help for {}", state.workspace.label()),
            state.workspace.label(),
            ws_target,
            show_mode,
            outputs_open,
        )
        .clicked()
        {
            ui.close();
        }
        if super::dialogs::help_topics::help_link_button(
            ui,
            "Documentation",
            "Documentation",
            super::dialogs::help_topics::DOCUMENTATION_TARGET,
            show_mode,
            outputs_open,
        )
        .clicked()
        {
            ui.close();
        }
        if super::dialogs::help_topics::help_link_button(
            ui,
            "Troubleshooting",
            "Troubleshooting",
            super::dialogs::help_topics::TROUBLESHOOTING_TARGET,
            show_mode,
            outputs_open,
        )
        .clicked()
        {
            ui.close();
        }
        if ui.button("Show keyboard shortcuts").clicked() {
            state.help = true;
            ui.close();
        }
        if super::dialogs::help_topics::external_url_button(
            ui,
            "What's new in lumap",
            "https://github.com/tochi-mba/lumap/releases",
            show_mode,
            outputs_open,
        )
        .clicked()
        {
            ui.close();
        }
        if ui
            .button("Save a report")
            .on_hover_text(
                "Puts the logs of the last run before this one, and what they show, in one \
                 folder on this computer, with your name and any token taken out. Nothing is sent.",
            )
            .clicked()
        {
            crate::editor::flight::save_report(&mut state.report, &mut state.error);
            ui.close();
        }
        if super::dialogs::help_topics::external_url_button(
            ui,
            "Report a problem",
            "https://github.com/tochi-mba/lumap/issues/new",
            show_mode,
            outputs_open,
        )
        .clicked()
        {
            ui.close();
        }
    });
}

fn menu_tool_items(ui: &mut egui::Ui, state: &mut PanelState, actions: &mut Actions) {
    if ui.button("Settings…").clicked() {
        state.settings_open = true;
        ui.close();
    }
    if ui.ctx().content_rect().width() < crate::theme::TIGHT_BAR
        && ui.button(tools_words(state.ui_mode)).clicked()
    {
        let next = other_mode(state.ui_mode);
        state.ui_mode = next;
        actions.set_ui_mode = Some(next);
        ui.close();
    }
    if ui.button("Lumap Co-Pilot").clicked() {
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
    if ui.button("Check for updates").clicked() {
        actions.update = Some(crate::update::Request::CheckNow);
        ui.close();
    }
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
            let txt = format!(
                "{}: {}, {}{}",
                m.name,
                lumap_core::words::count(m.outputs, "projector"),
                lumap_core::words::count(m.surfaces, "surface"),
                if m.has_scan { ", scanned" } else { "" }
            );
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
                    if super::delete_room::button(ui, m) {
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
        at: Instant,
        raw: Vec<std::path::PathBuf>,
        existing: Vec<std::path::PathBuf>,
    }
    let key = egui::Id::NULL.with("lumap-existing-recent-cache");
    let now = Instant::now();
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "shell_tests.rs"]
mod tests;
