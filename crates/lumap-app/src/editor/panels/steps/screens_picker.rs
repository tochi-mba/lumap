//! UI for the **Screen or window** Library tile, live picker sheet (*Windows* & *Whole
//! displays*), and content-panel controls.

use super::super::super::thumbs::{fit_rect, Thumbnails};
use super::super::super::Editor;
use super::super::param_menu::{param_menu, plain};
use super::super::{draft_field, PanelState};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke};
use lumap_core::project::{ScreenShare, ScreenShows, SourceKind};
use lumap_session::displays::MonitorInfo;
use lumap_session::state::screens::{
    is_projector_display, text_suitability, PICKER_PREVIEW_INTERVAL,
};
use lumap_sources::live_input::screens::{
    DisplayEntry, ScreenRuntimeInfo, ScreenStatus, ScreenTarget, WindowEntry, ERR_ONLY_ON_WINDOWS,
    ERR_PROJECTOR_DISPLAY, ERR_WIN10_2004, HINT_ADMIN_WINDOW, HINT_COVERED, HINT_EDITOR_EXCLUDED,
    HINT_MENUS_NOTE, HINT_MINIMISED_NO_SIZE, HINT_PROTECTED_BLACK,
};
use std::time::Instant;

/// Visible name of the Library tile and `+ Add` item.
pub const SCREEN_TILE_NAME: &str = "Screen or window";
/// Search terms so "screen", "window", "monitor", "display", "browser", "desktop", "widget" find it.
pub const SCREEN_TILE_KEYWORDS: &str =
    "screen window monitor display browser desktop widget live input share";

/// Renders the Library `Camera` and `Screen or window` live-input tiles.
pub(super) fn live_input_tiles(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    menu: &mut super::library_menu::LibraryMenu,
    clicked: &mut Option<super::content::Tile>,
    show_cam: bool,
    show_screen: bool,
) {
    use lumap_core::library::Item;
    if show_cam {
        super::content::add_tile(
            ui,
            editor,
            menu,
            clicked,
            super::content::Tile::Camera,
            Item::Camera.name(),
            Item::Camera.line(),
            |_| None,
        );
    }
    if show_screen {
        super::content::add_tile(
            ui,
            editor,
            menu,
            clicked,
            super::content::Tile::Screen,
            Item::Screen.name(),
            Item::Screen.line(),
            |_| None,
        );
    }
}
/// Short tooltip for the Library tile.
pub const SCREEN_TILE_HINT: &str = "Show a window or display live on a surface";

/// Fallback vector icon for the **Screen or window** Library tile.
pub fn draw_screen_preview(painter: &egui::Painter, img: Rect) {
    painter.rect_filled(img, 4.0, crate::theme::INK);
    painter.rect_stroke(
        img,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let c = img.center();
    let w = img.width() * 0.56;
    let h = img.height() * 0.52;
    let monitor = Rect::from_center_size(c - egui::vec2(0.0, 2.0), egui::vec2(w, h));
    painter.rect_stroke(
        monitor,
        3.0,
        Stroke::new(1.6, crate::theme::SIGNAL),
        egui::StrokeKind::Inside,
    );
    let inner = Rect::from_min_size(
        monitor.min + egui::vec2(w * 0.16, h * 0.18),
        egui::vec2(w * 0.58, h * 0.54),
    );
    painter.rect_filled(inner, 2.0, crate::theme::INFO.linear_multiply(0.28));
    painter.rect_stroke(
        inner,
        2.0,
        Stroke::new(1.1, crate::theme::INFO),
        egui::StrokeKind::Inside,
    );
    let stand_y = monitor.bottom() + 4.0;
    painter.line_segment(
        [
            Pos2::new(c.x - w * 0.18, stand_y),
            Pos2::new(c.x + w * 0.18, stand_y),
        ],
        Stroke::new(1.8, crate::theme::TEXT),
    );
}

/// Surface id to highlight on the canvas before pressing `Put on <Surface>`.
#[must_use]
pub fn preview_highlight_surface(editor: &Editor) -> Option<String> {
    if !editor.screens.picker.open {
        return None;
    }
    let selected = editor.selected_surfaces();
    if let Some(first) = selected.first() {
        return Some(first.clone());
    }
    editor
        .screens
        .picker
        .hover_surface
        .clone()
        .or_else(|| editor.screens.picker.target_surfaces.first().cloned())
}

/// Draws the **Screen or window** picker sheet when open.
pub fn show_picker_window(
    ctx: &egui::Context,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    thumbs: &mut Thumbnails,
) {
    if !editor.screens.picker.open {
        return;
    }
    let mut keep_open = true;
    let mut close_now = false;
    let mut visible_targets = Vec::new();
    let mut clicked_restore: Option<u64> = None;
    let mut apply_to: Option<Vec<String>> = None;

    egui::Window::new(lumap_core::library::Item::Screen.name())
        .id(egui::Id::unique("lumap-screens-picker"))
        .open(&mut keep_open)
        .resizable(true)
        .default_width(520.0)
        .max_height(560.0)
        .show(ctx, |ui| {
            picker_header(ui, editor);
            close_now |= super::super::super::web_page_ui::picker_address(ui, editor);
            ui.separator();
            if !editor.sources.screens().supported() {
                ui.colored_label(crate::theme::LIVE, ERR_ONLY_ON_WINDOWS);
            } else if let Some(err) = editor.screens.picker.catalog.error.as_deref() {
                ui.colored_label(crate::theme::LIVE, err);
            }
            egui::ScrollArea::vertical()
                .id_salt("lumap-screens-picker-scroll")
                .max_height(350.0)
                .show(ui, |ui| {
                    clicked_restore =
                        render_windows_section(ui, editor, thumbs, &mut visible_targets);
                    ui.add_space(8.0);
                    render_displays_section(
                        ui,
                        editor,
                        monitors,
                        editor_monitor,
                        thumbs,
                        &mut visible_targets,
                    );
                });
            ui.separator();
            picker_name_and_actions(
                ui,
                editor,
                monitors,
                editor_monitor,
                &mut apply_to,
                &mut close_now,
            );
        });

    if let Some(hwnd) = clicked_restore {
        if let Err(err) = editor.sources.screens().restore_window(hwnd) {
            editor.screens.picker.error = Some(err);
        }
    }
    if let Some(targets) = apply_to {
        apply_picker_choice(editor, &targets, monitors, editor_monitor);
    }
    if !keep_open || close_now {
        editor.close_screen_picker();
        return;
    }
    let rt = std::sync::Arc::clone(editor.sources.screens());
    editor
        .screens
        .picker
        .refresh(&rt, &visible_targets, Instant::now());
    ctx.request_repaint_after(PICKER_PREVIEW_INTERVAL);
}

fn picker_header(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.label(RichText::new(HINT_MENUS_NOTE).weak().small());
    if let Some(app) = editor.screens.picker.filter_app.clone() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Showing windows of {app}")).small());
            if ui.small_button("Show all windows").clicked() {
                editor.screens.picker.filter_app = None;
            }
        });
    }
    if let Some(err) = editor.screens.picker.error.as_deref() {
        ui.colored_label(crate::theme::LIVE, err);
    }
    ui.separator();
}

fn render_windows_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    thumbs: &mut Thumbnails,
    visible_targets: &mut Vec<ScreenTarget>,
) -> Option<u64> {
    let mut restore_hwnd = None;
    let filter_app = editor.screens.picker.filter_app.clone();
    let windows: Vec<WindowEntry> = editor
        .screens
        .picker
        .catalog
        .windows
        .iter()
        .filter(|w| {
            filter_app
                .as_deref()
                .is_none_or(|f| w.app.eq_ignore_ascii_case(f))
        })
        .cloned()
        .collect();

    crate::theme::section_header(ui, &format!("Windows ({})", windows.len()));
    if windows.is_empty() {
        ui.label(RichText::new("No open windows found.").weak().small());
        return None;
    }
    for w in &windows {
        let target = ScreenTarget::Window {
            hwnd: w.hwnd,
            pid: w.pid,
        };
        let selected = editor.screens.picker.selected.as_ref() == Some(&target);
        let subtitle = if w.minimised {
            format!("{} · Minimised", w.app)
        } else if w.admin {
            format!("{} · Administrator", w.app)
        } else {
            w.app.clone()
        };
        let preview_frame = editor.screens.picker.preview(&target).cloned();
        let (r, vis) = picker_item_row(
            ui,
            &format!("win:{}", w.hwnd),
            &w.title,
            &subtitle,
            selected,
            true,
            preview_frame,
            thumbs,
        );
        if vis {
            visible_targets.push(target);
        }
        if r.clicked() {
            editor
                .screens
                .picker
                .select_window(w, &editor.project.sources);
        }
        if w.minimised {
            ui.horizontal(|ui| {
                ui.label(RichText::new(HINT_MINIMISED_NO_SIZE).weak().small());
                if ui.small_button("Open it again").clicked() {
                    restore_hwnd = Some(w.hwnd);
                }
            });
        } else if w.admin {
            ui.label(RichText::new(HINT_ADMIN_WINDOW).weak().small());
        }
    }
    restore_hwnd
}

fn render_displays_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
    thumbs: &mut Thumbnails,
    visible_targets: &mut Vec<ScreenTarget>,
) {
    fn norm_display(s: &str) -> &str {
        s.trim_start_matches('\\')
    }
    let displays: Vec<DisplayEntry> = editor.screens.picker.catalog.displays.clone();
    let exclude_ok = editor
        .screens
        .picker
        .catalog
        .exclude_from_capture_supported();
    crate::theme::section_header(ui, &format!("Whole displays ({})", displays.len()));
    if displays.is_empty() {
        ui.label(RichText::new("No displays listed yet.").weak().small());
        return;
    }
    for d in &displays {
        let is_proj = is_projector_display(&d.id, &editor.project, &editor.open_outputs, monitors);
        let is_editor = editor_monitor
            .is_some_and(|ed| norm_display(ed).eq_ignore_ascii_case(norm_display(&d.id)));
        let disabled_reason = if is_proj {
            Some(ERR_PROJECTOR_DISPLAY)
        } else if is_editor && !exclude_ok {
            Some(ERR_WIN10_2004)
        } else {
            None
        };
        let target = ScreenTarget::Display {
            hmonitor: d.hmonitor,
            id: d.id.clone(),
        };
        let selected = editor.screens.picker.selected.as_ref() == Some(&target);
        let subtitle = if let Some(why) = disabled_reason {
            why
        } else if is_editor {
            HINT_EDITOR_EXCLUDED
        } else if d.primary {
            "Main display"
        } else {
            "Display"
        };
        let preview_frame = editor.screens.picker.preview(&target).cloned();
        let (r, vis) = picker_item_row(
            ui,
            &format!("disp:{}", d.hmonitor),
            &d.label,
            subtitle,
            selected,
            disabled_reason.is_none(),
            preview_frame,
            thumbs,
        );
        if vis && disabled_reason.is_none() {
            visible_targets.push(target);
        }
        if let Some(why) = disabled_reason {
            r.on_disabled_hover_text(why);
        } else if r.clicked() {
            editor
                .screens
                .picker
                .select_display(d, &editor.project.sources);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn picker_item_row(
    ui: &mut egui::Ui,
    thumb_key: &str,
    title: &str,
    subtitle: &str,
    selected: bool,
    enabled: bool,
    preview: Option<std::sync::Arc<lumap_sources::Frame>>,
    thumbs: &mut Thumbnails,
) -> (egui::Response, bool) {
    let width = ui.available_width().max(220.0);
    let height = 56.0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let visible = ui.is_rect_visible(rect);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, title));
    if !visible {
        return (response, false);
    }
    let painter = ui.painter_at(rect);
    let bg = if !enabled {
        crate::theme::INK
    } else if selected {
        crate::theme::RAISED
    } else {
        crate::theme::PANEL
    };
    let border = if !enabled {
        crate::theme::LINE
    } else if selected || response.hovered() || response.has_focus() {
        crate::theme::SIGNAL
    } else {
        crate::theme::LINE
    };
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(if selected { 2.0 } else { 1.0 }, border),
        egui::StrokeKind::Inside,
    );
    let thumb_rect = Rect::from_min_size(rect.min + egui::vec2(6.0, 6.0), egui::vec2(78.0, 44.0));
    painter.rect_filled(thumb_rect, 4.0, crate::theme::INK);
    if let Some(frame) = preview.filter(|_| enabled) {
        let (tex_id, (pw, ph)) = thumbs.get(ui.ctx(), thumb_key, &frame);
        let fitted = fit_rect(thumb_rect, pw, ph);
        painter.image(
            tex_id,
            fitted,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    let text_col = if enabled {
        crate::theme::TEXT
    } else {
        crate::theme::MUTED
    };
    let sub_col = if enabled {
        crate::theme::MUTED
    } else {
        crate::theme::LINE
    };
    let text_x = thumb_rect.right() + 10.0;
    painter.text(
        Pos2::new(text_x, rect.top() + 12.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(13.0),
        text_col,
    );
    painter.text(
        Pos2::new(text_x, rect.top() + 31.0),
        egui::Align2::LEFT_TOP,
        subtitle,
        egui::FontId::proportional(11.0),
        sub_col,
    );
    (response, true)
}

fn picker_name_and_actions(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    _monitors: &[MonitorInfo],
    _editor_monitor: Option<&str>,
    apply_to: &mut Option<Vec<String>>,
    close_now: &mut bool,
) {
    ui.horizontal(|ui| {
        let lbl = ui.label("Name");
        let r = ui
            .add(
                egui::TextEdit::singleline(&mut editor.screens.picker.custom_name)
                    .desired_width(180.0)
                    .hint_text("Plain name (e.g. VLC)"),
            )
            .labelled_by(lbl.id);
        if r.changed() {
            editor.screens.picker.name_edited = true;
        }
    });

    let active_targets = if editor.selected_surfaces().is_empty() {
        editor.screens.picker.target_surfaces.clone()
    } else {
        editor.selected_surfaces()
    };
    let retarget = editor.screens.picker.retarget_source.is_some();
    let selected_minimised = matches!(
        &editor.screens.picker.selected,
        Some(ScreenTarget::Window { hwnd, .. })
            if editor.screens.picker.catalog.window(*hwnd).is_some_and(|w| w.minimised)
    );
    let disabled_why = if !editor.sources.screens().supported() {
        Some(ERR_ONLY_ON_WINDOWS)
    } else if editor.show_mode {
        Some("Leave show mode before adding a screen.")
    } else if editor.screens.picker.selected.is_none() {
        Some("Pick a window or display above first.")
    } else if selected_minimised {
        Some(HINT_MINIMISED_NO_SIZE)
    } else {
        None
    };

    ui.horizontal(|ui| {
        if retarget {
            let btn = ui
                .add_enabled(disabled_why.is_none(), egui::Button::new("Show it"))
                .on_disabled_hover_text(disabled_why.unwrap_or(""));
            if btn.clicked() {
                *apply_to = Some(active_targets.clone());
            }
        } else if active_targets.is_empty() {
            let surfaces: Vec<String> = editor
                .project
                .surfaces
                .iter()
                .map(|s| s.id.clone())
                .collect();
            let can_open = disabled_why.is_none() && !surfaces.is_empty();
            let why = disabled_why.unwrap_or("Add a surface in Map first.");
            if can_open {
                ui.menu_button("Put on...", |ui| {
                    for sid in &surfaces {
                        let r = ui.button(sid);
                        if r.hovered() {
                            editor.screens.picker.hover_surface = Some(sid.clone());
                        }
                        if r.clicked() {
                            *apply_to = Some(vec![sid.clone()]);
                            ui.close();
                        }
                    }
                });
            } else {
                ui.add_enabled(false, egui::Button::new("Put on..."))
                    .on_disabled_hover_text(why);
            }
        } else {
            let label = if active_targets.len() == 1 {
                format!("Put on {}", active_targets[0])
            } else {
                format!("Put on {} surfaces", active_targets.len())
            };
            let btn = ui
                .add_enabled(disabled_why.is_none(), egui::Button::new(label))
                .on_disabled_hover_text(disabled_why.unwrap_or(""));
            if btn.clicked() {
                *apply_to = Some(active_targets);
            }
        }
        if ui.button("Cancel").clicked() {
            *close_now = true;
        }
    });
}

fn apply_picker_choice(
    editor: &mut Editor,
    targets: &[String],
    monitors: &[MonitorInfo],
    editor_monitor: Option<&str>,
) {
    let Some(target) = editor.screens.picker.selected.clone() else {
        return;
    };
    let called = editor.screens.picker.custom_name.clone();
    let res = if let Some(src_id) = editor.screens.picker.retarget_source.clone() {
        editor.retarget_screen_source(&src_id, target, Some(&called), monitors, editor_monitor)
    } else {
        editor
            .put_screen_on_surfaces(target, &called, targets, monitors, editor_monitor)
            .map(|_| ())
    };
    match res {
        Ok(()) => editor.close_screen_picker(),
        Err(err) => editor.screens.picker.error = Some(err),
    }
}

/// Content-panel / Source-inspector controls for [`SourceKind::Screen`].
pub fn screen_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    share: &ScreenShare,
    state: &mut PanelState,
) {
    ui.separator();
    let info = editor.screen_info(id);
    render_screen_status(ui, editor, share, &info);

    ui.horizontal(|ui| {
        let lbl = ui.label("Called");
        let w = (ui.available_width() - 12.0).clamp(90.0, 180.0);
        let (r, done) = draft_field(
            ui,
            &mut state.draft,
            &format!("screen:called:{id}"),
            &share.called,
            w,
            "Screen",
        );
        r.labelled_by(lbl.id).on_hover_text(
            "Your name for this screen in lumap (never saved from the window title)",
        );
        if let Some(next_name) = done {
            editor.edit_source(id, |k| {
                if let SourceKind::Screen(sc) = k {
                    sc.called = next_name;
                }
            });
        }
    });

    let app_desc = match share.shows {
        ScreenShows::Window if !share.app.is_empty() => format!("Program: {}", share.app),
        ScreenShows::Display => "Whole display".to_string(),
        _ => "Window or display".to_string(),
    };
    ui.label(RichText::new(app_desc).weak().small());

    let ptr_addr = format!("/source/{id}/pointer");
    let mut pointer = share.pointer;
    let ptr_r = ui
        .checkbox(&mut pointer, "Show mouse pointer")
        .on_hover_text(format!(
            "Include the mouse pointer in the picture. OSC: {ptr_addr}"
        ));
    if ptr_r.changed() {
        editor.edit_source(id, |k| {
            if let SourceKind::Screen(sc) = k {
                sc.pointer = pointer;
            }
        });
    }
    param_menu(&ptr_r, editor, &ptr_addr, None, plain);

    render_screen_actions(ui, editor, id, &info);
}

fn render_screen_status(
    ui: &mut egui::Ui,
    editor: &Editor,
    share: &ScreenShare,
    info: &ScreenRuntimeInfo,
) {
    let fps_note = if editor.power.eco_active {
        "15 a second (Eco)"
    } else {
        &format!("{} a second", info.fps.max(share.fps).max(1))
    };
    let status_line = match info.status {
        ScreenStatus::Showing | ScreenStatus::Still => {
            format!("{} · {fps_note}", info.status.label())
        }
        other => other.label().to_string(),
    };
    let tone = match info.status {
        ScreenStatus::Showing | ScreenStatus::Still => crate::theme::SIGNAL,
        ScreenStatus::Minimised | ScreenStatus::Closed | ScreenStatus::ChooseAgain => {
            crate::theme::LIVE
        }
        _ => crate::theme::MUTED,
    };
    ui.colored_label(tone, status_line);

    if let Some((w, h)) = info.size {
        ui.label(
            RichText::new(format!("{} ({w}x{h})", text_suitability(w, h)))
                .weak()
                .small(),
        );
    }
    if info.status == ScreenStatus::Covered {
        ui.label(RichText::new(HINT_COVERED).weak().small());
    }
    if info.black_hint {
        ui.colored_label(crate::theme::LIVE, HINT_PROTECTED_BLACK);
    }
    if info.admin {
        ui.label(RichText::new(HINT_ADMIN_WINDOW).weak().small());
    }
    if info.editor_display_excluded {
        ui.label(RichText::new(HINT_EDITOR_EXCLUDED).weak().small());
    }
    if let Some(err) = info.error.as_deref() {
        if info.status != ScreenStatus::OnlyOnWindows {
            ui.colored_label(crate::theme::LIVE, err);
        }
    }
}

fn render_screen_actions(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    info: &ScreenRuntimeInfo,
) {
    let win_ok = editor.sources.screens().supported();
    let in_use = editor.project.surfaces.iter().any(|s| s.source == id);

    ui.horizontal_wrapped(|ui| {
        if matches!(
            info.status,
            ScreenStatus::Waiting | ScreenStatus::OnlyOnWindows | ScreenStatus::ChooseAgain
        ) {
            let r = ui
                .add_enabled(win_ok, egui::Button::new("Show it"))
                .on_disabled_hover_text(ERR_ONLY_ON_WINDOWS);
            if r.clicked() {
                if let Err(err) = editor.show_screen_source(id) {
                    editor.status = err;
                }
            }
        }
        if info.status == ScreenStatus::Minimised {
            let r = ui
                .add_enabled(win_ok, egui::Button::new("Open it again"))
                .on_disabled_hover_text(ERR_ONLY_ON_WINDOWS);
            if r.clicked() {
                if let Err(err) = editor.open_screen_window_again(id) {
                    editor.status = err;
                }
            }
        }
        let choose_btn = ui
            .add_enabled(win_ok, egui::Button::new("Choose again"))
            .on_disabled_hover_text(ERR_ONLY_ON_WINDOWS);
        if choose_btn.clicked() {
            let surfaces: Vec<String> = editor
                .project
                .surfaces
                .iter()
                .filter(|s| s.source == id)
                .map(|s| s.id.clone())
                .collect();
            editor.open_screen_picker(surfaces, None, Some(id.to_string()));
        }
        let take_off_btn = ui
            .add_enabled(in_use, egui::Button::new("Take off"))
            .on_disabled_hover_text("No surface is showing this screen.");
        if take_off_btn.clicked() {
            editor.take_off_screen(id);
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use lumap_core::project::{demo_project, Placement};
    use lumap_sources::live_input::screens::{FakeScreenBackend, ScreenRuntime};
    use std::sync::Arc;

    fn test_editor_with_fake() -> (Editor, Arc<FakeScreenBackend>, Vec<MonitorInfo>) {
        let win = FakeScreenBackend::sample_window(10, 100, "vlc.exe", "Secret Movie Title");
        let d1 = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
        let d2 = FakeScreenBackend::sample_display(2, r"\\.\DISPLAY2", 1920, false);
        let fake = Arc::new(FakeScreenBackend::new(vec![win], vec![d1, d2]));
        let rt = ScreenRuntime::new(
            Arc::clone(&fake) as Arc<dyn lumap_sources::live_input::screens::ScreenBackend>
        );
        let mut p = demo_project();
        p.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        let (sources, _) = lumap_sources::SourceSet::open_with_screens(
            &p,
            std::path::Path::new("."),
            &lumap_sources::live_input::camera::backend(),
            &rt,
        );
        let mut editor = Editor::new(p, None);
        editor.sources = sources;
        let monitors = vec![
            MonitorInfo {
                name: r"\\.\DISPLAY1".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
            MonitorInfo {
                name: r"\\.\DISPLAY2".into(),
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
        ];
        (editor, fake, monitors)
    }

    #[test]
    fn picker_and_controls_add_name_refuse_projector_display_take_off_and_undo() {
        let (mut editor, fake, monitors) = test_editor_with_fake();
        let target_surface = editor.project.surfaces[0].id.clone();
        let orig_source = editor.project.surfaces[0].source.clone();
        editor.open_screen_picker(vec![target_surface.clone()], None, None);

        let thumbs = Thumbnails::default();
        let mut applied = false;
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(640.0, 640.0))
            .build_ui_state(
                move |ui, (ed, th, mons): &mut (Editor, Thumbnails, Vec<MonitorInfo>)| {
                    if !applied {
                        crate::theme::apply(ui.ctx());
                        applied = true;
                    }
                    show_picker_window(ui.ctx(), ed, mons, Some(r"\\.\DISPLAY1"), th);
                },
                (editor, thumbs, monitors),
            );
        h.run();
        assert!(h.query_by_label("Secret Movie Title").is_some());
        assert!(h.query_by_label("Display 2 (1920x1080)").is_some());

        // Pick window -> plain name defaults to "Vlc", Put on <surface> activates it.
        h.get_by_label("Secret Movie Title").click();
        h.run();
        assert_eq!(h.state().0.screens.picker.custom_name, "Vlc");
        let put_label = format!("Put on {target_surface}");
        h.get_by_label(&put_label).click();
        h.run();
        assert!(!h.state().0.screens.picker.open);
        let screen_id = h
            .state()
            .0
            .project
            .surface(&target_surface)
            .unwrap()
            .source
            .clone();
        assert_ne!(screen_id, orig_source);
        assert!(h.state().0.sources.screens().any_active());

        // Wait for background capture open -> Showing, then close window -> Closed + Choose again + Take off.
        let mut ed = std::mem::replace(&mut h.state_mut().0, test_editor_with_fake().0);
        for _ in 0..30 {
            ed.sources.poll();
            if ed.screen_info(&screen_id).status == ScreenStatus::Showing {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        fake.simulate_close(10);
        ed.sources.poll();
        let SourceKind::Screen(share) = ed.project.source(&screen_id).unwrap().kind.clone() else {
            panic!("expected screen")
        };
        let ps = PanelState::default();
        let mut applied2 = false;
        let mut h2 = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(360.0, 480.0))
            .build_ui_state(
                move |ui, (ed, ps, sid, sh): &mut (Editor, PanelState, String, ScreenShare)| {
                    if !applied2 {
                        crate::theme::apply(ui.ctx());
                        applied2 = true;
                    }
                    screen_controls(ui, ed, sid, sh, ps);
                },
                (ed, ps, screen_id.clone(), share),
            );
        h2.run();
        assert!(h2.query_all_by_label("Closed").next().is_some());
        assert!(h2.query_by_label("Choose again").is_some());
        h2.get_by_label("Take off").click();
        h2.run();
        assert_eq!(
            h2.state()
                .0
                .project
                .surface(&target_surface)
                .unwrap()
                .source,
            orig_source
        );
        assert!(h2.state_mut().0.undo());
        assert_eq!(
            h2.state().0.screen_info(&screen_id).status,
            ScreenStatus::Waiting
        );
    }
}
