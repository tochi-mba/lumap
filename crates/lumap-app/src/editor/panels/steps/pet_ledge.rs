//! Mote's patrol speed and "Snap path to scanned ledge": its walking path taken in one click
//! from a ledge the scan found under the surface that shows it.

use super::super::super::Editor;
use super::super::midi_learn_button;
use super::super::missing::{self, Step, Want};
use eframe::egui::{self, RichText};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::midimap::MidiMode;
use lumap_core::pet::{PetConfig, MAX_PATROL};
use lumap_core::project::{Crop, SourceKind, Surface};
use lumap_vision::room_features::FeatureKind;

/// A scanned ledge Mote can walk: what to call it, and its path in the pet's own picture.
#[derive(Debug, Clone, PartialEq)]
pub struct LedgePath {
    /// The ledge's name, as the library lists it.
    pub label: String,
    /// Waypoints in the pet source's `[0, 1]^2`, left to right.
    pub path: Vec<[f64; 2]>,
}

/// The surface that shows source `id`, and the part of the source it shows: the first surface
/// that uses the source, else the surface its ambient piece sits on (which shows all of it).
fn surface_showing<'a>(editor: &'a Editor, id: &str) -> Option<(&'a Surface, Crop)> {
    let project = &editor.project;
    if let Some(s) = project.surfaces.iter().find(|s| s.source == id) {
        let output = project.output(&s.output);
        let frame = editor.sources.frame(id);
        let crop = match (output, frame) {
            (Some(o), Some(f)) => {
                project
                    .placed(s, (o.width, o.height), (f.width, f.height))
                    .crop
            }
            _ => s.crop,
        };
        return Some((s, crop));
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

/// Where `surface` shows the source point `p` (the source's own `[0, 1]^2`) on its projector,
/// in normalised projector coordinates; `None` when that part of the source is not shown.
fn source_to_projector(surface: &Surface, crop: Crop, p: [f64; 2]) -> Option<[f64; 2]> {
    let at = Vec2::new(p[0], p[1]);
    let uv = if let Some(quad) = surface.source_quad {
        Homography::unit_square_to(quad).ok()?.unmap(at)?
    } else {
        if crop.w.abs() < 1e-9 || crop.h.abs() < 1e-9 {
            return None;
        }
        Vec2::new((at.x - crop.x) / crop.w, (at.y - crop.y) / crop.h)
    };
    if !(uv.x.is_finite() && uv.y.is_finite()) {
        return None;
    }
    let out = surface.warp.uv_to_output(uv);
    Some([out.x, out.y])
}

/// The projector that shows pet source `id` and a mapping both ways between the pet's picture
/// and that projector, for drawing and dragging its path on the canvas.
pub struct PetView {
    /// Output id of the surface that shows the pet.
    pub output: String,
    surface: Surface,
    crop: Crop,
}

impl PetView {
    /// The pet's view, when a surface shows it.
    #[must_use]
    pub fn of(editor: &Editor, id: &str) -> Option<Self> {
        let (surface, crop) = surface_showing(editor, id)?;
        Some(Self {
            output: surface.output.clone(),
            surface: surface.clone(),
            crop,
        })
    }

    /// Source point to projector point.
    #[must_use]
    pub fn to_projector(&self, p: [f64; 2]) -> Option<[f64; 2]> {
        source_to_projector(&self.surface, self.crop, p)
    }

    /// Projector point to source point (`None` off the surface).
    #[must_use]
    pub fn to_source(&self, p: [f64; 2]) -> Option<[f64; 2]> {
        projector_to_source(&self.surface, self.crop, p)
    }
}

/// Why there is no ledge to walk while the projector has no scan.
const LEDGES_NEED_SCAN: &str = "Scan this projector first, so lumap knows where the ledges are.";

/// The scanned ledges under the surface that shows pet source `id`, longest walk first, or why
/// there are none to offer.
pub fn ledge_paths(editor: &Editor, id: &str) -> Result<Vec<LedgePath>, &'static str> {
    let Some((surface, crop)) = surface_showing(editor, id) else {
        return Err("Put Mote on a surface first: its path is drawn in that surface's picture.");
    };
    let Some(scan) = editor.scans.get(&surface.output) else {
        return Err(LEDGES_NEED_SCAN);
    };
    let mut found: Vec<(f64, LedgePath)> = scan
        .features
        .iter()
        .filter(|f| f.sure && matches!(f.kind, FeatureKind::Ledge | FeatureKind::Lip))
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
            let label = f.name.clone();
            Some((walk, LedgePath { label, path }))
        })
        .collect();
    if found.is_empty() {
        return Err("The scan found no ledge under the surface Mote is on.");
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
    Ok(found.into_iter().map(|(_, ledge)| ledge).collect())
}

/// Sends the pet of source `id` along the longest ledge the scan found under its surface, or
/// says why it cannot.
pub fn walk_longest(editor: &mut Editor, id: &str) {
    match ledge_paths(editor, id) {
        Ok(ledges) => {
            let Some(ledge) = ledges.into_iter().next() else {
                return;
            };
            editor.edit_source_live(id, true, |kind| {
                if let SourceKind::Pet(cfg) = kind {
                    cfg.path = ledge.path;
                    cfg.gaps.clear();
                }
            });
            editor.status = format!("Mote's path follows {}", ledge.label);
        }
        Err(why) => editor.problem(why),
    }
}

/// The button that sends Mote over every scanned ledge.
pub const ROAM_ALL: &str = "Roam every ledge";

/// One path over every ledge: each walked left to right, ledges taken in order of where they
/// start across the wall, so a patrol roams them all and back by itself. With it, the joins
/// ([`PetConfig::gaps`]): the index of each ledge's last waypoint but the last ledge's, where
/// Mote leaps to the next ledge.
#[must_use]
pub fn roam_path(ledges: &[LedgePath]) -> (Vec<[f64; 2]>, Vec<usize>) {
    let mut runs: Vec<Vec<[f64; 2]>> = ledges
        .iter()
        .filter(|l| !l.path.is_empty())
        .map(|l| {
            let mut p = l.path.clone();
            if p.first().map(|a| a[0]) > p.last().map(|b| b[0]) {
                p.reverse();
            }
            p
        })
        .collect();
    runs.sort_by(|a, b| a[0][0].total_cmp(&b[0][0]));
    let mut gaps = Vec::new();
    let mut end = 0;
    for run in runs.iter().take(runs.len().saturating_sub(1)) {
        end += run.len();
        gaps.push(end - 1);
    }
    (runs.concat(), gaps)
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
            let output = surface_showing(editor, id).map(|(s, _)| s.output.clone());
            if let Some(output) = output.filter(|_| why == LEDGES_NEED_SCAN) {
                let wants = vec![Want::SnapLedge(id.to_string())];
                missing::row(ui, editor, Step::Scan(output), "find Mote a ledge", wants);
            } else {
                ui.add(egui::Label::new(RichText::new(why).weak().small()).wrap());
            }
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
    let mut roam = false;
    if ledges.len() > 1
        && ui
            .button(ROAM_ALL)
            .on_hover_text(format!(
                "One patrol over all {} ledges, left to right and back, hopping across the gaps.",
                ledges.len()
            ))
            .clicked()
    {
        roam = true;
    }
    if roam {
        (cfg.path, cfg.gaps) = roam_path(&ledges);
        editor.status = format!(
            "Mote roams {}",
            lumap_core::words::count(ledges.len(), "ledge")
        );
        return (true, patrol);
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
    cfg.gaps.clear();
    editor.status = format!("Mote's path follows {}", ledge.label);
    (true, patrol)
}

#[cfg(test)]
mod roam_tests {
    use super::*;

    #[test]
    fn roaming_walks_every_ledge_left_to_right() {
        let ledge = |label: &str, path: Vec<[f64; 2]>| LedgePath {
            label: label.into(),
            path,
        };
        let (path, gaps) = roam_path(&[
            ledge("Ledge b", vec![[0.9, 0.5], [0.6, 0.5]]),
            ledge("Ledge a", vec![[0.1, 0.8], [0.25, 0.8], [0.4, 0.8]]),
            ledge("Empty", Vec::new()),
        ]);
        assert_eq!(
            path,
            vec![[0.1, 0.8], [0.25, 0.8], [0.4, 0.8], [0.6, 0.5], [0.9, 0.5]]
        );
        // Mote leaps from the first ledge's last point to the second ledge, and nowhere else.
        assert_eq!(gaps, vec![2]);
        let (none, no_gaps) = roam_path(&[]);
        assert!(none.is_empty() && no_gaps.is_empty());
        let (one, one_gaps) = roam_path(&[ledge("Ledge a", vec![[0.1, 0.8], [0.4, 0.8]])]);
        assert_eq!(one.len(), 2);
        assert!(one_gaps.is_empty());
    }
}
