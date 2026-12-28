//! Inspector card for Dome over Your Mug: which object it stands over (and what to do when that
//! one is gone), `Dome size`, `What falls`, `Shake dome`, `Shake with controller`, `Matte
//! surface` and `Take dome off`.

#![allow(clippy::needless_pass_by_value)]
use super::super::super::Editor;
use super::super::midi_learn_button;
use super::super::param_menu::{moved, param_menu, plain};
use crate::editor::Selection;
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::params::ParamValue;
use lumap_core::snow_dome::{
    read_snow_dome, write_snow_dome, DomeFalls, SnowDomeSettings, MAX_DOME_SCALE, MIN_DOME_SCALE,
};
use lumap_core::stand_in::is_app_drawn;
use lumap_session::room::snow_dome::{
    dome_trouble, move_dome_to, shake_dome, snow_dome_for_surface, take_off_dome_source,
    take_off_snow_dome,
};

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
            editor.problem(crate::editor::panels::steps::patterns::NO_PROJECTOR);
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
pub(in crate::editor::panels) fn snow_dome_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    let active = match &editor.selection {
        Selection::Surface { id, .. } => snow_dome_for_surface(&editor.project, id),
        Selection::Source(id) => read_snow_dome(&editor.project, id).map(|cfg| (id.clone(), cfg)),
        _ => None,
    };
    let Some((source_id, cfg)) = active else {
        return;
    };
    let locked = editor
        .project
        .surfaces
        .iter()
        .any(|s| (s.source == source_id || s.id == cfg.object) && s.locked);
    let can_edit = !editor.show_mode && !locked;
    let blocked_msg = if editor.show_mode {
        "Stop the live show to change the dome."
    } else {
        "Locked. Press L to unlock."
    };
    let mut take_off = false;
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(RichText::new("Dome over Your Mug").small().strong());
        let trouble = dome_trouble(&editor.project, &source_id);
        if let Some(trouble) = &trouble {
            ui.label(RichText::new(trouble.said()).color(crate::theme::WARNING));
            if *trouble == lumap_session::room::snow_dome::DomeTrouble::NoObject {
                take_off |= no_object_notice(ui, editor, &source_id, can_edit, blocked_msg);
            }
        }
        ui.add_enabled_ui(can_edit, |ui| {
            object_choice(ui, editor, &source_id, &cfg);
        })
        .response
        .on_disabled_hover_text(blocked_msg);
        ui.horizontal_wrapped(|ui| {
            let shake = ui
                .add_enabled(trouble.is_none(), egui::Button::new("Shake dome"))
                .on_hover_text(format!(
                    "Throws the snow up. It settles in about 20 seconds.\n\
                     From a rule or another program: /source/{source_id}/shake"
                ))
                .on_disabled_hover_text("Choose an object for the dome first.");
            if shake.clicked() {
                shake_dome(editor, &source_id);
                editor.sync_live_sources();
            }
            take_off |= ui
                .add_enabled_ui(can_edit, |ui| ui.small_button("Take dome off"))
                .inner
                .on_disabled_hover_text(blocked_msg)
                .clicked();
        });
        dome_size(ui, editor, &source_id, cfg.dome_scale);
        dome_choices(ui, editor, &source_id, cfg);
    });
    if take_off {
        take_off_dome_source(editor, &source_id);
    }
    ui.add_space(4.0);
}

fn no_object_notice(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    source_id: &str,
    can_edit: bool,
    blocked_msg: &str,
) -> bool {
    let mut take_off = false;
    ui.label(
        RichText::new(
            "The thing this dome sat on was removed. Put it on another thing, or take the dome off.",
        )
        .small(),
    );
    let first_candidate = editor
        .project
        .surfaces
        .iter()
        .find(|s| !is_app_drawn(&editor.project, &s.source))
        .map(|s| s.id.clone());
    ui.horizontal_wrapped(|ui| {
        let put_why = if !can_edit {
            blocked_msg
        } else {
            "Map the object as a surface first."
        };
        if ui
            .add_enabled(
                can_edit && first_candidate.is_some(),
                egui::Button::new("Put it on another thing"),
            )
            .on_disabled_hover_text(put_why)
            .clicked()
        {
            if let Some(target) = first_candidate {
                move_dome_to(editor, source_id, &target);
                editor.sync_live_sources();
            }
        }
        if ui
            .add_enabled_ui(can_edit, |ui| ui.small_button("Take the dome off"))
            .inner
            .on_disabled_hover_text(blocked_msg)
            .clicked()
        {
            take_off = true;
        }
    });
    take_off
}

/// Which mapped surface the dome stands over. Choosing one moves the dome to its projector.
fn object_choice(ui: &mut egui::Ui, editor: &mut Editor, dome: &str, cfg: &SnowDomeSettings) {
    let there = editor.project.surface(&cfg.object).is_some();
    let candidates: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .filter(|s| !is_app_drawn(&editor.project, &s.source))
        .map(|s| s.id.clone())
        .collect();
    let mut chosen = None;
    egui::ComboBox::from_label("Object")
        .selected_text(if there {
            cfg.object.as_str()
        } else {
            "Choose an object"
        })
        .show_ui(ui, |ui| {
            for id in &candidates {
                if ui
                    .selectable_label(cfg.object == *id, id.as_str())
                    .clicked()
                {
                    chosen = Some(id.clone());
                }
            }
            if candidates.is_empty() {
                ui.label("Map the object as a surface first.");
            }
        });
    if let Some(object) = chosen {
        move_dome_to(editor, dome, &object);
        editor.sync_live_sources();
    }
}

fn dome_size(ui: &mut egui::Ui, editor: &mut Editor, dome: &str, scale: f32) {
    let address = format!("/source/{dome}/dome_scale");
    let mut scale = scale;
    let r = ui
        .horizontal(|ui| {
            let r = ui
                .add(
                    egui::Slider::new(&mut scale, MIN_DOME_SCALE..=MAX_DOME_SCALE)
                        .text("Dome size"),
                )
                .on_hover_text("1.2 to 2.5 times as wide as the object");
            midi_learn_button(ui, editor, &address, MidiMode::Fader);
            r
        })
        .inner;
    param_menu(
        &r,
        editor,
        &address,
        Some((f64::from(MIN_DOME_SCALE), f64::from(MAX_DOME_SCALE))),
        plain,
    );
    if moved(&r) {
        editor.set_param(&address, ParamValue::Number(f64::from(scale)));
        editor.sync_live_sources();
    }
    super::super::finish_drag(editor, &r);
}

/// What falls, the controller and the table.
fn dome_choices(ui: &mut egui::Ui, editor: &mut Editor, dome: &str, cfg: SnowDomeSettings) {
    let mut next = cfg.clone();
    egui::ComboBox::from_label("What falls")
        .selected_text(next.falls.label())
        .show_ui(ui, |ui| {
            for f in DomeFalls::ALL {
                ui.selectable_value(&mut next.falls, f, f.label());
            }
        })
        .response
        .on_hover_text(
            "By the hour: petals in the morning, gold at sunset, snow at night. The flakes change one by one.",
        );
    crate::theme::toggle(ui, &mut next.shake_with_controller, "Shake with controller");
    let pad = editor.remote_pad();
    if next.shake_with_controller && !(pad.connected && pad.motion) {
        ui.label(
            RichText::new(
                "No controller that feels a shake is connected. Press Shake dome instead; the dome also stirs by itself now and then.",
            )
            .weak()
            .small(),
        );
    }
    crate::theme::toggle(ui, &mut next.matte_surface, "Matte surface").on_hover_text(
        "Turn on when the table does not shine: the wooden foot then comes down in front of the ledge. Off, no light falls on the table.",
    );
    if next != cfg {
        editor.edit_named("Edit Dome over Your Mug", |p| {
            write_snow_dome(p, dome, next);
        });
        editor.sync_live_sources();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable as _;
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;
    use lumap_session::room::snow_dome::apply_snow_dome;

    fn card(editor: Editor) -> Harness<'static, Editor> {
        let mut h = Harness::builder()
            .with_size(egui::vec2(380.0, 520.0))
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
        h
    }

    fn with_dome() -> (Editor, String) {
        let mut editor = Editor::new(demo_project(), None);
        let dome = apply_snow_dome(&mut editor, "logo").unwrap();
        editor.selection = Selection::Source(dome.clone());
        (editor, dome)
    }

    #[test]
    fn the_card_shows_every_control_and_shake_dome_leaves_no_undo_step() {
        let (editor, dome) = with_dome();
        let mut h = card(editor);
        for label in [
            "Object",
            "What falls",
            "Shake with controller",
            "Matte surface",
            "Shake dome",
            "Take dome off",
        ] {
            assert!(h.query_by_label(label).is_some(), "{label}");
        }
        assert!(h.query_all_by_label("Dome size").next().is_some());
        assert!(
            h.query_by_label_contains("No controller that feels a shake")
                .is_some(),
            "says what to do with no controller"
        );

        h.get_by_label("Shake dome").click();
        h.run_steps(2);
        let shakes = |h: &Harness<'_, Editor>| {
            read_snow_dome(&h.state().project, &dome)
                .unwrap()
                .shake_nonce
        };
        assert_eq!(shakes(&h), 1);
        // The last thing to undo is still the dome itself, not the shake.
        assert!(h.state_mut().undo());
        assert!(read_snow_dome(&h.state().project, &dome).is_none());
    }

    #[test]
    fn a_dome_whose_object_is_gone_says_so_and_takes_another() {
        let (mut editor, dome) = with_dome();
        assert!(editor.edit(|p| p.surfaces.retain(|s| s.id != "logo")));
        let other = editor
            .project
            .surfaces
            .iter()
            .find(|s| s.source != dome)
            .map(|s| s.id.clone())
            .unwrap();
        let mut h = card(editor);
        assert!(h
            .query_by_label_contains("The object this dome stood over is gone")
            .is_some());
        h.get_by_label("Object").click();
        h.run_steps(2);
        h.get_by_label(&other).click();
        h.run_steps(3);
        let project = &h.state().project;
        assert_eq!(read_snow_dome(project, &dome).unwrap().object, other);
        assert_eq!(dome_trouble(project, &dome), None);
        assert!(h.query_by_label_contains("stood over is gone").is_none());
    }

    #[test]
    fn missing_object_shows_notice_with_put_on_another_and_take_off_buttons() {
        let (mut editor, dome) = with_dome();
        assert!(editor.edit(|p| p.surfaces.retain(|s| s.id != "logo")));
        let first_target = editor
            .project
            .surfaces
            .iter()
            .find(|s| !is_app_drawn(&editor.project, &s.source))
            .map(|s| s.id.clone())
            .unwrap();
        let mut h = card(editor);
        assert!(h
            .query_by_label(
                "The thing this dome sat on was removed. Put it on another thing, or take the dome off."
            )
            .is_some());
        h.get_by_label("Put it on another thing").click();
        h.run_steps(2);
        assert_eq!(
            read_snow_dome(&h.state().project, &dome).unwrap().object,
            first_target
        );
        assert!(h.state_mut().undo());
        assert_eq!(
            dome_trouble(&h.state().project, &dome),
            Some(lumap_session::room::snow_dome::DomeTrouble::NoObject)
        );
        h.run_steps(2);
        h.get_by_label("Take the dome off").click();
        h.run_steps(2);
        assert!(read_snow_dome(&h.state().project, &dome).is_none());
        assert!(h.state_mut().undo());
        assert!(read_snow_dome(&h.state().project, &dome).is_some());
    }
}
