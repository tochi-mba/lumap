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

fn live_game_scene(
    editor: &mut Editor,
    output: &str,
    builtin_active: bool,
) -> Option<lumap_render::Scene> {
    let mut game_proj = if builtin_active {
        editor
            .project
            .with_builtin_game(lumap_core::game::GAME_SOURCE_ID)
    } else {
        editor.project.with_game(lumap_core::game::GAME_SOURCE_ID)
    };
    // Live, a game is a show: a wind-down switched on by hand leaves its picture alone too.
    game_proj.night_mode.enabled &= !editor.show_mode;
    lumap_render::Scene::build_with(
        &game_proj,
        output,
        &editor.sources,
        lumap_render::scene::DEFAULT_MESH_DENSITY,
        &mut editor.mask_cache,
        !editor.show_mode,
    )
    .ok()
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
        return live_game_scene(editor, output, game.builtin_active);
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
    let mixed = look
        .changes_the_show()
        .then(|| ambient_look_project(editor, &look, hour, sun, &presence));
    let night_status = editor.night_status();
    // The night (sleep, and the Path Light glow over it) is laid over whatever is shown: the
    // show with the ambient look mixed in, or the show alone, by the same rule.
    let base_storage = match mixed {
        Some(mut m) => {
            let _ = editor.lay_night_over(&mut m);
            Some(m)
        }
        None => editor.effective_project_for_night(),
    };
    let base: &Project = base_storage.as_ref().unwrap_or(&editor.project);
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
    let chime_flashes = editor.active_chime_flashes();
    let mut scene = lumap_render::Scene::build_with(
        project,
        output,
        &editor.sources,
        lumap_render::scene::DEFAULT_MESH_DENSITY,
        &mut editor.mask_cache,
        !editor.show_mode,
    )
    .ok()?;
    if let Some((light, warmth)) = editor.crossing_scene_night().filter(|_| preview.is_none()) {
        scene.lay_night_on_ambient(light, warmth);
    }
    add_scene_flashes(
        &mut scene,
        project,
        flashes,
        chime_flashes,
        &mut editor.mask_cache,
    );
    let now_s = editor.sources.time();
    let grab = editor.grab_preview_state();
    let sketches = editor.active_sketch_strokes(None, now_s);
    let sliver_cfg = (night_status.asleep && editor.project.night_mode.orientation_sliver)
        .then_some((
            editor.project.night_mode.warmth,
            editor.project.night_mode.max_luminance,
        ));
    apply_scene_and_sketch_overlays(
        &mut editor.mask_cache,
        project,
        sliver_cfg,
        grab.as_ref(),
        &sketches,
        now_s,
        night_status.asleep,
        &mut scene,
    );
    editor.redact_scene_for_screens(&mut scene, false, false);
    Some(scene)
}

#[allow(clippy::too_many_arguments)]
fn apply_scene_and_sketch_overlays(
    mask_cache: &mut lumap_render::scene::MaskCache,
    project: &Project,
    sliver_cfg: Option<(f32, f32)>,
    grab: Option<&crate::state::ambient::GrabPreview>,
    sketches: &[lumap_core::sketchpad::SketchStroke],
    now_s: f64,
    asleep: bool,
    scene: &mut lumap_render::Scene,
) {
    apply_room_overlays(mask_cache, project, sliver_cfg, grab, scene);
    if !sketches.is_empty() {
        scene.add_sketch_overlays(
            project,
            sketches,
            now_s,
            asleep,
            lumap_render::scene::DEFAULT_MESH_DENSITY,
            mask_cache,
        );
    }
}

fn ambient_look_project(
    editor: &Editor,
    look: &lumap_core::ambient::Look,
    hour: Option<f64>,
    sun: Option<lumap_core::sun::SunTimes>,
    presence: &lumap_core::presence::PresenceOutput,
) -> Project {
    if let Some(xf_pieces) = editor.snapshot_crossfaded_pieces() {
        let mut proj = editor.project.clone();
        proj.ambient.pieces = xf_pieces;
        proj.with_ambient_look(look, hour, sun, presence)
    } else {
        editor.project.with_ambient_look(look, hour, sun, presence)
    }
}

fn add_scene_flashes(
    scene: &mut lumap_render::Scene,
    project: &Project,
    flashes: Vec<(String, [u8; 3], f64)>,
    chimes: Vec<(String, [u8; 3], f32)>,
    cache: &mut lumap_render::scene::MaskCache,
) {
    for (surface, rgb, strength) in flashes
        .into_iter()
        .chain(chimes.into_iter().map(|(s, c, a)| (s, c, f64::from(a))))
    {
        scene.add_flash(
            project,
            &surface,
            rgb,
            strength,
            lumap_render::scene::DEFAULT_MESH_DENSITY,
            cache,
        );
    }
}

fn apply_room_overlays(
    cache: &mut lumap_render::scene::MaskCache,
    project: &Project,
    sliver_cfg: Option<(f32, f32)>,
    grab: Option<&crate::state::ambient::GrabPreview>,
    scene: &mut lumap_render::Scene,
) {
    if let Some((warmth, max_luminance)) = sliver_cfg {
        scene.add_orientation_sliver(cache, warmth, max_luminance);
    }
    if let Some(grab) = grab {
        if let Some(surf_id) = grab.snapped_surface.as_deref() {
            let tint = if grab.acquiring {
                [255, 220, 140]
            } else {
                [170, 225, 255]
            };
            let strength = if grab.acquiring { 0.14 } else { 0.24 };
            scene.add_flash(
                project,
                surf_id,
                tint,
                strength,
                lumap_render::scene::DEFAULT_MESH_DENSITY,
                cache,
            );
        }
    }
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
