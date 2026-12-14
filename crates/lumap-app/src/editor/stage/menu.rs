//! Right-click menus on the stage: a projector's window, identify, display, scan, blends and
//! show-mode switch; on empty stage, add projectors and suggest blends.

use super::super::canvas::CanvasState;
use super::super::panels::steps::setup;
use super::super::panels::Actions;
use super::super::{Editor, MonitorInfo, Selection};
use eframe::egui::{self, Pos2, Rect};
use lumap_core::params::ParamValue;

/// What a right-click on the stage landed on, kept while its menu is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageTarget {
    /// A projector placed on the desktop (now selected).
    Projector(String),
    /// A display or empty stage.
    Empty,
}

/// The projector menu's item that opens or closes its window. The inspector's own button says
/// "Open window" / "Close window", and both can be on screen at once.
#[must_use]
pub fn window_label(open: bool) -> &'static str {
    if open {
        "Close its window"
    } else {
        "Open its window"
    }
}

/// The projector menu's item that flashes the projectors' names.
pub const IDENTIFY: &str = "Identify this projector";
/// The projector menu's submenu of displays.
pub const DISPLAYS: &str = "Put on a display";
/// The projector menu's item that scans it.
pub const SCAN: &str = "Scan it with the camera";
/// The projector menu's item that sets blend widths from the overlaps.
pub const BLENDS: &str = "Suggest blends from overlaps";
/// The projector menu's show-mode switch.
pub const SHOW_MODE: &str = "Lights up in show mode";
/// The empty stage's item that adds a projector.
pub const ADD: &str = "+ Add a projector";
/// The empty stage's item that makes a projector for each display.
pub const PER_DISPLAY: &str = "Make one projector per display";
/// The empty stage's item that suggests every blend.
pub const ALL_BLENDS: &str = "Suggest blends for every projector";

/// What a display is called in the "Put on a display" submenu.
#[must_use]
pub fn display_item(m: &MonitorInfo) -> String {
    format!("Onto {}", setup::display_label(m))
}

/// The projector under `pos`, topmost first, or empty stage.
#[must_use]
pub fn hit(rects: &[(String, Rect)], pos: Pos2) -> StageTarget {
    rects
        .iter()
        .rev()
        .find(|(_, r)| r.contains(pos))
        .map_or(StageTarget::Empty, |(id, _)| {
            StageTarget::Projector(id.clone())
        })
}

/// The stage's right-click menus.
pub fn show(
    response: &egui::Response,
    editor: &mut Editor,
    state: &mut CanvasState,
    monitors: &[MonitorInfo],
    actions: &mut Actions,
) {
    if response.secondary_clicked() {
        let pos = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos());
        let target = pos.map_or(StageTarget::Empty, |p| hit(&state.stage_rects, p));
        if let StageTarget::Projector(id) = &target {
            editor.selection = Selection::Output(id.clone());
            state.output = Some(id.clone());
        }
        state.menu.stage = Some(target);
    }
    response.context_menu(|ui| match state.menu.stage.clone() {
        Some(StageTarget::Projector(id)) => projector_menu(ui, editor, monitors, actions, &id),
        Some(StageTarget::Empty) => empty_menu(ui, editor, monitors, actions),
        None => ui.close(),
    });
}

fn projector_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    actions: &mut Actions,
    id: &str,
) {
    if editor.project.output(id).is_none() {
        ui.label("This projector is gone.");
        return;
    }
    ui.label(
        egui::RichText::new(format!("Projector \"{id}\""))
            .weak()
            .small(),
    );
    projector_items(ui, editor, monitors, actions, id);
}

/// The items a projector's menu offers wherever it is right-clicked, on the stage or on its
/// card in Rig: its window, identify, a display, a scan, blends and the show-mode switch.
pub fn projector_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    actions: &mut Actions,
    id: &str,
) {
    let open = editor.open_outputs.iter().any(|o| o == id);
    if ui
        .button(window_label(open))
        .on_hover_text("Its full-screen picture on the display it is placed on")
        .clicked()
    {
        editor.toggle_output_window(id);
        ui.close();
    }
    if ui
        .button(IDENTIFY)
        .on_hover_text("Show every projector's name and colour for three seconds")
        .clicked()
    {
        editor.identify(std::time::Instant::now());
        ui.close();
    }
    ui.add_enabled_ui(!monitors.is_empty(), |ui| {
        ui.menu_button(DISPLAYS, |ui| {
            for m in monitors {
                if ui.button(display_item(m)).clicked() {
                    editor.place_output(id, Some(m));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Off the displays (floating)").clicked() {
                editor.place_output(id, None);
                ui.close();
            }
        })
        .response
        .on_disabled_hover_text("No display is connected.");
    });
    if ui
        .button(SCAN)
        .on_hover_text("Run a room scan for this projector only")
        .clicked()
    {
        actions.scan = Some((super::super::scan::Kind::Full, Some(id.to_string())));
        ui.close();
    }
    if ui
        .button(BLENDS)
        .on_hover_text("Set blend widths where placed projectors overlap")
        .clicked()
    {
        editor.suggest_blends();
        ui.close();
    }
    let address = format!("/output/{id}/enabled");
    let mut on = editor
        .get_param(&address)
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if ui
        .checkbox(&mut on, SHOW_MODE)
        .on_hover_text("Off: this projector stays dark when the show runs")
        .changed()
    {
        editor.set_param(&address, ParamValue::Bool(on));
        editor.commit();
    }
}

fn empty_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    actions: &mut Actions,
) {
    if ui
        .button(ADD)
        .on_hover_text("A new projector, not on a display yet")
        .clicked()
    {
        editor.add_output();
        ui.close();
    }
    if ui
        .add_enabled(monitors.len() > 1, egui::Button::new(PER_DISPLAY))
        .on_hover_text("A projector for every display that is not the editor's")
        .on_disabled_hover_text("Plug in a second display first.")
        .clicked()
    {
        actions.create_outputs = true;
        ui.close();
    }
    if ui
        .button(ALL_BLENDS)
        .on_hover_text("Set blend widths wherever placed projectors overlap")
        .clicked()
    {
        editor.suggest_blends();
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_click_finds_the_topmost_projector_or_empty_stage() {
        let a = Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 50.0));
        let b = Rect::from_min_size(Pos2::new(80.0, 0.0), egui::vec2(100.0, 50.0));
        let rects = vec![("left".to_string(), a), ("right".to_string(), b)];
        assert_eq!(
            hit(&rects, Pos2::new(10.0, 10.0)),
            StageTarget::Projector("left".into())
        );
        assert_eq!(
            hit(&rects, Pos2::new(90.0, 10.0)),
            StageTarget::Projector("right".into()),
            "the one drawn last is on top"
        );
        assert_eq!(hit(&rects, Pos2::new(10.0, 90.0)), StageTarget::Empty);
        assert_eq!(window_label(false), "Open its window");
        assert_eq!(window_label(true), "Close its window");
    }
}
