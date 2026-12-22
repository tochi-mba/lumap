//! Discovers and exposes the in-house 3D VJ loops bundled in `assets/library/`.
//!
//! Ships alongside the Windows installer / portable zip at `<exe>/assets/library/` and resolves
//! `<workspace>/assets/library/` during development so new shows have ready-to-map VJ loops
//! straight out of the box.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_session::state::dropped::{Place, Several};
use std::path::{Path, PathBuf};

/// One curated in-house loop entry in `assets/library/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundledLoop {
    /// Filename inside `assets/library/`.
    pub file_name: &'static str,
    /// Plain-English title shown in Design -> Library.
    pub title: &'static str,
    /// Short visual description shown on hover.
    pub blurb: &'static str,
    /// Full path on disk.
    pub path: PathBuf,
}

const CURATED: &[(&str, &str, &str)] = &[
    (
        "blender_aurora_portal.mp4",
        "Aurora Portal",
        "Sculpted Fresnel trefoil torus with orbiting cyan, magenta, and violet neon rings.",
    ),
    (
        "blender_kintsugi_sunburst.mp4",
        "Kintsugi Sunburst",
        "Obsidian plates breathing open with molten-gold seams over a solar core.",
    ),
    (
        "blender_neon_viper_portal.mp4",
        "Neon Viper Portal",
        "Emerald and lime helical tunnel lined with dark Fresnel-lit spheres.",
    ),
    (
        "blender_chrome_disco_hall.mp4",
        "Chrome Disco Hall",
        "Faceted mirrorball sphere catching gold, rose, and cyan beams over black.",
    ),
    (
        "blender_equalizer_towers.mp4",
        "Equalizer Towers",
        "Beveled dark-metallic monolith columns with cyan and coral emissive crowns.",
    ),
    (
        "blender_vinyl_hypnosis.mp4",
        "Vinyl Hypnosis",
        "Tilted 3D beveled turntable platter with pulsing gold and cyan groove rings.",
    ),
    (
        "blender_crystal_prism_orb.mp4",
        "Crystal Prism Orb",
        "Spinning faceted crystal orb inside a wireframe cage and crimson gimbal ring.",
    ),
    (
        "blender_laser_grid_horizon.mp4",
        "Laser Grid Horizon",
        "Forward-scrolling synthwave laser floor grid under smooth neon arches.",
    ),
];

/// Resolves the `assets/library/` directory beside the executable or repository root.
#[must_use]
pub fn library_dir() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(4) {
            let candidate = ancestor.join("assets").join("library");
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    let manifest_rel = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("library");
    manifest_rel.is_dir().then_some(manifest_rel)
}

/// Lists curated in-house loops present on disk, filtered by optional lowercase `query`.
#[must_use]
pub fn bundled_loops(query: &str) -> Vec<BundledLoop> {
    let Some(dir) = library_dir() else {
        return Vec::new();
    };
    let q = query.trim().to_ascii_lowercase();
    CURATED
        .iter()
        .filter_map(|&(file_name, title, blurb)| {
            let path = dir.join(file_name);
            if !path.is_file() {
                return None;
            }
            if !q.is_empty()
                && !title.to_ascii_lowercase().contains(&q)
                && !blurb.to_ascii_lowercase().contains(&q)
                && !file_name.to_ascii_lowercase().contains(&q)
            {
                return None;
            }
            Some(BundledLoop {
                file_name,
                title,
                blurb,
                path,
            })
        })
        .collect()
}

/// Renders the `"Included VJ loops"` section inside Design -> Library, returning `true` if drawn.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, query: &str) -> bool {
    let loops = bundled_loops(query);
    if loops.is_empty() {
        return false;
    }
    crate::theme::section_header(ui, "Included VJ loops");
    ui.label(
        RichText::new(
            "Original 3D loops over black included with lumap. Click to put one on the selected surface.",
        )
        .weak()
        .small(),
    );
    ui.horizontal_wrapped(|ui| {
        for item in &loops {
            let btn = ui
                .add(egui::Button::new(item.title).min_size(egui::vec2(128.0, 28.0)))
                .on_hover_text(item.blurb);
            btn.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, item.title));
            // A double-click adds the film once, not twice.
            if btn.clicked() && !btn.double_clicked() && !btn.triple_clicked() {
                editor.put_files(
                    std::slice::from_ref(&item.path),
                    &Place::Selected,
                    Several::OneAfterAnother,
                );
            }
        }
    });
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn bundled_vj_loops_are_present_and_filter_cleanly() {
        let dir = library_dir()
            .unwrap_or_else(|| panic!("assets/library directory must exist in repository"));
        assert!(dir.join("SOURCES.md").is_file());
        let all = bundled_loops("");
        assert_eq!(all.len(), 8);
        assert!(all.iter().all(|l| l.path.is_file()));
        assert_eq!(bundled_loops("kintsugi").len(), 1);
        assert_eq!(bundled_loops("aurora").len(), 1);
        assert_eq!(bundled_loops("nonexistent_loop_xyz").len(), 0);
    }
}
