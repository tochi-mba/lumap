//! Unified 24-hour interactive Day Strip for the Ambient workspace.
//!
//! Displays the entire day on one horizontal band: sun & day parts, timed ambient pieces with
//! draggable edges, Evening wind-down ramp, Focus / Quiet Hours, piece chime quiet windows,
//! timed automation pins, the "Now" cursor, and a draggable/keyboard-navigable preview marker.

use super::super::super::Editor;
use crate::theme;
use eframe::egui::{self, Color32, Key, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumap_core::focus::read_focus_config;
use lumap_core::piece_audio::PieceAudioPreset;
use lumap_core::project::{Hours, Piece};
use lumap_core::rules::{Rule, RuleCondition, RuleTrigger};
use lumap_core::sun::{format_hour, part_hours, SunLocation, SunSchedule, SunTimes};

const STRIP_MIN_W: f32 = 460.0;
const BAND_H: f32 = 104.0;
const HIT_MIN: f32 = 18.0;

/// Renders the 24-hour Day Strip, preview toggle, and day-parts/solar schedule row.
pub fn strip(ui: &mut egui::Ui, editor: &mut Editor) {
    let today_sun = editor.today_sun();
    let ambient = editor.project.ambient.clone();

    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        header_row(ui, editor, today_sun);
        ui.add_space(4.0);
        sun_schedule_controls(ui, editor, &ambient, today_sun);
        ui.add_space(4.0);
        timeline_band(ui, editor, &ambient, today_sun);
    });
}

fn header_row(ui: &mut egui::Ui, editor: &mut Editor, today_sun: Option<SunTimes>) {
    let now_hour = editor.local_hour();
    let shown_hour = editor.preview_hour.unwrap_or(now_hour);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Day strip").strong());
        let time_note = if editor.preview_hour.is_some() {
            format!("Preview {}", format_hour(shown_hour))
        } else {
            format!("Now {}", format_hour(now_hour))
        };
        ui.label(RichText::new(time_note).weak().small());

        let mut preview = editor.preview_hour.is_some();
        if ui
            .checkbox(&mut preview, "Preview an hour")
            .on_hover_text(
                "See the scene at another hour in the picture here. The wall, the automations and \
                 the room lamp keep the real time.",
            )
            .changed()
        {
            editor.preview_hour = preview.then_some(12.0);
        }
        if editor.preview_hour.is_some() {
            ui.weak("Only on this screen");
        }
        if let Some(sun) = today_sun {
            ui.label(
                RichText::new(format!(
                    "Sun {} -- {}",
                    format_hour(sun.sunrise),
                    format_hour(sun.sunset)
                ))
                .weak()
                .small(),
            );
        }
    });
}

fn sun_schedule_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    a: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) {
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Day parts");
        let mut schedule = a.sun_schedule;
        egui::ComboBox::from_id_salt("lumap-ambient-sun-schedule")
            .selected_text(schedule.label())
            .width(130.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut schedule,
                    SunSchedule::Fixed,
                    SunSchedule::Fixed.label(),
                );
                ui.selectable_value(
                    &mut schedule,
                    SunSchedule::Solar,
                    SunSchedule::Solar.label(),
                );
            })
            .response
            .labelled_by(lbl.id)
            .on_hover_text(
                "Fixed hours always switch at 5:00/18:00/20:00. Follow real sun moves Dawn, \
                 Golden hour, Dusk, and Night with today's local sunrise and sunset.",
            );
        if schedule != a.sun_schedule {
            editor.ambient_settings(|amb| {
                amb.sun_schedule = schedule;
                if schedule == SunSchedule::Solar && amb.location.is_none() {
                    let off = lumap_sources::live_input::localtime::utc_offset();
                    amb.location = Some(SunLocation::from_utc_offset(off));
                }
            });
        }
    });
    if a.sun_schedule != SunSchedule::Solar {
        return;
    }
    solar_location_row(ui, editor, a, today_sun);
}

fn solar_location_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    a: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) {
    let off = lumap_sources::live_input::localtime::utc_offset();
    let mut loc = a
        .location
        .unwrap_or_else(|| SunLocation::from_utc_offset(off));
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let lat_lbl = ui.label("Lat");
        changed |= ui
            .add(
                egui::DragValue::new(&mut loc.latitude)
                    .range(-90.0..=90.0)
                    .speed(0.1)
                    .fixed_decimals(2)
                    .suffix(" deg"),
            )
            .labelled_by(lat_lbl.id)
            .changed();
        let lon_lbl = ui.label("Lon");
        changed |= ui
            .add(
                egui::DragValue::new(&mut loc.longitude)
                    .range(-180.0..=180.0)
                    .speed(0.1)
                    .fixed_decimals(2)
                    .suffix(" deg"),
            )
            .labelled_by(lon_lbl.id)
            .changed();
        if ui
            .small_button("Guess from timezone")
            .on_hover_text(
                "Sets a mid-latitude longitude estimate from this computer's UTC offset.",
            )
            .clicked()
        {
            loc = SunLocation::from_utc_offset(off);
            changed = true;
        }
    });
    if changed {
        editor.ambient_settings(|amb| amb.location = Some(loc));
    }
    if let Some(sun) = today_sun {
        let parts = a.effective_day_parts(Some(sun));
        if let (Some(golden), Some(dusk)) =
            (part_hours(&parts, "golden"), part_hours(&parts, "dusk"))
        {
            ui.label(
                RichText::new(format!(
                    "Today's sun: sunrise {} -- golden {}-{} -- sunset {} (dusk until {})",
                    format_hour(sun.sunrise),
                    format_hour(golden.from),
                    format_hour(golden.until),
                    format_hour(sun.sunset),
                    format_hour(dusk.until),
                ))
                .weak()
                .small(),
            );
        }
    } else {
        ui.label(
            RichText::new(
                "Midnight sun or polar night today -- falling back to fixed clock hours.",
            )
            .weak()
            .small(),
        );
    }
}

fn timeline_band(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    ambient: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) {
    let avail = ui.available_width();
    let band_w = avail.max(STRIP_MIN_W);
    egui::ScrollArea::horizontal()
        .id_salt("lumap-day-strip-scroll")
        .show(ui, |ui| {
            let (rect, bg_resp) = ui.allocate_exact_size(Vec2::new(band_w, BAND_H), Sense::click());
            if bg_resp.clicked() {
                if let Some(pos) = bg_resp.interact_pointer_pos() {
                    editor.preview_hour = Some(x_to_hour(pos.x, rect));
                }
            }
            paint_day_parts_and_ruler(ui, rect, ambient, today_sun);
            draw_sun_pins(ui, editor, rect, ambient, today_sun);
            draw_pieces_track(ui, editor, rect, ambient, today_sun);
            draw_windows_track(ui, editor, rect, ambient);
            draw_automation_pins(ui, editor, rect, ambient, today_sun);
            draw_now_and_marker(ui, editor, rect);
        });
}

fn hour_to_x(hour: f64, rect: Rect) -> f32 {
    let t = (hour.rem_euclid(24.0) / 24.0) as f32;
    rect.left() + t * rect.width()
}

fn x_to_hour(x: f32, rect: Rect) -> f64 {
    let frac = f64::from(((x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 0.999));
    (frac * 24.0 * 4.0).round() / 4.0
}

fn part_color(name: &str) -> Color32 {
    match name {
        "dawn" => Color32::from_rgb(68, 56, 86),
        "morning" => Color32::from_rgb(76, 84, 72),
        "midday" => Color32::from_rgb(72, 92, 108),
        "afternoon" => Color32::from_rgb(84, 92, 86),
        "golden" => Color32::from_rgb(108, 78, 48),
        "dusk" => Color32::from_rgb(86, 56, 72),
        "evening" => Color32::from_rgb(52, 48, 78),
        _ => Color32::from_rgb(28, 30, 44),
    }
}

fn paint_spans(
    painter: &egui::Painter,
    rect: Rect,
    y_min: f32,
    y_max: f32,
    from: f64,
    until: f64,
    fill: Color32,
    stroke: Stroke,
) {
    let f = from.rem_euclid(24.0);
    let u = until.rem_euclid(24.0);
    let draw_seg = |a: f64, b: f64| {
        let x0 = hour_to_x(a, rect);
        let x1 = if (b - 24.0).abs() < 1e-6 {
            rect.right()
        } else {
            hour_to_x(b, rect)
        };
        if x1 > x0 + 0.5 {
            let r = Rect::from_min_max(Pos2::new(x0, y_min), Pos2::new(x1, y_max));
            painter.rect(r, 2.0, fill, stroke, egui::StrokeKind::Inside);
        }
    };
    if (f - u).abs() < 1e-6 {
        draw_seg(0.0, 24.0);
    } else if f < u {
        draw_seg(f, u);
    } else {
        draw_seg(f, 24.0);
        draw_seg(0.0, u);
    }
}

fn paint_day_parts_and_ruler(
    ui: &mut egui::Ui,
    rect: Rect,
    ambient: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) {
    let painter = ui.painter();
    painter.rect(
        rect,
        6.0,
        theme::INK,
        Stroke::new(1.0, theme::LINE),
        egui::StrokeKind::Inside,
    );
    let parts = ambient.effective_day_parts(today_sun);
    let sun_y0 = rect.top() + 18.0;
    let sun_y1 = rect.top() + 34.0;
    for p in parts {
        paint_spans(
            painter,
            rect,
            sun_y0,
            sun_y1,
            p.hours.from,
            p.hours.until,
            part_color(p.name),
            Stroke::NONE,
        );
    }
    for h in [0, 4, 8, 12, 16, 20, 24] {
        let x = if h == 24 {
            rect.right() - 2.0
        } else {
            hour_to_x(f64::from(h), rect)
        };
        painter.line_segment(
            [Pos2::new(x, rect.top() + 14.0), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0, theme::LINE.linear_multiply(0.55)),
        );
        let align = if h == 24 {
            egui::Align2::RIGHT_TOP
        } else if h == 0 {
            egui::Align2::LEFT_TOP
        } else {
            egui::Align2::CENTER_TOP
        };
        painter.text(
            Pos2::new(x, rect.top() + 2.0),
            align,
            format!("{h:02}"),
            egui::FontId::proportional(10.0),
            theme::MUTED,
        );
    }
}

fn draw_sun_pins(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    rect: Rect,
    ambient: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) {
    let parts = ambient.effective_day_parts(today_sun);
    let sr = today_sun
        .map(|s| s.sunrise)
        .or_else(|| part_hours(&parts, "morning").map(|h| h.from))
        .unwrap_or(7.0);
    let ss = today_sun
        .map(|s| s.sunset)
        .or_else(|| part_hours(&parts, "dusk").map(|h| h.from))
        .unwrap_or(18.0);
    let y = rect.top() + 26.0;
    for (label, hour, color, tip) in [
        (
            format!("Sunrise {}", format_hour(sr)),
            sr,
            Color32::from_rgb(235, 185, 95),
            "Sunrise -- click to preview this hour.",
        ),
        (
            format!("Sunset {}", format_hour(ss)),
            ss,
            Color32::from_rgb(225, 125, 85),
            "Sunset -- click to preview this hour.",
        ),
    ] {
        let x = hour_to_x(hour, rect);
        let hit = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(HIT_MIN));
        let r = ui
            .interact(hit, ui.scope_id().with(&label), Sense::click())
            .on_hover_text(format!("{label}: {tip}"));
        let name = label.clone();
        r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        ui.painter().circle_filled(Pos2::new(x, y), 4.0, color);
        if r.clicked() {
            editor.preview_hour = Some(hour);
        }
    }
}

fn draw_pieces_track(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    rect: Rect,
    ambient: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) {
    let parts = ambient.effective_day_parts(today_sun);
    let solar_opt = (ambient.sun_schedule == SunSchedule::Solar).then_some(&parts);
    let y0 = rect.top() + 40.0;
    let y1 = rect.top() + 58.0;
    let timed: Vec<&Piece> = ambient
        .pieces
        .iter()
        .filter(|p| p.hours.is_some())
        .collect();
    if timed.is_empty() && !ambient.pieces.is_empty() {
        paint_spans(
            ui.painter(),
            rect,
            y0,
            y1,
            0.0,
            24.0,
            theme::SIGNAL.linear_multiply(0.35),
            Stroke::new(1.0, theme::SIGNAL.linear_multiply(0.7)),
        );
    }
    let mut edge_edit: Option<(String, Hours, bool)> = None;
    for piece in timed {
        for (span_idx, raw) in piece.spans().into_iter().enumerate() {
            if let Some(edit) =
                draw_piece_span(ui, editor, rect, (y0, y1), piece, span_idx, raw, solar_opt)
            {
                edge_edit = Some(edit);
            }
        }
    }
    if let Some((pid, hours, commit)) = edge_edit {
        editor.edit_ambient_live(commit, |p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|pc| pc.id == pid) {
                piece.hours = Some(hours);
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_piece_span(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    rect: Rect,
    (y0, y1): (f32, f32),
    piece: &Piece,
    span_idx: usize,
    raw: Hours,
    solar_opt: Option<&[lumap_core::project::DayPart; 8]>,
) -> Option<(String, Hours, bool)> {
    let eff = lumap_core::sun::resolve_hours(raw, solar_opt);
    let selected = editor.ambient_selected.as_deref() == Some(piece.id.as_str());
    let fill = if selected {
        theme::SIGNAL.linear_multiply(0.65)
    } else {
        theme::INFO.linear_multiply(0.45)
    };
    paint_spans(
        ui.painter(),
        rect,
        y0,
        y1,
        eff.from,
        eff.until,
        fill,
        Stroke::new(1.0, theme::LINE),
    );
    let hit = span_primary_rect(rect, y0, y1, eff.from, eff.until);
    let bar_r = ui
        .interact(
            hit,
            ui.scope_id().with(("piece-bar", &piece.id, span_idx)),
            Sense::click(),
        )
        .on_hover_text(format!(
            "{} ({}): {} - {}. Click to select and preview.",
            piece.id,
            piece.surface,
            format_hour(eff.from),
            format_hour(eff.until)
        ));
    let b_name = format!(
        "Piece {} ({}-{})",
        piece.id,
        format_hour(eff.from),
        format_hour(eff.until)
    );
    bar_r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &b_name));
    if bar_r.clicked() {
        editor.ambient_selected = Some(piece.id.clone());
        editor.preview_hour = Some(eff.from);
    }
    let mid_y = (y0 + y1) * 0.5;
    if let Some((next_h, commit)) = piece_edge_handle(
        ui,
        rect,
        mid_y,
        (&piece.id, span_idx, "start"),
        eff.from,
        eff,
    ) {
        return Some((
            piece.id.clone(),
            Hours {
                from: next_h,
                until: eff.until,
            },
            commit,
        ));
    }
    if let Some((next_h, commit)) = piece_edge_handle(
        ui,
        rect,
        mid_y,
        (&piece.id, span_idx, "end"),
        eff.until,
        eff,
    ) {
        return Some((
            piece.id.clone(),
            Hours {
                from: eff.from,
                until: next_h,
            },
            commit,
        ));
    }
    None
}

fn span_primary_rect(rect: Rect, y0: f32, y1: f32, from: f64, until: f64) -> Rect {
    let x0 = hour_to_x(from, rect);
    let x1 = if from < until {
        hour_to_x(until, rect)
    } else {
        rect.right()
    };
    let w = (x1 - x0).max(HIT_MIN);
    Rect::from_min_max(
        Pos2::new(x0, y0),
        Pos2::new((x0 + w).min(rect.right()), y1.max(y0 + HIT_MIN)),
    )
}

fn piece_edge_handle(
    ui: &mut egui::Ui,
    rect: Rect,
    y: f32,
    (piece_id, span_idx, side): (&str, usize, &str),
    hour: f64,
    _span: Hours,
) -> Option<(f64, bool)> {
    let x = hour_to_x(hour, rect).clamp(rect.left() + 4.0, rect.right() - 4.0);
    let hit = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(HIT_MIN));
    let r = ui
        .interact(
            hit,
            ui.scope_id().with(("piece-edge", piece_id, span_idx, side)),
            Sense::drag(),
        )
        .on_hover_text(format!(
            "Drag to adjust {piece_id} {side} hour ({})",
            format_hour(hour)
        ));
    let name = format!("Piece {piece_id} {side} edge");
    r.widget_info(move || egui::WidgetInfo::slider(true, hour, &name));
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(x, y), Vec2::new(4.0, 14.0)),
        1.0,
        theme::SIGNAL,
    );
    if r.dragged() {
        let next = r.interact_pointer_pos().map(|p| x_to_hour(p.x, rect))?;
        return Some((next, false));
    }
    if r.drag_stopped() {
        return Some((hour, true));
    }
    None
}

fn draw_windows_track(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    rect: Rect,
    ambient: &lumap_core::project::Ambient,
) {
    let y0 = rect.top() + 62.0;
    let y1 = rect.top() + 80.0;
    let night = editor.project.night_mode.sanitised();
    if night.schedule_enabled || night.enabled {
        let ramp_h = f64::from(night.ramp_minutes) / 60.0;
        let start = f64::from(night.start_hour);
        let end = f64::from(night.end_hour);
        paint_spans(
            ui.painter(),
            rect,
            y0,
            y1,
            (start - ramp_h).rem_euclid(24.0),
            start,
            Color32::from_rgba_unmultiplied(235, 160, 75, 85),
            Stroke::NONE,
        );
        paint_spans(
            ui.painter(),
            rect,
            y0,
            y1,
            start,
            end,
            Color32::from_rgba_unmultiplied(215, 130, 55, 140),
            Stroke::new(1.0, theme::WARNING.linear_multiply(0.8)),
        );
        let wake_edge_x = hour_to_x(end, rect).clamp(rect.left() + 4.0, rect.right() - 4.0);
        let wake_cx = if wake_edge_x + HIT_MIN + 4.0 <= rect.right() {
            wake_edge_x + HIT_MIN + 4.0
        } else {
            wake_edge_x - HIT_MIN - 4.0
        };
        let wake_hit =
            Rect::from_center_size(Pos2::new(wake_cx, (y0 + y1) * 0.5), Vec2::splat(HIT_MIN));
        let wr = ui
            .interact(
                wake_hit,
                ui.scope_id().with("sunrise-wake-last-light"),
                Sense::click(),
            )
            .on_hover_text(format!(
                "Sunrise Wake (Last Light) at {} -- Evening wind-down clears back to daytime.",
                format_hour(end)
            ));
        wr.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Sunrise Wake (Last Light)")
        });
        if wr.clicked() {
            editor.preview_hour = Some(end);
        }
        draw_night_edges(ui, editor, rect, (y0 + y1) * 0.5, start, end);
    }

    let focus = read_focus_config(&editor.project);
    if focus.enabled {
        let f_rect = Rect::from_min_max(
            Pos2::new(rect.left(), y1 - 4.0),
            Pos2::new(rect.right(), y1),
        );
        ui.painter()
            .rect_filled(f_rect, 1.0, theme::INFO.linear_multiply(0.75));
    }

    draw_chime_windows(ui, editor, rect, ambient, y0, y1);
}

fn draw_night_edges(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    rect: Rect,
    y: f32,
    start: f64,
    end: f64,
) {
    for (is_start, hour, label) in [
        (true, start, "Wind-down start edge"),
        (false, end, "Wind-down end edge"),
    ] {
        let x = hour_to_x(hour, rect).clamp(rect.left() + 4.0, rect.right() - 4.0);
        let hit = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(HIT_MIN));
        let r = ui
            .interact(hit, ui.scope_id().with(label), Sense::drag())
            .on_hover_text(format!(
                "{label}: {} (drag to shift hour)",
                format_hour(hour)
            ));
        r.widget_info(move || egui::WidgetInfo::slider(true, hour, label));
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(x, y), Vec2::new(4.0, 12.0)),
            1.0,
            theme::WARNING,
        );
        if r.dragged() {
            if let Some(pos) = r.interact_pointer_pos() {
                let h = (x_to_hour(pos.x, rect).round() as u8).min(23);
                editor.edit_night_mode_live(false, |c| {
                    if is_start {
                        c.start_hour = h;
                    } else {
                        c.end_hour = h;
                    }
                });
            }
        } else if r.drag_stopped() {
            editor.commit();
            editor.keep_room_ambient();
        }
    }
}

fn draw_chime_windows(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    rect: Rect,
    ambient: &lumap_core::project::Ambient,
    y0: f32,
    _y1: f32,
) {
    for piece in &ambient.pieces {
        let audio = &piece.audio;
        if !audio.enabled || audio.preset == PieceAudioPreset::Silent {
            continue;
        }
        let qw = audio.quiet_window.sanitised();
        if qw.enabled {
            paint_spans(
                ui.painter(),
                rect,
                y0,
                y0 + 6.0,
                f64::from(qw.start_hour),
                f64::from(qw.end_hour),
                Color32::from_rgba_unmultiplied(110, 195, 175, 110),
                Stroke::NONE,
            );
            let cx = hour_to_x(f64::from(qw.start_hour), rect);
            let hit = Rect::from_center_size(Pos2::new(cx, y0 + 3.0), Vec2::splat(HIT_MIN));
            let r = ui
                .interact(hit, ui.scope_id().with(("chime-quiet", &piece.id)), Sense::click())
                .on_hover_text(format!(
                    "Hourly chimes ({}): active {}:00 - {}:00 (quiet outside). Click to select piece.",
                    piece.id, qw.start_hour, qw.end_hour
                ));
            let name = format!("Chime quiet window ({})", piece.id);
            r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            if r.clicked() {
                editor.ambient_selected = Some(piece.id.clone());
            }
        }
        for h in 0..24u8 {
            if qw.allows_hour(f64::from(h)) {
                let x = hour_to_x(f64::from(h), rect);
                ui.painter().circle_filled(
                    Pos2::new(x, y0 + 3.0),
                    1.5,
                    Color32::from_rgb(130, 210, 190),
                );
            }
        }
    }
}

fn rule_pin_hour(
    rule: &Rule,
    ambient: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) -> Option<(f64, bool)> {
    let parts = ambient.effective_day_parts(today_sun);
    match &rule.trigger {
        RuleTrigger::Schedule { hour, minute, .. } => {
            Some((f64::from(*hour) + f64::from(*minute) / 60.0, true))
        }
        RuleTrigger::SunEvent { event } => {
            let sr = today_sun
                .map(|s| s.sunrise)
                .or_else(|| part_hours(&parts, "morning").map(|h| h.from))
                .unwrap_or(7.0);
            let ss = today_sun
                .map(|s| s.sunset)
                .or_else(|| part_hours(&parts, "dusk").map(|h| h.from))
                .unwrap_or(18.0);
            let h = if event.trim().eq_ignore_ascii_case("sunrise") {
                sr
            } else {
                ss
            };
            Some((h, false))
        }
        RuleTrigger::DayPart { part } => parts
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(part.trim()))
            .map(|p| (p.hours.from, false)),
        _ => rule.conditions.iter().find_map(|c| match c {
            RuleCondition::TimeBetween { start_hour, .. } => Some((f64::from(*start_hour), false)),
            _ => None,
        }),
    }
}

fn draw_automation_pins(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    rect: Rect,
    ambient: &lumap_core::project::Ambient,
    today_sun: Option<SunTimes>,
) {
    let y = rect.bottom() - 12.0;
    let rules = editor.project.rules.clone();
    let mut updated_rule: Option<Rule> = None;
    for rule in &rules {
        let Some((hour, draggable)) = rule_pin_hour(rule, ambient, today_sun) else {
            continue;
        };
        let x = hour_to_x(hour, rect).clamp(rect.left() + 8.0, rect.right() - 8.0);
        let hit = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(HIT_MIN));
        let sense = if draggable {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let cu = if rule.should_catch_up() {
            "Catch-up on start/wake: on"
        } else {
            "Catch-up on start/wake: off"
        };
        let acts: Vec<String> = rule
            .actions
            .iter()
            .map(lumap_core::rules::RuleAction::summary)
            .collect();
        let tip = format!(
            "{} at {} -- {} ({}; {cu}). Click to preview.",
            rule.name,
            format_hour(hour),
            acts.join(", "),
            rule.end_summary()
        );
        let r = ui
            .interact(hit, ui.scope_id().with(("rule-pin", &rule.id)), sense)
            .on_hover_text(tip);
        let pin_name = format!("Automation pin: {} ({})", rule.name, rule.id);
        r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, true, &pin_name));
        let dot_color = if rule.enabled {
            theme::SIGNAL
        } else {
            theme::MUTED
        };
        ui.painter().circle_filled(Pos2::new(x, y), 4.5, dot_color);
        if r.clicked() {
            editor.preview_hour = Some(hour);
        }
        if draggable && r.dragged() {
            if let Some(pos) = r.interact_pointer_pos() {
                let h = x_to_hour(pos.x, rect);
                let total_min = ((h * 60.0).round() as u32).min(23 * 60 + 55);
                let mut next = rule.clone();
                if let RuleTrigger::Schedule { hour, minute, .. } = &mut next.trigger {
                    *hour = (total_min / 60) as u8;
                    *minute = (total_min % 60) as u8;
                }
                updated_rule = Some(next);
            }
        }
    }
    if let Some(rule) = updated_rule {
        editor.replace_rule(rule);
    }
}

fn draw_now_and_marker(ui: &mut egui::Ui, editor: &mut Editor, rect: Rect) {
    let now_hour = editor.local_hour();
    let now_x = hour_to_x(now_hour, rect);
    ui.painter().line_segment(
        [
            Pos2::new(now_x, rect.top() + 14.0),
            Pos2::new(now_x, rect.bottom()),
        ],
        Stroke::new(1.5, theme::LIVE.linear_multiply(0.8)),
    );

    let marker_hour = editor.preview_hour.unwrap_or(now_hour);
    let mx = hour_to_x(marker_hour, rect).clamp(rect.left() + 6.0, rect.right() - 6.0);
    let hit = Rect::from_center_size(Pos2::new(mx, rect.center().y), Vec2::new(20.0, 28.0));
    let r = ui
        .interact(
            hit,
            ui.scope_id().with("day-strip-marker"),
            Sense::click_and_drag(),
        )
        .on_hover_text(format!(
            "Time marker ({}) -- drag or use Left/Right arrows to preview on this screen only.",
            format_hour(marker_hour)
        ));
    r.widget_info(move || egui::WidgetInfo::slider(true, marker_hour, "Day strip marker"));

    let color = if editor.preview_hour.is_some() {
        theme::WARNING
    } else {
        theme::SIGNAL
    };
    ui.painter().line_segment(
        [
            Pos2::new(mx, rect.top() + 14.0),
            Pos2::new(mx, rect.bottom()),
        ],
        Stroke::new(2.0, color),
    );
    ui.painter()
        .circle_filled(Pos2::new(mx, rect.top() + 16.0), 5.0, color);

    if r.dragged() {
        if let Some(pos) = r.interact_pointer_pos() {
            editor.preview_hour = Some(x_to_hour(pos.x, rect));
        }
    }
    if r.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                r.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    escape: true,
                    ..Default::default()
                },
            );
        });
        let mut step = None;
        ui.input(|i| {
            if i.key_pressed(Key::ArrowRight) {
                step = Some((marker_hour + 0.25).rem_euclid(24.0));
            } else if i.key_pressed(Key::ArrowLeft) {
                step = Some((marker_hour - 0.25).rem_euclid(24.0));
            } else if i.key_pressed(Key::Home) {
                step = Some(0.0);
            } else if i.key_pressed(Key::End) {
                step = Some(23.75);
            } else if i.key_pressed(Key::Escape) {
                editor.preview_hour = None;
            }
        });
        if let Some(next_h) = step {
            editor.preview_hour = Some(next_h);
        }
    } else if editor.preview_hour.is_some()
        && (r.lost_focus() || !ui.ctx().egui_wants_keyboard_input())
        && ui.input(|i| i.key_pressed(Key::Escape))
    {
        editor.preview_hour = None;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::ui_tests::app;
    use crate::editor::ui_tests::every_control_tests::{audit_screen, collect_controls};
    use crate::editor::LumapApp;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;
    use lumap_core::project::{day_part, demo_project};

    fn strip_harness(editor: Editor) -> Harness<'static, LumapApp> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 320.0))
            .build_ui_state(
                |ui, app: &mut LumapApp| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        strip(ui, &mut app.editor);
                    });
                },
                app(editor),
            );
        theme::apply(&h.ctx);
        h.run_steps(3);
        h
    }

    #[test]
    fn strip_names_every_pin_and_arrows_move_marker() {
        let mut ed = Editor::new(demo_project(), None);
        let surf = ed.project.surfaces[0].id.clone();
        let src = ed.project.sources[0].id.clone();
        let mut eve = Piece::new("eve-clock", &surf, &src);
        eve.hours = Some(day_part("evening").unwrap().hours);
        ed.project.ambient.pieces.push(eve);
        ed.add_starter_rule("sunset_evening");
        ed.add_starter_rule("friday_night_mix");
        ed.edit_night_mode("sched", |c| c.schedule_enabled = true);

        let mut h = strip_harness(ed);
        assert!(h.query_by_label("Day strip").is_some());
        assert!(h.query_by_label("Preview an hour").is_some());
        assert!(h
            .query_by_label("Automation pin: Sunset -> Evening scene (sunset_evening)")
            .is_some());
        assert!(h
            .query_by_label("Automation pin: Friday 9 pm -> Start mix (friday_night_mix)")
            .is_some());
        assert!(h.query_by_label("Day strip marker").is_some());

        // Focus marker and press ArrowRight / ArrowLeft.
        // The hour is held: the clock moves on between reading it and the press.
        let before = 10.0;
        h.state_mut().editor.preview_hour = Some(before);
        h.run_steps(1);
        h.get_by_label("Day strip marker").focus();
        h.run_steps(2);
        h.key_press(Key::ArrowRight);
        h.run_steps(2);
        let after = h.state().editor.preview_hour.unwrap();
        assert!((after - (before + 0.25)).abs() < 1e-6);
        h.key_press(Key::Escape);
        h.run_steps(2);
        assert_eq!(h.state().editor.preview_hour, None);

        let controls = collect_controls(&h);
        let issues = audit_screen("DayStrip", &controls, &[]);
        assert!(issues.is_empty(), "audit issues: {issues:?}");
    }
}
