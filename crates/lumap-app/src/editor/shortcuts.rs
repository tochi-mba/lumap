//! Keyboard shortcuts: one place that reads the keys of a frame and acts on them.

use super::{panels, LumapApp, Pending, Selection};
use eframe::egui;
use std::time::{Duration, Instant};

/// Keys pressed this frame.
#[derive(Debug, Default, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
struct Shortcuts {
    undo: bool,
    redo: bool,
    save: bool,
    save_as: bool,
    open: bool,
    new: bool,
    palette: bool,
    duplicate: bool,
    show: bool,
    escape: bool,
    go: bool,
    delete: bool,
    blackout: bool,
    ambient: bool,
    mute: bool,
    record: bool,
    identify: bool,
    grid: bool,
    snap: bool,
    lock: bool,
    help: bool,
    reset_view: bool,
    stage: bool,
    gamma_down: bool,
    gamma_up: bool,
    close_outputs: bool,
    workspace: Option<panels::shell::Workspace>,
}

impl LumapApp {
    #[allow(clippy::too_many_lines)]
    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let typing = ctx.egui_wants_keyboard_input();
        let pad = self.sync_gamepad();
        let game_active = self.editor.builtin_game_active();
        if game_active {
            let mut input = if typing {
                lumap_core::arcade::ArcadeInput::default()
            } else {
                ctx.input_mut(|i| {
                    let launch = i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::W);
                    let restart = i.consume_key(egui::Modifiers::NONE, egui::Key::R);
                    lumap_core::arcade::ArcadeInput {
                        left: i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::A),
                        right: i.key_down(egui::Key::ArrowRight) || i.key_down(egui::Key::D),
                        axis_x: 0.0,
                        launch,
                        restart,
                        pointer_x: None,
                    }
                })
            };
            self.editor.apply_gamepad(pad, &mut input);
            self.editor.tick_builtin_game(now, input);
            self.flush_gamepad_rumble();
            let sfx = self.editor.take_game_sfx();
            self.live
                .game_sfx
                .play_all(&sfx, self.editor.project.blackout, now);
        } else {
            self.live.game_sfx.reap();
        }
        let k = ctx.input_mut(|i| read_keys(i, typing, game_active));
        let live = self.editor.show_mode;
        if k.escape {
            if self.panels.help || self.panels.settings_open {
                self.panels.help = false;
                self.panels.settings_open = false;
                return;
            }
            if self.editor.pending.is_some() {
                self.editor.pending = None;
                return;
            }
            if self.panels.golive {
                self.panels.golive = false;
                return;
            }
            if self.panels.save_mapping_open {
                self.panels.save_mapping_open = false;
                self.panels.mapping_focus_pending = false;
                return;
            }
            if self.panels.palette.open {
                self.panels.palette.open = false;
                self.panels.palette.focus_pending = false;
                return;
            }
        }
        let modal_open = self.editor.pending.is_some()
            || self.editor.recovery.is_some()
            || self.panels.golive
            || self.panels.save_mapping_open
            || self.panels.settings_open
            || self.panels.palette.open;
        if self.panels.home {
            if !live && !modal_open {
                if k.open {
                    self.open_dialog();
                }
                if k.new {
                    self.request(Pending::New);
                }
            }
            if k.help && !typing && !modal_open {
                self.panels.help = !self.panels.help;
            }
            return;
        }
        if k.palette && !self.panels.home && !live {
            self.panels.palette.toggle();
            return;
        }
        if modal_open {
            return;
        }
        if !typing && !live {
            if k.undo {
                self.editor.undo();
            }
            if k.redo {
                self.editor.redo();
            }
        }
        if k.save {
            self.save();
        }
        // Nothing replaces the show, or asks where to put a copy, while it runs.
        if !live {
            if k.save_as {
                self.save_as();
            }
            if k.open {
                self.open_dialog();
            }
            if k.new {
                self.request(Pending::New);
            }
        }
        // F10 only goes live; leaving show mode always takes Escape twice.
        if k.show && !live && !typing {
            self.panels.golive = false;
            self.editor.enter_show_mode();
        }
        if k.escape {
            if self.canvas.tool != super::canvas::Tool::Edit {
                self.canvas.tool = super::canvas::Tool::Edit;
                self.canvas.picked = None;
                return;
            }
            if !live && game_active {
                self.editor.stop_builtin_game();
            } else {
                self.editor.press_escape(now, Duration::from_secs(2));
            }
        }
        if typing {
            return;
        }
        // Show mode answers only GO, blackout, record, help and Escape Escape: everything else could
        // change, close or label what the audience is looking at.
        if k.go {
            let clock = self.editor.sources.time();
            self.editor.cue_go_with_countdown(None, clock);
        }
        if k.blackout {
            let clock = self.editor.sources.time();
            self.editor.toggle_blackout(clock);
        }
        if game_active {
            if k.help {
                self.panels.help = !self.panels.help;
            }
            return;
        }
        if k.ambient && self.editor.current_ambient_drawable() {
            self.editor.ambient_toggle();
        }
        if k.mute {
            let on = !self.editor.project.ambient.sound;
            self.editor.ambient_settings(|a| a.sound = on);
            self.editor.status = format!("ambient sound {}", if on { "on" } else { "muted" });
        }
        if k.record {
            self.record_key(now);
        }
        if k.help {
            self.panels.help = !self.panels.help;
        }
        if live {
            return;
        }
        if k.delete {
            self.editor.delete_selection();
        }
        if k.duplicate {
            if let Selection::Surface { id, .. } = self.editor.selection.clone() {
                self.editor.duplicate_surface(&id);
            }
        }
        if k.identify {
            self.editor.identify(now);
        }
        if k.grid {
            self.canvas.show_grid = !self.canvas.show_grid;
        }
        if k.snap {
            self.canvas.handles.snap = !self.canvas.handles.snap;
        }
        if k.lock {
            if let Selection::Surface { id, .. } = self.editor.selection.clone() {
                let locked = self.editor.is_locked(&id);
                self.editor.set_locked(&id, !locked);
            }
        }
        if k.stage {
            self.canvas.view = if self.canvas.is_stage() {
                super::canvas::CanvasView::Projector
            } else {
                super::canvas::CanvasView::Stage
            };
        }
        if k.close_outputs && !live {
            self.editor.open_outputs.clear();
            self.editor.status = "Closed all projector windows (Ctrl+Shift+D).".into();
        }
        if k.gamma_down || k.gamma_up {
            let target_id = match &self.editor.selection {
                Selection::Output(id) => Some(id.clone()),
                _ => self.canvas.output.clone(),
            };
            if let Some(id) = target_id {
                let delta = if k.gamma_up { 0.05 } else { -0.05 };
                self.editor.adjust_blend_gamma(&id, delta);
            }
        }
        if k.reset_view {
            self.canvas.reset_view();
        }
        if let Some(ws) = k.workspace {
            if !self.panels.home {
                self.panels.workspace = ws;
            }
        }
    }
}

/// Reads this frame's shortcuts. While a text field has focus, only the Ctrl shortcuts that
/// do not edit text (save, open, new) and F10 are taken; every other key, Backspace, Delete,
/// Ctrl+Z and the arrows included, is left for the field. The Shift variants are matched
/// before the plain ones, because egui's matching ignores an extra Shift: otherwise
/// Ctrl+Shift+Z would undo and Ctrl+Shift+S would save.
fn read_keys(i: &mut egui::InputState, typing: bool, game_active: bool) -> Shortcuts {
    use egui::{Key, Modifiers};
    let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
    let save_as = i.consume_key(shift_cmd, Key::S);
    let save = !save_as && i.consume_key(Modifiers::COMMAND, Key::S);
    let open = i.consume_key(Modifiers::COMMAND, Key::O);
    let new = i.consume_key(Modifiers::COMMAND, Key::N);
    let palette = i.consume_key(Modifiers::COMMAND, Key::K);
    let close_outputs = i.consume_key(shift_cmd, Key::D);
    let workspace_cmd = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
        .into_iter()
        .zip(panels::shell::Workspace::ALL)
        .find(|(k, _)| i.consume_key(Modifiers::COMMAND, *k))
        .map(|(_, ws)| ws);
    if typing {
        return Shortcuts {
            save,
            save_as,
            open,
            new,
            palette,
            close_outputs,
            workspace: workspace_cmd,
            ..Shortcuts::default()
        };
    }
    let show = i.consume_key(Modifiers::NONE, Key::F10);
    if game_active {
        return Shortcuts {
            save,
            save_as,
            open,
            new,
            show,
            close_outputs,
            workspace: workspace_cmd,
            escape: i.consume_key(Modifiers::NONE, Key::Escape),
            blackout: i.consume_key(Modifiers::NONE, Key::B),
            help: i.consume_key(Modifiers::NONE, Key::Questionmark)
                || i.consume_key(Modifiers::SHIFT, Key::Slash)
                || i.consume_key(Modifiers::NONE, Key::F1),
            ..Shortcuts::default()
        };
    }
    let redo = i.consume_key(shift_cmd, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
    let undo = !redo && i.consume_key(Modifiers::COMMAND, Key::Z);
    Shortcuts {
        undo,
        redo,
        save,
        save_as,
        open,
        new,
        palette,
        show,
        close_outputs,
        duplicate: i.consume_key(Modifiers::COMMAND, Key::D),
        escape: i.consume_key(Modifiers::NONE, Key::Escape),
        go: i.consume_key(Modifiers::NONE, Key::Space),
        delete: i.consume_key(Modifiers::NONE, Key::Delete)
            || i.consume_key(Modifiers::NONE, Key::Backspace),
        blackout: i.consume_key(Modifiers::NONE, Key::B),
        ambient: i.consume_key(Modifiers::NONE, Key::A),
        mute: i.consume_key(Modifiers::NONE, Key::M),
        record: i.consume_key(Modifiers::NONE, Key::R),
        identify: i.consume_key(Modifiers::NONE, Key::I),
        grid: i.consume_key(Modifiers::NONE, Key::G),
        snap: i.consume_key(Modifiers::NONE, Key::S),
        lock: i.consume_key(Modifiers::NONE, Key::L),
        help: i.consume_key(Modifiers::NONE, Key::Questionmark)
            || i.consume_key(Modifiers::SHIFT, Key::Slash)
            || i.consume_key(Modifiers::NONE, Key::F1),
        reset_view: i.consume_key(Modifiers::NONE, Key::Num0),
        workspace: workspace_cmd.or_else(|| {
            [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
                .into_iter()
                .zip(panels::shell::Workspace::ALL)
                .find(|(k, _)| i.consume_key(Modifiers::NONE, *k))
                .map(|(_, ws)| ws)
        }),
        stage: i.consume_key(Modifiers::NONE, Key::T),
        gamma_down: i.consume_key(Modifiers::NONE, Key::OpenBracket),
        gamma_up: i.consume_key(Modifiers::NONE, Key::CloseBracket),
    }
}
