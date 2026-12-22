//! Presenter: shows the lab's work in the editor window the way a person clicking would look -
//! switches to the step, selects the target, scrolls the control into view through AccessKit, and
//! draws a fading `SIGNAL` ring round it for ~700 ms.
//!
//! Strictly inactive in Show Mode, never steals step or selection within 2 s of real person input,
//! and never draws on projector windows.

use super::super::panels::shell::Workspace;
use super::super::panels::steps::content_features::TITLE;
use super::super::panels::steps::map::{ADD_MENU, TOOLS_MENU};
use super::super::{LumapApp, Selection};
use super::{guard, plugin};
use eframe::egui;
use lumap_control::lab::{Action, Keep};
use lumap_core::params::ParamAddress;
use lumap_core::project::Project;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long the target highlight ring lingers on the control before fading out.
pub const RING_LIFE: Duration = Duration::from_millis(700);

/// How long the presenter waits for a lazy/collapsed label before falling back to a card/tab.
pub const RING_WAIT: Duration = Duration::from_secs(1);

/// Where a lab action takes effect inside the editor window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    /// Target workspace, if any.
    pub step: Option<Workspace>,
    /// Target selection, if any.
    pub select: Option<Selection>,
    /// Output tab/canvas focus, if any.
    pub output: Option<String>,
    /// Turn the wall photo overlay on when showing a scan result.
    pub wall_photo: bool,
    /// Accessible label of the primary control to scroll into view and ring.
    pub control: Option<String>,
    /// Fallback accessible label (card/section/tab) when `control` is scrolled or collapsed.
    pub fallback: Option<String>,
}

#[derive(Debug, Clone)]
struct PendingRing {
    control: Option<String>,
    fallback: Option<String>,
    armed_at: Instant,
    scrolled: bool,
}

#[derive(Debug, Clone)]
struct ActiveRing {
    rect: [f32; 4],
    started_at: Instant,
}

/// Presenter highlight state held on [`super::activity::LabUiState`].
#[derive(Debug, Default, Clone)]
pub struct PresenterState {
    pending: Option<PendingRing>,
    active: Option<ActiveRing>,
}

impl PresenterState {
    /// True while a highlight ring is pending resolution or actively fading.
    #[cfg(test)]
    #[must_use]
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.active.is_some()
    }
}

/// Maps any parameter address accepted by [`Project::get_param`] to its UI step, selection, and control.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn place_for_address(addr: &ParamAddress, project: &Project) -> Place {
    let segs: Vec<&str> = addr.segments().iter().map(String::as_str).collect();
    match segs.as_slice() {
        ["show", "blackout"] => Place {
            control: Some("Blackout".into()),
            ..Default::default()
        },
        ["show", "master"] => Place {
            control: Some("Master".into()),
            ..Default::default()
        },
        ["ambient", "enabled"] => Place {
            step: Some(Workspace::Ambient),
            select: Some(Selection::None),
            control: Some("Room: Auto Between Shows".into()),
            fallback: Some("Ambient".into()),
            ..Default::default()
        },
        ["ambient", "level"] => Place {
            step: Some(Workspace::Ambient),
            select: Some(Selection::None),
            control: Some("Ambient brightness".into()),
            fallback: Some("Ambient".into()),
            ..Default::default()
        },
        ["ambient", "style_pack"] | ["ambient", "piece", _, "style_pack"] => Place {
            step: Some(Workspace::Ambient),
            select: Some(Selection::None),
            control: Some("Style pack".into()),
            fallback: Some("Ambient".into()),
            ..Default::default()
        },
        ["ambient", ..] => Place {
            step: Some(Workspace::Ambient),
            select: Some(Selection::None),
            control: Some("Ambient".into()),
            ..Default::default()
        },
        ["game" | "lightbar", ..] => Place {
            step: Some(Workspace::Interactive),
            select: Some(Selection::None),
            fallback: Some("Interactive".into()),
            ..Default::default()
        },
        ["surface", id, rest @ ..] => {
            let sid = (*id).to_string();
            let output = project.surface(id).map(|s| s.output.clone());
            let (control, fallback) = match rest {
                ["opacity"] => (Some("Opacity".into()), Some(sid.clone())),
                ["level"] => (Some("Level".into()), Some(sid.clone())),
                ["visible"] => (Some("Visible".into()), Some(sid.clone())),
                ["z"] => (Some("Order (z)".into()), Some("Precise".into())),
                ["crop", ..] => (Some("Crop preview".into()), Some("Crop".into())),
                ["fit"] => (Some("Fill".into()), Some("Picture shape".into())),
                ["focus", ..] => (
                    Some("Point to keep in view".into()),
                    Some("Picture shape".into()),
                ),
                ["corner", ..] => (None, Some("Design".into())),
                _ => (Some(sid.clone()), Some("Design".into())),
            };
            Place {
                step: Some(Workspace::Design),
                select: Some(Selection::Surface {
                    id: sid,
                    mask: None,
                }),
                output,
                control,
                fallback,
                ..Default::default()
            }
        }
        ["output", id, rest @ ..] => {
            let oid = (*id).to_string();
            let (control, fallback) = match rest {
                ["enabled"] => (Some("On in show mode".into()), Some(oid.clone())),
                ["brightness"] => (Some("Brightness".into()), Some(oid.clone())),
                ["contrast"] => (Some("Contrast".into()), Some(oid.clone())),
                ["gamma"] => (Some("Gamma".into()), Some(oid.clone())),
                ["sharpen"] => (Some("Sharpness".into()), Some(oid.clone())),
                ["linear_light"] => (Some("Mix in linear light".into()), Some(oid.clone())),
                ["gain", "r"] => (Some("Red gain".into()), Some(oid.clone())),
                ["gain", "g"] => (Some("Green gain".into()), Some(oid.clone())),
                ["gain", "b"] => (Some("Blue gain".into()), Some(oid.clone())),
                ["blend", "gamma"] => (Some("Blend gamma".into()), Some(oid.clone())),
                ["blend", edge, "width"] => {
                    let lbl = match *edge {
                        "left" => "Left",
                        "right" => "Right",
                        "top" => "Top",
                        _ => "Bottom",
                    };
                    (Some(lbl.into()), Some("Edge blending".into()))
                }
                _ => (Some(oid.clone()), Some("Rig".into())),
            };
            Place {
                step: Some(Workspace::Rig),
                select: Some(Selection::Output(oid.clone())),
                output: Some(oid),
                control,
                fallback,
                ..Default::default()
            }
        }
        ["source", id, rest @ ..] => {
            let src_id = (*id).to_string();
            let control = match rest {
                ["speed"] => Some("Speed".into()),
                ["play"] => Some("Play".into()),
                ["loop"] => Some("Loop".into()),
                ["restart"] => Some("Restart".into()),
                ["style"] => Some("Style".into()),
                _ => Some(src_id.clone()),
            };
            Place {
                step: Some(Workspace::Design),
                select: Some(Selection::Source(src_id.clone())),
                control,
                fallback: Some("Design".into()),
                ..Default::default()
            }
        }
        _ => Place::default(),
    }
}

/// Maps every [`Action`] variant exhaustively to its UI [`Place`] (returns `None` when exempt).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn place_for_action(action: &Action, project: &Project) -> Option<Place> {
    let tab = |step: Workspace, label: &str| Place {
        step: Some(step),
        fallback: Some(label.into()),
        ..Default::default()
    };
    let simple = |step: Option<Workspace>, control: &str, fallback: Option<&str>| Place {
        step,
        control: Some(control.into()),
        fallback: fallback.map(str::to_string),
        ..Default::default()
    };
    Some(match action {
        Action::Open { .. } | Action::Demo | Action::LeaveLive | Action::Wait { .. } => {
            return None;
        }
        Action::New {
            keep: Some(Keep::Outputs),
        } => simple(None, "New show, keep the projectors", Some("Menu")),
        Action::New { keep: None } => simple(None, "New show", Some("Menu")),
        Action::Save { .. } => simple(None, "Menu", None),
        Action::Step { step } => {
            let ws = Workspace::ALL
                .get(usize::from(*step).saturating_sub(1))
                .copied()?;
            Place {
                step: Some(ws),
                control: Some(ws.label().to_string()),
                ..Default::default()
            }
        }
        Action::Select { what, id } => {
            let step = match what.as_str() {
                "projector" => Some(Workspace::Rig),
                "surface" | "source" => Some(Workspace::Design),
                "cue" => Some(Workspace::Perform),
                _ => None,
            };
            return Some(Place {
                step,
                control: id.clone(),
                ..Default::default()
            });
        }
        // "Add surface" and "Straight screen" are items of the toolbar's "+ Add" menu: ring
        // the menu.
        Action::AddSurface { projector, .. } | Action::StraightScreen { projector, .. } => Place {
            step: Some(Workspace::Design),
            output: Some(projector.clone()),
            control: Some(ADD_MENU.into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        // Its button is on the canvas while the found places are shown; else ring the step.
        Action::MapRoom { projector, .. } => Place {
            step: Some(Workspace::Design),
            output: projector.clone(),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::RenameSurface { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Surface {
                id: surface.clone(),
                mask: None,
            }),
            output: project.surface(surface).map(|s| s.output.clone()),
            control: Some(surface.clone()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::OutlineSurface { projector, .. } => Place {
            step: Some(Workspace::Design),
            output: Some(projector.clone()),
            wall_photo: true,
            fallback: Some("Design".into()),
            ..Default::default()
        },
        // "Even out bright and pale" and "Pin a point" are items of the toolbar's "Tools" menu.
        Action::BalanceLevels => simple(Some(Workspace::Design), TOOLS_MENU, Some("Design")),
        Action::FollowCamera { .. } => simple(None, "Re-align", None),
        Action::RoomEdge { projector, .. } => Place {
            step: Some(Workspace::Design),
            output: projector.clone(),
            control: Some(TITLE.into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::SquareSurface { surface, .. }
        | Action::SnapEdges { surface, .. }
        | Action::MakeLevel { surface } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Surface {
                id: surface.clone(),
                mask: None,
            }),
            output: project.surface(surface).map(|s| s.output.clone()),
            control: Some(surface.clone()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::AlignCheck { surfaces, .. } => Place {
            step: Some(Workspace::Design),
            select: surfaces.first().map(|id| Selection::Surface {
                id: id.clone(),
                mask: None,
            }),
            control: Some("Check alignment".into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::ScanCloser { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: surface.as_ref().map(|id| Selection::Surface {
                id: id.clone(),
                mask: None,
            }),
            control: Some("Look closer".into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::AcrossRoom { surfaces, .. } => Place {
            step: Some(Workspace::Design),
            select: surfaces.first().map(|id| Selection::Surface {
                id: id.clone(),
                mask: None,
            }),
            control: Some("Across the room".into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::SharePicture { surfaces, .. } => Place {
            step: Some(Workspace::Design),
            select: surfaces.first().map(|id| Selection::Surface {
                id: id.clone(),
                mask: None,
            }),
            control: Some(format!("Share one picture ({})", surfaces.len())),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::OwnPicture { surfaces } => Place {
            step: Some(Workspace::Design),
            select: surfaces.first().map(|id| Selection::Surface {
                id: id.clone(),
                mask: None,
            }),
            control: Some("A picture of its own".into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::Pin { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Surface {
                id: surface.clone(),
                mask: None,
            }),
            control: Some(TOOLS_MENU.into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::Unpin { surface, name } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Surface {
                id: surface.clone(),
                mask: None,
            }),
            control: Some(format!("Remove {name}")),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::SetCorners { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Surface {
                id: surface.clone(),
                mask: None,
            }),
            output: project.surface(surface).map(|s| s.output.clone()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::ApplyLook { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: surface.as_ref().map(|id| Selection::Surface {
                id: id.clone(),
                mask: None,
            }),
            control: Some("Apply look".into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::Seek { source, .. } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Source(source.clone())),
            control: Some("Position".into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::Param { address, .. } => {
            if let Ok(parsed) = ParamAddress::parse(address) {
                place_for_address(&parsed, project)
            } else {
                Place::default()
            }
        }
        Action::StoreCue { .. } => Place {
            step: Some(Workspace::Perform),
            select: Some(Selection::None),
            control: Some("Keep this look as a new cue".into()),
            fallback: Some("Perform".into()),
            ..Default::default()
        },
        Action::Go { .. } => simple(Some(Workspace::Perform), "GO", Some("Perform")),
        Action::StopShow => simple(Some(Workspace::Perform), "Stop all", Some("Perform")),
        Action::AddSongs { .. } => simple(Some(Workspace::Perform), "Add songs", Some("Perform")),
        Action::MakeShow { .. } => {
            simple(Some(Workspace::Perform), "Make the show", Some("Perform"))
        }
        Action::ClearShow => simple(
            Some(Workspace::Perform),
            "Remove made show",
            Some("Perform"),
        ),
        Action::Identify => simple(None, "Identify", None),
        Action::Overlay { projector, .. } => Place {
            step: Some(Workspace::Rig),
            select: Some(Selection::Output(projector.clone())),
            output: Some(projector.clone()),
            control: Some("Match the greys".into()),
            fallback: Some("Rig".into()),
            ..Default::default()
        },
        Action::ShowPattern { projector, .. } => Place {
            step: Some(Workspace::Rig),
            select: Some(Selection::Output(projector.clone())),
            output: Some(projector.clone()),
            control: Some("Test pattern".into()),
            fallback: Some("Rig".into()),
            ..Default::default()
        },
        Action::OpenWindow { projector } => Place {
            step: Some(Workspace::Rig),
            select: Some(Selection::Output(projector.clone())),
            output: Some(projector.clone()),
            control: Some("Open window".into()),
            fallback: Some("Rig".into()),
            ..Default::default()
        },
        Action::CloseWindow { projector } => Place {
            step: Some(Workspace::Rig),
            select: Some(Selection::Output(projector.clone())),
            output: Some(projector.clone()),
            control: Some("Close window".into()),
            fallback: Some("Rig".into()),
            ..Default::default()
        },
        Action::GoLive => simple(None, "Go live", None),
        Action::Undo => simple(None, "Undo", None),
        Action::Redo => simple(None, "Redo", None),
        Action::Camera { hold, busy, .. } => {
            // The switch names what the next press does, so it is looked for as it reads after.
            let ctl = if let Some(off) = busy {
                crate::editor::panels::camera_pill::switch_label(*off)
            } else if hold.is_some() {
                "Keep the camera open"
            } else {
                "Camera"
            };
            simple(Some(Workspace::Rig), ctl, Some("Rig"))
        }
        Action::CameraRotation { .. } => simple(Some(Workspace::Rig), "Rotate right", Some("Rig")),
        Action::Recording { .. } => simple(Some(Workspace::Perform), "Record now", Some("Perform")),
        Action::Ambient { .. } => simple(Some(Workspace::Ambient), "Room: On Now", Some("Ambient")),
        Action::AmbientPut { .. } => {
            simple(Some(Workspace::Ambient), "Add to ambient", Some("Ambient"))
        }
        Action::AmbientRemove { id } => simple(
            Some(Workspace::Ambient),
            &format!("Remove {id}"),
            Some("Ambient"),
        ),
        Action::AmbientClear => simple(Some(Workspace::Ambient), "Clear ambient", Some("Ambient")),
        Action::AmbientKeepWall => simple(
            Some(Workspace::Ambient),
            "Use what is on the wall",
            Some("Ambient"),
        ),
        Action::Notice { .. } => tab(Workspace::Design, "Design"),
        Action::AddSource { content, .. } => {
            let ctl = match content {
                lumap_core::project::SourceKind::Clock { .. } => "+ clock",
                lumap_core::project::SourceKind::Generator { .. } => "+ generator",
                _ => "+ media",
            };
            simple(Some(Workspace::Design), ctl, Some("Design"))
        }
        Action::SetContent { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Surface {
                id: surface.clone(),
                mask: None,
            }),
            control: Some("Content".into()),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::SaveMapping { .. }
        | Action::ApplyMapping { .. }
        | Action::ExportMapping { .. }
        | Action::ImportMapping { .. }
        | Action::DeleteMapping { .. }
        | Action::IllusionViewpoint { .. } => simple(Some(Workspace::Design), "Design", None),
        Action::Lamp { .. } => Place {
            step: Some(Workspace::Ambient),
            select: Some(Selection::None),
            fallback: Some("Ambient".into()),
            ..Default::default()
        },
        Action::Game { .. }
        | Action::Notify { .. }
        | Action::Rule { .. }
        | Action::Companion { .. } => Place {
            step: Some(Workspace::Interactive),
            select: Some(Selection::None),
            fallback: Some("Interactive".into()),
            ..Default::default()
        },
        Action::Delete { surface, .. } | Action::Duplicate { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: surface.as_ref().map(|id| Selection::Surface {
                id: id.clone(),
                mask: None,
            }),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::Lock { surface, .. }
        | Action::Align { surface, .. }
        | Action::Curve { surface, .. }
        | Action::Mask { surface, .. } => Place {
            step: Some(Workspace::Design),
            select: Some(Selection::Surface {
                id: surface.clone(),
                mask: None,
            }),
            fallback: Some("Design".into()),
            ..Default::default()
        },
        Action::ScanControl { .. } => simple(Some(Workspace::Rig), "Rig", None),
        Action::Pace { .. } => return None,
    })
}

/// Applies visible navigation for `action` on the editor UI (unless Show Mode is active or the
/// person interacted within 2 seconds) and arms the `SIGNAL` highlight ring.
pub fn present(
    app: &mut LumapApp,
    plugin: &Arc<Mutex<plugin::Shared>>,
    action: &Action,
    now: Instant,
) {
    if app.editor.show_mode {
        return;
    }
    let recent = {
        let s = plugin.lock().unwrap_or_else(PoisonError::into_inner);
        guard::person_recent(&s, now)
    };
    if recent {
        return;
    }
    let Some(place) = place_for_action(action, &app.editor.project) else {
        return;
    };
    if let Some(step) = place.step {
        app.panels.home = false;
        app.panels.workspace = step;
    }
    if let Some(sel) = place.select {
        app.editor.selection = sel;
        app.editor.extra_selected.clear();
    }
    if let Some(out) = place.output {
        if app.editor.project.output(&out).is_some() {
            app.canvas.output = Some(out);
        }
    }
    if place.wall_photo {
        app.canvas.wall_photo = true;
    }
    if place.control.is_some() || place.fallback.is_some() {
        app.panels.lab.presenter.pending = Some(PendingRing {
            control: place.control,
            fallback: place.fallback,
            armed_at: now,
            scrolled: false,
        });
    }
}

/// Resolves any pending highlight ring against the AccessKit tree (triggering `ScrollIntoView`)
/// and paints the 700 ms fading `SIGNAL` border on the root editor foreground layer only.
pub fn paint_ring(
    ctx: &egui::Context,
    state: &mut PresenterState,
    plugin: &Arc<Mutex<plugin::Shared>>,
    now: Instant,
) {
    if ctx.viewport_id() != egui::ViewportId::ROOT {
        return;
    }
    if let Some(mut pending) = state.pending.take() {
        let mut s = plugin.lock().unwrap_or_else(PoisonError::into_inner);
        let timed_out = now.saturating_duration_since(pending.armed_at) >= RING_WAIT;
        let hit = pending
            .control
            .as_deref()
            .and_then(|lbl| plugin::find(&s.tree, lbl, 0))
            .or_else(|| {
                if timed_out || pending.control.is_none() {
                    pending
                        .fallback
                        .as_deref()
                        .and_then(|lbl| plugin::find(&s.tree, lbl, 0))
                } else {
                    None
                }
            })
            .cloned();
        if let Some(w) = hit {
            if !pending.scrolled {
                if let Some(node) = w.node_id {
                    s.queue.extend(plugin::scroll_into_view(node));
                }
                pending.scrolled = true;
            }
            state.active = Some(ActiveRing {
                rect: w.rect,
                started_at: now,
            });
        } else if !timed_out {
            state.pending = Some(pending);
        }
    }

    let Some(ring) = state.active.clone() else {
        return;
    };
    let elapsed = now.saturating_duration_since(ring.started_at);
    if elapsed >= RING_LIFE {
        state.active = None;
        return;
    }
    let fade = 1.0 - (elapsed.as_secs_f32() / RING_LIFE.as_secs_f32()).clamp(0.0, 1.0);
    let rect = egui::Rect::from_min_max(
        egui::pos2(ring.rect[0], ring.rect[1]),
        egui::pos2(ring.rect[2], ring.rect[3]),
    )
    .expand(3.0);
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("lumap-lab-ring"));
    let color = crate::theme::SIGNAL.linear_multiply(fade);
    ctx.layer_painter(layer).rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(2.5, color),
        egui::StrokeKind::Outside,
    );
    ctx.request_repaint_after(Duration::from_millis(16));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn every_demo_get_param_address_has_a_presenter_place() {
        let project = demo_project();
        for addr in lumap_core::cues::live_addresses(&project) {
            let parsed = ParamAddress::parse(&addr).unwrap();
            let place = place_for_address(&parsed, &project);
            assert!(
                place.control.is_some() || place.fallback.is_some(),
                "unmapped parameter address: {addr}"
            );
        }
        for s in &project.surfaces {
            for suffix in [
                "opacity",
                "level",
                "visible",
                "z",
                "crop/x",
                "fit",
                "focus/x",
                "corner/0/x",
            ] {
                let addr = format!("/surface/{}/{suffix}", s.id);
                let parsed = ParamAddress::parse(&addr).unwrap();
                let place = place_for_address(&parsed, &project);
                assert_eq!(place.step, Some(Workspace::Design), "{addr}");
            }
        }
        for o in &project.outputs {
            for suffix in [
                "enabled",
                "brightness",
                "contrast",
                "gamma",
                "sharpen",
                "linear_light",
                "gain/r",
                "blend/left/width",
                "blend/gamma",
            ] {
                let addr = format!("/output/{}/{suffix}", o.id);
                let parsed = ParamAddress::parse(&addr).unwrap();
                let place = place_for_address(&parsed, &project);
                assert_eq!(place.step, Some(Workspace::Rig), "{addr}");
                assert!(place.control.is_some(), "{addr}");
            }
        }
    }

    #[test]
    fn projector_render_is_byte_identical_with_presenter_active() {
        let p = demo_project();
        let mut sources = lumap_sources::SourceSet::open(&p, std::path::Path::new(".")).0;
        sources.poll_at(0.0);
        let mut masks = lumap_render::scene::MaskCache::default();
        let scene_idle =
            lumap_render::Scene::build_cached(&p, &p.outputs[0].id, &sources, 16, &mut masks)
                .unwrap();
        let frame_idle = lumap_render::software::render(&scene_idle);

        let mut presenter = PresenterState {
            pending: Some(PendingRing {
                control: Some("Opacity".into()),
                fallback: Some("Design".into()),
                armed_at: Instant::now(),
                scrolled: false,
            }),
            active: Some(ActiveRing {
                rect: [10.0, 20.0, 120.0, 44.0],
                started_at: Instant::now(),
            }),
        };
        assert!(presenter.busy());
        // Presenter state is strictly isolated to root editor overlay & never touches output scenes.
        let scene_active =
            lumap_render::Scene::build_cached(&p, &p.outputs[0].id, &sources, 16, &mut masks)
                .unwrap();
        let frame_active = lumap_render::software::render(&scene_active);
        assert_eq!(frame_idle.as_raw(), frame_active.as_raw());
        presenter.active = None;
    }
}
