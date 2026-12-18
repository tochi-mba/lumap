//! Inspector card for Dome over Your Mug (`Object`, `Dome size`, `What falls`,
//! `Shake with controller`, `Matte surface`, `Shake dome` button, `Take dome off`).

use super::super::super::Editor;
use super::super::midi_learn_button;
use super::super::param_menu::{moved, param_menu, plain};
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::snow_dome::{
    is_snow_dome_source, read_snow_dome, write_snow_dome, DomeFalls, SnowDomeSettings,
    MAX_DOME_SCALE, MIN_DOME_SCALE,
};
use lumap_session::room::snow_dome::{snow_dome_for_surface, take_off_snow_dome};

/// Attaches Dome over Your Mug onto every surface in `surfaces`.
pub(super) fn apply_snow_dome_to_surfaces(editor: &mut Editor, surfaces: &[String]) {
    let mut applied = false;
    for sid in surfaces {
        applied |= lumap_session::room::snow_dome::apply_snow_dome(editor, sid).is_some();
    }
    if applied {
        editor.yield_stage_for_content("Dome over Your Mug");
    }
}

/// Toggles Dome over Your Mug off when every surface in `target_ids` (or the projector's
/// fallback surface) already has one attached; returns `true` when toggled off.
pub(super) fn toggle_snow_dome_off(
    editor: &mut Editor,
    canvas: &crate::editor::canvas::CanvasState,
    target_ids: &[String],
) -> bool {
    let attached: Vec<String> = target_ids
        .iter()
        .filter(|sid| snow_dome_for_surface(&editor.project, sid).is_some())
        .cloned()
        .collect();
    if !attached.is_empty() && attached.len() == target_ids.len() {
        for sid in attached {
            take_off_snow_dome(editor, &sid);
        }
        return true;
    }
    if target_ids.is_empty() {
        let preferred = super::map::current_projector(editor, canvas);
        let Some(sid) = super::room::target_projector(editor, preferred.as_deref())
            .and_then(|p| super::room::ensure_surface_for_tile(editor, &p))
        else {
            editor.problem("Add a projector in Rig first.");
            return true;
        };
        if snow_dome_for_surface(&editor.project, &sid).is_some() {
            take_off_snow_dome(editor, &sid);
            return true;
        }
    }
    false
}

/// Settings card for Dome over Your Mug when a dome source or its target surface is selected.
#[allow(clippy::too_many_lines)]
pub(in crate::editor::panels) fn snow_dome_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    let active = match &editor.selection {
        crate::editor::Selection::Surface { id, .. } => snow_dome_for_surface(&editor.project, id),
        crate::editor::Selection::Source(id) => {
            read_snow_dome(&editor.project, id).map(|cfg| (id.clone(), cfg))
        }
        _ => None,
    };
    let Some((source_id, mut cfg)) = active else {
        return;
    };
    let mut changed = false;
    let mut done_drag = false;
    let mut take_off = false;
    let candidates: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| !is_snow_dome_source(&editor.project, &s.source))
        .map(|s| s.id.clone())
        .collect();

    crate::theme::card_frame().show(ui, |ui| {
        ui.label(
            RichText::new(format!("Dome over Your Mug ({})", cfg.object))
                .small()
                .strong(),
        );
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_label("Object")
                .selected_text(if cfg.object.is_empty() {
                    "(none)"
                } else {
                    cfg.object.as_str()
                })
                .show_ui(ui, |ui| {
                    for sid in &candidates {
                        if ui
                            .selectable_value(&mut cfg.object, sid.clone(), sid.as_str())
                            .clicked()
                        {
                            changed = true;
                        }
                    }
                });
        });

        let scale_addr = format!("/source/{source_id}/dome_scale");
        let sr = ui
            .horizontal(|ui| {
                let r = ui
                    .add(
                        egui::Slider::new(&mut cfg.dome_scale, MIN_DOME_SCALE..=MAX_DOME_SCALE)
                            .text("Dome size"),
                    )
                    .on_hover_text("1.2 to 2.5 times the object");
                midi_learn_button(ui, editor, &scale_addr, MidiMode::Fader);
                r
            })
            .inner;
        param_menu(
            &sr,
            editor,
            &scale_addr,
            Some((f64::from(MIN_DOME_SCALE), f64::from(MAX_DOME_SCALE))),
            plain,
        );
        changed |= moved(&sr);
        done_drag |= sr.drag_stopped() || sr.lost_focus();

        egui::ComboBox::from_label("What falls")
            .selected_text(cfg.falls.label())
            .show_ui(ui, |ui| {
                for f in DomeFalls::ALL {
                    if ui
                        .selectable_value(&mut cfg.falls, f, f.label())
                        .clicked()
                    {
                        changed = true;
                    }
                }
            });

        if crate::theme::toggle(ui, &mut cfg.shake_with_controller, "Shake with controller")
            .changed()
        {
            changed = true;
        }
        if crate::theme::toggle(ui, &mut cfg.matte_surface, "Matte surface")
            .on_hover_text(
                "Off keeps the warm wooden foot on the wall side of the ledge so a shiny table does not glare.",
            )
            .changed()
        {
            changed = true;
        }

        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Shake dome")
                .on_hover_text("Throws settled flakes back into swirl without a controller")
                .clicked()
            {
                cfg.shake_nonce = cfg.shake_nonce.wrapping_add(1);
                changed = true;
            }
            if ui.small_button("Take dome off").clicked() {
                take_off = true;
            }
        });
        ui.label(
            RichText::new(format!("OSC / rule: /source/{source_id}/shake"))
                .weak()
                .small(),
        );
    });

    if take_off {
        let obj = cfg.object.clone();
        take_off_snow_dome(editor, &obj);
        return;
    }
    if changed {
        let next: SnowDomeSettings = cfg;
        editor.edit_named("Edit Dome over Your Mug", |p| {
            write_snow_dome(p, &source_id, next.clone());
        });
        editor.sources.sync(&editor.project);
    }
    if done_drag {
        editor.commit();
    }
    ui.add_space(4.0);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_session::room::snow_dome::apply_snow_dome;

    #[test]
    fn snow_dome_controls_render_and_shake_button_triggers_nonce() {
        use egui_kittest::kittest::Queryable as _;
        let mut editor = Editor::new(demo_project(), None);
        let dome_id = apply_snow_dome(&mut editor, "logo").unwrap();
        editor.selection = crate::editor::Selection::Source(dome_id.clone());

        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(380.0, 480.0))
            .build_ui_state(
                |ui, ed: &mut Editor| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    snow_dome_controls(ui, ed);
                },
                editor,
            );
        h.run_steps(2);
        assert!(h.query_by_label("Object").is_some());
        assert!(h.query_all_by_label("Dome size").next().is_some());
        assert!(h.query_by_label("What falls").is_some());
        assert!(h.query_by_label("Shake with controller").is_some());
        assert!(h.query_by_label("Matte surface").is_some());
        assert!(h.query_by_label("Shake dome").is_some());
        assert!(h.query_by_label("Take dome off").is_some());

        h.get_by_label("Shake dome").click();
        h.run_steps(2);
        assert_eq!(
            read_snow_dome(&h.state().project, &dome_id)
                .unwrap()
                .shake_nonce,
            1
        );
    }
}
