//! AI Companion live vision preview and surface visibility controls.

use super::super::super::Editor;
use eframe::egui::{self, RichText, Vec2};
use lumap_core::companion::{CompanionViewMode, CompanionVisionConfig, ZoneMaskStyle};
use std::sync::mpsc;

pub(super) fn vision_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, "What your AI sees (Simulated view & masking)");
    let mut cfg = editor.project.companion.vision.clone();
    let mut allow_cam = editor.project.companion.allow_camera_view;
    let mut allow_override = editor.project.companion.allow_ai_vision_override;
    let mut allow_ambient = editor.project.companion.allow_ambient_edits;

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
        ui.checkbox(&mut allow_ambient, "Let the AI change the ambient scene");
        ui.checkbox(&mut allow_override, "Let external AI override view filters");
    });
    if allow_cam {
        ui.label(
            RichText::new(super::companion_menu::CAMERA_WHEN)
                .weak()
                .small(),
        );
    }

    if cfg != editor.project.companion.vision
        || allow_cam != editor.project.companion.allow_camera_view
        || allow_override != editor.project.companion.allow_ai_vision_override
        || allow_ambient != editor.project.companion.allow_ambient_edits
    {
        // Every setting but the camera box, as any edit; ticking that box alone is a consent
        // control.
        let ticked = allow_cam && !editor.project.companion.allow_camera_view;
        editor.companion_settings(|c| {
            c.vision = cfg.clone();
            c.allow_camera_view = allow_cam && c.allow_camera_view;
            c.allow_ai_vision_override = allow_override;
            c.allow_ambient_edits = allow_ambient;
        });
        if ticked {
            editor.by_consent_control(|e| e.companion_settings(|c| c.allow_camera_view = true));
        }
    }

    vision_preview(ui, editor, comp_ui, &cfg);
}

pub(super) fn surface_policy_section(ui: &mut egui::Ui, editor: &mut Editor) {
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
    cfg: CompanionVisionConfig,
    pos: [f32; 2],
    allowed: Vec<String>,
    blocked: Vec<String>,
    dead_zones: usize,
}

type AsyncPreviewReceiver<T> =
    std::sync::Arc<std::sync::Mutex<mpsc::Receiver<(T, Result<image::RgbaImage, String>)>>>;

#[derive(Clone)]
struct AsyncPreviewRx<T> {
    rx: AsyncPreviewReceiver<T>,
}

/// Shown in the companion live-camera preview when cameras are turned off in lumap.
pub const CAMERA_OFF: &str = "The camera is off";

fn tex_key() -> egui::Id {
    egui::Id::NULL.with("lumap-ai-view-tex")
}

fn err_key() -> egui::Id {
    egui::Id::NULL.with("lumap-ai-view-err")
}

fn time_key() -> egui::Id {
    egui::Id::NULL.with("lumap-ai-view-at")
}

fn stamp_key() -> egui::Id {
    egui::Id::NULL.with("lumap-ai-view-stamp")
}

fn rx_key() -> egui::Id {
    egui::Id::NULL.with("lumap-ai-view-rx")
}

fn camera_off_key() -> egui::Id {
    egui::Id::NULL.with("lumap-ai-view-camera-off")
}

fn turn_on_key() -> egui::Id {
    egui::Id::NULL.with("lumap-ai-view-turn-on")
}

/// Drops the companion's cached camera preview texture, error, timestamp, stamp, and any
/// in-flight render handle from egui memory so no room picture outlives turning cameras off.
pub(super) fn forget_preview(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<egui::TextureHandle>(tex_key());
        d.remove::<String>(err_key());
        d.remove::<std::time::Instant>(time_key());
        d.remove::<PreviewStamp>(stamp_key());
        d.remove::<AsyncPreviewRx<PreviewStamp>>(rx_key());
    });
}

/// Records whether cameras are currently turned off in lumap for the companion preview.
pub(super) fn set_camera_off(ctx: &egui::Context, off: bool) {
    ctx.data_mut(|d| d.insert_temp(camera_off_key(), off));
}

/// Takes a pending "Turn the camera on" click from the companion preview.
pub(super) fn take_turn_camera_on(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let asked = d.get_temp::<bool>(turn_on_key()).unwrap_or(false);
        if asked {
            d.remove::<bool>(turn_on_key());
        }
        asked
    })
}

fn show_camera_off(ui: &mut egui::Ui) {
    forget_preview(ui.ctx());
    ui.label(RichText::new(CAMERA_OFF).weak().small());
    if ui
        .button(crate::editor::panels::camera_pill::TURN_ON)
        .clicked()
    {
        ui.ctx().data_mut(|d| d.insert_temp(turn_on_key(), true));
        ui.ctx().request_repaint();
    }
}

#[allow(clippy::too_many_lines)]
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
        let camera_off = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(camera_off_key()))
            .unwrap_or(false);
        if cfg.mode == CompanionViewMode::LiveCamera && camera_off {
            show_camera_off(ui);
            return;
        }
        if editor.power.pause_previews && !editor.show_mode {
            ui.label(RichText::new("Preview paused in Eco mode.").weak().small());
            return;
        }
        let tex_key = tex_key();
        let err_key = err_key();
        let time_key = time_key();
        let stamp_key = stamp_key();
        let rx_key = rx_key();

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
                Ok(mut snap) => {
                    snap.ask(&editor.reader);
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

        let cached_tex = ui.data(|d| d.get_temp::<egui::TextureHandle>(tex_key));
        let last_err = ui.data(|d| d.get_temp::<String>(err_key));
        if let Some(tex) = cached_tex {
            let max_w = ui.available_width().clamp(160.0, 340.0);
            let aspect = (cfg.height.max(1) as f32) / (cfg.width.max(1) as f32);
            ui.image(egui::load::SizedTexture::new(
                tex.id(),
                Vec2::new(max_w, (max_w * aspect).max(60.0)),
            ));
            if let Some(err) = last_err {
                ui.label(RichText::new(err).weak().small());
            }
        } else if let Some(err) = last_err {
            ui.label(RichText::new(err).weak().small());
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Rendering preview…").weak().small());
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_all_preview_keys(ctx: &egui::Context) {
        let img = egui::ColorImage::from_rgba_unmultiplied([2, 2], &[255; 16]);
        let tex = ctx.load_texture("lumap-ai-view-preview", img, egui::TextureOptions::LINEAR);
        let stamp = PreviewStamp {
            cfg: CompanionVisionConfig::default(),
            pos: [0.0, 0.0],
            allowed: Vec::new(),
            blocked: Vec::new(),
            dead_zones: 0,
        };
        let (_tx, rx) = mpsc::channel();
        let inflight = AsyncPreviewRx::<PreviewStamp> {
            rx: std::sync::Arc::new(std::sync::Mutex::new(rx)),
        };
        ctx.data_mut(|d| {
            d.insert_temp(tex_key(), tex);
            d.insert_temp(err_key(), String::from("old err"));
            d.insert_temp(time_key(), std::time::Instant::now());
            d.insert_temp(stamp_key(), stamp);
            d.insert_temp(rx_key(), inflight);
        });
    }

    fn assert_all_preview_keys_cleared(ctx: &egui::Context) {
        ctx.data(|d| {
            assert!(d.get_temp::<egui::TextureHandle>(tex_key()).is_none());
            assert!(d.get_temp::<String>(err_key()).is_none());
            assert!(d.get_temp::<std::time::Instant>(time_key()).is_none());
            assert!(d.get_temp::<PreviewStamp>(stamp_key()).is_none());
            assert!(d
                .get_temp::<AsyncPreviewRx<PreviewStamp>>(rx_key())
                .is_none());
        });
    }

    #[test]
    fn forget_preview_clears_every_cached_entry() {
        let ctx = egui::Context::default();
        seed_all_preview_keys(&ctx);
        forget_preview(&ctx);
        assert_all_preview_keys_cleared(&ctx);
    }

    #[test]
    fn camera_off_state_clears_preview_and_turn_on_button_works() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;

        let mut h = Harness::builder()
            .with_size(Vec2::new(400.0, 200.0))
            .build_ui(|ui| {
                show_camera_off(ui);
            });
        let ctx = h.ctx.clone();
        set_camera_off(&ctx, true);
        assert_eq!(
            ctx.data(|d| d.get_temp::<bool>(camera_off_key())),
            Some(true)
        );
        seed_all_preview_keys(&ctx);

        h.run();
        assert_all_preview_keys_cleared(&ctx);
        assert!(h.query_by_label(CAMERA_OFF).is_some());
        h.get_by_label(crate::editor::panels::camera_pill::TURN_ON)
            .click();
        h.run();

        assert!(take_turn_camera_on(&ctx));
        assert!(!take_turn_camera_on(&ctx));
        set_camera_off(&ctx, false);
        assert_eq!(
            ctx.data(|d| d.get_temp::<bool>(camera_off_key())),
            Some(false)
        );
    }
}
