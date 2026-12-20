//! Perform, the Music card: the one switch that chooses how the show clock waits when a film or
//! the music buffers (strict lock, or never pause the audio). The mode lives in the show file's
//! extra table, so choosing it is one undo step and changes no schema.

use super::super::super::Editor;
use eframe::egui;
use lumap_session::state::ShowAvSyncMode;

/// The label of the chooser, beside the combo box.
pub const SYNC_MODE: &str = "Audio and video sync";

/// The chooser. Disabled while the show is locked live, like the crossfade beside it. Only a
/// project edit on a pick: nothing here waits on a source or blocks the frame.
pub fn sync_mode(ui: &mut egui::Ui, editor: &mut Editor, locked: bool) {
    let current = editor.show_av_sync_mode();
    let mut picked = current;
    ui.add_enabled_ui(!locked, |ui| {
        let combo = egui::ComboBox::from_label(SYNC_MODE)
            .selected_text(current.label())
            .show_ui(ui, |ui| {
                for mode in ShowAvSyncMode::ALL {
                    let option = ui.selectable_value(&mut picked, mode, mode.label());
                    crate::editor::panels::with_term_description(option, mode.label());
                }
            })
            .response
            .on_disabled_hover_text("The show is locked live: unlock it to change this.");
        crate::editor::panels::with_term_description(combo, current.label());
    });
    if picked != current {
        editor.set_show_av_sync_mode(picked);
    }
}
