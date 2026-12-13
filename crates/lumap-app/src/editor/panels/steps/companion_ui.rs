//! Step 4, Show: the AI Companion card (`lumap.companion.v1`).
//!
//! Lets users upload a face image or choose a procedural avatar, configure speech bubbles and OS
//! speech synthesis, manage blurry/shadowed/manual dead zones so the screen stays legible on any
//! mapped wall, track the room camera, preview what the AI sees off-thread, and export the SDK.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use lumap_core::companion::{
    AvatarStyle, CompanionCommand, CompanionConfig, CompanionMood, CompanionViewMode,
    CompanionVisionConfig, DeadZoneReason, FollowCameraMode, ZoneMaskStyle,
};
use std::sync::mpsc;

pub use super::companion_canvas::canvas_overlay;

/// Pill text and highlight flag for the AI Companion card.
pub fn pill(editor: &Editor) -> (String, bool) {
    match editor.stage_state().companion_status {
        crate::editor::state::stage::CompanionStatus::Off => ("Off".into(), false),
        crate::editor::state::stage::CompanionStatus::SuppressedBy(by) => {
            (format!("Paused ({by})"), false)
        }
        crate::editor::state::stage::CompanionStatus::Active => {
            if editor.companion.camera_person.is_some() {
                ("Tracking".into(), true)
            } else {
                ("Active".into(), true)
            }
        }
    }
}

/// The AI Companion card body.
pub fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    _state: &mut PanelState,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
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

    let mut enabled = editor.project.companion.enabled;
    if ui
        .checkbox(&mut enabled, "Enable AI Companion")
        .on_hover_text("Project the floating AI screen over the target projector")
        .changed()
    {
        editor.apply_companion_command(CompanionCommand::SetEnabled(enabled));
    }

    if !enabled {
        ui.label(
            RichText::new(
                "Enable AI Companion to configure its face, dead zones, and vision feed.",
            )
            .weak()
            .small(),
        );
        egui::CollapsingHeader::new("Companion setup (disabled)")
            .id_salt("lumap-companion-disabled-drawer")
            .default_open(false)
            .show(ui, |ui| {
                ui.add_enabled_ui(false, |ui| {
                    identity_and_avatar_section(ui, editor, actions);
                    sdk_footer_section(ui, editor, actions);
                });
            });
        return;
    }

    if let crate::editor::state::stage::CompanionStatus::SuppressedBy(by) =
        editor.stage_state().companion_status
    {
        ui.label(
            RichText::new(format!(
                "AI Companion is suppressed while {by} owns the wall."
            ))
            .color(crate::theme::LIVE)
            .small(),
        );
    }

    identity_and_avatar_section(ui, editor, actions);
    speech_and_movement_section(ui, editor);
    legibility_and_dead_zones_section(ui, editor, comp_ui);
    vision_section(ui, editor, comp_ui);
    surface_policy_section(ui, editor);
    sdk_footer_section(ui, editor, actions);
}

fn identity_and_avatar_section(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let cfg = editor.project.companion.clone();

    ui.horizontal_wrapped(|ui| {
        avatar_thumbnail(ui, &cfg);
        let lbl = ui.label("Assistant name");
        let mut name = cfg.name.clone();
        let name_r = ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(130.0))
            .labelled_by(lbl.id);
        if name_r.changed() {
            editor.companion_settings_live(false, |c| c.name = name);
        }
        if name_r.lost_focus() {
            editor.commit();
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
        let col_r = ui.color_edit_button_rgba_unmultiplied(&mut col);
        if col_r.changed() {
            editor.companion_settings_live(false, |c| c.accent = col);
        }
        super::super::finish_drag(editor, &col_r);
    });
    if !cfg.avatar_path.trim().is_empty() {
        let short = std::path::Path::new(&cfg.avatar_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&cfg.avatar_path);
        ui.label(RichText::new(format!("Face image: {short}")).weak().small());
    }
}

fn avatar_thumbnail(ui: &mut egui::Ui, cfg: &CompanionConfig) {
    let size = Vec2::splat(34.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "Companion avatar preview")
    });
    let accent = Color32::from_rgba_unmultiplied(
        (cfg.accent[0] * 255.0).round() as u8,
        (cfg.accent[1] * 255.0).round() as u8,
        (cfg.accent[2] * 255.0).round() as u8,
        255,
    );
    let path = cfg.avatar_path.trim();
    if !path.is_empty() {
        let path_key = ui.make_persistent_id("lumap-companion-avatar-path");
        let res_key = ui.make_persistent_id("lumap-companion-avatar-res");
        let prev_path: Option<String> = ui.data(|d| d.get_temp(path_key));
        if prev_path.as_deref() != Some(path) {
            let outcome = load_circular_avatar_texture(ui.ctx(), path);
            ui.data_mut(|d| {
                d.insert_temp(path_key, path.to_string());
                d.insert_temp(res_key, outcome);
            });
        }
        if let Some(Ok(tex)) =
            ui.data(|d| d.get_temp::<Result<egui::TextureHandle, String>>(res_key))
        {
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            ui.painter().circle_stroke(
                rect.center(),
                rect.width() * 0.48,
                Stroke::new(1.5, accent),
            );
            return;
        }
    }
    let p = ui.painter();
    p.circle_filled(rect.center(), rect.width() * 0.48, crate::theme::INK);
    p.circle_stroke(rect.center(), rect.width() * 0.48, Stroke::new(1.6, accent));
    p.circle_filled(
        rect.center() + Vec2::new(-5.0, -2.0),
        2.2,
        crate::theme::TEXT,
    );
    p.circle_filled(
        rect.center() + Vec2::new(5.0, -2.0),
        2.2,
        crate::theme::TEXT,
    );
    p.line_segment(
        [
            rect.center() + Vec2::new(-5.0, 5.0),
            rect.center() + Vec2::new(5.0, 5.0),
        ],
        Stroke::new(1.6, accent),
    );
}

fn load_circular_avatar_texture(
    ctx: &egui::Context,
    path: &str,
) -> Result<egui::TextureHandle, String> {
    let img = image::open(path).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = img.dimensions();
    let side = w.min(h).max(1);
    let ox = (w - side) / 2;
    let oy = (h - side) / 2;
    let out_px = 48u32;
    let mut pixels = Vec::with_capacity((out_px * out_px) as usize);
    let half = out_px as f32 * 0.5;
    for y in 0..out_px {
        for x in 0..out_px {
            let dx = x as f32 + 0.5 - half;
            let dy = y as f32 + 0.5 - half;
            if dx * dx + dy * dy > (half - 0.5) * (half - 0.5) {
                pixels.push(Color32::TRANSPARENT);
                continue;
            }
            let sx = ox + (x * side) / out_px;
            let sy = oy + (y * side) / out_px;
            let px = img.get_pixel(sx.min(w - 1), sy.min(h - 1));
            pixels.push(Color32::from_rgba_unmultiplied(px[0], px[1], px[2], px[3]));
        }
    }
    let cimg = egui::ColorImage {
        size: [out_px as usize, out_px as usize],
        source_size: Vec2::splat(out_px as f32),
        pixels,
    };
    Ok(ctx.load_texture(
        "lumap-companion-avatar-thumb",
        cimg,
        egui::TextureOptions::LINEAR,
    ))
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
        let r = ui.add(egui::Slider::new(&mut size, 0.10..=0.50).text("Screen size"));
        if r.changed() {
            editor.companion_settings_live(false, |c| c.screen_size = [size, size]);
        }
        if r.drag_stopped() || r.lost_focus() {
            editor.commit();
        }
        if ui.checkbox(&mut speak_audio, "Speak aloud (TTS)").changed() {
            editor.companion_settings(|c| c.speak_audio = speak_audio);
        }
    });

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
            draft.clear();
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

#[allow(clippy::too_many_lines)]
fn legibility_and_dead_zones_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
) {
    let cfg = editor.project.companion.clone();
    ui.add_space(6.0);
    crate::theme::section_header(ui, "Legibility & dead zones");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut comp_ui.show_dead_zones, "Show dead zones on canvas");
        ui.toggle_value(&mut comp_ui.draw_dead_zone, "Draw dead zone on canvas")
            .on_hover_text("Click and drag on the canvas to mark a keep-out rectangle");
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
        let idle_lbl = ui.label("Idle sleep (s)");
        let idle_resp = ui
            .add(
                egui::DragValue::new(&mut idle_sleep)
                    .range(0.0..=3600.0)
                    .speed(1.0),
            )
            .labelled_by(idle_lbl.id)
            .on_hover_text("Seconds of inactivity before mood switches to Sleepy (0 = off)");
        if idle_resp.changed() {
            editor.companion_settings_live(false, |c| c.idle_sleep_seconds = idle_sleep);
        }
        if idle_resp.drag_stopped() || idle_resp.lost_focus() {
            editor.commit();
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
        let blur_resp = ui.add_enabled(
            avoid_blur,
            egui::Slider::new(&mut max_blur, 4.0..=32.0).suffix(" px blur"),
        );
        blur_resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Slider, true, "Maximum blur threshold")
        });
        if blur_resp.changed() {
            editor.companion_settings_live(false, |c| c.max_blur_px = max_blur);
        }
        if blur_resp.drag_stopped() || blur_resp.lost_focus() {
            editor.commit();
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
        let light_resp = ui.add_enabled(
            avoid_shadow,
            egui::Slider::new(&mut min_light, 0.05..=0.80).text("Min light"),
        );
        if light_resp.changed() {
            editor.companion_settings_live(false, |c| c.min_light = min_light);
        }
        if light_resp.drag_stopped() || light_resp.lost_focus() {
            editor.commit();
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

    // Inline mapped-surface picker so any surface can be blocked right from Step 4.
    let surface_ids: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    if !surface_ids.is_empty() {
        let pick_key = ui.make_persistent_id("lumap-companion-block-surface-pick");
        let mut pick: String = ui
            .data(|d| d.get_temp(pick_key))
            .unwrap_or_else(|| surface_ids[0].clone());
        if !surface_ids.contains(&pick) {
            pick = surface_ids[0].clone();
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_label("Surface to block")
                .selected_text(pick.clone())
                .width(120.0)
                .show_ui(ui, |ui| {
                    for sid in &surface_ids {
                        ui.selectable_value(&mut pick, sid.clone(), sid.as_str());
                    }
                });
            if ui.small_button("Block surface").clicked() {
                editor.companion_block_surface(&pick, DeadZoneReason::UserBlocked);
            }
        });
        ui.data_mut(|d| d.insert_temp(pick_key, pick));
    }

    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button("+ Add center dead zone")
            .on_hover_text("Adds a sample dead zone rectangle; drag/resize directly on the canvas or edit below")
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
    let mut edited_zone: Option<(usize, String, DeadZoneReason, [f32; 4])> = None;
    let mut zone_commit = false;
    for (idx, z) in cfg.dead_zones.iter().enumerate() {
        ui.push_id(&z.id, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut label = z.label.clone();
                let mut reason = z.reason;
                let mut rect = z.rect;
                let lbl_r = ui.add(egui::TextEdit::singleline(&mut label).desired_width(92.0));
                lbl_r.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::TextInput,
                        true,
                        format!("Dead zone {} label", z.id),
                    )
                });
                zone_commit |= lbl_r.lost_focus();
                egui::ComboBox::from_id_salt(("dz-reason", &z.id))
                    .selected_text(reason.label())
                    .width(92.0)
                    .show_ui(ui, |ui| {
                        for r in [
                            DeadZoneReason::UserBlocked,
                            DeadZoneReason::Window,
                            DeadZoneReason::Private,
                            DeadZoneReason::TooBlurry,
                            DeadZoneReason::Shadow,
                            DeadZoneReason::Clutter,
                        ] {
                            ui.selectable_value(&mut reason, r, r.label());
                        }
                    })
                    .response
                    .widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::ComboBox,
                            true,
                            format!("Dead zone {} reason", z.id),
                        )
                    });
                for (c_idx, cname, max_v) in [
                    (0usize, "X", (1.0 - rect[2]).max(0.01)),
                    (1usize, "Y", (1.0 - rect[3]).max(0.01)),
                    (2usize, "W", (1.0 - rect[0]).max(0.04)),
                    (3usize, "H", (1.0 - rect[1]).max(0.04)),
                ] {
                    let mut pct = rect[c_idx] * 100.0;
                    let r = ui.add(
                        egui::DragValue::new(&mut pct)
                            .range(0.0..=(max_v * 100.0))
                            .speed(0.5)
                            .suffix("%"),
                    );
                    r.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::SpinButton,
                            true,
                            format!("Dead zone {} {cname}", z.id),
                        )
                    });
                    if r.changed() {
                        rect[c_idx] = (pct / 100.0).clamp(0.0, max_v);
                    }
                    zone_commit |= r.drag_stopped() || r.lost_focus();
                }
                let rem = ui.small_button("Remove");
                rem.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("Remove zone {}", z.id),
                    )
                });
                if rem.clicked() {
                    remove_zone = Some(z.id.clone());
                }
                if label != z.label || reason != z.reason || rect != z.rect {
                    edited_zone = Some((idx, label, reason, rect));
                }
            });
        });
    }
    if let Some((idx, label, reason, rect)) = edited_zone {
        let commit_now = reason != cfg.dead_zones[idx].reason || zone_commit;
        editor.companion_settings_live(commit_now, |c| {
            if let Some(z) = c.dead_zones.get_mut(idx) {
                z.label = label;
                z.reason = reason;
                z.rect = rect;
            }
        });
    } else if zone_commit {
        editor.commit();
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
        if let Some(url) = editor.remote_base_url() {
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

fn vision_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
) {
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

    vision_preview(ui, editor, comp_ui, &cfg);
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
    egui::CollapsingHeader::new(format!("Surface policy ({} surfaces)", surface_ids.len()))
        .id_salt("lumap-companion-surface-policy")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Surface access:").small().weak());
                if (!allowed.is_empty() || !blocked.is_empty())
                    && ui.small_button("Reset surface filters").clicked()
                {
                    new_allow.clear();
                    new_block.clear();
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("lumap-companion-surfaces-scroll")
                .auto_shrink([false, true])
                .max_height(160.0)
                .show(ui, |ui| {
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
                });
        });
    if new_allow != allowed || new_block != blocked {
        editor.companion_settings(|c| {
            c.allowed_surfaces = new_allow;
            c.blocked_surfaces = new_block;
        });
    }
}

#[derive(Clone, PartialEq)]
struct PreviewStamp {
    cfg: lumap_core::companion::CompanionVisionConfig,
    pos: [f32; 2],
    allowed: Vec<String>,
    blocked: Vec<String>,
    dead_zones: usize,
}

#[derive(Clone)]
struct AsyncPreviewRx<T> {
    rx: std::sync::Arc<std::sync::Mutex<mpsc::Receiver<(T, Result<image::RgbaImage, String>)>>>,
}

fn vision_preview(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    cfg: &CompanionVisionConfig,
) {
    let header = egui::CollapsingHeader::new("Preview what your AI sees")
        .default_open(comp_ui.show_ai_view_preview);
    header.show(ui, |ui| {
        if !cfg.enabled {
            ui.label(RichText::new("AI vision feed is disabled.").weak().small());
            return;
        }
        if editor.power.pause_previews && !editor.show_mode {
            ui.label(RichText::new("Preview paused in Eco mode.").weak().small());
            return;
        }
        let tex_key = ui.make_persistent_id("lumap-ai-view-tex");
        let err_key = ui.make_persistent_id("lumap-ai-view-err");
        let time_key = ui.make_persistent_id("lumap-ai-view-at");
        let stamp_key = ui.make_persistent_id("lumap-ai-view-stamp");
        let rx_key = ui.make_persistent_id("lumap-ai-view-rx");

        // Poll any finished background preview render without blocking egui paint.
        let mut inflight: Option<AsyncPreviewRx<PreviewStamp>> = ui.data(|d| d.get_temp(rx_key));
        if let Some(holder) = &inflight {
            let received = holder.rx.lock().ok().and_then(|rx| rx.try_recv().ok());
            if let Some((done_stamp, res)) = received {
                ui.data_mut(|d| {
                    d.remove::<AsyncPreviewRx<PreviewStamp>>(rx_key);
                    d.insert_temp(stamp_key, done_stamp);
                    d.insert_temp(time_key, std::time::Instant::now());
                    match res {
                        Ok(img) => {
                            let cimg = egui::ColorImage::from_rgba_unmultiplied(
                                [img.width() as usize, img.height() as usize],
                                img.as_raw(),
                            );
                            if let Some(mut tex) = d.get_temp::<egui::TextureHandle>(tex_key) {
                                tex.set(cimg, egui::TextureOptions::LINEAR);
                                d.insert_temp(tex_key, tex);
                            } else {
                                let tex = ui.ctx().load_texture(
                                    "lumap-ai-view-preview",
                                    cimg,
                                    egui::TextureOptions::LINEAR,
                                );
                                d.insert_temp(tex_key, tex);
                            }
                            d.remove::<String>(err_key);
                        }
                        Err(err) => {
                            d.insert_temp(err_key, err);
                        }
                    }
                });
                inflight = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(40));
            }
        }

        let cur_stamp = PreviewStamp {
            cfg: cfg.clone(),
            pos: editor.companion.position,
            allowed: editor.project.companion.allowed_surfaces.clone(),
            blocked: editor.project.companion.blocked_surfaces.clone(),
            dead_zones: editor.project.companion.dead_zones.len(),
        };
        let prev_at: Option<std::time::Instant> = ui.data(|d| d.get_temp(time_key));
        let prev_stamp: Option<PreviewStamp> = ui.data(|d| d.get_temp(stamp_key));
        let stale = prev_at.is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(400))
            || prev_stamp.as_ref() != Some(&cur_stamp);
        if stale && inflight.is_none() {
            let mut preview_cfg = cfg.clone();
            preview_cfg.width = preview_cfg.width.min(320);
            preview_cfg.height = preview_cfg.height.min(180);
            match crate::editor::state::companion_view::snapshot_for_companion_view(
                editor,
                None,
                &preview_cfg,
            ) {
                Ok(snap) => {
                    let (tx, rx) = mpsc::channel();
                    let ctx = ui.ctx().clone();
                    let stamp_copy = cur_stamp.clone();
                    let _ = std::thread::Builder::new()
                        .name("lumap-ai-view".into())
                        .spawn(move || {
                            let res = crate::editor::state::companion_view::render_snapshot(snap);
                            let _ = tx.send((stamp_copy, res));
                            ctx.request_repaint();
                        });
                    ui.data_mut(|d| {
                        d.insert_temp(
                            rx_key,
                            AsyncPreviewRx::<PreviewStamp> {
                                rx: std::sync::Arc::new(std::sync::Mutex::new(rx)),
                            },
                        );
                    });
                }
                Err(err) => {
                    ui.data_mut(|d| d.insert_temp(err_key, err));
                }
            }
        }

        if let Some(err) = ui.data(|d| d.get_temp::<String>(err_key)) {
            ui.label(RichText::new(err).weak().small());
        } else if let Some(tex) = ui.data(|d| d.get_temp::<egui::TextureHandle>(tex_key)) {
            let max_w = ui.available_width().clamp(160.0, 340.0);
            let aspect = (cfg.height.max(1) as f32) / (cfg.width.max(1) as f32);
            ui.image(egui::load::SizedTexture::new(
                tex.id(),
                Vec2::new(max_w, (max_w * aspect).max(60.0)),
            ));
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Rendering preview…").weak().small());
            });
        }
    });
}
