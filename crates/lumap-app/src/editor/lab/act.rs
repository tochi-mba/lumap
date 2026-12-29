//! The lab's actions: each one is what a person would do through the interface, done directly
//! on the editor, and answered with what happened.

use super::super::panels::shell::Workspace;
use super::super::{LumapApp, Selection};
use super::rig;
use eframe::egui;
use lumap_control::lab::{Action, Pattern};
use lumap_core::command::{Actor, Command, CommandEnvelope, CommandOutcome};
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use lumap_core::project::Overlay;
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::Frame;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// Why the lab puts no pattern up under Blackout: the top bar says the wall is dark, so it
/// stays dark. Taking a pattern down is always allowed.
pub(crate) const BLACKED_OUT_PATTERN: &str =
    "The wall is blacked out: end the blackout to put up a pattern.";

/// Runs one action and reports `{ "do": ..., "ok": ..., "error"?: ... }`.
pub fn run(app: &mut LumapApp, ctx: &egui::Context, action: &Action, now: Instant) -> Value {
    let name = serde_json::to_value(action)
        .ok()
        .and_then(|v| v.get("do").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default();
    match apply(app, ctx, action, now) {
        Ok(extra) => {
            let mut v = json!({ "do": name, "ok": true });
            if let (Some(obj), Some(extra)) = (v.as_object_mut(), extra) {
                obj.insert("result".into(), extra);
            }
            v
        }
        Err(e) => json!({ "do": name, "ok": false, "error": e }),
    }
}

/// Has the command bus do `command` for the lab, as it does for a button, a key, the phone, OSC
/// and MIDI: the same rules for who may, for show mode, for the GO guard and for the countdown.
pub(super) fn ask(
    e: &mut super::super::Editor,
    command: Command,
) -> Result<CommandOutcome, String> {
    let now = e.sources.time();
    e.dispatch(CommandEnvelope::new(Actor::Lab, command), now)
}

/// The projector called `id`, or that there is none.
fn projector_of(e: &super::super::Editor, id: &str) -> Result<String, String> {
    match e.project.output(id) {
        Some(o) => Ok(o.id.clone()),
        None => Err(format!("No projector {id}.")),
    }
}

#[allow(clippy::too_many_lines)]
fn apply(
    app: &mut LumapApp,
    ctx: &egui::Context,
    action: &Action,
    now: Instant,
) -> Result<Option<Value>, String> {
    if app.editor.show_mode {
        if let Some(why) = crate::editor::state::command_bus::refused_lab_action_live(
            action,
            app.editor.wall_can_be_borrowed(),
        ) {
            return Err(why.into());
        }
    }
    let e = &mut app.editor;
    match action {
        Action::Open { path } => rig::open(app, path)?,
        Action::Demo => {
            app.end_the_party();
            let demo = super::super::Editor::new(lumap_core::project::demo_project(), None);
            let mut old = std::mem::replace(&mut app.editor, demo);
            app.editor.adopt_services(&mut old);
            app.canvas.reset_view();
            app.panels.home = false;
        }
        Action::New { keep } => return Ok(Some(rig::new(app, *keep))),
        Action::Save { path } => match path {
            Some(p) => app.editor.save_as(std::path::Path::new(p))?,
            None => match app.editor.path.clone() {
                Some(p) => app.editor.save_as(&p)?,
                None => return Err("The show has no file yet: give a path.".into()),
            },
        },
        Action::Step { step } => {
            let ws = Workspace::ALL
                .get(usize::from(*step).saturating_sub(1))
                .copied()
                .ok_or("Workspaces are 1 to 5.")?;
            app.panels.home = false;
            app.panels.workspace = ws;
        }
        Action::Select { what, id } => select(e, what, id.as_deref())?,
        Action::AddSurface {
            projector,
            name,
            corners,
        } => {
            let id = e.add_surface_named(projector, name.as_deref(), *corners, true)?;
            return Ok(Some(json!({ "surface": id })));
        }
        Action::RenameSurface { surface, name } => {
            let (old, new) = (surface.clone(), name.clone());
            let renamed = ask(e, Command::RenameSurface { old, new })?;
            return Ok(Some(json!({ "surface": renamed.message })));
        }
        Action::StraightScreen { projector, clear } => {
            let id = crate::editor::wall::add_straight_screen(e, projector, *clear)?;
            return Ok(Some(json!({ "surface": id })));
        }
        Action::MapRoom {
            projector,
            leave_out,
        } => {
            let had: Vec<String> = e.project.surfaces.iter().map(|s| s.id.clone()).collect();
            let command = Command::MapRoom {
                projector: projector.clone(),
                leave_out: leave_out.clone(),
            };
            let said = ask(e, command)?.message;
            let there = &e.project.surfaces;
            let made: Vec<&str> = there
                .iter()
                .map(|s| s.id.as_str())
                .filter(|id| !had.iter().any(|h| h == id))
                .collect();
            return Ok(Some(json!({ "surfaces": made, "said": said })));
        }
        Action::OutlineSurface {
            projector,
            points,
            name,
            guard,
        } => {
            let name = name.as_deref().unwrap_or("outline");
            let guard = guard.unwrap_or(crate::editor::wall::GUARD);
            let (id, sides) = crate::editor::wall::add_guarded_outline_surface(
                e, projector, name, points, guard,
            )?;
            let made = e.project.surface(&id);
            let guess = made
                .and_then(lumap_core::project::Surface::shape_guess)
                .map(lumap_core::project::ShapeGuess::words);
            // The sides (from point i to point i + 1) pulled in off a step back in the room.
            return Ok(Some(
                json!({ "surface": id, "guarded": sides, "guess": guess }),
            ));
        }
        Action::BalanceLevels => {
            let done = crate::editor::levels::balance(e)?;
            return Ok(Some(json!({ "surfaces": done })));
        }
        Action::SquareSurface { surface, checker } => {
            let done = crate::editor::square::square_surface(e, surface, *checker)?;
            return Ok(Some(serde_json::to_value(done).map_err(|e| e.to_string())?));
        }
        Action::RoomEdge {
            edge,
            projector,
            on,
            look,
        } => {
            let said =
                e.light_room_edge(projector.as_deref(), edge.as_deref(), *on, look.as_deref())?;
            return Ok(Some(json!({ "said": said })));
        }
        Action::Seek { source, seconds } => {
            if e.project.source(source).is_none() {
                return Err(format!("No source {source}."));
            }
            let at = e
                .sources
                .seek(source, *seconds)
                .ok_or_else(|| format!("{source} is not a film: it has no moment to go to."))?;
            let length = e.sources.playhead(source).and_then(|(_, l)| l);
            return Ok(Some(json!({ "at": at, "length": length })));
        }
        Action::AlignCheck {
            surfaces,
            apply,
            auto,
            tolerance,
        } => {
            if tolerance.is_some_and(|t| !(t > 0.0 && t <= 20.0)) {
                return Err("The tolerance is in camera pixels, over 0 and at most 20.".into());
            }
            app.live.align.tolerance = *tolerance;
            app.start_align(surfaces, *auto, now)?;
            // The auto mode applies by itself.
            app.live.align.apply_when_done = *apply && !*auto;
            return Ok(Some(json!({ "running": true })));
        }
        Action::ScanCloser {
            surface,
            area,
            projector,
        } => {
            use crate::editor::scan::closer::Target;
            let target = match (surface, area) {
                (Some(id), None) => Target::Surface(id.clone()),
                (None, Some(corners)) => Target::Box {
                    projector: projector.clone(),
                    corners: *corners,
                },
                _ => return Err("Give a surface, or a box: [left, top, right, bottom].".into()),
            };
            app.scan_closer(&target, now)?;
            return Ok(Some(json!({ "running": true })));
        }
        Action::AcrossRoom { surfaces, source } => {
            use crate::editor::square::picture::{lay, Frame};
            let done = lay(e, surfaces, Frame::Room, source.as_deref())?;
            return Ok(Some(serde_json::to_value(done).map_err(|e| e.to_string())?));
        }
        Action::SharePicture { surfaces, source } => {
            use crate::editor::square::picture::{lay, Frame};
            if surfaces.len() < 2 {
                return Err("Sharing one picture takes two surfaces at least.".into());
            }
            let done = lay(e, surfaces, Frame::Together, source.as_deref())?;
            return Ok(Some(serde_json::to_value(done).map_err(|e| e.to_string())?));
        }
        Action::OwnPicture { surfaces } => {
            let n = crate::editor::square::picture::own(e, surfaces);
            return Ok(Some(json!({ "surfaces": n })));
        }
        Action::Pin { surface, name, at } => {
            let at = Vec2::new(at[0], at[1]);
            let uv = crate::editor::square::pins::pin(e, surface, name, at)?;
            return Ok(Some(json!({ "at": [uv.x, uv.y] })));
        }
        Action::Unpin { surface, name } => {
            if !crate::editor::square::pins::unpin(e, surface, name) {
                return Err(format!("{surface} has no pin {name}."));
            }
        }
        Action::FollowCamera { dx, dy } => {
            if !(dx.is_finite() && dy.is_finite()) {
                return Err("dx and dy are numbers of camera pixels.".into());
            }
            let n = app.follow_camera(*dx, *dy);
            if n == 0 {
                return Err("There is no scan to re-align.".into());
            }
            return Ok(Some(json!({ "scans": n })));
        }
        Action::SetCorners { surface, corners } => {
            let q = Quad {
                corners: corners.map(|[x, y]| Vec2::new(x, y)),
            };
            if !e.set_warp(surface, WarpKind::Quad(q)) {
                return Err(format!("No surface {surface}."));
            }
            e.commit();
        }
        Action::SnapEdges { surface, reach } => {
            let snap = e.snap_surface_to_edges(surface, *reach)?;
            return Ok(Some(json!({
                "surface": surface,
                "corners": snap.corners,
                "moved": snap.moved(),
                "said": snap.words(),
            })));
        }
        Action::MakeLevel { surface } => {
            let corners = e.make_surface_level(surface)?;
            return Ok(Some(json!({ "surface": surface, "corners": corners })));
        }
        Action::ApplyLook { look, surface } => {
            let l = lumap_core::looks::find(look).ok_or_else(|| format!("No look {look}."))?;
            match surface {
                Some(s) if e.project.surface(s).is_none() => {
                    return Err(format!("No surface {s}."));
                }
                Some(s) => {
                    ask(
                        e,
                        Command::ApplyLook {
                            look: look.clone(),
                            surface: Some(s.clone()),
                        },
                    )?;
                }
                // Makes a surface where a projector has none, which the command does not.
                None => super::super::panels::looks::apply_look_everywhere(e, l),
            }
        }
        Action::Param { address, value } => {
            let v = match value {
                Value::Bool(b) => ParamValue::Bool(*b),
                Value::Number(n) => ParamValue::Number(n.as_f64().unwrap_or(0.0)),
                Value::String(s) => ParamValue::Text(s.clone()),
                _ => return Err("Values are numbers, text, or true/false.".into()),
            };
            super::ambient::param(e, address, v)?;
        }
        Action::Ambient { .. }
        | Action::AmbientPut { .. }
        | Action::AmbientRemove { .. }
        | Action::AmbientClear
        | Action::Notice { .. }
        | Action::AmbientKeepWall
        | Action::AddSource { .. }
        | Action::SetContent { .. } => {
            let done = super::ambient::act(e, action)?;
            ctx.request_repaint();
            return Ok(done);
        }
        Action::Game { .. } | Action::Lamp { .. } | Action::Notify { .. } | Action::Rule { .. } => {
            let done = super::game::act(app, action)?;
            ctx.request_repaint();
            return Ok(done);
        }
        Action::StoreCue { name, fade } => {
            let stored = ask(
                e,
                Command::StoreCue {
                    name: name.clone(),
                    fade_seconds: *fade,
                },
            )?;
            return Ok(Some(json!({ "cue": stored.message })));
        }
        Action::Go { cue } => {
            ask(e, Command::GoCue { id: cue.clone() })?;
            // The first GO of a show may start its countdown, as it does for a person.
            let counting = e.countdown_remaining(e.sources.time());
            if let Some((left, _, _)) = counting {
                return Ok(Some(json!({ "counting_down": left })));
            }
        }
        Action::StopShow => {
            ask(e, Command::StopShow)?;
        }
        Action::AddSongs { paths } => {
            let files: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
            if let Some(missing) = files.iter().find(|f| !f.is_file()) {
                return Err(format!("No file {}.", missing.display()));
            }
            if e.add_songs(&files) == 0 {
                return Err("Songs cannot be added now.".into());
            }
        }
        Action::MakeShow { minutes } => {
            if e.show_mode {
                return Err("Leave show mode to make a show.".into());
            }
            let mut whole = e.project.soundtrack.clone();
            whole.length = None;
            let seconds = match minutes {
                Some(m) => m * 60.0,
                None if whole.is_empty() => 600.0,
                None => whole.seconds(),
            };
            e.make_show(seconds);
        }
        Action::ClearShow => {
            if !e.clear_show() {
                return Err("There is no made show to take out.".into());
            }
        }
        Action::Identify => {
            ask(e, Command::Identify)?;
        }
        Action::Overlay { projector, overlay } => {
            let o = match overlay.as_deref() {
                None | Some("off" | "") => None,
                Some(name) => Some(
                    Overlay::ALL
                        .into_iter()
                        .find(|o| {
                            o.label().eq_ignore_ascii_case(name)
                                || format!("{o:?}").eq_ignore_ascii_case(name)
                        })
                        .ok_or_else(|| format!("No overlay {name}."))?,
                ),
            };
            let output = projector_of(e, projector)?;
            ask(e, Command::SetOverlay { output, overlay: o })?;
        }
        Action::ShowPattern { projector, pattern } => {
            let (w, h) = e
                .project
                .output(projector)
                .map(|o| (o.width, o.height))
                .ok_or_else(|| format!("No projector {projector}."))?;
            if e.project.blackout && *pattern != Pattern::Clear {
                return Err(BLACKED_OUT_PATTERN.into());
            }
            e.exit_tool_stage();
            if !e.open_outputs.contains(projector) {
                e.open_outputs.push(projector.clone());
            }
            e.scan_pattern = match pattern {
                Pattern::Clear => None,
                p => Some((projector.clone(), Arc::new(pattern_frame(p, w, h)?))),
            };
        }
        Action::OpenWindow { projector } => {
            let output = projector_of(e, projector)?;
            ask(e, Command::OpenWindow { output })?;
        }
        Action::CloseWindow { projector } => {
            let output = projector_of(e, projector)?;
            ask(e, Command::CloseWindow { output })?;
        }
        Action::GoLive => {
            ask(e, Command::GoLive)?;
        }
        Action::LeaveLive => {
            ask(e, Command::LeaveLive)?;
        }
        Action::Undo => {
            ask(e, Command::Undo)?;
        }
        Action::Redo => {
            ask(e, Command::Redo)?;
        }
        Action::Wait { .. } => {}
        Action::Pace { pace } => {
            app.panels.lab.pace = *pace;
            app.panels.lab.upcoming = None;
            return Ok(Some(json!({ "pace": pace })));
        }
        Action::Camera {
            device,
            camera,
            hold,
            busy,
        } => {
            return rig::camera(app, device.as_deref(), camera.as_deref(), *hold, *busy, now)
                .map(Some);
        }
        Action::CameraRotation { degrees, mirror } => {
            return rig::rotate_camera(app, *degrees, *mirror, now).map(Some);
        }
        Action::Recording { on, name } => {
            use lumap_core::recording_consent::{RecordingAction, RecordingAsker};
            let action = if *on {
                RecordingAction::Start
            } else {
                RecordingAction::Stop
            };
            let now_s = e.sources.time();
            if let Err(reason) = e.ask_recording_as(RecordingAsker::Lab, action, now_s) {
                return Err(reason.to_string());
            }
            if *on {
                rig::name_recording(app, name.as_deref());
            }
        }
        Action::SaveMapping {
            name,
            note,
            include_scans,
        } => {
            let dir = crate::mappings::mappings_dir()
                .ok_or_else(|| "No config directory available for saved mappings.".to_string())?;
            let saved = crate::mappings::save_in(
                &dir,
                &app.editor.project,
                app.editor.path.as_deref(),
                name,
                note,
                *include_scans,
            )?;
            app.panels.refresh_mappings();
            return Ok(Some(json!({
                "slug": saved.slug,
                "name": saved.name,
                "path": saved.path.display().to_string(),
                "outputs": saved.outputs,
                "surfaces": saved.surfaces,
                "has_scan": saved.has_scan,
            })));
        }
        Action::ExportMapping {
            path,
            name,
            note,
            include_scans,
        } => {
            let label = if name.trim().is_empty() {
                app.editor.project.name.clone()
            } else {
                name.clone()
            };
            let saved = crate::mappings::export_to(
                &app.editor.project,
                app.editor.path.as_deref(),
                std::path::Path::new(path),
                &label,
                note,
                *include_scans,
            )?;
            return Ok(Some(json!({
                "name": saved.name,
                "path": saved.path.display().to_string(),
                "outputs": saved.outputs,
                "surfaces": saved.surfaces,
                "has_scan": saved.has_scan,
            })));
        }
        Action::ApplyMapping { spot } => {
            let p = PathBuf::from(spot);
            let target = if p.is_file() {
                p
            } else {
                let dir = crate::mappings::mappings_dir()
                    .ok_or_else(|| "No mappings folder.".to_string())?;
                crate::mappings::list_in(&dir)
                    .into_iter()
                    .find(|m| m.slug == *spot || m.name.eq_ignore_ascii_case(spot))
                    .map(|m| m.path)
                    .ok_or_else(|| format!("No saved mapping called {spot:?}."))?
            };
            let rep = app.editor.apply_mapping_file(&target)?;
            app.panels.home = false;
            return Ok(Some(json!({
                "outputs": rep.outputs,
                "surfaces": rep.surfaces,
                "preserved_sources": rep.preserved_sources,
                "assigned_default": rep.assigned_default,
                "scans": rep.scans,
            })));
        }
        Action::ImportMapping { path } => {
            let rep = app.editor.apply_mapping_file(std::path::Path::new(path))?;
            app.panels.home = false;
            return Ok(Some(json!({
                "outputs": rep.outputs,
                "surfaces": rep.surfaces,
                "preserved_sources": rep.preserved_sources,
                "assigned_default": rep.assigned_default,
                "scans": rep.scans,
            })));
        }
        Action::DeleteMapping { spot } => {
            let dir =
                crate::mappings::mappings_dir().ok_or_else(|| "No mappings folder.".to_string())?;
            crate::mappings::delete_in(&dir, spot)?;
            app.panels.refresh_mappings();
        }
        Action::Companion {
            enabled,
            name,
            avatar,
            x,
            y,
            surface,
            size,
            say,
            mood,
            card_title,
            card_body,
            clear_card,
            speak,
            follow_camera,
            add_dead_zone,
            remove_dead_zone,
            max_blur_px,
            auto_avoid_blur,
            auto_avoid_shadows,
            export_sdk,
            vision,
            allow_surfaces,
            block_surfaces,
            clear_surface_filters,
            allow_camera_view,
            allow_ai_vision_override,
            pause_during_show,
            idle_sleep_seconds,
            auto_avoid_clutter,
            adaptive_text_scale,
            allow_ambient_edits,
            ambient,
        } => {
            use lumap_core::companion::{
                CompanionCommand, CompanionMood, DeadZoneReason, FollowCameraMode,
            };
            if *allow_camera_view == Some(true) {
                return Err(
                    "The lab cannot turn on live camera access for the companion; a person must tick Allow AI to access live camera in lumap."
                        .into(),
                );
            }
            if let Some(on) = enabled {
                e.apply_companion_command(CompanionCommand::SetEnabled(*on));
            }
            if name.is_some()
                || follow_camera.is_some()
                || max_blur_px.is_some()
                || auto_avoid_blur.is_some()
                || auto_avoid_shadows.is_some()
                || allow_camera_view.is_some()
                || allow_ai_vision_override.is_some()
                || pause_during_show.is_some()
                || idle_sleep_seconds.is_some()
                || auto_avoid_clutter.is_some()
                || adaptive_text_scale.is_some()
                || allow_ambient_edits.is_some()
            {
                let fc = follow_camera
                    .as_deref()
                    .map(|s| {
                        FollowCameraMode::parse(s)
                            .ok_or_else(|| format!("Unknown follow_camera mode {s:?}."))
                    })
                    .transpose()?;
                e.companion_settings(|c| {
                    if let Some(n) = name {
                        c.name.clone_from(n);
                    }
                    if let Some(m) = fc {
                        c.follow_camera = m;
                    }
                    if let Some(b) = *max_blur_px {
                        c.max_blur_px = b;
                    }
                    if let Some(ab) = *auto_avoid_blur {
                        c.auto_avoid_blur = ab;
                    }
                    if let Some(asw) = *auto_avoid_shadows {
                        c.auto_avoid_shadows = asw;
                    }
                    if *allow_camera_view == Some(false) {
                        c.allow_camera_view = false;
                    }
                    if let Some(allow_ov) = *allow_ai_vision_override {
                        c.allow_ai_vision_override = allow_ov;
                    }
                    if let Some(pause) = *pause_during_show {
                        c.pause_during_show = pause;
                    }
                    if let Some(idle) = *idle_sleep_seconds {
                        c.idle_sleep_seconds = idle;
                    }
                    if let Some(clutter) = *auto_avoid_clutter {
                        c.auto_avoid_clutter = clutter;
                    }
                    if let Some(scale) = *adaptive_text_scale {
                        c.adaptive_text_scale = scale;
                    }
                    if let Some(allow) = *allow_ambient_edits {
                        c.allow_ambient_edits = allow;
                    }
                });
            }
            if let Some(req) = ambient {
                e.ambient_request(req, "Companion", true)
                    .map_err(|u| u.to_string())?;
            }
            if let Some(patch) = vision {
                e.apply_companion_command(CompanionCommand::SetVision(patch.clone()));
            }
            if allow_surfaces.is_some()
                || block_surfaces.is_some()
                || *clear_surface_filters == Some(true)
            {
                e.apply_companion_command(CompanionCommand::SetSurfacePolicy {
                    allow: allow_surfaces.clone(),
                    block: block_surfaces.clone(),
                    clear: *clear_surface_filters == Some(true),
                });
            }
            if let Some(path) = avatar {
                e.apply_companion_command(CompanionCommand::SetAvatar(path.clone()));
            }
            if let Some(z) = add_dead_zone {
                let reason = z
                    .reason
                    .as_deref()
                    .map(|r| {
                        DeadZoneReason::parse(r)
                            .ok_or_else(|| format!("Unknown dead zone reason {r:?}."))
                    })
                    .transpose()?
                    .unwrap_or(DeadZoneReason::UserBlocked);
                e.apply_companion_command(CompanionCommand::AddDeadZone {
                    label: z.label.clone(),
                    rect: z.rect,
                    reason,
                });
            }
            if let Some(id) = remove_dead_zone {
                e.apply_companion_command(CompanionCommand::RemoveDeadZone(id.clone()));
            }
            if (x.is_some() || y.is_some() || surface.is_some() || size.is_some())
                && !e.apply_companion_command(CompanionCommand::Move {
                    x: *x,
                    y: *y,
                    surface: surface.clone(),
                    size: *size,
                    instant: true,
                })
            {
                return Err("Companion move target is invalid or unknown surface.".into());
            }
            if let Some(text) = say {
                let parsed_mood = mood
                    .as_deref()
                    .map(|m| CompanionMood::parse(m).ok_or_else(|| format!("Unknown mood {m:?}.")))
                    .transpose()?;
                e.apply_companion_command(CompanionCommand::Say {
                    text: text.clone(),
                    mood: parsed_mood,
                    duration: None,
                    speak: *speak,
                });
            } else if let Some(m) = mood {
                let parsed =
                    CompanionMood::parse(m).ok_or_else(|| format!("Unknown mood {m:?}."))?;
                e.apply_companion_command(CompanionCommand::SetMood(parsed));
            }
            if *clear_card == Some(true) {
                e.apply_companion_command(CompanionCommand::Card {
                    title: String::new(),
                    body: String::new(),
                    bullets: Vec::new(),
                    progress: None,
                    clear: true,
                });
            } else if card_title.is_some() || card_body.is_some() {
                e.apply_companion_command(CompanionCommand::Card {
                    title: card_title.clone().unwrap_or_default(),
                    body: card_body.clone().unwrap_or_default(),
                    bullets: Vec::new(),
                    progress: None,
                    clear: false,
                });
            }
            if let Some(dir) = export_sdk {
                e.export_companion_sdk(std::path::Path::new(dir))
                    .map_err(|err| err.to_string())?;
            }
            return Ok(Some(e.companion_api_json()));
        }
        other => {
            if let Some(res) = super::editor_ops::run(app, other, now)? {
                ctx.request_repaint();
                return Ok(Some(res));
            }
        }
    }
    ctx.request_repaint();
    Ok(None)
}

/// `{"do": "select"}`: a projector, surface, piece of content or cue by id, or nothing. What
/// is named must exist: a wrong name is said, never taken as "select nothing".
fn select(e: &mut super::super::Editor, what: &str, id: Option<&str>) -> Result<(), String> {
    let named = || id.ok_or_else(|| format!("Selecting a {what} takes its id."));
    match what {
        "none" => e.selection = Selection::None,
        "projector" | "output" => {
            let id = named()?;
            e.project
                .output(id)
                .ok_or_else(|| format!("No projector {id}."))?;
            e.selection = Selection::Output(id.to_string());
        }
        "surface" => {
            let id = named()?;
            e.project
                .surface(id)
                .ok_or_else(|| format!("No surface {id}."))?;
            e.selection = Selection::Surface {
                id: id.to_string(),
                mask: None,
            };
        }
        "content" | "source" => {
            let id = named()?;
            e.project
                .source(id)
                .ok_or_else(|| format!("No content {id}."))?;
            e.selection = Selection::Source(id.to_string());
        }
        "cue" => {
            let id = named()?;
            let i = e
                .project
                .cues
                .iter()
                .position(|c| c.id == id)
                .ok_or_else(|| format!("No cue {id}."))?;
            // A cue is chosen in the cue list; what the inspector shows stays as it is.
            e.selected_cue = Some(i);
            return Ok(());
        }
        _ => {
            return Err(format!(
                "Select a projector, surface, source, cue or none, not {what}."
            ))
        }
    }
    e.extra_selected.clear();
    Ok(())
}

/// A full-screen test image for a projector.
pub(crate) fn pattern_frame(p: &Pattern, w: u32, h: u32) -> Result<Frame, String> {
    Ok(match p {
        Pattern::Solid { rgb } => Frame::solid(w, h, [rgb[0], rgb[1], rgb[2], 255]),
        Pattern::Grid => {
            let step = (w.min(h) / 12).max(8);
            Frame::from_fn(w, h, |x, y| {
                if x % step < 2 || y % step < 2 {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                }
            })
        }
        Pattern::Checker { size } => {
            let s = (*size).max(1);
            Frame::from_fn(w, h, |x, y| {
                if (x / s + y / s) % 2 == 0 {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                }
            })
        }
        Pattern::Png { path } => {
            let img = image::open(path).map_err(|e| e.to_string())?.into_rgba8();
            let img = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
            Frame {
                width: w,
                height: h,
                rgba: img.into_raw(),
            }
        }
        Pattern::Clear => Frame::solid(w, h, [0, 0, 0, 255]),
    })
}

/// Whether the last action run started an alignment check or a close-up that is still
/// running, so the list waits for it.
pub fn waiting(app: &LumapApp, done: &mut [Value]) -> bool {
    align_waiting(app, done) || closer_waiting(app, done)
}

/// Whether the last action run started a close-up that is still running. Once it has ended,
/// what it read takes the place of the `running` answer.
fn closer_waiting(app: &LumapApp, done: &mut [Value]) -> bool {
    let Some(last) = done.last_mut() else {
        return false;
    };
    let started = last.get("do").and_then(Value::as_str) == Some("scan_closer")
        && last.pointer("/result/running") == Some(&Value::Bool(true));
    if !started {
        return false;
    }
    let c = &app.live.closer;
    if c.busy() {
        return true;
    }
    let result = c.last.clone().unwrap_or(Value::Null);
    let ok = result.get("checked").and_then(Value::as_u64).unwrap_or(0) > 0;
    *last = if ok {
        json!({ "do": "scan_closer", "ok": true, "result": result })
    } else {
        let error = result
            .pointer("/places/0/error")
            .or_else(|| result.get("stopped"))
            .and_then(Value::as_str)
            .unwrap_or("Nothing was read.")
            .to_string();
        json!({ "do": "scan_closer", "ok": false, "error": error, "result": result })
    };
    false
}

/// Whether the last action run started an alignment check that is still running, so the list
/// waits for it. Once the check has ended, its answer takes the place of the `running` one.
fn align_waiting(app: &LumapApp, done: &mut [Value]) -> bool {
    let Some(last) = done.last_mut() else {
        return false;
    };
    let started = last.get("do").and_then(Value::as_str) == Some("align_check")
        && last.pointer("/result/running") == Some(&Value::Bool(true));
    if !started {
        return false;
    }
    let a = &app.live.align;
    if a.busy() {
        return true;
    }
    let mut result = a
        .report
        .as_ref()
        .map_or(Value::Null, super::super::scan::align::Report::to_json);
    if let Some(obj) = result.as_object_mut() {
        obj.insert("worst_by_round".into(), json!(a.history));
    }
    *last = match &a.error {
        Some(e) => json!({ "do": "align_check", "ok": false, "error": e, "result": result }),
        None if result.is_null() => {
            json!({ "do": "align_check", "ok": false, "error": "The check found nothing." })
        }
        None => json!({ "do": "align_check", "ok": true, "result": result }),
    };
    false
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_patterns_have_the_projector_size() {
        let g = pattern_frame(&Pattern::Grid, 64, 32).unwrap();
        assert_eq!((g.width, g.height), (64, 32));
        assert_eq!(&g.rgba[..4], &[255, 255, 255, 255]);
        let c = pattern_frame(&Pattern::Checker { size: 4 }, 8, 8).unwrap();
        assert_eq!(&c.rgba[16..20], &[0, 0, 0, 255]);
        let s = pattern_frame(&Pattern::Solid { rgb: [1, 2, 3] }, 2, 2).unwrap();
        assert_eq!(&s.rgba[..4], &[1, 2, 3, 255]);
        assert!(pattern_frame(
            &Pattern::Png {
                path: "missing.png".into()
            },
            2,
            2
        )
        .is_err());
        assert_eq!(pattern_frame(&Pattern::Clear, 2, 2).unwrap().rgba[0], 0);
    }

    #[test]
    fn lab_cannot_grant_companion_camera_view_but_may_turn_it_off() {
        let mut app = crate::editor::ui_tests::app(crate::editor::Editor::new(
            lumap_core::project::demo_project(),
            None,
        ));
        let ctx = egui::Context::default();
        let grant: Action =
            serde_json::from_value(json!({ "do": "companion", "allow_camera_view": true }))
                .unwrap();
        let res = run(&mut app, &ctx, &grant, Instant::now());
        assert_eq!(res["ok"], false, "{res}");
        assert!(!app.editor.project.companion.allow_camera_view);

        // Combined request must refuse before mutating `enabled` or any other field.
        assert!(!app.editor.project.companion.enabled);
        let combined: Action = serde_json::from_value(json!({
            "do": "companion",
            "enabled": true,
            "allow_camera_view": true
        }))
        .unwrap();
        let res = run(&mut app, &ctx, &combined, Instant::now());
        assert_eq!(res["ok"], false, "{res}");
        assert!(!app.editor.project.companion.allow_camera_view);
        assert!(
            !app.editor.project.companion.enabled,
            "refused request must not enable companion"
        );

        // Revoking via the lab stays permitted.
        app.editor
            .companion_settings(|c| c.allow_camera_view = true);
        let revoke: Action =
            serde_json::from_value(json!({ "do": "companion", "allow_camera_view": false }))
                .unwrap();
        let res = run(&mut app, &ctx, &revoke, Instant::now());
        assert_eq!(res["ok"], true, "{res}");
        assert!(!app.editor.project.companion.allow_camera_view);
    }
}
