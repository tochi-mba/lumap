//! Glass Ball in the show: placing it over a mapped surface, removing it, deriving its rolling
//! ledge from the room's scanned solids (or falling back to the surface's lower edge with no
//! scan), and mapping persisted config into `lumap_vision::depth_glass_ball`.
//!
//! Mirrors [`crate::room::snow_dome`]: the project stores a black `STAND_IN` source so any
//! non-live render never lights the wall.

#[path = "glass_ball_live.rs"]
mod live;

use crate::Editor;
pub use live::{GlassBallSource, GlassBalls};
use lumap_core::glass_ball::{
    read_glass_ball, remove_glass_ball, write_glass_ball, GlassBallConfig, GlassBallTint,
    NO_SCAN_MESSAGE,
};
use lumap_core::project::{BlendMode, Crop, Fit, Project, Source, SourceKind, Surface};
use lumap_core::stand_in::STAND_IN;
use lumap_core::warp::{Quad, WarpKind};
use lumap_vision::depth_glass_ball::{GlassBallSettings, GlassTint, LedgeBounds};
use lumap_vision::Gray;

/// Finds the Glass Ball source and settings attached to `surface_id` (whether `surface_id` is
/// the target surface or the Glass Ball's own full-frame surface).
#[must_use]
pub fn glass_ball_for_surface(
    project: &Project,
    surface_id: &str,
) -> Option<(String, GlassBallConfig)> {
    if let Some(surf) = project.surface(surface_id) {
        if let Some(cfg) = read_glass_ball(project, &surf.source) {
            return Some((surf.source.clone(), cfg));
        }
    }
    for s in &project.sources {
        if let Some(cfg) = read_glass_ball(project, &s.id) {
            if cfg.surface == surface_id && project.surfaces.iter().any(|sf| sf.source == s.id) {
                return Some((s.id.clone(), cfg));
            }
        }
    }
    None
}

/// Attaches a full-frame Glass Ball source paired with `target_surface` as one undo step.
/// Returns the created or existing Glass Ball source id.
pub fn apply_glass_ball(editor: &mut Editor, target_surface: &str) -> Option<String> {
    let resolved_target = {
        let surf = editor.project.surface(target_surface)?;
        if surf.locked {
            editor.status = "Locked. Press L to unlock.".into();
            return None;
        }
        if let Some(cfg) = read_glass_ball(&editor.project, &surf.source) {
            cfg.surface
        } else {
            target_surface.to_string()
        }
    };
    let target = editor.project.surface(&resolved_target)?;
    if target.locked {
        editor.status = "Locked. Press L to unlock.".into();
        return None;
    }
    let output = target.output.clone();
    editor.project.output(&output)?;
    let existing = glass_ball_for_surface(&editor.project, &resolved_target);
    let mut created_id = String::new();
    let label = format!("Glass Ball on {resolved_target}");
    let done = editor.edit_named(label, |p| {
        let source_id = if let Some((id, _)) = &existing {
            id.clone()
        } else {
            let id = p.fresh_id("glass-ball");
            p.sources.push(Source {
                id: id.clone(),
                kind: SourceKind::Solid { color: STAND_IN },
            });
            write_glass_ball(
                p,
                &id,
                GlassBallConfig {
                    surface: resolved_target.clone(),
                    ..GlassBallConfig::default()
                },
            );
            id
        };
        created_id.clone_from(&source_id);
        let full = WarpKind::Quad(Quad::full_frame());
        if let Some(sf) = p.surfaces.iter_mut().find(|s| s.source == source_id) {
            sf.output.clone_from(&output);
            sf.visible = true;
            sf.opacity = 1.0;
            sf.blend_mode = BlendMode::Add;
            sf.warp = full;
        } else {
            let z = p
                .surface(&resolved_target)
                .map_or(0, |s| s.z)
                .saturating_add(1);
            let sf_id = p.fresh_id("glass-ball-layer");
            p.surfaces.push(Surface {
                id: sf_id,
                output,
                source: source_id,
                z,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: BlendMode::Add,
                crop: Crop::default(),
                fit: Fit::default(),
                warp: full,
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
                made_from: None,
                guessed: None,
            });
        }
    });
    if !done || created_id.is_empty() {
        return None;
    }
    editor.reload_sources();
    editor.status = format!("Glass Ball added on {resolved_target}.");
    Some(created_id)
}

/// Takes Glass Ball off `target_surface` as one undo step.
pub fn take_off_glass_ball(editor: &mut Editor, target_surface: &str) -> bool {
    let Some((source_id, _)) = glass_ball_for_surface(&editor.project, target_surface) else {
        return false;
    };
    take_off_glass_ball_source(editor, &source_id)
}

/// Takes the Glass Ball `source_id` off as one undo step, refusing if locked.
pub fn take_off_glass_ball_source(editor: &mut Editor, source_id: &str) -> bool {
    let Some(cfg) = read_glass_ball(&editor.project, source_id) else {
        return false;
    };
    let locked = editor
        .project
        .surfaces
        .iter()
        .any(|s| (s.source == source_id || s.id == cfg.surface) && s.locked);
    if locked {
        editor.status = "Locked. Press L to unlock.".into();
        return false;
    }
    let done = editor.edit_named("Take Glass Ball off".to_string(), |p| {
        p.surfaces.retain(|s| s.source != source_id);
        if !p.source_in_use(source_id) {
            p.sources.retain(|s| s.id != source_id);
            remove_glass_ball(p, source_id);
        }
        p.prune_groups();
    });
    if done {
        editor.reload_sources();
        editor.status = "Glass Ball removed.".into();
    }
    done
}

/// Why a Glass Ball cannot use its paired surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlassBallTrouble {
    /// The paired surface is gone or none was picked.
    NoSurface,
    /// The paired surface lives on a different projector.
    OtherProjector,
}

impl GlassBallTrouble {
    /// Plain-English message for the settings card.
    #[must_use]
    pub const fn said(&self) -> &'static str {
        match self {
            Self::NoSurface => {
                "The surface this Glass Ball used is gone. Choose another surface below, or remove it."
            }
            Self::OtherProjector => {
                "That surface is on another projector than this Glass Ball. Pick it again to move the ball there."
            }
        }
    }
}

/// Checks whether a Glass Ball source has a valid paired surface on the same projector.
#[must_use]
pub fn glass_ball_trouble(project: &Project, source_id: &str) -> Option<GlassBallTrouble> {
    let cfg = read_glass_ball(project, source_id)?;
    let Some(surface) = project.surface(&cfg.surface) else {
        return Some(GlassBallTrouble::NoSurface);
    };
    let mut shown = project
        .surfaces
        .iter()
        .filter(|s| s.source == source_id)
        .peekable();
    let elsewhere = shown.peek().is_some() && shown.all(|s| s.output != surface.output);
    elsewhere.then_some(GlassBallTrouble::OtherProjector)
}

/// Returns the one-line no-scan notice when no scan is available for this projector.
#[must_use]
pub const fn no_scan_notice(has_scan: bool) -> Option<&'static str> {
    if has_scan {
        None
    } else {
        Some(NO_SCAN_MESSAGE)
    }
}

/// Maps persisted [`GlassBallConfig`] into [`GlassBallSettings`] for rendering.
#[must_use]
pub fn to_vision_settings(cfg: &GlassBallConfig) -> GlassBallSettings {
    let clean = cfg.clone().sanitised();
    let glass = match clean.glass {
        GlassBallTint::Clear => GlassTint::Clear,
        GlassBallTint::Amber => GlassTint::Amber,
        GlassBallTint::Smoke => GlassTint::Smoke,
    };
    GlassBallSettings {
        radius_px: clean.radius,
        lean: clean.lean,
        glass,
        tilt_with_controller: clean.tilt_with_controller,
        ..GlassBallSettings::default()
    }
}

/// Finds the longest horizontal solid ledge inside `solids` (typically from
/// `solids::structure(scan, size)`). Falls back to `surface_fallback` (or the default frame
/// ledge) and returns `(bounds, used_scan_ledge)`.
#[must_use]
pub fn ledge_bounds_from_solids(
    solids: &Gray,
    surface_fallback: Option<LedgeBounds>,
) -> (LedgeBounds, bool) {
    let (w, h) = (solids.width, solids.height);
    let min_run = (w / 6).max(8);
    let mut best: Option<(u32, u32, u32)> = None; // (len, x0, y)
    for y in 0..h {
        let mut run_start: Option<u32> = None;
        for x in 0..=w {
            let lit = x < w && solids.get(x, y) > 0;
            match (run_start, lit) {
                (None, true) => run_start = Some(x),
                (Some(start), false) => {
                    let len = x - start;
                    if len >= min_run && best.is_none_or(|(b, _, _)| len > b) {
                        best = Some((len, start, y));
                    }
                    run_start = None;
                }
                _ => {}
            }
        }
    }
    if let Some((len, x0, y)) = best {
        let bounds = LedgeBounds {
            left_x: x0 as f32,
            right_x: (x0 + len) as f32,
            surface_y: y as f32,
        };
        return (bounds, true);
    }
    let fallback = surface_fallback.unwrap_or_else(|| LedgeBounds::default_for_frame(w, h));
    (fallback, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn apply_undo_remove_and_missing_surface_stay_dark() {
        let mut editor = Editor::new(demo_project(), None);
        let id = apply_glass_ball(&mut editor, "logo")
            .unwrap_or_else(|| panic!("expected glass ball source id"));
        assert!(glass_ball_for_surface(&editor.project, "logo").is_some());
        assert_eq!(
            editor.project.source(&id).map(|s| &s.kind),
            Some(&SourceKind::Solid { color: STAND_IN })
        );
        assert_eq!(glass_ball_trouble(&editor.project, &id), None);

        assert!(take_off_glass_ball(&mut editor, "logo"));
        assert!(glass_ball_for_surface(&editor.project, "logo").is_none());
        assert!(editor.undo());
        assert!(glass_ball_for_surface(&editor.project, "logo").is_some());

        editor.project.surfaces.retain(|s| s.id != "logo");
        assert_eq!(
            glass_ball_trouble(&editor.project, &id),
            Some(GlassBallTrouble::NoSurface)
        );
    }

    #[test]
    fn ledge_bounds_uses_longest_scanned_shelf_or_falls_back_cleanly() {
        let mut solids = Gray::new(120, 80);
        for x in 10..40 {
            solids.set(x, 30, 255);
        }
        for x in 20..95 {
            solids.set(x, 60, 255);
        }
        let (bounds, from_scan) = ledge_bounds_from_solids(&solids, None);
        assert!(from_scan);
        assert!((bounds.left_x - 20.0).abs() < 1e-4);
        assert!((bounds.right_x - 95.0).abs() < 1e-4);
        assert!((bounds.surface_y - 60.0).abs() < 1e-4);

        let empty = Gray::new(120, 80);
        let fallback = LedgeBounds {
            left_x: 15.0,
            right_x: 105.0,
            surface_y: 70.0,
        };
        let (used, from_empty) = ledge_bounds_from_solids(&empty, Some(fallback));
        assert!(!from_empty);
        assert_eq!(used, fallback);
        assert_eq!(no_scan_notice(false), Some(NO_SCAN_MESSAGE));
        assert_eq!(no_scan_notice(true), None);
    }

    #[test]
    fn maps_config_to_vision_settings_with_sanitised_ranges() {
        let cfg = GlassBallConfig {
            surface: "logo".to_string(),
            radius: 300.0,
            lean: -1.0,
            glass: GlassBallTint::Smoke,
            tilt_with_controller: false,
        };
        let s = to_vision_settings(&cfg);
        assert!((s.radius_px - 140.0).abs() < 1e-6);
        assert!(s.lean.abs() < 1e-6);
        assert_eq!(s.glass, GlassTint::Smoke);
        assert!(!s.tilt_with_controller);
    }
}
