//! Global `Ctrl+K` fuzzy command palette to jump to any workspace, panel, canvas overlay,
//! surface, cue, saved room spot, or action from anywhere in the editor.

use super::super::canvas::CanvasState;
use super::super::{Editor, Selection};
use super::shell::Workspace;
use super::steps::controllers::ShowTab;
use super::{Actions, DesignTab, PanelState};
use eframe::egui::{self, RichText};
use std::path::PathBuf;

/// State of the `Ctrl+K` command palette modal.
#[derive(Debug, Default, Clone)]
pub struct PaletteState {
    /// Whether the palette modal is currently open.
    pub open: bool,
    /// Current fuzzy search query.
    pub query: String,
    /// Highlighted row index inside the filtered results.
    pub selected: usize,
    /// Request focus on the search input on the next frame.
    pub focus_pending: bool,
}

impl PaletteState {
    /// Opens (or resets) the palette cleanly ready for typing.
    pub fn open_fresh(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus_pending = true;
    }

    /// Toggles the palette open/closed.
    pub fn toggle(&mut self) {
        if self.open {
            self.open = false;
            self.focus_pending = false;
        } else {
            self.open_fresh();
        }
    }
}

enum CommandOp {
    Bus(lumap_core::command::Command),
    GoWorkspace(Workspace),
    GoDesignTab(DesignTab),
    GoShowTab(ShowTab),
    ToggleCopilot,
    ReviewScanWithCopilot(Option<String>),
    ToggleLabPause,
    OpenLabActivity,
    ToggleUiMode,
    ToggleGrid,
    ToggleWallPhoto,
    ToggleFound,
    ToggleUnreached,
    ToggleFeatures,
    ToggleFocusMap,
    ToggleFocusPreview,
    ToggleDeadZones,
    ApplySpot(PathBuf),
    OpenSettings,
    OpenHelp,
    OpenDocs(&'static str, &'static str),
    OpenSaveSpot,
    GoLive,
    ToggleProjectors,
    ToggleWallSim,
    WallSimToggleHost,
    WallSimSplitWipe,
    WallSimRaw,
    WallSimAllProjectors,
    Save,
    ScanAll,
    OpenCalibrationStudio,
    AlignCheck,
    ToggleCoach,
    PlayRoomBreaker,
    AmbientPreset(crate::editor::state::ambient::AmbientPreset),
    ApplySnow,
    ApplyRoomEffect(lumap_core::project::RoomEffect),
    RescanDisplays,
    OrderSelected { forward: bool, extreme: bool },
    GroupSelectedSurfaces,
}

struct CommandItem {
    category: &'static str,
    label: String,
    keywords: String,
    shortcut: Option<&'static str>,
    disabled_reason: Option<String>,
    op: CommandOp,
}

impl CommandItem {
    fn new(
        category: &'static str,
        label: impl Into<String>,
        keywords: impl Into<String>,
        op: CommandOp,
    ) -> Self {
        Self {
            category,
            label: label.into(),
            keywords: keywords.into(),
            shortcut: None,
            disabled_reason: None,
            op,
        }
    }

    fn with_shortcut(mut self, sc: &'static str) -> Self {
        self.shortcut = Some(sc);
        self
    }

    fn disabled_when(mut self, reason: Option<String>) -> Self {
        self.disabled_reason = reason;
        self
    }
}

/// Fuzzy subsequence + substring score: `None` if `query` does not match.
#[must_use]
fn fuzzy_score(query: &str, haystack: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let h = haystack.to_ascii_lowercase();
    if let Some(pos) = h.find(&q) {
        return Some(200 - (pos as i32).min(150));
    }
    let mut score = 0i32;
    let mut h_chars = h.char_indices();
    let mut prev_idx: Option<usize> = None;
    for qc in q.chars() {
        if qc.is_whitespace() {
            continue;
        }
        let mut found = None;
        for (idx, hc) in h_chars.by_ref() {
            if hc == qc {
                found = Some(idx);
                break;
            }
        }
        let idx = found?;
        score += if prev_idx.is_some_and(|p| idx == p + 1) {
            10
        } else {
            2
        };
        prev_idx = Some(idx);
    }
    Some(score)
}

#[allow(clippy::too_many_lines)]
fn collect_items(editor: &Editor, state: &PanelState) -> Vec<CommandItem> {
    let mut items = Vec::new();
    for ws in Workspace::ALL {
        let sc = match ws {
            Workspace::Rig => "1",
            Workspace::Design => "2",
            Workspace::Ambient => "3",
            Workspace::Interactive => "4",
            Workspace::Perform => "5",
        };
        items.push(
            CommandItem::new(
                "Workspace",
                format!("{} ({})", ws.label(), ws.number()),
                format!("workspace {} {} {}", ws.number(), ws.label(), ws.hint()),
                CommandOp::GoWorkspace(ws),
            )
            .with_shortcut(sc),
        );
    }
    items.push(CommandItem::new(
        "Design",
        "Surfaces & layers",
        "design surfaces layers map",
        CommandOp::GoDesignTab(DesignTab::Surfaces),
    ));
    items.push(CommandItem::new(
        "Design",
        "Content library",
        "design looks media effects generators",
        CommandOp::GoDesignTab(DesignTab::Library),
    ));
    for (label, op, extra) in [
        (
            "Music & Soundtrack",
            CommandOp::GoShowTab(ShowTab::Show),
            "perform songs audio playlist show maker cues",
        ),
        (
            "Show Maker",
            CommandOp::GoShowTab(ShowTab::Show),
            "perform auto cues generate",
        ),
        (
            "Ambient scene & presets",
            CommandOp::GoWorkspace(Workspace::Ambient),
            "between shows widgets room preset",
        ),
        (
            "Room Lamp",
            CommandOp::GoWorkspace(Workspace::Ambient),
            "lightbar shade controller glow ambient",
        ),
        (
            "AI Companion",
            CommandOp::GoWorkspace(Workspace::Interactive),
            "avatar assistant speech dead zones interactive",
        ),
        (
            "Talk to Companion",
            CommandOp::GoWorkspace(Workspace::Interactive),
            "talk chat tell ask nova shh quiet companion",
        ),
        (
            "Automations (IFTTT)",
            CommandOp::GoWorkspace(Workspace::Ambient),
            "rules routines triggers notify rumble sunset schedule ambient",
        ),
        (
            "Game Mode & Room Breaker",
            CommandOp::GoWorkspace(Workspace::Interactive),
            "spout gamepad unity arcade interactive",
        ),
        (
            "Keyboard & Phone Remote & OSC & MIDI & Camera",
            CommandOp::GoShowTab(ShowTab::Control),
            "perform controllers",
        ),
        (
            "Switch Starter / Studio mode",
            CommandOp::ToggleUiMode,
            "disclosure beginner advanced starter studio",
        ),
    ] {
        items.push(CommandItem::new(
            "Panel",
            label,
            format!("{label} {extra}"),
            op,
        ));
    }

    let first_scanned = editor
        .project
        .outputs
        .iter()
        .find(|o| editor.scans.get(&o.id).is_some())
        .map(|o| o.id.clone());
    items.push(CommandItem::new(
        "Co-Pilot",
        "Toggle Lumap Co-Pilot drawer",
        "assistant claude ai copilot drawer",
        CommandOp::ToggleCopilot,
    ));
    items.push(
        CommandItem::new(
            "Co-Pilot",
            "Review scan with Lumap Co-Pilot",
            "assistant claude review fix scan copilot",
            CommandOp::ReviewScanWithCopilot(first_scanned.clone()),
        )
        .disabled_when(
            first_scanned
                .is_none()
                .then(|| "Scan a projector first".into()),
        ),
    );
    items.push(
        CommandItem::new(
            "Lab",
            if state.lab.paused {
                "Resume Lab automation"
            } else {
                "Pause Lab automation"
            },
            "lab automation pause resume agent",
            CommandOp::ToggleLabPause,
        )
        .disabled_when((!state.lab.active).then(|| "Lab automation is not active".into())),
    );
    items.push(
        CommandItem::new(
            "Lab",
            "Open Lab activity popover",
            "lab automation history log activity",
            CommandOp::OpenLabActivity,
        )
        .disabled_when((!state.lab.active).then(|| "Lab automation is not active".into())),
    );

    let no_outputs = editor.project.outputs.is_empty();
    let no_surfaces = editor.project.surfaces.is_empty();
    for (label, op, sc, disabled) in [
        (
            "Toggle grid overlay",
            CommandOp::ToggleGrid,
            Some("G"),
            None,
        ),
        (
            "Toggle wall photo overlay",
            CommandOp::ToggleWallPhoto,
            None,
            None,
        ),
        (
            "Toggle Simulate room optics",
            CommandOp::ToggleFocusPreview,
            None,
            None,
        ),
        (
            "Toggle focus blur map",
            CommandOp::ToggleFocusMap,
            None,
            None,
        ),
        (
            "Toggle unreached shadows overlay",
            CommandOp::ToggleUnreached,
            None,
            None,
        ),
        (
            "Toggle room edges overlay",
            CommandOp::ToggleFeatures,
            None,
            None,
        ),
        (
            "Toggle found surfaces overlay",
            CommandOp::ToggleFound,
            None,
            None,
        ),
        (
            "Toggle AI dead zones overlay",
            CommandOp::ToggleDeadZones,
            None,
            None,
        ),
        (
            "Scan the room (every projector)",
            CommandOp::ScanAll,
            None,
            no_outputs.then(|| "Add a projector first".into()),
        ),
        (
            "Open Room Calibration Studio",
            CommandOp::OpenCalibrationStudio,
            None,
            None,
        ),
        (
            "Check projector drift / alignment",
            CommandOp::AlignCheck,
            None,
            no_surfaces.then(|| "Add a surface first".into()),
        ),
        (
            "Go live (Show Mode)",
            CommandOp::GoLive,
            Some("F10"),
            no_outputs.then(|| "Add a projector first".into()),
        ),
        (
            if editor.project.blackout {
                "End blackout"
            } else {
                "Blackout"
            },
            CommandOp::Bus(lumap_core::command::Command::ToggleBlackout),
            Some("B"),
            None,
        ),
        (
            "Identify projectors",
            CommandOp::Bus(lumap_core::command::Command::Identify),
            Some("I"),
            no_outputs.then(|| "Add a projector first".into()),
        ),
        (
            "Hold / release projector wall snapshot",
            CommandOp::Bus(lumap_core::command::Command::SetWallHeld {
                held: !editor.stage.wall_held,
            }),
            None,
            None,
        ),
        (
            "Push canvas edits to held wall",
            CommandOp::Bus(lumap_core::command::Command::PushToWall),
            None,
            (!editor.stage.wall_held).then(|| "Engage Hold Wall first".into()),
        ),
        (
            "Show / hide projector preview windows",
            CommandOp::ToggleProjectors,
            None,
            None,
        ),
        (
            "Wall Sim: Toggle Simulated Wall Mini-Window",
            CommandOp::ToggleWallSim,
            Some("Ctrl+Shift+M"),
            None,
        ),
        (
            "Wall Sim: Pop out / dock Mini-Window",
            CommandOp::WallSimToggleHost,
            None,
            None,
        ),
        (
            "Wall Sim: Compare Raw vs Simulated Wall (Split Wipe)",
            CommandOp::WallSimSplitWipe,
            None,
            None,
        ),
        (
            "Wall Sim: Show Raw Projector output",
            CommandOp::WallSimRaw,
            None,
            None,
        ),
        (
            "Wall Sim: Show All Projectors on scanned room",
            CommandOp::WallSimAllProjectors,
            None,
            None,
        ),
        ("Save show", CommandOp::Save, Some("Ctrl+S"), None),
        ("Save room spot…", CommandOp::OpenSaveSpot, None, None),
        ("Settings…", CommandOp::OpenSettings, None, None),
        ("Keyboard shortcuts", CommandOp::OpenHelp, Some("?"), None),
        (
            "Open the documentation",
            CommandOp::OpenDocs(
                "Documentation",
                super::dialogs::help_topics::DOCUMENTATION_TARGET,
            ),
            None,
            editor
                .show_mode
                .then(|| super::dialogs::help_topics::DISABLED_IN_SHOW_MODE.into()),
        ),
        (
            "Open the first-show tutorial",
            CommandOp::OpenDocs(
                "Your first show",
                super::dialogs::help_topics::FIRST_SHOW_TARGET,
            ),
            None,
            editor
                .show_mode
                .then(|| super::dialogs::help_topics::DISABLED_IN_SHOW_MODE.into()),
        ),
        (
            "Troubleshooting",
            CommandOp::OpenDocs(
                "Troubleshooting",
                super::dialogs::help_topics::TROUBLESHOOTING_TARGET,
            ),
            None,
            editor
                .show_mode
                .then(|| super::dialogs::help_topics::DISABLED_IN_SHOW_MODE.into()),
        ),
        (
            "Show / hide coach tips bar",
            CommandOp::ToggleCoach,
            None,
            None,
        ),
        ("Play Room Breaker", CommandOp::PlayRoomBreaker, None, None),
        (
            "Stop the room game",
            CommandOp::Bus(lumap_core::command::Command::StopRoomBreaker),
            None,
            (!editor.builtin_game_active()).then(|| "No room game is running".into()),
        ),
        (
            "Toggle ambient on wall",
            CommandOp::Bus(lumap_core::command::Command::ToggleAmbient),
            Some("A"),
            None,
        ),
        ("Apply Snow that settles", CommandOp::ApplySnow, None, None),
        ("Rescan displays", CommandOp::RescanDisplays, None, None),
    ] {
        let mut item = CommandItem::new("Action", label, label, op).disabled_when(disabled);
        if let Some(key) = sc {
            item = item.with_shortcut(key);
        }
        items.push(item);
    }
    // Every other built-in game, by its name and what it is.
    for game in lumap_core::arcade::GameKind::ALL.into_iter().skip(1) {
        items.push(CommandItem::new(
            "Action",
            game.play_label(),
            format!("{} {}", game.play_label(), game.blurb()),
            CommandOp::Bus(lumap_core::command::Command::PlayRoomGame {
                game: game.name().into(),
            }),
        ));
    }
    // And those somebody made.
    for own in &editor.project.game.own {
        items.push(CommandItem::new(
            "Action",
            format!("Play {}", own.name),
            format!("game {} {}", own.name, own.sentence()),
            CommandOp::Bus(lumap_core::command::Command::PlayRoomGame {
                game: own.name.clone(),
            }),
        ));
    }
    // Every atmosphere, by its name and what it brings, so "breath" or "vinyl" finds it.
    for preset in crate::editor::state::ambient::AmbientPreset::ALL {
        items.push(CommandItem::new(
            "Action",
            format!("Ambient preset: {}", preset.label()),
            format!("atmosphere {} {}", preset.label(), preset.blurb()),
            CommandOp::AmbientPreset(preset),
        ));
    }
    room_effect_items(editor, &mut items);
    let no_surf_selected = !matches!(editor.selection, Selection::Surface { .. });
    for (label, op, sc) in [
        (
            "Bring surface forward",
            CommandOp::OrderSelected {
                forward: true,
                extreme: false,
            },
            Some("Ctrl+]"),
        ),
        (
            "Send surface backward",
            CommandOp::OrderSelected {
                forward: false,
                extreme: false,
            },
            Some("Ctrl+["),
        ),
        (
            "Bring surface to front",
            CommandOp::OrderSelected {
                forward: true,
                extreme: true,
            },
            Some("Ctrl+Shift+]"),
        ),
        (
            "Send surface to back",
            CommandOp::OrderSelected {
                forward: false,
                extreme: true,
            },
            Some("Ctrl+Shift+["),
        ),
        (
            "Group selected surfaces",
            CommandOp::GroupSelectedSurfaces,
            None,
        ),
    ] {
        let mut item = CommandItem::new("Surface", label, label, op)
            .disabled_when(no_surf_selected.then(|| "Select a surface first".into()));
        if let Some(key) = sc {
            item = item.with_shortcut(key);
        }
        items.push(item);
    }
    let made = |id: &str| !state.show_made && lumap_core::autoshow::is_made(id);
    for s in editor.project.surfaces.iter().filter(|s| !made(&s.id)) {
        items.push(CommandItem::new(
            "Surface",
            format!("Select surface {}", s.id),
            format!("surface {} {} {}", s.id, s.output, s.source),
            CommandOp::Bus(lumap_core::command::Command::SelectSurface { id: s.id.clone() }),
        ));
    }
    for c in &editor.project.cues {
        let title = if c.name.trim().is_empty() {
            c.id.clone()
        } else {
            format!("{} ({})", c.name, c.id)
        };
        items.push(CommandItem::new(
            "Cue",
            format!("GO cue {title}"),
            format!("cue go {} {}", c.id, c.name),
            CommandOp::Bus(lumap_core::command::Command::GoCue {
                id: Some(c.id.clone()),
            }),
        ));
    }
    for m in &state.saved_mappings {
        items.push(CommandItem::new(
            "Saved spot",
            format!("Load room spot {}", m.name),
            format!("spot mapping {} {}", m.name, m.note),
            CommandOp::ApplySpot(m.path.clone()),
        ));
    }
    items
}

/// One "Apply room effect" action for every room effect but Snow (which has its own), each
/// put live across the whole scanned room the way its library tile is.
fn room_effect_items(editor: &Editor, items: &mut Vec<CommandItem>) {
    use lumap_core::project::RoomEffect;
    let refused = editor
        .show_mode
        .then(|| "Leave show mode to apply room effects".to_string());
    for effect in RoomEffect::ALL {
        if effect == RoomEffect::Snow {
            continue;
        }
        let label = format!("Apply room effect: {}", effect.label());
        let keywords = format!("{label} room fx {}", effect.blurb());
        items.push(
            CommandItem::new(
                "Action",
                label,
                keywords,
                CommandOp::ApplyRoomEffect(effect),
            )
            .disabled_when(refused.clone()),
        );
    }
}

fn execute_bus(cmd: lumap_core::command::Command, editor: &mut Editor, state: &mut PanelState) {
    if let lumap_core::command::Command::SelectSurface { .. } = &cmd {
        if state.workspace != Workspace::Design {
            state.workspace = Workspace::Design;
        }
    } else if let lumap_core::command::Command::GoCue { .. } = &cmd {
        state.workspace = Workspace::Perform;
        state.show_tab = ShowTab::Show;
    }
    let now = editor.sources.time();
    if let Err(why) = editor.dispatch(
        lumap_core::command::CommandEnvelope::new(lumap_core::command::Actor::Palette, cmd),
        now,
    ) {
        editor.status = why;
    }
}

/// Whether the start page shows what `op` does; anything else would seem to do nothing there.
fn stays_on_the_start_page(op: &CommandOp) -> bool {
    matches!(
        op,
        CommandOp::OpenSettings
            | CommandOp::OpenHelp
            | CommandOp::OpenDocs(_, _)
            | CommandOp::OpenSaveSpot
            | CommandOp::Save
            | CommandOp::ApplySpot(_)
            | CommandOp::ToggleUiMode
            | CommandOp::ToggleLabPause
    )
}

fn execute(
    ctx: &egui::Context,
    op: CommandOp,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    if !stays_on_the_start_page(&op) {
        state.home = false;
    }
    match op {
        CommandOp::Bus(cmd) => execute_bus(cmd, editor, state),
        CommandOp::GoWorkspace(ws) => state.workspace = ws,
        CommandOp::GoDesignTab(tab) => {
            state.workspace = Workspace::Design;
            state.design_tab = tab;
        }
        CommandOp::GoShowTab(tab) => {
            state.workspace = Workspace::Perform;
            state.show_tab = tab;
            editor.selection = Selection::None;
            editor.extra_selected.clear();
        }
        CommandOp::ToggleCopilot => actions.assistant_toggle = true,
        CommandOp::ReviewScanWithCopilot(proj) => {
            if let Some(id) = proj {
                actions.fix_scan_with_claude = Some(id);
            }
        }
        CommandOp::ToggleLabPause => state.lab.paused = !state.lab.paused,
        CommandOp::OpenLabActivity => state.lab.popover_open = true,
        CommandOp::ToggleUiMode => {
            let next = match state.ui_mode {
                crate::settings::UiMode::Starter => crate::settings::UiMode::Studio,
                crate::settings::UiMode::Studio => crate::settings::UiMode::Starter,
            };
            state.ui_mode = next;
            actions.set_ui_mode = Some(next);
        }
        CommandOp::ToggleGrid
        | CommandOp::ToggleWallPhoto
        | CommandOp::ToggleFound
        | CommandOp::ToggleUnreached
        | CommandOp::ToggleFeatures
        | CommandOp::ToggleFocusMap
        | CommandOp::ToggleFocusPreview
        | CommandOp::ToggleDeadZones => execute_canvas_toggle(&op, canvas),
        CommandOp::ApplySpot(path) => actions.apply_mapping = Some(path),
        CommandOp::OpenSettings => state.settings_open = true,
        CommandOp::OpenHelp => state.help = true,
        CommandOp::OpenDocs(title, target) => super::dialogs::help_topics::open_target(
            ctx,
            title,
            target,
            editor.show_mode,
            !editor.open_outputs.is_empty(),
        ),
        CommandOp::OpenSaveSpot => state.open_save_mapping(&editor.project.name),
        CommandOp::GoLive => state.golive = true,
        CommandOp::ToggleProjectors => actions.toggle_projectors = true,
        CommandOp::ToggleWallSim => actions.toggle_wall_sim = true,
        CommandOp::WallSimToggleHost => actions.wall_sim_toggle_host = true,
        CommandOp::WallSimSplitWipe => {
            actions.wall_sim_mode = Some(crate::settings::WallSimModeSetting::SplitWipeCompare);
        }
        CommandOp::WallSimRaw => {
            actions.wall_sim_mode = Some(crate::settings::WallSimModeSetting::RawProjector);
        }
        CommandOp::WallSimAllProjectors => actions.wall_sim_all_projectors = true,
        CommandOp::Save => actions.save = true,
        CommandOp::ScanAll => actions.scan = Some((crate::editor::scan::Kind::Full, None)),
        CommandOp::OpenCalibrationStudio => {
            actions.open_calibration_studio =
                Some(crate::editor::panels::scan::StudioTab::QuickScan);
        }
        CommandOp::AlignCheck => {
            let surfaces = editor
                .project
                .surfaces
                .iter()
                .map(|s| s.id.clone())
                .collect();
            actions.align = Some(crate::editor::scan::align::Ask::Start {
                surfaces,
                auto: false,
            });
        }
        CommandOp::ToggleCoach => state.coach_dismissed = !state.coach_dismissed,
        CommandOp::PlayRoomBreaker => actions.quick_play_game = true,
        CommandOp::AmbientPreset(preset) => actions.ambient_preset = Some(preset),
        CommandOp::ApplySnow => {
            actions.quick_room_effect = Some(lumap_core::project::RoomEffect::Snow);
        }
        CommandOp::ApplyRoomEffect(effect) => actions.quick_room_effect = Some(effect),
        CommandOp::RescanDisplays => actions.rescan_displays = true,
        CommandOp::OrderSelected { forward, extreme } => {
            apply_order_selected(editor, forward, extreme);
        }
        CommandOp::GroupSelectedSurfaces => group_selected_surfaces(editor),
    }
    state.palette.open = false;
    state.palette.focus_pending = false;
}

fn execute_canvas_toggle(op: &CommandOp, canvas: &mut CanvasState) {
    if let Some(flag) = match op {
        CommandOp::ToggleGrid => Some(&mut canvas.show_grid),
        CommandOp::ToggleWallPhoto => Some(&mut canvas.wall_photo),
        CommandOp::ToggleFound => Some(&mut canvas.show_found),
        CommandOp::ToggleUnreached => Some(&mut canvas.show_unreached),
        CommandOp::ToggleFeatures => Some(&mut canvas.show_features),
        CommandOp::ToggleFocusMap => Some(&mut canvas.focus.map),
        CommandOp::ToggleFocusPreview => Some(&mut canvas.focus.preview),
        CommandOp::ToggleDeadZones => Some(&mut canvas.companion.show_dead_zones),
        _ => None,
    } {
        *flag = !*flag;
    }
}

fn apply_order_selected(editor: &mut Editor, forward: bool, extreme: bool) {
    if let Selection::Surface { id, .. } = editor.selection.clone() {
        if extreme {
            editor.send_surface(&id, forward);
        } else {
            editor.move_surface(&id, if forward { 1 } else { -1 });
        }
    }
}

fn group_selected_surfaces(editor: &mut Editor) {
    let selected = editor.selected_surfaces();
    let Some(output) = selected
        .first()
        .and_then(|id| editor.project.surface(id))
        .map(|s| s.output.clone())
    else {
        return;
    };
    let members: Vec<String> = selected
        .into_iter()
        .filter(|id| {
            editor
                .project
                .surface(id)
                .is_some_and(|s| s.output == output)
        })
        .collect();
    let n = editor
        .project
        .groups
        .iter()
        .filter(|g| g.output == output)
        .count()
        + 1;
    editor.create_group(&output, &format!("Group {n}"), &members);
}

/// Renders the global `Ctrl+K` command palette modal when open.
#[allow(clippy::too_many_lines)]
pub fn palette_modal(
    ctx: &egui::Context,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    if !state.palette.open {
        return;
    }
    let items = collect_items(editor, state);
    let mut ranked: Vec<(i32, CommandItem)> = items
        .into_iter()
        .filter_map(|item| {
            let combined = format!("{} {} {}", item.category, item.label, item.keywords);
            fuzzy_score(&state.palette.query, &combined).map(|score| (score, item))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
    ranked.truncate(40);
    if !ranked.is_empty() && state.palette.selected >= ranked.len() {
        state.palette.selected = ranked.len() - 1;
    }

    let (up, down, enter, esc) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if esc {
        state.palette.open = false;
        state.palette.focus_pending = false;
        return;
    }
    let nav_moved = (up || down) && !ranked.is_empty();
    if up && !ranked.is_empty() {
        state.palette.selected = state.palette.selected.saturating_sub(1);
    }
    if down && !ranked.is_empty() {
        state.palette.selected = (state.palette.selected + 1).min(ranked.len() - 1);
    }

    let mut chosen_idx: Option<usize> = enter.then_some(state.palette.selected);
    let mut close = false;
    let vp = ctx.content_rect();
    let modal_w = (vp.width() - 48.0).clamp(280.0, 480.0);
    let results_h = (vp.height() - 180.0).clamp(160.0, 320.0);
    let modal = egui::Modal::new(egui::Id::unique("lumap-command-palette"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_width(modal_w);
            ui.horizontal(|ui| {
                ui.heading("Command palette");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        close = true;
                    }
                    ui.label(RichText::new("Ctrl+K · Esc").weak().small());
                });
            });
            ui.add_space(4.0);
            let search = ui.add(
                egui::TextEdit::singleline(&mut state.palette.query)
                    .desired_width(f32::INFINITY)
                    .hint_text("Jump to any step, card, surface, cue, overlay, or action…"),
            );
            search.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search commands")
            });
            if state.palette.focus_pending {
                search.request_focus();
                state.palette.focus_pending = false;
            }
            if search.changed() {
                state.palette.selected = 0;
            }
            ui.add_space(6.0);
            if ranked.is_empty() {
                ui.label(RichText::new("No matching commands").weak());
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("lumap-palette-results")
                    .auto_shrink([false, true])
                    .min_scrolled_height(results_h.min(ranked.len() as f32 * 28.0 + 16.0))
                    .max_height(results_h)
                    .show(ui, |ui| {
                        for (idx, (_, item)) in ranked.iter().enumerate() {
                            let selected = idx == state.palette.selected;
                            let disabled = item.disabled_reason.as_deref();
                            ui.push_id(("palette-row", idx), |ui| {
                                let row = ui
                                    .horizontal(|ui| {
                                        crate::theme::pill_tone(
                                            ui,
                                            item.category,
                                            if selected && disabled.is_none() {
                                                crate::theme::PillTone::Signal
                                            } else {
                                                crate::theme::PillTone::Neutral
                                            },
                                        );
                                        let label_txt = if disabled.is_some() {
                                            RichText::new(&item.label).color(crate::theme::MUTED)
                                        } else {
                                            RichText::new(&item.label)
                                        };
                                        let resp = ui
                                            .add_enabled(
                                                disabled.is_none(),
                                                egui::Button::selectable(selected, label_txt),
                                            )
                                            .on_disabled_hover_text(disabled.unwrap_or_default());
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if let Some(sc) = item.shortcut {
                                                    crate::theme::keycap(ui, sc);
                                                }
                                                if let Some(reason) = disabled {
                                                    ui.label(
                                                        RichText::new(reason)
                                                            .small()
                                                            .color(crate::theme::MUTED),
                                                    );
                                                }
                                            },
                                        );
                                        resp
                                    })
                                    .inner;
                                if selected && nav_moved {
                                    row.scroll_to_me(Some(egui::Align::Center));
                                }
                                if row.clicked() && disabled.is_none() {
                                    chosen_idx = Some(idx);
                                }
                            });
                        }
                    });
            }
        });
    if close || modal.should_close() {
        state.palette.open = false;
        state.palette.focus_pending = false;
        return;
    }
    if let Some(idx) = chosen_idx {
        if idx < ranked.len() && ranked[idx].1.disabled_reason.is_none() {
            let (_, item) = ranked.remove(idx);
            execute(ctx, item.op, editor, canvas, state, actions);
        }
    }
}
