//! UI controls for Borrow a Colour (`light-borrow-a-colour`), kept in a focused submodule
//! to keep `content.rs` / `content_drop.rs` concise.

use super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::borrow_colour::{
    read_borrow_colour_state, write_borrow_colour_state, RingPlacement,
};

/// Renders settings for Borrow a Colour when `Filter::Light` is open or a borrowed colour is active.
pub(super) fn borrow_colour_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut state = read_borrow_colour_state(&editor.project);
    let mut changed = false;

    ui.separator();
    ui.label(RichText::new("Borrow a Colour settings").strong());
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label("Where the ring waits");
        let current = match &state.ring {
            RingPlacement::Left => "Left".to_string(),
            RingPlacement::Right => "Right".to_string(),
            RingPlacement::Surface(s) => format!("Surface: {s}"),
        };
        egui::ComboBox::from_id_salt("lumap-borrow-ring-place")
            .selected_text(current)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_value(&mut state.ring, RingPlacement::Right, "Right")
                    .clicked()
                {
                    changed = true;
                }
                if ui
                    .selectable_value(&mut state.ring, RingPlacement::Left, "Left")
                    .clicked()
                {
                    changed = true;
                }
                let surfs: Vec<String> = editor
                    .project
                    .surfaces
                    .iter()
                    .map(|s| s.id.clone())
                    .collect();
                for sid in surfs {
                    if ui
                        .selectable_value(
                            &mut state.ring,
                            RingPlacement::Surface(sid.clone()),
                            format!("Surface: {sid}"),
                        )
                        .clicked()
                    {
                        changed = true;
                    }
                }
            })
            .response
            .labelled_by(lbl.id)
            .on_hover_text("Where the waiting sampling ring sits on the wall (default Right).");
    });

    let mut done_drag = false;
    ui.horizontal(|ui| {
        let lbl = ui.label("Boost (%)");
        let r = ui
            .add(egui::Slider::new(&mut state.boost_pct, 0.0..=100.0).fixed_decimals(0))
            .labelled_by(lbl.id)
            .on_hover_text(
                "Amplifies subtle camera pigments so borrowed colours shine brightly on the wall.",
            );
        changed |= r.changed();
        done_drag |= r.drag_stopped() || r.lost_focus();
    });

    let mut keeps = i32::from(state.keeps.clamp(1, 5));
    ui.horizontal(|ui| {
        let lbl = ui.label("Keeps");
        let r = ui
            .add(egui::Slider::new(&mut keeps, 1..=5))
            .labelled_by(lbl.id)
            .on_hover_text("How many recent borrowed colours the wall drifts between when alone.");
        if r.changed() {
            state.keeps = keeps.clamp(1, 5) as u8;
            changed = true;
        }
        done_drag |= r.drag_stopped() || r.lost_focus();
    });

    if state.history.len() >= 2 {
        ui.horizontal(|ui| {
            let lbl = ui.label("Colour seam");
            let r = ui
                .add(egui::Slider::new(&mut state.seam, 0.0..=1.0).fixed_decimals(2))
                .labelled_by(lbl.id)
                .on_hover_text("Drags the soft boundary where two borrowed colours meet.");
            changed |= r.changed();
            done_drag |= r.drag_stopped() || r.lost_focus();
        });
    }

    if changed {
        editor.edit_named("Borrow a Colour settings", move |p| {
            write_borrow_colour_state(p, &state);
        });
        editor.sources.sync(&editor.project);
    }
    if done_drag {
        editor.commit();
    }
}
