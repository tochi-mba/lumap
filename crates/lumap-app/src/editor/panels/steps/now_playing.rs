//! Inspector controls for a Now Playing panel: style, album art, spectrum visualizer,
//! volume bar, progress bar, accent colour, and brightness cap. Changes apply immediately live
//! on both project sources and ambient-owned pieces.

use super::super::super::Editor;
use super::super::{finish_drag, missing};
use eframe::egui;
use lumap_core::project::{NowPlayingStyle, SourceKind};

/// The step the colour waits for.
const OWN_COLOUR: (&str, &str, &str) = (
    "Its colour follows the style.",
    "Give it its own colour",
    "Ticks Now playing colour of its own above.",
);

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
    let mut color_resp = None;
    ui.add_enabled_ui(own, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Now playing colour");
            color_resp = Some(
                ui.color_edit_button_rgba_unmultiplied(&mut c)
                    .labelled_by(label.id)
                    .on_disabled_hover_text(
                        "Tick \"Now playing colour of its own\" to pick a colour.",
                    ),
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
    np.color = own.then_some(c);
    let peak_resp = ui
        .horizontal(|ui| {
            let label = ui.label("Now playing brightness");
            ui.add(egui::Slider::new(&mut np.peak, 0.0..=1.0))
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
    super::super::param_menu::hold(&peak_resp, &mut np.peak, now.peak);
    let continuous =
        peak_resp.changed() || color_resp.as_ref().is_some_and(egui::Response::changed);
    let discrete_changed = np != *now && !continuous;
    if np != *now {
        editor.edit_source_live(id, discrete_changed, |k| *k = SourceKind::NowPlaying(np));
    }
    finish_drag(editor, &peak_resp);
    if let Some(cr) = &color_resp {
        finish_drag(editor, cr);
        super::super::param_menu::colour_menu(cr, editor, id);
    }
}
