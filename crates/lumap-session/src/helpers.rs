//! Desktop integration, monitor geometry and scene helpers.
use super::{Editor, MonitorInfo};
use lumap_core::project::Project;

/// Points the video decoder at a user-chosen ffmpeg binary (empty restores the PATH lookup).
pub fn apply_ffmpeg_path(path: &str) {
    if path.trim().is_empty() {
        std::env::remove_var("LUMAP_FFMPEG");
    } else {
        std::env::set_var("LUMAP_FFMPEG", path.trim());
    }
}

/// Converts physical desktop pixels to egui points for a viewport on a monitor with `scale`.
pub fn physical_to_points(px: i32, scale: f64) -> f32 {
    (f64::from(px) / scale.max(0.01)) as f32
}

/// Chooses the monitor whose area contains `(x, y)`, else the first, else none.
pub fn monitor_at(monitors: &[MonitorInfo], x: i32, y: i32) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .find(|m| x >= m.x && y >= m.y && x < m.x + m.width as i32 && y < m.y + m.height as i32)
        .or_else(|| monitors.first())
}

/// Builds a project scene for display, ignoring errors (a broken warp just draws nothing).
/// When an active per-frame cache is installed, reuses the built `Arc<Scene>` across canvas,
/// stage, and output windows within that frame.
pub fn scene_for(editor: &mut Editor, output: &str) -> Option<std::sync::Arc<lumap_render::Scene>> {
    if let Some(cached) = editor.frame_scenes.as_ref().and_then(|m| m.get(output)) {
        return Some(std::sync::Arc::clone(cached));
    }
    let mut scene = scene_for_companion(editor, output, true)?;
    if editor.camera_dot {
        scene.add_dot(&mut editor.mask_cache);
    }
    let built = std::sync::Arc::new(scene);
    if let Some(cache) = &mut editor.frame_scenes {
        cache.insert(output.to_string(), std::sync::Arc::clone(&built));
    }
    Some(built)
}

/// The editor's own picture of `output`: the wall as it is or, while an hour is previewed
/// (*Preview an hour*), the ambient scene as it is at that hour. The wall is always
/// [`scene_for`].
pub fn screen_scene_for(
    editor: &mut Editor,
    output: &str,
) -> Option<std::sync::Arc<lumap_render::Scene>> {
    match editor.preview_hour {
        Some(hour) if editor.project.ambient_has_pieces() => {
            scene_at(editor, output, true, Some(hour)).map(std::sync::Arc::new)
        }
        _ => scene_for(editor, output),
    }
}

/// Builds a project scene for display or AI Companion inspection, optionally hiding the
/// companion's own overlay surface (`include_self = false`) so an AI only inspects the room.
pub fn scene_for_companion(
    editor: &mut Editor,
    output: &str,
    include_self: bool,
) -> Option<lumap_render::Scene> {
    scene_at(editor, output, include_self, None)
}

/// [`scene_for_companion`], or with `preview` the ambient scene alone as it is at that hour.
fn scene_at(
    editor: &mut Editor,
    output: &str,
    include_self: bool,
    preview: Option<f64>,
) -> Option<lumap_render::Scene> {
    let game = editor.game_standing();
    if preview.is_none() && game.phase == super::state::game::GamePhase::Live {
        let game_proj = if game.builtin_active {
            editor
                .project
                .with_builtin_game(lumap_core::game::GAME_SOURCE_ID)
        } else {
            editor.project.with_game(lumap_core::game::GAME_SOURCE_ID)
        };
        return lumap_render::Scene::build_with(
            &game_proj,
            output,
            &editor.sources,
            lumap_render::scene::DEFAULT_MESH_DENSITY,
            &mut editor.mask_cache,
            !editor.show_mode,
        )
        .ok();
    }
    // The ambient scene is mixed in on a copy; the show itself is never changed by it. Room
    // presence dims its pieces (or keeps only the clocks) on that copy.
    let fallback = game.phase == super::state::game::GamePhase::Fallback;
    let look = if fallback || preview.is_some() {
        lumap_core::ambient::Look::SCENE
    } else {
        editor.ambient_look()
    };
    let sun = editor.today_sun();
    let hour = preview.or_else(|| editor.ambient_drawn_hour());
    let presence = if preview.is_some() {
        lumap_core::presence::PresenceOutput::default()
    } else {
        editor.presence_look()
    };
    let mixed = look.changes_the_show().then(|| {
        editor
            .project
            .with_ambient_look(&look, hour, sun, &presence)
    });
    let base: &Project = mixed.as_ref().unwrap_or(&editor.project);
    let with_comp = (include_self && editor.companion_active_on(output)).then(|| {
        let face = base.with_companion(
            output,
            editor.companion.position,
            editor.companion.screen_size,
        );
        match editor.companion_bubble_rect(output) {
            Some(rect) => face.with_companion_bubble(output, rect),
            None => face,
        }
    });
    let project: &Project = with_comp.as_ref().unwrap_or(base);
    // A rule's surface flash is drawn into the scene itself, so it lands on the surface's
    // real pixels in every view that shows this output.
    let flashes = editor.active_surface_flashes(editor.sources.time());
    let mut scene = lumap_render::Scene::build_with(
        project,
        output,
        &editor.sources,
        lumap_render::scene::DEFAULT_MESH_DENSITY,
        &mut editor.mask_cache,
        !editor.show_mode,
    )
    .ok()?;
    for (surface, rgb, strength) in &flashes {
        scene.add_flash(
            project,
            surface,
            *rgb,
            *strength,
            lumap_render::scene::DEFAULT_MESH_DENSITY,
            &mut editor.mask_cache,
        );
    }
    Some(scene)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn unit_conversions_and_monitor_lookup() {
        assert!((physical_to_points(200, 2.0) - 100.0).abs() < 1e-6);
        assert!((physical_to_points(200, 0.0) - 20000.0).abs() < 1e-3);
        let monitors = vec![
            MonitorInfo {
                name: "a".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
            MonitorInfo {
                name: "b".into(),
                x: 1920,
                y: 0,
                width: 1280,
                height: 720,
                scale: 1.5,
            },
        ];
        assert_eq!(
            monitor_at(&monitors, 2000, 10).map(|m| m.name.as_str()),
            Some("b")
        );
        assert_eq!(
            monitor_at(&monitors, -5, -5).map(|m| m.name.as_str()),
            Some("a")
        );
        assert_eq!(monitor_at(&[], 0, 0), None);
    }

    #[test]
    fn scene_for_ignores_bad_outputs_and_drops_overlays_in_show_mode() {
        let mut e = Editor::new(demo_project(), None);
        assert!(scene_for(&mut e, "left").is_some());
        assert!(scene_for(&mut e, "ghost").is_none());
        let plain = scene_for(&mut e, "left").unwrap().draws.len();
        e.camera_dot = true;
        let scene = scene_for(&mut e, "left").unwrap();
        assert_eq!(scene.draws.len(), plain + 1);
        assert_eq!(scene.draws[plain].id, "camera-dot");
        e.camera_dot = false;
        e.set_overlay("left", Some(lumap_core::project::Overlay::Grid));
        let n = scene_for(&mut e, "left").unwrap().draws.len();
        e.enter_show_mode();
        assert_eq!(scene_for(&mut e, "left").unwrap().draws.len(), n - 1);
    }
}
