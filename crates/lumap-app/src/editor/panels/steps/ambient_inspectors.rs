//! Inspectors for ambient-oriented clock, notifications glow, and banner sources.

use super::super::super::Editor;
use super::super::param_menu::{hold, moved, param_menu, plain};
use super::super::{draft_area, draft_field, finish_drag, midi_learn_button, Actions, PanelState};
use super::ambient_widgets::{timer_controls, widget_text_hint};
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::project::{
    BannerEntrance, BannerLook, BannerStyle, ClockFace, FrameHarmony, PictureFrame, SourceKind,
    PICTURE_SCALE_RANGE,
};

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
    )
    .on_disabled_hover_text("Only the Digital and Pulse faces write the hour as digits.");
    let mut is_wide = *wide;
    ui.add_enabled(
        matches!(chosen, ClockFace::Digital | ClockFace::Pulse),
        egui::Checkbox::new(&mut is_wide, "Wide digits"),
    )
    .on_hover_text("For a wide place: the digits fill it instead of sitting in a square.")
    .on_disabled_hover_text("Only the Digital and Pulse faces can spread their digits wide.");
    let mut halo = *glow;
    let halo_resp = ui
        .horizontal(|ui| {
            let label = ui.label("Clock glow");
            ui.add(egui::Slider::new(&mut halo, 0.0..=1.0).show_value(false))
                .labelled_by(label.id)
        })
        .inner;
    let mut c = *color;
    let color_resp = ui
        .horizontal(|ui| {
            let label = ui.label("Clock colour");
            ui.color_edit_button_rgba_unmultiplied(&mut c)
                .labelled_by(label.id)
        })
        .inner;
    let moved = c
        .iter()
        .zip(color.iter())
        .any(|(a, b)| (a - b).abs() > f32::EPSILON);
    let restyled = is_wide != *wide || (halo - glow).abs() > f32::EPSILON;
    if chosen != *face || secs != *seconds || h24 != *hours24 || moved || restyled {
        let discrete = chosen != *face || secs != *seconds || h24 != *hours24 || is_wide != *wide;
        let new = SourceKind::Clock {
            face: chosen,
            seconds: secs,
            hours24: h24,
            color: c,
            glow: halo,
            wide: is_wide,
        };
        editor.edit_source_live(id, discrete, |k| *k = new);
    }
    finish_drag(editor, &halo_resp);
    finish_drag(editor, &color_resp);
    suggested_text_bands_ui(ui, editor, id, 48);
}

/// A notifications glow's brightness cap and colour. Its timing is the banner's.
pub fn notice_glow_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::NoticeGlow { color, peak, .. } = kind else {
        return;
    };
    ui.separator();
    let mut top = *peak;
    let top_resp = ui
        .horizontal(|ui| {
            let label = ui.label("Glow brightness");
            ui.add(egui::Slider::new(&mut top, 0.0..=1.0))
                .labelled_by(label.id)
                .on_hover_text(format!(
                    "The brightest it gets at a notification. OSC: /source/{id}/peak"
                ))
        })
        .inner;
    param_menu(
        &top_resp,
        editor,
        &format!("/source/{id}/peak"),
        Some((0.0, 1.0)),
        plain,
    );
    hold(&top_resp, &mut top, *peak);
    let mut c = *color;
    let color_resp = ui
        .horizontal(|ui| {
            let label = ui.label("Glow colour");
            ui.color_edit_button_rgba_unmultiplied(&mut c)
                .labelled_by(label.id)
        })
        .inner;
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
        editor.edit_source_live(id, false, |k| *k = new);
    }
    finish_drag(editor, &top_resp);
    finish_drag(editor, &color_resp);
    test_notification_button(ui);
}

/// Puts a sample notification on the wall, to see the banner and the glow at work, and says
/// whether this computer's own notifications are read.
fn test_notification_button(ui: &mut egui::Ui) {
    use lumap_sources::live_input::notices::{self, NoticeFeed};
    if ui
        .button("Send test notification")
        .on_hover_text(
            "Sends a sample message down the same road as a message from the computer, OSC \
             /notify or the phone remote: every notification banner and glow shows it and \
             notification rules for the app lumap fire.",
        )
        .clicked()
    {
        notices::simulate(
            "lumap",
            "Test notification",
            "This is how a message looks on the wall.",
            None,
        );
    }
    ui.small(notices::SystemFeed.state().says());
}

/// A notifications banner's timing, colour, words and pictures.
pub fn notice_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::Notifications {
        speed,
        color,
        passes,
        wide,
        images,
        image_peak,
        picture,
        banner,
    } = kind
    else {
        return;
    };
    ui.separator();
    let mut sp = *speed;
    let mut c = *color;
    let mut ps = *passes;
    let mut wd = *wide;
    let (sp_r, col_r, ps_r, wd_r) =
        notice_timing_controls(ui, editor, id, &mut sp, &mut c, &mut ps, &mut wd);
    let mut words = *banner;
    banner_controls(ui, id, &mut words);
    let mut show = *images;
    ui.checkbox(&mut show, "Show notification pictures")
        .on_hover_text(format!(
            "A message's photo or GIF scrolls at the head of its words. Off keeps pictures off \
             the wall. OSC: /source/{id}/images"
        ));
    let mut top = *image_peak;
    let mut look = *picture;
    let (top_resp, scale_resp) = picture_sliders(
        ui,
        editor,
        (id, show),
        (&mut top, *image_peak),
        (&mut look, picture),
    );
    let col_moved = c
        .iter()
        .zip(color.iter())
        .any(|(a, b)| (a - b).abs() > f32::EPSILON);
    if show != *images
        || (top - image_peak).abs() > f32::EPSILON
        || (sp - speed).abs() > f32::EPSILON
        || ps != *passes
        || (wd - wide).abs() > f32::EPSILON
        || col_moved
        || look != *picture
        || words != *banner
    {
        let discrete = show != *images
            || words != *banner
            || look.frame != picture.frame
            || look.frame_harmony != picture.frame_harmony
            || look.text_follows_frame != picture.text_follows_frame;
        let mut new = kind.clone();
        if let SourceKind::Notifications {
            speed,
            color,
            passes,
            wide,
            images,
            image_peak,
            picture,
            banner,
        } = &mut new
        {
            *speed = sp;
            *color = c;
            *passes = ps;
            *wide = wd;
            *images = show;
            *image_peak = top;
            *picture = look;
            *banner = words;
        }
        editor.edit_source_live(id, discrete, |k| *k = new);
    }
    for r in [&sp_r, &col_r, &ps_r, &wd_r] {
        finish_drag(editor, r);
    }
    if let Some(r) = &top_resp {
        finish_drag(editor, r);
    }
    if let Some(r) = &scale_resp {
        finish_drag(editor, r);
    }
    suggested_text_bands_ui(ui, editor, id, 36);
}

/// A banner picture's brightness and size (greyed out while pictures are off), each with the
/// parameter menu, the right-click kept from moving either.
fn picture_sliders(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    (id, show): (&str, bool),
    (top, image_peak): (&mut f32, f32),
    (look, picture): (&mut PictureFrame, &PictureFrame),
) -> (Option<egui::Response>, Option<egui::Response>) {
    let mut top_resp = None;
    let mut scale_resp = None;
    ui.add_enabled_ui(show, |ui| {
        top_resp = Some(
            ui.horizontal(|ui| {
                let label = ui.label("Picture brightness");
                ui.add(egui::Slider::new(&mut *top, 0.0..=1.0))
                    .labelled_by(label.id)
                    .on_hover_text(format!(
                        "The brightest a picture gets, so a white photo cannot light the room. \
                         OSC: /source/{id}/image_peak"
                    ))
            })
            .inner,
        );
        scale_resp = Some(picture_controls(ui, id, look));
    })
    .response
    .on_disabled_hover_text("Turn on Show notification pictures first.");
    if let Some(r) = &top_resp {
        param_menu(
            r,
            editor,
            &format!("/source/{id}/image_peak"),
            Some((0.0, 1.0)),
            plain,
        );
        hold(r, top, image_peak);
    }
    if let Some(r) = &scale_resp {
        let (lo, hi) = PICTURE_SCALE_RANGE;
        let address = format!("/source/{id}/picture_scale");
        param_menu(
            r,
            editor,
            &address,
            Some((f64::from(lo), f64::from(hi))),
            plain,
        );
        hold(r, &mut look.picture_scale, picture.picture_scale);
    }
    (top_resp, scale_resp)
}

fn notice_timing_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    speed: &mut f32,
    color: &mut [f32; 4],
    passes: &mut u32,
    wide: &mut f32,
) -> (
    egui::Response,
    egui::Response,
    egui::Response,
    egui::Response,
) {
    let was = *speed;
    let sp_r = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(speed, 0.5..=8.0).text("Scroll speed"));
            midi_learn_button(ui, editor, &format!("/source/{id}/speed"), MidiMode::Fader);
            r
        })
        .inner;
    param_menu(
        &sp_r,
        editor,
        &format!("/source/{id}/speed"),
        Some((0.5, 8.0)),
        plain,
    );
    hold(&sp_r, speed, was);
    let col_r = ui
        .horizontal(|ui| {
            let lbl = ui.label("Text colour");
            ui.color_edit_button_rgba_unmultiplied(color)
                .labelled_by(lbl.id)
        })
        .inner;
    let ps_r = ui
        .horizontal(|ui| {
            let mut p = f32::from(u16::try_from(*passes).unwrap_or(1));
            let r = ui.add(
                egui::Slider::new(&mut p, 1.0..=6.0)
                    .step_by(1.0)
                    .text("Passes"),
            );
            if moved(&r) {
                *passes = p.round().clamp(1.0, 6.0) as u32;
            }
            midi_learn_button(ui, editor, &format!("/source/{id}/passes"), MidiMode::Fader);
            r
        })
        .inner;
    param_menu(
        &ps_r,
        editor,
        &format!("/source/{id}/passes"),
        Some((1.0, 6.0)),
        plain,
    );
    let was = *wide;
    let wd_r = ui.add(egui::Slider::new(wide, 1.5..=12.0).text("Band aspect"));
    param_menu(
        &wd_r,
        editor,
        &format!("/source/{id}/wide"),
        Some((1.5, 12.0)),
        plain,
    );
    hold(&wd_r, wide, was);
    (sp_r, col_r, ps_r, wd_r)
}

fn suggested_text_bands_ui(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    source_id: &str,
    min_height_px: u32,
) {
    #[derive(Clone)]
    struct CachedBands {
        ptrs: Vec<usize>,
        min_height_px: u32,
        bands: Vec<crate::editor::scan::text_bands::TextBand>,
    }

    let ready = editor.scans.ready();
    let ptrs: Vec<usize> = ready
        .iter()
        .map(|s| std::sync::Arc::as_ptr(s) as usize)
        .collect();
    let cache_id = egui::Id::NULL.with("lumap-suggested-text-bands");
    let bands = match ui.ctx().data(|d| d.get_temp::<CachedBands>(cache_id)) {
        Some(hit) if hit.ptrs == ptrs && hit.min_height_px == min_height_px => hit.bands,
        _ => {
            let mut out = Vec::new();
            for scan in &ready {
                out.extend(crate::editor::scan::text_bands::suggest_text_bands(
                    scan,
                    min_height_px,
                    2,
                ));
            }
            out.sort_by(|a, b| b.score.total_cmp(&a.score));
            out.truncate(3);
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    cache_id,
                    CachedBands {
                        ptrs,
                        min_height_px,
                        bands: out.clone(),
                    },
                );
            });
            out
        }
    };
    if bands.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Flat sharp bands for text").weak().small());
    let mut chosen = None;
    for b in bands {
        if ui
            .small_button(format!("Use {} · {}", b.projector, b.label))
            .on_hover_text("Fits the surface showing this text source into this crisp, flat band")
            .clicked()
        {
            chosen = Some(b);
        }
    }
    if let Some(band) = chosen {
        let corners = band.quad_corners();
        let src = source_id.to_string();
        let proj = band.projector.clone();
        editor.edit(move |p| {
            let sid = p
                .surfaces
                .iter()
                .find(|s| s.source == src)
                .map(|s| s.id.clone())
                .or_else(|| {
                    p.ambient
                        .pieces
                        .iter()
                        .find(|pc| pc.source == src)
                        .map(|pc| pc.surface.clone())
                });
            if let Some(sid) = sid {
                if let Some(s) = p.surface_mut(&sid) {
                    s.output = proj;
                    s.warp = lumap_core::warp::WarpKind::Quad(lumap_core::warp::Quad { corners });
                }
            }
        });
        editor.status = format!("Placed {source_id} on crisp band ({})", band.label);
    }
}

/// Inspector controls for built-in [`SourceKind::Pet`] and [`SourceKind::Illusion`].
pub fn pet_or_illusion_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    kind: &SourceKind,
) {
    match kind {
        SourceKind::Pet(cfg) => pet_controls(ui, editor, id, cfg),
        SourceKind::Illusion(cfg) => illusion_controls(ui, editor, id, cfg),
        _ => {}
    }
}

fn pet_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    cfg: &lumap_core::pet::PetConfig,
) {
    use lumap_core::pet::{PetMood, PetPose};
    ui.separator();
    let mut next = cfg.clone();
    let mut changed = false;
    let mut discrete = false;
    egui::ComboBox::from_label("Pose")
        .selected_text(next.pose.label())
        .show_ui(ui, |ui| {
            for p in PetPose::ALL {
                if ui.selectable_value(&mut next.pose, p, p.label()).changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    egui::ComboBox::from_label("Mood")
        .selected_text(next.mood.label())
        .show_ui(ui, |ui| {
            for m in PetMood::ALL {
                if ui.selectable_value(&mut next.mood, m, m.label()).changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    let pos_r = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.position, 0.0..=1.0).text("Path"));
            midi_learn_button(
                ui,
                editor,
                &format!("/source/{id}/position"),
                MidiMode::Fader,
            );
            r
        })
        .inner;
    param_menu(
        &pos_r,
        editor,
        &format!("/source/{id}/position"),
        Some((0.0, 1.0)),
        plain,
    );
    changed |= moved(&pos_r);
    let scale_r = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.scale, 0.06..=0.5).text("Scale"));
            midi_learn_button(ui, editor, &format!("/source/{id}/scale"), MidiMode::Fader);
            r
        })
        .inner;
    param_menu(
        &scale_r,
        editor,
        &format!("/source/{id}/scale"),
        Some((0.06, 0.5)),
        plain,
    );
    changed |= moved(&scale_r);
    let col_r = ui
        .horizontal(|ui| {
            let lbl = ui.label("Pet colour");
            ui.color_edit_button_rgba_unmultiplied(&mut next.color)
                .labelled_by(lbl.id)
        })
        .inner;
    changed |= col_r.changed();
    let (wp_changed, wp_discrete) = pet_waypoints_ui(ui, &mut next.path);
    changed |= wp_changed;
    discrete |= wp_discrete;
    let (snapped, patrol_r) = super::pet_ledge::controls(ui, editor, id, &mut next);
    changed |= snapped || patrol_r.changed();
    discrete |= snapped;
    if changed {
        editor.edit_source_live(id, discrete, |k| *k = SourceKind::Pet(next));
    }
    finish_drag(editor, &patrol_r);
    finish_drag(editor, &pos_r);
    finish_drag(editor, &scale_r);
    finish_drag(editor, &col_r);
}

fn pet_waypoints_ui(ui: &mut egui::Ui, path: &mut Vec<[f64; 2]>) -> (bool, bool) {
    let mut changed = false;
    let mut discrete = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Path waypoints").weak().small());
        if ui.small_button("+ Waypoint").clicked() {
            if path.is_empty() {
                path.push([0.12, 0.78]);
                path.push([0.88, 0.78]);
            } else {
                let last = path.last().copied().unwrap_or([0.5, 0.78]);
                path.push([(last[0] + 0.1).min(0.95), last[1]]);
            }
            changed = true;
            discrete = true;
        }
        if !path.is_empty() && ui.small_button("Reset path").clicked() {
            path.clear();
            changed = true;
            discrete = true;
        }
    });
    let mut remove_idx = None;
    for (idx, pt) in path.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("#{}", idx + 1)).weak().small());
            changed |= ui
                .add(
                    egui::DragValue::new(&mut pt[0])
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .prefix("x "),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut pt[1])
                        .range(0.0..=1.0)
                        .speed(0.01)
                        .prefix("y "),
                )
                .changed();
            if ui
                .small_button("×")
                .on_hover_text("Remove waypoint")
                .clicked()
            {
                remove_idx = Some(idx);
            }
        });
    }
    if let Some(i) = remove_idx {
        path.remove(i);
        changed = true;
        discrete = true;
    }
    (changed, discrete)
}

fn illusion_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    cfg: &lumap_core::illusion::IllusionConfig,
) {
    use lumap_core::illusion::IllusionShape;
    ui.separator();
    let mut next = cfg.clone();
    let mut changed = false;
    let mut discrete = false;
    egui::ComboBox::from_label("3D Shape")
        .selected_text(next.shape.label())
        .show_ui(ui, |ui| {
            for s in IllusionShape::ALL {
                if ui.selectable_value(&mut next.shape, s, s.label()).changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    let vps = editor.project.viewpoints.clone();
    let vp_label = vps
        .iter()
        .find(|v| v.id == next.viewpoint)
        .map_or("(none)", |v| v.name.as_str());
    egui::ComboBox::from_label("Viewpoint")
        .selected_text(vp_label)
        .show_ui(ui, |ui| {
            for vp in &vps {
                if ui
                    .selectable_value(&mut next.viewpoint, vp.id.clone(), &vp.name)
                    .changed()
                {
                    changed = true;
                    discrete = true;
                }
            }
        });
    let r_resp = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.radius, 0.05..=0.45).text("Radius"));
            midi_learn_button(ui, editor, &format!("/source/{id}/radius"), MidiMode::Fader);
            r
        })
        .inner;
    param_menu(
        &r_resp,
        editor,
        &format!("/source/{id}/radius"),
        Some((0.05, 0.45)),
        plain,
    );
    changed |= moved(&r_resp);
    let ax_r = ui.add(egui::Slider::new(&mut next.position[0], 0.0..=1.0).text("Anchor X"));
    let ay_r = ui.add(egui::Slider::new(&mut next.position[1], 0.0..=1.0).text("Anchor Y"));
    let dp_r = ui
        .add(egui::Slider::new(&mut next.position[2], 0.2..=2.0).text("Depth"))
        .on_hover_text(
            "Under 1 the object floats in front of the wall and looks bigger; over 1 it sits \
             behind the wall. For the box hole: how deep the hole goes.",
        );
    let sp_r = ui
        .horizontal(|ui| {
            let r = ui.add(egui::Slider::new(&mut next.spin_speed, -4.0..=4.0).text("Spin speed"));
            midi_learn_button(
                ui,
                editor,
                &format!("/source/{id}/spin_speed"),
                MidiMode::Fader,
            );
            r
        })
        .inner;
    let col_r = ui
        .horizontal(|ui| {
            let lbl = ui.label("Illusion colour");
            ui.color_edit_button_rgba_unmultiplied(&mut next.color)
                .labelled_by(lbl.id)
        })
        .inner;
    for (r, key, range) in [
        (&ax_r, "position/x", (0.0, 1.0)),
        (&ay_r, "position/y", (0.0, 1.0)),
        (&dp_r, "position/depth", (0.2, 2.0)),
        (&sp_r, "spin_speed", (-4.0, 4.0)),
    ] {
        param_menu(
            r,
            editor,
            &format!("/source/{id}/{key}"),
            Some(range),
            plain,
        );
    }
    changed |= moved(&ax_r) || moved(&ay_r) || moved(&dp_r) || moved(&sp_r) || col_r.changed();
    if changed {
        editor.edit_source_live(id, discrete, |k| *k = SourceKind::Illusion(next));
    }
    for r in [&r_resp, &ax_r, &ay_r, &dp_r, &sp_r, &col_r] {
        finish_drag(editor, r);
    }
}

/// Live inspector controls for [`SourceKind::Widget`].
pub fn widget_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    kind: &SourceKind,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    use lumap_core::project::{WidgetKind, WidgetStyle};
    let SourceKind::Widget(cfg) = kind else {
        return;
    };
    ui.separator();
    let mut next = cfg.clone();
    let mut changed = false;
    let mut discrete = false;

    egui::ComboBox::from_label("Widget kind")
        .selected_text(next.kind.label())
        .show_ui(ui, |ui| {
            for k in WidgetKind::ALL {
                if ui.selectable_value(&mut next.kind, k, k.label()).changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    egui::ComboBox::from_label("Widget style")
        .selected_text(next.style.label())
        .show_ui(ui, |ui| {
            for s in WidgetStyle::ALL {
                if ui.selectable_value(&mut next.style, s, s.label()).changed() {
                    changed = true;
                    discrete = true;
                }
            }
        });
    let w = (ui.available_width() - 12.0).clamp(80.0, 190.0);
    ui.horizontal(|ui| {
        let lbl = ui.label("Title");
        let (r, done) = draft_field(
            ui,
            &mut state.draft,
            &format!("widget-title:{id}"),
            &next.title,
            w,
            "Widget title",
        );
        r.labelled_by(lbl.id);
        if let Some(t) = done {
            next.title = t;
            changed = true;
            discrete = true;
        }
    });
    let lbl = ui.label("Text");
    let (r, done) = draft_area(
        ui,
        &mut state.draft,
        &format!("widget-text:{id}"),
        &next.text,
        w + 40.0,
        widget_text_hint(next.kind),
    );
    r.labelled_by(lbl.id)
        .on_hover_text(format!("OSC: /source/{id}/text"));
    if let Some(t) = done {
        next.text = t;
        changed = true;
        discrete = true;
    }
    if ui
        .checkbox(&mut next.wide, "Wide widget layout")
        .on_hover_text(format!(
            "For a long low surface: the widget is drawn about two and a half times as wide as \
             it is tall. OSC: /source/{id}/wide"
        ))
        .changed()
    {
        changed = true;
        discrete = true;
    }
    let col_r = ui
        .horizontal(|ui| {
            let lbl = ui.label("Accent colour");
            ui.color_edit_button_rgba_unmultiplied(&mut next.color)
                .labelled_by(lbl.id)
        })
        .inner;
    changed |= col_r.changed();
    if widget_kind_controls(ui, editor, id, &mut next, &mut discrete, state, actions, w) {
        changed = true;
    }
    if changed {
        editor.edit_source_live(id, discrete, |k| *k = SourceKind::Widget(next));
    }
    finish_drag(editor, &col_r);
}

#[allow(clippy::too_many_arguments)]
fn widget_kind_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    next: &mut lumap_core::project::WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    actions: &mut Actions,
    w: f32,
) -> bool {
    use lumap_core::project::WidgetKind;
    let mut changed = false;
    if next.kind == WidgetKind::TimerPomodoro {
        let mut mins = next.minutes as f32;
        let r = ui
            .horizontal(|ui| {
                let r = ui.add(egui::Slider::new(&mut mins, 1.0..=90.0).text("Minutes"));
                midi_learn_button(
                    ui,
                    editor,
                    &format!("/source/{id}/minutes"),
                    MidiMode::Fader,
                );
                r
            })
            .inner;
        param_menu(
            &r,
            editor,
            &format!("/source/{id}/minutes"),
            Some((1.0, 90.0)),
            plain,
        );
        if moved(&r) {
            next.minutes = mins.round().max(1.0) as u32;
            changed = true;
        }
        finish_drag(editor, &r);
        changed |= timer_controls(ui, editor, id, next, discrete);
    } else if next.kind == WidgetKind::Countdown {
        ui.horizontal(|ui| {
            let lbl = ui.label("Target date");
            let (r, done) = draft_field(
                ui,
                &mut state.draft,
                &format!("widget-date:{id}"),
                &next.target_date,
                w,
                "YYYY-MM-DD or YYYY-MM-DD HH:MM",
            );
            r.labelled_by(lbl.id);
            if let Some(d) = done {
                next.target_date = d;
                changed = true;
                *discrete = true;
            }
        });
    } else if matches!(next.kind, WidgetKind::PhotoFrame | WidgetKind::TodoList) {
        ui.horizontal(|ui| {
            let lbl = ui.label("Local folder / file");
            let (r, done) = draft_field(
                ui,
                &mut state.draft,
                &format!("widget-path:{id}"),
                &next.path,
                (w - 56.0).max(56.0),
                "Path to folder or file",
            );
            r.labelled_by(lbl.id);
            if let Some(p) = done {
                next.path = p;
                changed = true;
                *discrete = true;
            }
            if ui.small_button("Browse...").clicked() {
                actions.browse_widget_path =
                    Some((id.to_string(), next.kind == WidgetKind::PhotoFrame));
            }
        });
        if next.kind == WidgetKind::PhotoFrame {
            let mut secs = next.photo_seconds;
            let r = ui
                .add(egui::Slider::new(&mut secs, 2.0..=120.0).text("Seconds per photo"))
                .on_hover_text(format!(
                    "How long each photo stays before the next fades in. OSC: \
                     /source/{id}/photo_seconds"
                ));
            let address = format!("/source/{id}/photo_seconds");
            param_menu(&r, editor, &address, Some((2.0, 120.0)), plain);
            if moved(&r) {
                next.photo_seconds = secs;
                changed = true;
            }
            finish_drag(editor, &r);
        }
    }
    changed |= internet_controls(ui, id, next, discrete, state, w);
    changed
}

/// The opt-in internet fetch and, for the weather, the place it is fetched for.
fn internet_controls(
    ui: &mut egui::Ui,
    id: &str,
    next: &mut lumap_core::project::WidgetConfig,
    discrete: &mut bool,
    state: &mut PanelState,
    w: f32,
) -> bool {
    use lumap_core::project::WidgetKind;
    let mut changed = false;
    if next.kind.supports_internet()
        && ui
            .checkbox(&mut next.allow_internet, "Allow internet fetch (opt-in)")
            .on_hover_text(
                "Fetches the weather for the place below every half hour. Only the place's \
                 name is sent, to the free Open-Meteo service.",
            )
            .changed()
    {
        changed = true;
        *discrete = true;
    }
    if next.kind == WidgetKind::WeatherLocal && next.allow_internet {
        ui.horizontal(|ui| {
            let lbl = ui.label("Weather place");
            let (r, done) = draft_field(
                ui,
                &mut state.draft,
                &format!("widget-place:{id}"),
                &next.place,
                w,
                "Town or city",
            );
            r.labelled_by(lbl.id);
            if let Some(p) = done {
                next.place = p;
                changed = true;
                *discrete = true;
            }
        });
    }
    changed
}

/// How a banner draws its words: its style, its entrance, its plate and its app colours.
fn banner_controls(ui: &mut egui::Ui, id: &str, look: &mut BannerLook) {
    test_notification_button(ui);
    egui::ComboBox::from_label("Banner style")
        .selected_text(look.style.label())
        .show_ui(ui, |ui| {
            for s in BannerStyle::ALL {
                ui.selectable_value(&mut look.style, s, s.label());
            }
        })
        .response
        .on_hover_text(format!(
            "Rich: the app's name in a chip of its own colour, the title bold, a faint plate and \
             an entrance. Plain: one line, as the banner first was. OSC: /source/{id}/style"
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
                "How a new notification comes in on its first pass, in under a second. OSC: \
                 /source/{id}/entrance"
            ));
        ui.checkbox(&mut look.plate, "Backing plate behind the words")
            .on_hover_text(format!(
                "A faint wash of the app's colour behind the words, so they read on a grey wall. \
                 OSC: /source/{id}/plate"
            ));
        ui.checkbox(&mut look.app_colours, "A colour for each app")
            .on_hover_text(format!(
                "Each app's name and accents in its own colour, the same every time. Off, every \
                 app is amber. OSC: /source/{id}/app_colours"
            ));
    })
    .response
    .on_disabled_hover_text("Only the Rich banner style has an entrance, a plate and app colours.");
}

/// A banner picture's size, its frame and the frame's colour rule.
fn picture_controls(ui: &mut egui::Ui, id: &str, look: &mut PictureFrame) -> egui::Response {
    let (lo, hi) = PICTURE_SCALE_RANGE;
    let scale_resp = ui
        .horizontal(|ui| {
            let label = ui.label("Picture size");
            ui.add(egui::Slider::new(&mut look.picture_scale, lo..=hi))
                .labelled_by(label.id)
                .on_hover_text(format!(
                    "How much of the band's height the picture and its frame fill. OSC: \
                     /source/{id}/picture_scale"
                ))
        })
        .inner;
    ui.checkbox(&mut look.frame, "Frame notification pictures")
        .on_hover_text(format!(
            "A dark mat and a thin frame round the picture, in a colour taken from it. OSC: \
             /source/{id}/frame"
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
                "How the frame's colour is found from the picture's accent colour. OSC: \
                 /source/{id}/frame_harmony"
            ));
        ui.checkbox(
            &mut look.text_follows_frame,
            "Words follow the frame colour",
        )
        .on_hover_text(format!(
            "The words take the frame's hue, lighter, so picture, frame and words read as \
                 one. OSC: /source/{id}/text_follows_frame"
        ));
    })
    .response
    .on_disabled_hover_text("Turn on Frame notification pictures first.");
    scale_resp
}
