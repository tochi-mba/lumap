//! Calendar and time picker popup for Countdown widget target dates.
//!
//! Reuses [`lumap_sources::widget::agenda`] and [`lumap_sources::widget::habit`] for all
//! calendar arithmetic so no date rules are duplicated here.

use super::clear_draft;
use crate::editor::panels::PanelState;
use eframe::egui;
use lumap_core::project::WidgetConfig;
use lumap_sources::widget::agenda::{civil_from_days, weekday};
use lumap_sources::widget::habit::{date_of, day_number, local_day};
use lumap_sources::widget::{countdown, WidgetTime};

/// Accessible label for the button that opens the calendar and time picker popup.
pub const PICK_DATE_LABEL: &str = "Pick a date";
/// Accessible label for stepping the calendar back one month.
pub const PREV_MONTH_LABEL: &str = "Previous month";
/// Accessible label for stepping the calendar forward one month.
pub const NEXT_MONTH_LABEL: &str = "Next month";
/// Accessible label for toggling whether the picked target includes `HH:MM`.
pub const INCLUDE_TIME_LABEL: &str = "Include time";
/// Accessible label for confirming the currently selected date and time.
pub const APPLY_DATE_LABEL: &str = "Apply date and time";

const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Persistent popup state for one Countdown widget's calendar and time picker.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PickerState {
    year: i64,
    month: u32,
    selected_day: i64,
    include_time: bool,
    hour: u32,
    minute: u32,
}

fn month_name(month: u32) -> &'static str {
    let idx = month.saturating_sub(1) as usize;
    MONTH_NAMES.get(idx).copied().unwrap_or("January")
}

/// Number of days in Gregorian `(year, month)`.
fn days_in_month(year: i64, month: u32) -> u32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 31,
    }
}

/// Moves `(year, month)` by `delta` months (`-1` or `+1`), rolling over the year cleanly.
fn shift_month(year: i64, month: u32, delta: i32) -> (i64, u32) {
    let total = year * 12 + i64::from(month.clamp(1, 12) - 1) + i64::from(delta);
    let next_year = total.div_euclid(12);
    let next_month = total.rem_euclid(12) as u32 + 1;
    (next_year, next_month)
}

/// Parses `target` into initial [`PickerState`], falling back to `today` when empty,
/// `"New Year"`, or not a valid date.
fn parse_picker_state(target: &str, today: i64) -> PickerState {
    let trimmed = target.trim();
    let (date_part, time_part) = match trimmed.split_once([' ', 'T']) {
        Some((d, t)) => (d.trim(), Some(t.trim())),
        None => (trimmed, None),
    };
    let (selected_day, valid_date) = match day_number(date_part) {
        Some(d) => (d, true),
        None => (today, false),
    };
    let (include_time, hour, minute) = match (valid_date, time_part) {
        (true, Some(t)) if !t.is_empty() => match t.split_once(':') {
            Some((h, m)) => match (h.parse::<u32>().ok(), m.parse::<u32>().ok()) {
                (Some(hh), Some(mm)) if hh < 24 && mm < 60 => (true, hh, mm),
                _ => (false, 18, 0),
            },
            None => (false, 18, 0),
        },
        _ => (false, 18, 0),
    };
    let (year, month, _) = civil_from_days(selected_day);
    PickerState {
        year,
        month,
        selected_day,
        include_time,
        hour,
        minute,
    }
}

/// Formats a picked day and optional clock time as `YYYY-MM-DD` or `YYYY-MM-DD HH:MM`.
fn format_target(day: i64, include_time: bool, hour: u32, minute: u32) -> String {
    let date = date_of(day);
    if include_time {
        format!("{date} {:02}:{:02}", hour.min(23), minute.min(59))
    } else {
        date
    }
}

fn day_of_month_start(year: i64, month: u32) -> Option<i64> {
    day_number(&format!("{year:04}-{month:02}-01"))
}

/// Renders the `"Pick a date"` menu button with quick presets, a keyboard-navigable calendar
/// grid, and clock time controls beside it.
pub(super) fn pick_date_button(
    ui: &mut egui::Ui,
    id: &str,
    draft_key: &str,
    next: &mut WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
) -> bool {
    let mut changed = false;
    let picker_id = ui.make_persistent_id(("widget-date-picker", id));
    let today = local_day(&WidgetTime::now(0.0, 0.0));
    let menu_res = ui.menu_button(PICK_DATE_LABEL, |ui| {
        ui.set_min_width(340.0);
        let mut picker = ui
            .data(|d| d.get_temp::<PickerState>(picker_id))
            .unwrap_or_else(|| parse_picker_state(&next.target_date, today));
        if render_quick_presets(ui, today, next, draft_key, &mut picker, state) {
            changed = true;
            *discrete = true;
            ui.data_mut(|d| d.insert_temp(picker_id, picker));
            ui.close();
            return;
        }
        ui.separator();
        let mut close = false;
        ui.horizontal(|ui| {
            if let Some(picked_day) = render_calendar(ui, &mut picker) {
                picker.selected_day = picked_day;
                next.target_date = format_target(
                    picker.selected_day,
                    picker.include_time,
                    picker.hour,
                    picker.minute,
                );
                clear_draft(&mut state.draft, draft_key);
                changed = true;
                *discrete = true;
                close = true;
            }
            ui.separator();
            if render_time_side(ui, &mut picker) {
                let candidate = format_target(
                    picker.selected_day,
                    picker.include_time,
                    picker.hour,
                    picker.minute,
                );
                if countdown(&candidate, 0, 0).is_some() {
                    next.target_date = candidate;
                    clear_draft(&mut state.draft, draft_key);
                    changed = true;
                    *discrete = true;
                    close = true;
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(picker_id, picker));
        if close {
            ui.close();
        }
    });
    // Reset displayed month and time to match the field each time the popup is closed.
    if menu_res.inner.is_none() {
        ui.data_mut(|d| d.remove::<PickerState>(picker_id));
    }
    changed
}

fn render_quick_presets(
    ui: &mut egui::Ui,
    today: i64,
    next: &mut WidgetConfig,
    draft_key: &str,
    picker: &mut PickerState,
    state: &mut PanelState,
) -> bool {
    let mut picked = false;
    ui.horizontal_wrapped(|ui| {
        let choices = [
            ("New Year".to_string(), "New Year".to_string()),
            ("Tomorrow".to_string(), date_of(today + 1)),
            ("+7 days".to_string(), date_of(today + 7)),
            ("+30 days".to_string(), date_of(today + 30)),
        ];
        for (label, value) in choices {
            if ui.small_button(&label).clicked() {
                next.target_date = value;
                *picker = parse_picker_state(&next.target_date, today);
                clear_draft(&mut state.draft, draft_key);
                picked = true;
            }
        }
    });
    picked
}

fn render_calendar(ui: &mut egui::Ui, picker: &mut PickerState) -> Option<i64> {
    let mut picked_day = None;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let prev = ui.small_button("<");
            prev.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, PREV_MONTH_LABEL)
            });
            if prev.on_hover_text(PREV_MONTH_LABEL).clicked() {
                let (y, m) = shift_month(picker.year, picker.month, -1);
                picker.year = y;
                picker.month = m;
            }
            let heading = format!("{} {:04}", month_name(picker.month), picker.year);
            ui.label(egui::RichText::new(&heading).strong())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &heading));
            let next_btn = ui.small_button(">");
            next_btn.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, NEXT_MONTH_LABEL)
            });
            if next_btn.on_hover_text(NEXT_MONTH_LABEL).clicked() {
                let (y, m) = shift_month(picker.year, picker.month, 1);
                picker.year = y;
                picker.month = m;
            }
        });
        ui.add_space(2.0);
        let Some(first_day) = day_of_month_start(picker.year, picker.month) else {
            return;
        };
        let lead = weekday(first_day).clamp(0, 6) as usize;
        let count = days_in_month(picker.year, picker.month);
        egui::Grid::new("widget-calendar-grid")
            .spacing([2.0, 2.0])
            .min_col_width(24.0)
            .show(ui, |ui| {
                for name in WEEKDAYS {
                    ui.label(egui::RichText::new(name).weak().small());
                }
                ui.end_row();
                for _ in 0..lead {
                    ui.label("");
                }
                for dom in 1..=count {
                    let day = first_day + i64::from(dom - 1);
                    let iso = date_of(day);
                    let selected = day == picker.selected_day;
                    let text = if selected {
                        egui::RichText::new(format!("{dom}"))
                            .strong()
                            .color(crate::theme::INK)
                    } else {
                        egui::RichText::new(format!("{dom}"))
                    };
                    let mut btn = egui::Button::new(text).min_size(egui::vec2(24.0, 22.0));
                    if selected {
                        btn = btn
                            .fill(crate::theme::SIGNAL)
                            .stroke(egui::Stroke::new(1.5, crate::theme::TEXT));
                    }
                    let resp = ui.add(btn);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &iso));
                    if resp.on_hover_text(&iso).clicked() {
                        picked_day = Some(day);
                    }
                    if (lead + dom as usize).is_multiple_of(7) {
                        ui.end_row();
                    }
                }
            });
    });
    picked_day
}

fn render_time_side(ui: &mut egui::Ui, picker: &mut PickerState) -> bool {
    let mut apply = false;
    ui.vertical(|ui| {
        ui.label(egui::RichText::new("Time").strong().small());
        ui.checkbox(&mut picker.include_time, INCLUDE_TIME_LABEL);
        ui.add_enabled_ui(picker.include_time, |ui| {
            ui.horizontal(|ui| {
                let h_lbl = ui.label("Hour");
                let h = ui
                    .add(
                        egui::DragValue::new(&mut picker.hour)
                            .range(0..=23)
                            .speed(1),
                    )
                    .on_disabled_hover_text("Tick Include time first.");
                h.labelled_by(h_lbl.id);
            });
            ui.horizontal(|ui| {
                let m_lbl = ui.label("Minute");
                let m = ui
                    .add(
                        egui::DragValue::new(&mut picker.minute)
                            .range(0..=59)
                            .speed(1),
                    )
                    .on_disabled_hover_text("Tick Include time first.");
                m.labelled_by(m_lbl.id);
            });
        });
        ui.add_space(4.0);
        let preview = format_target(
            picker.selected_day,
            picker.include_time,
            picker.hour,
            picker.minute,
        );
        ui.label(egui::RichText::new(&preview).weak().small());
        if ui.button(APPLY_DATE_LABEL).clicked() {
            apply = true;
        }
    });
    apply
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn month_shift_and_leap_years_match_gregorian_calendar() {
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2027, 1, -1), (2026, 12));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2027, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2027, 4), 30);
    }

    #[test]
    fn picker_state_parses_dates_times_and_falls_back_cleanly() {
        let today = day_number("2026-12-29").unwrap();
        let with_time = parse_picker_state("2027-06-19 18:30", today);
        assert_eq!((with_time.year, with_time.month), (2027, 6));
        assert_eq!(date_of(with_time.selected_day), "2027-06-19");
        assert!(with_time.include_time);
        assert_eq!((with_time.hour, with_time.minute), (18, 30));
        let formatted = format_target(
            with_time.selected_day,
            with_time.include_time,
            with_time.hour,
            with_time.minute,
        );
        assert_eq!(formatted, "2027-06-19 18:30");
        assert!(countdown(&formatted, 0, 0).is_some());

        let date_only = parse_picker_state("2027-01-01", today);
        assert!(!date_only.include_time);
        assert_eq!(
            format_target(date_only.selected_day, false, 9, 5),
            "2027-01-01"
        );

        let fallback = parse_picker_state("not-a-date", today);
        assert_eq!(fallback.selected_day, today);
        assert!(!fallback.include_time);
    }
}
