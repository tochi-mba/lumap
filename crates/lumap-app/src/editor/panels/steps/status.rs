//! A device status panel's settings in the content inspector: its style, which items it
//! shows, its layout, its labels, the network's name, its colour and its brightness. The panel
//! on the wall follows at once.

use super::super::super::Editor;
use eframe::egui;
use lumap_core::project::{DeviceStatus, SourceKind, StatusLayout, StatusStyle, OWN_SOURCE};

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
    ui.add_enabled_ui(own, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Status colour");
            ui.color_edit_button_rgba_unmultiplied(&mut c)
                .labelled_by(label.id);
        });
    });
    d.color = own.then_some(c);
    ui.horizontal(|ui| {
        let label = ui.label("Status brightness");
        ui.add(egui::Slider::new(&mut d.peak, 0.0..=1.0))
            .labelled_by(label.id)
            .on_hover_text(format!(
                "The brightest any of it gets. OSC: /source/{id}/peak"
            ));
    });
    if d != *now {
        apply(editor, id, d);
    }
}

/// Puts the changed settings into the show: a panel made for an ambient piece is changed
/// through the ambient scene, so it works while live.
fn apply(editor: &mut Editor, id: &str, d: DeviceStatus) {
    let new = SourceKind::DeviceStatus(d);
    if id.starts_with(OWN_SOURCE) {
        let id = id.to_string();
        editor.edit_ambient(|p| {
            if let Some(s) = p.sources.iter_mut().find(|s| s.id == id) {
                s.kind = new;
            }
        });
    } else {
        editor.edit_source(id, |k| *k = new);
    }
}
