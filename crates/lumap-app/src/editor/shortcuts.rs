//! Keyboard shortcuts: one place that reads the keys of a frame and acts on them.

use super::{panels, LumapApp, Pending, Selection};
use eframe::egui;
use std::time::{Duration, Instant};

#[path = "live_keys.rs"]
pub(super) mod live_keys;
#[path = "modal_escape.rs"]
mod modal_escape;
use modal_escape::is_confirmation_sheet;
pub(crate) use modal_escape::ActiveModal;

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
    hands: bool,
    ambient: bool,
    mute: bool,
    record: bool,
    mark_lyric: bool,
    store_cue: bool,
    moment: bool,
    identify: bool,
    grid: bool,
    snap: bool,
    lock: bool,
    help: bool,
    reset_view: bool,
    stage: bool,
    gamma_down: bool,
    gamma_up: bool,
    order_front: bool,
    order_back: bool,
    order_up: bool,
    order_down: bool,
    close_outputs: bool,
    toggle_wall_sim: bool,
    select_all: bool,
    zoom_selection: bool,
    workspace: Option<panels::shell::Workspace>,
}

impl LumapApp {
    #[allow(clippy::too_many_lines)]
    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        // The game was started, restarted or resumed: whatever had the keyboard lets go, so
        // Space and the arrows reach the game, whichever button or menu started it.
        if self.editor.take_focus_release() {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        let typing = ctx.egui_wants_keyboard_input();
        let pad = self.sync_gamepad();
        let game_active = self.editor.builtin_game_active();
        let game_show_ask_open = panels::golive::game_show_ask(ctx).is_some();
        let end_night_ask_open = panels::steps::arcade_banner::end_night_ask(ctx).is_some();
        if game_active {
            let up_launches = self
                .editor
                .builtin_game_kind()
                .is_some_and(lumap_core::arcade::GameKind::up_launches);
            let input = if typing || game_show_ask_open || end_night_ask_open {
                lumap_core::arcade::ArcadeInput::default()
            } else {
                ctx.input_mut(|i| {
                    let launch = i.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                        || (up_launches
                            && (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                                || i.consume_key(egui::Modifiers::NONE, egui::Key::W)));
                    // Game restart is a hold on the game's own button, never R.
                    let restart = false;
                    lumap_core::arcade::ArcadeInput {
                        left: i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::A),
                        right: i.key_down(egui::Key::ArrowRight) || i.key_down(egui::Key::D),
                        up: i.key_down(egui::Key::ArrowUp) || i.key_down(egui::Key::W),
                        down: i.key_down(egui::Key::ArrowDown) || i.key_down(egui::Key::S),
                        launch,
                        restart,
                        ..Default::default()
                    }
                })
            };
            let mut controller = lumap_core::arcade::ArcadeInput::default();
            self.editor.apply_gamepad(pad, &mut controller);
            self.editor.apply_tilt(&pad, &mut controller);
            let input = self.editor.local_game_input(now, input, controller);
            self.editor.tick_builtin_game(now, input);
            self.live.game_sfx.set_route(self.editor.game.sfx_route);
            self.flush_gamepad_rumble();
            let sfx = self.editor.take_game_sfx();
            self.live
                .game_sfx
                .set_volume(f64::from(self.editor.game.sfx_volume));
            self.live.game_sfx.set_muted(self.editor.game.sfx_muted);
            self.live
                .game_sfx
                .play_all(&sfx, self.editor.project.blackout, now);
        } else {
            self.live.game_sfx.set_route(self.editor.game.sfx_route);
            self.live.game_sfx.poll_outputs();
            self.live.game_sfx.reap();
        }
        self.editor.game.sfx_route_note = self.live.game_sfx.route_note();
        let live = self.editor.show_mode;
        let non_live_pressed = if live && !typing {
            ctx.input(first_non_live_key)
        } else {
            None
        };
        let mut k = ctx.input_mut(|i| read_keys(i, typing, game_active));
        let paste = ctx.input(|i| self.files.paste_keys.heard(i, now));
        let modal_focus_key = egui::Id::unique("lumap-modal-restore-focus");
        let prev_modal_key = egui::Id::unique("lumap-was-modal-open");
        let active_modal = self.active_modal_in(ctx);
        let was_modal = ctx.data(|d| d.get_temp::<bool>(prev_modal_key).unwrap_or(false));
        if active_modal.is_none() {
            if was_modal {
                ctx.data_mut(|d| d.insert_temp(prev_modal_key, false));
                if let Some(restore_id) = ctx.data_mut(|d| {
                    let v = d.get_temp::<Option<egui::Id>>(modal_focus_key).flatten();
                    d.insert_temp(modal_focus_key, Option::<egui::Id>::None);
                    v
                }) {
                    ctx.memory_mut(|m| m.request_focus(restore_id));
                }
            } else if let Some(focused) = ctx.memory(egui::Memory::focused) {
                ctx.data_mut(|d| d.insert_temp(modal_focus_key, Some(focused)));
            }
        } else if !was_modal {
            ctx.data_mut(|d| d.insert_temp(prev_modal_key, true));
        }
        // An open menu or list is on top of everything else. `read_keys` took the key, so egui
        // never sees it and would leave the menu open. Only the Escape is used up: every other
        // key of the same frame, Blackout's first of all, still acts below.
        if k.escape && egui::Popup::is_any_open(ctx) {
            egui::Popup::close_all(ctx);
            k.escape = false;
        }
        // Focused safe buttons ("Keep it" / "Close") make egui report `typing = true`; still let
        // Escape close the confirmation sheet before an embedded viewport sees it.
        if !k.escape
            && typing
            && active_modal.is_some_and(is_confirmation_sheet)
            && ctx.input_mut(|i| consume_key_no_repeat(i, egui::Modifiers::NONE, egui::Key::Escape))
        {
            k.escape = true;
        }
        if k.escape && self.handle_modal_escape(ctx, active_modal, prev_modal_key) {
            return;
        }
        if self.panels.first_light.is_some() && !live {
            // A page's button has the keyboard, which is not typing.
            let help = k.help || ctx.input_mut(read_help_key);
            let free = active_modal.is_none();
            self.first_light_keys(k.escape && free, help && free);
            return;
        }
        if k.palette && !live && matches!(active_modal, None | Some(ActiveModal::Palette)) {
            self.panels.palette.toggle();
            return;
        }
        if k.toggle_wall_sim && !self.panels.home && active_modal.is_none() {
            self.wall_sim.open = !self.wall_sim.open;
            self.panels.wall_sim_open = self.wall_sim.open;
            return;
        }
        let modal_open = active_modal.is_some();
        if self.panels.home {
            if k.escape && !modal_open {
                self.editor.exit_tool_stage();
            }
            if !live && !modal_open {
                if k.open {
                    self.open_dialog();
                }
                if k.new {
                    self.request(Pending::New);
                }
            }
            if k.help && !typing && (!modal_open || active_modal == Some(ActiveModal::Help)) {
                self.panels.help = !self.panels.help;
            }
            return;
        }
        // In a live show, Blackout (B) always works even over any open dialog or confirmation
        // sheet (including when a focused safe button makes egui report `typing = true`).
        // The game/show confirmation sheet also lets Blackout bypass when leaving a game for a
        // show. Hold Space over confirmation sheets so it neither clicks the safe button nor leaks
        // GO or a game launch into an embedded projector viewport.
        let confirm_sheet = active_modal.is_some_and(is_confirmation_sheet);
        let game_show_ask = active_modal == Some(ActiveModal::GameShowAsk);
        if end_night_ask_open {
            if !k.blackout
                && ctx.input_mut(|i| consume_key_no_repeat(i, egui::Modifiers::NONE, egui::Key::B))
            {
                k.blackout = true;
            }
            ctx.input_mut(|i| {
                i.events.retain(|ev| {
                    !matches!(
                        ev,
                        egui::Event::Key {
                            key: egui::Key::Space,
                            ..
                        }
                    )
                });
            });
            k.go = false;
            if k.blackout {
                let clock = self.editor.sources.time();
                self.editor.toggle_blackout(clock);
            }
            if k.escape
                || (typing
                    && ctx.input_mut(|i| {
                        consume_key_no_repeat(i, egui::Modifiers::NONE, egui::Key::Escape)
                    }))
            {
                panels::steps::arcade_banner::cancel_end_night_ask(ctx);
            }
            return;
        }
        if (live && confirm_sheet) || game_show_ask {
            if !k.blackout
                && ctx.input_mut(|i| consume_key_no_repeat(i, egui::Modifiers::NONE, egui::Key::B))
            {
                k.blackout = true;
            }
            ctx.input_mut(|i| {
                i.events.retain(|ev| {
                    !matches!(
                        ev,
                        egui::Event::Key {
                            key: egui::Key::Space,
                            ..
                        }
                    )
                });
            });
            k.go = false;
        }
        if (live || game_show_ask) && k.blackout && (!typing || confirm_sheet) {
            let clock = self.editor.sources.time();
            self.editor.toggle_blackout(clock);
            if live {
                live_keys::clear_non_live_key_notice(ctx);
            }
        }
        if live && !typing {
            let over_confirm = active_modal.is_some_and(is_confirmation_sheet);
            if !over_confirm {
                if k.go {
                    let clock = self.editor.sources.time();
                    self.editor.cue_go_with_countdown(None, clock);
                    live_keys::clear_non_live_key_notice(ctx);
                }
                if k.hands && !game_active {
                    let clock = self.editor.sources.time();
                    self.editor.toggle_hands(clock);
                    live_keys::clear_non_live_key_notice(ctx);
                }
            }
        }
        if modal_open {
            if k.help && !typing && active_modal == Some(ActiveModal::Help) {
                self.panels.help = false;
            }
            // With the check before going live open, F10 again is its Go live button.
            if k.show && !live && active_modal == Some(ActiveModal::GoLive) {
                self.panels.golive = false;
                if self.editor.builtin_game_active() {
                    panels::golive::ask_end_game_start_show(ctx);
                } else {
                    self.editor.enter_show_mode();
                }
            }
            return;
        }
        if !typing && k.undo {
            let clock = self.editor.sources.time();
            if self.editor.can_take_stop_back(clock) {
                // Ctrl+Z triggers *Take it back* within the 10 s window after *Stop all*.
                self.editor.take_stop_back(clock);
            } else {
                // In a live show this brings wiped paint back, and undoes nothing else.
                self.editor.undo();
            }
        }
        let recovery_enter = !typing
            && (self.editor.pending_crash_recovery().is_some()
                || self.editor.stale_blackout_prompt_open())
            && ctx.input_mut(|i| consume_key_no_repeat(i, egui::Modifiers::NONE, egui::Key::Enter));
        if recovery_enter {
            if self.editor.pending_crash_recovery().is_some() {
                let clock = self.editor.sources.time();
                self.editor.accept_crash_recovery(clock);
            } else {
                self.editor
                    .answer_stale_blackout(true, crate::recover::now_unix_secs());
            }
            if live {
                live_keys::clear_non_live_key_notice(ctx);
            }
        }
        if !typing && !live && k.redo {
            self.editor.redo();
        }
        if paste && !typing {
            self.paste();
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
        // F10 opens the same check as the Go live button (and, pressed again, goes live); it
        // never leaves show mode: that always takes Escape twice.
        if k.show && !live && !typing {
            self.panels.golive = true;
        }
        if k.escape {
            if self.editor.pending_crash_recovery().is_some() {
                self.editor.decline_crash_recovery();
                return;
            }
            if std::mem::take(&mut self.panels.try_hand.open) {
                return;
            }
            if self.editor.sightings.is_aiming() {
                self.editor.stop_wall_aim();
                return;
            }
            // Placing a lamp by hand is given up before a tool is put down or a game ended.
            if self.editor.stop_placing() {
                return;
            }
            if self.canvas.tool != super::canvas::Tool::Edit {
                self.canvas.tool = super::canvas::Tool::Edit;
                self.canvas.picked = None;
                return;
            }
            // A Set up tool covers the game and the show: it goes before them.
            if !live && game_active && !self.editor.tool_stage_active() {
                panels::steps::arcade_banner::request_escape_game(ctx, &mut self.editor);
            } else {
                let had_tool = !live && self.editor.tool_stage_active();
                if !live && !had_tool {
                    let targets = self.editor.selected_surfaces();
                    if panels::steps::content::wall_apps_ui::stop_active_wall_app(
                        &mut self.editor,
                        &targets,
                        &mut self.panels.library,
                    ) {
                        return;
                    }
                }
                self.editor.press_escape(now, Duration::from_secs(2));
                if !live && !had_tool {
                    self.editor.extra_selected.clear();
                }
            }
        }
        if typing {
            return;
        }
        // Show mode answers only GO, blackout, hands, record, the big moment, help and Escape Escape (and
        // the ambient scene's keys): everything else could change, close or label what the
        // audience is looking at. In Design, Space is reserved for Space+drag canvas panning.
        // Live Blackout and GO already ran above before the modal check.
        if k.go && !live && self.panels.workspace == panels::shell::Workspace::Perform {
            let clock = self.editor.sources.time();
            self.editor.cue_go_with_countdown(None, clock);
        }
        if k.blackout && !live {
            let clock = self.editor.sources.time();
            self.editor.toggle_blackout(clock);
        }
        if game_active {
            if k.record
                && lumap_core::game_restart_hold::route_game_key(
                    "R",
                    self.editor.builtin_game_hud().is_some_and(|h| h.game_over),
                    false,
                ) == lumap_core::game_restart_hold::GameKeyRoute::Record
            {
                let was_active = self.record.active();
                self.record_key(now);
                live_keys::apply_record_notice(self, was_active);
                if live {
                    live_keys::clear_non_live_key_notice(ctx);
                }
            }
            if k.help {
                self.panels.help = !self.panels.help;
            }
            return;
        }
        // A dark scene still has the wall: the key sends it away too.
        if k.ambient && (self.editor.current_ambient_drawable() || self.editor.ambient.showing()) {
            self.editor.ambient_toggle();
            if live {
                live_keys::clear_non_live_key_notice(ctx);
            }
        }
        if k.mute {
            if live {
                live_keys::toggle_live_sound_mute(ctx, self);
                live_keys::clear_non_live_key_notice(ctx);
            } else {
                let on = !self.editor.project.ambient.sound;
                self.editor.ambient_settings(|a| a.sound = on);
                self.editor.status = format!("ambient sound {}", if on { "on" } else { "muted" });
            }
        }
        if k.record {
            let was_active = self.record.active();
            self.record_key(now);
            live_keys::apply_record_notice(self, was_active);
            if live {
                live_keys::clear_non_live_key_notice(ctx);
            }
        }
        if k.mark_lyric {
            let clock = self.editor.sources.time();
            live_keys::mark_lyric(ctx, self, clock);
            if live {
                live_keys::clear_non_live_key_notice(ctx);
            }
        }
        if k.moment {
            self.editor.press_moment(None, now);
            if live {
                live_keys::clear_non_live_key_notice(ctx);
            }
        }
        if k.help {
            self.panels.help = !self.panels.help;
            if live {
                live_keys::clear_non_live_key_notice(ctx);
            }
        }
        if live {
            let live_acted = k.go
                || k.blackout
                || k.hands
                || k.ambient
                || k.mute
                || k.record
                || k.mark_lyric
                || k.moment
                || k.save
                || k.undo
                || recovery_enter
                || k.help
                || k.toggle_wall_sim
                || k.escape;
            if !live_acted {
                if let Some(key) = non_live_pressed {
                    live_keys::notice_non_live_key(ctx, key, now);
                }
            }
            return;
        }
        self.handle_design_shortcuts(ctx, k, now);
    }

    fn handle_delete_shortcut(&mut self, ctx: &egui::Context) {
        let handled_vertex = if let (
            Some(super::handles::Handle::Mask(v)),
            Selection::Surface { id, mask: Some(mi) },
        ) = (self.canvas.handles.active, self.editor.selection.clone())
        {
            if self.editor.selected_surfaces().len() <= 1 {
                if self.editor.delete_mask_vertex(&id, mi, v) {
                    self.canvas.handles.active = None;
                }
                // Never fall through and delete the entire cut-out on a 3-point refusal.
                true
            } else {
                false
            }
        } else {
            false
        };
        if !handled_vertex {
            if let Selection::Output(id) = self.editor.selection.clone() {
                if self.editor.show_mode {
                    self.editor.status = "Not during a show. Leave show mode first.".into();
                } else {
                    panels::confirm_delete::ask_delete_projector(ctx, &self.editor, &id);
                }
            } else {
                self.editor.delete_selection();
            }
        }
    }

    fn handle_design_shortcuts(&mut self, ctx: &egui::Context, k: Shortcuts, now: Instant) {
        if k.delete {
            self.handle_delete_shortcut(ctx);
        }
        if k.store_cue {
            let name = self.panels.cue_name.clone();
            self.editor.store_cue(&name, self.panels.cue_fade);
            self.panels.cue_name.clear();
        }
        if k.duplicate {
            if self.editor.selected_surfaces().len() > 1 {
                self.editor.duplicate_selected_surfaces();
            } else if let Selection::Surface { id, .. } = self.editor.selection.clone() {
                self.editor.duplicate_surface(&id);
            }
        }
        if k.select_all {
            let out = self
                .canvas
                .output
                .clone()
                .or_else(|| self.editor.project.outputs.first().map(|o| o.id.clone()));
            if let Some(out) = out {
                self.editor.select_all_on_output(&out);
            }
        }
        if k.zoom_selection {
            self.canvas.zoom_to_selection(&self.editor);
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
        if k.close_outputs {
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
        if k.order_front || k.order_back || k.order_up || k.order_down {
            if let Selection::Surface { id, .. } = self.editor.selection.clone() {
                if k.order_front {
                    self.editor.send_surface(&id, true);
                } else if k.order_back {
                    self.editor.send_surface(&id, false);
                } else if k.order_up {
                    self.editor.move_surface(&id, 1);
                } else if k.order_down {
                    self.editor.move_surface(&id, -1);
                }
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
/// do not edit text are taken (`panels::KEYS_WHILE_TYPING`); every other key, F10, Backspace,
/// Delete, Ctrl+Z and the arrows included, is left for the field. The Shift variants are matched
/// before the plain ones, because egui's matching ignores an extra Shift: otherwise
/// Ctrl+Shift+Z would undo and Ctrl+Shift+S would save.
/// Consumes a non-repeating key press (`repeat: false`), ignoring OS auto-repeat events so a
/// held `B`, `Space`, or `Escape` never strobes the wall, skips cues, or leaves show mode.
pub(super) fn consume_key_no_repeat(
    i: &mut egui::InputState,
    modifiers: egui::Modifiers,
    key: egui::Key,
) -> bool {
    let mut hit = false;
    i.events.retain(|ev| {
        if let egui::Event::Key {
            key: ev_key,
            pressed: true,
            modifiers: ev_mod,
            repeat,
            ..
        } = ev
        {
            if *ev_key == key && ev_mod.matches_exact(modifiers) {
                if !*repeat && !hit {
                    hit = true;
                }
                return false;
            }
        }
        true
    });
    hit
}

fn read_keys(i: &mut egui::InputState, typing: bool, game_active: bool) -> Shortcuts {
    use egui::{Key, Modifiers};
    let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
    let save_as = i.consume_key(shift_cmd, Key::S);
    let save = !save_as && i.consume_key(Modifiers::COMMAND, Key::S);
    let open = i.consume_key(Modifiers::COMMAND, Key::O);
    let new = i.consume_key(Modifiers::COMMAND, Key::N);
    let palette = i.consume_key(Modifiers::COMMAND, Key::K);
    let close_outputs = i.consume_key(shift_cmd, Key::D);
    let toggle_wall_sim = i.consume_key(shift_cmd, Key::M);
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
            toggle_wall_sim,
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
            toggle_wall_sim,
            workspace: workspace_cmd,
            escape: consume_key_no_repeat(i, Modifiers::NONE, Key::Escape),
            blackout: consume_key_no_repeat(i, Modifiers::NONE, Key::B),
            record: consume_key_no_repeat(i, Modifiers::NONE, Key::R),
            help: read_help_key(i),
            ..Shortcuts::default()
        };
    }
    let redo = i.consume_key(shift_cmd, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
    let undo = !redo && i.consume_key(Modifiers::COMMAND, Key::Z);
    let order_front = i.consume_key(shift_cmd, Key::CloseBracket);
    let order_back = i.consume_key(shift_cmd, Key::OpenBracket);
    let order_up = !order_front && i.consume_key(Modifiers::COMMAND, Key::CloseBracket);
    let order_down = !order_back && i.consume_key(Modifiers::COMMAND, Key::OpenBracket);
    let select_all = i.consume_key(Modifiers::COMMAND, Key::A);
    let zoom_selection = i.consume_key(Modifiers::SHIFT, Key::Num2);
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
        toggle_wall_sim,
        duplicate: i.consume_key(Modifiers::COMMAND, Key::D),
        escape: consume_key_no_repeat(i, Modifiers::NONE, Key::Escape),
        go: consume_key_no_repeat(i, Modifiers::NONE, Key::Space),
        delete: i.consume_key(Modifiers::NONE, Key::Delete)
            || i.consume_key(Modifiers::NONE, Key::Backspace),
        blackout: consume_key_no_repeat(i, Modifiers::NONE, Key::B),
        hands: consume_key_no_repeat(i, Modifiers::NONE, Key::H),
        ambient: i.consume_key(Modifiers::NONE, Key::A),
        mute: i.consume_key(Modifiers::NONE, Key::M),
        record: i.consume_key(Modifiers::NONE, Key::R),
        mark_lyric: i.consume_key(Modifiers::NONE, Key::K),
        store_cue: i.consume_key(Modifiers::NONE, Key::C),
        moment: i.consume_key(Modifiers::NONE, Key::E),
        identify: i.consume_key(Modifiers::NONE, Key::I),
        grid: i.consume_key(Modifiers::NONE, Key::G),
        snap: i.consume_key(Modifiers::NONE, Key::S),
        lock: i.consume_key(Modifiers::NONE, Key::L),
        help: read_help_key(i),
        reset_view: i.consume_key(Modifiers::NONE, Key::Num0),
        workspace: workspace_cmd.or_else(|| {
            [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
                .into_iter()
                .zip(panels::shell::Workspace::ALL)
                .find(|(k, _)| i.consume_key(Modifiers::NONE, *k))
                .map(|(_, ws)| ws)
        }),
        stage: i.consume_key(Modifiers::NONE, Key::T),
        gamma_down: i.consume_key(Modifiers::ALT, Key::OpenBracket),
        gamma_up: i.consume_key(Modifiers::ALT, Key::CloseBracket),
        order_front,
        order_back,
        order_up,
        order_down,
        select_all,
        zoom_selection,
    }
}

fn read_help_key(i: &mut egui::InputState) -> bool {
    i.consume_key(egui::Modifiers::NONE, egui::Key::Questionmark)
        || i.consume_key(egui::Modifiers::SHIFT, egui::Key::Questionmark)
        || i.consume_key(egui::Modifiers::SHIFT, egui::Key::Slash)
        || i.consume_key(egui::Modifiers::NONE, egui::Key::F1)
}

fn first_non_live_key(i: &egui::InputState) -> Option<egui::Key> {
    i.events.iter().find_map(|ev| match ev {
        egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } if live_keys::matches_live_key(*modifiers, *key).is_none() => Some(*key),
        _ => None,
    })
}

#[cfg(test)]
#[path = "shortcuts_tests.rs"]
mod extra_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Key, Modifiers};

    /// What `read_keys` takes from one key press.
    fn pressed(key: Key, modifiers: Modifiers, typing: bool) -> String {
        let ctx = egui::Context::default();
        let mut took = String::new();
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let keys = ui.ctx().input_mut(|i| read_keys(i, typing, false));
            if took.is_empty() {
                took = format!("{keys:?}");
            }
        });
        // Nothing is drawn here, and egui insists that its textures are not forgotten.
        output.textures_delta.clear();
        took
    }

    /// `Ctrl+Shift+S` as egui has it.
    fn chord(text: &str) -> (Key, Modifiers) {
        let mut modifiers = Modifiers::NONE;
        let mut key = Key::Space;
        for part in text.split('+') {
            match part {
                "Ctrl" => modifiers = modifiers | Modifiers::CTRL | Modifiers::COMMAND,
                "Shift" => modifiers |= Modifiers::SHIFT,
                // A range is tried at its first key.
                name => {
                    let first = name.split('\u{2013}').next().unwrap_or(name);
                    key = Key::from_name(first).unwrap_or(Key::F35);
                }
            }
        }
        (key, modifiers)
    }

    #[test]
    fn only_the_listed_keys_act_while_a_field_has_the_keyboard() {
        let nothing = format!("{:?}", Shortcuts::default());
        for listed in panels::KEYS_WHILE_TYPING {
            let (key, modifiers) = chord(listed);
            assert_ne!(pressed(key, modifiers, true), nothing, "{listed}");
        }
        for field in ["F10", "Space", "B", "Delete", "Ctrl+Z", "Ctrl+A", "Ctrl+D"] {
            let (key, modifiers) = chord(field);
            assert_eq!(pressed(key, modifiers, true), nothing, "{field}");
            assert_ne!(pressed(key, modifiers, false), nothing, "{field}");
        }
    }

    #[test]
    fn f1_and_question_mark_consistently_trigger_help_when_not_typing() {
        let nothing = format!("{:?}", Shortcuts::default());
        for (key, modifiers) in [
            (Key::F1, Modifiers::NONE),
            (Key::Questionmark, Modifiers::NONE),
            (Key::Questionmark, Modifiers::SHIFT),
            (Key::Slash, Modifiers::SHIFT),
        ] {
            let out = pressed(key, modifiers, false);
            assert!(out.contains("help: true"), "{key:?} + {modifiers:?}: {out}");
            assert_eq!(pressed(key, modifiers, true), nothing);
        }
    }

    #[test]
    fn ctrl_z_triggers_take_it_back_within_10s_after_stop_all() {
        let mut p = lumap_core::project::demo_project();
        p.cues = vec![lumap_core::cues::Cue {
            id: "c1".into(),
            name: "Intro".into(),
            fade_seconds: 0.0,
            follow_seconds: Some(120.0),
            wait_for_go: false,
            role: None,
            values: std::collections::BTreeMap::default(),
        }];
        let mut app = crate::editor::ui_tests::app(crate::editor::Editor::new(p, None));
        app.panels.home = false;
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
        h.state_mut().editor.enter_show_mode();
        let now = h.state().editor.sources.time();
        assert!(h.state_mut().editor.cue_go(0, now));
        h.state_mut().editor.cue_stop();
        assert!(h.state().editor.can_take_stop_back(now));
        h.run_steps(1);

        // Ctrl+Z within 10 s takes back *Stop all* instead of running editor undo.
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(2);
        assert!(h.state().editor.cues.current.is_some());
        assert!(!h.state().editor.can_take_stop_back(now));
    }

    #[test]
    fn enter_carries_on_and_escape_stays_here_on_crash_recovery() {
        let mut p = lumap_core::project::demo_project();
        p.cues = vec![
            lumap_core::cues::Cue {
                id: "c1".into(),
                name: "Intro".into(),
                fade_seconds: 0.0,
                follow_seconds: Some(60.0),
                wait_for_go: false,
                role: None,
                values: std::collections::BTreeMap::default(),
            },
            lumap_core::cues::Cue {
                id: "c2".into(),
                name: "Middle".into(),
                fade_seconds: 0.0,
                follow_seconds: Some(60.0),
                wait_for_go: false,
                role: None,
                values: std::collections::BTreeMap::default(),
            },
        ];
        let mut app = crate::editor::ui_tests::app(crate::editor::Editor::new(p.clone(), None));
        app.panels.home = false;
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
        h.state_mut().editor.enter_show_mode();
        h.state_mut()
            .editor
            .offer_crash_recovery(Some("c2".into()), Some(102.0), false, Some(0.8));
        h.run_steps(1);
        assert!(h.state().editor.project.blackout);
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert!(!h.state().editor.project.blackout);
        assert_eq!(h.state().editor.cues.current, Some(1));
        assert_eq!(h.state().editor.status, "Carrying on from 1:42.");

        // Escape declines: stays dark and does not leave show mode.
        let mut app2 = crate::editor::ui_tests::app(crate::editor::Editor::new(p, None));
        app2.panels.home = false;
        let mut h2 = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app2);
        h2.state_mut().editor.enter_show_mode();
        h2.state_mut()
            .editor
            .offer_crash_recovery(Some("c1".into()), Some(15.0), false, None);
        h2.run_steps(1);
        h2.key_press(Key::Escape);
        h2.run_steps(2);
        assert!(h2.state().editor.show_mode);
        assert!(h2.state().editor.project.blackout);
        assert!(h2.state().editor.pending_crash_recovery().is_none());
    }
}
