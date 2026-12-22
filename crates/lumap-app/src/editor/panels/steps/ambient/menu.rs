//! Contextual wall menus, interactive mini-preview, modality customizer tabs, and wall
//! action buttons on the Ambient card.

use crate::editor::panels::finish_drag;
use crate::editor::panels::missing::{self, Step};
use crate::editor::state::spatial_menu::SpatialMenuSnapshot;
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use lumap_core::rules::RuleAction;
use lumap_core::spatial_menu::{
    ControllerGlyphStyle, GamepadButtonId, GyroMenuAnchor, HandSelectMode, ModalityPreference,
    SpatialMenuAnimation, SpatialMenuBindings, SpatialMenuConfig, SpatialMenuSkin, WallButton,
    WallButtonIcon, MAX_AUTO_DISMISS_SECS, MAX_BACKING_OPACITY, MAX_BUTTON_SCALE,
    MAX_HAND_DWELL_MS, MAX_HAND_GRACE_MS, MAX_WALL_BUTTON_DWELL_MS, MIN_AUTO_DISMISS_SECS,
    MIN_BUTTON_SCALE, MIN_HAND_DWELL_MS, MIN_WALL_BUTTON_DWELL_MS,
};
use lumap_sources::spatial_menu::skin_palette;
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MenuTab {
    #[default]
    LookAndFeel,
    Hand,
    GyroPointer,
    Controller,
    WallButtons,
}

impl MenuTab {
    const ALL: [Self; 5] = [
        Self::LookAndFeel,
        Self::Hand,
        Self::GyroPointer,
        Self::Controller,
        Self::WallButtons,
    ];
    const fn label(self) -> &'static str {
        match self {
            Self::LookAndFeel => "Look & Feel",
            Self::Hand => "Hand",
            Self::GyroPointer => "Gyro Pointer",
            Self::Controller => "Controller",
            Self::WallButtons => "Wall Buttons",
        }
    }
}

/// Ambient card section **"Wall controls & menus"**: collapsed 1-line card when off,
/// expanding with live mini-preview swatch, segmented customizer tabs, and wall buttons CRUD.
pub(super) fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if editor.project.surfaces.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled(false, theme::Switch::toggle(false, "Wall controls & menus"))
                    .on_disabled_hover_text(
                        "Map at least one wall in Design to enable wall controls and menus.",
                    );
            });
            let step = Step::for_surface(editor);
            missing::row(ui, editor, step, "use wall controls", Vec::new());
            return;
        }
        let cfg = editor.spatial_menu_config();
        let snap = editor.spatial_menu_snapshot();
        header_row(ui, editor, &cfg, &snap);
        if !cfg.enabled {
            return;
        }
        ui.add_space(4.0);
        mini_preview_swatch(ui, editor, &cfg, &snap);
        ui.add_space(4.0);

        let tab_id = ui.make_persistent_id("lumap-spatial-menu-tab");
        let mut active_tab = ui
            .data_mut(|d| d.get_temp::<MenuTab>(tab_id))
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            for tab in MenuTab::ALL {
                if theme::choice(ui, active_tab == tab, tab.label()).clicked() {
                    active_tab = tab;
                    ui.data_mut(|d| d.insert_temp(tab_id, tab));
                }
            }
        });
        ui.add_space(4.0);
        match active_tab {
            MenuTab::LookAndFeel => look_and_feel_tab(ui, editor, &cfg),
            MenuTab::Hand => hand_tab(ui, editor, &cfg),
            MenuTab::GyroPointer => gyro_tab(ui, editor, &cfg),
            MenuTab::Controller => controller_tab(ui, editor, &cfg, &snap),
            MenuTab::WallButtons => wall_buttons_tab(ui, editor),
        }
    });
}

fn header_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &SpatialMenuConfig,
    snap: &SpatialMenuSnapshot,
) {
    ui.horizontal_wrapped(|ui| {
        let mut enabled = cfg.enabled;
        if theme::toggle(ui, &mut enabled, "Wall controls & menus")
            .on_hover_text("Show contextual radial/tile menus on wall items and bedside wall action buttons. Automatically pauses during live shows and wall games.")
            .changed()
        {
            editor.set_spatial_menu_enabled(enabled);
        }
        let tone = if snap.paused_for_show {
            PillTone::Warning
        } else if !snap.enabled {
            PillTone::Neutral
        } else if snap.menu_open {
            PillTone::Info
        } else {
            PillTone::Signal
        };
        theme::pill_tone(ui, &snap.pill_text, tone)
            .on_hover_text("Live status of contextual wall menus and interactive wall buttons.");

        if cfg.enabled
            && ui.add(egui::Button::new("Reset defaults").small().min_size(egui::vec2(18.0, 20.0)))
                .on_hover_text("Restore default skin, animation, dwell timing, and controller bindings.")
                .clicked()
        {
            editor.reset_spatial_menu_defaults();
        }
    });
}

fn mini_preview_swatch(
    ui: &mut egui::Ui,
    editor: &Editor,
    cfg: &SpatialMenuConfig,
    snap: &SpatialMenuSnapshot,
) {
    let night_active = editor.night_status().active;
    let eff_anim = cfg.effective_animation(night_active);
    let pal = skin_palette(cfg.skin, cfg.custom_accent);
    let dwell_id = ui.make_persistent_id("lumap-menu-preview-dwell");
    let mut dwell_demo = ui.data_mut(|d| d.get_temp::<f32>(dwell_id)).unwrap_or(0.62);

    let desired_w = ui.available_width().clamp(200.0, 380.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, 92.0), egui::Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!(
                "Menu preview: {} skin, {} motion",
                cfg.skin.label(),
                eff_anim.label()
            ),
        )
    });
    if resp.clicked() {
        dwell_demo = if dwell_demo > 0.9 {
            0.25
        } else {
            (dwell_demo + 0.25).min(1.0)
        };
        ui.data_mut(|d| d.insert_temp(dwell_id, dwell_demo));
    } else if resp.hovered() {
        let dt = ui.input(|i| i.unstable_dt).clamp(0.0, 0.05);
        dwell_demo = (dwell_demo + dt * 0.55) % 1.05;
        ui.data_mut(|d| d.insert_temp(dwell_id, dwell_demo));
        ui.ctx().request_repaint();
    }

    let shown_dwell = if snap.dwell_progress > 0.01 {
        snap.dwell_progress
    } else {
        dwell_demo.clamp(0.05, 1.0)
    };
    paint_preview_menu(ui, rect, cfg, &pal, eff_anim, night_active, shown_dwell);
    let _ = resp.on_hover_text(
        "Live preview of skin, animation, and circular Dwell Timer Ring. Hover or click to step.",
    );
}

fn paint_preview_menu(
    ui: &egui::Ui,
    rect: egui::Rect,
    cfg: &SpatialMenuConfig,
    pal: &lumap_sources::spatial_menu::SkinPalette,
    eff_anim: SpatialMenuAnimation,
    night_active: bool,
    shown_dwell: f32,
) {
    let p = ui.painter_at(rect);
    let to_col = |rgb: [f32; 3], a: f32| {
        let cap = if night_active { 0.65 } else { 0.92 };
        Color32::from_rgba_unmultiplied(
            (rgb[0] * cap * 255.0).round().clamp(0.0, 235.0) as u8,
            (rgb[1] * cap * 255.0).round().clamp(0.0, 235.0) as u8,
            (rgb[2] * cap * 255.0).round().clamp(0.0, 235.0) as u8,
            (a * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    };
    let plate = Color32::from_rgba_unmultiplied(
        pal.plate_rgb[0] as u8,
        pal.plate_rgb[1] as u8,
        pal.plate_rgb[2] as u8,
        (cfg.backing_opacity.clamp(0.0, MAX_BACKING_OPACITY) * 240.0) as u8,
    );
    p.rect(
        rect,
        CornerRadius::same(8),
        plate,
        Stroke::new(1.0, to_col(pal.border, 0.7)),
        egui::StrokeKind::Inside,
    );
    let hub = egui::pos2(rect.left() + 74.0, rect.center().y);
    let anchor = egui::pos2(rect.left() + 26.0, rect.center().y + 12.0);
    if cfg.gyro_anchor == GyroMenuAnchor::FollowPointer {
        p.line_segment([anchor, hub], Stroke::new(1.5, to_col(pal.accent, 0.55)));
        p.circle_filled(anchor, 3.5, to_col(pal.accent, 0.85));
    }
    let tile_r = (26.0 * cfg.button_scale).clamp(20.0, 34.0);
    let (accent_col, border_col, text_col) = (
        to_col(pal.accent, 0.92),
        to_col(pal.border, 0.75),
        to_col(pal.text, 0.92),
    );
    if eff_anim == SpatialMenuAnimation::OrbitSlide {
        draw_arc(
            &p,
            hub,
            tile_r + 5.0,
            ui.input(|i| i.time) as f32 * 1.4,
            1.3,
            Stroke::new(2.0, accent_col),
        );
    }
    p.circle(hub, 12.0, plate, Stroke::new(1.4, border_col));
    for (idx, lbl) in ["Snooze", "Move", "Done"].iter().enumerate() {
        let ang = -FRAC_PI_2 + (idx as f32) * (TAU / 3.0);
        let center = hub + egui::vec2(tile_r * ang.cos(), tile_r * ang.sin());
        let tile_col = if idx == 2 {
            to_col(pal.danger, 0.78)
        } else if idx == 0 {
            accent_col
        } else {
            border_col
        };
        p.rect(
            egui::Rect::from_center_size(center, egui::vec2(38.0, 18.0)),
            CornerRadius::same(4),
            plate,
            Stroke::new(if idx == 0 { 1.6 } else { 1.0 }, tile_col),
            egui::StrokeKind::Inside,
        );
        p.text(
            center,
            egui::Align2::CENTER_CENTER,
            lbl,
            egui::FontId::proportional(11.0),
            text_col,
        );
    }
    let ring_center = egui::pos2(rect.right() - 52.0, rect.center().y - 4.0);
    p.circle_stroke(ring_center, 22.0, Stroke::new(2.0, to_col(pal.border, 0.4)));
    draw_arc(
        &p,
        ring_center,
        22.0,
        -FRAC_PI_2,
        shown_dwell * TAU,
        Stroke::new(3.0, accent_col),
    );
    p.text(
        ring_center,
        egui::Align2::CENTER_CENTER,
        format!("{:.0}%", shown_dwell * 100.0),
        egui::FontId::monospace(11.0),
        text_col,
    );
    p.text(
        egui::pos2(rect.center().x + 16.0, rect.bottom() - 12.0),
        egui::Align2::CENTER_CENTER,
        format!("{} | {}", cfg.skin.label(), eff_anim.label()),
        egui::FontId::proportional(11.0),
        to_col(pal.muted, 0.85),
    );
}

fn draw_arc(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    from: f32,
    sweep: f32,
    stroke: Stroke,
) {
    let steps = ((sweep.abs() / TAU) * 28.0).ceil().clamp(3.0, 28.0) as usize;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let a = from + sweep * (i as f32 / steps as f32);
            center + egui::vec2(radius * a.cos(), radius * a.sin())
        })
        .collect();
    painter.line(pts, stroke);
}

fn enum_combo_row<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    tip: &str,
    current: T,
    all: &[T],
    name_of: impl Fn(T) -> &'static str,
) -> Option<T> {
    let lbl = ui.label(label);
    let mut next = current;
    let cur_txt = name_of(current);
    let combo = egui::ComboBox::from_id_salt(salt)
        .selected_text(cur_txt)
        .show_ui(ui, |ui| {
            for &item in all {
                ui.selectable_value(&mut next, item, name_of(item));
            }
        });
    combo.response.widget_info({
        let name = label.to_string();
        let val = cur_txt.to_string();
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone());
            info.current_text_value = Some(val.clone());
            info
        }
    });
    combo.response.labelled_by(lbl.id).on_hover_text(tip);
    ui.end_row();
    (next != current).then_some(next)
}

fn look_and_feel_tab(ui: &mut egui::Ui, editor: &mut Editor, cfg: &SpatialMenuConfig) {
    egui::Grid::new("lumap-menu-look-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            if let Some(s) = enum_combo_row(ui, "lumap-menu-skin-combo", "Menu skin", "Dark-room projector theme for contextual menus and wall buttons.", cfg.skin, SpatialMenuSkin::ALL, SpatialMenuSkin::label) {
                editor.edit_spatial_menu_config("Change menu skin", |c| c.skin = s);
            }
            if let Some(a) = enum_combo_row(ui, "lumap-menu-anim-combo", "Menu animation", "Motion style when menus unfurl and confirm.", cfg.animation, SpatialMenuAnimation::ALL, SpatialMenuAnimation::label) {
                editor.edit_spatial_menu_config("Change menu animation", |c| c.animation = a);
            }
            if let Some(m) = enum_combo_row(ui, "lumap-menu-modality-combo", "Input mode", "Auto follows your latest active device, or locks to Hand, Gyro pointer, or Controller.", cfg.preferred_modality, ModalityPreference::ALL, ModalityPreference::label) {
                editor.edit_spatial_menu_config("Change menu input mode", |c| c.preferred_modality = m);
            }

            let lbl = ui.label("Backing darkness");
            let mut opacity_pct = cfg.backing_opacity * 100.0;
            let r = ui.add(egui::Slider::new(&mut opacity_pct, 0.0..=MAX_BACKING_OPACITY * 100.0).suffix(" %"))
                .labelled_by(lbl.id)
                .on_hover_text("Dark charcoal plate behind tiles so menus stay readable over busy walls.");
            if r.changed() { editor.edit_spatial_menu_config_live(false, |c| c.backing_opacity = opacity_pct / 100.0); }
            finish_drag(editor, &r);
            ui.end_row();

            let lbl = ui.label("Button scale");
            let mut scale = cfg.button_scale;
            let r = ui.add(egui::Slider::new(&mut scale, MIN_BUTTON_SCALE..=MAX_BUTTON_SCALE).suffix(" x"))
                .labelled_by(lbl.id)
                .on_hover_text("Scale radial slices and hand tiles.");
            if r.changed() { editor.edit_spatial_menu_config_live(false, |c| c.button_scale = scale); }
            finish_drag(editor, &r);
            ui.end_row();

            if cfg.skin == SpatialMenuSkin::CustomAccent {
                let lbl = ui.label("Custom accent colour");
                let mut rgb = cfg.custom_accent;
                if ui.color_edit_button_srgb(&mut rgb).labelled_by(lbl.id)
                    .on_hover_text("Pick custom accent tint used by the Custom accent skin.").changed()
                {
                    editor.edit_spatial_menu_config("Set custom menu accent", |c| c.custom_accent = rgb);
                }
                ui.end_row();
            }
        });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let mut reduced = cfg.reduced_motion;
        if theme::toggle(ui, &mut reduced, "Reduced motion")
            .on_hover_text("Force calm crossfade motion instead of spring or orbit animations.")
            .changed()
        {
            editor.edit_spatial_menu_config("Toggle reduced menu motion", |c| {
                c.reduced_motion = reduced;
            });
        }
        let mut haptics = cfg.haptics;
        if theme::toggle(ui, &mut haptics, "Menu haptics")
            .on_hover_text(
                "Emit gentle controller haptic ticks when opening, hovering, or confirming.",
            )
            .changed()
        {
            editor.edit_spatial_menu_config("Toggle menu haptics", |c| c.haptics = haptics);
        }
        let mut sound = cfg.sound_cues;
        if theme::toggle(ui, &mut sound, "Sound cues")
            .on_hover_text("Play soft spatial audio cues on menu open, hover, confirm, and cancel.")
            .changed()
        {
            editor.edit_spatial_menu_config("Toggle menu sound cues", |c| c.sound_cues = sound);
        }
    });
}

fn hand_tab(ui: &mut egui::Ui, editor: &mut Editor, cfg: &SpatialMenuConfig) {
    egui::Grid::new("lumap-menu-hand-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            if let Some(m) = enum_combo_row(ui, "lumap-menu-hand-mode", "Hand selection", "Hover dwell fills a circular ring; Pinch or fist clicks at once; Dwell or pinch supports both.", cfg.hand_select_mode, HandSelectMode::ALL, HandSelectMode::label) {
                editor.edit_spatial_menu_config("Change hand selection mode", |c| c.hand_select_mode = m);
            }
            let lbl = ui.label("Dwell hold time");
            let mut dwell = cfg.hand_dwell_ms;
            let r = ui.add(egui::DragValue::new(&mut dwell).range(MIN_HAND_DWELL_MS..=MAX_HAND_DWELL_MS).speed(15.0).suffix(" ms"))
                .labelled_by(lbl.id).on_hover_text("Time to fill the Dwell Timer Ring (destructive actions hold 1.5x longer).");
            if r.changed() { editor.edit_spatial_menu_config_live(false, |c| c.hand_dwell_ms = dwell); }
            finish_drag(editor, &r);
            ui.end_row();

            let lbl = ui.label("Frame-drop grace");
            let mut grace = cfg.hand_grace_ms;
            let r = ui.add(egui::DragValue::new(&mut grace).range(0..=MAX_HAND_GRACE_MS).speed(10.0).suffix(" ms"))
                .labelled_by(lbl.id).on_hover_text("Hold dwell progress briefly across dropped webcam frames instead of resetting.");
            if r.changed() { editor.edit_spatial_menu_config_live(false, |c| c.hand_grace_ms = grace); }
            finish_drag(editor, &r);
            ui.end_row();

            let lbl = ui.label("Auto-dismiss away");
            let mut away = cfg.hand_auto_dismiss_secs;
            let r = ui.add(egui::DragValue::new(&mut away).range(MIN_AUTO_DISMISS_SECS..=MAX_AUTO_DISMISS_SECS).speed(0.1).suffix(" s"))
                .labelled_by(lbl.id).on_hover_text("Close the menu automatically if your hand leaves view.");
            if r.changed() { editor.edit_spatial_menu_config_live(false, |c| c.hand_auto_dismiss_secs = away); }
            finish_drag(editor, &r);
            ui.end_row();
        });
}

fn gyro_tab(ui: &mut egui::Ui, editor: &mut Editor, cfg: &SpatialMenuConfig) {
    egui::Grid::new("lumap-menu-gyro-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            if let Some(a) = enum_combo_row(ui, "lumap-menu-gyro-anchor", "Gyro menu anchor", "Follow pointer glides the menu with your aim (connected by a subtle tether); Anchored to item keeps the ring on the item.", cfg.gyro_anchor, GyroMenuAnchor::ALL, GyroMenuAnchor::label) {
                editor.edit_spatial_menu_config("Change gyro menu anchor", |c| c.gyro_anchor = a);
            }
            let lbl = ui.label("Gyro sensitivity");
            let mut sens = cfg.gyro_sensitivity;
            let r = ui.add(egui::Slider::new(&mut sens, 0.5..=2.0).suffix(" x"))
                .labelled_by(lbl.id).on_hover_text("Pointer responsiveness when aiming across radial slices.");
            if r.changed() { editor.edit_spatial_menu_config_live(false, |c| c.gyro_sensitivity = sens); }
            finish_drag(editor, &r);
            ui.end_row();
        });
    ui.label(
        RichText::new(
            "Tip: Press L3 or R3 to re-centre the gyro pointer without accidental clicks.",
        )
        .weak()
        .small(),
    );
}

fn controller_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &SpatialMenuConfig,
    snap: &SpatialMenuSnapshot,
) {
    egui::Grid::new("lumap-menu-pad-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            if let Some(g) = enum_combo_row(
                ui,
                "lumap-menu-glyph-style",
                "Button glyphs",
                "Choose PlayStation, Xbox, Generic, or Auto-detected button labels.",
                cfg.glyph_style,
                ControllerGlyphStyle::ALL,
                ControllerGlyphStyle::label,
            ) {
                editor.edit_spatial_menu_config("Change controller glyph style", |c| {
                    c.glyph_style = g;
                });
            }
            let lbl = ui.label("Stick deadzone");
            let mut dz_pct = cfg.stick_deadzone * 100.0;
            let r = ui
                .add(egui::Slider::new(&mut dz_pct, 8.0..=50.0).suffix(" %"))
                .labelled_by(lbl.id)
                .on_hover_text(
                    "Radial deadzone before stick deflection highlights a radial slice.",
                );
            if r.changed() {
                editor.edit_spatial_menu_config_live(false, |c| c.stick_deadzone = dz_pct / 100.0);
            }
            finish_drag(editor, &r);
            ui.end_row();
        });
    let mut release_confirm = cfg.confirm_on_stick_release;
    if theme::toggle(ui, &mut release_confirm, "Confirm on stick release")
        .on_hover_text("Trigger the highlighted radial slice as soon as you let go of the stick.")
        .changed()
    {
        editor.edit_spatial_menu_config("Toggle confirm on stick release", |c| {
            c.confirm_on_stick_release = release_confirm;
        });
    }
    egui::CollapsingHeader::new("Controller bindings")
        .id_salt("lumap-menu-bindings")
        .default_open(false)
        .show(ui, |ui| {
            bindings_grid(ui, editor, cfg, snap);
        });
}

type BindingRow<'a> = (
    &'a str,
    &'a str,
    &'a str,
    GamepadButtonId,
    fn(&mut SpatialMenuBindings, GamepadButtonId),
);

fn bindings_grid(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cfg: &SpatialMenuConfig,
    snap: &SpatialMenuSnapshot,
) {
    let (style, detected) = (cfg.glyph_style, snap.detected_glyph_style);
    egui::Grid::new("lumap-menu-bindings-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let rows: [BindingRow<'_>; 7] = [
                (
                    "Bind Open",
                    "open",
                    "Button that opens or closes the wall context menu.",
                    cfg.bindings.open,
                    |b, v| b.open = v,
                ),
                (
                    "Bind Confirm",
                    "confirm",
                    "Button that confirms the focused menu action.",
                    cfg.bindings.confirm,
                    |b, v| b.confirm = v,
                ),
                (
                    "Bind Cancel",
                    "cancel",
                    "Button that cancels out of the wall menu.",
                    cfg.bindings.cancel,
                    |b, v| b.cancel = v,
                ),
                (
                    "Bind Grab",
                    "grab",
                    "Button that starts carrying the focused piece to another wall.",
                    cfg.bindings.grab,
                    |b, v| b.grab = v,
                ),
                (
                    "Bind Quick Pin",
                    "quick_pin",
                    "Button that drops a quick memory note onto the pointed wall spot.",
                    cfg.bindings.quick_pin,
                    |b, v| b.quick_pin = v,
                ),
                (
                    "Bind Previous Item",
                    "prev",
                    "Button that cycles backward through targets on the current wall.",
                    cfg.bindings.prev_item,
                    |b, v| b.prev_item = v,
                ),
                (
                    "Bind Next Item",
                    "next",
                    "Button that cycles forward through targets on the current wall.",
                    cfg.bindings.next_item,
                    |b, v| b.next_item = v,
                ),
            ];
            for (label, salt, tip, current, apply) in rows {
                if let Some(next) = enum_combo_row(
                    ui,
                    ("lumap-menu-bind", salt),
                    label,
                    tip,
                    current,
                    &GamepadButtonId::ALL,
                    |b| b.glyph(style, detected),
                ) {
                    editor.edit_spatial_menu_config(&format!("Rebind {label}"), |c| {
                        apply(&mut c.bindings, next);
                    });
                }
            }
        });
}

fn wall_buttons_tab(ui: &mut egui::Ui, editor: &mut Editor) {
    let wb_cfg = editor.wall_buttons_config();
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(egui::Button::new("+ Add wall button").min_size(egui::vec2(18.0, 22.0)))
            .on_hover_text("Add an interactive bedside or doorway button onto a mapped wall.")
            .clicked()
        {
            let surf = editor
                .project
                .surfaces
                .first()
                .map(|s| s.id.clone())
                .unwrap_or_default();
            editor.add_wall_button(WallButton {
                label: "Bedside control".into(),
                surface_id: surf,
                ..Default::default()
            });
        }
        let lbl = ui.label("Button cooldown");
        let mut cd = wb_cfg.cooldown_ms;
        let cd_r = ui
            .add(
                egui::DragValue::new(&mut cd)
                    .range(150..=3000)
                    .speed(25.0)
                    .suffix(" ms"),
            )
            .labelled_by(lbl.id)
            .on_hover_text("Anti-bounce cooldown after any wall button fires.");
        if cd_r.changed() {
            editor.edit_wall_buttons_live(false, |c| c.cooldown_ms = cd);
        }
        finish_drag(editor, &cd_r);
    });
    if wb_cfg.buttons.is_empty() {
        ui.label(
            RichText::new(
                "No wall buttons yet -- add one for lights, wind-down, cues, or follower pins.",
            )
            .weak()
            .small(),
        );
        return;
    }
    let surface_ids: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    for btn in &wb_cfg.buttons {
        wall_button_row(ui, editor, btn, &surface_ids);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WallButtonActionPreset {
    ToggleAmbient,
    CueGo,
    BlackoutToggle,
    HomeAssistantLight,
    WallToast,
}

impl WallButtonActionPreset {
    const ALL: [Self; 5] = [
        Self::ToggleAmbient,
        Self::CueGo,
        Self::BlackoutToggle,
        Self::HomeAssistantLight,
        Self::WallToast,
    ];
    const fn label(self) -> &'static str {
        match self {
            Self::ToggleAmbient => "Show Ambient",
            Self::CueGo => "Next Cue GO",
            Self::BlackoutToggle => "Blackout wall",
            Self::HomeAssistantLight => "Home Assistant light",
            Self::WallToast => "Wall toast",
        }
    }
    fn from_action(action: &RuleAction) -> Self {
        match action {
            RuleAction::CueGo { .. } => Self::CueGo,
            RuleAction::Blackout { .. } => Self::BlackoutToggle,
            RuleAction::CallWebhook { .. } => Self::HomeAssistantLight,
            RuleAction::WallToast { .. } => Self::WallToast,
            _ => Self::ToggleAmbient,
        }
    }
    fn into_action(self) -> RuleAction {
        match self {
            Self::ToggleAmbient => RuleAction::Ambient { on: true },
            Self::CueGo => RuleAction::CueGo { cue: String::new() },
            Self::BlackoutToggle => RuleAction::Blackout { on: true },
            Self::HomeAssistantLight => RuleAction::CallWebhook {
                target_id: "home_assistant".into(),
                service: "light.toggle".into(),
                payload_json: "{}".into(),
            },
            Self::WallToast => RuleAction::WallToast {
                text: "Bedside tap".into(),
                duration_ms: 3000,
            },
        }
    }
}

fn wall_button_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    btn: &WallButton,
    surface_ids: &[String],
) {
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let mut label = btn.label.clone();
            let edit_r = theme::named(
                ui.add(egui::TextEdit::singleline(&mut label).desired_width(110.0))
                    .on_hover_text("Button label shown on the wall."),
                &format!("Button {} label", btn.id),
            );
            if edit_r.changed() {
                let id = btn.id.clone();
                editor.edit_wall_buttons("Rename wall button", |c| {
                    if let Some(b) = c.get_mut(&id) {
                        b.label = label;
                    }
                });
            }
            let mut on = btn.enabled;
            if theme::named(
                theme::toggle(ui, &mut on, "Enabled"),
                &format!("Enabled {}", btn.id),
            )
            .changed()
            {
                let id = btn.id.clone();
                editor.edit_wall_buttons("Toggle wall button", |c| {
                    if let Some(b) = c.get_mut(&id) {
                        b.enabled = on;
                    }
                });
            }
            if theme::named(
                ui.add(
                    egui::Button::new("Test")
                        .small()
                        .min_size(egui::vec2(18.0, 20.0)),
                )
                .on_hover_text("Simulate pressing this wall button now."),
                &format!("Test {}", btn.id),
            )
            .clicked()
            {
                let now = editor.sources.time();
                editor.trigger_wall_button(&btn.id, now);
            }
            if theme::named(
                theme::danger_button(ui, "Remove")
                    .on_hover_text("Remove this wall button (undoable)."),
                &format!("Remove {}", btn.id),
            )
            .clicked()
            {
                editor.remove_wall_button(&btn.id);
            }
        });
        ui.horizontal_wrapped(|ui| {
            wall_button_surface_combo(ui, editor, btn, surface_ids);
            wall_button_icon_combo(ui, editor, btn);
            wall_button_action_combo(ui, editor, btn);
            let mut dwell = btn.dwell_ms;
            let d_r = theme::named(
                ui.add(
                    egui::DragValue::new(&mut dwell)
                        .range(MIN_WALL_BUTTON_DWELL_MS..=MAX_WALL_BUTTON_DWELL_MS)
                        .speed(15.0)
                        .suffix(" ms"),
                )
                .on_hover_text("Radial dwell confirmation time (350 ms default)."),
                &format!("Button {} dwell", btn.id),
            );
            if d_r.changed() {
                let id = btn.id.clone();
                editor.edit_wall_buttons_live(false, |c| {
                    if let Some(b) = c.get_mut(&id) {
                        b.dwell_ms = dwell;
                    }
                });
            }
            finish_drag(editor, &d_r);
        });
    });
}

fn wall_button_surface_combo(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    btn: &WallButton,
    surface_ids: &[String],
) {
    let mut next = btn.surface_id.clone();
    let combo = egui::ComboBox::from_id_salt(("lumap-wb-surf", &btn.id))
        .selected_text(&btn.surface_id)
        .show_ui(ui, |ui| {
            for sid in surface_ids {
                ui.selectable_value(&mut next, sid.clone(), sid);
            }
        });
    let resp = combo
        .response
        .on_hover_text("Mapped surface where this interactive wall button sits.");
    resp.widget_info({
        let (name, val) = (format!("Button {} surface", btn.id), btn.surface_id.clone());
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone());
            info.current_text_value = Some(val.clone());
            info
        }
    });
    if next != btn.surface_id {
        let id = btn.id.clone();
        editor.edit_wall_buttons("Move wall button surface", |c| {
            if let Some(b) = c.get_mut(&id) {
                b.surface_id = next;
            }
        });
    }
}

fn wall_button_icon_combo(ui: &mut egui::Ui, editor: &mut Editor, btn: &WallButton) {
    let mut next = btn.icon;
    let combo = egui::ComboBox::from_id_salt(("lumap-wb-icon", &btn.id))
        .selected_text(btn.icon.label())
        .show_ui(ui, |ui| {
            for ic in WallButtonIcon::ALL {
                ui.selectable_value(&mut next, *ic, ic.label());
            }
        });
    let resp = combo
        .response
        .on_hover_text("Vector icon drawn inside this wall button ring.");
    resp.widget_info({
        let (name, val) = (
            format!("Button {} icon", btn.id),
            btn.icon.label().to_string(),
        );
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone());
            info.current_text_value = Some(val.clone());
            info
        }
    });
    if next != btn.icon {
        let id = btn.id.clone();
        editor.edit_wall_buttons("Change wall button icon", |c| {
            if let Some(b) = c.get_mut(&id) {
                b.icon = next;
            }
        });
    }
}

fn wall_button_action_combo(ui: &mut egui::Ui, editor: &mut Editor, btn: &WallButton) {
    let current = WallButtonActionPreset::from_action(&btn.action);
    let mut next = current;
    let combo = egui::ComboBox::from_id_salt(("lumap-wb-act", &btn.id))
        .selected_text(current.label())
        .show_ui(ui, |ui| {
            for p in WallButtonActionPreset::ALL {
                ui.selectable_value(&mut next, p, p.label());
            }
        });
    let resp = combo
        .response
        .on_hover_text("Automation action triggered when pointing or holding here.");
    resp.widget_info({
        let (name, val) = (
            format!("Button {} action", btn.id),
            current.label().to_string(),
        );
        move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name.clone());
            info.current_text_value = Some(val.clone());
            info
        }
    });
    if next != current {
        let id = btn.id.clone();
        editor.edit_wall_buttons("Change wall button action", |c| {
            if let Some(b) = c.get_mut(&id) {
                b.action = next.into_action();
            }
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "menu_tests.rs"]
mod tests;
