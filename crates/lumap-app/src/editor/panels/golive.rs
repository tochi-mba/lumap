//! The check before going live: one line per thing a show needs, each ticked or offering the
//! one click that puts it right, and Go live (or Go live anyway) at the bottom.

use super::super::state::{Check, Fix, PlacedReport};
use super::super::{Editor, MonitorInfo};
use super::shell::Workspace;
use super::{Actions, DesignTab, PanelState};
use eframe::egui::{self, RichText, Sense, Stroke};

/// The sheet, while `state.golive` is set.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_lines)]
pub fn sheet(
    ctx: &egui::Context,
    editor: &mut Editor,
    state: &mut PanelState,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    drift: Option<&[super::super::scan::DriftReport]>,
    placed: &[PlacedReport],
    placed_checking: bool,
    scan_again: &[String],
    pace: &crate::editor::pace::Pace,
    hub: &lumap_sources::camera_hub::CameraHub,
    cpu: Option<&str>,
    actions: &mut Actions,
) {
    if !state.golive {
        return;
    }
    let mut checks = editor.preflight_beside(monitors, editor_monitor, state.ffmpeg_ok);
    checks.extend(editor.preflight_camera(drift));
    checks.extend(editor.preflight_placed(placed, placed_checking));
    offer_scan_after_put_back(&mut checks, scan_again, drift, placed);
    checks.extend(editor.preflight_wall());
    checks.extend(editor.preflight_here());
    checks.extend(Editor::preflight_recording(&state.record));
    // A controller the show counts on is looked for while the check is open.
    if editor.midi.is_some() || !editor.project.midi.mappings.is_empty() {
        state.poll_midi_ports(std::time::Instant::now());
    }
    checks.extend(editor.preflight_live(state.known_midi_ports(), |device| hub.status_for(device)));
    let screen_statuses: Vec<lumap_session::state::live_checks::ScreenLiveStatus> = editor
        .project
        .surfaces
        .iter()
        .filter_map(|sf| {
            let src = editor.project.source(&sf.source)?;
            match &src.kind {
                lumap_core::project::SourceKind::Screen(sc) => {
                    Some(lumap_session::state::live_checks::ScreenLiveStatus {
                        source_id: src.id.clone(),
                        name: sc.called.clone(),
                        surface: sf.id.clone(),
                        covered: editor.cover_screens.is_covered(&src.id),
                    })
                }
                _ => None,
            }
        })
        .collect();
    let screen_checks = editor.preflight_screens(&screen_statuses);
    let mut cover_screen_id: Option<String> = None;
    let busy_fps = pace
        .costs()
        .filter(|c| {
            c.fps > 0.0
                && c.fps < crate::editor::pace::BUSY_FPS
                && c.working_ms() >= 1000.0 / crate::editor::pace::BUSY_FPS
        })
        .map(|c| c.fps);
    let busy_check = if pace.is_busy() || busy_fps.is_some() {
        let fps = busy_fps.unwrap_or_else(|| pace.fps()).max(0.0);
        let heavy = editor.sources.heaviest_sources(3);
        let heavy_suffix = if heavy.is_empty() {
            String::new()
        } else {
            let list: Vec<String> = heavy
                .into_iter()
                .map(|(id, ms)| format!("{id} {ms:.1} ms"))
                .collect();
            format!(" - heaviest: {}", list.join(", "))
        };
        Some(Check {
            ok: false,
            text: format!(
                "The computer is busy (running at {fps:.0} fps{heavy_suffix} - close heavy apps before going live)"
            ),
            fix: None,
        })
    } else {
        None
    };
    checks.extend(cpu_check(cpu));
    let camera_off = state.camera_busy;
    let mut turn_camera_on = false;
    // Keep remediation first without changing the order inside either group.
    // Append the dynamic busy-fps check after sorting so transient dips never jump buttons.
    checks.sort_by_key(|check| check.ok);
    if let Some(check) = busy_check {
        checks.push(check);
    }
    let ready =
        !camera_off && checks.iter().all(|c| c.ok) && screen_checks.iter().all(|sc| sc.check.ok);
    let mut fix = None;
    let mut go = false;
    let mut close = false;
    let show_mode = editor.show_mode;
    let outputs_open = !editor.open_outputs.is_empty();
    let modal = egui::Modal::new(egui::Id::unique("lumap-golive"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            let vp = ctx.content_rect();
            let modal_w = (vp.width() - 48.0).clamp(320.0, 500.0);
            ui.set_width(modal_w);
            ui.heading(if ready {
                "Ready to go live"
            } else {
                "Before you go live"
            });
            let total_checks = checks.len() + screen_checks.len() + usize::from(camera_off);
            let ok_count = checks.iter().filter(|c| c.ok).count()
                + screen_checks.iter().filter(|sc| sc.check.ok).count();
            readiness_track(ui, ok_count, total_checks);
            ui.label(
                RichText::new(format!(
                    "{ok_count} of {total_checks} checks ready · Going live locks editing and opens every projector. F10 again goes live; press Escape twice to leave it."
                ))
                .weak()
                .small(),
            );
            ui.add_space(10.0);
            let text_w = (modal_w - 170.0).max(120.0);
            let draw_checks = |ui: &mut egui::Ui| {
                // Mark, sentence (wrapping in its own column), fix: the button never covers the text.
                egui::Grid::new("lumap-golive-checks")
                    .num_columns(3)
                    .spacing(egui::vec2(8.0, 8.0))
                    .show(ui, |ui| {
                        if camera_off {
                            mark(ui, false);
                            let line_h = ui.text_style_height(&egui::TextStyle::Body);
                            ui.allocate_ui(egui::vec2(text_w, line_h), |ui| {
                                ui.set_width(text_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            lumap_core::camera_off_restart::GO_LIVE_OFF_NOTE,
                                        )
                                        .color(crate::theme::TEXT),
                                    )
                                    .wrap(),
                                );
                            });
                            if ui.small_button(super::camera_pill::TURN_ON).clicked() {
                                turn_camera_on = true;
                            }
                            ui.end_row();
                        }
                        for check in &checks {
                            mark(ui, check.ok);
                            // As tall as one line from the start, so it lines up with its mark.
                            let line_h = ui.text_style_height(&egui::TextStyle::Body);
                            ui.allocate_ui(egui::vec2(text_w, line_h), |ui| {
                                ui.set_width(text_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&check.text).color(crate::theme::TEXT),
                                    )
                                    .wrap(),
                                );
                            });
                            match check.fix {
                                Some(f) => {
                                    ui.horizontal(|ui| {
                                        if ui.small_button(f.label()).clicked() {
                                            fix = Some(f);
                                        }
                                        if !check.ok {
                                            let topic =
                                                super::dialogs::help_topics::go_live_topic(
                                                    &check.text,
                                                );
                                            super::dialogs::help_topics::help_link_button(
                                                ui,
                                                "?",
                                                f.label(),
                                                topic,
                                                show_mode,
                                                outputs_open,
                                            );
                                        }
                                    });
                                }
                                None => {
                                    ui.label("");
                                }
                            }
                            ui.end_row();
                        }
                        for sc in &screen_checks {
                            mark(ui, sc.check.ok);
                            let line_h = ui.text_style_height(&egui::TextStyle::Body);
                            ui.allocate_ui(egui::vec2(text_w, line_h), |ui| {
                                ui.set_width(text_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&sc.check.text).color(crate::theme::TEXT),
                                    )
                                    .wrap(),
                                );
                            });
                            if let Some(btn_label) = sc.action_label {
                                ui.horizontal(|ui| {
                                    if ui.small_button(btn_label).clicked() {
                                        cover_screen_id = Some(sc.source_id.clone());
                                    }
                                    if !sc.check.ok {
                                        let topic = super::dialogs::help_topics::go_live_topic(
                                            &sc.check.text,
                                        );
                                        let resp = super::dialogs::help_topics::help_link_button(
                                            ui,
                                            "?",
                                            btn_label,
                                            topic,
                                            show_mode,
                                            outputs_open,
                                        );
                                        resp.widget_info(move || {
                                            egui::WidgetInfo::labeled(
                                                egui::Role::Button,
                                                !show_mode,
                                                "Why? Opens: The go-live check",
                                            )
                                        });
                                    }
                                });
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
            };
            let max_scroll_h = (vp.height() - 180.0).clamp(160.0, 420.0);
            egui::ScrollArea::vertical()
                .id_salt("lumap-golive-scroll")
                .auto_shrink([false, true])
                .min_scrolled_height(max_scroll_h)
                .max_height(max_scroll_h)
                .show(ui, draw_checks);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ready {
                    go = crate::theme::primary_button(ui, "Go live now").clicked();
                } else {
                    go = ui
                        .button("Go live anyway")
                        .on_hover_text("Everything above is advice; the show runs either way")
                        .clicked();
                }
                if ui.button("Not yet").clicked() {
                    close = true;
                }
            });
        });
    if turn_camera_on {
        actions.camera_busy_toggle = true;
    }
    if let Some(sid) = cover_screen_id {
        let now_s = editor.sources.time();
        editor.cover_screens.cover_screen(&sid, now_s);
        editor.invalidate_frame_scenes();
        editor.remote_dirty = true;
    }
    if let Some(f) = fix {
        apply(f, editor, state, (monitors, editor_monitor), actions);
    }
    if go {
        state.golive = false;
        if editor.builtin_game_active() {
            ask_end_game_start_show(ctx);
        } else {
            editor.enter_show_mode();
        }
    } else if close || modal.should_close() {
        state.golive = false;
    }
}

/// A painted tick (ready) or an open ring (to do), so no glyph font is needed.
fn readiness_track(ui: &mut egui::Ui, passed: usize, total: usize) {
    let (track, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter().rect_filled(track, 2.0, crate::theme::LINE);
    if total > 0 {
        let mut bar = track;
        bar.set_width(track.width() * passed as f32 / total as f32);
        let color = if passed == total {
            crate::theme::SIGNAL
        } else {
            crate::theme::WARNING
        };
        ui.painter().rect_filled(bar, 2.0, color);
    }
}

fn mark(ui: &mut egui::Ui, ok: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
    let c = rect.center();
    if ok {
        let tick = vec![
            c + egui::vec2(-4.5, 0.0),
            c + egui::vec2(-1.5, 3.0),
            c + egui::vec2(4.5, -3.5),
        ];
        ui.painter()
            .line(tick, Stroke::new(2.0, crate::theme::SIGNAL));
    } else {
        ui.painter()
            .circle_stroke(c, 5.0, Stroke::new(1.5, crate::theme::LIVE));
    }
}

/// A *Re-align* line about a projector whose last put-back could not tell (it said to scan
/// again) offers the scan instead: two more photos would only say the same. A put-back that
/// put the picture back, or found it had not moved, answers the line itself (`put_back.rs`).
pub(crate) fn offer_scan_after_put_back(
    checks: &mut [Check],
    scan_again: &[String],
    drift: Option<&[super::super::scan::DriftReport]>,
    placed: &[PlacedReport],
) {
    let drifted = drift
        .unwrap_or_default()
        .iter()
        .filter(|d| d.mean >= 2.0)
        .map(|d| d.projector.as_str());
    let off = placed
        .iter()
        .filter(|r| r.moved == Some(true))
        .map(|r| r.projector.as_str());
    if !drifted
        .chain(off)
        .any(|p| scan_again.iter().any(|s| s == p))
    {
        return;
    }
    for check in checks.iter_mut().filter(|c| c.fix == Some(Fix::Realign)) {
        check.fix = Some(Fix::Rescan);
    }
}

/// Carries out a fix. Steps and Settings close the sheet so the work can be done there; the
/// rest happen in place and the sheet ticks the line.
fn apply(
    fix: Fix,
    editor: &mut Editor,
    state: &mut PanelState,
    (monitors, editor_monitor): (&[MonitorInfo], Option<&str>),
    actions: &mut Actions,
) {
    let go_to = |ws: Workspace, design_tab: Option<DesignTab>, state: &mut PanelState| {
        state.workspace = ws;
        if let Some(tab) = design_tab {
            state.design_tab = tab;
        }
        state.golive = false;
    };
    match fix {
        Fix::Place => {
            editor.place_on_free_displays_excluding(monitors, editor_monitor);
        }
        Fix::Setup => go_to(Workspace::Rig, None, state),
        Fix::Map => go_to(Workspace::Design, Some(DesignTab::Surfaces), state),
        Fix::Content => go_to(Workspace::Design, Some(DesignTab::Library), state),
        Fix::Music => go_to(Workspace::Perform, None, state),
        Fix::Settings => {
            state.settings_open = true;
            state.golive = false;
        }
        Fix::Save => actions.save = true,
        Fix::StoreCue => {
            editor.store_cue("", state.cue_fade);
        }
        // A bumped projector: two photos put its picture back (`put_back.rs`); when they cannot
        // tell, it says to scan again, and the line offers *Scan again* after that
        // (`offer_scan_after_put_back`).
        Fix::Realign => {
            actions.put_back = true;
        }
        Fix::CheckDrift | Fix::Rescan => {
            let kind = match fix {
                Fix::CheckDrift => super::super::scan::Kind::Drift,
                _ => super::super::scan::Kind::Full,
            };
            actions.scan = Some((kind, None));
            state.golive = false;
        }
        Fix::CutBars => {
            editor.cut_bars_again();
        }
        Fix::CheckPosition => {
            actions.check_placed = true;
        }
        Fix::BlackoutOff => {
            editor.set_param(
                "/show/blackout",
                lumap_core::params::ParamValue::Bool(false),
            );
            editor.commit();
        }
        Fix::MasterFull => {
            editor.set_param("/show/master", lumap_core::params::ParamValue::Number(1.0));
            editor.commit();
        }
        Fix::Control => {
            state.show_tab = super::steps::controllers::ShowTab::Control;
            go_to(Workspace::Perform, None, state);
        }
        Fix::Ambient => go_to(Workspace::Ambient, None, state),
        Fix::AnswerNow => {
            editor.ask_here_now();
            state.golive = false;
        }
    }
}

/// The line in the check before going live while the app draws without a graphics card: not
/// ticked, and nothing in lumap puts it right.
pub fn cpu_check(cpu: Option<&str>) -> Option<Check> {
    cpu.map(|said| Check {
        ok: false,
        text: said.to_string(),
        fix: None,
    })
}

/// Question asked when going live and starting a built-in room game would take the wall from
/// each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GameShowAsk {
    /// Going live while a built-in room game is playing.
    EndGameStartShow,
    /// Starting a built-in room game while a live show is running.
    EndShowStartGame(lumap_core::arcade::GameKind),
}

pub(crate) const END_GAME_TITLE: &str = "End the game and start the show?";
pub(crate) const END_SHOW_TITLE: &str = "End the show and start the game?";
const END_GAME_BUTTON: &str = "End game and start show";
const KEEP_PLAYING_BUTTON: &str = "Keep playing";
const END_SHOW_BUTTON: &str = "End show and start game";
const KEEP_SHOW_BUTTON: &str = "Keep show live";

fn game_show_ask_key() -> egui::Id {
    egui::Id::unique("lumap-game-show-ask")
}

fn game_show_focus_key() -> egui::Id {
    egui::Id::unique("lumap-game-show-ask-focused")
}

/// Currently open game/show handoff confirmation, if any.
pub(crate) fn game_show_ask(ctx: &egui::Context) -> Option<GameShowAsk> {
    ctx.data(|d| d.get_temp::<GameShowAsk>(game_show_ask_key()))
}

/// Opens the confirmation asking whether to end the running room game and go live.
pub(crate) fn ask_end_game_start_show(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp(game_show_ask_key(), GameShowAsk::EndGameStartShow);
        d.insert_temp(game_show_focus_key(), false);
    });
}

/// Opens the confirmation asking whether to end the live show and start `kind`.
pub(crate) fn ask_end_show_start_game(ctx: &egui::Context, kind: lumap_core::arcade::GameKind) {
    ctx.data_mut(|d| {
        d.insert_temp(game_show_ask_key(), GameShowAsk::EndShowStartGame(kind));
        d.insert_temp(game_show_focus_key(), false);
    });
}

/// Closes any open game/show handoff confirmation without changing the game or show state.
pub(crate) fn cancel_game_show_ask(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<GameShowAsk>(game_show_ask_key());
        d.remove::<bool>(game_show_focus_key());
    });
}

/// Renders the game/show handoff confirmation sheet in both live and editor frames.
pub(crate) fn show_game_show_ask(ctx: &egui::Context, editor: &mut Editor) {
    let Some(ask) = game_show_ask(ctx) else {
        return;
    };
    let (title, body, confirm_label, cancel_label) = match ask {
        GameShowAsk::EndGameStartShow => (
            END_GAME_TITLE,
            "A room game is playing on the wall. Ending it gives the wall to the live show."
                .to_string(),
            END_GAME_BUTTON,
            KEEP_PLAYING_BUTTON,
        ),
        GameShowAsk::EndShowStartGame(kind) => (
            END_SHOW_TITLE,
            format!(
                "A live show is running. Ending it unlocks the editor and starts {}.",
                kind.title()
            ),
            END_SHOW_BUTTON,
            KEEP_SHOW_BUTTON,
        ),
    };
    let focused = ctx.data(|d| d.get_temp::<bool>(game_show_focus_key()).unwrap_or(false));
    let mut confirm = false;
    let mut cancel = false;
    let modal = egui::Modal::new(game_show_ask_key())
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            let max_w = (ctx.content_rect().width() - 48.0).clamp(280.0, 440.0);
            ui.set_max_width(max_w);
            ui.heading(title);
            ui.add_space(4.0);
            ui.label(RichText::new(body).color(crate::theme::TEXT));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Blackout (B) always works while this question is open.")
                    .weak()
                    .small(),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let keep = ui.button(cancel_label);
                if !focused {
                    keep.request_focus();
                    ctx.data_mut(|d| d.insert_temp(game_show_focus_key(), true));
                }
                if keep.clicked() {
                    cancel = true;
                }
                let proceed = match ask {
                    GameShowAsk::EndGameStartShow => {
                        crate::theme::primary_button(ui, confirm_label)
                    }
                    GameShowAsk::EndShowStartGame(_) => {
                        crate::theme::danger_button(ui, confirm_label)
                    }
                };
                if proceed.clicked() {
                    confirm = true;
                }
            });
        });
    if confirm {
        cancel_game_show_ask(ctx);
        match ask {
            GameShowAsk::EndGameStartShow => {
                if editor.builtin_game_active() {
                    editor.stop_builtin_game();
                }
                editor.enter_show_mode();
            }
            GameShowAsk::EndShowStartGame(kind) => {
                if editor.show_mode {
                    editor.exit_show_mode();
                }
                editor.start_room_game(kind);
            }
        }
    } else if cancel || modal.should_close() {
        cancel_game_show_ask(ctx);
    }
}

#[cfg(test)]
mod game_show_tests {
    use super::*;
    use crate::editor::LumapApp;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::arcade::GameKind;
    use lumap_core::project::demo_project;

    fn app_harness(editor: Editor) -> Harness<'static, LumapApp> {
        let mut app = crate::editor::ui_tests::app(editor);
        app.panels.home = false;
        Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app)
    }

    fn settle(h: &mut Harness<'_, LumapApp>) {
        for _ in 0..3 {
            h.run_steps(1);
        }
    }

    #[test]
    fn golive_game_show_end_game_and_start_show_keeps_blackout_working() {
        let mut h = app_harness(Editor::new(demo_project(), None));
        h.state_mut().editor.start_room_game(GameKind::RoomBreaker);
        settle(&mut h);
        assert!(h.state().editor.builtin_game_active());
        assert!(!h.state().editor.show_mode);

        // Pressing F10 opens the go-live check; F10 again asks before ending the game.
        h.key_press(egui::Key::F10);
        settle(&mut h);
        assert!(h.state().panels.golive);
        h.key_press(egui::Key::F10);
        settle(&mut h);
        assert_eq!(game_show_ask(&h.ctx), Some(GameShowAsk::EndGameStartShow));
        assert!(h.state().editor.builtin_game_active());
        assert!(!h.state().editor.show_mode);
        let _ = h.get_by_label(END_GAME_TITLE);

        // Space does not click the focused safe button or cancel the prompt.
        h.key_press(egui::Key::Space);
        settle(&mut h);
        assert_eq!(game_show_ask(&h.ctx), Some(GameShowAsk::EndGameStartShow));

        // B turns Blackout on immediately with the question still open.
        assert!(!h.state().editor.project.blackout);
        h.key_press(egui::Key::B);
        settle(&mut h);
        assert!(h.state().editor.project.blackout);
        assert_eq!(game_show_ask(&h.ctx), Some(GameShowAsk::EndGameStartShow));

        // Escape cancels without ending the game or entering show mode.
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert_eq!(game_show_ask(&h.ctx), None);
        assert!(h.state().editor.builtin_game_active());
        assert!(!h.state().editor.show_mode);

        // Re-open and confirm in one press: ends the game and enters show mode.
        h.key_press(egui::Key::F10);
        settle(&mut h);
        h.key_press(egui::Key::F10);
        settle(&mut h);
        h.get_by_label(END_GAME_BUTTON).click();
        settle(&mut h);
        assert_eq!(game_show_ask(&h.ctx), None);
        assert!(!h.state().editor.builtin_game_active());
        assert!(h.state().editor.show_mode);
    }

    #[test]
    fn golive_game_show_end_show_and_start_game_keeps_blackout_working() {
        let mut h = app_harness(Editor::new(demo_project(), None));
        h.state_mut().editor.enter_show_mode();
        settle(&mut h);
        assert!(h.state().editor.show_mode);
        assert!(!h.state().editor.builtin_game_active());

        // Asking to start a room game while live opens the confirmation sheet.
        ask_end_show_start_game(&h.ctx, GameKind::LightChase);
        settle(&mut h);
        assert_eq!(
            game_show_ask(&h.ctx),
            Some(GameShowAsk::EndShowStartGame(GameKind::LightChase))
        );
        let _ = h.get_by_label(END_SHOW_TITLE);

        // Space does not click the safe button or leak GO.
        h.key_press(egui::Key::Space);
        settle(&mut h);
        assert_eq!(
            game_show_ask(&h.ctx),
            Some(GameShowAsk::EndShowStartGame(GameKind::LightChase))
        );

        // B turns Blackout on immediately with the question still open.
        assert!(!h.state().editor.project.blackout);
        h.key_press(egui::Key::B);
        settle(&mut h);
        assert!(h.state().editor.project.blackout);
        assert_eq!(
            game_show_ask(&h.ctx),
            Some(GameShowAsk::EndShowStartGame(GameKind::LightChase))
        );

        // Escape cancels without unlocking show mode or starting the game.
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert_eq!(game_show_ask(&h.ctx), None);
        assert!(h.state().editor.show_mode);
        assert!(!h.state().editor.builtin_game_active());

        // Re-open and confirm in one press: exits show mode and starts the requested game.
        ask_end_show_start_game(&h.ctx, GameKind::LightChase);
        settle(&mut h);
        h.get_by_label(END_SHOW_BUTTON).click();
        settle(&mut h);
        assert_eq!(game_show_ask(&h.ctx), None);
        assert!(!h.state().editor.show_mode);
        assert_eq!(
            h.state().editor.builtin_game_kind(),
            Some(GameKind::LightChase)
        );
    }
}
