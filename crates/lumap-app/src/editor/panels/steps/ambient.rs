//! Step 4, Show: the Ambient card. What the room shows between shows: switched on or off, how
//! long it waits, and its pieces, each sitting on a mapped surface. Every control here works
//! while live, because a room that is always on is always live.

use super::super::super::state::ambient::{Content, Put};
use super::super::super::Editor;
use super::super::Actions;
use eframe::egui::{self, RichText};
use lumap_core::ambient::Phase;
use lumap_core::project::{
    BannerEntrance, BannerLook, BannerStyle, ClockFace, FrameHarmony, Hours, PictureFrame,
    SourceKind, DAY_PARTS, NOTICE_IMAGE_PEAK, OWN_SOURCE, PICTURE_SCALE_RANGE,
};
use lumap_core::sun::{format_hour, part_hours, SunLocation, SunSchedule};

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
    // The glow keeps time with the show's banner, so it takes the banner's timing.
    let (speed, passes, wide, images, style) = editor
        .project
        .sources
        .iter()
        .find_map(|s| match s.kind {
            SourceKind::Notifications {
                speed,
                passes,
                wide,
                images,
                banner,
                ..
            } => Some((speed, passes, wide, images, banner.style)),
            _ => None,
        })
        .unwrap_or((2.5, 2, 4.0, true, BannerStyle::Rich));
    let mut all = vec![
        ("Clock with hands".to_string(), clock(ClockFace::Analog)),
        ("Clock with digits".to_string(), clock(ClockFace::Digital)),
        ("Orbit clock".to_string(), clock(ClockFace::Orbit)),
        ("Pulse clock".to_string(), clock(ClockFace::Pulse)),
        (
            "Notifications banner".to_string(),
            Content::Kind(SourceKind::Notifications {
                speed: 2.5,
                color: [1.0; 4],
                passes: 2,
                wide: 4.0,
                images: true,
                image_peak: NOTICE_IMAGE_PEAK,
                picture: PictureFrame::default(),
                banner: BannerLook::default(),
            }),
        ),
        (
            "Notifications glow".to_string(),
            Content::Kind(SourceKind::NoticeGlow {
                color: [1.0, 0.82, 0.55, 1.0],
                peak: 0.6,
                speed,
                passes,
                wide,
                images,
                style,
            }),
        ),
    ];
    all.extend(lumap_core::project::NowPlayingStyle::ALL.map(|style| {
        (
            format!("Now playing, {}", style.label().to_lowercase()),
            Content::Kind(SourceKind::NowPlaying(lumap_core::project::NowPlaying {
                style,
                ..Default::default()
            })),
        )
    }));
    all.extend(lumap_core::project::StatusStyle::ALL.map(|style| {
        (
            format!("Device status, {}", style.label().to_lowercase()),
            Content::Kind(SourceKind::DeviceStatus(
                lumap_core::project::DeviceStatus {
                    style,
                    ..Default::default()
                },
            )),
        )
    }));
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

/// The room's mute for the ambient scene's sounds, wherever the show is run from: shown once a
/// piece has a sound. M does the same.
pub fn sound_toggle(ui: &mut egui::Ui, editor: &mut Editor) {
    let a = &editor.project.ambient;
    if !a.pieces.iter().any(|p| p.sound.is_some()) {
        return;
    }
    let mut on = a.sound;
    let playing = editor.ambient_sound.sounding().len();
    let tip = if on {
        format!("The ambient scene's sounds are heard ({playing} playing). Click or press M to mute them.")
    } else {
        "The ambient scene's sounds are muted. Click or press M to hear them.".to_string()
    };
    if ui
        .toggle_value(&mut on, "Ambient sound")
        .on_hover_text(tip)
        .changed()
    {
        editor.ambient_settings(|a| a.sound = on);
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
            let label = ui.label("Ambient sound level");
            let mut sound_level = a.sound_level;
            if ui
                .add(egui::Slider::new(&mut sound_level, 0.0..=1.0).show_value(false))
                .labelled_by(label.id)
                .on_hover_text(
                    "How loud the pieces' sounds are. Each is heard from where it is on the wall,                      quieter and duller the farther away it is.",
                )
                .changed()
            {
                editor.ambient_settings(|a| a.sound_level = sound_level);
            }
            ui.end_row();
        });
    let mut sound = a.sound;
    if ui
        .checkbox(&mut sound, "Hear the ambient sounds")
        .on_hover_text("Mute or hear every piece's sound, live too (M).")
        .changed()
    {
        editor.ambient_settings(|a| a.sound = sound);
    }
    let today_sun = editor.today_sun();
    let effective_parts = a.effective_day_parts(today_sun);
    ui.add_space(6.0);
    sun_schedule_row(ui, editor, &a, today_sun);
    ui.add_space(6.0);
    if a.pieces.is_empty() {
        crate::theme::empty_state(
            ui,
            "Nothing in the ambient scene yet",
            "Add a clock or a look to a surface below, or keep what is on the wall now.",
        );
    }
    let mut remove = None;
    let mut inspect_source: Option<String> = None;
    let mut dim: Option<(String, f64)> = None;
    let mut hours: Option<(String, Option<Hours>)> = None;
    let mut sound_update: Option<(
        String,
        Option<lumap_core::project::ambient_sound::PieceSound>,
    )> = None;
    for piece in &a.pieces {
        let sound_open_id = ui.make_persistent_id(("ambient-piece-sound", &piece.id));
        let mut sound_open = ui
            .data(|d| d.get_temp::<bool>(sound_open_id))
            .unwrap_or(false);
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
            let selected_text = match (when, a.sun_schedule) {
                (None, _) => ALL_DAY.to_string(),
                (Some(h), SunSchedule::Solar) => match h.part() {
                    Some(p) => {
                        let eff = effective_parts
                            .iter()
                            .find(|e| e.name == p.name)
                            .map_or(h, |e| e.hours);
                        format!(
                            "{} ({}-{})",
                            p.label,
                            format_hour(eff.from),
                            format_hour(eff.until)
                        )
                    }
                    None => h.label(),
                },
                (Some(h), SunSchedule::Fixed) => h.label(),
            };
            egui::ComboBox::from_id_salt(("ambient-when", &piece.id))
                .selected_text(selected_text)
                .width(130.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut when, None, ALL_DAY);
                    for (part, eff) in DAY_PARTS.iter().zip(effective_parts.iter()) {
                        let text = if a.sun_schedule == SunSchedule::Solar {
                            format!(
                                "{} ({}-{})",
                                part.label,
                                format_hour(eff.hours.from),
                                format_hour(eff.hours.until)
                            )
                        } else {
                            part.label.to_string()
                        };
                        ui.selectable_value(&mut when, Some(part.hours), text);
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
            let sound_lbl = if piece.sound.is_some() {
                "Sound ●"
            } else {
                "Sound"
            };
            if ui
                .selectable_label(sound_open, sound_lbl)
                .on_hover_text("Attach, level, track, or preview a sound for this piece")
                .clicked()
            {
                sound_open = !sound_open;
                ui.data_mut(|d| d.insert_temp(sound_open_id, sound_open));
            }
            if ui
                .small_button(format!("Settings {}", piece.id))
                .on_hover_text("Adjust this piece's style and options")
                .clicked()
            {
                inspect_source = Some(piece.source.clone());
            }
            if ui
                .small_button(format!("Remove {}", piece.id))
                .on_hover_text("Take this piece out. The others stay as they are.")
                .clicked()
            {
                remove = Some(piece.id.clone());
            }
        });
        if sound_open {
            if let Some(next_sound) = piece_sound_drawer(ui, piece, actions) {
                sound_update = Some((piece.id.clone(), next_sound));
            }
        }
    }
    if let Some(src) = inspect_source {
        editor.selection = super::super::super::Selection::Source(src);
        editor.extra_selected.clear();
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
    if let Some((id, next_sound)) = sound_update {
        editor.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.sound = next_sound;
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
        let drawable = editor.current_ambient_drawable();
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

#[allow(clippy::option_option)]
fn piece_sound_drawer(
    ui: &mut egui::Ui,
    piece: &lumap_core::project::Piece,
    actions: &mut Actions,
) -> Option<Option<lumap_core::project::ambient_sound::PieceSound>> {
    let mut updated = None;
    ui.indent(("ambient-sound-indent", &piece.id), |ui| {
        ui.horizontal_wrapped(|ui| {
            let file_label = piece.sound.as_ref().map_or_else(
                || "No sound attached".to_string(),
                |s| {
                    s.path
                        .file_name()
                        .map_or_else(|| s.path.display().to_string(), |n| n.to_string_lossy().into_owned())
                },
            );
            ui.label(RichText::new(file_label).weak().small());
            if ui.small_button("Pick sound…").clicked() {
                actions.ambient_sound_pick = Some(piece.id.clone());
            }
            if piece.sound.is_some() {
                if ui
                    .small_button("Preview")
                    .on_hover_text("Play this piece's sound once")
                    .clicked()
                {
                    actions.ambient_sound_preview = Some(piece.id.clone());
                }
                if ui.small_button("Clear").clicked() {
                    updated = Some(None);
                }
            }
        });
        if let Some(sound) = &piece.sound {
            let mut next = sound.clone();
            let mut changed = false;
            egui::Grid::new(("ambient-sound-grid", &piece.id))
                .num_columns(2)
                .spacing(egui::vec2(8.0, 4.0))
                .show(ui, |ui| {
                    let lvl_lbl = ui.label("Level");
                    changed |= ui
                        .add(egui::Slider::new(&mut next.level, 0.0..=1.0).show_value(true))
                        .labelled_by(lvl_lbl.id)
                        .changed();
                    ui.end_row();
                    let depth_lbl = ui.label("Near to far");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut next.depth, 0.0..=1.0)
                                .text("far")
                                .show_value(true),
                        )
                        .labelled_by(depth_lbl.id)
                        .on_hover_text("0 = bright on the near wall, 1 = quieter and muffled far down the hallway")
                        .changed();
                    ui.end_row();
                    ui.label("Track");
                    ui.horizontal(|ui| {
                        let tr = next.track.as_ref().map_or_else(
                            || "Fixed on surface".to_string(),
                            |p| {
                                p.file_name().map_or_else(
                                    || p.display().to_string(),
                                    |n| n.to_string_lossy().into_owned(),
                                )
                            },
                        );
                        ui.label(RichText::new(tr).weak().small());
                        if ui.small_button("Pick track…").clicked() {
                            actions.ambient_track_pick = Some(piece.id.clone());
                        }
                        if next.track.is_some() && ui.small_button("×").clicked() {
                            next.track = None;
                            changed = true;
                        }
                    });
                    ui.end_row();
                });
            if changed {
                updated = Some(Some(next));
            }
        }
    });
    updated
}

fn sun_schedule_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    a: &lumap_core::project::Ambient,
    today_sun: Option<lumap_core::sun::SunTimes>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Day parts");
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
                    .suffix("°"),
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
                    .suffix("°"),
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
                    "Today's sun: sunrise {} · golden {}-{} · sunset {} (dusk until {})",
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
            RichText::new("Midnight sun or polar night today — falling back to fixed clock hours.")
                .weak()
                .small(),
        );
    }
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
        if let Some(loc) = &editor.project.game.controller_location {
            if let (Some(proj), Some(_)) = (&loc.projector, loc.projector_pos) {
                ui.label(
                    RichText::new(format!(
                        "Linked to controller on {proj} — light flows between room surfaces and the controller."
                    ))
                    .weak()
                    .small(),
                );
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Controller seen outside scanned projector beams; re-locate inside a projector beam for wall hand-off.")
                            .weak()
                            .small(),
                    );
                    if ui.small_button("Locate for Light Bridge").clicked() {
                        actions.locate_controller = Some(true);
                    }
                });
            }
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
            sound: None,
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
        matches!(chosen, ClockFace::Digital | ClockFace::Pulse),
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

/// A notifications glow's brightness cap and colour. Its timing is the banner's.
pub fn notice_glow_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::NoticeGlow { color, peak, .. } = kind else {
        return;
    };
    ui.separator();
    let mut top = *peak;
    ui.horizontal(|ui| {
        let label = ui.label("Glow brightness");
        ui.add(egui::Slider::new(&mut top, 0.0..=1.0))
            .labelled_by(label.id)
            .on_hover_text(format!(
                "The brightest it gets at a notification. OSC: /source/{id}/peak"
            ));
    });
    let mut c = *color;
    ui.horizontal(|ui| {
        ui.label("Glow colour");
        ui.color_edit_button_rgba_unmultiplied(&mut c);
    });
    let moved = c
        .iter()
        .zip(color.iter())
        .any(|(a, b)| (a - b).abs() > f32::EPSILON);
    if moved || (top - peak).abs() > f32::EPSILON {
        let mut new = kind.clone();
        if let SourceKind::NoticeGlow { color, peak, .. } = &mut new {
            *color = c;
            *peak = top;
        }
        if id.starts_with(OWN_SOURCE) {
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

/// A notifications banner's pictures: shown or not (for privacy), how bright and how big they
/// get, their frame and its colour rule, and whether the words take the frame's colour.
pub fn notice_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::Notifications {
        images,
        image_peak,
        picture,
        banner,
        ..
    } = kind
    else {
        return;
    };
    ui.separator();
    let mut words = *banner;
    banner_controls(ui, id, &mut words);
    let mut show = *images;
    ui.checkbox(&mut show, "Show notification pictures")
        .on_hover_text(format!(
            "A message's photo or GIF scrolls at the head of its words. Off keeps pictures              off the wall. OSC: /source/{id}/images"
        ));
    let mut top = *image_peak;
    let mut look = *picture;
    ui.add_enabled_ui(show, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Picture brightness");
            ui.add(egui::Slider::new(&mut top, 0.0..=1.0))
                .labelled_by(label.id)
                .on_hover_text(format!(
                    "The brightest a picture gets, so a white photo cannot light the room.                      OSC: /source/{id}/image_peak"
                ));
        });
        picture_controls(ui, id, &mut look);
    });
    if show != *images
        || (top - image_peak).abs() > f32::EPSILON
        || look != *picture
        || words != *banner
    {
        let mut new = kind.clone();
        if let SourceKind::Notifications {
            images,
            image_peak,
            picture,
            banner,
            ..
        } = &mut new
        {
            *images = show;
            *image_peak = top;
            *picture = look;
            *banner = words;
        }
        if id.starts_with(OWN_SOURCE) {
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

/// How a banner draws its words: its style, its entrance, its plate and its app colours.
fn banner_controls(ui: &mut egui::Ui, id: &str, look: &mut BannerLook) {
    egui::ComboBox::from_label("Banner style")
        .selected_text(look.style.label())
        .show_ui(ui, |ui| {
            for s in BannerStyle::ALL {
                ui.selectable_value(&mut look.style, s, s.label());
            }
        })
        .response
        .on_hover_text(format!(
            "Rich: the app's name in a chip of its own colour, the title bold, a faint plate              and an entrance. Plain: one line, as the banner first was. OSC: /source/{id}/style"
        ));
    let rich = look.style == BannerStyle::Rich;
    ui.add_enabled_ui(rich, |ui| {
        egui::ComboBox::from_label("Banner entrance")
            .selected_text(look.entrance.label())
            .show_ui(ui, |ui| {
                for e in BannerEntrance::ALL {
                    ui.selectable_value(&mut look.entrance, e, e.label());
                }
            })
            .response
            .on_hover_text(format!(
                "How a new notification comes in on its first pass, in under a second.                  OSC: /source/{id}/entrance"
            ));
        ui.checkbox(&mut look.plate, "Backing plate behind the words")
            .on_hover_text(format!(
                "A faint wash of the app's colour behind the words, so they read on a grey                  wall. OSC: /source/{id}/plate"
            ));
        ui.checkbox(&mut look.app_colours, "A colour for each app")
            .on_hover_text(format!(
                "Each app's name and accents in its own colour, the same every time. Off,                  every app is amber. OSC: /source/{id}/app_colours"
            ));
    });
}

/// A banner picture's size, its frame and the frame's colour rule.
fn picture_controls(ui: &mut egui::Ui, id: &str, look: &mut PictureFrame) {
    let (lo, hi) = PICTURE_SCALE_RANGE;
    ui.horizontal(|ui| {
        let label = ui.label("Picture size");
        ui.add(egui::Slider::new(&mut look.picture_scale, lo..=hi))
            .labelled_by(label.id)
            .on_hover_text(format!(
                "How much of the band's height the picture and its frame fill.                  OSC: /source/{id}/picture_scale"
            ));
    });
    ui.checkbox(&mut look.frame, "Frame notification pictures")
        .on_hover_text(format!(
            "A dark mat and a thin frame round the picture, in a colour taken from it.              OSC: /source/{id}/frame"
        ));
    ui.add_enabled_ui(look.frame, |ui| {
        egui::ComboBox::from_label("Frame colour")
            .selected_text(look.frame_harmony.label())
            .show_ui(ui, |ui| {
                for h in FrameHarmony::ALL {
                    ui.selectable_value(&mut look.frame_harmony, h, h.label());
                }
            })
            .response
            .on_hover_text(format!(
                "How the frame's colour is found from the picture's accent colour.                  OSC: /source/{id}/frame_harmony"
            ));
        ui.checkbox(&mut look.text_follows_frame, "Words follow the frame colour")
            .on_hover_text(format!(
                "The words take the frame's hue, lighter, so picture, frame and words read                  as one. OSC: /source/{id}/text_follows_frame"
            ));
    });
}
