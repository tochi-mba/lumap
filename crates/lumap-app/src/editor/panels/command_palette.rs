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
    OpenSaveSpot,
    GoLive,
    ToggleProjectors,
    Save,
    ScanAll,
    AlignCheck,
    ToggleCoach,
    PlayRoomBreaker,
    AmbientPreset(crate::editor::state::ambient::AmbientPreset),
    ApplySnow,
    RescanDisplays,
}

struct CommandItem {
    category: &'static str,
    label: String,
    keywords: String,
    op: CommandOp,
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
        items.push(CommandItem {
            category: "Workspace",
            label: format!("{} ({})", ws.label(), ws.number()),
            keywords: format!("workspace {} {} {}", ws.number(), ws.label(), ws.hint()),
            op: CommandOp::GoWorkspace(ws),
        });
    }
    items.push(CommandItem {
        category: "Design",
        label: "Surfaces & layers".into(),
        keywords: "design surfaces layers map".into(),
        op: CommandOp::GoDesignTab(DesignTab::Surfaces),
    });
    items.push(CommandItem {
        category: "Design",
        label: "Content library".into(),
        keywords: "design looks media effects generators".into(),
        op: CommandOp::GoDesignTab(DesignTab::Library),
    });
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
            "Automations (IFTTT)",
            CommandOp::GoWorkspace(Workspace::Interactive),
            "rules triggers notify rumble interactive",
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
            "Toggle Lumap Co-Pilot drawer",
            CommandOp::ToggleCopilot,
            "assistant claude ai copilot drawer",
        ),
        (
            "Switch Starter / Studio mode",
            CommandOp::ToggleUiMode,
            "disclosure beginner advanced starter studio",
        ),
    ] {
        items.push(CommandItem {
            category: "Panel",
            label: label.to_string(),
            keywords: format!("{label} {extra}"),
            op,
        });
    }
    for (label, op) in [
        ("Toggle grid overlay", CommandOp::ToggleGrid),
        ("Toggle wall photo overlay", CommandOp::ToggleWallPhoto),
        ("Toggle room preview overlay", CommandOp::ToggleFocusPreview),
        ("Toggle focus blur map", CommandOp::ToggleFocusMap),
        (
            "Toggle unreached shadows overlay",
            CommandOp::ToggleUnreached,
        ),
        ("Toggle room features overlay", CommandOp::ToggleFeatures),
        ("Toggle found surfaces overlay", CommandOp::ToggleFound),
        ("Toggle AI dead zones overlay", CommandOp::ToggleDeadZones),
        ("Scan the room (every projector)", CommandOp::ScanAll),
        ("Check projector drift / alignment", CommandOp::AlignCheck),
        ("Go live (Show Mode)", CommandOp::GoLive),
        (
            "Toggle Blackout",
            CommandOp::Bus(lumap_core::command::Command::ToggleBlackout),
        ),
        (
            "Identify projectors",
            CommandOp::Bus(lumap_core::command::Command::Identify),
        ),
        (
            "Hold / release projector wall snapshot",
            CommandOp::Bus(lumap_core::command::Command::SetWallHeld {
                held: !editor.stage.wall_held,
            }),
        ),
        (
            "Push canvas edits to held wall",
            CommandOp::Bus(lumap_core::command::Command::PushToWall),
        ),
        (
            "Show / hide projector preview windows",
            CommandOp::ToggleProjectors,
        ),
        ("Save show", CommandOp::Save),
        ("Save room spot…", CommandOp::OpenSaveSpot),
        ("Settings…", CommandOp::OpenSettings),
        ("Keyboard shortcuts", CommandOp::OpenHelp),
        ("Show / hide coach tips bar", CommandOp::ToggleCoach),
        ("Play Room Breaker", CommandOp::PlayRoomBreaker),
        (
            "Stop Room Breaker",
            CommandOp::Bus(lumap_core::command::Command::StopRoomBreaker),
        ),
        (
            "Toggle ambient on wall",
            CommandOp::Bus(lumap_core::command::Command::ToggleAmbient),
        ),
        (
            "Ambient preset: Warm room",
            CommandOp::AmbientPreset(crate::editor::state::ambient::AmbientPreset::WarmRoom),
        ),
        (
            "Ambient preset: Desk focus",
            CommandOp::AmbientPreset(crate::editor::state::ambient::AmbientPreset::DeskFocus),
        ),
        (
            "Ambient preset: Calm night",
            CommandOp::AmbientPreset(crate::editor::state::ambient::AmbientPreset::CalmNight),
        ),
        ("Apply Snow that settles", CommandOp::ApplySnow),
        ("Rescan displays", CommandOp::RescanDisplays),
    ] {
        items.push(CommandItem {
            category: "Action",
            label: label.to_string(),
            keywords: label.to_string(),
            op,
        });
    }
    for s in &editor.project.surfaces {
        items.push(CommandItem {
            category: "Surface",
            label: format!("Select surface {}", s.id),
            keywords: format!("surface {} {} {}", s.id, s.output, s.source),
            op: CommandOp::Bus(lumap_core::command::Command::SelectSurface { id: s.id.clone() }),
        });
    }
    for c in &editor.project.cues {
        let title = if c.name.trim().is_empty() {
            c.id.clone()
        } else {
            format!("{} ({})", c.name, c.id)
        };
        items.push(CommandItem {
            category: "Cue",
            label: format!("GO cue {title}"),
            keywords: format!("cue go {} {}", c.id, c.name),
            op: CommandOp::Bus(lumap_core::command::Command::GoCue {
                id: Some(c.id.clone()),
            }),
        });
    }
    for m in &state.saved_mappings {
        items.push(CommandItem {
            category: "Saved spot",
            label: format!("Load room spot {}", m.name),
            keywords: format!("spot mapping {} {}", m.name, m.note),
            op: CommandOp::ApplySpot(m.path.clone()),
        });
    }
    items
}

fn execute(
    op: CommandOp,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    match op {
        CommandOp::Bus(cmd) => {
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
        CommandOp::ToggleUiMode => {
            let next = match state.ui_mode {
                crate::settings::UiMode::Starter => crate::settings::UiMode::Studio,
                crate::settings::UiMode::Studio => crate::settings::UiMode::Starter,
            };
            state.ui_mode = next;
            actions.set_ui_mode = Some(next);
        }
        CommandOp::ToggleGrid => canvas.show_grid = !canvas.show_grid,
        CommandOp::ToggleWallPhoto => canvas.wall_photo = !canvas.wall_photo,
        CommandOp::ToggleFound => canvas.show_found = !canvas.show_found,
        CommandOp::ToggleUnreached => canvas.show_unreached = !canvas.show_unreached,
        CommandOp::ToggleFeatures => canvas.show_features = !canvas.show_features,
        CommandOp::ToggleFocusMap => canvas.focus.map = !canvas.focus.map,
        CommandOp::ToggleFocusPreview => canvas.focus.preview = !canvas.focus.preview,
        CommandOp::ToggleDeadZones => {
            canvas.companion.show_dead_zones = !canvas.companion.show_dead_zones;
        }
        CommandOp::ApplySpot(path) => actions.apply_mapping = Some(path),
        CommandOp::OpenSettings => state.settings_open = true,
        CommandOp::OpenHelp => state.help = true,
        CommandOp::OpenSaveSpot => state.open_save_mapping(&editor.project.name),
        CommandOp::GoLive => state.golive = true,
        CommandOp::ToggleProjectors => actions.toggle_projectors = true,
        CommandOp::Save => actions.save = true,
        CommandOp::ScanAll => actions.scan = Some((crate::editor::scan::Kind::Full, None)),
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
        CommandOp::RescanDisplays => actions.rescan_displays = true,
    }
    state.palette.open = false;
    state.palette.focus_pending = false;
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
                            ui.push_id(("palette-row", idx), |ui| {
                                let row = ui
                                    .horizontal(|ui| {
                                        crate::theme::pill_tone(
                                            ui,
                                            item.category,
                                            if selected {
                                                crate::theme::PillTone::Signal
                                            } else {
                                                crate::theme::PillTone::Neutral
                                            },
                                        );
                                        ui.add(
                                            egui::Button::selectable(selected, &item.label)
                                                .min_size(egui::vec2(ui.available_width(), 0.0)),
                                        )
                                    })
                                    .inner;
                                if selected && nav_moved {
                                    row.scroll_to_me(Some(egui::Align::Center));
                                }
                                if row.clicked() {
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
        if idx < ranked.len() {
            let (_, item) = ranked.remove(idx);
            execute(item.op, editor, canvas, state, actions);
        }
    }
}
