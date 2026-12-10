//! Step 4, Show: the Ambient card. What the room shows between shows: switched on or off, how
//! long it waits, and its pieces, each sitting on a mapped surface. Every control here works
//! while live, because a room that is always on is always live.

use super::super::super::state::ambient::{Content, Put};
use super::super::super::Editor;
use super::super::Actions;
use eframe::egui::{self, RichText};
use lumap_core::ambient::Phase;
use lumap_core::project::{ClockFace, Hours, SourceKind, DAY_PARTS, OWN_SOURCE};

/// What the pill on the card says, and whether it is lit.
pub fn pill(editor: &Editor) -> (String, bool) {
    let s = editor.ambient_standing();
    match (s.phase, s.next_in) {
        (Phase::On | Phase::FadingIn, _) => ("On".into(), true),
        (Phase::FadingOut, _) => ("Leaving".into(), true),
        _ if s.held => ("Held off".into(), false),
        (Phase::Waiting, Some(t)) => (format!("In {:.0} s", t.ceil()), false),
        _ if editor.project.ambient.pieces.is_empty() => ("Empty".into(), false),
        _ if !s.enabled => ("By hand".into(), false),
        _ => ("Standing by".into(), false),
    }
}

/// What the menu calls a piece with no hours of its own.
const ALL_DAY: &str = "All day";

/// The things a piece can show, by the name the menu gives them.
fn choices(editor: &Editor) -> Vec<(String, Content)> {
    let clock = |face| {
        Content::Kind(SourceKind::Clock {
            face,
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        })
    };
    let mut all = vec![
        ("Clock with hands".to_string(), clock(ClockFace::Analog)),
        ("Clock with digits".to_string(), clock(ClockFace::Digital)),
    ];
    all.extend(lumap_core::looks::LOOKS.iter().map(|l| {
        (
            format!("Look: {}", l.name),
            Content::Look(l.name.to_string()),
        )
    }));
    all.extend(
        editor
            .project
            .sources
            .iter()
            .filter(|s| !s.id.starts_with(OWN_SOURCE))
            .map(|s| (format!("Content: {}", s.id), Content::Source(s.id.clone()))),
    );
    all
}

/// What a piece shows, in a few words.
fn shows(editor: &Editor, source: &str) -> String {
    match editor.project.source(source).map(|s| &s.kind) {
        Some(SourceKind::Clock { face, .. }) => format!("clock, {}", face.label().to_lowercase()),
        Some(kind) if source.starts_with(OWN_SOURCE) => kind.label().to_string(),
        Some(_) => source.to_string(),
        None => format!("{source} (missing)"),
    }
}

/// The card's body.
#[allow(clippy::too_many_lines)]
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    ui.label(
        RichText::new("What the room shows when no show is running. A show takes over on GO and this comes back afterwards.")
            .weak()
            .small(),
    );
    let a = editor.project.ambient.clone();
    let mut enabled = a.enabled;
    if ui
        .checkbox(&mut enabled, "Show between shows")
        .on_hover_text("While live, the ambient scene comes by itself whenever the room is quiet.")
        .changed()
    {
        editor.ambient_settings(|a| a.enabled = enabled);
    }
    egui::Grid::new("lumap-ambient-settings")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let label = ui.label("Comes back after");
            let mut after = a.after_seconds;
            if ui
                .add(
                    egui::DragValue::new(&mut after)
                        .range(0.0..=3600.0)
                        .speed(0.5)
                        .suffix(" s"),
                )
                .labelled_by(label.id)
                .changed()
            {
                editor.ambient_settings(|a| a.after_seconds = after);
            }
            ui.end_row();
            let label = ui.label("Fades in over");
            let mut fade = a.fade_seconds;
            if ui
                .add(
                    egui::DragValue::new(&mut fade)
                        .range(0.0..=60.0)
                        .speed(0.1)
                        .suffix(" s"),
                )
                .labelled_by(label.id)
                .changed()
            {
                editor.ambient_settings(|a| a.fade_seconds = fade);
            }
            ui.end_row();
            let label = ui.label("Ambient brightness");
            let mut level = a.level;
            if ui
                .add(egui::Slider::new(&mut level, 0.0..=1.0).show_value(false))
                .labelled_by(label.id)
                .changed()
            {
                editor.ambient_settings(|a| a.level = level);
            }
            ui.end_row();
        });
    ui.add_space(6.0);
    if a.pieces.is_empty() {
        crate::theme::empty_state(
            ui,
            "Nothing in the ambient scene yet",
            "Add a clock or a look to a surface below, or keep what is on the wall now.",
        );
    }
    let mut remove = None;
    let mut dim: Option<(String, f64)> = None;
    let mut hours: Option<(String, Option<Hours>)> = None;
    for piece in &a.pieces {
        ui.horizontal(|ui| {
            let name = format!("{}: {}", piece.surface, shows(editor, &piece.source));
            let label = ui.label(name).on_hover_text(format!("Piece {}", piece.id));
            let mut opacity = piece.opacity;
            if ui
                .add(egui::Slider::new(&mut opacity, 0.0..=1.0).show_value(false))
                .labelled_by(label.id)
                .changed()
            {
                dim = Some((piece.id.clone(), opacity));
            }
            // The part of the day: a daylit room wants bolder pictures than the same room after dark.
            let mut when = piece.hours;
            egui::ComboBox::from_id_salt(("ambient-when", &piece.id))
                .selected_text(when.map_or_else(|| ALL_DAY.to_string(), Hours::label))
                .width(110.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut when, None, ALL_DAY);
                    for part in &DAY_PARTS {
                        ui.selectable_value(&mut when, Some(part.hours), part.label);
                    }
                })
                .response
                .on_hover_text(
                    "The part of the day this piece shows in. Any other hours can be written \
                     in the show file.",
                )
                .labelled_by(label.id);
            if when != piece.hours {
                hours = Some((piece.id.clone(), when));
            }
            if ui
                .small_button(format!("Remove {}", piece.id))
                .on_hover_text("Take this piece out. The others stay as they are.")
                .clicked()
            {
                remove = Some(piece.id.clone());
            }
        });
    }
    if let Some((id, opacity)) = dim {
        editor.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.opacity = opacity;
            }
        });
    }
    if let Some((id, when)) = hours {
        editor.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.hours = when;
            }
        });
    }
    if let Some(id) = remove {
        editor.ambient_remove(&id);
    }
    ui.add_space(6.0);
    add_row(ui, editor);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Use what is on the wall")
            .on_hover_text(
                "One piece for every surface that is lit now, showing what it shows now.",
            )
            .clicked()
        {
            editor.ambient_keep_wall();
        }
        let showing = editor.ambient.asked_for() || editor.ambient.showing();
        let drawable = editor.project.ambient_drawable_at(editor.ambient_time);
        let text = if showing {
            "Send ambient away"
        } else {
            "Show ambient now"
        };
        if ui
            .add_enabled_ui(drawable, |ui| crate::theme::primary_button(ui, text))
            .inner
            .on_hover_text("Also the A key, /ambient/on over OSC and the phone remote.")
            .clicked()
        {
            editor.ambient_toggle();
        }
    });
    ui.add_space(6.0);
    ambient_lamp_row(ui, editor, actions);
}

fn ambient_lamp_row(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    use lumap_core::game::{day_cycle_rgb, eval_light_bridge, AmbientLampMode};

    let cur = editor.project.game.lightbar.ambient_lamp;
    let mut chosen = cur;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Room lamp (ambient)")
            .selected_text(chosen.label())
            .show_ui(ui, |ui| {
                for mode in AmbientLampMode::ALL {
                    ui.selectable_value(&mut chosen, mode, mode.label());
                }
            });
        if chosen != cur {
            editor.game_settings(|g| g.lightbar.ambient_lamp = chosen);
        }
        match chosen {
            AmbientLampMode::Off => {}
            AmbientLampMode::Fixed => {
                let mut rgb = editor.project.game.lightbar.ambient_rgb;
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    editor.game_settings(|g| g.lightbar.ambient_rgb = rgb);
                }
                for &(lbl, col) in &[
                    ("Amber shade", [255, 160, 72]),
                    ("Cool mist", [140, 200, 255]),
                ] {
                    if ui.small_button(lbl).clicked() {
                        editor.game_settings(|g| g.lightbar.ambient_rgb = col);
                    }
                }
            }
            AmbientLampMode::DayCycle => {
                let rgb = day_cycle_rgb(editor.local_hour());
                let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    r.center(),
                    5.5,
                    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                );
                ui.label(RichText::new("Now").weak().small());
            }
            AmbientLampMode::LightBridge => {
                let bridge = eval_light_bridge(editor.sources.time(), [0.5, 0.5], &[]);
                let [r, g, b] = bridge.lamp_rgb;
                let (sw, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(sw.center(), 5.5, egui::Color32::from_rgb(r, g, b));
                ui.label(RichText::new(bridge.phase.label()).weak().small());
            }
        }
    });
    if chosen == AmbientLampMode::LightBridge {
        let links: Vec<String> = editor
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .flat_map(|o| {
                super::super::super::light_bridge::resolve_all_pads(editor, &o.id)
                    .into_iter()
                    .map(move |p| {
                        if p.edge {
                            format!("{} via {} edge portal", p.label, o.id)
                        } else {
                            format!("{} on {}", p.label, o.id)
                        }
                    })
            })
            .collect();
        if !links.is_empty() {
            ui.label(
                RichText::new(format!(
                    "Linked to {} — light flows between room surfaces and the prop controller.",
                    links.join(" & ")
                ))
                .weak()
                .small(),
            );
        } else if !editor.project.game.located_controllers().is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(
                        "Controller located in camera view — scan a projector so Light Bridge knows its wall.",
                    )
                    .weak()
                    .small(),
                );
                if ui.small_button("Locate for Light Bridge").clicked() {
                    actions.locate_controller = Some(true);
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Locate controller with the camera so projector light can enter and leave it.")
                        .weak()
                        .small(),
                );
                if ui.small_button("Locate for Light Bridge").clicked() {
                    actions.locate_controller = Some(true);
                }
            });
        }
    }
}

/// "Add to a surface": a surface, what to show, and the button.
fn add_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let surfaces: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    if surfaces.is_empty() {
        ui.label(
            RichText::new("Map a surface first: ambient pieces sit on mapped surfaces.")
                .weak()
                .small(),
        );
        return;
    }
    let all = choices(editor);
    let key = ui.scope_id().with("lumap-ambient-add");
    let (mut surface, mut what): (String, usize) = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    if !surfaces.contains(&surface) {
        surface.clone_from(&surfaces[0]);
    }
    what = what.min(all.len().saturating_sub(1));
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Ambient surface")
            .selected_text(surface.clone())
            .show_ui(ui, |ui| {
                for s in &surfaces {
                    ui.selectable_value(&mut surface, s.clone(), s);
                }
            });
        egui::ComboBox::from_label("Ambient content")
            .selected_text(all[what].0.clone())
            .show_ui(ui, |ui| {
                for (i, (name, _)) in all.iter().enumerate() {
                    ui.selectable_value(&mut what, i, name);
                }
            });
    });
    if ui
        .button("Add to ambient")
        .on_hover_text("Adds one piece. Everything already in the ambient scene stays as it is.")
        .clicked()
    {
        let put = Put {
            id: String::new(),
            surface: surface.clone(),
            content: all[what].1.clone(),
            opacity: None,
            blend: None,
            hours: None,
        };
        if let Err(why) = editor.ambient_put(put) {
            editor.status = why;
        }
    }
    ui.data_mut(|d| d.insert_temp(key, (surface, what)));
}

/// A clock's settings in the content inspector: its face, seconds, 12 or 24 hours and colour.
/// The clock on the wall follows at once; nothing is reopened.
pub fn clock_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::Clock {
        face,
        seconds,
        hours24,
        color,
        glow,
        wide,
    } = kind
    else {
        return;
    };
    ui.separator();
    let mut chosen = *face;
    egui::ComboBox::from_label("Clock face")
        .selected_text(chosen.label())
        .show_ui(ui, |ui| {
            for f in ClockFace::ALL {
                ui.selectable_value(&mut chosen, f, f.label());
            }
        });
    let mut secs = *seconds;
    ui.checkbox(&mut secs, "Show seconds");
    let mut h24 = *hours24;
    ui.add_enabled(
        chosen == ClockFace::Digital,
        egui::Checkbox::new(&mut h24, "24 hours"),
    );
    let mut is_wide = *wide;
    ui.add_enabled(
        chosen == ClockFace::Digital,
        egui::Checkbox::new(&mut is_wide, "Wide digits"),
    )
    .on_hover_text("For a wide place: the digits fill it instead of sitting in a square.");
    let mut halo = *glow;
    ui.horizontal(|ui| {
        let label = ui.label("Clock glow");
        ui.add(egui::Slider::new(&mut halo, 0.0..=1.0).show_value(false))
            .labelled_by(label.id);
    });
    let mut c = *color;
    ui.horizontal(|ui| {
        ui.label("Clock colour");
        ui.color_edit_button_rgba_unmultiplied(&mut c);
    });
    let moved = c
        .iter()
        .zip(color.iter())
        .any(|(a, b)| (a - b).abs() > f32::EPSILON);
    let restyled = is_wide != *wide || (halo - glow).abs() > f32::EPSILON;
    if chosen != *face || secs != *seconds || h24 != *hours24 || moved || restyled {
        let new = SourceKind::Clock {
            face: chosen,
            seconds: secs,
            hours24: h24,
            color: c,
            glow: halo,
            wide: is_wide,
        };
        if id.starts_with(OWN_SOURCE) {
            // A clock made for an ambient piece: it can be restyled while live.
            let id = id.to_string();
            editor.edit_ambient(|p| {
                if let Some(s) = p.sources.iter_mut().find(|s| s.id == id) {
                    s.kind = new;
                }
            });
        } else {
            editor.edit_source(id, |k| *k = new);
        }
    }
}
