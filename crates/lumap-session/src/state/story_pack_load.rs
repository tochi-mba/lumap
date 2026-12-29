//! Session loader for Room-Adaptive Story Packs (`lumap_core::story_pack`).
//!
//! Validates manifest paths, refuses live-show changes or missing/escaping media, fits layers
//! onto the open room via `assign_roles_to_surfaces`, and applies sources, fits, and shared
//! overlay sub-bands in a single undo step without bumping `SCHEMA_VERSION`.

use super::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::fit::FOCUS;
use lumap_core::project::{
    BlendMode, Crop, Fit, FitMode, Playback, Project, Source, SourceKind, Surface,
};
use lumap_core::story_pack::{
    assign_roles_to_surfaces, AssignmentStatus, RoomSurfaceInfo, StoryFit, StoryLayer, StoryPack,
    StoryPlan,
};
use lumap_core::warp::{Quad, WarpKind};
use std::path::{Path, PathBuf};

impl Editor {
    /// Validates a Room-Adaptive Story Pack and solves how its layers fit the current room.
    ///
    /// # Errors
    ///
    /// Returns validation errors if the manifest is invalid or references unsafe paths.
    pub fn plan_story_pack(&self, pack: &StoryPack) -> Result<StoryPlan, Vec<String>> {
        pack.validate()?;
        let surfaces: Vec<_> = self
            .project
            .surfaces
            .iter()
            .map(RoomSurfaceInfo::from_project_surface)
            .collect();
        Ok(assign_roles_to_surfaces(pack, &surfaces))
    }

    /// Applies a validated [`StoryPack`] to the open show in a single undo step, respecting
    /// optional manual `(layer_id, Option<surface_id>)` overrides.
    ///
    /// Refuses during a live show, on invalid/escaping paths, or when any referenced media file
    /// is missing from `pack_dir`.
    ///
    /// # Errors
    ///
    /// Returns a plain-English error describing why the pack could not be loaded.
    pub fn apply_story_pack(
        &mut self,
        pack: &StoryPack,
        plan: &StoryPlan,
        pack_dir: &Path,
        overrides: &[(String, Option<String>)],
    ) -> Result<usize, String> {
        if self.show_mode {
            return Err("A show is running: stop it before loading a story pack.".into());
        }
        pack.validate().map_err(|errs| errs.join(" "))?;
        let resolved = resolve_pack_media(pack, pack_dir)?;
        let (mut placed, mut skipped) = (0usize, 0usize);
        let _ = self.edit(|p| {
            for (idx, (layer, file)) in resolved.into_iter().enumerate() {
                if apply_layer(p, &pack.id, plan, overrides, idx, layer, &file) {
                    placed += 1;
                } else {
                    skipped += 1;
                }
            }
        });
        self.status = if skipped > 0 {
            format!(
                "Loaded story pack \"{}\": placed {placed}, skipped {skipped}.",
                pack.title
            )
        } else {
            format!("Loaded story pack \"{}\": placed {placed}.", pack.title)
        };
        Ok(placed)
    }
}

fn resolve_pack_media<'a>(
    pack: &'a StoryPack,
    pack_dir: &Path,
) -> Result<Vec<(&'a StoryLayer, PathBuf)>, String> {
    let canon_dir = pack_dir.canonicalize().ok();
    let mut missing = Vec::new();
    let mut resolved = Vec::with_capacity(pack.layers.len());
    for layer in &pack.layers {
        let file = pack_dir.join(&layer.media);
        if !file.is_file() {
            missing.push(layer.media.clone());
            continue;
        }
        if let (Some(base), Ok(canon_file)) = (&canon_dir, file.canonicalize()) {
            if !canon_file.starts_with(base) {
                return Err(format!(
                    "Layer '{}' media escapes the pack folder: {}.",
                    layer.id, layer.media
                ));
            }
        }
        resolved.push((layer, file));
    }
    if !missing.is_empty() {
        return Err(format!("Missing pack media files: {}.", missing.join(", ")));
    }
    Ok(resolved)
}

fn apply_layer(
    project: &mut Project,
    pack_id: &str,
    plan: &StoryPlan,
    overrides: &[(String, Option<String>)],
    idx: usize,
    layer: &StoryLayer,
    file: &Path,
) -> bool {
    let planned = plan.assignments.iter().find(|a| a.layer_id == layer.id);
    let target = overrides
        .iter()
        .find(|(id, _)| id == &layer.id)
        .map_or_else(
            || planned.and_then(|a| a.assigned_surface.clone()),
            |(_, o)| o.clone(),
        );
    let Some(surf_id) = target else {
        return false;
    };
    let Some(base_idx) = project.surfaces.iter().position(|s| s.id == surf_id) else {
        return false;
    };
    let src_id = project.fresh_id(&format!("story-{pack_id}-{}", layer.id));
    project.sources.push(Source {
        id: src_id.clone(),
        kind: story_source_kind(&layer.media, file),
    });
    let fit = story_fit_to_project(planned.map_or(layer.fit, |a| a.fit));
    let shared_band = planned.and_then(|a| match &a.status {
        AssignmentStatus::Shared { on, band } if on == &surf_id => Some(*band),
        _ => None,
    });
    if let Some(band) = shared_band {
        let base = project.surfaces[base_idx].clone();
        let id = project.fresh_id(&format!("{}-{}", base.id, layer.id));
        let z = base.z.saturating_add(1 + idx as i32);
        project
            .surfaces
            .push(overlay_surface(&base, id, src_id, z, fit, band));
    } else {
        let surf = &mut project.surfaces[base_idx];
        surf.source = src_id;
        surf.fit = fit;
        surf.visible = true;
    }
    true
}

fn overlay_surface(
    base: &Surface,
    id: String,
    source: String,
    z: i32,
    fit: Fit,
    band: [f64; 4],
) -> Surface {
    let mut overlay = base.clone();
    overlay.id = id;
    overlay.source = source;
    overlay.z = z;
    overlay.visible = true;
    overlay.opacity = 1.0;
    overlay.blend_mode = BlendMode::Normal;
    overlay.crop = Crop::default();
    overlay.fit = fit;
    overlay.warp = WarpKind::Quad(Quad {
        corners: story_sub_band_quad(base.warp.outer_corners(), band),
    });
    overlay.masks.clear();
    overlay.pins.clear();
    overlay.source_quad = None;
    overlay.locked = false;
    overlay.face_anchor = None;
    overlay.nicknames.clear();
    overlay.room_edge = None;
    overlay
}

fn story_source_kind(media: &str, file: &Path) -> SourceKind {
    let path = file.to_string_lossy().into_owned();
    let ext = Path::new(media).extension();
    if ext.is_some_and(|e| {
        e.eq_ignore_ascii_case("mp4")
            || e.eq_ignore_ascii_case("webm")
            || e.eq_ignore_ascii_case("mov")
            || e.eq_ignore_ascii_case("mkv")
    }) {
        SourceKind::Video {
            path,
            playback: Playback::default(),
        }
    } else if ext.is_some_and(|e| e.eq_ignore_ascii_case("gif")) {
        SourceKind::Sequence {
            path,
            fps: 12.0,
            playback: Playback::default(),
        }
    } else {
        SourceKind::Image { path }
    }
}

fn story_fit_to_project(fit: StoryFit) -> Fit {
    let (mode, focus) = match fit {
        StoryFit::Cover => (FitMode::Fill, FOCUS),
        StoryFit::Contain => (FitMode::Whole, FOCUS),
        StoryFit::AnchorBottom => (FitMode::Fill, Vec2::new(0.5, 1.0)),
        StoryFit::AnchorTop => (FitMode::Fill, Vec2::new(0.5, 0.0)),
        StoryFit::Tile => (FitMode::Stretch, FOCUS),
    };
    Fit {
        mode,
        focus,
        toward_next: 0.0,
        chosen: true,
    }
}

fn story_sub_band_quad(corners: [Vec2; 4], band: [f64; 4]) -> [Vec2; 4] {
    let [bx, by, bw, bh] = band;
    let bilerp = |u: f64, v: f64| {
        let top = corners[0].scale(1.0 - u) + corners[1].scale(u);
        let bot = corners[3].scale(1.0 - u) + corners[2].scale(u);
        top.scale(1.0 - v) + bot.scale(v)
    };
    [
        bilerp(bx, by),
        bilerp(bx + bw, by),
        bilerp(bx + bw, by + bh),
        bilerp(bx, by + bh),
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_core::story_pack::{SafeRect, StoryRole, STORY_FORMAT_VERSION};

    #[test]
    fn story_pack_loads_in_one_undo_step_and_refuses_live_missing_or_escape() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["hero.png", "portal.png", "ticker.png"] {
            std::fs::write(dir.path().join(name), b"png").unwrap();
        }
        let make = |id: &str, name: &str, role: StoryRole, media: &str, fit: StoryFit| StoryLayer {
            id: id.into(),
            name: name.into(),
            target_role: role,
            fallback_roles: Vec::new(),
            fit,
            safe_rect: SafeRect::default(),
            media: media.into(),
            required: true,
            timing: None,
        };
        let pack = StoryPack {
            format_version: STORY_FORMAT_VERSION,
            id: "demo".into(),
            title: "Demo Story".into(),
            author: "lumap".into(),
            min_lumap_version: None,
            layers: vec![
                make(
                    "hero",
                    "Main picture",
                    StoryRole::HeroWall,
                    "hero.png",
                    StoryFit::Cover,
                ),
                make(
                    "portal",
                    "Doorway",
                    StoryRole::Portal,
                    "portal.png",
                    StoryFit::Contain,
                ),
                make(
                    "words",
                    "Words",
                    StoryRole::Header,
                    "ticker.png",
                    StoryFit::AnchorTop,
                ),
            ],
        };

        let mut p = demo_project();
        p.surfaces.truncate(1);
        p.surfaces[0].id = "main-wall".into();
        let orig_source = p.surfaces[0].source.clone();
        let mut e = Editor::new(p, None);

        e.show_mode = true;
        let plan = e.plan_story_pack(&pack).unwrap();
        let err = e
            .apply_story_pack(&pack, &plan, dir.path(), &[])
            .unwrap_err();
        assert!(err.contains("A show is running"), "{err}");
        e.show_mode = false;

        let mut bad = pack.clone();
        bad.layers[0].media = "../escape.png".into();
        assert!(e.plan_story_pack(&bad).is_err());
        assert!(e.apply_story_pack(&bad, &plan, dir.path(), &[]).is_err());

        let empty = tempfile::tempdir().unwrap();
        let err = e
            .apply_story_pack(&pack, &plan, empty.path(), &[])
            .unwrap_err();
        assert!(err.contains("hero.png"), "{err}");

        let undo_before = e.history.undo_len();
        let src_before = e.project.sources.len();
        let placed = e.apply_story_pack(&pack, &plan, dir.path(), &[]).unwrap();
        assert_eq!(placed, 3);
        assert_eq!(e.project.surfaces.len(), 3);
        assert_eq!(e.project.sources.len(), src_before + 3);
        assert_eq!(e.history.undo_len(), undo_before + 1);
        assert_eq!(e.project.surfaces[0].fit.mode, FitMode::Fill);

        e.undo();
        assert_eq!(e.project.surfaces.len(), 1);
        assert_eq!(e.project.surfaces[0].source, orig_source);
        assert_eq!(e.project.sources.len(), src_before);

        let overrides = vec![("words".into(), None)];
        let placed = e
            .apply_story_pack(&pack, &plan, dir.path(), &overrides)
            .unwrap();
        assert_eq!(placed, 2);
        assert_eq!(e.project.surfaces.len(), 2);
    }
}
