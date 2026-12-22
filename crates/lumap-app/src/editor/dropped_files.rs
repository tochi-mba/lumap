//! Files dropped onto a lumap window: where each kind goes.

use super::{panels, LumapApp};
use eframe::egui;
use std::path::PathBuf;

impl LumapApp {
    /// Files dropped onto any lumap window: songs join the music, a `.lumap-map.toml` applies a
    /// room mapping, and everything else becomes a source.
    pub(super) fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        let mut media = Vec::new();
        for path in dropped {
            if crate::mappings::is_mapping_file(&path) {
                match self.editor.apply_mapping_file(&path) {
                    Ok(_) => {
                        self.panels.home = false;
                        self.panels.workspace = panels::shell::Workspace::Design;
                        self.panels.design_tab = panels::DesignTab::Surfaces;
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            } else {
                media.push(path);
            }
        }
        if !media.is_empty() {
            let (songs, _) = self.editor.add_dropped(&media);
            self.panels.home = false;
            if songs > 0 {
                // The songs land on the Music card: show it.
                self.panels.workspace = panels::shell::Workspace::Perform;
                self.panels.show_tab = panels::steps::controllers::ShowTab::Show;
            }
        }
    }
}
