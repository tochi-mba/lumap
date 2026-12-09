//! Inspector controls for a Now Playing panel: style, album art, spectrum visualizer,
//! volume bar, progress bar, accent colour, and brightness cap. Changes apply immediately live
//! on both project sources and ambient-owned pieces.

use super::super::super::Editor;
use eframe::egui;
use lumap_core::project::{NowPlaying, NowPlayingStyle, SourceKind, OWN_SOURCE};

/// Renders the Now Playing settings inside the content inspector.
pub fn controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::NowPlaying(now) = kind else {
        return;
    };
    let mut np = now.clone();
    ui.separator();
    egui::ComboBox::from_label("Now playing style")
        .selected_text(np.style.label())
        .show_ui(ui, |ui| {
            for s in NowPlayingStyle::ALL {
                ui.selectable_value(&mut np.style, s, s.label());
            }
        })
        .response
        .on_hover_text(format!(
            "Atelier, Minimal, Neon or Retro. OSC: /source/{id}/style"
        ));
    ui.checkbox(&mut np.show_art, "Show album art");
    ui.checkbox(&mut np.show_visualizer, "Show visualizer");
    ui.checkbox(&mut np.show_volume, "Show volume bar");
    ui.checkbox(&mut np.show_progress, "Show track progress");
    let mut own = np.color.is_some();
    ui.checkbox(&mut own, "Now playing colour of its own");
    let mut c = np.color.unwrap_or([1.0, 0.85, 0.56, 1.0]);
    ui.add_enabled_ui(own, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Now playing colour");
            ui.color_edit_button_rgba_unmultiplied(&mut c)
                .labelled_by(label.id);
        });
    });
    np.color = own.then_some(c);
    ui.horizontal(|ui| {
        let label = ui.label("Now playing brightness");
        ui.add(egui::Slider::new(&mut np.peak, 0.0..=1.0))
            .labelled_by(label.id)
            .on_hover_text(format!(
                "The brightest any of it gets. OSC: /source/{id}/peak"
            ));
    });
    if np != *now {
        apply(editor, id, np);
    }
}

fn apply(editor: &mut Editor, id: &str, np: NowPlaying) {
    let new = SourceKind::NowPlaying(np);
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
