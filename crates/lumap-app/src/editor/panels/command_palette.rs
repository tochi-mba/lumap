//! Global `Ctrl+K` fuzzy command palette to jump to any workspace, panel, canvas overlay,
//! surface, cue, saved room spot, or action from anywhere in the editor.

use super::super::canvas::CanvasState;
use super::super::{Editor, Selection};
use super::missing::{self, Step, Want};
use super::shell::Workspace;
use super::steps::controllers::ShowTab;
use super::{Actions, DesignTab, PanelState};
use eframe::egui::{self, RichText};
use std::path::PathBuf;

mod acts;
mod library_items;
use acts::{apply_order_selected, execute_bus, execute_canvas_toggle, group_selected_surfaces};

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
    TestCard(lumap_sources::cards::Card),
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
    FirstLight,
    OpenSettings,
    OpenHelp,
    OpenDocs(&'static str, &'static str),
    OpenSaveSpot,
    GoLive,
    PartyNow,
    ToggleProjectors,
    ToggleWallSim,
    WallSimToggleHost,
    WallSimSplitWipe,
    WallSimRaw,
    WallSimAllProjectors,
    Save,
    ScanAll,
    AimCamera,
    OpenCalibrationStudio,
    AlignCheck,
    ToggleCoach,
    Undo,
    Redo,
    PlayRoomBreaker,
    AmbientPreset(crate::editor::state::ambient::AmbientPreset),
    ApplySnow,
    ApplyRoomEffect(lumap_core::project::RoomEffect),
    RescanDisplays,
    PutOnWall,
    LibraryTile(super::steps::content::Tile),
    OrderSelected { forward: bool, extreme: bool },
    GroupSelectedSurfaces,
}

struct CommandItem {
    category: &'static str,
    label: String,
    keywords: String,
    action_hint: Option<&'static str>,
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
            action_hint: None,
            shortcut: None,
            disabled_reason: None,
            op,
        }
    }

    fn toggle(
        category: &'static str,
        name: &str,
        on: bool,
        keywords: impl Into<String>,
        op: CommandOp,
    ) -> Self {
        Self::new(
            category,
            format!("{name}: {}", if on { "on" } else { "off" }),
            keywords,
            op,
        )
        .with_hint(if on { "turn off" } else { "turn on" })
    }

    fn with_hint(mut self, hint: &'static str) -> Self {
        self.action_hint = Some(hint);
        self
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

/// The step a greyed `item` waits for when lumap can do it, the end of its button's name, and
/// what is offered after it.
fn missing_step(item: &CommandItem, editor: &Editor) -> Option<(Step, &'static str, Vec<Want>)> {
    item.disabled_reason.as_ref()?;
    match &item.op {
        CommandOp::ReviewScanWithCopilot(_) => Some((
            Step::for_scan(editor, None),
            "review it with Co-Pilot",
            vec![Want::ReviewWithCopilot],
        )),
        CommandOp::ScanAll => Some((Step::AddProjector, "scan with it", vec![Want::ScanRoom])),
        CommandOp::AimCamera if editor.project.outputs.is_empty() => {
            Some((Step::AddProjector, "aim the camera", Vec::new()))
        }
        CommandOp::GoLive => Some((Step::AddProjector, "go live", Vec::new())),
        CommandOp::Bus(lumap_core::command::Command::Identify) => {
            Some((Step::AddProjector, "flash its name", Vec::new()))
        }
        _ => None,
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
fn collect_items(
    ctx: &egui::Context,
    editor: &Editor,
    canvas: &CanvasState,
    state: &PanelState,
) -> Vec<CommandItem> {
    use lumap_core::command::Command as C;
    use CommandOp::{
        AlignCheck, ApplySnow, Bus, GoDesignTab, GoLive, GoShowTab, GoWorkspace,
        OpenCalibrationStudio, OpenDocs, OpenHelp, OpenLabActivity, OpenSaveSpot, OpenSettings,
        PlayRoomBreaker, Redo, RescanDisplays, ReviewScanWithCopilot, Save, ScanAll, TestCard,
        ToggleCoach, ToggleCopilot, ToggleDeadZones, ToggleFeatures, ToggleFocusMap,
        ToggleFocusPreview, ToggleFound, ToggleGrid, ToggleLabPause, ToggleProjectors,
        ToggleUiMode, ToggleUnreached, ToggleWallPhoto, ToggleWallSim, Undo, WallSimAllProjectors,
        WallSimRaw, WallSimSplitWipe, WallSimToggleHost,
    };

    use super::dialogs::help_topics::{
        DOCUMENTATION_TARGET, FIRST_SHOW_TARGET, TROUBLESHOOTING_TARGET,
    };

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
                GoWorkspace(ws),
            )
            .with_shortcut(sc),
        );
    }

    macro_rules! panels {
        ($($cat:expr, $lbl:expr, $kw:expr => $op:expr;)*) => {
            $(items.push(CommandItem::new($cat, $lbl, format!("{} {}", $lbl, $kw), $op));)*
        };
    }
    panels! {
        "Design", "Surfaces & layers", "design surfaces layers map" => GoDesignTab(DesignTab::Surfaces);
        "Design", "Content library", "design looks media effects generators" => GoDesignTab(DesignTab::Library);
        "Panel", "Music & Soundtrack", "perform songs audio playlist show maker cues" => GoShowTab(ShowTab::Show);
        "Panel", "Show Maker", "perform auto cues generate" => GoShowTab(ShowTab::Show);
        "Panel", "Ambient scene & presets", "between shows widgets room preset" => GoWorkspace(Workspace::Ambient);
        "Panel", "Room Lamp", "lightbar shade controller glow ambient" => GoWorkspace(Workspace::Ambient);
        "Panel", "AI Companion", "avatar assistant speech dead zones interactive" => GoWorkspace(Workspace::Interactive);
        "Panel", "Talk to Companion", "talk chat tell ask nova shh quiet companion" => GoWorkspace(Workspace::Interactive);
        "Panel", "Automations (IFTTT)", "rules triggers notify rumble sunset schedule" => GoWorkspace(Workspace::Ambient);
        "Panel", "Game Mode & Room Breaker", "spout gamepad unity arcade interactive" => GoWorkspace(Workspace::Interactive);
        "Panel", "Keyboard & Phone Remote & OSC & MIDI & Camera", "perform controllers" => GoShowTab(ShowTab::Control);
    }
    let ui_kw = "switch starter studio mode show more tools fewer tools disclosure";
    items.push(CommandItem::toggle(
        "Panel",
        "Studio tools",
        state.ui_mode.is_studio(),
        ui_kw,
        ToggleUiMode,
    ));

    let first_scanned = editor
        .project
        .outputs
        .iter()
        .find(|o| editor.scans.get(&o.id).is_some())
        .map(|o| o.id.clone());
    let cp_kw = "toggle lumap co-pilot assistant claude ai copilot drawer";
    items.push(CommandItem::toggle(
        "Co-Pilot",
        "Co-Pilot",
        super::shell::copilot_open(ctx),
        cp_kw,
        ToggleCopilot,
    ));
    let no_scan = first_scanned
        .is_none()
        .then(|| "Scan a projector first".into());
    items.push(
        CommandItem::new(
            "Co-Pilot",
            "Review scan with Lumap Co-Pilot",
            "assistant claude review scan",
            ReviewScanWithCopilot(first_scanned),
        )
        .disabled_when(no_scan),
    );
    let lab_off = (!state.lab.active).then(|| "Lab automation is not active".into());
    let lab_lbl = if state.lab.paused {
        "Lab automation: paused"
    } else {
        "Lab automation: running"
    };
    items.push(
        CommandItem::new(
            "Lab",
            lab_lbl,
            "lab automation pause resume agent",
            ToggleLabPause,
        )
        .with_hint(if state.lab.paused { "resume" } else { "pause" })
        .disabled_when(lab_off.clone()),
    );
    items.push(
        CommandItem::new(
            "Lab",
            "Open Lab activity popover",
            "lab automation history log",
            OpenLabActivity,
        )
        .disabled_when(lab_off),
    );

    let no_out = editor
        .project
        .outputs
        .is_empty()
        .then(|| "Add a projector first".into());
    let no_aim = if editor.show_mode {
        Some("Leave show mode to aim the camera".into())
    } else if editor.project.blackout {
        Some("End blackout to aim the camera".into())
    } else {
        no_out.clone()
    };
    let no_surf = editor
        .project
        .surfaces
        .is_empty()
        .then(|| "Add a surface first".into());
    macro_rules! toggles {
        ($($name:expr, $on:expr, $kw:expr, $sc:expr => $op:expr;)*) => {
            $(
                let mut item = CommandItem::toggle("Action", $name, $on, $kw, $op);
                if let Some(key) = $sc {
                    item = item.with_shortcut(key);
                }
                items.push(item);
            )*
        };
    }
    let next_held = !editor.stage.wall_held;
    toggles! {
        "Grid", canvas.show_grid, "grid overlay", Some("G") => ToggleGrid;
        "Wall photo", canvas.wall_photo, "wall photo overlay", None => ToggleWallPhoto;
        "How sharp it will look", canvas.focus.preview, "simulate room optics focus", None => ToggleFocusPreview;
        "Focus map", canvas.focus.map, "focus blur map sharpness", None => ToggleFocusMap;
        "Where no light reaches", canvas.show_unreached, "unreached shadows", None => ToggleUnreached;
        "Room edges", canvas.show_features, "room edges features overlay", None => ToggleFeatures;
        "Found surfaces", canvas.show_found, "found surfaces overlay", None => ToggleFound;
        "Where the companion may not go", canvas.companion.show_dead_zones, "ai dead zones", None => ToggleDeadZones;
        "Blackout", editor.project.blackout, "blackout end blackout mute", Some("B") => Bus(C::ToggleBlackout);
        "Hold the wall", editor.stage.wall_held, "hold the wall let it follow", None => Bus(C::SetWallHeld { held: next_held });
        "Projector wall", !editor.open_outputs.is_empty(), "show hide projector wall", None => ToggleProjectors;
        "Practice wall", state.wall_sim_open, "practice wall sim mini-window", Some("Ctrl+Shift+M") => ToggleWallSim;
        "Coach tips bar", !state.coach_dismissed, "show hide coach tips bar", None => ToggleCoach;
        "Ambient on wall", editor.ambient.showing(), "toggle ambient on wall", Some("A") => Bus(C::ToggleAmbient);
    }

    let docs_locked = editor
        .show_mode
        .then(|| super::dialogs::help_topics::DISABLED_IN_SHOW_MODE.into());
    let no_undo = (!editor.can_undo()).then(|| super::shell::NOTHING_TO_UNDO.into());
    let no_redo = (!editor.history.can_redo()).then(|| super::shell::NOTHING_TO_REDO.into());
    let not_held = (!editor.stage.wall_held).then(|| "Press Hold the wall first".into());
    let no_party = editor.party_refused().map(Into::into);
    let no_game = (!editor.builtin_game_active()).then(|| "No room game is running".into());
    macro_rules! actions {
        ($($lbl:expr, $kw:expr, $sc:expr, $off:expr => $op:expr;)*) => {
            $(
                let mut item = CommandItem::new("Action", $lbl, $kw, $op).disabled_when($off);
                if let Some(key) = $sc {
                    item = item.with_shortcut(key);
                }
                items.push(item);
            )*
        };
    }
    let no_card = super::steps::patterns::why_not(editor).map(str::to_string);
    for card in lumap_sources::cards::Card::ALL {
        let label = format!("Test card: {}", card.question());
        let item = CommandItem::new("Action", label, card.found_by(), TestCard(card));
        items.push(item.disabled_when(no_card.clone()));
    }
    actions! {
        "Undo", "undo history step", Some("Ctrl+Z"), no_undo => Undo;
        "Redo", "redo history step", Some("Ctrl+Y"), no_redo => Redo;
        "Scan the room (every projector)", "scan room every projector", None, no_out.clone() => ScanAll;
        "Aim the camera", "aim it wall squares camera check", None, no_aim => CommandOp::AimCamera;
        "Open Room Calibration Studio", "room calibration studio scan", None, None => OpenCalibrationStudio;
        "Check projector drift / alignment", "drift alignment check", None, no_surf => AlignCheck;
        super::first_light::words::START, "first light guided first run new show projector", None, None => CommandOp::FirstLight;
        "Go live (Show Mode)", "go live show mode", Some("F10"), no_out.clone() => GoLive;
        crate::editor::party::PARTY_NOW, "party now dance music guests", None, no_party => CommandOp::PartyNow;
        "Flash the names", "identify projectors flash names", Some("I"), no_out => Bus(C::Identify);
        "Send to the wall", "send to the wall push canvas edits held", None, not_held => Bus(C::PushToWall);
        "Practice wall: Pop out / dock", "wall sim pop out dock mini window", None, None => WallSimToggleHost;
        "Practice wall: Side by side", "wall sim wipe side by side raw", None, None => WallSimSplitWipe;
        "Practice wall: As sent", "wall sim raw projector as sent", None, None => WallSimRaw;
        "Practice wall: Show all projectors on scanned room", "wall sim all", None, None => WallSimAllProjectors;
        "Save show", "save show", Some("Ctrl+S"), None => Save;
        "Save room spot…", "save room spot", None, None => OpenSaveSpot;
        "Settings…", "settings", None, None => OpenSettings;
        "Keyboard shortcuts", "keyboard shortcuts help", Some("?"), None => OpenHelp;
        "Open the documentation", "open docs help", None, docs_locked.clone() => OpenDocs("Documentation", DOCUMENTATION_TARGET);
        "Open the first-show tutorial", "open tutorial help", None, docs_locked.clone() => OpenDocs("Your first show", FIRST_SHOW_TARGET);
        "Troubleshooting", "troubleshooting help", None, docs_locked => OpenDocs("Troubleshooting", TROUBLESHOOTING_TARGET);
        "Play Room Breaker", "play room breaker game", None, None => PlayRoomBreaker;
        "Stop the room game", "stop room game", None, no_game => Bus(C::StopRoomBreaker);
        "Apply Snow that settles", "apply snow settles", None, None => ApplySnow;
        "Look for displays again", "rescan displays look for displays", None, None => RescanDisplays;
    }
    // Every other built-in game, by its name and what it is.
    for game in lumap_core::arcade::GameKind::ALL.into_iter().skip(1) {
        items.push(CommandItem::new(
            "Action",
            game.play_label(),
            format!("{} {}", game.play_label(), game.blurb()),
            Bus(C::PlayRoomGame {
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
            Bus(C::PlayRoomGame {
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
            Bus(C::SelectSurface { id: s.id.clone() }),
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
            Bus(C::GoCue {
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
    library_items::collect(editor, state, &mut items);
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

/// Whether the start page shows what `op` does; anything else would seem to do nothing there.
fn stays_on_the_start_page(op: &CommandOp) -> bool {
    matches!(
        op,
        CommandOp::FirstLight
            | CommandOp::OpenSettings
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
        CommandOp::FirstLight => actions.first_light = true,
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
        CommandOp::TestCard(card) => {
            if let Some(projector) = super::steps::patterns::projector_for(editor) {
                let kind = lumap_session::state::tool_stage::ToolKind::Card(card);
                editor.toggle_tool_stage(&projector, kind);
            }
        }
        CommandOp::OpenSaveSpot => state.open_save_mapping(&editor.project.name),
        CommandOp::GoLive => state.golive = true,
        CommandOp::ToggleProjectors => actions.toggle_projectors = true,
        CommandOp::PutOnWall => actions.open_placed_outputs = true,
        CommandOp::LibraryTile(tile) => library_items::execute_tile(&tile, editor, canvas),
        CommandOp::ToggleWallSim => actions.toggle_wall_sim = true,
        CommandOp::WallSimToggleHost => actions.wall_sim_toggle_host = true,
        CommandOp::AimCamera => {
            state.workspace = Workspace::Rig;
            super::steps::camera::request_aim_start(ctx);
        }
        other => execute_action(&other, editor, state, actions),
    }
    state.palette.open = false;
    state.palette.focus_pending = false;
}

fn execute_action(
    op: &CommandOp,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    match op {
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
        CommandOp::Undo => {
            editor.undo();
        }
        CommandOp::Redo => {
            editor.redo();
        }
        CommandOp::PlayRoomBreaker => actions.quick_play_game = true,
        CommandOp::AmbientPreset(preset) => actions.ambient_preset = Some(*preset),
        CommandOp::ApplySnow => {
            actions.quick_room_effect = Some(lumap_core::project::RoomEffect::Snow);
        }
        CommandOp::ApplyRoomEffect(effect) => actions.quick_room_effect = Some(*effect),
        CommandOp::RescanDisplays => actions.rescan_displays = true,
        CommandOp::PartyNow => actions.party = true,
        CommandOp::OrderSelected { forward, extreme } => {
            apply_order_selected(editor, *forward, *extreme);
        }
        CommandOp::GroupSelectedSurfaces => group_selected_surfaces(editor),
        _ => {}
    }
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
    let items = collect_items(ctx, editor, canvas, state);
    let mut ranked: Vec<(i32, CommandItem)> = items
        .into_iter()
        .filter_map(|item| library_items::score(&state.palette.query, &item).map(|s| (s, item)))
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
                                                if let Some((step, aim, wants)) =
                                                    missing_step(item, editor)
                                                {
                                                    // The button says it; the reason is on it.
                                                    close |= missing::row_button(
                                                        ui, editor, step, aim, wants,
                                                    );
                                                } else if let Some(reason) = disabled {
                                                    ui.label(
                                                        RichText::new(reason)
                                                            .small()
                                                            .color(crate::theme::MUTED),
                                                    );
                                                } else if let Some(hint) = item.action_hint {
                                                    ui.label(
                                                        RichText::new(hint)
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

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn toggles_read_live_state_and_renames_are_applied() {
        let ctx = egui::Context::default();
        let mut editor = Editor::new(demo_project(), None);
        let mut canvas = CanvasState::default();
        let state = PanelState::default();

        canvas.show_grid = true;
        canvas.focus.preview = true;
        canvas.show_unreached = false;
        canvas.companion.show_dead_zones = false;
        editor.project.blackout = true;

        let items = collect_items(&ctx, &editor, &canvas, &state);
        let find = |prefix: &str| {
            items
                .iter()
                .find(|i| i.label.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing item starting with {prefix}"))
        };
        assert_eq!(find("Grid:").label, "Grid: on");
        assert_eq!(find("Grid:").action_hint, Some("turn off"));
        assert_eq!(
            find("How sharp it will look:").label,
            "How sharp it will look: on"
        );
        assert_eq!(
            find("Where no light reaches:").label,
            "Where no light reaches: off"
        );
        assert_eq!(find("Where no light reaches:").action_hint, Some("turn on"));
        assert_eq!(
            find("Where the companion may not go:").label,
            "Where the companion may not go: off"
        );
        assert_eq!(find("Blackout:").label, "Blackout: on");
        assert_eq!(find("Blackout:").action_hint, Some("turn off"));
        assert!(items.iter().any(|i| i.label == "Undo"));
        assert!(items.iter().any(|i| i.label == "Redo"));
        assert_eq!(
            find("Aim the camera").disabled_reason.as_deref(),
            Some("End blackout to aim the camera")
        );

        // Every card by its question, and by what it used to be called.
        let sharp = find("Test card: Is it sharp?");
        assert!(sharp.disabled_reason.is_none() && sharp.keywords.contains("focus"));
        assert!(find("Test card: Are the").keywords.contains("colour bars"));
        editor.enter_show_mode();
        let items = collect_items(&ctx, &editor, &canvas, &state);
        let blocked = items.iter().filter(|i| i.label.starts_with("Test card:"));
        assert_eq!(blocked.filter(|i| i.disabled_reason.is_some()).count(), 4);
    }

    #[test]
    fn bus_errors_report_through_editor_problem() {
        let mut editor = Editor::new(demo_project(), None);
        let mut state = PanelState::default();
        execute_bus(
            lumap_core::command::Command::GoCue {
                id: Some("missing-cue".into()),
            },
            &mut editor,
            &mut state,
        );
        assert!(editor.problem.is_some());
    }
}
