//! Step 4, Show: the AI Companion card (`lumap.companion.v1`) and canvas dead-zone overlay.
//!
//! Lets users upload a face image or choose a procedural avatar, configure speech bubbles and OS
//! speech synthesis, manage blurry/shadowed/manual dead zones so the screen stays legible on any
//! mapped wall, track the room camera, and export a zero-dependency Python/Node SDK.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use lumap_core::companion::{
    AvatarStyle, CellState, CompanionCommand, CompanionMood, DeadZoneReason, FollowCameraMode,
};

/// Pill text and highlight flag for the AI Companion card.
pub fn pill(editor: &Editor) -> (String, bool) {
    if !editor.project.companion.enabled {
        return ("Off".into(), false);
    }
    if editor.companion.camera_person.is_some() {
        return ("Tracking".into(), true);
    }
    ("Active".into(), true)
}

/// The AI Companion card body.
#[allow(clippy::too_many_lines)]
pub fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    _state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.label(
        RichText::new(
            "Plug any AI assistant into your room with an uploaded face, speech bubbles, camera \
             awareness, and automatic blurry/shadow dead-zone avoidance.",
        )
        .weak()
        .small(),
    );
    ui.add_space(4.0);

    let mut cfg = editor.project.companion.clone();
    let mut enabled = cfg.enabled;
    if ui
        .checkbox(&mut enabled, "Enable AI Companion")
        .on_hover_text("Project the floating AI screen over the target projector")
        .changed()
    {
        editor.apply_companion_command(CompanionCommand::SetEnabled(enabled));
        cfg = editor.project.companion.clone();
    }

    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Assistant name");
        let mut name = cfg.name.clone();
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(130.0))
            .labelled_by(lbl.id)
            .changed()
        {
            editor.companion_settings(|c| c.name = name);
        }

        let current_proj = cfg.projector.clone();
        let selected_text = if current_proj.is_empty() {
            "Auto projector".to_string()
        } else {
            current_proj.clone()
        };
        let mut chosen_proj = current_proj.clone();
        egui::ComboBox::from_label("Target projector")
            .selected_text(selected_text)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen_proj, String::new(), "Auto projector");
                for o in &editor.project.outputs {
                    ui.selectable_value(&mut chosen_proj, o.id.clone(), &o.id);
                }
            });
        if chosen_proj != current_proj {
            editor.companion_settings(|c| c.projector = chosen_proj);
        }
    });

    ui.add_space(6.0);
    crate::theme::section_header(ui, "Face, mood & speech");
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Upload face image…")
            .on_hover_text("Pick a PNG or JPEG portrait for your assistant's face")
            .clicked()
        {
            actions.pick_companion_avatar = true;
        }
        if !cfg.avatar_path.trim().is_empty() && ui.small_button("Clear face").clicked() {
            editor.apply_companion_command(CompanionCommand::SetAvatar(String::new()));
        }
        let mut style = cfg.avatar_style;
        egui::ComboBox::from_label("Avatar style")
            .selected_text(style.label())
            .show_ui(ui, |ui| {
                for s in AvatarStyle::ALL {
                    ui.selectable_value(&mut style, s, s.label());
                }
            });
        if style != cfg.avatar_style {
            editor.companion_settings(|c| c.avatar_style = style);
        }
        let mut col = cfg.accent;
        if ui.color_edit_button_rgba_unmultiplied(&mut col).changed() {
            editor.companion_settings(|c| c.accent = col);
        }
    });
    if !cfg.avatar_path.trim().is_empty() {
        let short = std::path::Path::new(&cfg.avatar_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&cfg.avatar_path);
        ui.label(RichText::new(format!("Face image: {short}")).weak().small());
    }

    let mut mood = editor.companion.mood;
    let mut size = cfg.screen_size[0];
    let mut speak_audio = cfg.speak_audio;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Companion mood")
            .selected_text(mood.label())
            .show_ui(ui, |ui| {
                for m in CompanionMood::ALL {
                    ui.selectable_value(&mut mood, m, m.label());
                }
            });
        if mood != editor.companion.mood {
            editor.apply_companion_command(CompanionCommand::SetMood(mood));
        }
        if ui
            .add(egui::Slider::new(&mut size, 0.10..=0.50).text("Screen size"))
            .changed()
        {
            editor.companion_settings(|c| c.screen_size = [size, size]);
        }
        if ui.checkbox(&mut speak_audio, "Speak aloud (TTS)").changed() {
            editor.companion_settings(|c| c.speak_audio = speak_audio);
        }
    });

    // Playground: type a bubble line to test speech + bubbles right from the editor.
    let draft_key = ui.make_persistent_id("lumap-companion-say-draft");
    let mut draft: String = ui.data(|d| d.get_temp(draft_key)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Companion message");
        let resp = ui
            .add(egui::TextEdit::singleline(&mut draft).desired_width(180.0))
            .labelled_by(lbl.id);
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button("Send speech bubble").clicked() || enter) && !draft.trim().is_empty() {
            let msg = draft.trim().to_string();
            editor.apply_companion_command(CompanionCommand::Say {
                text: msg,
                mood: Some(CompanionMood::Speaking),
                duration: None,
                speak: None,
            });
        }
        if editor.companion.speech.is_some() && ui.small_button("Clear speech").clicked() {
            editor.apply_companion_command(CompanionCommand::Say {
                text: String::new(),
                mood: Some(CompanionMood::Neutral),
                duration: None,
                speak: Some(false),
            });
        }
    });
    ui.data_mut(|d| d.insert_temp(draft_key, draft));

    let placement = &editor.companion.last_placement;
    let status_color = if placement.legibility >= 0.65 {
        crate::theme::SIGNAL
    } else {
        crate::theme::LIVE
    };
    let surface_label = placement.surface.as_deref().unwrap_or("free space");
    let clamp_note = placement
        .blocked_by
        .map_or(String::new(), |r| format!(" · avoided {}", r.label()));
    ui.label(
        RichText::new(format!(
            "At ({:.0}%, {:.0}%) · {} · legibility {:.0}%{}",
            editor.companion.position[0] * 100.0,
            editor.companion.position[1] * 100.0,
            surface_label,
            placement.legibility * 100.0,
            clamp_note
        ))
        .color(status_color)
        .small(),
    );

    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Move to clearest spot").clicked() {
            if let Some(spot) = editor.companion.safe_spots.first().cloned() {
                editor.apply_companion_command(CompanionCommand::Move {
                    x: Some(spot.x),
                    y: Some(spot.y),
                    surface: spot.surface,
                    size: None,
                    instant: false,
                });
            }
        }
        if ui.small_button("Return home").clicked() {
            let [hx, hy] = cfg.home;
            editor.apply_companion_command(CompanionCommand::Move {
                x: Some(hx),
                y: Some(hy),
                surface: None,
                size: None,
                instant: false,
            });
        }
        let mut follow = cfg.follow_camera;
        egui::ComboBox::from_label("Camera awareness")
            .selected_text(follow.label())
            .show_ui(ui, |ui| {
                for f in FollowCameraMode::ALL {
                    ui.selectable_value(&mut follow, f, f.label());
                }
            });
        if follow != cfg.follow_camera {
            editor.companion_settings(|c| c.follow_camera = follow);
        }
    });

    ui.add_space(6.0);
    crate::theme::section_header(ui, "Legibility & dead zones");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut editor.companion.show_dead_zones,
            "Show dead zones on canvas",
        );
        let mut mapped_only = cfg.stay_on_mapped_surfaces;
        if ui
            .checkbox(&mut mapped_only, "Stay on mapped surfaces")
            .changed()
        {
            editor.companion_settings(|c| c.stay_on_mapped_surfaces = mapped_only);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut avoid_blur = cfg.auto_avoid_blur;
        if ui
            .checkbox(&mut avoid_blur, "Auto-avoid blurry zones")
            .changed()
        {
            editor.companion_settings(|c| c.auto_avoid_blur = avoid_blur);
        }
        let mut max_blur = cfg.max_blur_px;
        if ui
            .add_enabled(
                avoid_blur,
                egui::Slider::new(&mut max_blur, 4.0..=32.0).suffix(" px blur"),
            )
            .changed()
        {
            editor.companion_settings(|c| c.max_blur_px = max_blur);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut avoid_shadow = cfg.auto_avoid_shadows;
        if ui
            .checkbox(&mut avoid_shadow, "Auto-avoid shadows")
            .changed()
        {
            editor.companion_settings(|c| c.auto_avoid_shadows = avoid_shadow);
        }
        let mut min_light = cfg.min_light;
        if ui
            .add_enabled(
                avoid_shadow,
                egui::Slider::new(&mut min_light, 0.05..=0.80).text("Min light"),
            )
            .changed()
        {
            editor.companion_settings(|c| c.min_light = min_light);
        }
    });

    if let Some(map) = &editor.companion.safe_map {
        let (blur_c, shadow_c, user_c) = map.dead_zone_counts();
        ui.label(
            RichText::new(format!(
                "Dead cells: {blur_c} too blurry · {shadow_c} shadowed · {user_c} user blocked · {} clean spots",
                editor.companion.safe_spots.len()
            ))
            .weak()
            .small(),
        );
    }

    // Quick button to block the currently selected surface (e.g. a window or TV monitor).
    let selected_surf = match &editor.selection {
        super::super::super::Selection::Surface { id, .. } => Some(id.clone()),
        _ => None,
    };
    ui.horizontal_wrapped(|ui| {
        if let Some(sid) = selected_surf {
            if ui.small_button(format!("Block surface {sid}")).clicked() {
                editor.companion_block_surface(&sid, DeadZoneReason::UserBlocked);
            }
        }
        if ui
            .small_button("+ Add center dead zone")
            .on_hover_text("Adds a sample dead zone rectangle; move/resize via API or project file")
            .clicked()
        {
            editor.apply_companion_command(CompanionCommand::AddDeadZone {
                label: "Keep-out zone".into(),
                rect: [0.35, 0.35, 0.30, 0.30],
                reason: DeadZoneReason::UserBlocked,
            });
        }
        if !cfg.dead_zones.is_empty() && ui.small_button("Clear dead zones").clicked() {
            editor.apply_companion_command(CompanionCommand::ClearDeadZones);
        }
    });

    let mut remove_zone = None;
    for z in &cfg.dead_zones {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} ({}) [{:.0}%, {:.0}% {}x{}%]",
                    z.label,
                    z.reason.label(),
                    z.rect[0] * 100.0,
                    z.rect[1] * 100.0,
                    z.rect[2] * 100.0,
                    z.rect[3] * 100.0,
                ))
                .small()
                .weak(),
            );
            if ui.small_button(format!("Remove zone {}", z.id)).clicked() {
                remove_zone = Some(z.id.clone());
            }
        });
    }
    if let Some(id) = remove_zone {
        editor.apply_companion_command(CompanionCommand::RemoveDeadZone(id));
    }

    ui.add_space(6.0);
    crate::theme::section_header(ui, "Developer plug-in (lumap.companion.v1)");
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Export Companion SDK…")
            .on_hover_text(
                "Saves companion_protocol.json, Python CompanionClient, Node ESM client, and README",
            )
            .clicked()
        {
            actions.export_companion_sdk = true;
        }
        if let Some(url) = editor.remote_url() {
            if ui.button("Copy Companion API URL").clicked() {
                ui.ctx().copy_text(format!("{url}/api/companion"));
            }
        }
    });
    if let Some(dir) = &editor.companion.last_sdk_export {
        ui.label(
            RichText::new(format!("Companion SDK saved to {}", dir.display()))
                .color(crate::theme::SIGNAL)
                .small(),
        );
    }
    ui.label(
        RichText::new(
            "Endpoints: GET /api/companion · POST /api/companion/{move,say,card,mood,avatar,dead_zones} · OSC /companion/{x,y,say,mood,surface,enabled}",
        )
        .weak()
        .small(),
    );
}

/// Draws the dead-zone heatmap, safe anchor spots, and floating AI Companion frame on the canvas.
pub fn canvas_overlay(ui: &egui::Ui, rect: Rect, clip: Rect, editor: &Editor) {
    if !editor.project.companion.enabled || !editor.companion.show_dead_zones {
        return;
    }
    let painter = ui.painter_at(clip);
    if let Some(map) = &editor.companion.safe_map {
        let cw = rect.width() / map.width.max(1) as f32;
        let ch = rect.height() / map.height.max(1) as f32;
        for iy in 0..map.height {
            for ix in 0..map.width {
                let state = map.cells[iy * map.width + ix];
                let fill = match state {
                    CellState::AutoBlur => crate::theme::SIGNAL.linear_multiply(0.14),
                    CellState::AutoShadow => Color32::from_rgba_unmultiplied(125, 95, 220, 44),
                    CellState::UserDeadZone => crate::theme::LIVE.linear_multiply(0.22),
                    CellState::Clear | CellState::Unmapped => continue,
                };
                let cell = Rect::from_min_size(
                    Pos2::new(rect.min.x + ix as f32 * cw, rect.min.y + iy as f32 * ch),
                    Vec2::new(cw, ch),
                );
                painter.rect_filled(cell, 0.0, fill);
            }
        }
    }

    for z in &editor.project.companion.dead_zones {
        let zr = Rect::from_min_size(
            Pos2::new(
                rect.min.x + z.rect[0] * rect.width(),
                rect.min.y + z.rect[1] * rect.height(),
            ),
            Vec2::new(z.rect[2] * rect.width(), z.rect[3] * rect.height()),
        );
        painter.rect_stroke(
            zr,
            3.0,
            Stroke::new(1.5, crate::theme::LIVE),
            egui::StrokeKind::Inside,
        );
        painter.text(
            zr.min + Vec2::new(4.0, 4.0),
            Align2::LEFT_TOP,
            &z.label,
            FontId::proportional(11.0),
            crate::theme::LIVE,
        );
    }

    for (idx, spot) in editor.companion.safe_spots.iter().take(4).enumerate() {
        let p = Pos2::new(
            rect.min.x + spot.x * rect.width(),
            rect.min.y + spot.y * rect.height(),
        );
        painter.circle_stroke(p, 6.0, Stroke::new(1.5, crate::theme::SIGNAL));
        if idx == 0 {
            painter.text(
                p + Vec2::new(8.0, -6.0),
                Align2::LEFT_CENTER,
                "Best AI spot",
                FontId::proportional(10.0),
                crate::theme::SIGNAL,
            );
        }
    }

    let [cx, cy] = editor.companion.position;
    let [sw, sh] = editor.companion.screen_size;
    let screen = Rect::from_center_size(
        Pos2::new(
            rect.min.x + cx * rect.width(),
            rect.min.y + cy * rect.height(),
        ),
        Vec2::new(sw * rect.width(), sh * rect.height()),
    );
    painter.rect_stroke(
        screen,
        6.0,
        Stroke::new(2.0, crate::theme::SIGNAL),
        egui::StrokeKind::Outside,
    );
    painter.text(
        screen.left_top() + Vec2::new(4.0, -14.0),
        Align2::LEFT_TOP,
        format!("AI: {}", editor.project.companion.name),
        FontId::proportional(11.0),
        crate::theme::SIGNAL,
    );
}
