//! The controls under the Simulated Wall picture: what it shows, the room light, whose eyes it
//! looks through, the two picture toggles, the touch simulator, and the Options menu. The
//! picture's right-click menu is built here too, from the same items.

use super::super::canvas::CanvasState;
use super::super::panels::missing;
use super::super::panels::steps::map_views::SeenFrom;
use super::super::Editor;
use super::{pin_virtual_controller, WallSimState, WallSimView};
use crate::settings::{AmbientLightMode, WallSimModeSetting, WallSimSettings};
use eframe::egui::{self, RichText, Vec2};

/// The three things the picture can show, in the order of their buttons.
const MODES: [WallSimModeSetting; 3] = [
    WallSimModeSetting::SimulatedWall,
    WallSimModeSetting::RawProjector,
    WallSimModeSetting::SplitWipeCompare,
];

/// Room-light presets: `(label, level, where the level comes from)`. `None` keeps the level.
const LIGHT_PRESETS: [(&str, Option<f32>, AmbientLightMode); 4] = [
    ("Midnight (0%)", Some(0.0), AmbientLightMode::CustomSlider),
    ("Dim Lamp (25%)", Some(0.25), AmbientLightMode::CustomSlider),
    (
        "Measured Scan Light",
        None,
        AmbientLightMode::MeasuredFromScan,
    ),
    ("Daylight (80%)", Some(0.80), AmbientLightMode::CustomSlider),
];

const BLUR_LABEL: &str = "Blur and shadows";
const BLUR_HELP: &str = "Add the soft focus, the shadows objects cast and the room light the \
                         scan measured, so the picture looks like the real wall. Turn it off \
                         for a clean, sharp picture.";
const GLOW_LABEL: &str = "Controller glow";
const GLOW_HELP: &str = "Show the light of the game controller on the wall where it is pinned \
                         (right-click the picture to pin it).";

/// The step the touch simulator waits for. These two only change this window, never the wall,
/// so they work during a show too.
const TO_SIMULATED: (&str, &str, &str) = (
    "A drag in Side by side moves the divider.",
    "Switch to Simulated",
    "Shows the simulated wall, where a drag in the picture touches it.",
);
/// The step the divider's direction waits for.
const TO_SIDE_BY_SIDE: (&str, &str, &str) = (
    "Only Side by side has a divider.",
    "Switch to Side by side",
    "Shows the bare wall beside the projection, with a divider between them.",
);

/// A view mode's short button label.
pub(super) const fn mode_label(mode: WallSimModeSetting) -> &'static str {
    match mode {
        WallSimModeSetting::SimulatedWall => "Simulated",
        WallSimModeSetting::RawProjector => "As sent",
        WallSimModeSetting::SplitWipeCompare => "Side by side",
    }
}

/// What a view mode shows, in plain words, for its tooltip.
pub(super) const fn mode_help(mode: WallSimModeSetting) -> &'static str {
    match mode {
        WallSimModeSetting::SimulatedWall => {
            "The photo of your room with the projection on it, the way it will look on the wall."
        }
        WallSimModeSetting::RawProjector => {
            "Only the picture the projector sends, on black, without the room."
        }
        WallSimModeSetting::SplitWipeCompare => {
            "The bare wall on one side and the projection on the other. Drag in the picture to \
             move the divider."
        }
    }
}

/// The touch simulator needs to be dragged in the picture, and in Wipe a drag there moves the
/// divider instead, so it is only offered in the other two modes.
pub(super) const fn touch_sim_available(mode: WallSimModeSetting) -> bool {
    !matches!(mode, WallSimModeSetting::SplitWipeCompare)
}

/// Draws the controls. Returns true when a persisted setting changed.
pub(super) fn bottom_micro_bar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
) -> bool {
    let mut changed = false;
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for mode in MODES {
            if crate::theme::choice(ui, cfg.mode == mode, mode_label(mode))
                .on_hover_text(mode_help(mode))
                .clicked()
            {
                cfg.mode = mode;
                changed = true;
            }
        }
        ui.separator();
        changed |= room_light(ui, cfg);
    });
    ui.horizontal_wrapped(|ui| {
        viewpoint_combo(ui, editor, canvas, state);
        if ui
            .add(crate::theme::Switch::toggle(cfg.optics_sim, BLUR_LABEL))
            .on_hover_text(BLUR_HELP)
            .clicked()
        {
            cfg.optics_sim = !cfg.optics_sim;
            changed = true;
        }
        if ui
            .add(crate::theme::Switch::toggle(
                cfg.show_controller_glow,
                GLOW_LABEL,
            ))
            .on_hover_text(GLOW_HELP)
            .clicked()
        {
            cfg.show_controller_glow = !cfg.show_controller_glow;
            changed = true;
        }
        touch_sim_button(ui, state, cfg.mode);
        if !touch_sim_available(cfg.mode)
            && missing::fix_button(ui, false, TO_SIMULATED, "use the touch simulator")
        {
            cfg.mode = WallSimModeSetting::SimulatedWall;
            changed = true;
        }
        let menu = ui.menu_button("Room and light", |ui| options_items(ui, editor, state, cfg));
        changed |= menu.inner.unwrap_or(false);
        menu.response.on_hover_text(
            "Room light presets, the direction of the wipe, and how this window behaves.",
        );
    });
    changed
}

/// Width of the room light slider in points.
const LIGHT_SLIDER_W: f32 = 72.0;

/// The room light controls as one block, as wide as they are, so a narrow window moves the
/// whole block to the next row: it never splits Dark from its slider, and the slider (which
/// takes whatever is left of a row) never runs off the edge.
fn room_light(ui: &mut egui::Ui, cfg: &mut WallSimSettings) -> bool {
    let small = egui::TextStyle::Small.resolve(ui.style());
    let button = egui::TextStyle::Button.resolve(ui.style());
    let text_w = |text: &str, font: &egui::FontId| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    };
    let width = text_w("Dark", &small)
        + LIGHT_SLIDER_W
        + text_w("Light", &small)
        + text_w("Scan", &button)
        + 11.0
        + ui.spacing().icon_spacing
        + 2.0 * ui.spacing().button_padding.x
        + 3.0 * ui.spacing().item_spacing.x;
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| room_light_controls(ui, cfg),
    )
    .inner
}

/// The Dark to Light slider and the button that goes back to the light the scan measured.
fn room_light_controls(ui: &mut egui::Ui, cfg: &mut WallSimSettings) -> bool {
    let mut changed = false;
    ui.label(RichText::new("Dark").weak().small());
    ui.spacing_mut().slider_width = LIGHT_SLIDER_W;
    let mut lvl = cfg.room_ambient;
    let slider = ui
        .add(egui::Slider::new(&mut lvl, 0.0..=1.0).show_value(false))
        .on_hover_text(format!(
            "How bright the room is: {:.0}%. A brighter room washes the projection out.",
            lvl * 100.0
        ));
    slider.widget_info(|| egui::WidgetInfo::slider(true, f64::from(lvl), "Room light level"));
    if slider.changed() {
        cfg.room_ambient = lvl;
        cfg.ambient_source = AmbientLightMode::CustomSlider;
        changed = true;
    }
    ui.label(RichText::new("Light").weak().small());
    let scan_on = cfg.ambient_source == AmbientLightMode::MeasuredFromScan;
    if ui
        .add(crate::theme::Switch::toggle(scan_on, "Scan"))
        .on_hover_text("Use the room light that was measured during the scan.")
        .clicked()
    {
        cfg.ambient_source = AmbientLightMode::MeasuredFromScan;
        changed = true;
    }
    changed
}

/// The button that steps the touch simulator through Off, Shadow and Spot. Greyed out in Wipe.
fn touch_sim_button(ui: &mut egui::Ui, state: &mut WallSimState, mode: WallSimModeSetting) {
    let label = format!("Sim: {}", state.sim_touch_mode.label());
    if ui
        .add_enabled(touch_sim_available(mode), egui::Button::new(label).small())
        .on_hover_text(
            "Pretend someone touches the wall: drag in the picture to cast a shadow or shine a \
             light spot, to try effects that react to people. Click to step through Off, Shadow \
             and Spot.",
        )
        .on_disabled_hover_text(
            "Not in Side by side: there a drag in the picture moves the divider. Choose \
             Simulated or As sent to use the touch simulator.",
        )
        .clicked()
    {
        state.sim_touch_mode = state.sim_touch_mode.next();
        state.sim_pointer = None;
    }
}

fn viewpoint_combo(
    ui: &mut egui::Ui,
    editor: &Editor,
    canvas: &CanvasState,
    state: &mut WallSimState,
) {
    let label = match &state.view {
        WallSimView::FollowCanvas => "Same as the canvas".to_string(),
        WallSimView::AllProjectors(s) => format!("View: {}", s.label()),
        WallSimView::SingleProjector(id) => format!("Proj: {id}"),
    };
    let shown = match state.effective_view(editor, canvas) {
        WallSimView::AllProjectors(s) => format!("every projector, seen from {}", s.label()),
        WallSimView::SingleProjector(id) => format!("projector {id}"),
        WallSimView::FollowCanvas => "the canvas".to_owned(),
    };
    let current = label.clone();
    egui::ComboBox::from_id_salt("wall-sim-view-combo")
        .selected_text(label)
        .width(148.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(
                    matches!(state.view, WallSimView::FollowCanvas),
                    "Same as the canvas",
                )
                .clicked()
            {
                state.view = WallSimView::FollowCanvas;
            }
            if !editor.scans.ready().is_empty() {
                if ui
                    .selectable_label(
                        state.view == WallSimView::AllProjectors(SeenFrom::MainCamera),
                        "All Projectors (Main Camera)",
                    )
                    .clicked()
                {
                    state.view = WallSimView::AllProjectors(SeenFrom::MainCamera);
                }
                for vp in &editor.project.viewpoints {
                    let v = WallSimView::AllProjectors(SeenFrom::Audience(vp.id.clone()));
                    if ui
                        .selectable_label(state.view == v, format!("Audience: {}", vp.name))
                        .clicked()
                    {
                        state.view = v;
                    }
                }
            }
            for out in &editor.project.outputs {
                let v = WallSimView::SingleProjector(out.id.clone());
                if ui
                    .selectable_label(state.view == v, format!("Proj: {}", out.id))
                    .clicked()
                {
                    state.view = v;
                }
            }
        })
        .response
        .on_hover_text(format!(
            "Whose eyes to look through. Same as the canvas shows what the editor shows; right \
             now that is {shown}."
        ))
        .widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(
                egui::accesskit::Role::ComboBox,
                true,
                "Practice wall view",
            );
            info.current_text_value = Some(current.clone());
            info
        });
}

/// Everything that used to be reachable only by right-clicking the picture and has no button
/// of its own: light presets, the wipe's direction, how the window behaves, and the resets.
fn options_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
) -> bool {
    let mut changed = false;
    ui.label(RichText::new("Room light").weak().small());
    for (label, level, source) in LIGHT_PRESETS {
        if ui.button(label).clicked() {
            cfg.room_ambient = level.unwrap_or(cfg.room_ambient);
            cfg.ambient_source = source;
            changed = true;
            ui.close();
        }
    }
    ui.separator();
    let wipe = cfg.mode == WallSimModeSetting::SplitWipeCompare;
    if ui
        .add_enabled(wipe, egui::Button::new("Flip wipe axis"))
        .on_hover_text(
            "Turn the divider between upright (left and right) and level (top and bottom).",
        )
        .on_disabled_hover_text("Choose Side by side first: only Side by side has a divider.")
        .clicked()
    {
        state.split_vertical = !state.split_vertical;
        ui.close();
    }
    if !wipe && missing::fix_button(ui, false, TO_SIDE_BY_SIDE, "turn its divider") {
        cfg.mode = WallSimModeSetting::SplitWipeCompare;
        changed = true;
        ui.close();
    }
    for (value, label, help) in [
        (
            &mut cfg.follow_hold_wall,
            "Respect Hold the wall",
            "While the wall is held, show the held picture here too instead of your newest edits.",
        ),
        (
            &mut cfg.always_on_top,
            "Always on Top (Detached)",
            "Keep the popped-out window above other windows.",
        ),
        (
            &mut cfg.aspect_locked,
            "Lock Aspect Ratio",
            "Keep the window the shape of the picture while you resize it. Hold Shift to resize freely.",
        ),
    ] {
        if ui.checkbox(value, label).on_hover_text(help).changed() {
            changed = true;
        }
    }
    ui.separator();
    let placed = editor.room_lamps();
    let placed = placed.iter().filter(|l| l.place.is_some()).count();
    let clear = if placed > 1 {
        "Clear every lamp's place"
    } else {
        "Clear controller pin"
    };
    if placed > 0 && ui.button(clear).clicked() {
        editor.edit(|p| p.game.clear_places());
        ui.close();
    }
    if ui.button("Reset zoom").clicked() {
        state.zoom = 1.0;
        state.pan = Vec2::ZERO;
        ui.close();
    }
    changed
}

/// The picture's right-click menu: the bar's choices under their full names, the options, and
/// the two things that need the place that was clicked or end the session.
pub(super) fn context_menu_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut WallSimState,
    cfg: &mut WallSimSettings,
    eff: &WallSimView,
    ctx_uv: Option<[f32; 2]>,
) -> bool {
    let mut changed = false;
    for mode in MODES {
        if ui
            .selectable_label(cfg.mode == mode, mode_label(mode))
            .on_hover_text(mode_help(mode))
            .clicked()
        {
            cfg.mode = mode;
            changed = true;
            ui.close();
        }
    }
    if ui
        .checkbox(&mut cfg.optics_sim, BLUR_LABEL)
        .on_hover_text(BLUR_HELP)
        .changed()
    {
        changed = true;
    }
    if ui
        .checkbox(&mut cfg.show_controller_glow, GLOW_LABEL)
        .on_hover_text(GLOW_HELP)
        .changed()
    {
        changed = true;
    }
    ui.separator();
    changed |= options_items(ui, editor, state, cfg);
    if let Some(uv) = ctx_uv {
        let lamps = if editor.project.game.has_lamps() {
            editor.room_lamps()
        } else {
            Vec::new()
        };
        if lamps.is_empty() && ui.button("Pin virtual controller here").clicked() {
            pin_virtual_controller(editor, eff, uv, "");
            ui.close();
        }
        for lamp in lamps {
            if ui.button(format!("Put {} here", lamp.name)).clicked() {
                pin_virtual_controller(editor, eff, uv, &lamp.id);
                ui.close();
            }
        }
    }
    if ui.button("Close Mini-Window").clicked() {
        state.open = false;
        ui.close();
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_has_a_short_label_and_a_plain_explanation() {
        let labels: Vec<&str> = MODES.iter().map(|m| mode_label(*m)).collect();
        assert_eq!(labels, ["Simulated", "As sent", "Side by side"]);
        for mode in MODES {
            assert!(mode_help(mode).len() > 20, "{mode:?} explains itself");
            assert!(mode_help(mode).is_ascii());
        }
        assert!(mode_help(WallSimModeSetting::SplitWipeCompare).contains("divider"));
    }

    #[test]
    fn the_touch_simulator_is_not_offered_in_wipe() {
        assert!(touch_sim_available(WallSimModeSetting::SimulatedWall));
        assert!(touch_sim_available(WallSimModeSetting::RawProjector));
        assert!(!touch_sim_available(WallSimModeSetting::SplitWipeCompare));
    }

    #[test]
    fn light_presets_keep_their_levels_and_the_scan_one_keeps_the_slider() {
        let levels: Vec<Option<f32>> = LIGHT_PRESETS.iter().map(|p| p.1).collect();
        assert_eq!(levels, [Some(0.0), Some(0.25), None, Some(0.80)]);
        assert_eq!(LIGHT_PRESETS[2].2, AmbientLightMode::MeasuredFromScan);
    }

    #[test]
    fn viewpoint_combo_and_context_menu_use_plain_names() {
        use egui_kittest::kittest::Queryable as _;
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let canvas = CanvasState::default();
        let mut state = WallSimState::default();
        let mut cfg = WallSimSettings::default();
        let eff = WallSimView::FollowCanvas;
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(520.0, 260.0))
            .build_ui(|ui| {
                if ui.ctx().cumulative_frame_nr() == 0 {
                    crate::theme::apply(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                bottom_micro_bar(ui, &mut editor, &canvas, &mut state, &mut cfg);
                ui.separator();
                context_menu_items(ui, &mut editor, &mut state, &mut cfg, &eff, None);
            });
        h.run_steps(2);
        assert_eq!(
            egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Practice wall view"))
                .value()
                .as_deref(),
            Some("Same as the canvas")
        );
        h.get_by_label("Practice wall view").click();
        h.run_steps(2);
        assert!(h.query_by_label("Same as the canvas").is_some());
        assert!(h.query_by_label("View: Auto").is_none());
        assert!(h.query_all_by_label("As sent").count() >= 2);
        assert!(h.query_all_by_label("Side by side").count() >= 2);
        assert!(h.query_by_label("Room and light").is_some());
    }
}
