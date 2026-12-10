//! Step 4, Show: the AI Companion card (`lumap.companion.v1`) and canvas dead-zone overlay.
//!
//! Lets users upload a face image or choose a procedural avatar, configure speech bubbles and OS
//! speech synthesis, manage blurry/shadowed/manual dead zones so the screen stays legible on any
//! mapped wall, track the room camera, and export a zero-dependency Python/Node SDK.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use lumap_core::companion::{
    AvatarStyle, CellState, CompanionCommand, CompanionMood, CompanionViewMode,
    CompanionVisionConfig, DeadZoneReason, FollowCameraMode, ZoneMaskStyle,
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

    identity_and_avatar_section(ui, editor, actions);
    speech_and_movement_section(ui, editor);
    legibility_and_dead_zones_section(ui, editor);
    vision_section(ui, editor);
    surface_policy_section(ui, editor);
    sdk_footer_section(ui, editor, actions);
}

fn identity_and_avatar_section(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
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
}

fn speech_and_movement_section(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.companion.clone();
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
}

fn legibility_and_dead_zones_section(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.companion.clone();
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
        let mut avoid_clutter = cfg.auto_avoid_clutter;
        if ui
            .checkbox(&mut avoid_clutter, "Auto-avoid cluttered areas")
            .changed()
        {
            editor.companion_settings(|c| c.auto_avoid_clutter = avoid_clutter);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut pause_show = cfg.pause_during_show;
        if ui
            .checkbox(&mut pause_show, "Pause during running shows")
            .changed()
        {
            editor.companion_settings(|c| c.pause_during_show = pause_show);
        }
        let mut adaptive = cfg.adaptive_text_scale;
        if ui
            .checkbox(&mut adaptive, "Adaptive text size on soft walls")
            .changed()
        {
            editor.companion_settings(|c| c.adaptive_text_scale = adaptive);
        }
        let mut idle_sleep = cfg.idle_sleep_seconds;
        ui.label("Idle sleep (s)");
        if ui
            .add(
                egui::DragValue::new(&mut idle_sleep)
                    .range(0.0..=3600.0)
                    .speed(1.0),
            )
            .on_hover_text("Seconds of inactivity before mood switches to Sleepy (0 = off)")
            .changed()
        {
            editor.companion_settings(|c| c.idle_sleep_seconds = idle_sleep);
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
                "Dead cells: {blur_c} too blurry · {shadow_c} shadowed · {user_c} blocked · {} clean spots",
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
}

fn sdk_footer_section(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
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
            "Endpoints: GET /api/companion · GET /api/companion/{view.png,zones,events} · POST /api/companion/{move,say,card,mood,avatar,dead_zones,vision,surfaces} · OSC /companion/{x,y,say,mood,surface,enabled}",
        )
        .weak()
        .small(),
    );
}

fn vision_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, "What your AI sees (Simulated view & masking)");
    let mut cfg = editor.project.companion.vision.clone();
    let mut allow_cam = editor.project.companion.allow_camera_view;
    let mut allow_override = editor.project.companion.allow_ai_vision_override;

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut cfg.enabled, "Enable AI vision feed");
        let mut mode = cfg.mode;
        egui::ComboBox::from_label("AI View Mode")
            .selected_text(mode.label())
            .show_ui(ui, |ui| {
                for m in CompanionViewMode::ALL {
                    ui.selectable_value(&mut mode, m, m.label());
                }
            });
        cfg.mode = mode;
    });

    if matches!(
        cfg.mode,
        CompanionViewMode::SimulatedWall | CompanionViewMode::SplitCompare
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut cfg.simulate_blur, "Simulate focus blur");
            ui.checkbox(&mut cfg.simulate_shadows, "Simulate shadows");
            ui.checkbox(&mut cfg.simulate_washout, "Simulate room washout");
        });
    }

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut cfg.mask_blurry_zones, "Leave out blurry zones");
        ui.checkbox(&mut cfg.mask_shadow_zones, "Leave out shadowed zones");
        ui.checkbox(&mut cfg.mask_user_dead_zones, "Mask user dead zones");
        ui.checkbox(&mut cfg.mask_unmapped_areas, "Mask unmapped areas");
    });

    ui.horizontal_wrapped(|ui| {
        let mut fill = cfg.mask_fill;
        egui::ComboBox::from_label("Mask fill")
            .selected_text(fill.label())
            .show_ui(ui, |ui| {
                for f in ZoneMaskStyle::ALL {
                    ui.selectable_value(&mut fill, f, f.label());
                }
            });
        cfg.mask_fill = fill;

        let res_label = format!("{}×{}", cfg.width, cfg.height);
        let mut res = (cfg.width, cfg.height);
        egui::ComboBox::from_label("Resolution")
            .selected_text(res_label)
            .show_ui(ui, |ui| {
                for (w, h) in [(320, 180), (640, 360), (960, 540), (1280, 720)] {
                    ui.selectable_value(&mut res, (w, h), format!("{w}×{h}"));
                }
            });
        (cfg.width, cfg.height) = res;
    });

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut cfg.include_self, "Include AI's own face/bubble");
        ui.checkbox(&mut cfg.annotate_surfaces, "Outline mapped surfaces");
        ui.checkbox(&mut cfg.annotate_dead_zones, "Outline dead zones");
        ui.checkbox(&mut cfg.annotate_safe_spots, "Mark safe spots");
    });

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut allow_cam, "Allow AI to access live camera");
        ui.checkbox(&mut allow_override, "Let external AI override view filters");
    });

    if cfg != editor.project.companion.vision
        || allow_cam != editor.project.companion.allow_camera_view
        || allow_override != editor.project.companion.allow_ai_vision_override
    {
        editor.companion_settings(|c| {
            c.vision = cfg.clone();
            c.allow_camera_view = allow_cam;
            c.allow_ai_vision_override = allow_override;
        });
    }

    vision_preview(ui, editor, &cfg);
}

fn surface_policy_section(ui: &mut egui::Ui, editor: &mut Editor) {
    let Some(out_id) = editor.companion_projector() else {
        return;
    };
    let surface_ids: Vec<String> = editor
        .companion_surface_rects(&out_id)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    if surface_ids.is_empty() {
        return;
    }
    let allowed = editor.project.companion.allowed_surfaces.clone();
    let blocked = editor.project.companion.blocked_surfaces.clone();
    let mut new_allow = allowed.clone();
    let mut new_block = blocked.clone();

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Surface access:").small().weak());
        if (!allowed.is_empty() || !blocked.is_empty())
            && ui.small_button("Reset surface filters").clicked()
        {
            new_allow.clear();
            new_block.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        for sid in &surface_ids {
            let is_allowed = allowed.iter().any(|a| a == sid);
            let is_blocked = blocked.iter().any(|b| b == sid);
            ui.label(RichText::new(sid).small());
            if ui
                .selectable_label(is_allowed, format!("Allow {sid}"))
                .clicked()
            {
                if is_allowed {
                    new_allow.retain(|a| a != sid);
                } else {
                    new_allow.push(sid.clone());
                    new_block.retain(|b| b != sid);
                }
            }
            if ui
                .selectable_label(is_blocked, format!("Block {sid}"))
                .clicked()
            {
                if is_blocked {
                    new_block.retain(|b| b != sid);
                } else {
                    new_block.push(sid.clone());
                    new_allow.retain(|a| a != sid);
                }
            }
        }
    });
    if new_allow != allowed || new_block != blocked {
        editor.companion_settings(|c| {
            c.allowed_surfaces = new_allow;
            c.blocked_surfaces = new_block;
        });
    }
}

fn vision_preview(ui: &mut egui::Ui, editor: &mut Editor, cfg: &CompanionVisionConfig) {
    let header = egui::CollapsingHeader::new("Preview what your AI sees")
        .default_open(editor.companion.show_ai_view_preview);
    header.show(ui, |ui| {
        if !cfg.enabled {
            ui.label(RichText::new("AI vision feed is disabled.").weak().small());
            return;
        }
        let stamp = (
            cfg.clone(),
            editor.companion.position,
            editor.project.companion.allowed_surfaces.clone(),
            editor.project.companion.blocked_surfaces.clone(),
            editor.project.companion.dead_zones.len(),
        );
        let tex_key = ui.make_persistent_id("lumap-ai-view-tex");
        let time_key = ui.make_persistent_id("lumap-ai-view-at");
        let stamp_key = ui.make_persistent_id("lumap-ai-view-stamp");
        let now = std::time::Instant::now();
        let prev_at: Option<std::time::Instant> = ui.data(|d| d.get_temp(time_key));
        let prev_stamp: Option<Vec<u8>> = ui.data(|d| d.get_temp(stamp_key));
        let cur_stamp = serde_json::to_vec(&stamp).unwrap_or_default();
        let stale = prev_at.is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(400))
            || prev_stamp.as_ref() != Some(&cur_stamp);
        if stale {
            let mut preview_cfg = cfg.clone();
            preview_cfg.width = preview_cfg.width.min(320);
            preview_cfg.height = preview_cfg.height.min(180);
            match crate::editor::state::companion_view::render_companion_view(
                editor,
                None,
                &preview_cfg,
            ) {
                Ok(img) => {
                    let cimg = egui::ColorImage::from_rgba_unmultiplied(
                        [img.width() as usize, img.height() as usize],
                        img.as_raw(),
                    );
                    let tex = ui.ctx().load_texture(
                        "lumap-ai-view-preview",
                        cimg,
                        egui::TextureOptions::LINEAR,
                    );
                    ui.data_mut(|d| {
                        d.insert_temp(tex_key, tex);
                        d.insert_temp(time_key, now);
                        d.insert_temp(stamp_key, cur_stamp);
                    });
                }
                Err(err) => {
                    ui.label(RichText::new(err).weak().small());
                }
            }
        }
        let tex: Option<egui::TextureHandle> = ui.data(|d| d.get_temp(tex_key));
        if let Some(tex) = tex {
            let max_w = ui.available_width().clamp(160.0, 340.0);
            let aspect = (cfg.height.max(1) as f32) / (cfg.width.max(1) as f32);
            ui.image(egui::load::SizedTexture::new(
                tex.id(),
                Vec2::new(max_w, (max_w * aspect).max(60.0)),
            ));
        }
    });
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
                    CellState::AutoShadow => crate::theme::OVERLAY_SHADOW.linear_multiply(0.18),
                    CellState::AutoClutter => crate::theme::OVERLAY_CLUTTER.linear_multiply(0.18),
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
