//! Companion studio, Presence & Boundaries: how soft and how dark a place may be before the
//! companion keeps off it. Simple mode is one strictness slider; Studio mode shows the blur
//! limit and the light floor themselves.

use super::super::super::Editor;
use super::super::missing;
use eframe::egui::{self, RichText};
use lumap_core::companion::{strictness_of, strictness_thresholds};

/// Simple mode's button.
pub const SIMPLE: &str = "Simple thresholds";
/// Studio mode's button.
pub const STUDIO: &str = "Studio thresholds";
/// Simple mode's slider.
pub const STRICTNESS: &str = "Strictness";

/// The avoid-blur and avoid-shadow switches, the mode buttons and the thresholds.
pub fn thresholds(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
) {
    let cfg = editor.project.companion.clone();
    ui.horizontal_wrapped(|ui| {
        let mut avoid_blur = cfg.auto_avoid_blur;
        if ui
            .checkbox(&mut avoid_blur, "Auto-avoid blurry zones")
            .changed()
        {
            editor.companion_settings(|c| c.auto_avoid_blur = avoid_blur);
        }
        let mut avoid_shadow = cfg.auto_avoid_shadows;
        if ui
            .checkbox(&mut avoid_shadow, "Auto-avoid shadows")
            .changed()
        {
            editor.companion_settings(|c| c.auto_avoid_shadows = avoid_shadow);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if crate::theme::choice(ui, !comp_ui.studio_thresholds, SIMPLE)
            .on_hover_text("One slider from relaxed to strict")
            .clicked()
        {
            comp_ui.studio_thresholds = false;
        }
        if crate::theme::choice(ui, comp_ui.studio_thresholds, STUDIO)
            .on_hover_text("Set the blur limit and the light floor yourself")
            .clicked()
        {
            comp_ui.studio_thresholds = true;
        }
    });
    let any = cfg.auto_avoid_blur || cfg.auto_avoid_shadows;
    let finished = if comp_ui.studio_thresholds {
        studio(ui, editor, cfg.auto_avoid_blur, cfg.auto_avoid_shadows)
    } else {
        simple(ui, editor, any)
    };
    if finished {
        editor.commit();
    }
}

/// The step under a threshold that sets nothing: the box above that makes it count.
const AVOID_BLUR: (&str, &str, &str) = (
    "It does not keep off blurry places yet.",
    "Avoid blurry zones",
    "Ticks Auto-avoid blurry zones above.",
);
/// See [`AVOID_BLUR`].
const AVOID_SHADOWS: (&str, &str, &str) = (
    "It does not keep off dark places yet.",
    "Avoid shadows",
    "Ticks Auto-avoid shadows above.",
);

/// One slider over both thresholds; returns whether a drag finished.
fn simple(ui: &mut egui::Ui, editor: &mut Editor, enabled: bool) -> bool {
    let cfg = &editor.project.companion;
    let mut s = strictness_of(cfg.max_blur_px, cfg.min_light);
    let r = ui
        .add_enabled(
            enabled,
            egui::Slider::new(&mut s, 0.0..=1.0)
                .text(STRICTNESS)
                .show_value(false),
        )
        .on_hover_text("Left keeps it almost anywhere; right only on sharp, bright places")
        .on_disabled_hover_text("Tick an Auto-avoid box to set how strict it is.");
    if !enabled && missing::fix(ui, editor.show_mode, AVOID_BLUR, "set how strict it is") {
        editor.companion_settings(|c| c.auto_avoid_blur = true);
    }
    if r.changed() {
        let (blur, light) = strictness_thresholds(s);
        editor.companion_settings_live(false, |c| {
            c.max_blur_px = blur;
            c.min_light = light;
        });
    }
    let (blur, light) = (
        editor.project.companion.max_blur_px,
        editor.project.companion.min_light,
    );
    ui.label(
        RichText::new(format!(
            "Up to {blur:.0} px of blur, at least {:.0}% light",
            light * 100.0
        ))
        .weak()
        .small(),
    );
    r.drag_stopped() || r.lost_focus()
}

/// The blur limit and the light floor; returns whether a drag finished.
fn studio(ui: &mut egui::Ui, editor: &mut Editor, blur_on: bool, shadow_on: bool) -> bool {
    let mut max_blur = editor.project.companion.max_blur_px;
    let blur_resp = ui
        .add_enabled(
            blur_on,
            egui::Slider::new(&mut max_blur, 4.0..=32.0).suffix(" px blur"),
        )
        .on_disabled_hover_text("Tick Auto-avoid blurry zones to set how much blur is allowed.");
    blur_resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, true, "Maximum blur threshold")
    });
    if !blur_on && missing::fix(ui, editor.show_mode, AVOID_BLUR, "set how much is allowed") {
        editor.companion_settings(|c| c.auto_avoid_blur = true);
    }
    if blur_resp.changed() {
        editor.companion_settings_live(false, |c| c.max_blur_px = max_blur);
    }
    let mut min_light = editor.project.companion.min_light;
    let light_resp = ui
        .add_enabled(
            shadow_on,
            egui::Slider::new(&mut min_light, 0.05..=0.80).text("Min light"),
        )
        .on_disabled_hover_text("Tick Auto-avoid shadows to set how much light is needed.");
    if !shadow_on && missing::fix(ui, editor.show_mode, AVOID_SHADOWS, "set the least light") {
        editor.companion_settings(|c| c.auto_avoid_shadows = true);
    }
    if light_resp.changed() {
        editor.companion_settings_live(false, |c| c.min_light = min_light);
    }
    blur_resp.drag_stopped()
        || blur_resp.lost_focus()
        || light_resp.drag_stopped()
        || light_resp.lost_focus()
}
