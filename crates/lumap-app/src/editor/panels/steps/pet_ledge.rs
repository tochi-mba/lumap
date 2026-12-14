//! Mote's patrol speed and "Snap path to scanned ledge": its walking path taken in one click
//! from a ledge the scan found under the surface that shows it.

use super::super::super::Editor;
use super::super::midi_learn_button;
use eframe::egui::{self, RichText};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::midimap::MidiMode;
use lumap_core::pet::{PetConfig, MAX_PATROL};
use lumap_core::project::{Crop, Surface};
use lumap_vision::room_features::FeatureKind;

/// A scanned ledge Mote can walk: what to call it, and its path in the pet's own picture.
#[derive(Debug, Clone, PartialEq)]
pub struct LedgePath {
    /// The ledge's kind and id, as the Content library names it.
    pub label: String,
    /// Waypoints in the pet source's `[0, 1]^2`, left to right.
    pub path: Vec<[f64; 2]>,
}

/// The surface that shows source `id`, and the part of the source it shows: the first surface
/// that uses the source, else the surface its ambient piece sits on (which shows all of it).
fn surface_showing<'a>(editor: &'a Editor, id: &str) -> Option<(&'a Surface, Crop)> {
    let project = &editor.project;
    if let Some(s) = project.surfaces.iter().find(|s| s.source == id) {
        return Some((s, s.crop));
    }
    let piece = project.ambient.pieces.iter().find(|p| p.source == id)?;
    Some((project.surface(&piece.surface)?, Crop::default()))
}

/// Where `surface` shows the projector point `p`, in its source's own `[0, 1]^2`; `None` when
/// the point is not on the surface.
fn projector_to_source(surface: &Surface, crop: Crop, p: [f64; 2]) -> Option<[f64; 2]> {
    let at = Vec2::new(p[0], p[1]);
    let uv = surface.warp.output_to_uv(at)?;
    let on = |v: f64| (-1e-6..=1.0 + 1e-6).contains(&v);
    // A curved surface answers with its nearest point: off it, that point is somewhere else.
    if !(on(uv.x) && on(uv.y)) || surface.warp.uv_to_output(uv).distance(at) > 0.01 {
        return None;
    }
    if let Some(quad) = surface.source_quad {
        let s = Homography::unit_square_to(quad).ok()?.map(uv)?;
        return Some([s.x, s.y]);
    }
    Some([crop.x + uv.x * crop.w, crop.y + uv.y * crop.h])
}

/// The scanned ledges under the surface that shows pet source `id`, longest walk first, or why
/// there are none to offer.
pub fn ledge_paths(editor: &Editor, id: &str) -> Result<Vec<LedgePath>, &'static str> {
    let Some((surface, crop)) = surface_showing(editor, id) else {
        return Err("Put Mote on a surface first: its path is drawn in that surface's picture.");
    };
    let Some(scan) = editor.scans.get(&surface.output) else {
        return Err("Scan this projector in Setup first, so lumap knows where the ledges are.");
    };
    let mut found: Vec<(f64, LedgePath)> = scan
        .features
        .iter()
        .filter(|f| matches!(f.kind, FeatureKind::Ledge | FeatureKind::Lip) && !f.keep_dark)
        .filter_map(|f| {
            let outline: Vec<[f64; 2]> = f.outline.iter().map(|p| [p.x, p.y]).collect();
            let path = lumap_core::pet::path_along_ledge(&outline, |p| {
                projector_to_source(surface, crop, p)
            })?;
            let walk = PetConfig {
                path: path.clone(),
                ..PetConfig::default()
            }
            .path_length();
            let label = format!("{} {}", f.kind.label(), f.id);
            Some((walk, LedgePath { label, path }))
        })
        .collect();
    if found.is_empty() {
        return Err("The scan found no ledge under the surface Mote is on.");
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
    Ok(found.into_iter().map(|(_, ledge)| ledge).collect())
}

/// The patrol speed slider and the ledge picker of the pet inspector. Returns whether a ledge
/// was snapped to (a whole edit of its own) and the slider's response.
pub fn controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    cfg: &mut PetConfig,
) -> (bool, egui::Response) {
    let patrol = ui
        .horizontal(|ui| {
            let r = ui
                .add(egui::Slider::new(&mut cfg.patrol, 0.0..=MAX_PATROL).text("Patrol speed"))
                .on_hover_text(
                    "How fast Mote walks its path by itself in the Walk pose. 0 keeps it \
                     walking on the spot.",
                );
            midi_learn_button(ui, editor, &format!("/source/{id}/patrol"), MidiMode::Fader);
            r
        })
        .inner;
    let ledges = match ledge_paths(editor, id) {
        Ok(ledges) => ledges,
        Err(why) => {
            ui.add_enabled(false, egui::Button::new("Snap path to scanned ledge"))
                .on_disabled_hover_text(why);
            ui.add(egui::Label::new(RichText::new(why).weak().small()).wrap());
            return (false, patrol);
        }
    };
    let mut picked: Option<usize> = None;
    if ui
        .button("Snap path to scanned ledge")
        .on_hover_text(format!(
            "Mote walks along the top of {}, the longest ledge the scan found here.",
            ledges[0].label
        ))
        .clicked()
    {
        picked = Some(0);
    }
    if ledges.len() > 1 {
        let current = ledges
            .iter()
            .find(|l| l.path == cfg.path)
            .map_or("Choose a ledge", |l| l.label.as_str());
        egui::ComboBox::from_label("Ledge to walk")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (i, ledge) in ledges.iter().enumerate() {
                    if ui
                        .selectable_label(ledge.path == cfg.path, &ledge.label)
                        .clicked()
                    {
                        picked = Some(i);
                    }
                }
            });
    }
    let Some(ledge) = picked.and_then(|i| ledges.get(i)) else {
        return (false, patrol);
    };
    cfg.path.clone_from(&ledge.path);
    editor.status = format!("Mote's path follows {}", ledge.label);
    (true, patrol)
}
