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

/// The card's body, organised action-first: Preview / Use Wall / Presets at the top,
/// pieces on your wall in the middle, and timing/style/daylight controls below.
#[allow(clippy::too_many_lines)]
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let a = editor.project.ambient.clone();
    ui.horizontal_wrapped(|ui| {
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
        if ui
            .button("Use what is on the wall")
            .on_hover_text(
                "One piece for every surface that is lit now, showing what it shows now.",
            )
            .clicked()
        {
            editor.ambient_keep_wall();
        }
    });
    let mut enabled = a.enabled;
    if ui
        .checkbox(&mut enabled, "Show between shows")
        .on_hover_text("While live, the ambient scene comes by itself whenever the room is quiet.")
        .changed()
    {
        editor.ambient_settings(|a| a.enabled = enabled);
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Quick presets").weak().small());
        for preset in [
            super::super::super::state::ambient::AmbientPreset::WarmRoom,
            super::super::super::state::ambient::AmbientPreset::DeskFocus,
            super::super::super::state::ambient::AmbientPreset::CalmNight,
        ] {
            if ui
                .small_button(preset.label())
                .on_hover_text("Sets up surfaces, clock/looks, and shows Ambient live right away")
                .clicked()
            {
                actions.ambient_preset = Some(preset);
            }
        }
        if !a.pieces.is_empty()
            && ui
                .small_button("Clear ambient")
                .on_hover_text("Remove every piece from the ambient scene")
                .clicked()
        {
            editor.ambient_clear();
        }
    });
    ui.add_space(4.0);
    crate::theme::section_header(ui, "Pieces on your wall");
    if a.pieces.is_empty() {
        crate::theme::empty_state(
            ui,
            "Nothing in the ambient scene yet",
            "Pick a preset above, click Use what is on the wall, or add a clock/look below.",
        );
    }
    let today_sun = editor.today_sun();
    let effective_parts = a.effective_day_parts(today_sun);
    let mut remove = None;
    let mut inspect_source: Option<String> = None;
    let mut dim: Option<(String, f64)> = None;
    let mut commit_dim = false;
    let mut toggle_backdrop: Option<(String, bool)> = None;
    let mut hours: Option<(String, Option<Hours>)> = None;
    let mut sound_update: Option<(
        String,
        Option<lumap_core::project::ambient_sound::PieceSound>,
    )> = None;
    let mut pack_override: Option<(String, Option<lumap_core::style_pack::StylePack>)> = None;
    for piece in &a.pieces {
        let sound_open_id = ui.make_persistent_id(("ambient-piece-sound", &piece.id));
        let mut sound_open = ui
            .data(|d| d.get_temp::<bool>(sound_open_id))
            .unwrap_or(false);
        egui::Frame::new()
            .fill(crate::theme::RAISED)
            .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let name = format!("{}: {}", piece.surface, shows(editor, &piece.source));
                let label_id = ui
                    .horizontal(|ui| {
                        let label = ui
                            .add(egui::Label::new(name).truncate())
                            .on_hover_text(format!("Piece {}", piece.id));
                        let mut pct = (piece.opacity * 100.0).round();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let op_r = ui
                                .add(
                                    egui::Slider::new(&mut pct, 0.0..=100.0)
                                        .fixed_decimals(0)
                                        .suffix("%"),
                                )
                                .labelled_by(label.id)
                                .on_hover_text("How bright this piece shines onto its surface");
                            if op_r.changed() {
                                dim = Some((piece.id.clone(), (pct / 100.0).clamp(0.0, 1.0)));
                            }
                            if op_r.drag_stopped()
                                || op_r.lost_focus()
                                || (op_r.changed() && !op_r.dragged())
                            {
                                commit_dim = true;
                            }
                        });
                        label.id
                    })
                    .inner;
                ui.horizontal_wrapped(|ui| {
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
                        .width(118.0)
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
                            "The part of the day this piece shows in. Any other hours can be \
                             written in the show file.",
                        )
                        .labelled_by(label_id);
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
                    ui.push_id(&piece.id, |ui| {
                        let back_btn = ui
                            .selectable_label(piece.backdrop, "Backdrop")
                            .on_hover_text(
                                "Dim this piece automatically behind clocks, banners, and panels",
                            );
                        let back_label = format!("Backdrop {}", piece.id);
                        back_btn.widget_info(move || {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, back_label.clone())
                        });
                        if back_btn.clicked() {
                            toggle_backdrop = Some((piece.id.clone(), !piece.backdrop));
                        }
                        let settings_btn = ui
                            .small_button("Settings")
                            .on_hover_text("Adjust this piece's style and options");
                        let settings_label = format!("Settings {}", piece.id);
                        settings_btn.widget_info(move || {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                settings_label.clone(),
                            )
                        });
                        if settings_btn.clicked() {
                            inspect_source = Some(piece.source.clone());
                        }
                        let remove_btn = ui
                            .small_button("Remove")
                            .on_hover_text("Take this piece out. The others stay as they are.");
                        let remove_label = format!("Remove {}", piece.id);
                        remove_btn.widget_info(move || {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                remove_label.clone(),
                            )
                        });
                        if remove_btn.clicked() {
                            remove = Some(piece.id.clone());
                        }
                    });
                });
                if sound_open {
                    match piece_sound_drawer(ui, piece, actions) {
                        SoundEdit::Unchanged => {}
                        SoundEdit::Cleared => sound_update = Some((piece.id.clone(), None)),
                        SoundEdit::Set(next_sound) => {
                            sound_update = Some((piece.id.clone(), Some(next_sound)));
                        }
                    }
                }
                if let Some(findings) = editor.ambient_lint.get(&piece.id) {
                    for f in findings {
                        ui.label(
                            RichText::new(format!("[{}] {}", f.code, f.message))
                                .color(crate::theme::LIVE)
                                .small(),
                        );
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    let mut ov = piece.style_pack;
                    let lbl = ui.label(RichText::new("Piece style").weak().small());
                    egui::ComboBox::from_id_salt(("ambient-piece-pack", &piece.id))
                        .selected_text(ov.map_or("Scene", |sp| sp.label()))
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut ov, None, "Scene");
                            for sp in lumap_core::style_pack::StylePack::ALL {
                                ui.selectable_value(&mut ov, Some(sp), sp.label());
                            }
                        })
                        .response
                        .labelled_by(lbl.id);
                    if ov != piece.style_pack {
                        pack_override = Some((piece.id.clone(), ov));
                    }
                });
            });
    }
    if let Some(src) = inspect_source {
        editor.selection = super::super::super::Selection::Source(src);
        editor.extra_selected.clear();
    }
    if let Some((id, opacity)) = dim {
        editor.edit_ambient_live(false, |p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.opacity = opacity;
            }
        });
    }
    if commit_dim {
        editor.commit();
    }
    if let Some((id, when)) = hours {
        editor.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.hours = when;
            }
        });
    }
    if let Some((id, backdrop)) = toggle_backdrop {
        editor.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.backdrop = backdrop;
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
    if let Some((id, ov)) = pack_override {
        editor.edit_ambient(|p| {
            if let Some(piece) = p.ambient.pieces.iter_mut().find(|p| p.id == id) {
                piece.style_pack = ov;
            }
        });
    }
    if let Some(id) = remove {
        editor.ambient_remove(&id);
    }
    ui.add_space(6.0);
    add_row(ui, editor);
    ui.add_space(6.0);
    super::ambient_widgets::gallery_ui(ui, editor);
    ui.add_space(8.0);
    crate::theme::section_header(ui, "Timing, style & daylight");
    ambient_tuning_section(ui, editor, &a, today_sun, actions);
}

fn ambient_tuning_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    a: &lumap_core::project::Ambient,
    today_sun: Option<lumap_core::sun::SunTimes>,
    actions: &mut Actions,
) {
    egui::Grid::new("lumap-ambient-settings")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let label = ui.label("Comes back after");
            let mut after = a.after_seconds;
            let after_r = ui
                .add(
                    egui::DragValue::new(&mut after)
                        .range(0.0..=3600.0)
                        .speed(0.5)
                        .suffix(" s"),
                )
                .labelled_by(label.id);
            if after_r.changed() {
                editor.ambient_settings_live(false, |a| a.after_seconds = after);
            }
            super::super::finish_drag(editor, &after_r);
            ui.end_row();
            let label = ui.label("Fades in over");
            let mut fade = a.fade_seconds;
            let fade_r = ui
                .add(
                    egui::DragValue::new(&mut fade)
                        .range(0.0..=60.0)
                        .speed(0.1)
                        .suffix(" s"),
                )
                .labelled_by(label.id);
            if fade_r.changed() {
                editor.ambient_settings_live(false, |a| a.fade_seconds = fade);
            }
            super::super::finish_drag(editor, &fade_r);
            ui.end_row();
            let label = ui.label("Ambient brightness");
            let mut level = a.level;
            let lvl_r = ui
                .add(egui::Slider::new(&mut level, 0.0..=1.0).show_value(false))
                .labelled_by(label.id);
            if lvl_r.changed() {
                editor.edit_ambient_live(false, |p| p.ambient.level = level);
            }
            super::super::finish_drag(editor, &lvl_r);
            ui.end_row();
            let label = ui.label("Ambient sound level");
            let mut sound_level = a.sound_level;
            let snd_r = ui
                .add(egui::Slider::new(&mut sound_level, 0.0..=1.0).show_value(false))
                .labelled_by(label.id)
                .on_hover_text(
                    "How loud the pieces' sounds are. Each is heard from where it is on the wall, \
                     quieter and duller the farther away it is.",
                );
            if snd_r.changed() {
                editor.edit_ambient_live(false, |p| p.ambient.sound_level = sound_level);
            }
            super::super::finish_drag(editor, &snd_r);
            ui.end_row();
            ui.label("Style pack");
            let current_pack = a.style_pack;
            let mut next_pack = current_pack;
            egui::ComboBox::from_id_salt("lumap-ambient-style-pack")
                .selected_text(current_pack.map_or("Default", |sp| sp.label()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut next_pack, None, "Default");
                    for sp in lumap_core::style_pack::StylePack::ALL {
                        ui.selectable_value(&mut next_pack, Some(sp), sp.label());
                    }
                })
                .response
                .widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::accesskit::Role::ComboBox,
                        true,
                        "Style pack",
                    );
                    info.current_text_value =
                        Some(current_pack.map_or("Default", |sp| sp.label()).to_string());
                    info
                });
            if next_pack != current_pack {
                editor.ambient_settings(|am| am.style_pack = next_pack);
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
    let mut adapt_light = a.adapt_to_room_light;
    if ui
        .checkbox(&mut adapt_light, "Adapt to room light")
        .on_hover_text(
            "Boost contrast & stroke thickness in bright rooms; soften and warm glare after dark",
        )
        .changed()
    {
        editor.ambient_settings(|a| a.adapt_to_room_light = adapt_light);
    }
    if let Some(reading) = editor.room_light {
        ui.label(
            RichText::new(format!(
                "Room light: {:.0}% ({})",
                reading.luma * 100.0,
                reading.source.label()
            ))
            .weak()
            .small(),
        );
    }
    ui.horizontal_wrapped(|ui| {
        let mut held = editor.ambient.held();
        if ui
            .toggle_value(&mut held, "Hold it off")
            .on_hover_text("Keep the ambient scene off even when the room is quiet")
            .changed()
        {
            let t = editor.sources.time();
            editor.ambient.hold(held, t);
        }
        let mut preview = editor.ambient_hour.is_some();
        if ui
            .checkbox(&mut preview, "Preview an hour")
            .on_hover_text("Test how day-part ambient pieces switch at any hour of the day")
            .changed()
        {
            editor.ambient_hour = if preview { Some(12.0) } else { None };
        }
        if let Some(mut hour) = editor.ambient_hour {
            let lbl = ui.label("Hour");
            if ui
                .add(
                    egui::Slider::new(&mut hour, 0.0..=24.0)
                        .fixed_decimals(1)
                        .suffix(" h"),
                )
                .labelled_by(lbl.id)
                .changed()
            {
                editor.ambient_hour = Some(hour);
            }
        }
        if !a.pieces.is_empty()
            && ui
                .button("Check lint")
                .on_hover_text("Check ambient frames for border bleed, caps, and ledge smears")
                .clicked()
        {
            actions.ambient_lint_all = true;
        }
    });
    ui.add_space(4.0);
    sun_schedule_row(ui, editor, a, today_sun);
}

enum SoundEdit {
    Unchanged,
    Cleared,
    Set(lumap_core::project::ambient_sound::PieceSound),
}

fn piece_sound_drawer(
    ui: &mut egui::Ui,
    piece: &lumap_core::project::Piece,
    actions: &mut Actions,
) -> SoundEdit {
    let mut updated = SoundEdit::Unchanged;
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
                    updated = SoundEdit::Cleared;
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
                    ui.horizontal_wrapped(|ui| {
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
                updated = SoundEdit::Set(next);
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

pub use super::ambient_inspectors::{clock_controls, notice_controls, notice_glow_controls};
