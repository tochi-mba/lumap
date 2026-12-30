//! Creating a new surface when a Library tile is dropped onto empty canvas (in one undo step).

use super::surface_outline;
use crate::editor::canvas_menu::corners_around;
use crate::editor::handles::Mapping;
use crate::editor::panels::steps::content::Tile;
use crate::editor::panels::steps::room;
use crate::editor::{Editor, Selection};
use eframe::egui::{self, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::illusion::IllusionConfig;
use lumap_core::lamps::{LightSettings, LightShape};
use lumap_core::looks::LOOKS;
use lumap_core::pet::PetConfig;
use lumap_core::project::{
    BlendMode, Brush, Crop, Fit, GeneratorKind, Project, Source, SourceKind, Surface,
};
use lumap_core::warp::{Quad, WarpKind};
use lumap_sources::borrow_colour_src::{is_borrow_colour_source, mark_borrow_colour_source};
use lumap_sources::last_light_src::mark_last_light_source;
use std::sync::Arc;

/// Full-frame quad corners used when a tile creates a surface without a specific drop point.
pub const FULL_FRAME: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// Label shown on the empty-canvas drop preview.
pub const DROP_CAPTION: &str = "Drop to make a surface here";

/// Label shown when a surface-attachment tile hovers over empty canvas.
const NEEDS_SURFACE_CAPTION: &str = "Drop onto an existing surface";

/// True when `tile` attaches to an existing surface and cannot create a standalone surface on
/// empty canvas.
fn needs_existing_surface(tile: &Tile) -> bool {
    matches!(tile, Tile::HiddenStrip | Tile::SnowDome)
}

/// Clamps a quad around `at` inside normalized projector space `[0.0, 1.0]`.
#[must_use]
pub fn clamped_corners(at: Vec2) -> [[f64; 2]; 4] {
    corners_around(at).map(|[x, y]| [x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)])
}

/// Draws the empty-canvas drop preview and creates a surface with the dropped tile on release.
pub(super) fn drop_on_empty_canvas(
    ctx: &egui::Context,
    editor: &mut Editor,
    out: &str,
    rect: egui::Rect,
    p: Vec2,
) {
    let corners = clamped_corners(p);
    let warp = WarpKind::Quad(Quad {
        corners: corners.map(|[x, y]| Vec2::new(x, y)),
    });
    let map = Mapping { rect };
    let outline = surface_outline(&map, &warp);
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("lumap-drop-target"),
        ))
        .with_clip_rect(rect);
    painter.add(egui::Shape::closed_line(
        outline.clone(),
        Stroke::new(6.0, egui::Color32::from_black_alpha(190)),
    ));
    painter.add(egui::Shape::closed_line(
        outline,
        Stroke::new(3.0, crate::theme::SIGNAL),
    ));
    let center = map.to_screen(Vec2::new(
        (corners[0][0] + corners[2][0]) * 0.5,
        (corners[0][1] + corners[2][1]) * 0.5,
    ));
    let caption = if egui::DragAndDrop::payload::<Tile>(ctx)
        .as_deref()
        .is_some_and(needs_existing_surface)
    {
        NEEDS_SURFACE_CAPTION
    } else {
        DROP_CAPTION
    };
    crate::editor::ghost_overlay::Destination::caption(&painter, center, caption);

    if ctx.input(|i| i.pointer.any_released()) {
        if let Some(tile) = egui::DragAndDrop::take_payload::<Tile>(ctx) {
            apply_tile_on_new_surface(editor, out, corners, &Arc::unwrap_or_clone(tile));
        }
    }
}

/// Draws the empty-room drop preview and creates a full-frame surface on release.
pub(super) fn drop_on_empty_room(
    ctx: &egui::Context,
    editor: &mut Editor,
    out: &str,
    pos: egui::Pos2,
) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("lumap-drop-target"),
    ));
    painter.circle_stroke(pos, 16.0, Stroke::new(3.0, crate::theme::SIGNAL));
    let caption = if egui::DragAndDrop::payload::<Tile>(ctx)
        .as_deref()
        .is_some_and(needs_existing_surface)
    {
        NEEDS_SURFACE_CAPTION
    } else {
        DROP_CAPTION
    };
    crate::editor::ghost_overlay::Destination::caption(
        &painter,
        pos + egui::vec2(0.0, -28.0),
        caption,
    );
    if ctx.input(|i| i.pointer.any_released()) {
        if let Some(tile) = egui::DragAndDrop::take_payload::<Tile>(ctx) {
            apply_tile_on_new_surface(editor, out, FULL_FRAME, &Arc::unwrap_or_clone(tile));
        }
    }
}

/// Builds the [`SourceKind`] for a tile being placed on surface `sid` of projector `out`.
fn source_kind_for_output(
    project: &Project,
    tile: &Tile,
    sid: &str,
    out: &str,
) -> Option<SourceKind> {
    Some(match tile {
        Tile::Widget(preset) => preset.source_kind(project, sid),
        Tile::Pattern(pattern) => SourceKind::TestPattern { pattern: *pattern },
        Tile::LastLight => SourceKind::Solid {
            color: [1.0, 0.85, 0.65, 1.0],
        },
        Tile::BorrowColour => SourceKind::Solid {
            color: lumap_core::borrow_colour::read_borrow_colour_state(project)
                .primary_rgba()
                .unwrap_or([0.0, 0.0, 0.0, 1.0]),
        },
        Tile::Room(effect) => room::effect_kind(out, *effect),
        Tile::Paint(input) => SourceKind::Paint {
            projector: out.to_string(),
            input: *input,
            brush: Brush::Neon,
            color: [0.84, 1.0, 0.25, 1.0],
            size: 12.0,
            fade_seconds: 0.0,
        },
        Tile::Pet => SourceKind::Pet(PetConfig::default()),
        Tile::Illusion(shape) => SourceKind::Illusion(IllusionConfig {
            shape: *shape,
            viewpoint: project
                .viewpoints
                .first()
                .map(|v| v.id.clone())
                .unwrap_or_default(),
            ..IllusionConfig::default()
        }),
        Tile::Camera => SourceKind::Camera {
            device: String::new(),
        },
        Tile::Look(_)
        | Tile::Source(_)
        | Tile::Light(_)
        | Tile::Screen
        | Tile::BringToLife(_)
        | Tile::HiddenStrip
        | Tile::SnowDome
        | Tile::FineGridFromScan
        | Tile::Card(_)
        | Tile::White
        | Tile::SolidLight(_) => return None,
    })
}

fn push_new_surface(p: &mut Project, out: &str, corners: [[f64; 2]; 4], source: String) -> String {
    let id = p.fresh_id("surface");
    let z = p.next_z_for_output(out);
    p.surfaces.push(Surface {
        id: id.clone(),
        output: out.to_string(),
        source,
        z,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: BlendMode::Normal,
        crop: Crop::default(),
        fit: Fit::default(),
        warp: WarpKind::Quad(Quad {
            corners: corners.map(|[x, y]| Vec2::new(x, y)),
        }),
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    });
    p.normalize_surface_order(out);
    id
}

fn attach_tile_source(p: &mut Project, sid: &str, out: &str, tile: &Tile) -> (bool, String) {
    match tile {
        Tile::Look(i) => {
            if let Some(look) = LOOKS.get(*i).copied() {
                let existed = p.source(&look.source_id()).is_some();
                if look.kind == GeneratorKind::SomebodysInThere {
                    lumap_core::behind_door::place_with(
                        &look,
                        p,
                        sid,
                        &lumap_core::behind_door::in_picture,
                    );
                } else {
                    look.apply(p, sid);
                }
                return (!existed, look.name.to_string());
            }
            (false, String::new())
        }
        Tile::Source(id) => {
            if p.source(id).is_some() {
                p.put_on(sid, id);
            }
            (false, id.clone())
        }
        Tile::Light(shape) => {
            let (added, id) = ensure_light_source(p, *shape);
            p.put_on(sid, &id);
            (added, shape.label().to_string())
        }
        Tile::Screen | Tile::BringToLife(_) => (false, sid.to_string()),
        Tile::HiddenStrip | Tile::SnowDome => (false, String::new()),
        other => {
            let Some(kind) = source_kind_for_output(p, other, sid, out) else {
                return (false, String::new());
            };
            let fixed = match other {
                Tile::LastLight => Some("last-light"),
                Tile::BorrowColour => Some("borrow-colour"),
                _ => None,
            };
            let existing = p
                .sources
                .iter()
                .find(|s| match other {
                    Tile::BorrowColour => is_borrow_colour_source(p, &s.id),
                    _ => s.kind == kind && fixed.is_none_or(|st| s.id == st),
                })
                .map(|s| s.id.clone());
            let mut added = false;
            let id = existing.unwrap_or_else(|| {
                let fresh = p.fresh_id(fixed.unwrap_or_else(|| kind.label()));
                p.sources.push(Source {
                    id: fresh.clone(),
                    kind,
                });
                added = true;
                fresh
            });
            match other {
                Tile::LastLight => mark_last_light_source(p, &id),
                Tile::BorrowColour => {
                    mark_borrow_colour_source(p, &id);
                    lumap_core::borrow_colour::write_borrow_colour_state(
                        p,
                        &lumap_core::borrow_colour::read_borrow_colour_state(p),
                    );
                }
                _ => {}
            }
            p.put_on(sid, &id);
            (added, id)
        }
    }
}

fn ensure_light_source(p: &mut Project, shape: LightShape) -> (bool, String) {
    if let Some(existing) = p.sources.iter().find(|s| {
        lumap_core::lamps::light_of(p, &s.id).is_some_and(|l| l.shape == shape)
            && !lumap_core::lamps::light_in_use(p, &s.id)
    }) {
        return (false, existing.id.clone());
    }
    let id = p.fresh_id(shape.slug());
    p.sources.push(Source {
        id: id.clone(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    LightSettings::new(shape).write(p, &id);
    (true, id)
}

/// Creates a new surface on `out` with `corners` and puts `tile` onto it in one undo step.
pub(in crate::editor) fn apply_tile_on_new_surface(
    editor: &mut Editor,
    out: &str,
    corners: [[f64; 2]; 4],
    tile: &Tile,
) -> Option<String> {
    if editor.project.output(out).is_none() || editor.show_mode {
        return None;
    }
    match tile {
        Tile::HiddenStrip => {
            editor.problem(
                "Hidden Strip Lights needs a surface first: drag it onto a surface instead.",
            );
            return None;
        }
        Tile::SnowDome => {
            editor.problem(
                "Dome over Your Mug needs a surface first: drag it onto a surface instead.",
            );
            return None;
        }
        _ => {}
    }
    if matches!(tile, Tile::Look(i) if LOOKS.get(*i).is_none()) {
        return None;
    }
    if let Tile::Source(id) = tile {
        editor.project.source(id)?;
    }
    let mut created_id: Option<String> = None;
    let mut added = false;
    let mut what = String::new();
    let ok = editor.edit_named("Put content on new surface", |p| {
        let placeholder = match tile {
            Tile::Source(id) => id.clone(),
            _ => p.sources.first().map(|s| s.id.clone()).unwrap_or_default(),
        };
        let sid = push_new_surface(p, out, corners, placeholder);
        let (did_add, label) = attach_tile_source(p, &sid, out, tile);
        added = did_add;
        what = label;
        created_id = Some(sid);
    });
    if !ok {
        return None;
    }
    let sid = created_id?;
    editor.selection = Selection::Surface {
        id: sid.clone(),
        mask: None,
    };
    editor.extra_selected.clear();
    if *tile == Tile::Screen {
        editor.open_screen_picker(vec![sid.clone()], None, None);
    } else {
        editor.yield_stage_for_content("content");
        if added {
            editor.reload_sources();
        } else {
            editor.sync_live_sources();
        }
        editor.status = format!("{what} on {sid}");
    }
    Some(sid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::canvas::CanvasState;
    use crate::editor::panels::steps::content::{press_tile_at, LibraryState, DOUBLE_CLICK_GUARD};
    use crate::editor::panels::steps::content_drop::{canvas_drop, OWNED_SHELF};
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;

    #[test]
    fn canonical_owned_shelf_name_matches_c27() {
        assert_eq!(OWNED_SHELF, "In this show");
    }

    #[test]
    fn double_click_leaves_tile_on_and_later_click_toggles_off() {
        let mut e = Editor::new(demo_project(), None);
        let canvas = CanvasState::default();
        let mut lib = LibraryState::default();
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        let before = e.project.clone();
        let undo_before = e.history.undo_len();
        let tile = Tile::Light(LightShape::Lamplight);

        // First click turns the tile on (one undo step).
        press_tile_at(&mut e, &canvas, &mut lib, tile.clone(), 1.0);
        let after_first = e.project.clone();
        assert_ne!(after_first, before);
        assert_eq!(e.history.undo_len(), undo_before + 1);

        // Second click within half a second is ignored: the tile stays on.
        press_tile_at(
            &mut e,
            &canvas,
            &mut lib,
            tile.clone(),
            1.0 + DOUBLE_CLICK_GUARD * 0.4,
        );
        assert_eq!(e.project, after_first);
        assert_eq!(e.history.undo_len(), undo_before + 1);

        // A deliberate click after half a second toggles it off cleanly.
        press_tile_at(
            &mut e,
            &canvas,
            &mut lib,
            tile,
            1.0 + DOUBLE_CLICK_GUARD + 0.1,
        );
        assert_eq!(
            e.project.surface("logo").map(|s| s.source.as_str()),
            before.surface("logo").map(|s| s.source.as_str())
        );
    }

    #[test]
    fn dropping_a_look_on_empty_canvas_creates_one_surface_with_one_undo() {
        let mut project = demo_project();
        project.surfaces.clear();
        let out = project.outputs[0].id.clone();
        let before = project.clone();
        let mut e = Editor::new(project, None);
        let anniversary = LOOKS
            .iter()
            .position(|l| l.name == "Anniversary")
            .unwrap_or_else(|| unreachable!());
        let undo_before = e.history.undo_len();

        let created = apply_tile_on_new_surface(
            &mut e,
            &out,
            clamped_corners(Vec2::new(0.5, 0.5)),
            &Tile::Look(anniversary),
        );
        assert!(created.is_some());
        assert_eq!(e.project.surfaces.len(), 1);
        assert_eq!(e.project.surfaces[0].source, "look-anniversary");
        assert_eq!(
            e.selection,
            Selection::Surface {
                id: e.project.surfaces[0].id.clone(),
                mask: None
            }
        );
        assert_eq!(e.history.undo_len(), undo_before + 1);
        assert!(e.undo());
        assert_eq!(e.project, before);
    }

    struct DropRig {
        editor: Editor,
        canvas: CanvasState,
    }

    #[test]
    fn drag_and_release_on_empty_canvas_creates_surface_via_egui_dnd() {
        let mut project = demo_project();
        project.surfaces.clear();
        let before = project.clone();
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(400.0, 300.0));
        let rig = DropRig {
            editor: Editor::new(project, None),
            canvas: CanvasState {
                last_rect: Some(rect),
                ..CanvasState::default()
            },
        };
        let look = LOOKS
            .iter()
            .position(|l| l.name == "Northern lights")
            .unwrap_or_else(|| unreachable!());

        let mut h = Harness::builder()
            .with_size(egui::vec2(640.0, 480.0))
            .build_ui_state(
                |ui, r: &mut DropRig| {
                    canvas_drop(ui.ctx(), &mut r.editor, &r.canvas);
                },
                rig,
            );
        // Dropping outside the canvas rect does nothing.
        egui::DragAndDrop::set_payload(&h.ctx, Tile::Look(look));
        h.hover_at(egui::pos2(20.0, 20.0));
        h.event(egui::Event::PointerButton {
            pos: egui::pos2(20.0, 20.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
        assert!(h.state().editor.project.surfaces.is_empty());

        // Dropping inside the empty canvas creates a surface with Northern lights in one undo.
        egui::DragAndDrop::set_payload(&h.ctx, Tile::Look(look));
        h.hover_at(rect.center());
        h.event(egui::Event::PointerButton {
            pos: rect.center(),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
        h.event(egui::Event::PointerButton {
            pos: rect.center(),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
        assert_eq!(h.state().editor.project.surfaces.len(), 1);
        assert_eq!(
            h.state().editor.project.surfaces[0].source,
            "look-northern-lights"
        );
        assert_eq!(h.state().editor.history.undo_len(), 1);
        assert!(h.state_mut().editor.undo());
        assert_eq!(h.state().editor.project, before);
    }

    #[test]
    fn surface_attachment_tiles_do_not_create_placeholder_surface_on_empty_canvas() {
        for (tile, want) in [
            (Tile::HiddenStrip, "Hidden Strip Lights"),
            (Tile::SnowDome, "Dome over Your Mug"),
        ] {
            let mut project = demo_project();
            project.surfaces.clear();
            let out = project.outputs[0].id.clone();
            let before = project.clone();
            let mut e = Editor::new(project, None);
            let undo_before = e.history.undo_len();

            let created = apply_tile_on_new_surface(
                &mut e,
                &out,
                clamped_corners(Vec2::new(0.5, 0.5)),
                &tile,
            );
            assert!(created.is_none(), "{tile:?} must not create a surface");
            assert_eq!(e.project, before);
            assert_eq!(e.history.undo_len(), undo_before);
            let msg = e.problem.as_deref().unwrap_or_default();
            assert!(msg.contains(want), "unexpected problem message: {msg:?}");
        }
    }
}
