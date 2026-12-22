//! The settings card of Last Light: what it will do tonight, in words with real times and in
//! six small pictures. The pictures are drawn here and nowhere else, so looking at the night
//! never lights the wall. There only while the show has a Last Light.

use super::super::super::Editor;
use super::super::{finish_drag, param_slider};
use eframe::egui::{self, RichText};
use lumap_core::last_light::{Bedtime, LastLightConfig, LastLightPhase, LastLightScan, NightPlan};
use lumap_core::last_light::{MAX_NIGHT_GLOW_PCT, MAX_TAKES_MINUTES, MIN_TAKES_MINUTES};
use lumap_core::params::ParamValue;
use lumap_core::sun::{format_hour, sun_times, SunLocation, SunTimes};
use lumap_sources::last_light_src::is_last_light_source;
use lumap_sources::live_input::localtime;
use lumap_sources::{shown_aspect, size_at_aspect};
use std::sync::Arc;

const LOCKED: &str = "Locked while the show is live. The light goes on by the clock.";

const BEDTIME: &str = "/ambient/last_light/bedtime";
const REAL_SUNSET: &str = "/ambient/last_light/real_sunset";
const WAKE: &str = "/ambient/last_light/wake";
/// The wake time a fresh *Wake me* starts at, in minutes after midnight.
const FIRST_WAKE: f64 = 420.0;

/// The card, while the show has a Last Light.
pub(super) fn last_light_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    if !editor.last_light_in_the_show() {
        return;
    }
    let config = LastLightConfig::from_project_extra(&editor.project);
    let sun = editor.show_hour().sun;
    let plan = config.night_plan(Some(sun));
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(RichText::new("Last Light settings").small().strong());
        ui.label(plan.says());
        ui.label(RichText::new(now_line(editor, &config, sun)).small());
        pictures(ui, editor, &config, sun, &plan);
        for note in notes(editor, &config, sun) {
            ui.label(RichText::new(note).small().color(crate::theme::MUTED));
        }
        if editor.show_mode {
            ui.label(RichText::new(LOCKED).small());
        }
        ui.add_enabled_ui(!editor.show_mode, |ui| settings(ui, editor, &config))
            .response
            .on_disabled_hover_text(LOCKED);
    });
    ui.add_space(4.0);
}

fn settings(ui: &mut egui::Ui, editor: &mut Editor, config: &LastLightConfig) {
    let real = config.bedtime == Bedtime::RealSunset;
    ui.horizontal_wrapped(|ui| {
        ui.label("Bedtime");
        for (is_real, text, hint) in [
            (false, "Clock", "It is dark at the time you set."),
            (
                true,
                "Real sunset",
                "It starts to go down when the sun sets outside.",
            ),
        ] {
            let r = crate::theme::choice(ui, real == is_real, text).on_hover_text(hint);
            if r.clicked() && real != is_real {
                editor.set_param(REAL_SUNSET, ParamValue::Bool(is_real));
                editor.commit();
            }
        }
    });
    if !real {
        time_row(ui, editor, "Dark at", BEDTIME);
    }
    param_slider(
        ui,
        editor,
        "Takes (min)",
        "/ambient/last_light/takes",
        f64::from(MIN_TAKES_MINUTES)..=f64::from(MAX_TAKES_MINUTES),
    );
    let mut wake_on = config.wake_me.is_some();
    if crate::theme::toggle(ui, &mut wake_on, "Wake me")
        .on_hover_text(
            "The light is all the way up at the time you set. Without it, it comes up by itself \
             after sunrise, and never before 08:00.",
        )
        .changed()
    {
        // Off has no value to go back to, so this is an edit of the show, not of a value.
        let mut next = config.clone();
        next.wake_me = wake_on.then(|| lumap_core::last_light::ClockTime::new(7, 0));
        editor.edit_named("Change when Last Light wakes you", |p| {
            next.save_to_project_extra(p);
        });
    }
    if config.wake_me.is_some() {
        time_row(ui, editor, "All the way up at", WAKE);
    }
    param_slider(
        ui,
        editor,
        "Night glow (%)",
        "/ambient/last_light/glow",
        0.0..=f64::from(MAX_NIGHT_GLOW_PCT),
    );
}

/// An hour and a minute for the time of day at `address`, kept in minutes after midnight.
fn time_row(ui: &mut egui::Ui, editor: &mut Editor, label: &str, address: &str) {
    let kept = editor.get_param(address).and_then(|v| v.as_f64());
    let minutes = kept.unwrap_or(FIRST_WAKE) as i32;
    let (mut hour, mut minute) = (minutes / 60, minutes % 60);
    ui.horizontal(|ui| {
        let name = ui.label(label);
        let h = ui
            .add(egui::DragValue::new(&mut hour).range(0..=23))
            .labelled_by(name.id)
            .on_hover_text("Hour (0 to 23)");
        let m = ui
            .add(
                egui::DragValue::new(&mut minute)
                    .range(0..=59)
                    .prefix(":")
                    .custom_formatter(|v, _| format!("{v:02.0}")),
            )
            .labelled_by(name.id)
            .on_hover_text("Minute (0 to 59)");
        for r in [h, m] {
            if r.changed() {
                let minutes = f64::from(hour * 60 + minute);
                editor.set_param(address, ParamValue::Number(minutes));
            }
            finish_drag(editor, &r);
        }
    });
}

/// What the light is doing at this moment.
fn now_line(editor: &Editor, config: &LastLightConfig, sun: SunTimes) -> String {
    let hour = editor.show_hour().hour();
    let empty = editor.empty_room_minutes();
    let at = |empty: u32| config.evaluate_at(hour, Some(sun), f64::from(empty));
    let now = at(empty);
    let early = now.progress > at(0).progress;
    let what = match now.phase {
        LastLightPhase::Daylight => "it is up, as by day",
        LastLightPhase::EveningSunset { .. } if early => {
            "nobody is in the room, so it is going down early"
        }
        LastLightPhase::NightGlow if early => "nobody is in the room, so it is dark early",
        LastLightPhase::EveningSunset { .. } => "it is going down",
        LastLightPhase::NightGlow if config.night_glow_pct > 0.0 => {
            "it is dark but for the night glow"
        }
        LastLightPhase::NightGlow => "it is dark",
        LastLightPhase::MorningWake { .. } => "it is coming up",
    };
    format!(
        "Now ({}) {what}. After a start or a change it comes up over a minute, never at once.",
        format_hour(hour)
    )
}

/// What else decides the night: the sun, the place, the wall, the room.
fn notes(editor: &Editor, config: &LastLightConfig, sun: SunTimes) -> Vec<String> {
    let mut notes = Vec::new();
    let project = &editor.project;
    if config.bedtime == Bedtime::RealSunset {
        notes.push(sun_note(editor, sun));
    }
    let on_a_piece = project
        .ambient
        .pieces
        .iter()
        .any(|p| is_last_light_source(project, &p.source));
    if !editor.last_light_on_the_wall() && !on_a_piece {
        notes.push(
            "It is on no surface now. Press the Last Light tile to put it on the wall.".into(),
        );
    } else if editor.sources.last_light_room().scans.is_empty() {
        notes.push("Scan the wall in Map, and the last of the light rests on your shelves.".into());
    }
    if project.ambient.presence.enabled {
        notes.push(format!(
            "In the three hours before, a room left empty for {} minutes starts it early.",
            config.early_empty_minutes
        ));
    }
    let night = &project.night_mode;
    if night.sleep_after_minutes > 0 && (night.enabled || night.schedule_enabled) {
        let until = if night.enabled {
            "you switch it off".to_string()
        } else {
            format!("it ends at {}", format_hour(f64::from(night.end_hour)))
        };
        let until = if config.wake_me.is_some() {
            format!("your wake time, {until}")
        } else {
            until
        };
        notes.push(format!(
            "Evening wind-down turns the wall black, night glow too, once the room is still. This \
             light then waits until {until} or somebody uses lumap.",
        ));
    }
    if let Some(trouble) = editor.clock_trouble() {
        notes.push(trouble.into());
    }
    notes
}

/// Where the sunset's time comes from, or that there is none today.
fn sun_note(editor: &Editor, sun: SunTimes) -> String {
    let offset = localtime::utc_offset();
    let known = editor.project.ambient.location;
    let place = known.unwrap_or_else(|| SunLocation::from_utc_offset(offset));
    let (year, month, day) = editor.show_hour().date;
    let hours = f64::from(offset) / 3600.0;
    let real = sun_times(place.latitude, place.longitude, year, month, day, hours);
    let sunset = format_hour(sun.sunset);
    if real.is_none() {
        format!("The sun does not set at your place today, so it counts as setting at {sunset}.")
    } else if known.is_none() {
        format!(
            "Sunset today is at about {sunset}, guessed from the time zone. For your own place, \
             choose Follow real sun in Ambient, under Timing, style & daylight."
        )
    } else {
        format!("Sunset today is at {sunset}.")
    }
}

/// The library tile's picture: the sunset part of the way down, 96 by 54.
pub(super) fn tile_picture(ctx: &egui::Context) -> egui::TextureHandle {
    let memory = egui::Id::unique("last-light-tile");
    if let Some(kept) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(memory)) {
        return kept;
    }
    let moment = LastLightConfig::default().evaluate_at(22.65, None, 0.0);
    let rgba = LastLightScan::plain().render_rgba(&moment, 96, 54);
    let image = egui::ColorImage::from_rgba_unmultiplied([96, 54], &rgba);
    let made = ctx.load_texture("last-light-tile", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(memory, made.clone()));
    made
}

/// The pictures of a night and what they were drawn for.
#[derive(Clone)]
struct Drawn {
    key: String,
    pictures: Arc<Vec<egui::TextureHandle>>,
}

/// The night in six small pictures, each with its hour. Only here: the wall does not change.
fn pictures(
    ui: &mut egui::Ui,
    editor: &Editor,
    config: &LastLightConfig,
    sun: SunTimes,
    plan: &NightPlan,
) {
    let project = &editor.project;
    let source = project
        .sources
        .iter()
        .find(|s| is_last_light_source(project, &s.id));
    let Some(id) = source.map(|s| s.id.as_str()) else {
        return;
    };
    let aspect = shown_aspect(project, id).unwrap_or(16.0 / 9.0);
    let scan = editor.sources.last_light_room().scans.get(id).cloned();
    let scan = scan.unwrap_or_else(|| Arc::new(LastLightScan::plain()));
    let moments = plan.moments();
    let key = format!("{config:?} {sun:?} {aspect:.3} {:p}", Arc::as_ptr(&scan));
    let memory = egui::Id::unique("last-light-pictures");
    let kept: Option<Drawn> = ui.data(|d| d.get_temp(memory));
    let drawn = kept.filter(|d| d.key == key).unwrap_or_else(|| {
        let (w, h) = size_at_aspect(aspect, 96);
        let pictures = moments
            .iter()
            .map(|(name, hour)| {
                let moment = config.evaluate_at(*hour, Some(sun), 0.0);
                let rgba = scan.render_rgba(&moment, w, h);
                let image =
                    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                ui.ctx().load_texture(
                    format!("last-light-{name}"),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            })
            .collect();
        let drawn = Drawn {
            key,
            pictures: Arc::new(pictures),
        };
        ui.data_mut(|d| d.insert_temp(memory, drawn.clone()));
        drawn
    });
    let width = ((ui.available_width() - 12.0) / 3.0).clamp(40.0, 96.0);
    let height = (width / aspect as f32).clamp(24.0, 72.0);
    egui::Grid::new("last-light-night")
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            for (i, ((name, hour), picture)) in moments.iter().zip(&*drawn.pictures).enumerate() {
                ui.vertical(|ui| {
                    let fit = egui::vec2((height * aspect as f32).min(width), height);
                    let says = format!("{name}, {}", format_hour(*hour));
                    ui.add(egui::Image::new((picture.id(), fit)).alt_text(&says))
                        .on_hover_text("Only a picture: the wall does not change.");
                    ui.label(RichText::new(format_hour(*hour)).small());
                });
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::ui_tests::app;
    use crate::editor::LumapApp;
    use crate::theme;
    use egui_kittest::kittest::NodeT;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::project::{demo_project, Source, SourceKind};
    use lumap_sources::last_light_src::mark_last_light_source;

    fn with_last_light() -> Editor {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "last-light".into(),
            kind: SourceKind::Solid { color: [1.0; 4] },
        });
        mark_last_light_source(&mut p, "last-light");
        p.surfaces[0].source = "last-light".into();
        p.surfaces[0].visible = true;
        let mut editor = Editor::new(p, None);
        editor.hold_hour(Some(21.0));
        editor
    }

    fn card(editor: Editor) -> Harness<'static, LumapApp> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(340.0, 700.0))
            .build_ui_state(
                |ui, app: &mut LumapApp| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        last_light_controls(ui, &mut app.editor);
                    });
                },
                app(editor),
            );
        theme::apply(&h.ctx);
        h.run_steps(3);
        h
    }

    #[test]
    fn the_card_is_there_only_with_a_last_light_and_says_tonight_in_real_times() {
        let h = card(Editor::new(demo_project(), None));
        assert!(h.query_by_label("Last Light settings").is_none());

        let h = card(with_last_light());
        assert!(h.query_by_label("Last Light settings").is_some());
        let tonight = "Goes down from 22:30 to 23:00, stays dark, comes up slowly after";
        assert!(h.query_by_label_contains(tonight).is_some());
        assert!(h.query_by_label_contains("Now (21:00) it is up").is_some());
        assert!(h.query_by_label("Half way, 22:45").is_some(), "a picture");
    }

    #[test]
    fn a_wake_time_is_one_undo_step_and_looking_never_changes_the_wall() {
        let mut h = card(with_last_light());
        let held = h.state().editor.held_hour;
        let steps = h.state().editor.history.undo_len();
        h.get_by_label("Wake me").click();
        h.run_steps(3);
        let wakes = "comes up from 06:30 and is all the way up at 07:00";
        assert!(h.query_by_label_contains(wakes).is_some());
        assert_eq!(h.state().editor.history.undo_len(), steps + 1);
        h.state_mut().editor.undo();
        h.run_steps(3);
        assert!(h.query_by_label_contains(wakes).is_none());
        let editor = &h.state().editor;
        assert_eq!((editor.held_hour, editor.preview_hour), (held, None));
    }

    #[test]
    fn a_real_sunset_says_where_its_time_comes_from() {
        let mut h = card(with_last_light());
        h.get_by_label("Real sunset").click();
        h.run_steps(3);
        assert!(h
            .query_by_label_contains("guessed from the time zone")
            .is_some());
        assert!(h.query_by_label("Dark at").is_none());
        let config = LastLightConfig::from_project_extra(&h.state().editor.project);
        assert_eq!(config.bedtime, Bedtime::RealSunset);
    }

    #[test]
    fn a_live_show_locks_the_settings_and_says_so() {
        let mut editor = with_last_light();
        editor.show_mode = true;
        let h = card(editor);
        assert!(h
            .query_by_label_contains("Locked while the show is live")
            .is_some());
        assert!(h.get_by_label("Wake me").accesskit_node().is_disabled());
    }
}
