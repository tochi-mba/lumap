//! A device status panel's settings in the content inspector: its style, which items it
//! shows, its layout, its labels, the network's name, its colour and its brightness. The panel
//! on the wall follows at once.

use super::super::super::Editor;
use super::super::{finish_drag, missing};
use eframe::egui;
use lumap_core::project::{SourceKind, StatusLayout, StatusStyle};

/// The step the colour waits for.
const OWN_COLOUR: (&str, &str, &str) = (
    "Its colour follows the style.",
    "Give it its own colour",
    "Ticks Status colour of its own above.",
);

/// The panel's controls.
pub fn controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::DeviceStatus(now) = kind else {
        return;
    };
    let mut d = now.clone();
    ui.separator();
    egui::ComboBox::from_label("Status style")
        .selected_text(d.style.label())
        .show_ui(ui, |ui| {
            for s in StatusStyle::ALL {
                ui.selectable_value(&mut d.style, s, s.label());
            }
        })
        .response
        .on_hover_text(format!(
            "Orb, Minimal, Neon or Retro. OSC: /source/{id}/style"
        ));
    egui::ComboBox::from_label("Status layout")
        .selected_text(d.layout.label())
        .show_ui(ui, |ui| {
            for l in StatusLayout::ALL {
                ui.selectable_value(&mut d.layout, l, l.label());
            }
        });
    ui.checkbox(&mut d.show_laptop, "Show the laptop battery");
    ui.checkbox(&mut d.show_wifi, "Show the Wi-Fi");
    ui.checkbox(&mut d.show_phone, "Show the phone battery")
        .on_hover_text("Read from Phone Link on Windows: only the battery is read.");
    ui.checkbox(&mut d.show_labels, "Show status labels");
    ui.checkbox(&mut d.show_ssid, "Show the network name")
        .on_hover_text("Off keeps the Wi-Fi network's name off the wall.");
    let mut own = d.color.is_some();
    ui.checkbox(&mut own, "Status colour of its own");
    let mut c = d.color.unwrap_or([1.0; 4]);
    let mut color_resp = None;
    ui.add_enabled_ui(own, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Status colour");
            color_resp = Some(
                ui.color_edit_button_rgba_unmultiplied(&mut c)
                    .labelled_by(label.id)
                    .on_disabled_hover_text("Tick \"Status colour of its own\" to pick a colour."),
            );
        });
    });
    if !own
        && missing::fix_unless(
            ui,
            missing::in_show(editor),
            OWN_COLOUR,
            "pick what this panel wears",
        )
    {
        own = true;
    }
    d.color = own.then_some(c);
    let peak_resp = ui
        .horizontal(|ui| {
            let label = ui.label("Status brightness");
            ui.add(egui::Slider::new(&mut d.peak, 0.0..=1.0))
                .labelled_by(label.id)
                .on_hover_text(format!(
                    "The brightest any of it gets. OSC: /source/{id}/peak"
                ))
        })
        .inner;
    super::super::param_menu::param_menu(
        &peak_resp,
        editor,
        &format!("/source/{id}/peak"),
        Some((0.0, 1.0)),
        super::super::param_menu::plain,
    );
    super::super::param_menu::hold(&peak_resp, &mut d.peak, now.peak);
    let continuous =
        peak_resp.changed() || color_resp.as_ref().is_some_and(egui::Response::changed);
    let discrete_changed = d != *now && !continuous;
    if d != *now {
        editor.edit_source_live(id, discrete_changed, |k| *k = SourceKind::DeviceStatus(d));
    }
    finish_drag(editor, &peak_resp);
    if let Some(cr) = &color_resp {
        finish_drag(editor, cr);
        super::super::param_menu::colour_menu(cr, editor, id);
    }
}
