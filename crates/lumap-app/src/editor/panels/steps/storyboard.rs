//! Visual Storyboard for Perform: scannable moment cards with miniature room thumbnails,
//! plain-English timing and transition pills, 1-click Remix look, Beat flashes toggle,
//! + Save current room as moment, and a calm 3-step starter for new shows.

use super::{countdown_settings, title, CueDrag};
use crate::editor::panels::steps::cue_menu;
use crate::editor::panels::{draft_field, Actions, PanelState};
use crate::editor::Editor;
use crate::theme::icons::{paint_icon, Icon};
use crate::theme::{interactive_pill, named, pill_tone, primary_button_wide, PillTone, TARGET};
use eframe::egui::{self, Color32, Key, Pos2, Rect, RichText, Sense, Stroke};
use lumap_core::autoshow::is_made;
use lumap_core::cues::{part_after, start_times, Cue};
use lumap_core::params::ParamValue;
use lumap_core::project::{Project, SourceKind, Surface};
use lumap_core::soundtrack::clock;
use lumap_core::warp::WarpKind;

/// Primary capture CTA label in Storyboard mode.
pub const SAVE_MOMENT_CTA: &str = "+ Save current room as moment";
/// Dark room background for miniature moment thumbnails (`#0d0e11`).
const THUMB_BG: Color32 = Color32::from_rgb(13, 14, 17);
const THUMB_SIZE: egui::Vec2 = egui::vec2(72.0, 46.0);

/// Number of non-hit moment scenes in `cues`.
#[must_use]
pub fn scene_count(cues: &[Cue]) -> usize {
    cues.iter().filter(|c| !c.is_hit()).count()
}

/// Plain-English transition pill text for a fade duration.
#[must_use]
pub fn transition_label(fade_seconds: f64) -> String {
    if fade_seconds <= 0.05 {
        "Snap on the beat".to_string()
    } else if (fade_seconds - 0.15).abs() <= 0.05 {
        "Flash blackout".to_string()
    } else if (fade_seconds - 1.0).abs() <= 0.2 {
        "Smooth fade (1 s)".to_string()
    } else if (fade_seconds - 3.0).abs() <= 0.25 {
        "Slow melt (3 s)".to_string()
    } else {
        format!("Smooth fade ({fade_seconds:.1} s)")
    }
}

/// Plain-English timing pill text for moment `i`.
#[must_use]
pub fn timing_label(editor: &Editor, i: usize, at: Option<f64>) -> String {
    let cues = &editor.project.cues;
    let Some(cue) = cues.get(i) else {
        return "Wait for my click".to_string();
    };
    if !editor.cue_goes_on(i) {
        return "Wait for my click".to_string();
    }
    let has_music = !editor.project.soundtrack.is_empty();
    let has_next_part = part_after(cues, i).is_some();
    if has_music && is_made(&cue.id) && at.is_some() && has_next_part {
        return "Until next song part".to_string();
    }
    match editor.cue_wait(i) {
        Some(wait) if (wait - wait.round()).abs() < 0.05 => format!("Stay for {wait:.0} s"),
        Some(wait) => format!("Stay for {wait:.1} s"),
        None => "Wait for my click".to_string(),
    }
}

/// Renders Perform's Storyboard view.
pub fn panel(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
    now: f64,
    locked: bool,
) {
    let scenes = scene_count(&editor.project.cues);
    ui.horizontal_wrapped(|ui| {
        ui.heading("Storyboard");
        if scenes > 0 {
            let word = if scenes == 1 { "moment" } else { "moments" };
            ui.label(RichText::new(format!("{scenes} {word}")).weak());
        }
    });
    if locked {
        ui.label(
            RichText::new("Locked while live: press Play on any moment to jump straight there.")
                .weak()
                .small(),
        );
    } else {
        top_capture_bar(ui, editor, state);
    }
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .id_salt("lumap-storyboard-scroll")
        .max_height((ui.available_height() - 6.0).max(120.0))
        .show(ui, |ui| {
            if scenes > 0 {
                moment_list(ui, editor, state, now, locked);
            }
            if scenes <= 1 && !locked {
                if scenes == 1 {
                    ui.add_space(6.0);
                }
                starter_card(ui, editor, state, actions);
            }
        });
}

fn top_capture_bar(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    let w = ui.available_width().max(120.0);
    let save_btn = primary_button_wide(ui, SAVE_MOMENT_CTA, w).on_hover_text(
        "Capture whatever is glowing on your walls right now as the next moment (1 s smooth fade)",
    );
    if save_btn.clicked() {
        editor.store_moment();
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        countdown_settings(ui, editor);
        if ui
            .small_button("Keep this look as a new cue")
            .on_hover_text("Store using the Cue list name and fade settings")
            .clicked()
        {
            editor.store_cue(&state.cue_name.clone(), state.cue_fade);
            state.cue_name.clear();
        }
    });
}

fn target_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(label).min_size(egui::vec2(0.0, TARGET)))
}

fn starter_card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let resp = crate::theme::card_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Start your show in 3 steps")
                    .family(crate::theme::strong_family())
                    .color(crate::theme::TEXT),
            );
            ui.add_space(4.0);
            ui.label(RichText::new("1. Add a song, or auto-build moments:").small());
            ui.horizontal_wrapped(|ui| {
                if target_btn(ui, "Add a song")
                    .on_hover_text("Choose music files to sync moments and beat flashes")
                    .clicked()
                {
                    actions.add_songs = true;
                }
                let can_make = !editor.maker.busy() && !editor.project.surfaces.is_empty();
                let secs = if editor.project.soundtrack.is_empty() || !state.show_to_music {
                    state.show_minutes * 60.0
                } else {
                    editor.project.soundtrack.total_seconds()
                };
                if ui
                    .add_enabled(
                        can_make,
                        egui::Button::new("Quick-make from song").min_size(egui::vec2(0.0, TARGET)),
                    )
                    .on_hover_text("Generate a complete storyboard with looks and beat flashes")
                    .on_disabled_hover_text("Add at least one surface in Design first")
                    .clicked()
                {
                    editor.make_show(secs);
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "2. Paint a look on your walls, then click + Save current room as moment.",
                )
                .small()
                .weak(),
            );
            ui.add_space(4.0);
            ui.label(RichText::new("3. Rehearse or start the show:").small());
            ui.horizontal_wrapped(|ui| {
                if target_btn(ui, "Preview in Practice Wall")
                    .on_hover_text("Open the simulated room wall preview (Ctrl+Shift+M)")
                    .clicked()
                {
                    actions.open_wall_sim = Some(true);
                }
                if target_btn(ui, "Go live")
                    .on_hover_text("Run pre-flight checks and lock the show onto your projectors")
                    .clicked()
                {
                    state.golive = true;
                }
            });
        })
        .response;
    resp.container_context_menu(|ui| cue_menu::empty(ui, editor, state));
}

fn moment_list(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    now: f64,
    locked: bool,
) {
    let scene_indices: Vec<usize> = editor
        .project
        .cues
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_hit())
        .map(|(i, _)| i)
        .collect();
    let times = start_times(&editor.project.cues);
    let active_scene = editor
        .cues
        .current
        .and_then(|cur| scene_indices.iter().copied().rev().find(|&idx| idx <= cur));

    for (pos, &i) in scene_indices.iter().enumerate() {
        let current = active_scene == Some(i);
        let at = times.get(i).copied();
        moment_card(ui, editor, state, i, pos, current, at, locked, now);
        ui.add_space(5.0);
    }

    if !locked && !scene_indices.is_empty() {
        handle_keyboard_nav(ui, editor, &scene_indices, now);
    }
}

fn handle_keyboard_nav(ui: &mut egui::Ui, editor: &mut Editor, scene_indices: &[usize], now: f64) {
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    let has_card_focus = ui.ctx().memory(|m| {
        m.focused().is_some_and(|id| {
            scene_indices
                .iter()
                .any(|&i| id == egui::Id::unique(("sb-card-sel", i)))
        })
    });
    if !has_card_focus {
        return;
    }
    let (up, down, enter) = ui.input(|i| {
        (
            i.key_pressed(Key::ArrowUp),
            i.key_pressed(Key::ArrowDown),
            i.key_pressed(Key::Enter),
        )
    });
    if up || down {
        let cur_pos = editor
            .selected_cue
            .and_then(|sel| scene_indices.iter().position(|&idx| idx == sel))
            .unwrap_or(0);
        let next_pos = if up {
            cur_pos.saturating_sub(1)
        } else {
            (cur_pos + 1).min(scene_indices.len().saturating_sub(1))
        };
        let next_idx = scene_indices[next_pos];
        editor.selected_cue = Some(next_idx);
        ui.ctx()
            .memory_mut(|m| m.request_focus(egui::Id::unique(("sb-card-sel", next_idx))));
    } else if enter {
        if let Some(sel) = editor.selected_cue {
            editor.cue_go(sel, now);
        }
    }
}

struct CardInfo<'a> {
    i: usize,
    pos: usize,
    id: &'a str,
    name: &'a str,
    fade: f64,
    at: Option<f64>,
    current: bool,
    selected: bool,
    locked: bool,
    now: f64,
}

#[allow(clippy::too_many_arguments)]
fn moment_card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    i: usize,
    pos: usize,
    current: bool,
    at: Option<f64>,
    locked: bool,
    now: f64,
) {
    let Some(cue) = editor.project.cues.get(i).cloned() else {
        return;
    };
    let cue_name = title(&cue).to_string();
    let selected = editor.selected_cue == Some(i);
    let info = CardInfo {
        i,
        pos,
        id: &cue.id,
        name: &cue_name,
        fade: cue.fade_seconds,
        at,
        current,
        selected,
        locked,
        now,
    };
    let fill = if current {
        crate::theme::SELECTED
    } else if selected {
        crate::theme::RAISED
    } else {
        crate::theme::PANEL
    };
    let stroke = Stroke::new(
        if current { 1.5 } else { 1.0 },
        if current {
            crate::theme::SIGNAL
        } else if selected {
            crate::theme::SIGNAL.linear_multiply(0.55)
        } else {
            crate::theme::LINE
        },
    );
    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if !locked {
                    drag_grip(ui, i);
                }
                paint_room_thumbnail(ui, &editor.project, &cue, &cue_name, current);
                ui.vertical(|ui| {
                    card_title_row(ui, editor, state, &info);
                    card_pills_row(ui, editor, &info);
                    card_actions_row(ui, editor, &info);
                });
            });
        });

    if current && state.cue_scrolled != Some(i) {
        frame.response.scroll_to_me(Some(egui::Align::Center));
        state.cue_scrolled = Some(i);
    }
    if !locked {
        handle_card_dnd(ui, editor, frame.response.rect, i);
    }
}

fn card_title_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    c: &CardInfo<'_>,
) {
    let rename_id = egui::Id::unique(("sb-renaming", c.id));
    let renaming = !c.locked && ui.data(|d| d.get_temp::<bool>(rename_id)).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{}", c.pos + 1))
                .family(crate::theme::strong_family())
                .color(if c.current {
                    crate::theme::SIGNAL
                } else {
                    crate::theme::MUTED
                }),
        );
        if renaming {
            let key = format!("sb-cue:{}", c.id);
            let w = (ui.available_width() - 8.0).clamp(90.0, 180.0);
            let (r, done) = draft_field(ui, &mut state.draft, &key, c.name, w, c.id);
            if r.lost_focus() && done.is_none() {
                ui.data_mut(|d| d.insert_temp(rename_id, false));
            }
            if let Some(new_name) = done {
                editor.rename_cue(c.i, &new_name);
                ui.data_mut(|d| d.insert_temp(rename_id, false));
            }
        } else {
            let text = if c.current {
                RichText::new(c.name)
                    .size(14.0)
                    .family(crate::theme::strong_family())
                    .color(crate::theme::SIGNAL)
            } else {
                RichText::new(c.name).family(crate::theme::strong_family())
            };
            let btn = egui::Button::selectable(c.selected, text)
                .min_size(egui::vec2(0.0, TARGET))
                .truncate();
            let r = ui
                .push_id(("sb-card-sel", c.i), |ui| ui.add(btn))
                .inner
                .on_hover_text("Click to select, double-click to rename, right-click for more");
            if r.double_clicked() && !c.locked {
                ui.data_mut(|d| d.insert_temp(rename_id, true));
            } else if r.clicked() {
                editor.selected_cue = Some(c.i);
            }
            if !c.locked {
                r.context_menu(|ui| cue_menu::cue(ui, editor, c.i, c.now));
            }
        }
    });
}

fn card_pills_row(ui: &mut egui::Ui, editor: &mut Editor, c: &CardInfo<'_>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        timing_pill(ui, editor, c);
        transition_pill(ui, editor, c);
        beat_flashes_badge(ui, editor, c);
    });
}

fn timing_pill(ui: &mut egui::Ui, editor: &mut Editor, c: &CardInfo<'_>) {
    let text = timing_label(editor, c.i, c.at);
    let tone = if editor.cue_goes_on(c.i) {
        PillTone::Info
    } else {
        PillTone::Neutral
    };
    let hover = match c.at {
        Some(t) => format!("Starts at {} - click to change timing", clock(t)),
        None => "Click to choose when the next moment begins".to_string(),
    };
    if c.locked {
        pill_tone(ui, &text, tone).on_hover_text(hover);
        return;
    }
    let resp = named(
        interactive_pill(ui, &text, tone).on_hover_text(hover),
        &format!("Timing for {}: {text}", c.name),
    );
    egui::Popup::menu(&resp).show(|ui| {
        let has_song = !editor.project.soundtrack.is_empty();
        if (has_song || c.at.is_some()) && target_btn(ui, "Until next song part").clicked() {
            editor.set_cue_goes_on(c.i, true);
            ui.close();
        }
        for secs in [10.0, 20.0] {
            if target_btn(ui, &format!("Stay for {secs:.0} s")).clicked() {
                editor.set_cue_stay_seconds(c.i, secs);
                ui.close();
            }
        }
        ui.horizontal(|ui| {
            let mut custom = editor.cue_wait(c.i).unwrap_or(10.0);
            let lbl = ui.label("Custom seconds...");
            if ui
                .add(
                    egui::DragValue::new(&mut custom)
                        .range(0.5..=3600.0)
                        .speed(0.5)
                        .suffix(" s"),
                )
                .labelled_by(lbl.id)
                .changed()
            {
                editor.set_cue_stay_seconds(c.i, custom);
            }
        });
        if target_btn(ui, "Wait for my click (Next)").clicked() {
            editor.set_cue_goes_on(c.i, false);
            ui.close();
        }
    });
}

fn transition_pill(ui: &mut egui::Ui, editor: &mut Editor, c: &CardInfo<'_>) {
    let text = transition_label(c.fade);
    if c.locked {
        pill_tone(ui, &text, PillTone::Neutral);
        return;
    }
    let resp = named(
        interactive_pill(ui, &text, PillTone::Neutral)
            .on_hover_text("Click to change how this moment fades in"),
        &format!("Transition for {}: {text}", c.name),
    );
    egui::Popup::menu(&resp).show(|ui| {
        for (label, secs) in [
            ("Snap on the beat", 0.0),
            ("Smooth fade (1 s)", 1.0),
            ("Slow melt (3 s)", 3.0),
            ("Flash blackout", 0.15),
        ] {
            if target_btn(ui, label).clicked() {
                editor.set_cue_fade(c.i, secs);
                ui.close();
            }
        }
    });
}

fn beat_flashes_badge(ui: &mut egui::Ui, editor: &mut Editor, c: &CardInfo<'_>) {
    let Some((hits, active)) = editor.part_hits_state(c.i) else {
        return;
    };
    let (text, state_word, tone) = if active {
        ("Beat flashes: On", "On", PillTone::Signal)
    } else {
        ("Beat flashes: Off", "Off", PillTone::Neutral)
    };
    let hover = format!("{hits} beat-synced flash cues tucked inside this moment");
    if c.locked {
        pill_tone(ui, text, tone).on_hover_text(hover);
        return;
    }
    let resp = named(
        interactive_pill(ui, text, tone).on_hover_text(format!("{hover}. Click to toggle")),
        &format!("Beat flashes for {}: {state_word}", c.name),
    );
    if resp.clicked() {
        editor.set_part_hits_enabled(c.i, !active);
    }
}

fn labeled_btn(resp: egui::Response, role: egui::Role, label: String) -> egui::Response {
    resp.widget_info(move || egui::WidgetInfo::labeled(role, true, label.clone()));
    resp
}

fn card_actions_row(ui: &mut egui::Ui, editor: &mut Editor, c: &CardInfo<'_>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.push_id(("sb-play", c.i, c.id), |ui| {
            let play = labeled_btn(
                icon_text_button(ui, Icon::Play, "Play", 52.0)
                    .on_hover_text(format!("Play from {} now", c.name)),
                egui::Role::Button,
                format!("GO {}", c.name),
            );
            if play.clicked() {
                editor.cue_go(c.i, c.now);
            }
        });
        if c.current {
            pill_tone(ui, "live", PillTone::Signal);
        }
        if c.locked {
            return;
        }
        if labeled_btn(
            icon_text_button(ui, Icon::Sparkles, "Remix", 58.0)
                .on_hover_text("Try another look on just this moment"),
            egui::Role::Button,
            format!("Remix look for {}", c.name),
        )
        .clicked()
        {
            editor.remix_cue(c.i);
        }
        if labeled_btn(
            ui.add(egui::Button::new("Copy").min_size(egui::vec2(38.0, TARGET)))
                .on_hover_text("Duplicate this moment"),
            egui::Role::Button,
            format!("Duplicate {}", c.name),
        )
        .clicked()
        {
            editor.duplicate_cue(c.i);
        }
        if labeled_btn(
            icon_only_button(ui, Icon::Trash, TARGET, crate::theme::DANGER_FG)
                .on_hover_text("Delete this moment (Ctrl+Z undoes)"),
            egui::Role::Button,
            format!("Delete {}", c.name),
        )
        .clicked()
        {
            editor.delete_cue(c.i);
        }
    });
}

fn icon_text_button(ui: &mut egui::Ui, icon: Icon, text: &str, min_w: f32) -> egui::Response {
    let sign = egui::Atom::paint(egui::Vec2::splat(11.0), move |ui, args| {
        paint_icon(ui.painter(), args.rect, icon, crate::theme::TEXT);
    });
    ui.add(
        egui::Button::new((sign, RichText::new(text).small().color(crate::theme::TEXT)))
            .min_size(egui::vec2(min_w, TARGET)),
    )
}

fn icon_only_button(ui: &mut egui::Ui, icon: Icon, size: f32, tint: Color32) -> egui::Response {
    let sign = egui::Atom::paint(egui::Vec2::splat(12.0), move |ui, args| {
        paint_icon(ui.painter(), args.rect, icon, tint);
    });
    ui.add(egui::Button::new(sign).min_size(egui::vec2(size, TARGET)))
}

fn drag_grip(ui: &mut egui::Ui, i: usize) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(10.0, 24.0), Sense::drag());
    for (dx, dy) in [
        (2.5, 6.0),
        (7.5, 6.0),
        (2.5, 12.0),
        (7.5, 12.0),
        (2.5, 18.0),
        (7.5, 18.0),
    ] {
        ui.painter()
            .circle_filled(rect.min + egui::vec2(dx, dy), 1.3, crate::theme::MUTED);
    }
    response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .dnd_set_drag_payload(CueDrag(i));
}

fn handle_card_dnd(ui: &mut egui::Ui, editor: &mut Editor, rect: Rect, i: usize) {
    let target = ui.interact(rect, ui.scope_id().with(("sb-cue-dnd", i)), Sense::hover());
    if let Some(dragged) = target.dnd_hover_payload::<CueDrag>() {
        if dragged.0 != i {
            let y = if dragged.0 < i {
                rect.bottom()
            } else {
                rect.top()
            };
            ui.painter()
                .hline(rect.x_range(), y, Stroke::new(2.0, crate::theme::SIGNAL));
        }
    }
    if let Some(dragged) = target.dnd_release_payload::<CueDrag>() {
        editor.move_cue_to(dragged.0, i);
    }
}

/// Paints a miniature room thumbnail approximated from `cue`'s lit surfaces and colors on `#0d0e11`.
pub fn paint_room_thumbnail(
    ui: &mut egui::Ui,
    project: &Project,
    cue: &Cue,
    cue_name: &str,
    current: bool,
) {
    let (rect, response) = ui.allocate_exact_size(THUMB_SIZE, Sense::hover());
    let border = if current {
        crate::theme::SIGNAL
    } else {
        crate::theme::LINE
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, THUMB_BG);

    let outputs: Vec<&str> = project
        .outputs
        .iter()
        .filter(|o| o.enabled)
        .map(|o| o.id.as_str())
        .collect();
    if outputs.is_empty() || project.surfaces.is_empty() {
        paint_empty_room_thumb(&painter, rect, cue);
    } else {
        let inner = rect.shrink(3.0);
        let slice_w = inner.width() / outputs.len() as f32;
        for (out_idx, out_id) in outputs.iter().enumerate() {
            let slice = Rect::from_min_size(
                egui::pos2(inner.left() + slice_w * out_idx as f32 + 1.0, inner.top()),
                egui::vec2((slice_w - 2.0).max(4.0), inner.height()),
            );
            let mut surfaces: Vec<&Surface> = project
                .surfaces
                .iter()
                .filter(|s| s.output == *out_id)
                .collect();
            surfaces.sort_by_key(|s| s.z);
            for surf in surfaces {
                paint_surface_thumb(&painter, slice, project, cue, surf);
            }
        }
    }
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    labeled_btn(
        response,
        egui::Role::Image,
        format!("Room preview for {cue_name}"),
    );
}

fn paint_empty_room_thumb(painter: &egui::Painter, rect: Rect, cue: &Cue) {
    if let Some(rgb) = cue_lightbar_color(cue) {
        painter.circle_filled(rect.center(), 10.0, rgb.linear_multiply(0.75));
    }
    painter.rect_stroke(
        rect.shrink(8.0),
        2.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
}

fn paint_surface_thumb(
    painter: &egui::Painter,
    slice: Rect,
    project: &Project,
    cue: &Cue,
    surf: &Surface,
) {
    let visible = cue
        .values
        .get(&format!("/surface/{}/visible", surf.id))
        .and_then(ParamValue::as_bool)
        .unwrap_or(surf.visible);
    let opacity = cue
        .values
        .get(&format!("/surface/{}/opacity", surf.id))
        .and_then(ParamValue::as_f64)
        .unwrap_or(surf.opacity)
        .clamp(0.0, 1.0) as f32;
    let pts = surface_quad_points(slice, &surf.warp);
    let lit = visible && opacity > 0.03;
    if lit {
        let color = surface_cue_color(project, cue, surf).linear_multiply(0.28 + 0.72 * opacity);
        painter.add(egui::Shape::convex_polygon(
            pts.clone(),
            color,
            Stroke::new(0.8, color.linear_multiply(1.2)),
        ));
    } else if !is_made(&surf.id) {
        painter.add(egui::Shape::closed_line(
            pts,
            Stroke::new(0.8, crate::theme::LINE),
        ));
    }
}

fn surface_quad_points(slice: Rect, warp: &WarpKind) -> Vec<Pos2> {
    let map = |nx: f64, ny: f64| {
        egui::pos2(
            slice.left() + slice.width() * (nx.clamp(0.0, 1.0) as f32),
            slice.top() + slice.height() * (ny.clamp(0.0, 1.0) as f32),
        )
    };
    match warp {
        WarpKind::Quad(q) => q.corners.iter().map(|c| map(c.x, c.y)).collect(),
        WarpKind::Bezier(b) => {
            let (mut x0, mut y0, mut x1, mut y1) = (1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
            for p in &b.control_points {
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
            vec![map(x0, y0), map(x1, y0), map(x1, y1), map(x0, y1)]
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn to_color32(rgb: [f64; 3]) -> Color32 {
    Color32::from_rgb(
        (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn cue_lightbar_color(cue: &Cue) -> Option<Color32> {
    let k = cue
        .values
        .get("/lightbar/brightness")
        .and_then(ParamValue::as_f64)
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    if k <= 0.02 {
        return None;
    }
    let r = cue.values.get("/lightbar/r").and_then(ParamValue::as_f64)?;
    let g = cue.values.get("/lightbar/g").and_then(ParamValue::as_f64)?;
    let b = cue.values.get("/lightbar/b").and_then(ParamValue::as_f64)?;
    let c = to_color32([r * k, g * k, b * k]);
    (c != Color32::BLACK).then_some(c)
}

fn surface_cue_color(project: &Project, cue: &Cue, surf: &Surface) -> Color32 {
    let sid = &surf.source;
    if let (Some(r), Some(g), Some(b)) = (
        cue.values
            .get(&format!("/source/{sid}/color/r"))
            .and_then(ParamValue::as_f64),
        cue.values
            .get(&format!("/source/{sid}/color/g"))
            .and_then(ParamValue::as_f64),
        cue.values
            .get(&format!("/source/{sid}/color/b"))
            .and_then(ParamValue::as_f64),
    ) {
        return to_color32([r, g, b]);
    }
    if let Some(src) = project.source(sid) {
        match &src.kind {
            SourceKind::Generator { color, .. }
            | SourceKind::Solid { color }
            | SourceKind::Room { color, .. } => {
                return to_color32([
                    f64::from(color[0]),
                    f64::from(color[1]),
                    f64::from(color[2]),
                ]);
            }
            SourceKind::TestPattern { .. } => return Color32::from_rgb(130, 195, 255),
            SourceKind::Video { .. } | SourceKind::Image { .. } | SourceKind::Sequence { .. } => {
                return Color32::from_rgb(240, 180, 95);
            }
            _ => {}
        }
    }
    cue_lightbar_color(cue).unwrap_or(crate::theme::SIGNAL)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::ui_tests::app;
    use crate::editor::LumapApp;
    use egui_kittest::kittest::{NodeT as _, Queryable};
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;

    fn settle(h: &mut Harness<'static, LumapApp>) {
        h.run_steps(4);
    }

    fn click(h: &mut Harness<'static, LumapApp>, label: &str) {
        h.get_by_label(label).scroll_to_me();
        settle(h);
        h.get_by_label(label).click();
        settle(h);
    }

    fn perform_harness(editor: Editor) -> Harness<'static, LumapApp> {
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(|ui, a: &mut LumapApp| a.frame(ui), app(editor));
        crate::theme::apply(&h.ctx);
        settle(&mut h);
        click(&mut h, "Perform");
        h
    }

    #[test]
    fn plain_english_transition_and_timing_labels_match_presets() {
        assert_eq!(transition_label(0.0), "Snap on the beat");
        assert_eq!(transition_label(0.15), "Flash blackout");
        assert_eq!(transition_label(1.0), "Smooth fade (1 s)");
        assert_eq!(transition_label(3.0), "Slow melt (3 s)");
        assert_eq!(transition_label(5.0), "Smooth fade (5.0 s)");

        let mut e = Editor::new(demo_project(), None);
        e.store_moment();
        assert_eq!(timing_label(&e, 0, None), "Wait for my click");
        assert!(e.set_cue_stay_seconds(0, 10.0));
        assert_eq!(timing_label(&e, 0, Some(0.0)), "Stay for 10 s");
    }

    #[test]
    fn storyboard_starter_captures_moments_presets_remixes_and_switches_views() {
        let mut h = perform_harness(Editor::new(demo_project(), None));
        assert!(h.query_by_label("Storyboard").is_some());
        assert!(h.query_by_label("Cue list").is_some());
        assert!(h.query_by_label("Start your show in 3 steps").is_some());

        click(&mut h, "Preview in Practice Wall");
        assert!(h.state().wall_sim.open);
        h.state_mut().wall_sim.open = false;
        settle(&mut h);

        click(&mut h, SAVE_MOMENT_CTA);
        assert_eq!(h.state().editor.project.cues.len(), 1);
        assert_eq!(h.state().editor.project.cues[0].name, "Moment 1");
        assert!(h.query_by_label("Room preview for Moment 1").is_some());
        assert!(h.query_by_label("Start your show in 3 steps").is_some());

        click(&mut h, SAVE_MOMENT_CTA);
        assert_eq!(h.state().editor.project.cues.len(), 2);
        assert!(h.query_by_label("Start your show in 3 steps").is_none());

        let before = h.state().editor.project.cues[0].values.clone();
        click(&mut h, "Remix look for Moment 1");
        assert_ne!(h.state().editor.project.cues[0].values, before);

        click(&mut h, "Timing for Moment 1: Wait for my click");
        click(&mut h, "Stay for 10 s");
        assert!(h
            .query_by_label("Timing for Moment 1: Stay for 10 s")
            .is_some());

        click(&mut h, "Transition for Moment 1: Smooth fade (1 s)");
        click(&mut h, "Snap on the beat");
        assert!(
            h.state().editor.project.cues[0].fade_seconds.abs() < 1e-9,
            "transition preset sets fade"
        );

        click(&mut h, "Duplicate Moment 1");
        assert_eq!(h.state().editor.project.cues.len(), 3);
        click(&mut h, "Delete Moment 1 copy");
        assert_eq!(h.state().editor.project.cues.len(), 2);

        click(&mut h, "Cue list");
        assert!(h.query_by_label("Running order").is_some());
        click(&mut h, "Storyboard");
        assert!(h.query_by_label(SAVE_MOMENT_CTA).is_some());
    }

    #[test]
    fn storyboard_tucks_hits_behind_beat_flashes_badge() {
        let mut editor = Editor::new(demo_project(), None);
        editor.make_show(60.0);
        let mut h = perform_harness(editor);
        assert!(h.query_by_label("GO Hit").is_none());
        let first_badge = h
            .query_all_by_label_contains("Beat flashes for ")
            .next()
            .unwrap()
            .accesskit_node()
            .label()
            .unwrap()
            .clone();
        assert!(first_badge.ends_with(": On"), "{first_badge}");
        click(&mut h, &first_badge);
        let off_label = first_badge.replace(": On", ": Off");
        assert!(h.query_by_label(&off_label).is_some());
    }

    #[test]
    fn storyboard_capture_shot_when_requested() {
        let Some(out) = std::env::var_os("LUMAP_STORYBOARD_SHOT") else {
            return;
        };
        let mut editor = Editor::new(demo_project(), None);
        editor.store_moment();
        editor.remix_cue(0);
        editor.store_moment();
        editor.remix_cue(1);
        editor.remix_cue(1);
        editor.store_moment();
        editor.rename_cue(0, "Verse - Warm gold");
        editor.rename_cue(1, "Chorus - Ocean cyan");
        editor.rename_cue(2, "Bridge - Sunset coral");
        editor.set_cue_stay_seconds(0, 10.0);
        editor.set_cue_fade(1, 0.0);
        editor.cue_go(0, 0.0);

        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
            .build_ui_state(|ui, a: &mut LumapApp| a.frame(ui), app(editor));
        crate::theme::apply(&h.ctx);
        settle(&mut h);
        click(&mut h, "Perform");
        h.state_mut().wall_sim.open = true;
        settle(&mut h);
        let img = h.render().unwrap();
        let path = std::path::PathBuf::from(out);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        img.save(path).unwrap();
    }
}
