//! Single authoritative `StageArbiter` FSM for projector stage ownership, Hold Wall snapshots,
//! and honest Companion suppression reporting.

use super::game::GamePhase;
use super::Editor;
use std::collections::HashMap;
use std::sync::Arc;

/// Which subsystem currently owns the wall / projector canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallOwner {
    /// A Set up tool somebody put on a projector.
    Tool,
    /// Active projector structured-light scan pattern.
    Scan,
    /// Active camera controller optical beacon locate pass.
    Beacon,
    /// Brief post-scan edge reveal animation.
    Reveal,
    /// Temporary projector calibration overlay (grid / alignment).
    Overlay,
    /// Built-in Room Breaker arcade session.
    Arcade,
    /// External Spout Game Mode receiver.
    SpoutGame,
    /// Between-shows Ambient room scene.
    Ambient,
    /// Normal mapped surfaces & cue list.
    Show,
}

impl WallOwner {
    /// Human-readable label shown in the Active Wall Mode Bar and suppression notices.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tool => "Set up tool",
            Self::Scan => "Camera scan",
            Self::Beacon => "Controller beacon",
            Self::Reveal => "Scan reveal",
            Self::Overlay => "Calibration overlay",
            Self::Arcade => "Room Breaker",
            Self::SpoutGame => "Game Mode (Spout)",
            Self::Ambient => "Ambient",
            Self::Show => "Show",
        }
    }
}

/// Effective runtime state of the AI Companion relative to [`WallOwner`] and blackout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionStatus {
    /// Disabled in project configuration.
    Off,
    /// Compositing onto its target projector output.
    Active,
    /// Enabled in config, but temporarily hidden because another owner holds the wall.
    SuppressedBy(&'static str),
}

/// Which subsystem owns keyboard / gameplay input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputOwner {
    /// Room Breaker owns Space / Enter / arrows / controller focus.
    Arcade,
    /// Live locked Show mode owns transport & Escape confirmation.
    Show,
    /// Normal editor shortcuts and canvas manipulation.
    Editor,
}

/// Requested foreground owner for [`Editor::request_stage_owner`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageTarget {
    /// Yield full-wall modes back to normal mapped surfaces / show cues.
    Show,
    /// Yield conflicting modes and display the Ambient scene.
    Ambient,
    /// Enter built-in Room Breaker without mutating saved project config.
    Arcade,
    /// Enter external Spout Game Mode.
    SpoutGame,
}

impl StageTarget {
    const fn owner(self) -> WallOwner {
        match self {
            Self::Show => WallOwner::Show,
            Self::Ambient => WallOwner::Ambient,
            Self::Arcade => WallOwner::Arcade,
            Self::SpoutGame => WallOwner::SpoutGame,
        }
    }
}

/// Authoritative per-frame snapshot of what owns the wall, Hold Wall, companion, and input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageState {
    /// Current wall owner in precedence order.
    pub owner: WallOwner,
    /// Whether projector windows are frozen on a manual Hold Wall snapshot.
    pub wall_held: bool,
    /// Whether global blackout is engaged (overrides Hold Wall immediately for safety).
    pub blackout: bool,
    /// Whether a post-scan reveal overlay is active.
    pub reveal: bool,
    /// Whether Companion is active or suppressed by a higher-priority mode.
    pub companion_status: CompanionStatus,
    /// Which subsystem currently owns keyboard shortcuts.
    pub input_owner: InputOwner,
}

/// Records the most recent mode transition performed through [`Editor::request_stage_owner`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeSwitch {
    /// Previous wall owner before transitioning.
    pub from: WallOwner,
    /// New requested owner.
    pub to: WallOwner,
    /// Short label describing what triggered the transition (e.g. a cue or effect name).
    pub reason: String,
}

/// Runtime state for `StageArbiter`: OBS/Disguise-style Hold Wall snapshots and last switch info.
#[derive(Debug, Default)]
pub struct StageArbiter {
    /// When `true`, projector outputs display [`Self::held_scenes`] instead of live canvas edits.
    pub wall_held: bool,
    /// Frozen scene snapshots per output id captured at Hold Wall or [`Editor::push_to_wall`].
    pub held_scenes: HashMap<String, Arc<lumap_render::Scene>>,
    /// What is on the wall, in words, as of this frame.
    pub says: super::wall_says::WallSays,
    /// What *Put last night's show back on the wall* did, said beside the line about the wall
    /// until somebody reads it or another show opens.
    pub last_night: Option<crate::resume_note::LastNightNote>,
    /// The phone remote asked to put a bumped projector's picture back; the editor takes it up
    /// on its next frame.
    pub put_back_asked: bool,
    /// Most recent mode switch for status feedback.
    pub last_switch: Option<ModeSwitch>,
}

impl Editor {
    /// Computes the single authoritative [`StageState`] for outputs, canvas, HUD pills,
    /// companion overlays, and keyboard routing.
    #[must_use]
    pub fn stage_state(&self) -> StageState {
        let game = self.game_standing();
        let owner = if self.tool_stage_active() {
            WallOwner::Tool
        } else if self.scan_pattern.is_some() {
            WallOwner::Scan
        } else if matches!(
            self.game.beacon_view,
            Some(crate::scan::beacon::BeaconView::Running(_))
        ) {
            WallOwner::Beacon
        } else if self.reveal.is_some() {
            WallOwner::Reveal
        } else if !self.show_mode && self.project.outputs.iter().any(|o| o.overlay.is_some()) {
            WallOwner::Overlay
        } else if self.builtin_game_active() {
            WallOwner::Arcade
        } else if self.project.game.enabled && game.phase == GamePhase::Live {
            WallOwner::SpoutGame
        } else if self.ambient.showing()
            || (self.project.game.enabled && game.phase == GamePhase::Fallback)
        {
            WallOwner::Ambient
        } else {
            WallOwner::Show
        };

        let companion_status = if !self.project.companion.enabled {
            CompanionStatus::Off
        } else if self.project.blackout {
            CompanionStatus::SuppressedBy("Blackout")
        } else if matches!(
            owner,
            WallOwner::Tool
                | WallOwner::Scan
                | WallOwner::Beacon
                | WallOwner::Arcade
                | WallOwner::SpoutGame
        ) {
            CompanionStatus::SuppressedBy(owner.label())
        } else if self.project.companion.pause_during_show && !self.wall_can_be_borrowed() {
            CompanionStatus::SuppressedBy("Show mode")
        } else {
            CompanionStatus::Active
        };

        let input_owner = if owner == WallOwner::Arcade {
            InputOwner::Arcade
        } else if self.show_mode {
            InputOwner::Show
        } else {
            InputOwner::Editor
        };

        StageState {
            owner,
            wall_held: self.stage.wall_held,
            blackout: self.project.blackout,
            reveal: self.reveal.is_some(),
            companion_status,
            input_owner,
        }
    }

    /// Transitions wall ownership cleanly to `target`, dismissing conflicting modes without
    /// polluting Undo history when exiting transient runtime sessions like Room Breaker.
    pub fn request_stage_owner(&mut self, target: StageTarget, reason: &str) -> bool {
        let from = self.stage_state().owner;
        let now = self.sources.time();
        match target {
            StageTarget::Show => {
                if self.game.arcade.is_some() {
                    self.stop_builtin_game_runtime();
                }
                // Live, a game the show itself has on is not ended (`game_switch.rs`).
                if self.game_mode_yields_to_stage() {
                    self.toggle_game_mode(false);
                } else {
                    self.sync_game_source();
                }
                if self.ambient.showing() || self.ambient.asked_for() {
                    self.ambient.dismiss(now);
                }
            }
            StageTarget::Ambient => {
                if self.game.arcade.is_some() {
                    self.stop_builtin_game_runtime();
                }
                // Live, a game the show itself has on is not ended (`game_switch.rs`).
                if self.game_mode_yields_to_stage() {
                    self.toggle_game_mode(false);
                } else {
                    self.sync_game_source();
                }
                self.ambient.show();
            }
            StageTarget::Arcade => {
                if self.ambient.showing() || self.ambient.asked_for() {
                    self.ambient.dismiss(now);
                }
            }
            StageTarget::SpoutGame => {
                if self.game.arcade.is_some() {
                    self.stop_builtin_game_runtime();
                }
                if self.ambient.showing() || self.ambient.asked_for() {
                    self.ambient.dismiss(now);
                }
            }
        }
        self.invalidate_frame_scenes();
        let to = target.owner();
        let switched = from != to;
        if switched {
            self.stage.last_switch = Some(ModeSwitch {
                from,
                to,
                reason: reason.to_string(),
            });
        }
        switched
    }

    /// Engages or releases Hold Wall, snapshotting every output when locking onto the wall so
    /// subsequent canvas edits do not disturb the live projector output until pushed.
    pub fn set_wall_held(&mut self, held: bool) {
        if held {
            self.stage.held_scenes.clear();
            let ids: Vec<String> = self
                .project
                .outputs
                .iter()
                .filter(|o| o.enabled)
                .map(|o| o.id.clone())
                .collect();
            for id in ids {
                if let Some(scene) = crate::helpers::scene_for(self, &id) {
                    self.stage.held_scenes.insert(id, scene);
                }
            }
            self.stage.wall_held = true;
            self.status = "Wall held - canvas edits stay private until Send to the wall".into();
        } else {
            self.stage.wall_held = false;
            self.stage.held_scenes.clear();
            self.invalidate_frame_scenes();
            self.status = "Live wall preview resumed".into();
        }
    }

    /// Publishes current editor edits onto held projector outputs immediately, without a fade,
    /// and refreshes the frozen snapshots while keeping Hold Wall active.
    pub fn push_to_wall(&mut self) {
        self.invalidate_frame_scenes();
        self.stage.held_scenes.clear();
        let ids: Vec<String> = self
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .map(|o| o.id.clone())
            .collect();
        for id in ids {
            if let Some(scene) = crate::helpers::scene_for(self, &id) {
                self.stage.held_scenes.insert(id, scene);
            }
        }
        self.status = "Updated the wall immediately. The new picture is held.".into();
    }

    /// Returns the combined walk-area dimming raster for `output` when any valid *People walk
    /// here* areas exist and the wall is not showing a calibration/scan test pattern.
    #[must_use]
    pub fn walk_area_raster(&self, output: &str) -> Option<Arc<lumap_render::scene::BeamRaster>> {
        if matches!(
            self.stage_state().owner,
            WallOwner::Scan | WallOwner::Beacon | WallOwner::Overlay | WallOwner::Tool
        ) {
            return None;
        }
        let areas = self.project.walk_areas_for(output);
        lumap_render::scene::BeamRaster::from_walk_areas(160, 90, &areas).map(Arc::new)
    }

    /// Adds a *People walk here* area on `output` in one undo step. Returns its id.
    pub fn add_walk_area(
        &mut self,
        output: &str,
        name: &str,
        points: Vec<lumap_core::geom::Vec2>,
    ) -> Result<String, String> {
        if self.project.output(output).is_none() {
            return Err(format!("No projector {output}."));
        }
        if points.len() < 3 || points.iter().any(|p| !p.is_finite()) {
            return Err("A walk area needs at least three finite corners.".into());
        }
        let mut n = self.project.walk_areas.len() + 1;
        let id = loop {
            let cand = format!("walk-area-{n}");
            if self.project.walk_areas.iter().all(|a| a.id != cand) {
                break cand;
            }
            n += 1;
        };
        let label = if name.trim().is_empty() {
            "People walk here".to_string()
        } else {
            name.trim().to_string()
        };
        let area = lumap_core::mask::WalkArea::new(id.clone(), label, output, points);
        let did = self.edit_named("Add People walk here area", move |p| {
            p.walk_areas.push(area.clone());
        });
        if did {
            Ok(id)
        } else {
            Err("Leave show mode to edit walk areas.".into())
        }
    }

    /// Nudges a *People walk here* area by `(dx, dy)` in normalised output space (one undo step).
    pub fn nudge_walk_area(&mut self, id: &str, dx: f64, dy: f64) -> bool {
        if !self.project.walk_areas.iter().any(|a| a.id == id) {
            return false;
        }
        let target = id.to_string();
        self.edit_named("Move People walk here area", move |p| {
            if let Some(area) = p.walk_areas.iter_mut().find(|a| a.id == target) {
                area.nudge(dx, dy);
            }
        })
    }

    /// Removes a *People walk here* area in one undo step.
    pub fn remove_walk_area(&mut self, id: &str) -> bool {
        if !self.project.walk_areas.iter().any(|a| a.id == id) {
            return false;
        }
        let target = id.to_string();
        self.edit_named("Remove People walk here area", move |p| {
            p.walk_areas.retain(|a| a.id != target);
        })
    }

    /// Returns the scene to display on projector window `output`, honoring Hold Wall snapshots
    /// unless Blackout is engaged (safety override), with camera beam dimming and any
    /// *People walk here* 40 % cap joined so the darker always wins.
    pub fn output_scene(&mut self, output: &str) -> Option<Arc<lumap_render::Scene>> {
        let scene = self.undimmed_scene(output)?;
        if self.project.blackout {
            return Some(scene);
        }
        let walk = self.walk_area_raster(output);
        let beam = match (self.beams.get(output), walk) {
            (Some(cam), Some(path)) => Some(Arc::new(cam.join_darker(&path))),
            (Some(cam), None) => Some(Arc::clone(cam)),
            (None, Some(path)) => Some(path),
            (None, None) => None,
        };
        let Some(beam) = beam else {
            return Some(scene);
        };
        let mut dimmed = (*scene).clone();
        dimmed.beam = Some(beam);
        Some(Arc::new(dimmed))
    }

    /// Returns the scene for `output` without any beam raster attached, for output windows that
    /// paint per-pixel dimming over the entire window (scene plus overlays) themselves.
    pub fn undimmed_output_scene(&mut self, output: &str) -> Option<Arc<lumap_render::Scene>> {
        self.undimmed_scene(output)
    }

    fn undimmed_scene(&mut self, output: &str) -> Option<Arc<lumap_render::Scene>> {
        if self.project.blackout {
            let mut scene = crate::helpers::scene_for(self, output)?;
            let black = Arc::make_mut(&mut scene);
            black.post.blackout = true;
            black.draws.clear();
            return Some(scene);
        }
        if !self.stage.wall_held {
            return crate::helpers::scene_for(self, output);
        }
        if let Some(held) = self.stage.held_scenes.get(output) {
            return Some(Arc::clone(held));
        }
        let built = crate::helpers::scene_for(self, output)?;
        self.stage
            .held_scenes
            .insert(output.to_string(), Arc::clone(&built));
        Some(built)
    }

    /// Exports the Film & Story Kit (`film-kit.json`, `masks/*.png`, `uv-guide.png`,
    /// `room-backdrop.png`, `open_in_blender.py`, and `README.txt`) into `dir`.
    pub fn export_film_kit(
        &mut self,
        dir: &std::path::Path,
    ) -> anyhow::Result<crate::stage_kit::film_kit::FilmKitReport> {
        let report = crate::stage_kit::film_kit::write_film_kit(self, dir)?;
        self.status = format!(
            "Exported Film & Story Kit ({}) to {}",
            lumap_core::words::count(report.manifest.surfaces.len(), "surface"),
            dir.display()
        );
        Ok(report)
    }

    /// Imports a folder of per-surface creator renders (`<surface_id>.mp4`/`.png` + optional
    /// `markers.json`) or a single `1920x1080` master video/PNG onto surfaces in one undo step.
    pub fn import_creator_film(
        &mut self,
        path: &std::path::Path,
    ) -> anyhow::Result<crate::stage_kit::film_kit::CreatorFilmImportReport> {
        crate::stage_kit::film_kit::apply_creator_film_import(self, path)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::ambient::Content;
    use lumap_core::companion::{CompanionCommand, COMPANION_SOURCE_ID};
    use lumap_core::game::GAME_SOURCE_ID;
    use lumap_core::project::{demo_project, Overlay, SourceKind};
    use lumap_sources::{Frame, StaticSource};

    #[test]
    fn room_breaker_does_not_dirty_project_or_pollute_undo() {
        let mut e = Editor::new(demo_project(), None);
        assert!(!e.dirty);
        assert!(!e.history.can_undo());
        assert!(!e.project.game.enabled);

        e.start_builtin_game();
        assert!(e.builtin_game_active());
        assert_eq!(e.stage_state().owner, WallOwner::Arcade);
        assert_eq!(e.stage_state().input_owner, InputOwner::Arcade);
        assert!(!e.dirty, "Room Breaker start must not dirty saved project");
        assert!(
            !e.history.can_undo(),
            "Room Breaker start must not push onto Undo"
        );
        assert!(!e.project.game.enabled);

        e.stop_builtin_game();
        assert!(!e.builtin_game_active());
        assert_eq!(e.stage_state().owner, WallOwner::Show);
        assert!(!e.dirty);
        assert!(!e.history.can_undo());
        assert!(!e.project.game.enabled);
    }

    #[test]
    fn walk_area_caps_white_at_40_percent_without_camera_and_undoes() {
        use lumap_core::warp::Warp as _;

        let mut e = Editor::new(demo_project(), None);
        let output = e.project.outputs[0].id.clone();
        let rect = vec![
            lumap_core::geom::Vec2::new(0.2, 0.2),
            lumap_core::geom::Vec2::new(0.8, 0.2),
            lumap_core::geom::Vec2::new(0.8, 0.8),
            lumap_core::geom::Vec2::new(0.2, 0.8),
        ];
        let id = e.add_walk_area(&output, "Path to the sofa", rect).unwrap();
        assert_eq!(e.project.walk_areas.len(), 1);
        let raster = e.walk_area_raster(&output).unwrap();
        assert!(raster.pass(0.5, 0.5) <= 0.40 + 1e-12);
        assert!((raster.pass(0.05, 0.05) - 1.0).abs() < 1e-12);

        // Render white through the software renderer with NO camera dimming.
        let white = Frame::solid(1, 1, [255, 255, 255, 255]);
        let scene = lumap_render::Scene {
            output_id: output.clone(),
            width: 80,
            height: 45,
            draws: vec![lumap_render::scene::SurfaceDraw {
                id: "w".into(),
                mesh: Arc::new(lumap_core::warp::Quad::full_frame().tessellate(1).unwrap()),
                frame: Arc::new(white),
                look: None,
                source_id: "w".into(),
                opacity: 1.0,
                level: 1.0,
                tint: [1.0; 3],
                blend_mode: lumap_core::project::BlendMode::Normal,
                crop: lumap_core::project::Crop::default(),
                source_map: None,
                edge: None,
                mask: lumap_render::scene::MaskRaster::shared_unit_full(),
            }],
            post: lumap_render::scene::Post {
                blend: lumap_core::blend::EdgeBlend::none(),
                color: lumap_core::project::ColorAdjust::default(),
                master: 1.0,
                blackout: false,
            },
            beam: Some(Arc::clone(&raster)),
            tile: None,
        };
        let rendered = lumap_render::software::render(&scene);
        // Inside walk area: <= 40 % (102/255). Outside: 255.
        assert!(rendered.get_pixel(40, 22).0[0] <= 102);
        assert_eq!(rendered.get_pixel(2, 2).0[0], 255);

        // Nudge and undo cleanly.
        assert!(e.nudge_walk_area(&id, 0.05, 0.0));
        assert!((e.project.walk_areas[0].points[0].x - 0.25).abs() < 1e-12);
        e.undo();
        assert!((e.project.walk_areas[0].points[0].x - 0.20).abs() < 1e-12);
        e.undo();
        assert!(e.project.walk_areas.is_empty());

        // Test pattern (overlay) skips the walk area cap.
        let _ = e.add_walk_area(
            &output,
            "Path",
            vec![
                lumap_core::geom::Vec2::new(0.1, 0.1),
                lumap_core::geom::Vec2::new(0.5, 0.1),
                lumap_core::geom::Vec2::new(0.5, 0.5),
            ],
        );
        e.project.outputs[0].overlay = Some(Overlay::Grid);
        assert!(e.walk_area_raster(&output).is_none());
    }

    #[test]
    fn multi_mode_stage_transitions_and_companion_suppression() {
        let mut e = Editor::new(demo_project(), None);
        assert_eq!(e.stage_state().owner, WallOwner::Show);
        assert_eq!(e.stage_state().companion_status, CompanionStatus::Off);

        // Enable AI Companion: Active in Show/Editor.
        e.apply_companion_command(CompanionCommand::SetEnabled(true));
        let out_id = e.companion_projector().unwrap();
        assert_eq!(e.stage_state().companion_status, CompanionStatus::Active);
        assert!(e.companion_active_on(&out_id));

        // Add a drawable ambient piece, then show ambient cleanly.
        let sid = e.project.surfaces[0].id.clone();
        let _ = e.ambient_put(crate::state::ambient::Put {
            id: "clock".into(),
            surface: sid,
            content: Content::Kind(SourceKind::Clock {
                face: lumap_core::project::ClockFace::Digital,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: None,
            blend: None,
            hours: None,
            sound: None,
        });
        e.ambient_show(true);
        e.tick_ambient(1.0);
        e.tick_ambient(10.0);
        assert_eq!(e.stage_state().owner, WallOwner::Ambient);
        assert_eq!(e.stage_state().companion_status, CompanionStatus::Active);

        e.start_builtin_game();
        assert_eq!(e.stage_state().owner, WallOwner::Arcade);
        assert!(!e.ambient.asked_for());
        e.tick_ambient(11.0);
        e.tick_ambient(20.0);
        assert!(!e.ambient.showing());
        assert_eq!(
            e.stage_state().companion_status,
            CompanionStatus::SuppressedBy("Room Breaker")
        );
        assert!(!e.companion_active_on(&out_id));

        // Yielding for content (e.g. clicking "Snow that settles") cleanly exits Room Breaker.
        e.yield_stage_for_content("Snow that settles");
        assert!(!e.builtin_game_active());
        assert_eq!(e.stage_state().owner, WallOwner::Show);
        assert_eq!(e.stage_state().companion_status, CompanionStatus::Active);

        // External Spout Game Mode suppresses Companion and yields cleanly on cue_go / ambient_show.
        e.toggle_game_mode(true);
        e.sources.insert(
            GAME_SOURCE_ID.to_string(),
            Box::new(StaticSource(Arc::new(Frame::solid(4, 4, [0, 255, 0, 255])))),
        );
        e.sources.poll();
        assert_eq!(e.stage_state().owner, WallOwner::SpoutGame);
        assert_eq!(
            e.stage_state().companion_status,
            CompanionStatus::SuppressedBy("Game Mode (Spout)")
        );

        e.ambient_show(true);
        e.tick_ambient(26.0);
        e.tick_ambient(35.0);
        assert!(!e.project.game.enabled);
        assert_eq!(e.stage_state().owner, WallOwner::Ambient);

        // Calibration overlay outranks Ambient while Companion stays active.
        e.set_overlay(&out_id, Some(Overlay::Grid));
        assert_eq!(e.stage_state().owner, WallOwner::Overlay);
        assert!(!e.sources.contains(COMPANION_SOURCE_ID) || e.project.companion.enabled);
    }

    #[test]
    fn hold_wall_isolates_output_scene_until_pushed_and_blackout_overrides() {
        let mut e = Editor::new(demo_project(), None);
        let out_id = e.project.outputs[0].id.clone();
        let surf_id = e.project.surfaces[0].id.clone();

        e.set_wall_held(true);
        assert!(e.stage_state().wall_held);
        let held_before = e.output_scene(&out_id).unwrap();

        // Hide the surface on the canvas while wall is held: output_scene keeps the held snapshot,
        // while canvas scene_for reflects the live edit.
        e.edit(|p| {
            if let Some(s) = p.surface_mut(&surf_id) {
                s.visible = false;
            }
        });
        let held_after_edit = e.output_scene(&out_id).unwrap();
        assert!(
            Arc::ptr_eq(&held_before, &held_after_edit),
            "Hold Wall must keep projector output frozen on the snapshot"
        );
        let live_after_edit_draws = crate::helpers::scene_for(&mut e, &out_id)
            .unwrap()
            .draws
            .len();
        assert!(held_after_edit.draws.len() > live_after_edit_draws);

        // Push to wall publishes the edit immediately without a fade and keeps the wall held.
        e.push_to_wall();
        assert!(e.status.contains("immediately"));
        assert!(e.stage_state().wall_held);
        let pushed = e.output_scene(&out_id).unwrap();
        assert!(!Arc::ptr_eq(&held_before, &pushed));
        assert_eq!(pushed.draws.len(), live_after_edit_draws);

        // Subsequent edits remain private until pushed again or resumed.
        e.edit(|p| {
            if let Some(s) = p.surface_mut(&surf_id) {
                s.visible = true;
            }
        });
        let still_pushed = e.output_scene(&out_id).unwrap();
        assert!(Arc::ptr_eq(&pushed, &still_pushed));
        assert_eq!(still_pushed.draws.len(), live_after_edit_draws);

        // Blackout overrides Hold Wall immediately for safety.
        e.edit(|p| p.blackout = true);
        assert!(e.stage_state().blackout);
        let blacked = e.output_scene(&out_id).unwrap();
        assert!(blacked.draws.is_empty());

        e.set_wall_held(false);
        assert!(!e.stage_state().wall_held);
    }

    #[test]
    fn bus_blackout_and_hold_reflect_immediately_in_stage_state() {
        use lumap_core::command::{Actor, Command, CommandEnvelope};

        let mut e = Editor::new(demo_project(), None);
        assert!(!e.stage_state().blackout);
        assert!(!e.stage_state().wall_held);

        e.dispatch(
            CommandEnvelope::new(Actor::Osc, Command::ToggleBlackout),
            1.0,
        )
        .unwrap();
        assert!(e.stage_state().blackout);
        assert!(e.project.blackout);

        e.dispatch(
            CommandEnvelope::new(Actor::PhoneRemote, Command::ToggleBlackout),
            2.0,
        )
        .unwrap();
        assert!(!e.stage_state().blackout);
        assert!(!e.project.blackout);

        e.dispatch(
            CommandEnvelope::new(Actor::Palette, Command::SetWallHeld { held: true }),
            3.0,
        )
        .unwrap();
        assert!(e.stage_state().wall_held);
    }
}
