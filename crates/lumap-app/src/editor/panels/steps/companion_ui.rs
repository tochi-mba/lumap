//! Step 4, Show: the AI Companion card (`lumap.companion.v1`).
//!
//! Lets users upload a face image or choose a procedural avatar, configure speech bubbles and OS
//! speech synthesis, manage blurry/shadowed/manual dead zones so the screen stays legible on any
//! mapped wall, track the room camera, preview what the AI sees off-thread, and export the SDK.

#[path = "companion_pins_ui.rs"]
pub mod companion_pins_ui;

use super::super::super::Editor;
use super::super::missing::{self, Step, Want};
use super::super::{Actions, PanelState};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use lumap_core::companion::{
    AvatarStyle, CompanionCommand, CompanionConfig, CompanionMood, DeadZoneReason, FollowCameraMode,
};

pub use super::companion_canvas::{canvas_overlay, companion_targets_output};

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
    state: &mut PanelState,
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
        settings_while_off(ui, editor, actions);
        return;
    }

    if let crate::editor::state::stage::CompanionStatus::SuppressedBy(by) =
        editor.stage_state().companion_status
    {
        crate::theme::notice(
            ui,
            &format!("Paused while {by} is using the wall."),
            crate::theme::Notice::Careful,
        );
    }
    if let Some(warn) = editor.companion.voice.status_warning() {
        crate::theme::notice(
            ui,
            &format!("{warn} -- showing speech bubbles only until voice recovers."),
            crate::theme::Notice::Careful,
        );
    }
    if editor.companion_bubble_suppressed() {
        crate::theme::notice(
            ui,
            "Speech bubbles are paused here -- no mapped surface is wide enough to read comfortably.",
            crate::theme::Notice::Careful,
        );
    }

    let cfg = editor.project.companion.clone();
    ui.horizontal_wrapped(|ui| {
        super::companion_menu::around(ui, editor, actions, |ui| avatar_thumbnail(ui, &cfg));
        let surface_label = editor
            .companion
            .last_placement
            .surface
            .as_deref()
            .unwrap_or("free space");
        ui.vertical(|ui| {
            ui.strong(super::companion_tell_ui::companion_display_name(editor));
            ui.label(
                RichText::new(format!(
                    "{} · {surface_label}",
                    editor.companion.mood.label()
                ))
                .weak()
                .small(),
            );
        });
    });

    super::companion_tell_ui::talk_section(ui, editor);
    ui.add_space(4.0);
    egui::CollapsingHeader::new("More")
        .id_salt("lumap-companion-more")
        .default_open(false)
        .show(ui, |ui| {
            speech_box(ui, editor);
            ui.add_space(4.0);
            super::companion_studio::studio(ui, editor, state, comp_ui, actions);
        });
}

/// Name, projector, face image, style and accent colour.
pub(super) fn identity_and_avatar_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    actions: &mut Actions,
) {
    let cfg = editor.project.companion.clone();

    ui.horizontal_wrapped(|ui| {
        if !cfg.enabled {
            super::companion_menu::around(ui, editor, actions, |ui| avatar_thumbnail(ui, &cfg));
        }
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
    crate::theme::section_header(ui, "Face and mood");
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Upload face image…")
            .on_hover_text("Pick a PNG or JPEG portrait for your assistant's face")
            .clicked()
        {
            actions.pick_companion_avatar = true;
        }
        if !cfg.avatar_path.trim().is_empty()
            && crate::theme::danger_button_small(ui, "Clear face")
                .on_hover_text("Return to the procedural animated avatar face")
                .clicked()
        {
            editor.apply_companion_command(CompanionCommand::SetAvatar(String::new()));
        }
        let mut style = cfg.avatar_style;
        egui::ComboBox::from_label("Avatar style")
            .selected_text(style.label())
            .show_ui(ui, |ui| {
                for s in AvatarStyle::ALL {
                    ui.selectable_value(&mut style, s, s.label());
                }
            })
            .response
            .on_hover_text("Choose how the procedural avatar face looks");
        if style != cfg.avatar_style {
            editor.companion_settings(|c| c.avatar_style = style);
        }
        let accent_lbl = ui.label("Accent colour");
        let mut col = cfg.accent;
        let col_r = ui
            .color_edit_button_rgba_unmultiplied(&mut col)
            .labelled_by(accent_lbl.id)
            .on_hover_text("Tint colour for the companion's glow ring, eyes, and bubble border");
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
        if let Some(tex) = resolve_avatar_texture_off_thread(ui, path) {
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

#[derive(Clone, Default)]
struct AvatarDecodeJob {
    state: std::sync::Arc<std::sync::Mutex<AvatarDecodeState>>,
}

#[derive(Default)]
struct AvatarDecodeState {
    path: String,
    decoded: Option<Result<egui::ColorImage, String>>,
    texture: Option<Result<egui::TextureHandle, String>>,
}

fn resolve_avatar_texture_off_thread(ui: &egui::Ui, path: &str) -> Option<egui::TextureHandle> {
    let job_key = ui.make_persistent_id("lumap-companion-avatar-job");
    let job: AvatarDecodeJob = ui.data_mut(|d| {
        d.get_temp_mut_or_default::<AvatarDecodeJob>(job_key)
            .clone()
    });
    let mut need_spawn = false;
    let mut ready_pixels = None;
    if let Ok(mut guard) = job.state.lock() {
        if guard.path != path {
            guard.path = path.to_string();
            guard.decoded = None;
            guard.texture = None;
            need_spawn = true;
        } else if guard.texture.is_none() {
            ready_pixels = guard.decoded.take();
        }
    }
    if need_spawn {
        let arc = job.state.clone();
        let path_owned = path.to_string();
        let ctx = ui.ctx().clone();
        let _ = std::thread::Builder::new()
            .name("lumap-avatar-decode".into())
            .spawn(move || {
                let outcome = decode_circular_avatar_pixels(&path_owned);
                if let Ok(mut guard) = arc.lock() {
                    if guard.path == path_owned {
                        guard.decoded = Some(outcome);
                    }
                }
                ctx.request_repaint();
            });
    }
    if let Some(decoded) = ready_pixels {
        let tex_res = decoded.map(|cimg| {
            ui.ctx().load_texture(
                "lumap-companion-avatar-thumb",
                cimg,
                egui::TextureOptions::LINEAR,
            )
        });
        if let Ok(mut guard) = job.state.lock() {
            if guard.path == path {
                guard.texture = Some(tex_res);
            }
        }
    }
    job.state
        .lock()
        .ok()
        .and_then(|g| g.texture.as_ref().and_then(|r| r.as_ref().ok().cloned()))
}

fn decode_circular_avatar_pixels(path: &str) -> Result<egui::ColorImage, String> {
    // The show names it: a share or an address is refused before anything touches it.
    let img = lumap_sources::local_path::open_image(path)?.to_rgba8();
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
    Ok(egui::ColorImage {
        size: [out_px as usize, out_px as usize],
        source_size: Vec2::splat(out_px as f32),
        pixels,
    })
}

/// Mood and screen size.
pub(super) fn mood_and_size(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.companion.clone();
    let mut mood = editor.companion.mood;
    let mut size = cfg.screen_size[0];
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
    });
}

/// The speech bubble box.
pub(super) fn speech_box(ui: &mut egui::Ui, editor: &mut Editor) {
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
}

/// Where it is now, the move buttons and camera awareness.
pub(super) fn placement_and_moves(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.companion.clone();
    let placement = &editor.companion.last_placement;
    let status_color = if placement.legibility >= 0.65 {
        crate::theme::SIGNAL
    } else {
        crate::theme::TEXT
    };
    let surface_label = placement.surface.as_deref().unwrap_or("free space");
    let clamp_note = placement
        .blocked_by
        .map_or(String::new(), |r| format!(" · avoided {}", r.label()));
    let legibility_text = if placement.legibility_known {
        format!(
            "At ({:.0}%, {:.0}%) · {} · legibility {:.0}%{}",
            editor.companion.position[0] * 100.0,
            editor.companion.position[1] * 100.0,
            surface_label,
            placement.legibility * 100.0,
            clamp_note
        )
    } else {
        format!(
            "At ({:.0}%, {:.0}%) · {} · Not scanned: I cannot tell what is sharp{}",
            editor.companion.position[0] * 100.0,
            editor.companion.position[1] * 100.0,
            surface_label,
            clamp_note
        )
    };
    ui.label(RichText::new(legibility_text).color(status_color).small());

    if editor.companion.face_dimmed {
        crate::theme::notice(
            ui,
            "Face light dimmed -- someone stepped in front of the companion.",
            crate::theme::Notice::Careful,
        );
    }
    if let Some(perch) = &editor.companion.active_perch {
        ui.label(
            RichText::new(format!(
                "Resting on scanned ledge ({:.0}%-{:.0}% across at {:.0}% height)",
                perch.x0 * 100.0,
                perch.x1 * 100.0,
                perch.y * 100.0
            ))
            .color(crate::theme::SIGNAL)
            .small(),
        );
    }

    placement_action_buttons(ui, editor, &cfg);
}

/// The companion's settings while it is off: greyed out, under the button that turns it on.
fn settings_while_off(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    egui::CollapsingHeader::new("Companion setup (disabled)")
        .id_salt("lumap-companion-disabled-drawer")
        .default_open(false)
        .show(ui, |ui| {
            if missing::fix(ui, editor.show_mode, TURN_ON, "change these") {
                editor.apply_companion_command(CompanionCommand::SetEnabled(true));
            }
            ui.add_enabled_ui(false, |ui| {
                identity_and_avatar_section(ui, editor, actions);
                egui::CollapsingHeader::new("Developers")
                    .id_salt("lumap-companion-disabled-developers")
                    .default_open(false)
                    .show(ui, |ui| {
                        sdk_footer_section(ui, editor, actions);
                    });
            })
            .response
            .on_disabled_hover_text("Turn on AI Companion above to change these.");
        });
}

/// While the companion is off: the way to its settings.
const TURN_ON: (&str, &str, &str) = (
    "These wait until the companion is on.",
    "Turn on the companion",
    "Puts it on the wall. The switch above turns it off again.",
);
/// While it does not speak: the way to a voice that moves.
const SPEAK: (&str, &str, &str) = (
    "It does not speak yet.",
    "Turn on Speak aloud",
    "Reads its speech bubbles out loud through the computer's voice.",
);

fn placement_action_buttons(ui: &mut egui::Ui, editor: &mut Editor, cfg: &CompanionConfig) {
    ui.horizontal_wrapped(|ui| {
        let has_spots = !editor.companion.safe_spots.is_empty();
        if ui
            .add_enabled(
                has_spots,
                egui::Button::new("Move to clearest spot").small(),
            )
            .on_hover_text("Move to the sharpest, unshadowed spot on a mapped surface")
            .on_disabled_hover_text(
                "No clear spot found yet. A scan shows where the wall is sharp and bright; with \
                 one, widen what it avoids.",
            )
            .clicked()
        {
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
        if !has_spots && editor.scans.ready().is_empty() {
            let step = Step::for_scan(editor, None);
            missing::row(
                ui,
                editor,
                step,
                "find it a clear spot",
                vec![Want::CompanionSpot],
            );
        }
        if ui
            .small_button("Return home")
            .on_hover_text("Send the companion back to its home position")
            .clicked()
        {
            let [hx, hy] = cfg.home;
            editor.apply_companion_command(CompanionCommand::Move {
                x: Some(hx),
                y: Some(hy),
                surface: None,
                size: None,
                instant: false,
            });
        }
        let prev_follow = match cfg.follow_camera {
            FollowCameraMode::TowardUser => FollowCameraMode::BesideUser,
            other => other,
        };
        let mut follow = prev_follow;
        egui::ComboBox::from_label("Camera awareness")
            .selected_text(follow.label())
            .show_ui(ui, |ui| {
                for f in [FollowCameraMode::Off, FollowCameraMode::BesideUser] {
                    ui.selectable_value(&mut follow, f, f.label());
                }
            });
        if follow != prev_follow {
            editor.companion_settings(|c| c.follow_camera = follow);
        }
    });
}

/// The companion settings' three groups, under its face and speech.
pub const VOICE_GROUP: &str = "Voice and text";
/// Where it may go.
pub const WHERE_GROUP: &str = "Where it goes";
/// What it keeps away from.
pub const AVOID_GROUP: &str = "What it avoids";

/// Speaking aloud, text size and idle sleep.
pub(super) fn voice_group(ui: &mut egui::Ui, editor: &mut Editor) {
    let cfg = editor.project.companion.clone();
    ui.add_space(6.0);
    crate::theme::section_header(ui, VOICE_GROUP);
    ui.horizontal_wrapped(|ui| {
        let mut speak_audio = cfg.speak_audio;
        if ui
            .checkbox(&mut speak_audio, "Speak aloud (TTS)")
            .on_hover_text("Reads its speech bubbles out loud through the computer's voice")
            .changed()
        {
            editor.companion_settings(|c| c.speak_audio = speak_audio);
        }
        let mut spatial_voice = cfg.spatial_voice;
        if ui
            .add_enabled(
                speak_audio,
                egui::Checkbox::new(&mut spatial_voice, "Voice follows companion on wall"),
            )
            .on_hover_text(
                "Pans companion speech across your room speakers to match where its avatar sits on the wall",
            )
            .on_disabled_hover_text("Turn on Speak aloud (TTS) first.")
            .changed()
        {
            editor.companion_settings(|c| c.spatial_voice = spatial_voice);
        }
        if !speak_audio && missing::fix(ui, editor.show_mode, SPEAK, "let its voice follow it") {
            editor.companion_settings(|c| c.speak_audio = true);
        }
        let mut adaptive = cfg.adaptive_text_scale;
        if ui
            .checkbox(&mut adaptive, "Adaptive text size on soft walls")
            .on_hover_text("Bigger words where the projector is out of focus, so they still read")
            .changed()
        {
            editor.companion_settings(|c| c.adaptive_text_scale = adaptive);
        }
        let mut far_away = cfg.far_away;
        if ui
            .checkbox(&mut far_away, "Far away")
            .on_hover_text("Make speech words larger for viewers standing further back")
            .changed()
        {
            editor.companion_settings(|c| c.far_away = far_away);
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
}

/// Where it may go and what it avoids: the two groups, the thresholds and the dead zones.
pub(super) fn boundaries_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
) {
    let cfg = editor.project.companion.clone();
    ui.add_space(6.0);
    crate::theme::section_header(ui, WHERE_GROUP);
    ui.horizontal_wrapped(|ui| {
        let mut mapped_only = cfg.stay_on_mapped_surfaces;
        if ui
            .checkbox(&mut mapped_only, "Stay on mapped surfaces")
            .on_hover_text("Only on the surfaces you mapped, never on bare wall")
            .changed()
        {
            editor.companion_settings(|c| c.stay_on_mapped_surfaces = mapped_only);
        }
        ui.checkbox(&mut comp_ui.show_dead_zones, "Show dead zones on canvas")
            .on_hover_text("Shade the places it keeps out of, on the canvas");
        crate::theme::toggle(ui, &mut comp_ui.draw_dead_zone, "Draw dead zone on canvas")
            .on_hover_text("Click and drag on the canvas to mark a keep-out rectangle");
    });

    crate::theme::section_header(ui, AVOID_GROUP);
    ui.horizontal_wrapped(|ui| {
        let mut avoid_clutter = cfg.auto_avoid_clutter;
        if ui
            .checkbox(&mut avoid_clutter, "Auto-avoid cluttered areas")
            .on_hover_text("Keeps off shelves, pictures and busy places the scan found")
            .changed()
        {
            editor.companion_settings(|c| c.auto_avoid_clutter = avoid_clutter);
        }
        let mut pause_show = cfg.pause_during_show;
        if ui
            .checkbox(&mut pause_show, "Pause during running shows")
            .on_hover_text("Steps aside while a cue list runs, so it never covers the show")
            .changed()
        {
            editor.companion_settings(|c| c.pause_during_show = pause_show);
        }
    });
    super::companion_thresholds::thresholds(ui, editor, comp_ui);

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
            pick.clone_from(&surface_ids[0]);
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

    avoid_pin_picker_row(ui, editor);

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
        if !cfg.dead_zones.is_empty()
            && crate::theme::danger_button(ui, "Clear dead zones")
                .on_hover_text("Remove every keep-out rectangle (undo brings them back)")
                .clicked()
        {
            editor.apply_companion_command(CompanionCommand::ClearDeadZones);
        }
    });

    dead_zone_list(ui, editor, &cfg);
    companion_pins_ui::pins_section(ui, editor);
}

fn avoid_pin_picker_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let pin_names: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .flat_map(|s| s.pins.iter().map(|p| p.name.clone()))
        .collect();
    if pin_names.is_empty() {
        return;
    }
    let pin_key = ui.make_persistent_id("lumap-companion-avoid-pin-pick");
    let mut pin_pick: String = ui
        .data(|d| d.get_temp(pin_key))
        .unwrap_or_else(|| pin_names[0].clone());
    if !pin_names.contains(&pin_pick) {
        pin_pick.clone_from(&pin_names[0]);
    }
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_label("Named pin to avoid")
            .selected_text(pin_pick.clone())
            .width(120.0)
            .show_ui(ui, |ui| {
                for pname in &pin_names {
                    ui.selectable_value(&mut pin_pick, pname.clone(), pname.as_str());
                }
            });
        if ui
            .small_button("Keep away from pin")
            .on_hover_text("Add an undoable dead zone around this named wall pin")
            .clicked()
        {
            let _ = editor.companion_avoid_pin(&pin_pick, None);
        }
    });
    ui.data_mut(|d| d.insert_temp(pin_key, pin_pick));
}

/// Each dead zone: label, reason, place and size, and Remove.
fn dead_zone_list(ui: &mut egui::Ui, editor: &mut Editor, cfg: &CompanionConfig) {
    let mut remove_zone = None;
    let mut edited_zone: Option<(usize, String, DeadZoneReason, [f32; 4])> = None;
    let mut zone_commit = false;
    for (idx, z) in cfg.dead_zones.iter().enumerate() {
        ui.push_id(&z.id, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut label = z.label.clone();
                let mut reason = z.reason;
                let mut rect = z.rect;
                super::companion_menu::dead_zone_handle_ui(ui, editor, &z.id);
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
                let rem = crate::theme::danger_button_small(ui, "Remove");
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
                #[allow(clippy::float_cmp)]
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

pub(super) fn sdk_footer_section(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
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
        if let Some(url) = editor.remote_plain_base_url() {
            let copied_key = ui.make_persistent_id("lumap-companion-copied-url");
            if ui
                .button("Copy Companion API URL")
                .on_hover_text("Copy the local HTTP address for external companion scripts")
                .clicked()
            {
                let full = format!("{url}/api/companion");
                ui.ctx().copy_text(full.clone());
                ui.data_mut(|d| d.insert_temp(copied_key, (std::time::Instant::now(), full)));
            }
            if let Some((at, copied)) = ui.data(|d| d.get_temp::<(std::time::Instant, String)>(copied_key)) {
                if at.elapsed().as_secs_f32() < 4.0 {
                    ui.label(
                        RichText::new(format!("Copied {copied}"))
                            .color(crate::theme::SIGNAL)
                            .small(),
                    );
                }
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
            "Endpoints: GET /api/companion · GET /api/companion/{view.png, zones, events} · POST /api/companion/{move, say, card, mood, avatar, dead_zones, vision, surfaces} · OSC /companion/{x, y, say, mood, surface, enabled}",
        )
        .weak()
        .small(),
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::decode_circular_avatar_pixels;

    #[test]
    fn a_face_on_another_machine_is_refused_before_anything_touches_it() {
        // Refused by lumap's own words: the system's would mean it had been asked.
        for path in [
            r"\\host.example.invalid\share\face.png",
            "//host.example.invalid/share/face.png",
            "http://host.example.invalid/face.png",
        ] {
            let why = decode_circular_avatar_pixels(path).unwrap_err();
            assert!(why.contains("so lumap did not open it"), "{path}: {why}");
        }
    }
}
